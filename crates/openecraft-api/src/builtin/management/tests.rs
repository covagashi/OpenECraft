use serde_json::json;

#[test]
fn the_management_commands_make_typed_steps_that_undo() {
    use crate::builtin::step_testing::{setup, step};
    let (p, prj) = setup();
    let defined = step(&p, &prj, "define_model_option", json!({ "name": "PLC", "description": "With PLC" }), true, &[]);
    let assigned = step(&p, &defined, "assign_model_option", json!({ "name": "PLC", "pages": "4" }), true, &[]);
    let hidden = step(&p, &assigned, "set_model_option", json!({ "name": "PLC", "active": false }), true, &[]);
    step(&p, &hidden, "unassign_model_option", json!({ "pages": "4" }), true, &[]);
    step(&p, &defined, "remove_model_option", json!({ "name": "PLC" }), true, &[]);
    // A condition of the configurator switches the option.
    let configured = step(&p, &assigned, "set_option", json!({ "name": "X", "choices": "0,1", "value": "0" }), true, &[]);
    let conditional = step(&p, &configured, "define_model_option", json!({ "name": "PLC", "condition": "X=1" }), true, &[]);
    step(&p, &conditional, "apply_model_options", json!({}), true, &[]);
    step(&p, &prj, "set_accept_properties_from_macros", json!({ "value": "always" }), true, &[]);
    let mut orphan = prj.clone();
    orphan.devices.insert("-Q99".into(), Default::default());
    step(&p, &orphan, "check_project_data", json!({ "repair": true }), true, &[]);
    let mut with_child = prj.clone();
    with_child.subprojects.children.push(Default::default());
    with_child.subprojects.children[0].name = "Ctrl".into();
    step(&p, &with_child, "discard_subproject", json!({ "name": "Ctrl" }), true, &[]);
}

#[test]
fn compress_project_lists_first_and_is_one_undo_step() {
    use crate::builtin::step_testing::{setup, step};
    let (p, mut prj) = setup();
    prj.parts.push(openecraft_core::model::Part { number: "OLD-1".into(), ..Default::default() });
    prj.languages.dictionary.insert("Old text".into(), Default::default());
    prj.structures.define(openecraft_core::structure::Aspect::Location, "SPARE", "");
    prj.property_db.schemes.push(openecraft_core::model::props::Scheme { name: "Unused".into(), ..Default::default() });
    prj.property_rows.set(0, openecraft_core::model::properties::PropId(0xFFFF_0001), 0, Some(openecraft_core::model::prop_value::PropValue::Text("x".into())));
    let command = p.command("compress_project").unwrap().clone();
    let mut listed = prj.clone();
    let out = p.run(&command, &mut listed, json!({}).as_object().unwrap()).unwrap();
    assert_eq!(listed, prj, "the dry run changes nothing");
    assert_eq!((out["dry_run"].clone(), out["removed"]["parts"].clone(), out["removed"]["translations"].clone()), (json!(true), json!(["OLD-1"]), json!(["Old text"])));
    let done = step(&p, &prj, "compress_project", json!({ "dry_run": false }), true, &[]);
    assert_eq!((out["removed"]["structure"].clone(), out["removed"]["schemes"].clone(), out["unknown_values"].clone()), (json!(["+SPARE"]), json!(["Unused"]), json!(1)));
    assert!(!done.parts.iter().any(|x| x.number == "OLD-1") && !done.languages.dictionary.contains_key("Old text"));
    assert!(done.property_db.schemes.iter().all(|x| x.name != "Unused") && openecraft_core::properties::unknown_rows(&done) == 0);
}

#[test]
fn remove_resolved_state_drops_messages_no_check_finds() {
    use crate::builtin::step_testing::{setup, step};
    let (p, mut prj) = setup();
    let mut gone = openecraft_core::issue::Issue::plain(openecraft_core::issue::Severity::Warning, "solved long ago", None);
    gone.check = openecraft_analysis::checks::builtin()[0].name.clone();
    openecraft_core::checks::accept(&mut prj, &gone, true, "", "", "");
    let mut theirs = gone.clone();
    theirs.check = "some_plugin".into();
    openecraft_core::checks::accept(&mut prj, &theirs, true, "", "", "");
    let done = step(&p, &prj, "remove_resolved_state", json!({}), true, &[]);
    assert_eq!(done.check_settings.accepted.len(), 1);
    assert_eq!(done.check_settings.accepted[0].id, theirs.finding_key());
}

#[test]
fn the_management_reads_run_through_a_context_and_change_nothing() {
    use crate::builtin::step_testing::{attempt, Chain};
    let mut c = Chain::new(openecraft_core::sample::demo_project());
    c.prj.subprojects.children.push(Default::default());
    c.prj.subprojects.children[0].name = "Ctrl".into();
    openecraft_core::compare::add_baseline(&mut c.prj, "B1", "", "", "");
    c.step("define_model_option", json!({ "name": "PLC", "description": "With PLC" }));
    let reads = [
        ("share_link", json!({ "editor": " https://example.org/editor/ " })),
        ("list_subprojects", json!({})),
        ("list_model_options", json!({})),
        ("compare_projects", json!({ "baseline": "B1" })),
        ("verify_incoming", json!({ "baseline": "B1" })),
    ];
    c.reads(super::CTX_COMMANDS, &reads);
    let read = |name: &str, args| attempt(&c.plugins, &c.prj, name, args).0.unwrap();
    let options = read("list_model_options", json!({}));
    assert_eq!((options[0]["name"].as_str(), options[0]["description"].as_str(), options[0]["members"].as_u64()), (Some("PLC"), Some("With PLC"), Some(0)));
    let subprojects = read("list_subprojects", json!({}));
    assert_eq!((subprojects["subprojects"][0]["name"].as_str(), subprojects["parent"].is_null()), (Some("Ctrl"), true));
    for (args, editor) in [(json!({}), openecraft_core::share::PUBLIC_EDITOR), (json!({ "editor": " https://example.org/editor/ " }), "https://example.org/editor/")] {
        let shared = read("share_link", args);
        let link = shared["link"].as_str().unwrap();
        assert!(link.starts_with(&format!("{editor}#project=")), "{link}");
        assert_eq!(shared["characters"].as_u64(), Some(link.len() as u64));
        assert_eq!(shared["long"].as_bool(), Some(link.len() > openecraft_core::share::LONG));
    }
}

#[test]
fn the_context_commands_of_the_area_are_typed() {
    let p = crate::Plugins::new(Vec::<String>::new());
    for name in ["share_link", "list_subprojects", "list_model_options"] {
        assert!(crate::builtin::TYPED.contains(&name) && p.command(name).unwrap().ctx.is_some(), "{name}");
    }
}

#[test]
fn a_working_copy_whose_number_the_other_side_took_is_renumbered() {
    use openecraft_core::working_copy::Computer;
    let p = crate::Plugins::new(Vec::<String>::new());
    let run = |prj: &mut openecraft_core::model::Project, args: serde_json::Value| p.run(p.command("renumber_working_copy").unwrap(), prj, args.as_object().unwrap());
    let base = openecraft_core::sample::demo_project();
    let (one, two) = (Computer::new(|| 1), Computer::new(|| 2));
    let (mut ours, mut theirs) = (base.clone(), base.clone());
    ours.work_as(&one, "p", 7);
    theirs.work_as(&two, "p", 7);
    let page = ours.new_id();
    ours.pages.push(openecraft_core::model::Page::new(page, "O", "O", openecraft_core::model::PageKind::Schematic));
    let json = |prj: &openecraft_core::model::Project| serde_json::from_str::<serde_json::Value>(&prj.to_json()).unwrap();
    let number = ours.client;
    let out = run(&mut ours, json!({ "theirs": json(&theirs), "base": json(&base), "computer": one.id_in("p"), "counters": { "5": 3 } })).unwrap();
    assert_eq!(out["clash"], json!(true));
    let to = out["to"].as_u64().unwrap() as u16;
    assert_ne!(to, number);
    assert_eq!(ours.client, to);
    assert!(ours.pages.iter().any(|p| p.name == "O" && openecraft_core::objectid::client_of(p.id) == to));
    // Again: no clash left.
    assert_eq!(run(&mut ours, json!({ "theirs": json(&theirs), "computer": one.id_in("p") })).unwrap(), json!({ "clash": false }));
    // What cannot be resolved is an error, never "no clash".
    let mut fresh = base.clone();
    fresh.work_as(&one, "p", 7);
    let bad = run(&mut fresh.clone(), json!({ "theirs": json(&theirs), "computer": one.id_in("p"), "counters": { "x": "y" } })).unwrap_err();
    assert!(bad.contains("counters"), "{bad}");
    assert!(run(&mut fresh.clone(), json!({ "theirs": json(&theirs), "computer": "" })).is_err());
    assert!(run(&mut fresh, json!({ "theirs": { "pages": 5 }, "computer": one.id_in("p") })).is_err());
}

#[test]
fn compare_projects_lists_the_changes_by_id_and_verify_incoming_changes_nothing() {
    use crate::builtin::step_testing::setup;
    let (p, prj) = setup();
    let mut cur = prj.clone();
    openecraft_core::compare::add_baseline(&mut cur, "B1", "", "", "");
    let tag = prj.devices.keys().find(|t| prj.device_id(t).is_some()).unwrap().clone();
    let device = prj.device_id(&tag).unwrap();
    openecraft_core::ops::rename_device(&mut cur, &tag, "-Q99");
    let cable = cur.cables.remove(0).id;
    let run = |name: &str, args: serde_json::Value| {
        let mut prj = cur.clone();
        let out = p.run(p.command(name).unwrap(), &mut prj, args.as_object().unwrap());
        assert_eq!(prj, cur, "{name} changes nothing");
        out
    };
    let entries = |out: &serde_json::Value, object: &str, id: u64| -> Vec<serde_json::Value> {
        out["changes"].as_array().unwrap().iter().filter(|c| c["object"] == object && c["id"] == id).cloned().collect()
    };
    let by_baseline = run("compare_projects", json!({ "baseline": "B1" })).unwrap();
    let renamed = entries(&by_baseline, "Device", device);
    assert!(renamed.iter().all(|c| c["kind"] == "changed") && renamed.iter().any(|c| c["property"] == "Device tag" && c["old"] == tag && c["new"] == "-Q99"), "{renamed:?}");
    assert_eq!(entries(&by_baseline, "Cable", cable)[0]["kind"], "removed");
    assert_eq!(by_baseline["baseline"], "B1");
    // The same with the other project given whole.
    let by_file = run("compare_projects", json!({ "other": serde_json::to_value(&prj).unwrap() })).unwrap();
    assert_eq!(by_file["changes"], by_baseline["changes"]);
    assert!(run("compare_projects", json!({ "baseline": "none" })).is_err());
    assert!(run("compare_projects", json!({})).is_err());

    let verified = run("verify_incoming", json!({ "baseline": "B1" })).unwrap();
    assert_eq!(verified["comparison"]["changes"], by_baseline["changes"]);
    assert!(verified["new_findings"].is_array() && verified["rules"].is_array() && verified["findings"].is_array());
    assert_eq!(run("verify_incoming", json!({ "reference": serde_json::to_value(&cur).unwrap() })).unwrap()["comparison"]["changes"], json!([]));
}
