use super::*;
use crate::model::properties::{Group, PropDef};
use crate::model::{DeviceData, PlacedProp, SymbolInst};
use crate::properties::{define, get, set, Object};

fn user(key: &str, class: ObjectClass) -> PropDef {
    PropDef { key: key.into(), name: key.into(), class, group: Group::User, ..Default::default() }
}

fn project() -> Project {
    let mut prj = Project::default();
    prj.devices.insert("-M1".into(), DeviceData::default());
    prj.pages[0].symbols.push(SymbolInst { id: 10, sym: "motor3".into(), tag: "-M1".into(), ..Default::default() });
    prj
}

#[test]
fn definitions_are_found_by_id_name_and_short_name() {
    let mut prj = project();
    define(&mut prj, user("user.colour_code", ObjectClass::Device)).unwrap();
    let s = Schema::of(&prj);
    let b = s.by_name("device.rated_voltage").unwrap();
    assert_eq!(s.by_id(b.id).unwrap().key, "device.rated_voltage");
    assert_eq!(s.by_short_name(ObjectClass::Device, "rated_voltage").unwrap().unwrap().id, b.id);
    let u = s.by_name("user.colour_code").unwrap();
    assert!(!u.id.is_builtin() && !u.id.is_none());
    assert_eq!(s.by_id(u.id).unwrap().key, "user.colour_code");
    assert_eq!(s.by_short_name(ObjectClass::Device, "colour_code").unwrap().unwrap().id, u.id);
    assert!(s.by_short_name(ObjectClass::Cable, "colour_code").unwrap().is_none());
    assert!(s.by_id(PropId(0)).is_none() && s.by_name("nope").is_none());
    assert!(s.all(ObjectClass::Device).any(|d| d.key == "user.colour_code"));
    assert!(s.all(ObjectClass::Cable).all(|d| d.key != "user.colour_code"));
    assert_eq!(s.iter().count(), properties::all_defs(&prj).count());
}

#[test]
fn every_builtin_is_found_by_its_id_and_name() {
    let prj = Project::default();
    let s = Schema::of(&prj);
    for d in properties::builtin() {
        assert_eq!(s.by_id(d.id).unwrap().key, d.key);
        assert_eq!(s.by_name(&d.key).unwrap().id, d.id);
        assert_eq!(properties::def(&prj, &d.key).unwrap().id, d.id);
    }
}

#[test]
fn an_ambiguous_short_name_names_both_definitions() {
    let mut prj = project();
    define(&mut prj, user("user.note", ObjectClass::Device)).unwrap();
    let e = Schema::of(&prj).by_short_name(ObjectClass::Device, "note").unwrap_err();
    assert!(e.contains("device.note") && e.contains("user.note"), "{e}");
}

#[test]
fn rename_keeps_the_id_and_the_values() {
    let mut prj = project();
    define(&mut prj, user("user.colour_code", ObjectClass::Device)).unwrap();
    let id = Schema::of(&prj).by_name("user.colour_code").unwrap().id;
    let dev = Object::Device("-M1".into());
    set(&mut prj, &dev, "user.colour_code", "red").unwrap();
    prj.pages[0].symbols[0].props.push(PlacedProp { key: "user.colour_code".into(), ..Default::default() });
    assert_eq!(rename(&mut prj, id, "user.colour").unwrap(), 0, "the value is a row of the id: nothing to move");
    let s = Schema::of(&prj);
    assert!(s.by_name("user.colour_code").is_none());
    assert_eq!(s.by_id(id).unwrap().key, "user.colour");
    assert_eq!(get(&prj, &dev, "user.colour"), "red");
    assert_eq!(prj.pages[0].symbols[0].props[0].key, "user.colour");
    // refused: a taken name, a built-in one, a built-in property, an unknown id
    define(&mut prj, user("user.other", ObjectClass::Device)).unwrap();
    assert!(rename(&mut prj, id, "user.other").is_err());
    assert!(rename(&mut prj, id, "device.note").is_err());
    let note = Schema::of(&prj).by_name("device.note").unwrap().id;
    assert!(rename(&mut prj, note, "user.x").is_err());
    assert!(rename(&mut prj, PropId(0), "user.x").is_err());
}

#[test]
fn rename_moves_indexed_keys_function_defaults_and_scheme_entries() {
    let mut prj = project();
    define(&mut prj, PropDef { indices: 2, ..user("user.colour_code", ObjectClass::Device) }).unwrap();
    let id = Schema::of(&prj).by_name("user.colour_code").unwrap().id;
    let dev = Object::Device("-M1".into());
    set(&mut prj, &dev, "user.colour_code[2]", "blue").unwrap();
    let mut f = crate::model::functions::FunctionDef::default();
    f.defaults.insert("user.colour_code[1]".into(), "red".into());
    prj.property_db.functions.push(f);
    let entry = PlacedProp { key: "user.colour_code[1]".into(), ..Default::default() };
    prj.property_db.schemes.push(crate::model::props::Scheme { entries: vec![entry], ..Default::default() });
    assert_eq!(rename(&mut prj, id, "user.colour").unwrap(), 1, "only the default of the function is text");
    assert_eq!(get(&prj, &dev, "user.colour[2]"), "blue");
    assert_eq!(prj.property_db.functions[0].defaults.get("user.colour[1]").map(String::as_str), Some("red"));
    assert!(!prj.property_db.functions[0].defaults.contains_key("user.colour_code[1]"));
    assert_eq!(prj.property_db.schemes[0].entries[0].key, "user.colour[1]");
}

#[test]
fn rename_follows_into_the_formats_of_report_definitions() {
    use crate::model::forms::{ReportColumn, ReportDef, ReportRoot, ReportSort};
    let mut prj = project();
    define(&mut prj, user("user.colour_code", ObjectClass::Device)).unwrap();
    let id = Schema::of(&prj).by_name("user.colour_code").unwrap().id;
    let column = |format: &str| ReportColumn { format: format.into(), ..Default::default() };
    prj.forms.report_defs = vec![
        ReportDef { name: "other".into(), root: ReportRoot::Device, columns: vec![column("device.description"), column("broken &")], ..Default::default() },
        ReportDef {
            name: "colours".into(),
            root: ReportRoot::Device,
            filter: "user.colour_code <> \"\"".into(),
            sorts: vec![ReportSort { format: "colour_code".into(), descending: true }],
            groups: vec!["user.colour_code".into()],
            columns: vec![column("\"user.colour_code: \" & user.colour_code"), column("device.description")],
            ..Default::default()
        },
    ];
    let other = prj.forms.report_defs[0].clone();
    rename(&mut prj, id, "user.colour").unwrap();
    assert_eq!(prj.forms.report_defs[0], other);
    let formats: Vec<&str> = prj.forms.report_defs[1].formats().map(String::as_str).collect();
    // `colour` alone is the built-in colour of a device there.
    assert_eq!(formats, ["user.colour <> \"\"", "", "user.colour", "user.colour", "\"user.colour_code: \" & user.colour", "device.description"]);
}

#[test]
fn rename_follows_into_the_set_of_a_report_definition_and_the_formats_at_its_elements() {
    use crate::model::forms::{ReportColumn, ReportDef, ReportRoot};
    let mut prj = project();
    // Not `note`, which is also the built-in note of a function.
    define(&mut prj, user("user.memo", ObjectClass::Function)).unwrap();
    let id = Schema::of(&prj).by_name("user.memo").unwrap().id;
    let column = |format: &str| ReportColumn { format: format.into(), ..Default::default() };
    prj.forms.report_defs = vec![ReportDef {
        name: "notes".into(),
        root: ReportRoot::Device,
        each: "device_functions[user.memo <> \"\"]".into(),
        groups: vec!["memo".into()],
        columns: vec![column("memo & \"; note\" -- the note"), column("user.memo"), column("device.description")],
        ..Default::default()
    }];
    rename(&mut prj, id, "user.long_remark").unwrap();
    let formats: Vec<&str> = prj.forms.report_defs[0].formats().map(String::as_str).collect();
    assert_eq!(formats, ["", "device_functions[user.long_remark <> \"\"]", "long_remark", "long_remark & \"; note\" -- the note", "user.long_remark", "device.description"]);
}

#[test]
fn rename_leaves_the_names_of_the_rows_of_an_analysis_and_follows_at_the_project() {
    use crate::model::forms::{ReportColumn, ReportDef, ReportRoot};
    let mut prj = project();
    define(&mut prj, user("user.voltage", ObjectClass::Project)).unwrap();
    let id = Schema::of(&prj).by_name("user.voltage").unwrap().id;
    let column = |format: &str| ReportColumn { format: format.into(), ..Default::default() };
    let columns = vec![column("voltage"), column("net.voltage"), column("project.user.voltage")];
    prj.forms.report_defs = vec![ReportDef { name: "nets".into(), root: ReportRoot::Net, columns, ..Default::default() }];
    rename(&mut prj, id, "user.supply").unwrap();
    let formats: Vec<&str> = prj.forms.report_defs[0].columns.iter().map(|c| c.format.as_str()).collect();
    assert_eq!(formats, ["voltage", "net.voltage", "project.user.supply"]);
}

#[test]
fn rename_is_refused_when_an_orphaned_value_holds_the_new_key() {
    let mut prj = project();
    define(&mut prj, user("user.a", ObjectClass::Device)).unwrap();
    let id = Schema::of(&prj).by_name("user.a").unwrap().id;
    prj.devices.get_mut("-M1").unwrap().values.insert("user.b".into(), "orphan".into());
    assert!(rename(&mut prj, id, "user.b").is_err());
    assert_eq!(Schema::of(&prj).by_id(id).unwrap().key, "user.a");
    assert_eq!(prj.devices["-M1"].values["user.b"], "orphan");
}

#[test]
fn remove_works_by_id() {
    let mut prj = project();
    define(&mut prj, user("user.a", ObjectClass::Device)).unwrap();
    let id = Schema::of(&prj).by_name("user.a").unwrap().id;
    set(&mut prj, &Object::Device("-M1".into()), "user.a", "x").unwrap();
    assert_eq!(remove(&mut prj, id).unwrap(), 1);
    assert!(Schema::of(&prj).by_id(id).is_none());
    assert!(remove(&mut prj, id).is_err());
}
