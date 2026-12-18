use super::*;
use crate::builtin::testing::*;
use openecraft_core::analysis::Analysis;

fn issues(s: &Session) -> Vec<openecraft_core::issue::Issue> {
    let prj = s.project().unwrap();
    s.plugins.check(prj, &Analysis::build(prj))
}

#[test]
fn checks_levels_and_accepted_messages() {
    let mut s = demo_session();
    // A device without part gives a message of the `devices` check.
    run(&mut s, "place_symbol", json!({ "page": "2", "symbol": "coil", "x": 380, "y": 240, "tag": "-K99" })).unwrap();
    let found = issues(&s);
    let first = found.iter().find(|i| i.check == "devices" && i.key().is_some()).expect("a devices message").clone();
    let code = first.code();
    assert!(code.starts_with("devices.") && code.len() == "devices.".len() + 6, "{code}");
    assert_ne!(first.finding_key(), code);

    // Changing the level of the kind of message changes every occurrence.
    run(&mut s, "set_message_level", json!({ "code": code, "level": "info" })).unwrap();
    assert!(issues(&s).iter().filter(|i| i.code() == code).all(|i| i.severity == openecraft_core::issue::Severity::Info));
    run(&mut s, "set_message_level", json!({ "code": code, "level": "off" })).unwrap();
    assert!(!issues(&s).iter().any(|i| i.code() == code));
    assert!(run(&mut s, "set_message_level", json!({ "code": code, "level": "loud" })).is_err());
    let shown = run(&mut s, "set_message_level", json!({ "code": code, "level": "default" })).unwrap();
    assert_eq!(shown["levels"], json!({}));

    // Accepted: still listed, but marked.
    run(&mut s, "accept_message", json!({ "fingerprint": first.finding_key(), "note": "spare coil", "user": "nils" })).unwrap();
    let again = issues(&s);
    assert!(again.iter().any(|i| i.finding_key() == first.finding_key() && i.accepted));
    assert_eq!(again.iter().filter(|i| i.accepted).count(), 1);
    let shown = run(&mut s, "accept_message", json!({ "fingerprint": first.finding_key(), "accept": false })).unwrap();
    assert_eq!(shown["accepted"], json!([]));

    // Switched off checks do not run.
    run(&mut s, "set_check", json!({ "name": "devices", "enabled": false })).unwrap();
    assert!(!issues(&s).iter().any(|i| i.check == "devices"));
    let shown = run(&mut s, "set_check", json!({ "name": "devices", "enabled": true })).unwrap();
    assert_eq!(shown["disabled"], json!([]));
}

#[test]
fn stale_acceptances_and_csv() {
    let mut s = demo_session();
    run(&mut s, "place_symbol", json!({ "page": "2", "symbol": "coil", "x": 380, "y": 240, "tag": "-K99" })).unwrap();
    let found = issues(&s);
    let first = found.iter().find(|i| i.check == "devices").unwrap().clone();
    let prj = s.project_mut().unwrap();
    openecraft_core::checks::accept(prj, &first, true, "", "", "");
    assert!(openecraft_core::checks::stale_accepted(prj, &found).is_empty());
    assert_eq!(openecraft_core::checks::stale_accepted(prj, &[]).len(), 1);
    let csv = openecraft_core::checks::issues_csv(prj, &found);
    assert!(csv.starts_with("Severity;Code;Message;Page;Item;Accepted\n"));
    assert!(csv.contains(&first.code()));
}

#[test]
fn the_check_settings_commands_make_typed_steps_that_undo() {
    use crate::builtin::step_testing::{setup, step};
    let (p, prj) = setup();
    let prj = step(&p, &prj, "set_check", json!({ "name": "wires", "enabled": false }), true, &[]);
    let prj = step(&p, &prj, "set_message_level", json!({ "code": "devices.3f9a1c", "level": "off" }), true, &[]);
    step(&p, &prj, "accept_message", json!({ "fingerprint": "devices.3f9a1c:3f9a1c2b:7", "note": "spare" }), true, &[]);
}

/// The keys of the findings of `s`.
fn keys(s: &Session) -> std::collections::BTreeSet<String> {
    issues(s).iter().map(|i| i.finding_key()).collect()
}

#[test]
fn a_finding_keeps_its_key_across_runs_and_unrelated_edits() {
    let mut s = demo_session();
    run(&mut s, "place_symbol", json!({ "page": "2", "symbol": "coil", "x": 380, "y": 240, "tag": "-K99" })).unwrap();
    let before = keys(&s);
    assert!(before.iter().any(|k| k.starts_with("devices.")), "{before:?}");
    assert_eq!(keys(&s), before, "a second run gives the same keys");
    // An edit elsewhere: every finding before is still found by its key.
    run(&mut s, "place_symbol", json!({ "page": "2", "symbol": "coil", "x": 60, "y": 60, "tag": "-K98" })).unwrap();
    let after = keys(&s);
    assert!(after.len() > before.len(), "the new coil has findings of its own");
    assert!(before.is_subset(&after), "lost: {:?}", before.difference(&after).collect::<Vec<_>>());
}

#[test]
fn an_accepted_finding_stays_accepted_across_runs_and_a_reload() {
    let mut s = demo_session();
    run(&mut s, "place_symbol", json!({ "page": "2", "symbol": "coil", "x": 380, "y": 240, "tag": "-K99" })).unwrap();
    let first = issues(&s).into_iter().find(|i| i.check == "devices" && i.target.is_some_and(|t| t.1 != 0)).expect("a devices finding of an object");
    run(&mut s, "accept_message", json!({ "fingerprint": first.finding_key(), "note": "spare coil" })).unwrap();
    for _ in 0..2 {
        assert!(issues(&s).iter().any(|i| i.finding_key() == first.finding_key() && i.accepted));
    }
    let reloaded = Project::from_json(&s.project().unwrap().to_json()).unwrap();
    let again = s.plugins.check(&reloaded, &Analysis::build(&reloaded));
    assert_eq!(again.iter().filter(|i| i.accepted).map(|i| i.finding_key()).collect::<Vec<_>>(), [first.finding_key()]);
}

#[test]
fn accepted_messages_of_an_old_file_are_taken_as_keys() {
    let mut s = demo_session();
    run(&mut s, "place_symbol", json!({ "page": "2", "symbol": "coil", "x": 380, "y": 240, "tag": "-K99" })).unwrap();
    let first = issues(&s).into_iter().find(|i| i.check == "devices" && i.key().is_some() && i.target.is_some_and(|t| t.1 != 0)).unwrap();
    // The fingerprint as earlier versions wrote it: code, FNV-1a of the arguments joined by `|`, item.
    let fnv = |t: &str| t.bytes().fold(0x811c_9dc5u32, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193));
    let old = format!("{}:{:08x}:{}", first.code(), fnv(&first.args().join("|")), first.target.unwrap().1);
    let mut file: Value = serde_json::from_str(&s.project().unwrap().to_json()).unwrap();
    file["check_settings"] = json!({ "accepted": [{ "id": old, "message": first.message(), "note": "spare", "user": "nils", "date": "2026-01-02" }] });
    let prj = Project::from_json(&file.to_string()).unwrap();
    let found = s.plugins.check(&prj, &Analysis::build(&prj));
    assert!(found.iter().any(|i| i.finding_key() == first.finding_key() && i.accepted));
    assert!(openecraft_core::checks::stale_accepted(&prj, &found).is_empty());
    assert_eq!(prj.check_settings.accepted[0].id, first.finding_key());
}

/// Roadmap 2.34: the accepted message of an object goes in the step that deletes the object, so that undo brings it back
/// (`step` checks undo and redo); one whose message is no longer found but whose object is still there stays, in the
/// project and after a reload.
#[test]
fn an_accepted_finding_goes_with_its_object() {
    use crate::builtin::step_testing::Chain;
    let mut c = Chain::new(openecraft_core::sample::demo_project());
    c.prepare("place_symbol", json!({ "page": "2", "symbol": "coil", "x": 380, "y": 240, "tag": "-K99" }));
    let found = c.plugins.check(&c.prj, &Analysis::build(&c.prj));
    let coil = c.prj.pages.iter().flat_map(|pg| &pg.symbols).find(|s| s.tag == "-K99").unwrap().id;
    let mine = found.iter().find(|i| i.check == "devices" && i.target.is_some_and(|t| t.1 == coil)).expect("a finding of the coil").clone();
    openecraft_core::checks::accept(&mut c.prj, &mine, true, "spare", "", "");
    // A message no check reports any more, about an object that is still there.
    let other = c.prj.pages.iter().flat_map(|pg| &pg.symbols).find(|s| s.id != coil).unwrap().id;
    let resolved = format!("devices.3f9a1c:0000abcd:{other}");
    c.prj.check_settings.accepted.push(openecraft_core::model::checks::Accepted { id: resolved.clone(), ..Default::default() });
    let before = c.prj.check_settings.accepted.clone();
    assert_eq!(before.len(), 2);

    c.prepare("place_symbol", json!({ "page": "2", "symbol": "coil", "x": 60, "y": 60, "tag": "-K98" }));
    assert_eq!(c.prj.check_settings.accepted, before, "a step that deletes nothing keeps every state");
    c.step("delete_items", json!({ "page": "2", "ids": [coil] }));
    let ids: Vec<&str> = c.prj.check_settings.accepted.iter().map(|a| a.id.as_str()).collect();
    assert_eq!(ids, [resolved.as_str()]);
    let reloaded = Project::from_json(&c.prj.to_json()).unwrap();
    assert_eq!(reloaded.check_settings.accepted, c.prj.check_settings.accepted);
}
