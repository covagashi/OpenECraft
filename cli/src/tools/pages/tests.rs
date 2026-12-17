use super::*;
use crate::testing::*;

#[test]
fn pages_are_added_renamed_and_deleted() {
    let mut s = new_session();
    assert_eq!(run(&mut s, "add_page", json!({ "kind": "schematic" })).unwrap()["name"], "2");
    let bom = run(&mut s, "add_page", json!({ "kind": "bill-of-materials", "after": "1", "name": "BOM" })).unwrap();
    assert_eq!(bom["kind"], "bill_of_materials");
    let names: Vec<Value> = run(&mut s, "list_pages", json!({})).unwrap().as_array().unwrap().iter().map(|p| p["name"].clone()).collect();
    assert_eq!(names, vec![json!("1"), json!("BOM"), json!("2")]);

    assert!(run(&mut s, "add_page", json!({ "kind": "drawing" })).is_err());
    assert!(run(&mut s, "set_page", json!({ "page": "2", "name": "BOM" })).unwrap_err().contains("already exists"));
    let pg = run(&mut s, "set_page", json!({ "page": "2", "name": "10", "function": "=A1" })).unwrap();
    assert_eq!(pg["function"], "A1");

    run(&mut s, "delete_page", json!({ "page": "BOM" })).unwrap();
    run(&mut s, "delete_page", json!({ "page": "10" })).unwrap();
    assert!(run(&mut s, "delete_page", json!({ "page": "1" })).unwrap_err().contains("last page"));
}

#[test]
fn document_kinds_name_count_and_sort_the_pages() {
    let mut s = new_session();
    run(&mut s, "apply_structure_template", json!({ "template": "Document kinds IEC 61355-1 (DCC, examples)" })).unwrap();
    let st = run(&mut s, "list_structure", json!({})).unwrap();
    assert_eq!(st["aspects"], json!(["function", "location", "document"]));
    assert_eq!((st["codes"][2]["identifier"].as_str(), st["schemes"]["document"].as_str()), (Some("&EFS"), Some("IEC 61355-1 (DCC)")));
    run(&mut s, "set_page", json!({ "page": "1", "document": "&EFS" })).unwrap();
    let tree = run(&mut s, "set_page_tree", json!({ "levels": "&", "numbers": "per_designation" })).unwrap();
    assert_eq!(tree, json!({ "levels": ["document"], "numbers": "per_designation" }));
    assert!(run(&mut s, "set_page_tree", json!({ "levels": "volume" })).is_err());
    // Page numbers count per document kind.
    let ema = run(&mut s, "add_page", json!({ "document": "EMA" })).unwrap();
    assert_eq!((ema["name"].as_str(), ema["full_name"].as_str()), (Some("1"), Some("&EMA/1")));
    assert_eq!(run(&mut s, "add_page", json!({ "document": "EFS" })).unwrap()["full_name"], "&EFS/2");
    assert!(run(&mut s, "add_page", json!({ "document": "EMA", "name": "1" })).unwrap_err().contains("already exists"));
    run(&mut s, "add_page", json!({ "document": "EAA", "name": "1" })).unwrap();
    assert!(run(&mut s, "set_page", json!({ "page": "&EMA/1", "document": "E F" })).is_err());
    // Sorted in the order of the codes.
    let sorted = run(&mut s, "sort_pages", json!({})).unwrap();
    assert_eq!(sorted["pages"], json!(["&EAA/1", "&EFS/1", "&EFS/2", "&EMA/1"]));
    assert_eq!(run(&mut s, "list_pages", json!({})).unwrap()[0]["designation"], json!({ "document": "EAA" }));
    // Codes are defined in their order, renamed and removed like identifiers.
    run(&mut s, "define_structure", json!({ "aspect": "&", "id": "EMB", "description": "Cable diagrams", "before": "EMA" })).unwrap();
    assert!(run(&mut s, "rename_structure", json!({ "aspect": "document", "id": "EMA", "new_id": "EMB" })).unwrap_err().contains("pass merge"));
    assert_eq!(run(&mut s, "rename_structure", json!({ "aspect": "document", "id": "EMA", "new_id": "EMC" })).unwrap()["renamed"], 1);
    run(&mut s, "remove_structure", json!({ "aspect": "document", "id": "EMB" })).unwrap();
    assert!(run(&mut s, "define_structure", json!({ "aspect": "document", "id": "X", "before": "NOSUCH" })).is_err());
    // Switching the page aspect off removes its codes; the pages keep theirs.
    run(&mut s, "set_structure_aspects", json!({ "aspects": "function,location" })).unwrap();
    let st = run(&mut s, "list_structure", json!({})).unwrap();
    assert_eq!((st["aspects"].as_array().unwrap().len(), st["codes"][0]["defined"].as_bool()), (2, Some(false)));
}

#[test]
fn released_pages_are_not_deleted() {
    let mut s = new_session();
    run(&mut s, "add_page", json!({ "kind": "schematic" })).unwrap();
    s.edit("", |p| p.pages[1].locked = true).unwrap();
    assert_eq!(run(&mut s, "delete_page", json!({ "page": "2" })).unwrap_err(), "Released pages cannot be deleted");
    assert!(run(&mut s, "set_page", json!({ "page": "2", "name": "9" })).unwrap_err().contains("released pages 2"));
}

#[test]
fn dxf_drawings_are_imported_as_pages() {
    let mut s = session();
    run(&mut s, "new_project", json!({ "demo": true })).unwrap();
    let file = temp_dir("dxf-import").join("old drawing.dxf");
    run(&mut s, "export", json!({ "format": "dxf", "page": "2", "path": file.to_str().unwrap() })).unwrap();
    let pages = s.project().unwrap().pages.len();
    let r = run(&mut s, "import_dxf", json!({ "path": file.to_str().unwrap(), "after": "1" })).unwrap();
    assert_eq!((r["name"].as_str(), r["description"].as_str()), (Some(s.project().unwrap().pages[1].name.as_str()), Some("old drawing")));
    assert!(r["lines"].as_u64().unwrap() > 50 && r["texts"].as_u64().unwrap() > 5);
    assert_eq!(s.project().unwrap().pages.len(), pages + 1);
    std::fs::write(&file, "not a drawing").unwrap();
    assert!(run(&mut s, "import_dxf", json!({ "path": file.to_str().unwrap() })).unwrap_err().contains("Not a DXF file"));
}

#[test]
fn dwg_drawings_are_imported_as_pages() {
    let mut s = session();
    run(&mut s, "new_project", json!({ "demo": true })).unwrap();
    let dir = temp_dir("dwg-import");
    let (dwg, dxf) = (dir.join("old drawing.dwg"), dir.join("old drawing.dxf"));
    run(&mut s, "export", json!({ "format": "dwg", "page": "2", "path": dwg.to_str().unwrap() })).unwrap();
    run(&mut s, "export", json!({ "format": "dxf", "page": "2", "path": dxf.to_str().unwrap() })).unwrap();
    let pages = s.project().unwrap().pages.len();
    let r = run(&mut s, "import_dwg", json!({ "path": dwg.to_str().unwrap(), "after": "1", "description": "Plant" })).unwrap();
    assert_eq!(r["description"], "Plant");
    let from_dxf = run(&mut s, "import_dxf", json!({ "path": dxf.to_str().unwrap() })).unwrap();
    assert_eq!((&r["lines"], &r["texts"]), (&from_dxf["lines"], &from_dxf["texts"]));
    assert_eq!(r["source_bounds"], from_dxf["source_bounds"]);
    assert_eq!(r["page_origin"], from_dxf["page_origin"]);
    assert!(r["source_bounds"]["min"]["x"].is_number());
    assert_eq!(s.project().unwrap().pages.len(), pages + 2);
    std::fs::write(&dwg, b"AC1018 damaged").unwrap();
    assert!(run(&mut s, "import_dwg", json!({ "path": dwg.to_str().unwrap() })).unwrap_err().contains("DWG"));
}

#[test]
fn pdf_comments_are_imported_into_the_review() {
    let mut s = session();
    run(&mut s, "new_project", json!({ "demo": true })).unwrap();
    let file = temp_dir("pdf-comments").join("reviewed.pdf");
    let body = "%PDF-1.4\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 841.89 595.28] /Annots [4 0 R] >>\nendobj\n\
4 0 obj\n<< /Type /Annot /Subtype /Text /Rect [72 500 92 520] /Contents (Check fuse) /T (Anna) >>\nendobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n";
    std::fs::write(&file, body).unwrap();
    let r = run(&mut s, "import_pdf_comments", json!({ "path": file.to_str().unwrap(), "author": "me" })).unwrap();
    assert_eq!((r["comments"].as_u64(), r["skipped"].as_u64()), (Some(1), Some(0)));
    let again = run(&mut s, "import_pdf_comments", json!({ "path": file.to_str().unwrap() })).unwrap();
    assert_eq!(again["skipped"], 1);
    std::fs::write(&file, "no pdf").unwrap();
    assert!(run(&mut s, "import_pdf_comments", json!({ "path": file.to_str().unwrap() })).unwrap_err().contains("Not a PDF file"));
}

#[test]
fn pages_are_structured_in_numbered_sections() {
    let mut s = new_session();
    assert_eq!(run(&mut s, "add_section", json!({ "description": "Supply" })).unwrap()["number"], "1");
    assert_eq!(run(&mut s, "add_section", json!({ "parent": "1", "description": "Main feed" })).unwrap()["number"], "1.1");
    assert!(run(&mut s, "add_section", json!({ "parent": "1", "number": "1" })).is_err());
    assert_eq!(run(&mut s, "add_page", json!({ "kind": "schematic", "section": "1.1" })).unwrap()["name"], "1.1.1");
    assert_eq!(run(&mut s, "add_page", json!({ "kind": "schematic" })).unwrap()["name"], "1.1.2");
    let pg = run(&mut s, "add_page", json!({ "kind": "schematic", "section": "" })).unwrap();
    assert_eq!(pg["name"], "2");
    let pg = run(&mut s, "set_page", json!({ "page": "2", "section": "1" })).unwrap();
    assert_eq!((pg["name"].as_str(), pg["section"].as_str()), (Some("1.2"), Some("1")));
    let names: Vec<Value> = run(&mut s, "list_pages", json!({})).unwrap().as_array().unwrap().iter().map(|p| p["name"].clone()).collect();
    assert_eq!(names, vec![json!("1"), json!("1.2"), json!("1.1.1"), json!("1.1.2")]);

    run(&mut s, "set_section", json!({ "section": "1", "number": "4", "description": "Power" })).unwrap();
    let list = run(&mut s, "list_sections", json!({})).unwrap();
    assert_eq!(list[1]["number"], "4.1");
    assert_eq!(list[0]["pages"], json!(["4.2"]));
    assert_eq!(run(&mut s, "renumber_pages", json!({ "sections": true })).unwrap()["pages"], json!(["1", "1.1", "1.1.1", "1.1.2"]));
    assert!(run(&mut s, "set_section", json!({ "section": "9" })).unwrap_err().contains("No section"));
    run(&mut s, "delete_section", json!({ "section": "1.1" })).unwrap();
    assert_eq!(run(&mut s, "list_sections", json!({})).unwrap()[0]["pages"], json!(["1.1", "1.2", "1.3"]));
}

#[test]
fn pages_and_sections_move_before_others() {
    let mut s = new_session();
    run(&mut s, "add_section", json!({ "description": "Supply" })).unwrap();
    run(&mut s, "add_section", json!({ "description": "Controls" })).unwrap();
    for section in ["1", "1", "2"] {
        run(&mut s, "add_page", json!({ "kind": "schematic", "section": section })).unwrap();
    }
    let names = |s: &mut _| -> Vec<Value> { run(s, "list_pages", json!({})).unwrap().as_array().unwrap().iter().map(|p| p["name"].clone()).collect() };
    // Page 1.2 before page 1.1: the order changes, the names stay.
    run(&mut s, "set_page", json!({ "page": "1.2", "before": "1.1" })).unwrap();
    assert_eq!(names(&mut s), vec![json!("1"), json!("1.2"), json!("1.1"), json!("2.1")]);
    // Page 2.1 into section 1 before page 1.1: number 1 is taken there.
    assert_eq!(run(&mut s, "set_page", json!({ "page": "2.1", "before": "1.1" })).unwrap()["name"], "1.3");
    assert!(run(&mut s, "set_page", json!({ "page": "1", "section": "2", "before": "1.1" })).unwrap_err().contains("not in that section"));
    // Section 2 before section 1: both keep their numbers and their pages' names (#830).
    run(&mut s, "set_section", json!({ "section": "2", "before": "1" })).unwrap();
    let list = run(&mut s, "list_sections", json!({})).unwrap();
    assert_eq!((&list[0]["number"], &list[1]["number"]), (&json!("2"), &json!("1")));
    assert_eq!(list[1]["pages"], json!(["1.2", "1.3", "1.1"]));
}

#[test]
fn adding_a_page_continues_imported_numeric_subpage_names() {
    let mut s=new_session();s.edit("",|p| p.pages[0].name="20a".into()).unwrap();
    assert_eq!(run(&mut s,"add_page",json!({"kind":"schematic"})).unwrap()["name"],"21");
    assert_eq!(run(&mut s,"list_pages",json!({})).unwrap()[0]["name"],"20a");
}

#[test]
fn reference_drawings_are_linked_reloaded_and_exported_in_their_coordinates() {
    let mut s = session();
    run(&mut s, "new_project", json!({ "demo": true })).unwrap();
    let dir = temp_dir("reference-drawings");
    std::fs::create_dir_all(dir.join("architect")).unwrap();
    let project = dir.join("hall.oec");
    run(&mut s, "save_project", json!({ "path": project.to_str().unwrap() })).unwrap();
    // The architect's plan: a DWG of a page of the demo stands in for it.
    let plan = dir.join("architect").join("plan.dwg");
    run(&mut s, "export", json!({ "format": "dwg", "page": "2", "path": plan.to_str().unwrap() })).unwrap();
    let r = run(&mut s, "add_reference_drawing", json!({ "path": plan.to_str().unwrap(), "page": "1" })).unwrap();
    assert_eq!((r["name"].as_str(), r["path"].as_str()), (Some("plan"), Some("architect/plan.dwg")));
    assert!(r["elements"].as_u64().unwrap() > 10);
    let id = r["id"].as_u64().unwrap();
    assert_eq!(run(&mut s, "list_reference_drawings", json!({ "page": "1" })).unwrap()[0]["id"], id);
    // Nothing changed: nothing is read again unless asked.
    assert_eq!(run(&mut s, "reload_reference_drawings", json!({ "changed": true })).unwrap(), json!([]));
    run(&mut s, "set_reference_drawing", json!({ "reference": "plan", "hide": "*" })).unwrap();
    // A new revision: another page in its place.
    run(&mut s, "export", json!({ "format": "dwg", "page": "3", "path": plan.to_str().unwrap() })).unwrap();
    let reloaded = run(&mut s, "reload_reference_drawings", json!({ "reference": "plan" })).unwrap();
    assert_eq!(reloaded[0]["id"], id, "{reloaded}");
    assert_ne!(reloaded[0]["elements"], r["elements"]);
    let layers = &s.project().unwrap().pages[0].graphics().ref_drawings()[0].layers;
    assert!(layers.iter().filter(|l| r["layers"].as_array().unwrap().iter().any(|o| o["name"] == l.name)).all(|l| !l.visible), "hidden layers stay hidden");
    // The page in the plan's coordinates, for the architect to take in as an external reference.
    let out = dir.join("electrical.dxf");
    run(&mut s, "export", json!({ "format": "dxf", "options": "reference=plan", "path": out.to_str().unwrap() })).unwrap();
    assert!(std::fs::read_to_string(&out).unwrap().contains("ENTITIES"));
    assert!(run(&mut s, "export", json!({ "format": "dwg", "options": "reference=nothing", "path": out.to_str().unwrap() })).is_err());
    // A file that is gone is reported, the others are read.
    std::fs::remove_file(&plan).unwrap();
    assert!(run(&mut s, "reload_reference_drawings", json!({})).unwrap()[0]["error"].is_string());
}

#[test]
fn the_import_tools_of_pages_are_named_steps() {
    let mut s = session();
    run(&mut s, "new_project", json!({ "demo": true })).unwrap();
    let dir = temp_dir("pages-steps");
    let (dxf, dwg) = (dir.join("old drawing.dxf"), dir.join("old drawing.dwg"));
    run(&mut s, "export", json!({ "format": "dxf", "page": "2", "path": dxf.to_str().unwrap() })).unwrap();
    run(&mut s, "export", json!({ "format": "dwg", "page": "2", "path": dwg.to_str().unwrap() })).unwrap();
    let r = one_step(&mut s, "import_dxf", json!({ "path": dxf.to_str().unwrap(), "after": "1" }), "import_dxf");
    assert_eq!(r["description"], "old drawing");
    let r = one_step(&mut s, "import_dwg", json!({ "path": dwg.to_str().unwrap(), "description": "Plant" }), "import_dwg");
    assert_eq!(r["description"], "Plant");
    refused(&mut s, "import_dxf", json!({ "path": dxf.to_str().unwrap(), "after": "Nope" }));
    refused(&mut s, "import_dxf", json!({ "path": dxf.to_str().unwrap(), "attributes": "broken" }));
    std::fs::write(&dxf, "not a drawing").unwrap();
    refused(&mut s, "import_dxf", json!({ "path": dxf.to_str().unwrap() }));

    let file = dir.join("reviewed.pdf");
    let body = "%PDF-1.4\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 841.89 595.28] /Annots [4 0 R] >>\nendobj\n\
4 0 obj\n<< /Type /Annot /Subtype /Text /Rect [72 500 92 520] /Contents (Check fuse) /T (Anna) >>\nendobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n";
    std::fs::write(&file, body).unwrap();
    let r = one_step(&mut s, "import_pdf_comments", json!({ "path": file.to_str().unwrap(), "author": "me" }), "import_pdf_comments");
    assert_eq!(r["comments"], 1);
    // The same comments again change nothing and make no step.
    let steps = s.steps();
    assert_eq!(run(&mut s, "import_pdf_comments", json!({ "path": file.to_str().unwrap() })).unwrap()["skipped"], 1);
    assert_eq!(s.steps(), steps);
    std::fs::write(&file, "no pdf").unwrap();
    refused(&mut s, "import_pdf_comments", json!({ "path": file.to_str().unwrap() }));
}

#[test]
fn a_dxf_coordinate_that_is_not_a_number_is_read_as_zero_and_does_not_stop_the_import() {
    let mut s = session();
    run(&mut s, "new_project", json!({ "demo": true })).unwrap();
    let file = temp_dir("dxf-nan").join("nan.dxf");
    std::fs::write(&file, "0
SECTION
2
ENTITIES
0
LINE
8
0
10
nan
20
0
11
100
21
inf
0
LINE
8
0
10
0
20
0
11
50
21
50
0
ENDSEC
0
EOF
").unwrap();
    one_step(&mut s, "import_dxf", json!({ "path": file.to_str().unwrap() }), "import_dxf");
}
