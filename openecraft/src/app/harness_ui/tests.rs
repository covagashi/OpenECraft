use super::*;
// uses of the module
use crate::session::Session;
use openecraft_api::Plugins;
use openecraft_core::harness::topology;
use openecraft_core::harness::{self, End, Fixing, Harness, Protection};
use openecraft_core::model::Project;

fn plugins() -> Plugins {
    Plugins::new(Vec::<String>::new())
}

fn session() -> Session {
    Session::new(openecraft_core::sample::demo_project(), None)
}

fn project(session: &Session) -> Project {
    Project::clone(&session.prj)
}

fn pane_context() -> egui::Context {
    egui::Context::default()
}

fn input() -> egui::RawInput {
    egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900., 700.))), ..Default::default() }
}

/// The name of the last undo step.
fn last_step(session: &Session) -> String {
    session.history.log().entries().last().unwrap().txn.command.clone()
}

/// Runs `f`, checks that it wrote one undo step named `name` that takes the project back exactly, and redoes it.
fn one_step<R>(session: &mut Session, name: &str, f: impl FnOnce(&mut Session) -> R) -> R {
    let before = project(session);
    let rev = session.history.rev;
    let r = f(session);
    let after = project(session);
    assert_ne!(after, before, "the step changed the project");
    assert_eq!(session.history.rev, rev + 1, "one undo step");
    assert_eq!(last_step(session), name);
    session.undo();
    assert_eq!(project(session), before);
    session.redo();
    assert_eq!(project(session), after);
    r
}

fn step(session: &mut Session, step: Step) -> Result<Option<String>, String> {
    harness_step(session, &plugins(), step)
}

/// The row and id of the harness of the tag.
fn row(session: &Session, tag: &str) -> (usize, u64) {
    let i = session.prj.harnesses.iter().position(|h| h.tag == tag).expect("harness");
    (i, session.prj.harnesses[i].id)
}

fn harness<'a>(session: &'a Session, tag: &str) -> &'a Harness {
    session.prj.harnesses.iter().find(|h| h.tag == tag).expect("harness")
}

/// Nothing changed and no step was recorded.
fn refused(session: &mut Session, step_: Step) {
    let (before, rev) = (project(session), session.history.rev);
    assert!(step(session, step_).is_err());
    assert_eq!(project(session), before);
    assert_eq!(session.history.rev, rev);
    assert!(!session.has_open_ops());
}

#[test]
fn drawing_the_pane_twice_writes_nothing() {
    let mut session = session();
    session.analysis_now(&plugins());
    let (before, rev) = (project(&session), session.history.rev);
    let mut st = HarnessUi { sel: Some("-WH1".into()), ..Default::default() };
    let ctx = pane_context();
    for _ in 0..2 {
        let mut out = HarnessOut::default();
        ctx.run_ui(input(), |ui| {
            out = harness_pane(&mut session, &plugins(), &mut st, ui);
        })
        .drop_without_applying_deltas();
        assert!(!out.report && out.nailboard.is_none() && out.export.is_none() && out.errors.is_empty());
    }
    assert_eq!(st.sel.as_deref(), Some("-WH1"));
    assert_eq!(project(&session), before);
    assert_eq!(session.history.rev, rev);
    assert!(!session.has_open_ops() && !session.can_undo());
}

/// The sections of the selected harness drawn on a copy of it, as the pane does.
fn draw_sections(session: &mut Session, tag: &str, commands: bool) -> (Harness, Vec<Step>) {
    let plugins = plugins();
    session.analysis_now(&plugins);
    let (row, id) = row(session, tag);
    let source = session.prj.harnesses[row].clone();
    let ws = harness::wires(&session.prj, &session.analysis, tag);
    let t = topology::build(&session.prj, &session.analysis, &source, &ws);
    let devices: Vec<String> = harness::connectors(&ws).into_iter().map(|c| c.device).collect();
    let (mut h, mut steps) = (source, Vec::new());
    let at = At { row, id, commands };
    let ctx = pane_context();
    ctx.run_ui(input(), |ui| {
        let mut view = 0;
        topology_section(ui, &mut view, &mut h, &t, 0, at, &mut steps);
        protections_section(ui, &mut h, &t, at, &mut steps);
        ends_section(ui, &mut h, &devices);
    })
    .drop_without_applying_deltas();
    (h, steps)
}

#[test]
fn the_sections_change_a_copy_of_the_harness_only_by_what_the_user_does() {
    let mut session = session();
    assert!(!session.prj.harnesses[0].connections.is_empty());
    let source = session.prj.harnesses[0].clone();
    let (h, steps) = draw_sections(&mut session, "-WH1", true);
    assert_eq!(h, source);
    assert!(steps.is_empty());
    // An entry of the end treatment that holds no setting stays as the project has it.
    session.prj.test_edit().harnesses[0].ends.push(End { device: "-X1".into(), ..Default::default() });
    session.commit(true);
    let source = session.prj.harnesses[0].clone();
    let (h, steps) = draw_sections(&mut session, "-WH1", true);
    assert_eq!(h, source);
    assert!(steps.is_empty());
}

#[test]
fn a_new_harness_is_one_named_step_and_gives_its_tag() {
    let mut session = session();
    let n = session.prj.harnesses.len();
    let tag = one_step(&mut session, "add_harness", |s| step(s, Step::Add(String::new()))).unwrap().unwrap();
    let again = one_step(&mut session, "add_harness", |s| step(s, Step::Add(String::new()))).unwrap().unwrap();
    assert_ne!(tag, again);
    assert_eq!(session.prj.harnesses.len(), n + 2);
    let (a, b) = (harness(&session, &tag), harness(&session, &again));
    assert!(a.id != 0 && a.id != b.id);
}

#[test]
fn deleting_a_harness_is_one_named_step_and_a_stale_row_is_refused() {
    let mut session = session();
    let (i, id) = row(&session, "-WH1");
    refused(&mut session, Step::Remove(i, id + 1));
    refused(&mut session, Step::Remove(i + 7, id));
    one_step(&mut session, "remove_harness", |s| step(s, Step::Remove(i, id))).unwrap();
    assert!(session.prj.harnesses.iter().all(|h| h.tag != "-WH1"));
    refused(&mut session, Step::Remove(i, id));
}

#[test]
fn taking_a_connection_out_is_one_named_step_and_a_connection_that_is_gone_is_refused() {
    let mut session = session();
    let (i, id) = row(&session, "-WH1");
    let n = session.prj.harnesses[i].connections.len();
    let k = harness::texts(&session.prj.harnesses[i].connections[0]);
    refused(&mut session, Step::Unassign(i, id + 1, k.clone()));
    refused(&mut session, Step::Unassign(i, id, ["-nobody:1".into(), "-nobody:2".into()]));
    one_step(&mut session, "unassign_harness_connection", |s| step(s, Step::Unassign(i, id, k.clone()))).unwrap();
    assert_eq!(session.prj.harnesses[i].connections.len(), n - 1);
    refused(&mut session, Step::Unassign(i, id, k));
}

#[test]
fn storing_and_dropping_the_topology_run_the_commands_of_the_plugin() {
    let mut session = session();
    let (i, id) = row(&session, "-WH1");
    assert!(session.prj.harnesses[i].nodes.is_empty());
    one_step(&mut session, "store_harness_topology", |s| step(s, Step::Store(i, id))).unwrap();
    assert!(!session.prj.harnesses[i].nodes.is_empty());
    one_step(&mut session, "clear_harness_topology", |s| step(s, Step::Clear(i, id))).unwrap();
    assert!(session.prj.harnesses[i].nodes.is_empty());
    refused(&mut session, Step::Store(i, id + 1));
    refused(&mut session, Step::Clear(i + 7, id));
}

#[test]
fn protections_and_fixings_are_one_named_step_each() {
    let mut session = session();
    let (i, id) = row(&session, "-WH1");
    one_step(&mut session, "set_harness_protection", |s| step(s, Step::AddProtection(i, id))).unwrap();
    one_step(&mut session, "set_harness_protection", |s| step(s, Step::AddProtection(i, id))).unwrap();
    let ids: Vec<&str> = session.prj.harnesses[i].protections.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["P1", "P2"]);
    assert_eq!(session.prj.harnesses[i].protections[1], Protection { id: "P2".into(), end: 1.0, ..Default::default() });
    one_step(&mut session, "set_harness_fixing", |s| step(s, Step::AddFixing(i, id, "S1".into()))).unwrap();
    assert_eq!(session.prj.harnesses[i].fixings, [Fixing { id: "F1".into(), segment: "S1".into(), location: 0.5, ..Default::default() }]);
    // By index and id: another protection at the row, or one gone, is refused.
    refused(&mut session, Step::RemoveProtection(i, id, 0, "P2".into()));
    refused(&mut session, Step::RemoveProtection(i, id, 5, "P1".into()));
    refused(&mut session, Step::RemoveProtection(i, id + 1, 0, "P1".into()));
    refused(&mut session, Step::RemoveFixing(i, id, 0, "F2".into()));
    one_step(&mut session, "set_harness_protection", |s| step(s, Step::RemoveProtection(i, id, 0, "P1".into()))).unwrap();
    assert_eq!(session.prj.harnesses[i].protections.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["P2"]);
    one_step(&mut session, "set_harness_fixing", |s| step(s, Step::RemoveFixing(i, id, 0, "F1".into()))).unwrap();
    assert!(session.prj.harnesses[i].fixings.is_empty());
    refused(&mut session, Step::RemoveFixing(i, id, 0, "F1".into()));
}

#[test]
fn with_the_harness_plugin_switched_off_the_commands_are_refused_and_change_nothing() {
    let mut plugins = plugins();
    plugins.set_enabled("harnesses", false);
    assert!(!commands_on(&plugins));
    let mut session = session();
    let (i, id) = row(&session, "-WH1");
    session.prj.test_edit().harnesses[i].protections.push(Protection { id: "P1".into(), ..Default::default() });
    session.prj.test_edit().harnesses[i].fixings.push(Fixing { id: "F1".into(), ..Default::default() });
    session.commit(true);
    let (before, rev) = (project(&session), session.history.rev);
    let clicks = [Step::Store(i, id), Step::Clear(i, id), Step::AddProtection(i, id), Step::AddFixing(i, id, "S1".into()), Step::RemoveProtection(i, id, 0, "P1".into()), Step::RemoveFixing(i, id, 0, "F1".into())];
    for click in clicks {
        assert_eq!(harness_step(&mut session, &plugins, click), Err(plugin_off().to_string()));
    }
    assert_eq!(project(&session), before);
    assert_eq!(session.history.rev, rev);
    // What the pane does without a command still works.
    harness_step(&mut session, &plugins, Step::Add(String::new())).unwrap();
}

#[test]
fn a_command_does_not_reach_a_harness_another_one_shares_its_tag_with() {
    let mut session = session();
    let (i, id) = row(&session, "-WH1");
    let tag = session.prj.harnesses[i].tag.clone();
    session.prj.test_edit().harnesses.push(Harness { id: id + 1_000, tag, ..Default::default() });
    session.commit(true);
    refused(&mut session, Step::Store(i, id));
    refused(&mut session, Step::AddProtection(i, id));
    // Edits of the row itself are by row and id.
    one_step(&mut session, "remove_harness", |s| step(s, Step::Remove(i + 1, id + 1_000))).unwrap();
    session.prj.test_edit().harnesses[i].tag = " -WH1".into();
    session.commit(true);
    refused(&mut session, Step::Clear(i, id));
}

#[test]
fn typing_is_one_step_when_it_ends_and_the_selection_follows_a_renamed_harness() {
    let mut session = session();
    let before = project(&session);
    let rev = session.history.rev;
    let mut st = HarnessUi { sel: Some("-WH1".into()), ..Default::default() };
    for (tag, description) in [("-WH", "Do"), ("-WH2", "Door")] {
        let mut after = session.prj.harnesses.clone();
        after[0].tag = tag.into();
        after[0].description = description.into();
        after[0].length = 2.5;
        after[0].part = "HARN-1".into();
        edit_harnesses(&mut session, &mut st, after).unwrap();
        assert_eq!(st.sel.as_deref(), Some(tag), "the selection follows the tag");
    }
    assert_eq!(session.history.rev, rev, "still open");
    session.commit(true);
    assert_eq!(session.history.rev, rev + 1, "one undo step");
    let h = &session.prj.harnesses[0];
    assert_eq!((h.tag.as_str(), h.description.as_str(), h.length, h.part.as_str()), ("-WH2", "Door", 2.5, "HARN-1"));
    session.undo();
    assert_eq!(project(&session), before);
    session.redo();
    assert_eq!(session.prj.harnesses[0].tag, "-WH2");
}

#[test]
fn typing_in_the_sections_is_one_step_when_it_ends() {
    let mut session = session();
    let id = session.prj.harnesses[0].id;
    step(&mut session, Step::Store(0, id)).unwrap();
    let before = project(&session);
    let rev = session.history.rev;
    for (part, location) in [("CL", 0.2), ("CLIP-7", 0.8)] {
        let mut after = session.prj.harnesses.clone();
        after[0].protections = vec![Protection { id: "P1".into(), part: part.into(), end: 1.0, ..Default::default() }];
        after[0].nodes[0].pos[0] = location;
        after[0].segments[0].length = 120.0;
        after[0].ends = vec![End { device: "-X1".into(), terminal: part.into(), ..Default::default() }];
        open_harnesses(&mut session, after).unwrap_or_else(|e| panic!("{e}"));
    }
    assert_eq!(session.history.rev, rev, "still open");
    session.commit(true);
    assert_eq!(session.history.rev, rev + 1, "one undo step");
    assert_eq!(session.prj.harnesses[0].protections[0].part, "CLIP-7");
    session.undo();
    assert_eq!(project(&session), before);
}

#[test]
fn a_length_that_is_not_a_number_neither_stops_the_edits_nor_the_steps() {
    let mut session = session();
    let other = Harness { id: 77, tag: "-WH7".into(), length: f32::NAN, ..Default::default() };
    session.prj.test_edit().harnesses.push(other);
    session.prj.test_edit().harnesses[0].nodes.push(openecraft_core::model::harness::Node { id: "N1".into(), pos: [f32::NAN, 1.0, 2.0], ..Default::default() });
    session.commit(true);
    let rev = session.history.rev;
    // Drawn and handed back as it is: nothing to write.
    let same = session.prj.harnesses.clone();
    open_harnesses(&mut session, same).unwrap();
    assert!(!session.has_open_ops());
    // A change beside the number is made and committed; the number is kept.
    let mut after = session.prj.harnesses.clone();
    after[0].description = "Door".into();
    open_harnesses(&mut session, after).unwrap();
    session.commit(true);
    assert_eq!(session.history.rev, rev + 1);
    assert!(session.prj.harnesses[1].length.is_nan() && session.prj.harnesses[0].nodes[0].pos[0].is_nan());
    // A step changes the harnesses next to them: one undo step each, undone and redone.
    let (i, id) = row(&session, "-WH1");
    let n = session.prj.harnesses.len();
    step(&mut session, Step::Add(String::new())).unwrap();
    assert_eq!((session.history.rev, last_step(&session)), (rev + 2, "add_harness".to_string()));
    step(&mut session, Step::Remove(i, id)).unwrap();
    assert_eq!((session.history.rev, last_step(&session)), (rev + 3, "remove_harness".to_string()));
    assert_eq!(session.prj.harnesses.len(), n);
    session.undo();
    session.undo();
    assert_eq!(session.prj.harnesses.len(), n);
    assert!(session.prj.harnesses[1].length.is_nan());
    session.redo();
    session.redo();
    assert!(session.prj.harnesses.iter().any(|h| h.length.is_nan()));
}

#[test]
fn an_entry_whose_id_the_commands_would_not_find_alone_is_removed_by_its_place() {
    let mut session = session();
    let (i, id) = row(&session, "-WH1");
    let protection = |id: &str, part: &str| Protection { id: id.into(), part: part.into(), end: 1.0, ..Default::default() };
    session.prj.test_edit().harnesses[i].protections = vec![protection("P1", "a"), protection("P1", "b"), protection(" P2", "c")];
    session.commit(true);
    assert!(!by_command(&["P1", "P1", " P2"], 0) && !by_command(&["P1", "P1", " P2"], 2) && by_command(&["P1", "P2"], 1));
    one_step(&mut session, "remove_harness_protection", |s| step(s, Step::RemoveProtection(i, id, 1, "P1".into()))).unwrap();
    let parts: Vec<&str> = session.prj.harnesses[i].protections.iter().map(|p| p.part.as_str()).collect();
    assert_eq!(parts, ["a", "c"]);
    // Without the plugin it works too: no command is run.
    let mut plugins = plugins();
    plugins.set_enabled("harnesses", false);
    harness_step(&mut session, &plugins, Step::RemoveProtection(i, id, 1, " P2".into())).unwrap();
    assert_eq!(session.prj.harnesses[i].protections.len(), 1);
    assert_eq!(last_step(&session), "remove_harness_protection");
}

#[test]
fn a_tag_is_trimmed_when_its_edit_is_committed_not_while_it_is_typed() {
    let mut session = session();
    let mut st = HarnessUi { sel: Some("-WH1".into()), ..Default::default() };
    // Typed one character at a time: the blank inside the tag stays.
    for typed in ["-", "-W", "-WH", "-WH ", "-WH 1"] {
        let mut after = session.prj.harnesses.clone();
        after[0].tag = typed.into();
        edit_harnesses(&mut session, &mut st, after).unwrap();
        assert_eq!(session.prj.harnesses[0].tag, typed);
        assert_eq!(st.sel.as_deref(), Some(typed));
    }
    session.commit(true);
    assert_eq!(session.prj.harnesses[0].tag, "-WH 1");
    // Blanks around a tag typed go when the field loses focus; the selection follows the trimmed tag.
    let rev = session.history.rev;
    for typed in [" ", " -WH2", " -WH2 "] {
        let mut after = session.prj.harnesses.clone();
        after[0].tag = typed.into();
        edit_harnesses(&mut session, &mut st, after).unwrap();
        assert_eq!(session.prj.harnesses[0].tag, typed);
    }
    let mut after = session.prj.harnesses.clone();
    trim_tag(&mut after[0]);
    edit_harnesses(&mut session, &mut st, after).unwrap();
    assert_eq!(session.prj.harnesses[0].tag, "-WH2");
    assert_eq!(st.sel.as_deref(), Some("-WH2"));
    session.commit(true);
    assert_eq!(session.history.rev, rev + 1, "one undo step");
}

#[test]
fn a_tag_with_blanks_around_it_of_a_file_gets_its_own_message() {
    let mut session = session();
    session.prj.test_edit().harnesses[0].tag = "-WH2 ".into();
    session.commit(true);
    let (i, id) = row(&session, "-WH2 ");
    let err = step(&mut session, Step::Store(i, id)).unwrap_err();
    assert!(err.contains("blanks"), "{err}");
}
