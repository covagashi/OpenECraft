use super::*;
use crate::geom::p;
use crate::sample::demo_project;

fn page_names(prj: &Project) -> Vec<String> {
    prj.pages.iter().map(|p| p.name.clone()).collect()
}

#[test]
fn pages_are_chosen_by_name_and_structure() {
    let mut prj = demo_project();
    prj.pages[2].function = "A2".into();
    prj.pages[3].function = "A2".into();
    let ids = select_pages(&prj, &["2".into()], "=A2").unwrap();
    assert_eq!(ids, vec![prj.pages[1].id, prj.pages[2].id, prj.pages[3].id]);
    assert!(select_pages(&prj, &["99".into()], "").is_err());
    assert!(select_pages(&prj, &[], "").unwrap().is_empty());
}

#[test]
fn subproject_carries_the_data_of_its_pages() {
    let mut prj = demo_project();
    let ids = select_pages(&prj, &["2".into()], "").unwrap();
    let sub = extract(&mut prj, "Power", "Power section", &ids, "2026-10-24").unwrap();
    assert_eq!(page_names(&sub), vec!["2"]);
    let tags = tags_of(&sub.pages);
    assert!(sub.devices.keys().all(|t| tags.contains(t)));
    assert!(sub.devices.len() < prj.devices.len());
    assert!(sub.parts.len() <= prj.parts.len());
    assert!(sub.layout.enclosures.is_empty());
    let parent = sub.subprojects.parent.as_ref().unwrap();
    assert_eq!((parent.project.as_str(), parent.name.as_str()), ("Demo conveyor", "Power"));
    assert!(!sub.pages[0].locked);

    // Locked and reserved in the main project.
    assert!(prj.pages[1].locked);
    assert!(prj.next_id >= sub.next_id + ID_RANGE);
    assert!(extract(&mut prj, "Power", "", &ids, "").is_err());
    assert!(extract(&mut prj, "Again", "", &ids, "").is_err());
    assert!(extract(&mut prj, "", "", &ids, "").is_err());
    assert!(extract(&mut prj, "None", "", &[], "").is_err());
}

#[test]
fn edited_subproject_replaces_its_pages() {
    let mut prj = demo_project();
    let before = page_names(&prj);
    let ids = select_pages(&prj, &["2".into(), "3".into()], "").unwrap();
    let mut sub = extract(&mut prj, "Drives", "", &ids, "2026-10-01").unwrap();
    let start = sub.next_id;

    // Edited there: a text, a new page, a new device description.
    let id = sub.new_id();
    sub.pages[0].texts.push(TextItem { id, pos: p(20.0, 20.0), text: "edited".into(), ..Default::default() });
    let pid = sub.new_id();
    sub.pages.push(Page::new(pid, "3a", "Extension", PageKind::Schematic));
    let tag = sub.devices.keys().next().unwrap().clone();
    sub.devices.get_mut(&tag).unwrap().description = "Changed outside".into();
    // Meanwhile the main project creates an id from its own range.
    let main_id = prj.new_id();
    assert!(main_id >= start + ID_RANGE);

    let r = insert(&mut prj, &sub, "2026-10-24").unwrap();
    assert_eq!((r.pages_removed, r.pages_inserted, r.renumbered), (2, 3, 0));
    let mut expected = before.clone();
    expected.insert(3, "3a".into());
    assert_eq!(page_names(&prj), expected);
    assert!(prj.pages[1].texts.iter().any(|t| t.text == "edited" && t.id == id));
    assert_eq!(prj.devices[&tag].description, "Changed outside");
    assert!(!prj.pages[1].locked);
    let c = prj.subprojects.child("Drives").unwrap();
    assert!(!c.out);
    assert_eq!(c.inserted, "2026-10-24");
    assert_eq!(c.pages.len(), 3);

    // Not a subproject of this project.
    assert!(insert(&mut prj, &demo_project(), "").is_err());
}

#[test]
fn colliding_ids_are_renumbered() {
    let mut prj = demo_project();
    let ids = select_pages(&prj, &["4".into()], "").unwrap();
    let mut sub = extract(&mut prj, "PLC", "", &ids, "").unwrap();
    // A hand-edited file reuses an id of another page.
    let other = prj.pages[1].symbols[0].id;
    sub.pages[0].texts.push(TextItem { id: other, text: "dup".into(), ..Default::default() });
    let r = insert(&mut prj, &sub, "").unwrap();
    assert_eq!(r.renumbered, 1);
    let t = prj.pages[3].texts.iter().find(|t| t.text == "dup").unwrap();
    assert_ne!(t.id, other);
}

#[test]
fn a_colliding_reference_drawing_id_is_renumbered() {
    let mut prj = demo_project();
    let ids = select_pages(&prj, &["4".into()], "").unwrap();
    let mut sub = extract(&mut prj, "PLC", "", &ids, "").unwrap();
    let other = prj.pages[1].symbols[0].id;
    sub.pages[0].graphics_mut().ref_drawings_mut().push(crate::model::RefDrawing { id: other, name: "xref".into(), ..Default::default() });
    let r = insert(&mut prj, &sub, "").unwrap();
    assert_eq!(r.renumbered, 1);
    let x = prj.pages[3].graphics().ref_drawings().iter().find(|r| r.name == "xref").unwrap().id;
    assert_ne!(x, other);
}

#[test]
fn discarding_unlocks_the_pages() {
    let mut prj = demo_project();
    prj.pages[2].locked = true;
    let ids = select_pages(&prj, &["2".into(), "3".into()], "").unwrap();
    extract(&mut prj, "S", "", &ids, "").unwrap();
    discard(&mut prj, "S").unwrap();
    assert!(!prj.pages[1].locked);
    assert!(prj.pages[2].locked);
    assert!(prj.subprojects.is_empty());
    assert!(discard(&mut prj, "S").is_err());
}

#[test]
fn a_subproject_is_inserted_once_and_only_from_its_latest_extraction() {
    let mut prj = demo_project();
    let ids = select_pages(&prj, &["2".into()], "").unwrap();
    let first = extract(&mut prj, "Power", "", &ids, "2026-10-24").unwrap();
    insert(&mut prj, &first, "2026-10-25").unwrap();
    // Changed here after the insert: inserting the file again would undo it.
    let at = prj.pages.iter().position(|p| p.name == "2").unwrap();
    prj.pages[at].description = "Edited after the insert".into();
    assert!(insert(&mut prj, &first, "2026-10-26").is_err());
    assert_eq!(prj.pages[at].description, "Edited after the insert");
    // Taken out again: only the new file goes back in.
    let ids = vec![prj.pages[at].id];
    let second = extract(&mut prj, "Power", "", &ids, "2026-10-27").unwrap();
    assert!(insert(&mut prj, &first, "2026-10-28").is_err());
    insert(&mut prj, &second, "2026-10-28").unwrap();
    let at = prj.pages.iter().position(|p| p.name == "2").unwrap();
    assert_eq!(prj.pages[at].description, "Edited after the insert");
}

#[test]
fn a_page_name_several_pages_share_is_refused() {
    let mut prj = demo_project();
    let a = prj.pages[0].name.clone();
    prj.pages[1].name = a.clone();
    prj.pages[0].function = "A1".into();
    prj.pages[1].function = "A2".into();
    assert!(select_pages(&prj, std::slice::from_ref(&a), "").unwrap_err().contains("=A2/"));
    assert_eq!(select_pages(&prj, &[format!("=A2/{a}")], "").unwrap(), vec![prj.pages[1].id]);
}

#[test]
fn a_subproject_keeps_its_reserved_ids_through_a_project_folder_and_an_archive() {
    use crate::store::ProjectFolder;
    let mut prj = demo_project();
    let ids = select_pages(&prj, &["2".into(), "3".into()], "").unwrap();
    let sub = extract(&mut prj, "Drives", "", &ids, "2026-10-01").unwrap();
    // Saved as a project folder, then archived (both write the split files).
    let dir = std::env::temp_dir().join(format!("openecraft-core-{}-subproject-folder", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let folder = ProjectFolder::create(&dir, &sub).unwrap();
    let from_folder = folder.load().unwrap().project;
    assert_eq!(from_folder.next_id, sub.next_id);
    let archive = crate::archive::archive_with(&from_folder, &Default::default(), Vec::new()).unwrap();
    let (mut back, _, _) = crate::archive::restore(&archive).unwrap();
    assert_eq!(back.next_id, sub.next_id, "the counter of the reserved range is kept");
    let id = back.new_id();
    back.pages[0].texts.push(TextItem { id, text: "edited".into(), ..Default::default() });
    let r = insert(&mut prj, &back, "2026-10-24").unwrap();
    assert_eq!(r.renumbered, 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_subproject_of_a_working_copy_reserves_ids_of_client_0() {
    use crate::objectid::{client_of, given_counter};
    let mut prj = demo_project();
    prj.work_as(&crate::working_copy::Computer::new(|| 1), "p", 4);
    assert_ne!(prj.client, 0);
    // Derived ids (the number points of wires) are not counted.
    let top = prj.object_ids().into_iter().filter(|id| client_of(*id) == 0).filter_map(given_counter).max().unwrap();
    let ids = select_pages(&prj, &["2".into(), "3".into()], "").unwrap();
    let mut sub = extract(&mut prj, "Drives", "", &ids, "2026-10-01").unwrap();
    // The subproject creates ids of client 0, above those the project holds.
    assert_eq!(sub.client, 0);
    assert!(sub.next_id > top, "{} <= {top}", sub.next_id);
    let id = sub.new_id();
    assert_eq!(client_of(id), 0);
    sub.pages[0].texts.push(TextItem { id, text: "edited".into(), ..Default::default() });
    // Meanwhile the working copy goes on as its client.
    let main = prj.new_id();
    assert_eq!(client_of(main), prj.client);
    let r = insert(&mut prj, &sub, "2026-10-24").unwrap();
    assert_eq!(r.renumbered, 0);
    assert_eq!(prj.new_id(), main + 1, "inserting moves no counter of the working copy");
}

#[test]
fn client_0_skips_the_ids_a_working_copy_reserved_for_a_subproject() {
    let mut prj = demo_project();
    prj.work_as(&crate::working_copy::Computer::new(|| 1), "p", 4);
    let ids = select_pages(&prj, &["2".into(), "3".into()], "").unwrap();
    let sub = extract(&mut prj, "Drives", "", &ids, "2026-10-01").unwrap();
    // The files of the working copy hold no counter of client 0: read again, the project
    // is client 0 and counts on past the reserved range, not into it.
    let mut back = crate::storage::join(&crate::storage::split(&prj).unwrap()).unwrap().0;
    back.normalize();
    assert_eq!(back.client, 0);
    assert!(back.new_id() >= sub.next_id + ID_RANGE);
}

#[test]
fn the_tags_of_pages_take_cables_of_connection_definitions_and_no_empty_tag() {
    let mut pg = Page::new(1, "1", "", PageKind::Schematic);
    pg.conn_defs.push(ConnDef { id: 2, cable: "-W7".into(), ..Default::default() });
    pg.cable_defs.push(CableDef { id: 3, ..Default::default() });
    assert_eq!(tags_of(&[pg]), BTreeSet::from(["-W7".to_string()]));
}

/// The function definitions of a subproject are checked against the symbols it brings,
/// and pairs that do not fit stay as written (#644).
#[test]
fn inserted_pairs_are_checked_against_the_symbols_of_the_subproject() {
    use crate::model::symlib::{UserPin, UserSymbol};
    let symbol = |labels: &[&str]| UserSymbol { key: "user:meter".into(), name: "Meter".into(), pins: labels.iter().map(|l| UserPin { label: l.to_string(), ..Default::default() }).collect(), ..Default::default() };
    let mut prj = demo_project();
    prj.symbols.push(symbol(&["1", "2"]));
    let ids = select_pages(&prj, &["2".into()], "").unwrap();
    let mut sub = extract(&mut prj, "Meter", "", &ids, "").unwrap();
    sub.symbols = Default::default();
    sub.symbols.push(symbol(&["L", "L'"]));
    let def = |key: &str, through: &str| crate::functions::FunctionDef { key: key.into(), name: key.into(), kind: crate::parts::FnKind::Meter, symbol: "user:meter".into(), through: Some(through.into()), ..Default::default() };
    sub.property_db.functions.push(def("user.meter", "L:L'"));
    sub.property_db.functions.push(def("user.stale", "1:2"));
    insert(&mut prj, &sub, "").unwrap();
    assert_eq!(crate::functions::get(&prj, "user.meter").unwrap().through.as_deref(), Some("L:L'"));
    assert_eq!(crate::functions::get(&prj, "user.stale").unwrap().through.as_deref(), Some("1:2"));
}

#[test]
fn a_page_type_defined_in_the_subproject_comes_with_its_pages() {
    let mut prj = demo_project();
    let ids = select_pages(&prj, &["2".into()], "").unwrap();
    let mut sub = extract(&mut prj, "Power", "", &ids, "").unwrap();
    for key in ["draft", "unused"] {
        sub.page_types.push(crate::model::page_types::PageType { key: key.into(), base: "schematic".into(), ..Default::default() });
    }
    sub.pages[0].type_key = "draft".into();
    insert(&mut prj, &sub, "").unwrap();
    assert_eq!(prj.page_types.iter().map(|t| t.key.as_str()).collect::<Vec<_>>(), ["draft"]);
    assert!(!prj.analysed(prj.pages.iter().find(|p| p.type_key == "draft").unwrap()));
}
