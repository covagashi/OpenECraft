use super::*;
use crate::sample::demo_project;
use crate::model::Project;
use crate::storage;

#[test]
fn only_files_of_known_kinds_and_the_standard_are_library_files() {
    // A part in the folder of its prefix (and as a folder written before named it).
    for yes in ["library/general/part/a~1.json", "library/general/part/SIE/a.json", "library/general/title_block.order.json", "library/general/symbol/x.json"] {
        assert!(is_file(yes), "{yes}");
    }
    for no in ["library/macro.json", "library/other/part/a.json", "library/general/other/a.json","library/general/part/a.json.tmp", "library/general/symbol/a/b.json", "library/general/part//b.json", "library/general/part/a/b/c.json", "library/general/part", "library/general/part/.json", "data/parts/a.json"] {
        assert!(!is_file(no), "{no}");
    }
}

#[test]
fn extracting_and_restoring_gives_the_files_of_the_project_again() {
    let mut prj = demo_project();
    prj.forms.title_blocks.push(crate::model::forms::Form { name: "TB".into(), ..Default::default() });
    prj.sync_device_ids();
    let files = storage::split(&prj).unwrap();
    let mut moved = files.clone();
    let from = extract(&mut moved).unwrap();
    assert!(from.iter().any(|p| p.starts_with("data/parts/")) && moved.keys().any(|p| is_file(p)));
    assert!(!moved.keys().any(|p| p.starts_with("data/parts/")));
    // The same bytes under every extraction.
    let mut again = files.clone();
    extract(&mut again).unwrap();
    assert_eq!(again, moved);
    let library: Files = moved.iter().filter(|(p, _)| is_file(p)).map(|(p, c)| (p.clone(), c.clone())).collect();
    let mut back: Files = moved.into_iter().filter(|(p, _)| !is_file(p)).collect();
    restore(&mut back, &library).unwrap();
    assert!(storage::join(&back).unwrap().0 == prj);
}

#[test]
fn an_item_without_a_unique_name_stays_in_the_forms() {
    let mut prj = demo_project();
    for _ in 0..2 {
        prj.forms.title_blocks.push(crate::model::forms::Form { name: "Same".into(), ..Default::default() });
    }
    let mut files = storage::split(&prj).unwrap();
    extract(&mut files).unwrap();
    assert!(!files.keys().any(|p| p.contains("title_block")));
    assert!(std::str::from_utf8(&files["data/forms.json"]).unwrap().contains("Same"));
}

#[test]
fn a_newer_or_damaged_item_file_is_refused_with_its_path() {
    let mut library = Files::new();
    library.insert("library/general/part/a.json".into(), br#"{"format": 99, "id": "", "kind": "part", "standard": "general", "key": "a", "name": "a", "item": {}}"#.to_vec());
    let err = restore(&mut Files::new(), &library).unwrap_err();
    assert!(err.contains("library/general/part/a.json"), "{err}");
    library.insert("library/general/part/a.json".into(), b"{ half".to_vec());
    assert!(restore(&mut Files::new(), &library).unwrap_err().contains("library/general/part/a.json"));
}

#[test]
fn a_property_arrangement_is_a_library_file_of_its_own() {
    let mut prj = demo_project();
    prj.property_db.schemes.push(crate::model::props::Scheme { name: "Contactor".into(), pin_labels: Some(Default::default()), ..Default::default() });
    prj.property_db.symbol_schemes.insert("coil".into(), "Contactor".into());
    prj.sync_device_ids();
    let mut files = storage::split(&prj).unwrap();
    extract(&mut files).unwrap();
    let library: Files = files.iter().filter(|(p, _)| is_file(p)).map(|(p, c)| (p.clone(), c.clone())).collect();
    assert!(library.keys().any(|p| p.starts_with("library/general/property_scheme/")), "{:?}", library.keys().collect::<Vec<_>>());
    let mut back: Files = files.into_iter().filter(|(p, _)| !is_file(p)).collect();
    restore(&mut back, &library).unwrap();
    assert!(storage::join(&back).unwrap().0 == prj);
}

/// The demo with an item of every kind, its library ids given.
fn with_every_kind() -> Project {
    use crate::model::{forms, properties, props};
    let mut prj = demo_project();
    prj.symbols.push(crate::model::symlib::UserSymbol { key: "user:x".into(), name: "X".into(), ..Default::default() });
    prj.forms.title_blocks.push(forms::Form { name: "TB".into(), ..Default::default() });
    prj.forms.frames.push(serde_json::from_str(r#"{"name": "F1"}"#).unwrap());
    prj.layout.macros.push(serde_json::from_str(r#"{"name": "M1"}"#).unwrap());
    prj.forms.schemes.push(serde_json::from_str(r#"{"name": "RS"}"#).unwrap());
    prj.property_db.schemes.push(props::Scheme { name: "Contactor".into(), ..Default::default() });
    prj.property_db.functions.push(crate::model::functions::FunctionDef { key: "user.fn".into(), name: "Fn".into(), ..Default::default() });
    prj.property_db.properties.push(properties::PropDef { key: "user.p".into(), name: "P".into(), ..Default::default() });
    prj.property_db.replacements.push(properties::ReplacementTable { name: "colours".into(), ..Default::default() });
    prj.page_templates.push(serde_json::from_str(r#"{"name": "PT"}"#).unwrap());
    prj.page_types.push(serde_json::from_str(r#"{"key": "draft", "base": "schematic"}"#).unwrap());
    prj.layers.push(serde_json::from_str(r#"{"name": "LY1"}"#).unwrap());
    with_further_kinds(&mut prj);
    with_labeling_schemes(&mut prj);
    with_report_definitions(&mut prj);
    with_check_schemes(&mut prj);
    with_view_definitions(&mut prj);
    prj.normalize();
    prj.sync_library_ids(&Project::default());
    prj
}

/// Gives `prj` an item of each kind the second slice of 3.4 added.
fn with_further_kinds(prj: &mut Project) {
    use crate::model::{forms, graphics, ReportId};
    prj.forms.reports.insert(ReportId::new("parts_list"), forms::ReportForm { title: "Parts".into(), rows: 30, ..Default::default() });
    prj.electrical.rule_sets.push(crate::model::rules::RuleSet { name: "Plant rules".into(), active: true, ..Default::default() });
    let thin = graphics::PlotStyle { name: "Thin".into(), color: None, weight: Some(0.18), screen: 100 };
    prj.plot_table = Some(graphics::PlotTable { color_dependent: false, styles: vec![thin] });
    prj.languages.dictionary.insert("Motor".into(), BTreeMap::from([("de".to_string(), "Motor".to_string())]));
}

/// Gives `prj` two report definitions, the kind of folder layout 13 (roadmap 3.20).
fn with_check_schemes(prj: &mut Project) {
    use crate::model::checks::{CheckEntry, CheckScheme, Level};
    let entry = CheckEntry { enabled: false, severity: Some(Level::Info), category: "Cables".into() };
    prj.check_settings.schemes.push(CheckScheme { name: "strict".into(), checks: [("cables".to_string(), entry)].into(), ..Default::default() });
    prj.check_settings.schemes.push(CheckScheme { name: "loose".into(), ..Default::default() });
    prj.check_settings.scheme = "strict".into();
}

fn with_report_definitions(prj: &mut Project) {
    use crate::model::forms::{Aggregate, ReportColumn, ReportDef, ReportRoot};
    let col = |header: &'static str, format: &str| ReportColumn { header: header.into(), format: format.into(), ..Default::default() };
    prj.forms.report_defs.push(ReportDef { name: "page_names".into(), columns: vec![col("Page", "page.name")], ..Default::default() });
    prj.forms.report_defs.push(ReportDef {
        name: "parts_by_number".into(),
        title: "Parts".into(),
        root: ReportRoot::Device,
        groups: vec!["device.parts".into()],
        columns: vec![col("Part", "device.parts"), ReportColumn { aggregate: Some(Aggregate::Count), ..col("Qty", "device.parts") }],
        total: true,
        ..Default::default()
    });
}

/// Gives `prj` two view definitions, the kind of folder layout 15 (roadmap 2.41).
fn with_view_definitions(prj: &mut Project) {
    use crate::model::forms::{LevelKey, ReportRoot, ViewDef, ViewInput, ViewLevel};
    prj.forms.view_defs.push(ViewDef {
        name: "devices_by_place".into(),
        title: "Devices by place".into(),
        root: ReportRoot::Device,
        levels: vec![ViewLevel { by: LevelKey::Structure }, ViewLevel { by: LevelKey::Format("device.location".into()) }],
        inputs: vec![ViewInput { name: "text".into(), label: "Filter".into(), of: vec!["device.tag".into()] }],
        ..Default::default()
    });
    prj.forms.view_defs.push(ViewDef { name: "all_devices".into(), root: ReportRoot::Device, ..Default::default() });
}

/// Gives `prj` two labeling schemes, the kind the third slice of 3.4 added.
fn with_labeling_schemes(prj: &mut Project) {
    use crate::model::marking::{Column, Scheme};
    prj.marking.schemes.push(Scheme { name: "Printer A".into(), columns: vec![Column::Text, Column::Count], ..Default::default() });
    prj.marking.schemes.push(Scheme { name: "Printer B".into(), separator: ",".into(), ..Default::default() });
}

/// The path of the library file of the item `key` of `kind`.
fn item_path(kind: &str, key: &str) -> String {
    format!("library/general/{kind}/{}.json", storage::file_stem(key))
}

fn library_of(files: &Files) -> Files {
    files.iter().filter(|(p, _)| is_file(p)).map(|(p, c)| (p.clone(), c.clone())).collect()
}

fn envelope_of(files: &Files, kind: &str) -> Envelope {
    let (_, content) = files.iter().find(|(p, _)| p.starts_with(&format!("library/general/{kind}/"))).unwrap_or_else(|| panic!("no file of {kind}"));
    serde_json::from_slice(content).unwrap()
}

#[test]
fn the_kinds_are_those_the_project_keeps_ids_of() {
    let names: Vec<&str> = KINDS.iter().map(|k| k.name).collect();
    let keys: Vec<&str> = Project::default().library_keys().iter().map(|(kind, _)| *kind).collect();
    assert_eq!(names, keys);
    // A kind of one item has the key the project names it by.
    for (kind, keys) in with_every_kind().library_keys() {
        if let Some(Kind { source: Source::One { key, .. }, .. }) = KINDS.iter().find(|k| k.name == kind) {
            assert_eq!(keys, [*key], "{kind}");
        }
    }
}

/// A library sync puts the items of every kind into the project, also of a kind added later.
#[test]
fn the_items_of_every_kind_can_be_taken() {
    let from = with_every_kind();
    let mut out = demo_project();
    assert_ne!(out.library_keys(), from.library_keys());
    for kind in kinds() {
        take_kind(&mut out, &from, kind);
    }
    assert_eq!(out.library_keys(), from.library_keys());
    assert_eq!(out.library_ids, from.library_ids);
}

#[test]
fn every_kind_is_a_file_with_its_id_and_the_same_bytes_under_every_save() {
    let prj = with_every_kind();
    let mut files = storage::split(&prj).unwrap();
    extract(&mut files).unwrap();
    for (kind, keys) in prj.library_keys() {
        assert!(!keys.is_empty(), "{kind}");
        for key in keys {
            let id = prj.library_id(kind, key);
            // The one item of a kind keeps the derived ID: two branches that add it agree on it.
            let one = Project::ONE_ITEM_KINDS.contains(&kind);
            assert!(if one { id == Project::derived_library_id(kind, key) } else { crate::uuid::is_v7(&id) }, "{kind} {key}: {id}");
        }
        let envelope = envelope_of(&files, kind);
        assert_eq!(envelope.id, prj.library_id(kind, &envelope.key), "{kind}");
    }
    // The ids are in the library files, not in the index; the items are out of their records.
    let index = std::str::from_utf8(&files[storage::INDEX]).unwrap();
    assert!(!index.contains("library_ids") && !index.contains("\"LY1\""), "{index}");
    assert!(!files.contains_key("data/page_templates.json"));
    let db = std::str::from_utf8(&files["data/property_db.json"]).unwrap();
    assert!(!db.contains("user.fn") && !db.contains("user.p") && !db.contains("colours"), "{db}");
    // Read back: the same project, and a second save gives the same bytes.
    let mut back: Files = files.iter().filter(|(p, _)| !is_file(p)).map(|(p, c)| (p.clone(), c.clone())).collect();
    restore(&mut back, &library_of(&files)).unwrap();
    let read = storage::join(&back).unwrap().0;
    assert!(read == prj);
    let mut again = storage::split(&read).unwrap();
    extract(&mut again).unwrap();
    assert_eq!(again, files);
}

#[test]
fn a_renamed_item_keeps_its_id_in_its_new_file() {
    let mut prj = with_every_kind();
    let (was, before) = (prj.clone(), prj.library_ids.clone());
    prj.forms.title_blocks.iter_mut().find(|f| f.name == "TB").unwrap().name = "TB new".into();
    prj.layers[0].name = "LY2".into();
    let number = prj.parts[0].number.clone();
    prj.parts[0].number.push_str("-B");
    prj.follow_library_ids(&was);
    assert_eq!(prj.library_ids["title_block"]["TB new"], before["title_block"]["TB"]);
    assert_eq!(prj.library_ids["layer"]["LY2"], before["layer"]["LY1"]);
    assert_eq!(prj.library_ids["part"][&format!("{number}-B")], before["part"][&number]);
    assert!(!prj.library_ids["title_block"].contains_key("TB"));
    let mut files = storage::split(&prj).unwrap();
    extract(&mut files).unwrap();
    let file = format!("library/general/title_block/{}.json", storage::file_stem("TB new"));
    let envelope: Envelope = serde_json::from_slice(&files[&file]).unwrap();
    assert_eq!((envelope.key.as_str(), envelope.id.as_str()), ("TB new", before["title_block"]["TB"].as_str()));
    assert!(!files.contains_key(&format!("library/general/title_block/{}.json", storage::file_stem("TB"))));
}

#[test]
fn a_new_item_gets_a_new_id_and_a_shared_id_stays_with_one_item() {
    let mut prj = with_every_kind();
    let was = prj.clone();
    prj.layers.push(serde_json::from_str(r#"{"name": "LY9"}"#).unwrap());
    prj.forms.title_blocks.push(crate::model::forms::Form { name: "TB2".into(), ..Default::default() });
    prj.follow_library_ids(&was);
    let (l9, tb2) = (prj.library_ids["layer"]["LY9"].clone(), prj.library_ids["title_block"]["TB2"].clone());
    assert!(crate::uuid::is_v7(&l9) && l9 != tb2);
    // A copied item file names the id of its original: the copy gets an id of its own.
    let tb = prj.library_ids["title_block"]["TB"].clone();
    prj.library_ids.get_mut("title_block").unwrap().insert("TB2".into(), tb.clone());
    let was = prj.clone();
    prj.sync_library_ids(&was);
    let ids = &prj.library_ids["title_block"];
    assert_eq!(ids["TB"], tb);
    assert!(ids["TB2"] != tb && crate::uuid::is_v7(&ids["TB2"]));
}

/// The file of an item as version 1 wrote it: the id derived from standard, kind and key.
#[test]
fn an_item_file_of_version_1_keeps_its_derived_id_through_a_rename() {
    let mut prj = with_every_kind();
    prj.library_ids.clear();
    let mut files = storage::split(&prj).unwrap();
    extract(&mut files).unwrap();
    let path = format!("library/general/title_block/{}.json", storage::file_stem("TB"));
    let derived = derived_id(&KINDS[2], "TB");
    assert_eq!(derived.len(), 32);
    let envelope: Envelope = serde_json::from_slice(&files[&path]).unwrap();
    assert_eq!(envelope.id, derived);
    let mut back: Files = files.iter().filter(|(p, _)| !is_file(p)).map(|(p, c)| (p.clone(), c.clone())).collect();
    restore(&mut back, &library_of(&files)).unwrap();
    let read = storage::join(&back).unwrap().0;
    // Read: the project keeps no id for it, and the files stay as they are under a save.
    assert!(read.library_ids.is_empty());
    let mut again = storage::split(&read).unwrap();
    extract(&mut again).unwrap();
    assert_eq!(again, files);
    // A rename keeps the derived id; an item added gets a UUIDv7; the files of the others stay.
    let mut edited = read.clone();
    edited.forms.title_blocks.iter_mut().find(|f| f.name == "TB").unwrap().name = "TB new".into();
    edited.layers.push(serde_json::from_str(r#"{"name": "LY9"}"#).unwrap());
    edited.follow_library_ids(&read);
    assert_eq!(edited.library_ids["title_block"]["TB new"], derived);
    assert!(crate::uuid::is_v7(&edited.library_ids["layer"]["LY9"]));
    assert_eq!(edited.library_ids.values().map(BTreeMap::len).sum::<usize>(), 2, "{:?}", edited.library_ids);
    let mut written = storage::split(&edited).unwrap();
    extract(&mut written).unwrap();
    let renamed = format!("library/general/title_block/{}.json", storage::file_stem("TB new"));
    assert!(std::str::from_utf8(&written[&renamed]).unwrap().contains(&derived) && !written.contains_key(&path));
    assert!(written.contains_key(&format!("library/general/layer/{}.json", storage::file_stem("LY9"))));
    let others: Vec<&String> = files.keys().filter(|p| is_file(p) && !p.ends_with(".order.json") && **p != path).collect();
    assert!(others.len() > 10);
    for p in others {
        assert_eq!(written.get(p), files.get(p), "{p}");
    }
}

#[test]
fn a_reorder_of_the_items_gives_no_ids() {
    let mut prj = with_every_kind();
    prj.library_ids.clear();
    let mut edited = prj.clone();
    edited.parts.reverse();
    edited.forms.title_blocks.reverse();
    assert!(edited.parts.len() > 1 && edited.library_keys() != prj.library_keys());
    edited.follow_library_ids(&prj);
    assert!(edited.library_ids.is_empty(), "{:?}", edited.library_ids);
}

#[test]
fn the_ids_of_a_kind_left_in_its_record_stay_in_the_index() {
    let mut prj = with_every_kind();
    let was = prj.clone();
    prj.layout.macros.push(serde_json::from_str(r#"{"name": "M1"}"#).unwrap());
    prj.forms.title_blocks.push(crate::model::forms::Form { name: String::new(), ..Default::default() });
    prj.follow_library_ids(&was);
    let (m1, tb) = (prj.library_ids["macro"]["M1"].clone(), prj.library_ids["title_block"]["TB"].clone());
    assert!(crate::uuid::is_v7(&m1) && crate::uuid::is_v7(&tb));
    let mut files = storage::split(&prj).unwrap();
    extract(&mut files).unwrap();
    assert!(!files.keys().any(|p| p.starts_with("library/general/macro/") || p.starts_with("library/general/title_block/")));
    let index = std::str::from_utf8(&files[storage::INDEX]).unwrap();
    assert!(index.contains(&m1) && index.contains(&tb) && !index.contains(&prj.library_ids["layer"]["LY1"]), "{index}");
    // Read back and saved again: the same ids, the same files.
    let mut back: Files = files.iter().filter(|(p, _)| !is_file(p)).map(|(p, c)| (p.clone(), c.clone())).collect();
    restore(&mut back, &library_of(&files)).unwrap();
    let read = storage::join(&back).unwrap().0;
    assert_eq!(read.library_ids, prj.library_ids);
    let mut again = storage::split(&read).unwrap();
    extract(&mut again).unwrap();
    assert_eq!(again, files);
    // A commit without the record of the kind: its ids stay in the index unless the folder has its files.
    let mut some = storage::split(&prj).unwrap();
    some.remove("data/layout.json");
    extract_with(&mut some, |_| false).unwrap();
    assert!(std::str::from_utf8(&some[storage::INDEX]).unwrap().contains(&m1));
    let mut some = storage::split(&prj).unwrap();
    some.remove("data/layout.json");
    extract_with(&mut some, |dir| dir.ends_with("/macro/")).unwrap();
    assert!(!std::str::from_utf8(&some[storage::INDEX]).unwrap().contains(&m1));
}

#[test]
fn the_ids_of_parts_kept_in_one_record_stay_in_the_index() {
    let mut prj = with_every_kind();
    let repeated = prj.parts[0].clone();
    prj.parts.push(repeated);
    let id = prj.library_ids["part"][&prj.parts[1].number].clone();
    let mut files = storage::split(&prj).unwrap();
    assert!(files.contains_key("data/parts.json"));
    extract(&mut files).unwrap();
    assert!(!files.keys().any(|p| p.starts_with("library/general/part/")));
    assert!(std::str::from_utf8(&files[storage::INDEX]).unwrap().contains(&id));
    let mut back: Files = files.iter().filter(|(p, _)| !is_file(p)).map(|(p, c)| (p.clone(), c.clone())).collect();
    restore(&mut back, &library_of(&files)).unwrap();
    let read = storage::join(&back).unwrap().0;
    assert_eq!(read.library_ids, prj.library_ids);
    // A commit without the parts: their ids stay in the index unless the folder has their files.
    let mut some = storage::split(&prj).unwrap();
    some.remove("data/parts.json");
    extract_with(&mut some, |_| false).unwrap();
    assert!(std::str::from_utf8(&some[storage::INDEX]).unwrap().contains(&id));
}

/// The project read from `files` with a copy of the file of the title block `TB` whose item is named `TB copy`.
fn with_a_copy(files: &Files) -> Project {
    let path = format!("library/general/title_block/{}.json", storage::file_stem("TB"));
    let mut envelope: serde_json::Value = serde_json::from_slice(&files[&path]).unwrap();
    envelope["item"]["name"] = "TB copy".into();
    let mut library = library_of(files);
    library.insert(format!("library/general/title_block/{}.json", storage::file_stem("TB copy")), serde_json::to_vec(&envelope).unwrap());
    let mut back: Files = files.iter().filter(|(p, _)| !is_file(p)).map(|(p, c)| (p.clone(), c.clone())).collect();
    restore(&mut back, &library).unwrap();
    storage::join(&back).unwrap().0
}

#[test]
fn a_copied_item_file_does_not_take_over_the_id_of_its_original() {
    // With an id of its own.
    let prj = with_every_kind();
    let mut files = storage::split(&prj).unwrap();
    extract(&mut files).unwrap();
    let read = with_a_copy(&files);
    let id = &prj.library_ids["title_block"]["TB"];
    assert_eq!(&read.library_id("title_block", "TB"), id);
    assert_ne!(&read.library_id("title_block", "TB copy"), id);
    // With the derived id of version 1.
    let mut prj = with_every_kind();
    prj.library_ids.clear();
    let mut files = storage::split(&prj).unwrap();
    extract(&mut files).unwrap();
    let read = with_a_copy(&files);
    assert!(read.library_ids.is_empty(), "{:?}", read.library_ids);
    assert_ne!(read.library_id("title_block", "TB copy"), read.library_id("title_block", "TB"));
    // Two files of their own keys that name one id (a merge): one of them keeps it.
    let mut prj = with_every_kind();
    let was = prj.clone();
    prj.forms.title_blocks.push(crate::model::forms::Form { name: "TB2".into(), ..Default::default() });
    prj.follow_library_ids(&was);
    let tb = prj.library_ids["title_block"]["TB"].clone();
    let mut files = storage::split(&prj).unwrap();
    extract(&mut files).unwrap();
    let second = format!("library/general/title_block/{}.json", storage::file_stem("TB2"));
    let text = String::from_utf8(files[&second].clone()).unwrap().replace(&prj.library_ids["title_block"]["TB2"], &tb);
    files.insert(second, text.into_bytes());
    let mut back: Files = files.iter().filter(|(p, _)| !is_file(p)).map(|(p, c)| (p.clone(), c.clone())).collect();
    restore(&mut back, &library_of(&files)).unwrap();
    let read = storage::join(&back).unwrap().0;
    let (one, two) = (read.library_id("title_block", "TB"), read.library_id("title_block", "TB2"));
    assert!(one != two && (one == tb || two == tb), "{one} {two}");
}

#[test]
fn a_project_never_edited_is_written_with_derived_ids_and_the_same_bytes() {
    let mut prj = with_every_kind();
    prj.library_ids.clear();
    let mut files = storage::split(&prj).unwrap();
    extract(&mut files).unwrap();
    assert_eq!(envelope_of(&files, "layer").id, derived_id(&KINDS[11], "LY1"));
    let mut back: Files = files.iter().filter(|(p, _)| !is_file(p)).map(|(p, c)| (p.clone(), c.clone())).collect();
    restore(&mut back, &library_of(&files)).unwrap();
    let read = storage::join(&back).unwrap().0;
    assert!(read == prj && read.library_ids.is_empty());
    let mut again = storage::split(&read).unwrap();
    extract(&mut again).unwrap();
    assert_eq!(again, files);
}

#[test]
fn an_item_is_named_by_its_name_or_else_by_its_key() {
    let mut files = Files::new();
    files.insert("data/parts/_/P1.json".into(), br#"{"number":"P1","name":"Relay","data":{"a":[1,2]}}"#.to_vec());
    files.insert("data/parts/_/P2.json".into(), br#"{"number":"P2","name":7}"#.to_vec());
    files.insert("data/parts/_/P3.json".into(), br#"{"number":4}"#.to_vec());
    extract(&mut files).unwrap();
    let name = |stem: &str| serde_json::from_slice::<serde_json::Value>(&files[&format!("library/general/part/{stem}.json")]).unwrap()["name"].clone();
    assert_eq!((name("_/P1"), name("_/P2")), ("Relay".into(), "P2".into()));
    // Without a key that is a text the item stays where it was.
    assert!(files.contains_key("data/parts/_/P3.json"));
}

#[test]
fn the_library_file_of_a_part_has_the_name_of_its_part_file_and_holds_it() {
    let prj = storage::with_odd_parts(demo_project());
    let files = storage::split(&prj).unwrap();
    let mut moved = files.clone();
    extract(&mut moved).unwrap();
    for part in &prj.parts {
        let stem = storage::part_file::stem(&part.number);
        let envelope: Envelope = serde_json::from_slice(&moved[&format!("library/general/part/{stem}.json")]).unwrap();
        // The key is the exact number, the item the part file byte for byte.
        assert_eq!(envelope.key, part.number);
        assert_eq!(canonical(&envelope.item).unwrap(), files[&format!("data/parts/{stem}.json")], "{stem}");
    }
    assert_eq!(moved["library/general/part.order.json"], files["data/parts/order.json"]);
    let mut back: Files = moved.iter().filter(|(p, _)| !is_file(p)).map(|(p, c)| (p.clone(), c.clone())).collect();
    restore(&mut back, &library_of(&moved)).unwrap();
    assert!(storage::join(&back).unwrap().0 == prj);
}

#[test]
fn library_files_of_parts_by_their_older_names_are_read() {
    // A folder of layout 8 named the library file of a part as its record file of split layout 5.
    let prj = storage::with_odd_parts(demo_project());
    let old = layout_8_files(&prj);
    let part = &prj.parts[0].number;
    let name = storage::old_part_path(part).rsplit('/').next().unwrap().to_string();
    assert!(old.contains_key(&format!("library/general/part/{name}")));
    let mut back: Files = old.iter().filter(|(p, _)| !is_file(p)).map(|(p, c)| (p.clone(), c.clone())).collect();
    restore(&mut back, &library_of(&old)).unwrap();
    assert!(storage::join(&back).unwrap().0 == prj);
    // A save that writes the parts takes the files of the older names away.
    let mut new = storage::split(&prj).unwrap();
    let changed = new.clone();
    extract(&mut new).unwrap();
    let gone = stale(&new, &changed, &BTreeSet::new(), old.keys());
    assert!(gone.contains(&format!("library/general/part/{name}")) && gone.iter().all(|p| p.starts_with("library/general/part/")), "{gone:?}");
    assert_eq!(gone.len(), prj.parts.len());
    // Removed records name the library file of their part.
    let removed = BTreeSet::from([format!("data/parts/{}.json", storage::part_file::stem(part))]);
    assert_eq!(removals(&removed), BTreeSet::from([format!("library/general/part/{}.json", storage::part_file::stem(part))]));
}

#[test]
fn the_further_kinds_are_files_of_their_own_that_leave_their_records() {
    let prj = with_every_kind();
    let mut files = storage::split(&prj).unwrap();
    extract(&mut files).unwrap();
    let envelope = |kind: &str, key: &str| -> Envelope { serde_json::from_slice(files.get(&item_path(kind, key)).unwrap_or_else(|| panic!("{kind} {key}"))).unwrap() };
    // The form of a report kind is keyed by its report, the plot style table and the dictionary by `project`.
    for (kind, key, holds) in [("report_form", "parts_list", "Parts"), ("rule_set", "Plant rules", "Plant rules"), ("plot_style_table", "project", "Thin"), ("dictionary", "project", "Motor")] {
        let envelope = envelope(kind, key);
        assert_eq!((envelope.kind.as_str(), envelope.key.as_str(), envelope.name.as_str()), (kind, key, key));
        assert_eq!(envelope.id, prj.library_id(kind, key));
        assert!(envelope.item.get().contains(holds), "{kind}: {}", envelope.item.get());
    }
    // A map and a single value have no order; the rule sets have theirs.
    assert!(files.contains_key("library/general/rule_set.order.json"));
    assert!(!files.contains_key("library/general/report_form.order.json") && !files.contains_key("library/general/dictionary.order.json"));
    let text = |path: &str| String::from_utf8(files.get(path).cloned().unwrap_or_default()).unwrap();
    assert!(!text("data/forms.json").contains("\"reports\""), "{}", text("data/forms.json"));
    assert!(!text("data/electrical.json").contains("Plant rules"));
    assert!(!text("data/languages.json").contains("Motor"));
    assert!(!text(storage::INDEX).contains("plot_table"));
}

#[test]
fn a_renamed_rule_set_or_report_form_keeps_its_id_in_its_new_file() {
    use crate::model::ReportId;
    let mut prj = with_every_kind();
    let (was, before) = (prj.clone(), prj.library_ids.clone());
    prj.electrical.rule_sets.iter_mut().find(|r| r.name == "Plant rules").unwrap().name = "Site rules".into();
    let form = prj.forms.reports.remove(&ReportId::new("parts_list")).unwrap();
    prj.forms.reports.insert(ReportId::new("user_parts"), form);
    // The single items keep theirs under an edit of their content.
    prj.languages.dictionary.insert("Pump".into(), BTreeMap::from([("de".to_string(), "Pumpe".to_string())]));
    prj.plot_table.as_mut().unwrap().styles[0].screen = 50;
    prj.follow_library_ids(&was);
    assert_eq!(prj.library_ids["rule_set"]["Site rules"], before["rule_set"]["Plant rules"]);
    assert_eq!(prj.library_ids["report_form"]["user_parts"], before["report_form"]["parts_list"]);
    for kind in Project::ONE_ITEM_KINDS {
        assert!(!prj.library_ids.contains_key(kind) && !before.contains_key(kind), "{kind}");
    }
    let mut files = storage::split(&prj).unwrap();
    extract(&mut files).unwrap();
    for (kind, key, was) in [("rule_set", "Site rules", "Plant rules"), ("report_form", "user_parts", "parts_list")] {
        let envelope: Envelope = serde_json::from_slice(&files[&item_path(kind, key)]).unwrap();
        assert_eq!((envelope.key.as_str(), &envelope.id), (key, &before[kind][was]));
        assert!(!files.contains_key(&item_path(kind, was)), "{kind}");
    }
    // Read back: the new keys with their ids, the same files under a second save.
    let mut back: Files = files.iter().filter(|(p, _)| !is_file(p)).map(|(p, c)| (p.clone(), c.clone())).collect();
    restore(&mut back, &library_of(&files)).unwrap();
    let read = storage::join(&back).unwrap().0;
    assert!(read == prj);
    let mut again = storage::split(&read).unwrap();
    extract(&mut again).unwrap();
    assert_eq!(again, files);
}

#[test]
fn a_copied_file_of_a_report_form_or_the_dictionary_does_not_replace_the_item_of_its_key() {
    let prj = with_every_kind();
    let mut files = storage::split(&prj).unwrap();
    extract(&mut files).unwrap();
    let mut library = library_of(&files);
    // Copies that name the key of their original, with other content.
    for (kind, key, field, value) in [("report_form", "parts_list", "title", "Copy"), ("dictionary", "project", "Copy", "x")] {
        let mut envelope: serde_json::Value = serde_json::from_slice(&files[&item_path(kind, key)]).unwrap();
        envelope["item"][field] = value.into();
        // Before the file of the key in the order of the paths, and after it.
        for copy in ["a copy", "z copy"] {
            library.insert(item_path(kind, copy), serde_json::to_vec(&envelope).unwrap());
        }
    }
    let mut back: Files = files.iter().filter(|(p, _)| !is_file(p)).map(|(p, c)| (p.clone(), c.clone())).collect();
    restore(&mut back, &library).unwrap();
    let read = storage::join(&back).unwrap().0;
    assert!(read.forms.reports == prj.forms.reports && read.languages.dictionary == prj.languages.dictionary);
    assert_eq!(read.library_ids, prj.library_ids);
}

#[test]
fn a_map_with_an_empty_key_and_an_empty_single_item_stay_in_their_records() {
    let mut files = Files::new();
    files.insert("data/forms.json".into(), br#"{"reports": {"a": {"title": "A"}, "": {"title": "none"}}}"#.to_vec());
    files.insert("data/languages.json".into(), br#"{"source": "en", "dictionary": {}}"#.to_vec());
    let before = files.clone();
    extract(&mut files).unwrap();
    assert!(!files.keys().any(|p| is_file(p)), "{:?}", files.keys().collect::<Vec<_>>());
    assert_eq!(files, before);
}

#[test]
fn the_files_of_layout_9_hold_the_further_kinds_in_their_records() {
    let prj = with_every_kind();
    let old = layout_9_files(&prj);
    assert!(old.keys().any(|p| p.starts_with("library/general/part/")));
    assert!(!old.keys().any(|p| KINDS[FIRST_KINDS..].iter().any(|k| p.starts_with(&item_dir(k)))));
    assert!(std::str::from_utf8(&old["data/languages.json"]).unwrap().contains("Motor"));
    // Read back: the project without ids of the further kinds, written with their derived ids.
    let mut back: Files = old.iter().filter(|(p, _)| !is_file(p)).map(|(p, c)| (p.clone(), c.clone())).collect();
    restore(&mut back, &library_of(&old)).unwrap();
    let read = storage::join(&back).unwrap().0;
    let mut without = prj.clone();
    for kind in &KINDS[FIRST_KINDS..] {
        without.library_ids.remove(kind.name);
    }
    assert!(read == without);
    let mut new = storage::split(&read).unwrap();
    extract(&mut new).unwrap();
    let dictionary: Envelope = serde_json::from_slice(&new[&item_path("dictionary", "project")]).unwrap();
    assert_eq!(dictionary.id, derived_id(&KINDS[15], "project"));
}

/// The files of `prj` as a project folder holds them, read back with the record files changed by `edit`.
fn read_with_records(prj: &Project, edit: impl FnOnce(&mut Files)) -> Result<Project, String> {
    read_with_library(prj, |files, _| edit(files))
}

/// [`read_with_records`] with the library files given to `edit` too.
fn read_with_library(prj: &Project, edit: impl FnOnce(&mut Files, &Files)) -> Result<Project, String> {
    let mut files = storage::split(prj).unwrap();
    extract(&mut files).unwrap();
    let mut back: Files = files.iter().filter(|(p, _)| !is_file(p)).map(|(p, c)| (p.clone(), c.clone())).collect();
    let library = library_of(&files);
    edit(&mut back, &library);
    restore(&mut back, &library)?;
    Ok(storage::join(&back).unwrap().0)
}

/// The item of the library file of `key` of `kind` in `library`, as JSON.
fn filed(library: &Files, kind: &str, key: &str) -> String {
    let envelope: Envelope = serde_json::from_slice(&library[&item_path(kind, key)]).unwrap();
    envelope.item.get().to_string()
}

/// Sets the field `field` of the record `file` to the JSON `value`.
fn set_field(files: &mut Files, file: &str, field: &str, value: &str) {
    let mut record: serde_json::Value = files.get(file).map(|c| serde_json::from_slice(c).unwrap()).unwrap_or_else(|| serde_json::json!({}));
    record[field] = serde_json::from_str(value).unwrap();
    files.insert(file.into(), serde_json::to_vec(&record).unwrap());
}

#[test]
fn items_a_record_still_holds_without_a_file_are_kept() {
    // A merge with a branch of layout 9 that added a report form, a rule set and a translation to the records.
    let prj = with_every_kind();
    // The items of the files are in the records too (a save that stopped after the library files).
    let read = read_with_library(&prj, |files, library| {
        let (form, rules) = (filed(library, "report_form", "parts_list"), filed(library, "rule_set", "Plant rules"));
        set_field(files, "data/forms.json", "reports", &format!(r#"{{"cable_overview": {{"title": "Cables"}}, "parts_list": {form}}}"#));
        set_field(files, "data/electrical.json", "rule_sets", &format!(r#"[{{"name": "Old rules"}}, {rules}]"#));
        set_field(files, "data/languages.json", "dictionary", r#"{"Pump": {"de": "Pumpe"}, "Motor": {"fr": "Moteur"}}"#);
    })
    .unwrap();
    // The items of the files are taken once; the others stay, after them.
    let mut expected = prj.clone();
    expected.forms.reports.insert(crate::model::ReportId::new("cable_overview"), crate::model::forms::ReportForm { title: "Cables".into(), ..Default::default() });
    expected.electrical.rule_sets.push(crate::model::rules::RuleSet { name: "Old rules".into(), ..Default::default() });
    expected.languages.dictionary.insert("Pump".into(), BTreeMap::from([("de".to_string(), "Pumpe".to_string())]));
    expected.languages.dictionary.get_mut("Motor").unwrap().insert("fr".into(), "Moteur".into());
    assert!(read.forms.reports == expected.forms.reports);
    assert!(read.electrical.rule_sets == expected.electrical.rule_sets, "{:?}", read.electrical.rule_sets);
    assert_eq!(read.languages.dictionary, expected.languages.dictionary);
    // The next save moves them into files of their own.
    let mut files = storage::split(&read).unwrap();
    extract(&mut files).unwrap();
    assert!(files.contains_key(&item_path("report_form", "cable_overview")) && files.contains_key(&item_path("rule_set", "Old rules")));
    assert!(!std::str::from_utf8(&files["data/languages.json"]).unwrap().contains("Pump"));
}

#[test]
fn a_single_item_the_record_holds_otherwise_than_its_file_is_a_conflict() {
    let prj = with_every_kind();
    // The same value in both (a save that stopped after the library files) is no conflict.
    let same = read_with_records(&prj, |files| set_field(files, "data/languages.json", "dictionary", r#"{"Motor": {"de": "Motor"}}"#)).unwrap();
    assert_eq!(same.languages.dictionary, prj.languages.dictionary);
    let err = read_with_records(&prj, |files| set_field(files, "data/languages.json", "dictionary", r#"{"Motor": {"de": "Elektromotor"}}"#)).unwrap_err();
    assert!(err.contains("data/languages.json: dictionary/Motor/de differs from library/general/dictionary/"), "{err}");
    let err = read_with_records(&prj, |files| {
        let mut index: serde_json::Value = serde_json::from_slice(&files[storage::INDEX]).unwrap();
        index["project"]["plot_table"] = serde_json::json!({"styles": []});
        files.insert(storage::INDEX.into(), serde_json::to_vec(&index).unwrap());
    })
    .unwrap_err();
    assert!(err.contains("project.json: project.plot_table.styles differs from library/general/plot_style_table/"), "{err}");
}

#[test]
fn an_item_of_a_list_or_a_map_the_record_holds_otherwise_than_its_file_is_a_conflict() {
    let prj = with_every_kind();
    let index_schemes = |files: &mut Files, schemes: serde_json::Value| {
        let mut index: serde_json::Value = serde_json::from_slice(&files[storage::INDEX]).unwrap();
        index["project"]["marking"]["schemes"] = schemes;
        files.insert(storage::INDEX.into(), serde_json::to_vec(&index).unwrap());
    };
    // A labeling scheme, a rule set and a report form of the same key that differ from their files.
    let err = read_with_records(&prj, |files| index_schemes(files, serde_json::json!([{"name": "Printer A", "separator": "|"}]))).unwrap_err();
    // Named as the folder names the record, the item as the merge driver names it.
    assert!(err.contains("project.json: project.marking.schemes[Printer A] differs from library/general/labeling_scheme/"), "{err}");
    let err = read_with_records(&prj, |files| set_field(files, "data/electrical.json", "rule_sets", r#"[{"name": "Plant rules", "description": "Old"}]"#)).unwrap_err();
    assert!(err.contains("data/electrical.json: rule_sets[Plant rules] differs from library/general/rule_set/"), "{err}");
    let err = read_with_records(&prj, |files| set_field(files, "data/forms.json", "reports", r#"{"parts_list": {"title": "Old"}}"#)).unwrap_err();
    assert!(err.contains("data/forms.json: reports/parts_list differs from library/general/report_form/"), "{err}");
    // The same item in both is no conflict.
    let same = read_with_library(&prj, |files, library| index_schemes(files, serde_json::from_str(&format!("[{}]", filed(library, "labeling_scheme", "Printer A"))).unwrap())).unwrap();
    assert_eq!(same.marking.schemes, prj.marking.schemes);
}

#[test]
fn rule_sets_of_a_repeated_name_stay_in_their_record_and_a_rename_through_it_keeps_the_id() {
    let mut prj = with_every_kind();
    let was = prj.clone();
    prj.electrical.rule_sets.push(crate::model::rules::RuleSet { name: "Other".into(), ..Default::default() });
    prj.follow_library_ids(&was);
    let (plant, other) = (prj.library_ids["rule_set"]["Plant rules"].clone(), prj.library_ids["rule_set"]["Other"].clone());
    // Typed over the name of the other: both share a key, the kind stays in its record and its IDs in the index.
    let was = prj.clone();
    prj.electrical.rule_sets[1].name = "Plant rules".into();
    prj.follow_library_ids(&was);
    let mut files = storage::split(&prj).unwrap();
    extract(&mut files).unwrap();
    assert!(!files.keys().any(|p| p.starts_with("library/general/rule_set")));
    let index = std::str::from_utf8(&files[storage::INDEX]).unwrap();
    assert!(index.contains(&plant) && index.contains(&other), "{index}");
    // Typed on: the rename keeps the ID of the rule set, which is a file again.
    let was = prj.clone();
    prj.electrical.rule_sets[1].name = "Plant rules 2".into();
    prj.follow_library_ids(&was);
    assert_eq!((&prj.library_ids["rule_set"]["Plant rules"], &prj.library_ids["rule_set"]["Plant rules 2"]), (&plant, &other));
    assert_eq!(prj.library_ids["rule_set"].len(), 2);
    let mut files = storage::split(&prj).unwrap();
    extract(&mut files).unwrap();
    let envelope: Envelope = serde_json::from_slice(&files[&item_path("rule_set", "Plant rules 2")]).unwrap();
    assert_eq!(envelope.id, other);
}

#[test]
fn while_a_name_stays_repeated_a_removed_rule_set_is_kept_for_one_edit_and_a_later_rename_keeps_its_id() {
    let mut prj = with_every_kind();
    let was = prj.clone();
    for name in ["Plant rules", "Third", "Fourth"] {
        prj.electrical.rule_sets.push(crate::model::rules::RuleSet { name: name.into(), ..Default::default() });
    }
    prj.follow_library_ids(&was);
    let fourth = prj.library_ids["rule_set"]["Fourth"].clone();
    let was = prj.clone();
    prj.electrical.rule_sets.retain(|r| r.name != "Third");
    prj.follow_library_ids(&was);
    // The repeated name stays; the next rename is one, and the removed rule set is gone.
    let was = prj.clone();
    prj.electrical.rule_sets.iter_mut().find(|r| r.name == "Fourth").unwrap().name = "Fifth".into();
    prj.follow_library_ids(&was);
    assert_eq!(prj.library_ids["rule_set"]["Fifth"], fourth);
    assert!(!prj.library_ids["rule_set"].contains_key("Third") && !prj.library_ids["rule_set"].contains_key("Fourth"), "{:?}", prj.library_ids["rule_set"]);
}

#[test]
fn the_files_of_layout_8_hold_no_library_files_of_the_further_kinds() {
    let prj = with_every_kind();
    let old = layout_8_files(&prj);
    assert!(!old.keys().any(|p| KINDS[FIRST_KINDS..].iter().any(|k| p.starts_with(&item_dir(k)) || *p == order_path(k))));
    assert!(std::str::from_utf8(&old[storage::INDEX]).unwrap().contains("plot_table"));
}

/// The marking settings `files` hold in their index, if any.
fn marking_of(files: &Files) -> Option<serde_json::Value> {
    let index: serde_json::Value = serde_json::from_slice(&files[storage::INDEX]).unwrap();
    index["project"].get("marking").cloned()
}

/// Whether the marking settings of `files` hold no labeling schemes.
fn no_schemes_in_the_index(files: &Files) -> bool {
    marking_of(files).is_none_or(|marking| marking.get("schemes").is_none())
}

#[test]
fn a_check_scheme_is_a_file_of_its_own_that_leaves_the_check_settings() {
    let prj = with_every_kind();
    let mut files = storage::split(&prj).unwrap();
    extract(&mut files).unwrap();
    let envelope: Envelope = serde_json::from_slice(&files[&item_path("check_scheme", "strict")]).unwrap();
    assert_eq!((envelope.kind.as_str(), envelope.key.as_str()), ("check_scheme", "strict"));
    assert_eq!(envelope.id, prj.library_id("check_scheme", "strict"));
    assert!(envelope.item.get().contains("Cables"), "{}", envelope.item.get());
    let order: Vec<String> = serde_json::from_slice(&files["library/general/check_scheme.order.json"]).unwrap();
    assert_eq!(order, ["strict", "loose"].map(storage::file_stem));
    let index: serde_json::Value = serde_json::from_slice(&files[storage::INDEX]).unwrap();
    let settings = &index["project"]["check_settings"];
    assert_eq!(settings["scheme"], "strict", "the project names its scheme in the index");
    assert!(settings.get("schemes").is_none(), "{settings}");
    let mut back: Files = files.iter().filter(|(p, _)| !is_file(p)).map(|(p, c)| (p.clone(), c.clone())).collect();
    restore(&mut back, &library_of(&files)).unwrap();
    let read = storage::join(&back).unwrap().0;
    assert_eq!(read.check_settings, prj.check_settings);
    assert_eq!(read.library_ids["check_scheme"], prj.library_ids["check_scheme"]);
}

#[test]
fn a_report_definition_is_a_file_of_its_own_that_leaves_the_forms() {
    let prj = with_every_kind();
    let mut files = storage::split(&prj).unwrap();
    extract(&mut files).unwrap();
    for (key, holds) in [("page_names", "page.name"), ("parts_by_number", "\"count\"")] {
        let envelope: Envelope = serde_json::from_slice(&files[&item_path("report_definition", key)]).unwrap();
        assert_eq!((envelope.kind.as_str(), envelope.key.as_str()), ("report_definition", key));
        assert_eq!(envelope.id, prj.library_id("report_definition", key));
        assert!(envelope.item.get().contains(holds), "{}", envelope.item.get());
    }
    let order: Vec<String> = serde_json::from_slice(&files["library/general/report_definition.order.json"]).unwrap();
    assert_eq!(order, ["page_names", "parts_by_number"].map(storage::file_stem));
    let forms = String::from_utf8_lossy(&files["data/forms.json"]);
    assert!(!forms.contains("report_defs"), "{forms}");
    // The files of layout 12 kept them in the forms, without IDs; they read the same.
    let old = layout_12_files(&prj);
    assert!(!old.keys().any(|p| p.starts_with("library/general/report_definition")));
    assert!(String::from_utf8_lossy(&old["data/forms.json"]).contains("parts_by_number"));
}

#[test]
fn a_view_definition_is_a_file_of_its_own_that_leaves_the_forms() {
    let prj = with_every_kind();
    let mut files = storage::split(&prj).unwrap();
    extract(&mut files).unwrap();
    for (key, holds) in [("devices_by_place", "device.location"), ("all_devices", "\"device\"")] {
        let envelope: Envelope = serde_json::from_slice(&files[&item_path("view_definition", key)]).unwrap();
        assert_eq!((envelope.kind.as_str(), envelope.key.as_str()), ("view_definition", key));
        assert_eq!(envelope.id, prj.library_id("view_definition", key));
        assert!(envelope.item.get().contains(holds), "{}", envelope.item.get());
    }
    let order: Vec<String> = serde_json::from_slice(&files["library/general/view_definition.order.json"]).unwrap();
    assert_eq!(order, ["devices_by_place", "all_devices"].map(storage::file_stem));
    let forms = String::from_utf8_lossy(&files["data/forms.json"]);
    assert!(!forms.contains("view_defs"), "{forms}");
}

#[test]
fn a_labeling_scheme_is_a_file_of_its_own_that_leaves_the_marking_settings() {
    let mut prj = with_every_kind();
    prj.marking.device_material = "OWN.MARK".into();
    prj.marking.scheme = "Printer B".into();
    let mut files = storage::split(&prj).unwrap();
    extract(&mut files).unwrap();
    for (key, holds) in [("Printer A", "\"count\""), ("Printer B", "\",\"")] {
        let envelope: Envelope = serde_json::from_slice(&files[&item_path("labeling_scheme", key)]).unwrap();
        assert_eq!((envelope.kind.as_str(), envelope.key.as_str(), envelope.name.as_str()), ("labeling_scheme", key, key));
        assert_eq!(envelope.id, prj.library_id("labeling_scheme", key));
        assert!(crate::uuid::is_v7(&envelope.id));
        assert!(envelope.item.get().contains(holds), "{}", envelope.item.get());
    }
    let order: Vec<String> = serde_json::from_slice(&files["library/general/labeling_scheme.order.json"]).unwrap();
    assert_eq!(order, ["Printer A", "Printer B"].map(storage::file_stem));
    // The other marking settings stay in the index, the schemes leave it.
    let marking = marking_of(&files).unwrap();
    assert_eq!((marking["device_material"].as_str(), marking["scheme"].as_str()), (Some("OWN.MARK"), Some("Printer B")));
    assert!(no_schemes_in_the_index(&files), "{marking}");
    // Read back: the same project, and a second save gives the same bytes.
    let mut back: Files = files.iter().filter(|(p, _)| !is_file(p)).map(|(p, c)| (p.clone(), c.clone())).collect();
    restore(&mut back, &library_of(&files)).unwrap();
    let read = storage::join(&back).unwrap().0;
    assert!(read == prj);
    let mut again = storage::split(&read).unwrap();
    extract(&mut again).unwrap();
    assert_eq!(again, files);
}

#[test]
fn labeling_schemes_of_marking_settings_at_their_defaults_read_back_as_they_were() {
    let mut prj = demo_project();
    prj.marking = Default::default();
    with_labeling_schemes(&mut prj);
    let mut files = storage::split(&prj).unwrap();
    assert!(marking_of(&files).is_some());
    extract(&mut files).unwrap();
    assert!(no_schemes_in_the_index(&files));
    let mut back: Files = files.iter().filter(|(p, _)| !is_file(p)).map(|(p, c)| (p.clone(), c.clone())).collect();
    restore(&mut back, &library_of(&files)).unwrap();
    let read = storage::join(&back).unwrap().0;
    assert!(read.marking == prj.marking && read == prj);
    let mut again = storage::split(&read).unwrap();
    extract(&mut again).unwrap();
    assert_eq!(again, files);
}

#[test]
fn a_renamed_labeling_scheme_keeps_its_id_in_its_new_file() {
    let mut prj = with_every_kind();
    let (was, before) = (prj.clone(), prj.library_ids.clone());
    prj.marking.schemes[0].name = "Printer C".into();
    prj.follow_library_ids(&was);
    assert_eq!(prj.library_ids["labeling_scheme"]["Printer C"], before["labeling_scheme"]["Printer A"]);
    let mut files = storage::split(&prj).unwrap();
    extract(&mut files).unwrap();
    let envelope: Envelope = serde_json::from_slice(&files[&item_path("labeling_scheme", "Printer C")]).unwrap();
    assert_eq!(envelope.id, before["labeling_scheme"]["Printer A"]);
    assert!(!files.contains_key(&item_path("labeling_scheme", "Printer A")));
    // The file of the other scheme stays as it was.
    let mut old = storage::split(&was).unwrap();
    extract(&mut old).unwrap();
    let other = item_path("labeling_scheme", "Printer B");
    assert_eq!(files[&other], old[&other]);
}

#[test]
fn labeling_schemes_of_a_repeated_name_stay_in_the_marking_settings_with_their_ids_in_the_index() {
    let mut prj = with_every_kind();
    let was = prj.clone();
    prj.marking.schemes[1].name = "Printer A".into();
    prj.follow_library_ids(&was);
    let mut files = storage::split(&prj).unwrap();
    extract(&mut files).unwrap();
    assert!(!files.keys().any(|p| p.starts_with("library/general/labeling_scheme")));
    assert_eq!(marking_of(&files).unwrap()["schemes"].as_array().map(Vec::len), Some(2));
    let index = std::str::from_utf8(&files[storage::INDEX]).unwrap();
    assert!(index.contains(&was.library_ids["labeling_scheme"]["Printer A"]), "{index}");
    let mut back: Files = files.iter().filter(|(p, _)| !is_file(p)).map(|(p, c)| (p.clone(), c.clone())).collect();
    restore(&mut back, &library_of(&files)).unwrap();
    let read = storage::join(&back).unwrap().0;
    assert!(read == prj);
    assert_eq!(read.library_ids, prj.library_ids);
}

#[test]
fn the_files_of_layout_10_hold_the_labeling_schemes_in_the_marking_settings() {
    let prj = with_every_kind();
    let old = layout_10_files(&prj);
    assert!(old.keys().any(|p| p.starts_with("library/general/dictionary/")));
    assert!(!old.keys().any(|p| p.starts_with("library/general/labeling_scheme")));
    assert_eq!(marking_of(&old).unwrap()["schemes"].as_array().map(Vec::len), Some(2));
    // Read back: the project without IDs of the schemes, written with their derived IDs.
    let mut back: Files = old.iter().filter(|(p, _)| !is_file(p)).map(|(p, c)| (p.clone(), c.clone())).collect();
    restore(&mut back, &library_of(&old)).unwrap();
    let read = storage::join(&back).unwrap().0;
    let mut without = prj.clone();
    // The report and view definitions of layouts 13 and 15 are in the forms of these files, without IDs too.
    without.library_ids.remove("labeling_scheme");
    without.library_ids.remove("page_type");
    without.library_ids.remove("report_definition");
    without.library_ids.remove("check_scheme");
    without.library_ids.remove("view_definition");
    assert!(read == without);
    let mut new = storage::split(&read).unwrap();
    extract(&mut new).unwrap();
    let envelope: Envelope = serde_json::from_slice(&new[&item_path("labeling_scheme", "Printer A")]).unwrap();
    assert_eq!(envelope.id, derived_id(&KINDS[16], "Printer A"));
    assert!(no_schemes_in_the_index(&new));
}

#[test]
fn labeling_schemes_the_marking_settings_still_hold_without_a_file_are_kept() {
    // A merge with a branch of layout 10 that added a scheme to the marking settings; one of the files
    // is there too, as its file holds it.
    let prj = with_every_kind();
    let read = read_with_library(&prj, |files, library| {
        let mut index: serde_json::Value = serde_json::from_slice(&files[storage::INDEX]).unwrap();
        let printer: serde_json::Value = serde_json::from_str(&filed(library, "labeling_scheme", "Printer A")).unwrap();
        index["project"]["marking"]["schemes"] = serde_json::json!([{"name": "Old printer"}, printer]);
        files.insert(storage::INDEX.into(), serde_json::to_vec(&index).unwrap());
    })
    .unwrap();
    // The schemes of the files are taken once; the others stay, after them.
    let names: Vec<&str> = read.marking.schemes.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Printer A", "Printer B", "Old printer"]);
    assert_eq!(read.marking.schemes[0], prj.marking.schemes[0]);
    // The next save moves them into files of their own.
    let mut files = storage::split(&read).unwrap();
    extract(&mut files).unwrap();
    assert!(files.contains_key(&item_path("labeling_scheme", "Old printer")));
    assert!(no_schemes_in_the_index(&files));
}

#[test]
fn every_example_with_the_later_kinds_reads_back_and_gives_the_same_files_under_a_repeated_save() {
    let projects = std::iter::once(demo_project()).chain(crate::sample::EXAMPLES.iter().map(|e| (e.build)()));
    for (n, mut prj) in projects.enumerate() {
        let was = prj.clone();
        with_further_kinds(&mut prj);
        with_labeling_schemes(&mut prj);
        prj.follow_library_ids(&was);
        let mut files = storage::split(&prj).unwrap();
        extract(&mut files).unwrap();
        for (kind, key) in [("labeling_scheme", "Printer A"), ("labeling_scheme", "Printer B"), ("report_form", "parts_list"), ("rule_set", "Plant rules"), ("dictionary", "project")] {
            assert!(files.contains_key(&item_path(kind, key)), "{n} {kind} {key}");
        }
        assert!(no_schemes_in_the_index(&files), "{n}");
        let mut back: Files = files.iter().filter(|(p, _)| !is_file(p)).map(|(p, c)| (p.clone(), c.clone())).collect();
        restore(&mut back, &library_of(&files)).unwrap();
        let read = storage::join(&back).unwrap().0;
        assert!(read == prj, "{n}");
        for _ in 0..2 {
            let mut again = storage::split(&read).unwrap();
            extract(&mut again).unwrap();
            assert!(again == files, "{n}: {:?}", again.iter().filter(|(p, c)| files.get(*p) != Some(c)).map(|(p, _)| p).collect::<Vec<_>>());
        }
    }
}

#[test]
fn a_save_names_its_library_and_the_labeling_schemes_it_moved_in_the_index() {
    let prj = with_every_kind();
    let mut files = storage::split(&prj).unwrap();
    extract(&mut files).unwrap();
    let index: serde_json::Value = serde_json::from_slice(&files[storage::INDEX]).unwrap();
    assert_eq!(index["library"], serde_json::json!(INDEX_LIBRARY));
    // The names only: the file stems follow from them.
    assert_eq!(index["filed"]["labeling_scheme"], serde_json::json!(["Printer A", "Printer B"]));
    // The files of layout 10 name neither.
    let old = layout_10_files(&prj);
    let index: serde_json::Value = serde_json::from_slice(&old[storage::INDEX]).unwrap();
    assert!(index.get("library").is_none() && index.get("filed").is_none(), "{index}");
}

#[test]
fn a_folder_of_layout_10_whose_upgrade_stopped_after_the_library_files_of_an_edited_item_reopens() {
    // The first save of this version after an edit: the library files are written, then it stops before the index.
    let prj = with_every_kind();
    let mut edited = prj.clone();
    edited.marking.schemes[0].separator = "|".into();
    edited.languages.dictionary.get_mut("Motor").unwrap().insert("de".into(), "Elektromotor".into());
    let mut files = layout_10_files(&prj);
    let mut saved = storage::split(&edited).unwrap();
    extract(&mut saved).unwrap();
    files.extend(library_of(&saved));
    // Reopened: the records of layout 10 hold the item otherwise than its new file, and the file wins.
    let mut back: Files = files.iter().filter(|(p, _)| !is_file(p)).map(|(p, c)| (p.clone(), c.clone())).collect();
    restore(&mut back, &library_of(&files)).unwrap();
    let read = storage::join(&back).unwrap().0;
    assert_eq!(read.marking.schemes, edited.marking.schemes);
    assert_eq!(read.languages.dictionary, edited.languages.dictionary);
    // The next save writes what the interrupted one would have.
    let mut again = storage::split(&read).unwrap();
    extract(&mut again).unwrap();
    assert_eq!(again[storage::INDEX], saved[storage::INDEX]);
    assert_eq!(library_of(&again), library_of(&saved));
}

#[test]
fn a_record_item_that_leaves_out_fields_at_their_defaults_is_the_item_of_its_file() {
    let mut prj = demo_project();
    prj.marking.schemes = vec![crate::model::marking::Scheme { name: "Plain".into(), ..Default::default() }];
    let read = |schemes: serde_json::Value| {
        read_with_records(&prj, |files| {
            let mut index: serde_json::Value = serde_json::from_slice(&files[storage::INDEX]).unwrap();
            index["project"]["marking"]["schemes"] = schemes;
            files.insert(storage::INDEX.into(), serde_json::to_vec(&index).unwrap());
        })
    };
    // The file writes every field out; the record leaves them out, or writes out one the file leaves out.
    for schemes in [serde_json::json!([{"name": "Plain"}]), serde_json::json!([{"name": "Plain", "categories": [], "bom": true}])] {
        let same = read(schemes).unwrap();
        assert_eq!(same.marking.schemes, prj.marking.schemes);
    }
    // A field that differs from its default still differs.
    let err = read(serde_json::json!([{"name": "Plain", "bom": false}])).unwrap_err();
    assert!(err.contains("project.marking.schemes[Plain] differs from library/general/labeling_scheme/"), "{err}");
}

/// The files of `prj` as this version saves them, read back with the index without the version of
/// the library files (a folder of layout 9 or 10) and with `edit` applied to the records.
fn read_unmarked(prj: &Project, edit: impl FnOnce(&mut Files)) -> Result<Project, String> {
    read_with_records(prj, |files| {
        let index = storage::index_unmarked(&files[storage::INDEX], 0).unwrap();
        files.insert(storage::INDEX.into(), index);
        edit(files);
    })
}

#[test]
fn a_single_item_the_record_holds_otherwise_beside_an_unmarked_index_takes_its_file() {
    // A folder of layout 9 whose upgrade stopped after the library file of an edited plot style table.
    let prj = with_every_kind();
    let read = read_unmarked(&prj, |files| {
        let mut index: serde_json::Value = serde_json::from_slice(&files[storage::INDEX]).unwrap();
        index["project"]["plot_table"] = serde_json::json!({"styles": []});
        files.insert(storage::INDEX.into(), serde_json::to_vec(&index).unwrap());
        set_field(files, "data/languages.json", "dictionary", r#"{"Motor": {"de": "Elektromotor"}, "Pump": {"de": "Pumpe"}}"#);
    })
    .unwrap();
    assert_eq!(read.plot_table, prj.plot_table);
    // A translation both hold is that of the file; one the record holds beyond it is taken, as for a list.
    assert_eq!(read.languages.dictionary["Motor"], prj.languages.dictionary["Motor"]);
    assert_eq!(read.languages.dictionary["Pump"]["de"], "Pumpe");
}

#[test]
fn beside_an_index_of_layout_12_only_a_report_definition_of_the_record_gives_way_to_its_file() {
    // The first save of layout 13 stopped after the library files: the index still names version 1.
    let prj = with_every_kind();
    let read = |edit: &dyn Fn(&mut Files)| {
        read_with_records(&prj, |files| {
            let index = storage::index_unmarked(&files[storage::INDEX], 1).unwrap();
            files.insert(storage::INDEX.into(), index);
            edit(files);
        })
    };
    let old = r#"[{"name": "page_names", "title": "Before the edit"}, {"name": "record_only"}]"#;
    let kept = read(&|files| set_field(files, "data/forms.json", "report_defs", old)).unwrap();
    let names: Vec<&str> = kept.forms.report_defs.iter().map(|d| d.name.as_str()).collect();
    assert_eq!(names, ["page_names", "parts_by_number", "record_only"]);
    assert_eq!(kept.forms.report_defs[..2], prj.forms.report_defs[..]);
    // The kinds that were files before are compared as in layout 11 and 12.
    let err = read(&|files| set_field(files, "data/electrical.json", "rule_sets", r#"[{"name": "Plant rules", "description": "Old"}]"#)).unwrap_err();
    assert!(err.contains("data/electrical.json: rule_sets[Plant rules] differs from library/general/rule_set/"), "{err}");
    // Beside an index of layout 13 the definition is a conflict too.
    let err = read_with_records(&prj, |files| set_field(files, "data/forms.json", "report_defs", old)).unwrap_err();
    assert!(err.contains("data/forms.json: report_defs[page_names] differs from library/general/report_definition/"), "{err}");
}

#[test]
fn page_templates_left_beside_an_index_this_version_wrote_take_their_files() {
    // A folder of layout 7 whose upgrade save of an edited page template wrote the index, then
    // stopped before it removed `data/page_templates.json` (a file held open, a crash).
    let prj = with_every_kind();
    let old = storage::split(&prj).unwrap()["data/page_templates.json"].clone();
    let mut edited = prj.clone();
    edited.page_templates[0].description = "Edited".into();
    let read = read_with_records(&edited, |files| {
        files.insert("data/page_templates.json".into(), old);
    })
    .unwrap();
    assert_eq!(read.page_templates, edited.page_templates);
}

#[test]
fn the_hash_of_an_item_does_not_change_with_key_order_or_blanks() {
    let a: Value = serde_json::from_str(r#"{"key": "K1", "pins": [1, 2.5, "x"], "body": {"w": 10, "h": null, "z": [{"b": true, "a": false}]}}"#).unwrap();
    let b: Value = serde_json::from_str("{\"body\":{\"z\":[{\"a\":false,\"b\":true}],\n\t\"h\":null,\"w\":10},\"pins\":[1,2.5,\"x\"],\"key\":\"K1\"}").unwrap();
    let hash = item_hash(&a);
    assert_eq!(hash, item_hash(&b));
    assert!(hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit()), "{hash}");
    // Any field, also inside, and the order of a list change it.
    for other in [
        r#"{"key": "K2", "pins": [1, 2.5, "x"], "body": {"w": 10, "h": null, "z": [{"b": true, "a": false}]}}"#,
        r#"{"key": "K1", "pins": [2.5, 1, "x"], "body": {"w": 10, "h": null, "z": [{"b": true, "a": false}]}}"#,
        r#"{"key": "K1", "pins": [1, 2.5, "x"], "body": {"w": 11, "h": null, "z": [{"b": true, "a": false}]}}"#,
        r#"{"key": "K1", "pins": [1, 2.5, "x"], "body": {"w": 10, "z": [{"b": true, "a": false}]}}"#,
        r#"{"key": "K1", "pins": [1, 2.5, "x"], "body": {"w": 10, "h": null, "z": [{"b": true, "a": true}]}}"#,
        r#"{"key": "K1", "pins": [1, 2.5, "x"], "body": {"w": 10, "h": null, "z": [{"b": true, "a": false}]}, "new": 0}"#,
    ] {
        assert_ne!(item_hash(&serde_json::from_str(other).unwrap()), hash, "{other}");
    }
}

/// The hash of the item `key` of `kind` among the items of `prj`.
fn hash_of(prj: &Project, kind: &str, key: &str) -> String {
    items(prj).unwrap().items.into_iter().find(|i| i.kind == kind && i.key == key).unwrap_or_else(|| panic!("no {kind} {key}")).hash
}

#[test]
fn every_kind_is_listed_with_the_id_and_hash_of_its_file() {
    let prj = with_every_kind();
    let listed = items(&prj).unwrap().items;
    let kinds: BTreeSet<&str> = listed.iter().map(|i| i.kind.as_str()).collect();
    assert_eq!(kinds, KINDS.iter().map(|k| k.name).collect());
    let mut files = storage::split(&prj).unwrap();
    extract(&mut files).unwrap();
    for item in &listed {
        assert_eq!(item.id, prj.library_id(&item.kind, &item.key), "{item:?}");
        let (path, content) = files.iter().filter(|(p, _)| p.starts_with(&format!("{DIR}/{STANDARD}/{}/", item.kind))).find(|(_, c)| serde_json::from_slice::<Value>(c).unwrap()["key"] == item.key.as_str()).unwrap();
        let file: Value = serde_json::from_slice(content).unwrap();
        assert_eq!(item_hash(&file["item"]), item.hash, "{path}");
    }
}

#[test]
fn the_hash_does_not_change_with_the_id_and_changes_with_the_content_and_a_rename() {
    let prj = with_every_kind();
    let (symbol, title_block) = (hash_of(&prj, "symbol", "user:x"), hash_of(&prj, "title_block", "TB"));
    // Another ID: the same hash.
    let mut other = prj.clone();
    other.library_ids.entry("symbol".into()).or_default().insert("user:x".into(), "0193a4c2-0000-7000-8000-000000000001".into());
    let item = items(&other).unwrap().items.into_iter().find(|i| i.key == "user:x").unwrap();
    assert_eq!((item.id.as_str(), item.hash), ("0193a4c2-0000-7000-8000-000000000001", symbol.clone()));
    // A field of the content.
    let mut edited = prj.clone();
    edited.symbols.iter_mut().find(|s| s.key == "user:x").unwrap().name = "Y".into();
    assert_ne!(hash_of(&edited, "symbol", "user:x"), symbol);
    edited.electrical.rule_sets.iter_mut().find(|r| r.name == "Plant rules").unwrap().active = false;
    assert_ne!(hash_of(&edited, "rule_set", "Plant rules"), hash_of(&prj, "rule_set", "Plant rules"));
    // A rename of a list kind and of a whole-file kind; the ID follows.
    let mut renamed = prj.clone();
    renamed.symbols.iter_mut().find(|s| s.key == "user:x").unwrap().key = "user:y".into();
    renamed.forms.title_blocks.iter_mut().find(|f| f.name == "TB").unwrap().name = "TB2".into();
    renamed.follow_library_ids(&prj);
    assert_ne!(hash_of(&renamed, "symbol", "user:y"), symbol);
    assert_ne!(hash_of(&renamed, "title_block", "TB2"), title_block);
    assert_eq!(renamed.library_id("symbol", "user:y"), prj.library_id("symbol", "user:x"));
    // Other items keep their hash.
    assert_eq!(hash_of(&renamed, "rule_set", "Plant rules"), hash_of(&prj, "rule_set", "Plant rules"));
}

#[test]
fn a_repeated_key_leaves_out_only_its_entries_and_the_others_keep_the_hash_of_their_own_file() {
    let mut prj = with_every_kind();
    prj.forms.title_blocks.push(crate::model::forms::Form { name: "Other".into(), ..Default::default() });
    prj.sync_library_ids(&Project::default());
    let before = items(&prj).unwrap();
    assert!(before.skipped.is_empty(), "{:?}", before.skipped);
    let mut repeated = prj.clone();
    repeated.forms.title_blocks.push(crate::model::forms::Form { name: "TB".into(), ..Default::default() });
    let part = repeated.parts[0].clone();
    repeated.parts.push(part.clone());
    // Both kinds stay in their records.
    let mut files = storage::split(&repeated).unwrap();
    extract(&mut files).unwrap();
    assert!(files.contains_key("data/parts.json") && !files.keys().any(|p| p.starts_with("library/general/part/") || p.starts_with("library/general/title_block/")));
    let after = items(&repeated).unwrap();
    let skipped: BTreeSet<(&str, &str, &str)> = after.skipped.iter().map(|s| (s.kind.as_str(), s.key.as_str(), s.reason)).collect();
    assert_eq!(skipped, BTreeSet::from([("part", part.number.as_str(), "repeated_key"), ("title_block", "TB", "repeated_key")]));
    assert_eq!(after.skipped.len(), 4);
    // The other entries of both kinds are listed with the ID and the hash they had in their own file.
    let others = |listed: &Items| -> Vec<Item> { listed.items.iter().filter(|i| (i.kind == "part" && i.key != part.number) || (i.kind == "title_block" && i.key != "TB")).cloned().collect() };
    let (was, now) = (others(&before), others(&after));
    assert!(was.iter().any(|i| i.kind == "part") && was.iter().any(|i| i.key == "Other"), "{was:?}");
    let sorted = |mut list: Vec<Item>| {
        list.sort_by(|a, b| (&a.kind, &a.key).cmp(&(&b.kind, &b.key)));
        list
    };
    assert_eq!(sorted(now), sorted(was));
    // The other kinds are as before.
    assert_eq!(after.items.iter().filter(|i| i.kind != "part" && i.kind != "title_block").collect::<Vec<_>>(), before.items.iter().filter(|i| i.kind != "part" && i.kind != "title_block").collect::<Vec<_>>());
}

#[test]
fn labeling_schemes_of_a_repeated_name_are_listed_from_the_marking_settings() {
    let mut prj = with_every_kind();
    prj.marking.schemes.push(crate::model::marking::Scheme { name: "Printer C".into(), ..Default::default() });
    prj.sync_library_ids(&Project::default());
    let before = hash_of(&prj, "labeling_scheme", "Printer C");
    let mut repeated = prj.clone();
    repeated.marking.schemes.push(repeated.marking.schemes[0].clone());
    // The schemes stay in the marking settings of the index.
    let mut files = storage::split(&repeated).unwrap();
    extract(&mut files).unwrap();
    assert!(!files.keys().any(|p| p.starts_with("library/general/labeling_scheme")));
    let listed = items(&repeated).unwrap();
    let skipped: Vec<(&str, &str, &str)> = listed.skipped.iter().map(|s| (s.kind.as_str(), s.key.as_str(), s.reason)).collect();
    assert_eq!(skipped, [("labeling_scheme", "Printer A", "repeated_key"), ("labeling_scheme", "Printer A", "repeated_key")]);
    // The others are listed with the hash of their own file.
    let schemes: Vec<&Item> = listed.items.iter().filter(|i| i.kind == "labeling_scheme").collect();
    assert_eq!(schemes.iter().map(|i| i.key.as_str()).collect::<Vec<_>>(), ["Printer B", "Printer C"]);
    assert_eq!(schemes[1].hash, before);
}

#[test]
fn the_normal_form_writes_whole_floats_as_integers_keeps_utf_8_and_sorts_keys_by_bytes() {
    let normal = |text: &str| {
        let mut out = String::new();
        normal_form(&serde_json::from_str(text).unwrap(), &mut out);
        out
    };
    assert_eq!(normal(r#"{"w": 60.0, "h": -2.0}"#), normal(r#"{"w": 60, "h": -2}"#));
    assert_eq!(normal(r#"{"w": 60.0, "h": -2.0}"#), r#"{"h":-2,"w":60}"#);
    assert_eq!(item_hash(&serde_json::from_str(r#"{"w": 60.0}"#).unwrap()), item_hash(&serde_json::from_str(r#"{"w": 60}"#).unwrap()));
    assert_eq!(normal(r#"{"name": "Größe ✓ \"x\"\n"}"#), "{\"name\":\"Größe ✓ \\\"x\\\"\\n\"}");
    // Small and large floats in their shortest form, as serde_json writes them.
    assert_eq!(normal(r#"[0.1, 2.5, -0.25]"#), "[0.1,2.5,-0.25]");
    let small: Value = serde_json::from_str("[1e-7, 1.5e300]").unwrap();
    assert_eq!(normal("[1e-7, 1.5e300]"), serde_json::to_string(&small).unwrap());
    assert!(!normal("[1e-7]").contains("0000"), "{}", normal("[1e-7]"));
    // Control characters: the short escapes, else lower-case \u00xx; DEL and "/" stay as they are.
    assert_eq!(normal(r#"["a\u0008\u000C\n\u0001\u001F\u007f/"]"#), "[\"a\\b\\f\\n\\u0001\\u001f\u{7f}/\"]");
    // By UTF-8 bytes: upper case before lower case, "é" after "z".
    assert_eq!(normal(r#"{"é": 1, "z": 2, "Z": 3, "a": 4}"#), "{\"Z\":3,\"a\":4,\"z\":2,\"é\":1}");
}

#[test]
fn the_items_of_the_library_records_alone_are_those_of_the_whole_project() {
    let prj = with_every_kind();
    let mut files = storage::split(&prj).unwrap();
    extract(&mut files).unwrap();
    assert_eq!(items(&prj).unwrap(), items_of(&files).unwrap());
    let only = storage::split_only(&prj, &record_fields()).unwrap();
    assert!(!only.keys().any(|p| p.starts_with("pages/")), "{:?}", only.keys().collect::<Vec<_>>());
}

#[test]
fn thousands_of_parts_with_one_repeated_number_are_listed_but_for_that_number() {
    let mut prj = with_every_kind();
    let part = prj.parts[0].clone();
    prj.parts = (0..4000).map(|i| crate::model::Part { number: format!("P-{i:05}"), ..part.clone() }).collect();
    prj.parts.push(crate::model::Part { number: "P-00007".into(), ..part });
    let listed = items(&prj).unwrap();
    assert_eq!(listed.items.iter().filter(|i| i.kind == "part").count(), 3999);
    assert_eq!(listed.skipped.iter().map(|s| (s.key.as_str(), s.reason)).collect::<Vec<_>>(), [("P-00007", "repeated_key"), ("P-00007", "repeated_key")]);
}

#[test]
fn a_symbol_with_an_empty_key_is_skipped() {
    let mut prj = with_every_kind();
    prj.symbols.push(crate::model::symlib::UserSymbol { key: String::new(), name: "Nameless".into(), ..Default::default() });
    let listed = items(&prj).unwrap();
    assert!(!listed.items.iter().any(|i| i.key.is_empty()), "{:?}", listed.items.iter().filter(|i| i.key.is_empty()).collect::<Vec<_>>());
    assert_eq!(listed.skipped, [Skipped { kind: "symbol".into(), key: String::new(), reason: "empty_key" }]);
    // The other symbol is still listed.
    assert!(listed.items.iter().any(|i| i.kind == "symbol" && i.key == "user:x"));
}

/// The numbers of the normal form as serde_json 1.0.154 (zmij) writes them: pinned, so that a
/// change of the formatter shows here and in the documented form (docs/plugins.md).
#[test]
fn the_normal_form_writes_numbers_in_the_documented_form() {
    let normal = |text: &str| {
        let mut out = String::new();
        normal_form(&serde_json::from_str(text).unwrap(), &mut out);
        out
    };
    for (text, written) in [
        ("1e21", "1e+21"),
        ("1e-7", "1e-7"),
        ("1.5e300", "1.5e+300"),
        ("-2.5e-10", "-2.5e-10"),
        ("0.00001", "0.00001"),
        ("0.1", "0.1"),
        ("123.456", "123.456"),
        ("1e16", "1e+16"),
        ("9007199254740994.0", "9007199254740994.0"),
        ("60.0", "60"),
        ("-0.0", "-0.0"),
        ("0.0", "0"),
        ("12345678901234567890", "12345678901234567890"),
        ("-9223372036854775808", "-9223372036854775808"),
        ("9007199254740993", "9007199254740993"),
    ] {
        assert_eq!(normal(&format!("[{text}]")), format!("[{written}]"), "{text}");
    }
    // -0.0 keeps its sign, so its hash is not that of 0.
    assert_ne!(item_hash(&serde_json::from_str("[-0.0]").unwrap()), item_hash(&serde_json::from_str("[0]").unwrap()));
}
