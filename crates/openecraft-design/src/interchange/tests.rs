use super::*;

fn record(foreign: &str, key: &str, fields: &[(&str, &str)]) -> Record {
    Record { kind: Kind::Device, foreign: foreign.into(), key: key.into(), fields: fields.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(), ..Default::default() }
}

fn incoming(records: Vec<Record>) -> Incoming {
    Incoming { system: "erp".into(), records, left_out: Vec::new() }
}

#[test]
fn a_second_import_matches_by_foreign_key_and_proposes_only_changes() {
    let mut prj = Project::default();
    let file = incoming(vec![record("4711", "-K1", &[("description", "Main contactor"), ("part", "3RT2015")]), record("4712", "-F1", &[("part", "5SY6"), ("colour", "grey")])]);
    let first = propose(&prj, &file).unwrap();
    assert_eq!(first.count(Action::Add), 2);
    assert_eq!(first.ignored, BTreeSet::from(["colour".to_string()]));
    apply(&mut prj, &first);
    let k1 = prj.device_id("-K1").unwrap();
    assert_eq!(prj.foreign_keys.object("erp", "4711"), Some(k1));
    assert_eq!(prj.devices.get("-K1").unwrap().parts[0].number, "3RT2015");

    let again = incoming(vec![record("4711", "-K1", &[("description", "Main contactor"), ("part", "3RT2016")]), record("4712", "-F1", &[("part", "5SY6")])]);
    let second = propose(&prj, &again).unwrap();
    assert!(second.rows.iter().all(|r| r.matched == Some(Matched::ForeignKey)), "{second:?}");
    assert_eq!(second.rows[0].changes, [FieldChange { field: "part".into(), old: "3RT2015".into(), new: "3RT2016".into(), conflict: false }]);
    assert_eq!(second.rows[1].action, Action::Unchanged);
    let before = prj.clone();
    apply(&mut prj, &second);
    assert_eq!(prj.devices.get("-K1").unwrap().parts[0].number, "3RT2016");
    assert_eq!(prj.foreign_keys, before.foreign_keys);
}

#[test]
fn a_device_found_by_its_tag_gets_the_foreign_key() {
    let mut prj = Project::default();
    prj.devices.entry("-K1".into()).or_default().description = "Old".into();
    prj.sync_device_ids();
    let p = propose(&prj, &incoming(vec![record("4711", "-K1", &[("description", "")])])).unwrap();
    assert_eq!((p.rows[0].matched, p.rows[0].action, p.rows[0].records_key), (Some(Matched::Key), Action::Unchanged, true), "an empty value keeps the filled one");
    assert!(p.changes_anything());
    apply(&mut prj, &p);
    assert_eq!(prj.foreign_keys.foreign("erp", prj.device_id("-K1").unwrap()), Some("4711"));
    assert_eq!(prj.devices.get("-K1").unwrap().description, "Old");
}

#[test]
fn what_cannot_be_matched_for_sure_is_listed_not_guessed() {
    let mut prj = Project::default();
    for tag in ["-K1", "-K2"] {
        prj.devices.entry(tag.into()).or_default();
    }
    prj.sync_device_ids();
    let k1 = prj.device_id("-K1").unwrap();
    prj.foreign_keys.put("erp", "4711", Some(k1));
    prj.foreign_keys.put("erp", "9", Some(999_999));
    let p = propose(&prj, &incoming(vec![
        // The ID belongs to -K1, the file calls it -K2: a rename is not guessed.
        record("4711", "-K2", &[]),
        // -K1 has another ID of the system already.
        record("5000", "-K1", &[]),
        record("", "-K3", &[]),
        record("", "-K3", &[]),
        // The object of the key was deleted.
        record("9", "-K9", &[]),
        record("1", "", &[]),
    ]))
    .unwrap();
    let actions: Vec<Action> = p.rows.iter().map(|r| r.action).collect();
    assert_eq!(actions, [Action::Ambiguous, Action::Ambiguous, Action::Add, Action::Ambiguous, Action::Ambiguous, Action::Ambiguous]);
    assert!(p.rows.iter().filter(|r| r.action == Action::Ambiguous).all(|r| !r.reason.is_empty() && r.object.is_none()));
    let before = prj.clone();
    apply(&mut prj, &p);
    assert!(prj.devices.get("-K3").is_some());
    assert_eq!(prj.foreign_keys, before.foreign_keys, "ambiguous rows record no key");
}

#[test]
fn a_tag_named_twice_is_ambiguous_the_second_time() {
    let mut prj = Project::default();
    prj.devices.entry("-K1".into()).or_default();
    prj.sync_device_ids();
    let p = propose(&prj, &incoming(vec![record("", "-K1", &[]), record("", "-K1", &[])])).unwrap();
    assert_eq!(p.rows[1].action, Action::Ambiguous);
    assert!(propose(&prj, &Incoming::default()).is_err(), "a system is needed");
}

#[test]
fn a_foreign_id_on_two_tags_is_ambiguous_the_second_time() {
    let mut prj = Project::default();
    prj.devices.entry("-K1".into()).or_default();
    prj.sync_device_ids();
    // A new device and one found by its tag: the second must not take the key of the first.
    for file in [vec![record("4711", "-K2", &[]), record("4711", "-K3", &[])], vec![record("4711", "-K1", &[]), record("4711", "-K2", &[])]] {
        let mut copy = prj.clone();
        let p = propose(&copy, &incoming(file)).unwrap();
        assert_eq!((p.rows[1].action, p.rows[1].records_key), (Action::Ambiguous, false), "{p:?}");
        assert!(!p.rows[1].reason.is_empty());
        apply(&mut copy, &p);
        let first = copy.device_id(&p.rows[0].key);
        assert!(first.is_some());
        assert_eq!(copy.foreign_keys.object("erp", "4711"), first, "the first record keeps the key");
        assert!(copy.devices.get(&p.rows[1].key).is_none(), "an ambiguous record adds nothing");
    }
}

#[test]
fn a_device_list_is_read_from_csv() {
    let csv = "\u{feff}BMK;ID;Description;Part;Colour\n-K1;4711;\"Main; contactor\";3RT2015;grey\n-F1;;Breaker;5SY6;\n";
    let inc = device_csv(csv, "erp").unwrap();
    assert_eq!(inc.records.len(), 2);
    let first = &inc.records[0];
    assert_eq!((first.foreign.as_str(), first.key.as_str()), ("4711", "-K1"));
    assert_eq!(first.fields, record("", "", &[("description", "Main; contactor"), ("part", "3RT2015"), ("colour", "grey")]).fields);
    assert_eq!(first.source.get("BMK").map(String::as_str), Some("-K1"), "every column as the file names it");
    assert_eq!(inc.records[1].foreign, "");
    let other = device_csv("name;part\nx;y\n", "erp").unwrap();
    assert!(propose(&Project::default(), &other).is_err(), "no tag column and no scheme");
}

#[test]
fn only_the_chosen_rows_are_applied() {
    let mut prj = Project::default();
    let file = incoming(vec![record("1", "-K1", &[("description", "One")]), record("2", "-K2", &[("description", "Two")]), record("", "", &[])]);
    let p = propose(&prj, &file).unwrap();
    let chosen = p.only(&BTreeSet::from(["-K2".to_string(), String::new()]));
    assert_eq!(chosen.rows.len(), 1, "the ambiguous row is never chosen");
    apply(&mut prj, &chosen);
    assert!(prj.devices.get("-K1").is_none());
    assert_eq!(prj.devices.get("-K2").unwrap().description, "Two");
    assert_eq!(prj.foreign_keys.object("erp", "1"), None);
    assert!(prj.foreign_keys.object("erp", "2").is_some());
}

fn scheme(missing: Missing) -> ImportScheme {
    use crate::model::integration::{ColumnMap, FieldMap};
    let col = |c: &str, convert: &str| ColumnMap { column: c.into(), convert: convert.into() };
    ImportScheme {
        name: "ERP".into(),
        system: "erp".into(),
        key: col("Kennzeichen", "trim|prefix:-"),
        id: col("Materialnr", ""),
        fields: vec![FieldMap { field: "description".into(), from: col("Bezeichnung", "") }, FieldMap { field: "part".into(), from: col("Artikel", "upper") }],
        missing,
    }
}

#[test]
fn a_scheme_reads_columns_of_other_names_with_their_conversion() {
    let csv = "Kennzeichen;Materialnr;Bezeichnung;Lager\nK1;100;Main contactor;A3\n-F1;101;Breaker;B1\n";
    let file = device_csv(csv, "csv").unwrap();
    let p = propose_with(&Project::default(), &file, Some(&scheme(Missing::Leave))).unwrap();
    assert_eq!((p.system.as_str(), p.scheme.as_str()), ("erp", "ERP"), "the scheme names the system");
    assert_eq!(p.rows.iter().map(|r| (r.key.as_str(), r.foreign.as_str())).collect::<Vec<_>>(), [("-K1", "100"), ("-F1", "101")]);
    assert_eq!(p.rows[0].changes, [FieldChange { field: "description".into(), old: String::new(), new: "Main contactor".into(), conflict: false }]);
    let status = |c: &str| p.columns.iter().find(|s| s.column == c).map(|s| s.status);
    assert_eq!((status("Kennzeichen"), status("Artikel"), status("Lager")), (Some(Status::Found), Some(Status::Missing), Some(Status::Ignored)));
    assert!(propose_with(&Project::default(), &device_csv("Tag;Part\n-K1;x\n", "csv").unwrap(), Some(&scheme(Missing::Leave))).is_err(), "the tag column is missing");
}

#[test]
fn conversions_and_schemes_are_checked() {
    assert_eq!(convert(" k1 ", "upper|prefix:-").unwrap(), "-K1");
    assert_eq!(convert("-K1", "prefix:-").unwrap(), "-K1", "a prefix it has already");
    assert_eq!(convert("=A1-K1", "strip:=A1|replace:K=Q|suffix:.1").unwrap(), "-Q1.1");
    assert_eq!(convert("", "prefix:-").unwrap(), "", "an empty value stays empty");
    assert!(convert("x", "reverse").is_err());
    let mut s = scheme(Missing::Leave);
    assert!(check_scheme(&s).is_ok());
    s.fields[0].field = "colour".into();
    assert!(check_scheme(&s).is_err(), "unknown field");
    let mut s = scheme(Missing::Leave);
    s.key.column.clear();
    assert!(check_scheme(&s).is_err(), "no tag column");
}

#[test]
fn a_device_the_file_no_longer_names_is_marked_or_proposed_for_deletion() {
    let mut prj = Project::default();
    let first = device_csv("Kennzeichen;Materialnr\n-K1;100\n-K2;101\n-X3;102\n", "csv").unwrap();
    let p = propose_with(&prj, &first, Some(&scheme(Missing::Leave))).unwrap();
    apply(&mut prj, &p);
    assert_eq!(prj.foreign_keys.of_system("erp").count(), 3);
    // -X3 is a terminal strip too: deleting its device row would delete nothing.
    prj.strips.entry("-X3".into()).or_default();
    prj.sync_device_ids();
    let second = device_csv("Kennzeichen;Materialnr\n-K1;100\n", "csv").unwrap();
    assert!(propose_with(&prj, &second, Some(&scheme(Missing::Leave))).unwrap().rows.len() == 1, "leave lists nothing");
    let marked = propose_with(&prj, &second, Some(&scheme(Missing::Mark))).unwrap();
    assert_eq!(marked.count(Action::Missing), 2);
    assert!(!marked.changes_anything());
    let p = propose_with(&prj, &second, Some(&scheme(Missing::Delete))).unwrap();
    let action = |t: &str| p.rows.iter().find(|r| r.key == t).map(|r| r.action);
    assert_eq!((action("-K2"), action("-X3")), (Some(Action::Delete), Some(Action::Missing)));
    let k2 = prj.device_id("-K2");
    apply(&mut prj, &p.only(&BTreeSet::from(["-K2".to_string(), "-X3".to_string()])));
    assert!(prj.devices.get("-K2").is_none() && prj.devices.get("-X3").is_some());
    assert_eq!(prj.foreign_keys.object("erp", "101"), k2, "the key stays: a later import says it was deleted");
    let again = propose_with(&prj, &device_csv("Kennzeichen;Materialnr\n-K2;101\n", "csv").unwrap(), Some(&scheme(Missing::Leave))).unwrap();
    assert_eq!(again.rows[0].action, Action::Ambiguous, "{again:?}");
}

#[test]
fn a_device_named_by_a_harness_or_a_field_accessory_is_not_deleted() {
    let mut prj = Project::default();
    let first = device_csv("Kennzeichen;Materialnr\n-K1;100\n-K2;101\n-K3;102\n-K4;103\n", "csv").unwrap();
    let proposal = propose_with(&prj, &first, Some(&scheme(Missing::Leave))).unwrap();
    apply(&mut prj, &proposal);
    // Only in the device list, but named by a harness and by a field accessory.
    prj.harnesses.push(crate::model::harness::Harness { connections: vec![["-K2:1".into(), "-K9:2".into()]], ..Default::default() });
    prj.field.accessories.push(crate::model::field::Accessory { at: "-K3".into(), ..Default::default() });
    prj.sync_device_ids();
    let p = propose_with(&prj, &device_csv("Kennzeichen;Materialnr\n-K1;100\n", "csv").unwrap(), Some(&scheme(Missing::Delete))).unwrap();
    let action = |t: &str| p.rows.iter().find(|r| r.key == t).map(|r| r.action);
    assert_eq!((action("-K2"), action("-K3"), action("-K4")), (Some(Action::Missing), Some(Action::Missing), Some(Action::Delete)), "{p:?}");
}

#[test]
fn a_scheme_is_stored_without_its_fields_without_a_column() {
    let mut prj = Project::default();
    let mut s = scheme(Missing::Leave);
    s.fields[0].from.column.clear();
    put_scheme(&mut prj, s).unwrap();
    let stored = &prj.integration.import_schemes[0];
    assert_eq!(stored.fields.iter().map(|f| f.field.as_str()).collect::<Vec<_>>(), ["part"]);
}

#[test]
fn a_device_list_edited_elsewhere_comes_back_by_the_ids_of_the_project() {
    let mut prj = Project::new_with_id();
    let first = device_csv("tag;id;description;part\n-K1;4711;Main contactor;3RT2015\n-F1;4712;Breaker;5SY6\n-Q1;;Switch;\n", "csv").unwrap();
    let proposal = propose(&prj, &first).unwrap();
    apply(&mut prj, &proposal);
    let (k1, f1) = (prj.device_id("-K1").unwrap(), prj.device_id("-F1").unwrap());
    // Exported with the GUIDs of the devices, or with the keys of another system.
    let list = device_list_csv(&prj, "");
    assert!(list.starts_with("tag;id;description;part\n-F1;") && list.contains(&format!("-K1;{};Main contactor;3RT2015\n", prj.guid(k1))), "{list}");
    assert!(device_list_csv(&prj, "csv").contains("-K1;4711;"));
    assert_eq!(device_list_csv(&prj, OWN), list);

    // Edited elsewhere: a description changed, then -F1 deleted here; a GUID of another project.
    let edited = list.replace("Main contactor", "Main contactor 24 V") + &format!("-X9;{};Other;\n", openecraft_model::objectid::guid("another", 7));
    prj.devices.remove("-F1");
    prj.sync_device_ids();
    let p = propose(&prj, &device_csv(&edited, OWN).unwrap()).unwrap();
    let row = |k: &str| p.rows.iter().find(|r| r.key == k).unwrap();
    assert_eq!((row("-K1").action, row("-K1").matched, row("-K1").object), (Action::Change, Some(Matched::ForeignKey), Some(k1)));
    assert!(row("-F1").action == Action::Ambiguous && row("-F1").reason.contains("deleted"), "{:?}", row("-F1"));
    assert_eq!(row("-X9").action, Action::Ambiguous, "an ID of another project is not taken");
    assert!(p.rows.iter().all(|r| !r.records_key), "the own IDs are no keys to record");
    let keys = prj.foreign_keys.clone();
    apply(&mut prj, &p);
    assert_eq!(prj.devices.get("-K1").unwrap().description, "Main contactor 24 V");
    assert!(prj.devices.get("-F1").is_none() && prj.foreign_keys == keys && prj.device_id("-F1").is_none_or(|id| id != f1));

    // A device drawn without data of its own is listed too; its unchanged row adds none.
    let s1 = prj.new_id();
    prj.pages[0].symbols.push(crate::model::SymbolInst { id: s1, sym: "no".into(), tag: "-S1".into(), ..Default::default() });
    prj.sync_device_ids();
    let list = device_list_csv(&prj, "");
    assert!(list.contains(&format!("\n-S1;{};;\n", prj.guid(prj.device_id("-S1").unwrap()))), "{list}");
    let back = propose(&prj, &device_csv(&list, OWN).unwrap()).unwrap();
    assert!(!back.changes_anything(), "{back:?}");
    apply(&mut prj, &back);
    assert!(prj.devices.get("-S1").is_none(), "no empty device data");
    // A scheme of the own system finds the devices the edited list no longer names.
    let mut own = scheme(Missing::Mark);
    own.system = OWN.into();
    (own.key.column, own.key.convert, own.id.column) = ("tag".into(), String::new(), "id".into());
    own.fields.clear();
    let without_q1: String = list.lines().filter(|l| !l.starts_with("-Q1;")).map(|l| format!("{l}\n")).collect();
    let marked = propose_with(&prj, &device_csv(&without_q1, OWN).unwrap(), Some(&own)).unwrap();
    assert_eq!(marked.rows.iter().filter(|r| r.action == Action::Missing).map(|r| r.key.as_str()).collect::<Vec<_>>(), ["-Q1"], "{marked:?}");

    // A project of an older version has no ID: its list has no own IDs to take back.
    prj.info.id.clear();
    assert!(device_list_csv(&prj, "").contains("\n-K1;;Main contactor 24 V;"));
}
