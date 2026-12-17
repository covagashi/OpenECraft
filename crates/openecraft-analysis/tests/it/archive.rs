use openecraft_analysis::archive;
use openecraft_core::archive::*;
use openecraft_core::document::Document;
use openecraft_core::model::*;
use openecraft_core::sample::demo_project;
use openecraft_core::storage;

/// The JSON of a project with a field no version knows at every level that keeps
/// them: the project, a page, a placed symbol, a wire, a text, a device, a cable and
/// a property definition.
fn with_unknown_fields() -> (Project, serde_json::Value) {
    use serde_json::json;
    let mut prj = demo_project();
    let note = openecraft_core::model::properties::PropDef { key: "user.note".into(), name: "Note".into(), class: openecraft_core::model::properties::ObjectClass::Device, ..Default::default() };
    openecraft_core::properties::define(&mut prj, note).unwrap();
    let mut v: serde_json::Value = serde_json::from_str(&prj.to_json()).unwrap();
    let future = |level: &str| json!({ "level": level, "nested": { "list": [1, 2.5, "x", null, true] } });
    let filled = |p: &serde_json::Value, list: &str| p[list].as_array().is_some_and(|l| !l.is_empty());
    v["x_project"] = future("project");
    let page = v["pages"].as_array_mut().unwrap().iter_mut().find(|p| filled(p, "symbols") && filled(p, "wires") && filled(p, "texts")).expect("a page with symbols, wires and texts");
    page["x_page"] = future("page");
    page["symbols"][0]["x_symbol"] = future("symbol");
    page["wires"][0]["x_wire"] = future("wire");
    page["texts"][0]["x_text"] = future("text");
    let device = v["devices"].as_object_mut().unwrap().values_mut().next().expect("a device");
    device["x_device"] = future("device");
    v["cables"][0]["x_cable"] = future("cable");
    v["property_db"]["properties"][0]["x_definition"] = future("definition");
    (Project::from_json(&v.to_string()).unwrap(), v)
}

fn json_of(prj: &Project) -> serde_json::Value {
    serde_json::from_str(&prj.to_json()).unwrap()
}

#[test]
fn the_same_embedded_file_is_archived_once() {
    let mut prj = demo_project();
    for _ in 0..3 {
        let id = prj.new_id();
        let mut doc = Page::new(id, "8", "Data sheet", PageKind::Document);
        *doc.graphics_mut().document_mut() = Some(Document::new("sheet.pdf", b"%PDF-1.4 test"));
        prj.pages.push(doc);
    }
    let bytes = archive(&prj, &ArchiveOptions::default()).unwrap();
    let m = manifest(&bytes).unwrap();
    assert_eq!(m.files.iter().filter(|f| f.starts_with("files/")).count(), 1);
    assert!(restore(&bytes).unwrap().0 == prj);
}

#[test]
fn page_aspects_are_written_only_when_used() {
    let mut prj = demo_project();
    let plain = prj.to_json();
    assert!(plain.contains(&format!("\"format\": {NEWEST_FORMAT},")));
    for key in ["designation", "page_aspects", "page_tree", "page_numbers"] {
        assert!(!plain.contains(&format!("\"{key}\"")), "{key} in a file without page aspects");
    }
    prj.pages[1].designation.insert("document".into(), "EFS".into());
    prj.structures.page_tree = vec!["document".into()];
    prj.structures.page_numbers = openecraft_core::structure::PageNumbers::PerDesignation;
    let text = prj.to_json();
    assert!(text.starts_with(&format!("{{\n  \"format\": {NEWEST_FORMAT},")), "{}", &text[..40]);
    let (back, conv) = convert(&text).unwrap();
    assert!(!conv.converted() && conv.message().is_none());
    assert_eq!((back.format, back.pages[1].designation["document"].as_str()), (NEWEST_FORMAT, "EFS"));
    assert_eq!(back.structures, prj.structures);
    // As the split files and in archives.
    let files = storage::split(&prj).unwrap();
    let texts: Vec<String> = files.values().map(|f| String::from_utf8_lossy(f).replace(' ', "")).collect();
    assert!(texts.iter().any(|t| t.contains(&format!("\"format\":{NEWEST_FORMAT}"))));
    let bytes = archive(&prj, &ArchiveOptions::default()).unwrap();
    let (restored, _, conv) = restore(&bytes).unwrap();
    assert_eq!((conv.from, restored.pages[1].designation.len()), (NEWEST_FORMAT, 1));
    // Values of newer versions do not make the file unreadable.
    let future = text.replace("\"per_designation\"", "\"per_volume\"").replace("\"document\": \"EFS\"", "\"document\": \"EFS\", \"volume\": \"2\"");
    let (later, _) = convert(&future).unwrap();
    assert_eq!(later.structures.page_numbers, openecraft_core::structure::PageNumbers::PerSection);
    assert_eq!(later.pages[1].designation["volume"], "2", "unknown page aspects are kept");
    assert_eq!(openecraft_core::structure::page_full_name(&later.pages[1]), format!("&EFS/{}", later.pages[1].name));
}

#[test]
fn unknown_fields_survive_open_and_save() {
    let (prj, original) = with_unknown_fields();
    assert!(!prj.extra.is_empty() && !prj.cables[0].extra.is_empty() && !prj.property_db.properties[0].extra.is_empty());
    assert_eq!(json_of(&prj), original, "single file");
    assert_eq!(json_of(&read_project(prj.to_json().as_bytes()).unwrap().0), original, "single file, twice");
    let (back, _, conv) = restore(&archive(&prj, &ArchiveOptions::default()).unwrap()).unwrap();
    assert!(conv.steps.is_empty());
    assert_eq!(json_of(&back), original, "archive");
    assert_eq!(json_of(&unpack(&pack(&prj)).unwrap()), original, "packed");
}
