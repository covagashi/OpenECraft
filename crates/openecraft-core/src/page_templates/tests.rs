use super::*;
use crate::geom::p;
use crate::model::{DeviceData, PartRef, SymbolInst, TextItem};

#[test]
fn builtin_templates_set_type_and_frame() {
    let mut prj = Project::default();
    let t = find(&prj, "Graphics A4 portrait").unwrap();
    let at = insert(&mut prj, &t, 1);
    let pg = &prj.pages[at];
    assert_eq!((pg.kind, pg.frame.as_str(), pg.description.as_str()), (PageKind::Graphic, "A4 portrait", "Graphics"));
    assert!(pg.is_editable());
    assert_eq!(crate::frame::of_page(&prj, at).size(), (210.0, 297.0));
    assert!(find(&prj, "Nothing").is_none());
}

#[test]
fn pages_are_saved_as_templates_with_their_content() {
    let mut prj = Project::default();
    prj.pages[0].frame = "A4 landscape".into();
    prj.pages[0].title_block = "Compact".into();
    prj.pages[0].function = "A1".into();
    prj.pages[0].values.insert("page.drawing_number".into(),"DOC-7".into());
    let id = prj.new_id();
    prj.pages[0].texts.push(TextItem { id, pos: p(30.0, 40.0), text: "Note".into(), size: 3.0, ..Default::default() });
    let id = prj.new_id();
    prj.pages[0].symbols.push(SymbolInst { id, sym: "coil".into(), pos: p(60.0, 60.0), tag: "=A1-K1".into(), ..Default::default() });
    let t = from_page(&prj, 0, " Motor page ");
    save(&mut prj, t).unwrap();
    assert_eq!(all(&prj)[0].name, "Motor page");

    let t = find(&prj, "Motor page").unwrap();
    let at = insert(&mut prj, &t, 1);
    let pg = &prj.pages[at];
    assert_eq!((pg.frame.as_str(), pg.title_block.as_str(), pg.function.as_str()), ("A4 landscape", "Compact", "A1"));
    assert_eq!(pg.texts[0].pos, p(30.0, 40.0));
    assert_eq!(pg.values["page.drawing_number"],"DOC-7");
    // The device exists already: the copy gets the next number.
    assert_eq!(pg.symbols[0].tag, "=A1-K2");

    let lib = Library { page_templates: prj.page_templates.clone() };
    let mut other = Project::default();
    assert_eq!(merge(&mut other, Library::from_json(&lib.to_json()).unwrap()), (1, Vec::new()));
    assert_eq!(find(&other,"Motor page").unwrap().values["page.drawing_number"],"DOC-7");
    // A template a standard in front has is left out and named; the others are taken.
    let mut shadowed = Project::default();
    shadowed.standards.libraries.entry("iec".into()).or_default().page_template.push(PageTemplate { name: "Motor page".into(), ..Default::default() });
    shadowed.standards.order = vec!["iec".into()];
    let two = Library { page_templates: vec![t.clone(), PageTemplate { name: "Other".into(), ..t.clone() }] };
    assert_eq!(merge(&mut shadowed, two), (1, vec!["Motor page".to_string()]));
    assert_eq!(shadowed.page_templates.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["Other"]);
    assert!(remove(&mut other, "Motor page").unwrap() && !remove(&mut other, "Motor page").unwrap());
    assert!(Library::from_json("42").is_err());
}

/// F02.6: a template keeps the grid size of its page and gives it to the pages made
/// from it; a template file written before has none.
#[test]
fn a_template_carries_the_grid_size_of_its_page() {
    let mut prj = Project::default();
    prj.pages[0].grid = 8.0;
    let t = from_page(&prj, 0, "Fine grid");
    assert_eq!(t.grid, 8.0);
    let text = serde_json::to_string(&t).unwrap();
    assert!(text.contains(r#""grid":8.0"#), "{text}");
    let at = insert(&mut prj, &serde_json::from_str(&text).unwrap(), 1);
    assert_eq!(prj.pages[at].own_grid(), Some(8.0));
    let old: PageTemplate = serde_json::from_str(r#"{"name": "Old", "kind": "Schematic"}"#).unwrap();
    assert_eq!(old.grid, 0.0);
    let at = insert(&mut prj, &old, 2);
    assert_eq!(prj.pages[at].own_grid(), None);
    assert!(!serde_json::to_string(&old).unwrap().contains("grid"));
}

/// F02.6: a size the page does not keep (none of the offered sizes, or a page that is no
/// drawing) does not go into its template.
#[test]
fn a_template_leaves_out_a_grid_size_its_page_does_not_keep() {
    let mut prj = Project::default();
    prj.pages[0].grid = 3.7;
    assert_eq!(from_page(&prj, 0, "Odd").grid, 0.0);
    prj.pages[0].grid = 8.0;
    prj.pages[0].kind = PageKind::Cover;
    assert_eq!(from_page(&prj, 0, "Cover").grid, 0.0);
}

/// F02.6: a template gives a page only a size it can keep: none on a type that is no drawing or
/// for a size that is none of the offered ones, so no hidden size comes back later.
#[test]
fn inserting_a_template_keeps_only_a_grid_size_the_page_can_keep() {
    let mut prj = Project::default();
    let cover = PageTemplate { name: "Cover".into(), kind: PageKind::Cover, grid: 8.0, ..Default::default() };
    let at = insert(&mut prj, &cover, 1);
    assert_eq!(prj.pages[at].grid, 0.0);
    prj.pages[at].set_kind(PageKind::Schematic);
    assert_eq!(prj.pages[at].own_grid(), None);
    let odd = PageTemplate { name: "Odd".into(), grid: 3.7, ..Default::default() };
    let at = insert(&mut prj, &odd, 2);
    assert_eq!(prj.pages[at].grid, 0.0);
    let fine = PageTemplate { name: "Fine".into(), grid: 2.0, ..Default::default() };
    let at = insert(&mut prj, &fine, 3);
    assert_eq!(prj.pages[at].own_grid(), Some(2.0));
}

/// Review of #863: a page inserted from a template has the parts of its devices.
#[test]
fn a_template_keeps_the_parts_of_its_devices() {
    let mut prj = Project::default();
    prj.pages[0].symbols.push(SymbolInst { id: 1, sym: "coil".into(), tag: "-K1".into(), pos: p(100.0, 100.0), ..Default::default() });
    let parts = vec![PartRef { number: "X.1".into(), count: 1, total: false }];
    prj.devices.insert("-K1".into(), DeviceData { parts: parts.clone(), ..Default::default() });
    prj.fix_next_id();
    let t = from_page(&prj, 0, "Contactor");
    let at = insert(&mut prj, &t, 1);
    let tag = &prj.pages[at].symbols[0].tag;
    assert_ne!(tag, "-K1");
    assert_eq!(prj.devices.get(tag).map(|d| &d.parts), Some(&parts));
}
