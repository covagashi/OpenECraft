use super::*;

#[test]
fn filters_split_the_checklist() {
    assert!(Filter::Todo.shows(Status::Open) && Filter::Todo.shows(Status::Changed) && Filter::Todo.shows(Status::Problem));
    assert!(!Filter::Todo.shows(Status::Done));
    assert!(Filter::Wired.shows(Status::Done) && Filter::Wired.shows(Status::Changed));
    assert!(!Filter::Wired.shows(Status::Open) && !Filter::Wired.shows(Status::Problem));
    assert!([Status::Open, Status::Done, Status::Changed, Status::Problem].into_iter().all(|s| Filter::All.shows(s)));
}

#[test]
fn every_status_has_its_own_icon() {
    let badges: std::collections::BTreeSet<StepBadge> = [Status::Open, Status::Done, Status::Changed, Status::Problem].into_iter().map(badge_of).collect();
    assert_eq!(badges.len(), 4);
}

fn project(session: &Session) -> Project {
    Project::clone(&session.prj)
}

fn last_command(session: &Session) -> String {
    session.history.log().entries().last().unwrap().txn.command.clone()
}


/// The demo with its analysis: it has routed wires.
fn demo(prj: Project) -> Session {
    let mut session = Session::new(prj, None);
    session.analysis = Analysis::build(&session.prj);
    assert!(session.analysis.wiring.len() > 1, "the demo has routed wires");
    session
}

/// Runs `f`, checks that it wrote one undo step named `command` that takes the project back exactly, and redoes it.
fn one_step(session: &mut Session, command: &str, f: impl FnOnce(&mut Session) -> Result<(), String>) -> Project {
    let before = project(session);
    let rev = session.history.rev;
    f(session).unwrap();
    session.commit(true);
    let after = project(session);
    assert_ne!(after, before, "the step changed the project");
    assert_eq!(session.history.rev, rev + 1, "one undo step");
    assert_eq!(last_command(session), command);
    session.undo();
    assert_eq!(project(session), before);
    session.redo();
    assert_eq!(project(session), after);
    after
}

/// Checks that `f` was refused and left the project and the history as they were.
fn refused(session: &mut Session, f: impl FnOnce(&mut Session) -> Result<(), String>) -> String {
    let (before, rev, writes) = (project(session), session.history.rev, session.prj.writes());
    let error = f(session).expect_err("refused");
    assert_eq!((project(session), session.history.rev, session.prj.writes()), (before, rev, writes));
    assert!(!session.has_open_ops());
    error
}

fn frame(f: impl FnMut(&mut egui::Ui)) {
    let ctx = egui::Context::default();
    ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000., 900.))), ..Default::default() }, f)
        .drop_without_applying_deltas();
}

/// Draws the checklist and the workbench twice and checks that they asked for nothing and wrote nothing.
fn drawing_twice_writes_nothing(prj: Project) {
    let session = demo(prj);
    let (mut st, mut panel) = (WiringUi { filter: Filter::All, ..Default::default() }, PanelUi::default());
    st.sync(&session.prj, &session.analysis, &mut panel);
    assert!(st.current.is_some(), "a wire to wire is the current one");
    let (rev, writes) = (session.history.rev, session.prj.writes());
    for _ in 0..2 {
        frame(|ui| {
            assert_eq!(st.checklist(ui, &session.prj, &session.analysis, &mut panel), vec![]);
            assert_eq!(st.workbench(ui, &session.prj, &session.analysis, &mut panel), vec![]);
        });
    }
    assert_eq!((session.history.rev, session.prj.writes(), session.has_open_ops()), (rev, writes, false));
}

#[test]
fn drawing_the_checklist_and_the_workbench_twice_writes_nothing() {
    drawing_twice_writes_nothing(openecraft_core::sample::demo_project());
}

#[test]
fn a_cable_length_that_is_no_number_is_no_edit_of_the_3d_view() {
    let mut prj = openecraft_core::sample::demo_project();
    prj.cables.first_mut().expect("the demo has cables").length = f32::NAN;
    drawing_twice_writes_nothing(prj);
}

#[test]
fn a_mark_is_one_step_on_a_copy_from_the_wires_of_the_analysis_and_goes_on_with_the_next_wire() {
    let mut session = demo(openecraft_core::sample::demo_project());
    let (mut st, mut panel) = (WiringUi::default(), PanelUi::default());
    st.sync(&session.prj, &session.analysis, &mut panel);
    let steps = st.steps(&session.prj, &session.analysis);
    let (wire, next) = (steps[0].wire, steps[1].wire);
    let w = session.analysis.wiring[wire].clone();
    assert_eq!(st.current, Some(w.key()));
    // Not the command `mark_wire`, which analyses the project anew: the step of the pane, from the wire it holds.
    let mut held = session.analysis.wiring.clone();
    held[wire].color = "held".into();
    session.analysis.wiring = held;
    let mark = |mark, note: &str, advance| Action::Mark { wire, key: w.key(), mark, note: note.into(), advance };
    let after = one_step(&mut session, "set_wire_mark", |se| st.apply(se, &mut panel, mark(Some(Mark::Done), " ok ", true)));
    let m = wiring::mark_of(&after, &w).unwrap();
    assert_eq!((m.mark, m.note.as_str(), m.color.as_str()), (Mark::Done, "ok", "held"));
    assert_eq!(st.current, Some(session.analysis.wiring[next].key()), "the next open wire");
    let after = one_step(&mut session, "set_wire_mark", |se| st.apply(se, &mut panel, mark(Some(Mark::Problem), "too short", true)));
    assert_eq!(wiring::mark_of(&after, &w).unwrap().mark, Mark::Problem);
    let after = one_step(&mut session, "set_wire_mark", |se| st.apply(se, &mut panel, mark(None, "", false)));
    assert!(wiring::mark_of(&after, &w).is_none());
}

#[test]
fn a_mark_of_a_moved_row_follows_the_ends_and_one_of_a_removed_wire_is_refused() {
    let mut session = demo(openecraft_core::sample::demo_project());
    let (mut st, mut panel) = (WiringUi::default(), PanelUi::default());
    let w = session.analysis.wiring[1].clone();
    let moved = Action::Mark { wire: 0, key: w.key(), mark: Some(Mark::Done), note: String::new(), advance: false };
    let after = one_step(&mut session, "set_wire_mark", |se| st.apply(se, &mut panel, moved));
    assert!(wiring::mark_of(&after, &w).is_some());
    let current = st.current.clone();
    let gone = Action::Mark { wire: 1, key: ("-Z1:1".into(), "-Z1:2".into()), mark: Some(Mark::Done), note: String::new(), advance: true };
    let error = refused(&mut session, |se| st.apply(se, &mut panel, gone));
    assert!(error.contains("No routed wire"), "{error}");
    assert_eq!(st.current, current);
}

#[test]
fn removing_old_marks_is_one_step_on_a_copy() {
    let mut prj = openecraft_core::sample::demo_project();
    prj.wiring_marks.push(openecraft_core::wiring::WiringMark { from: "-Z1:1".into(), to: "-Z1:2".into(), mark: Mark::Done, note: String::new(), color: String::new(), cross_section: String::new(), number: String::new() });
    let mut session = demo(prj);
    let (mut st, mut panel) = (WiringUi::default(), PanelUi::default());
    let after = one_step(&mut session, "remove_stale_wire_marks", |se| st.apply(se, &mut panel, Action::RemoveStale));
    assert!(after.wiring_marks.is_empty());
}

#[test]
fn a_mark_and_an_edit_of_the_3d_view_of_one_frame_both_stay() {
    let mut session = demo(openecraft_core::sample::demo_project());
    let (mut st, mut panel) = (WiringUi::default(), PanelUi::default());
    let w = session.analysis.wiring[0].clone();
    let mut viewed = project(&session);
    let item = &mut viewed.layout.enclosures[0].items[0];
    item.x += 10.0;
    let x = item.x;
    let actions = [Action::Mark { wire: 0, key: w.key(), mark: Some(Mark::Done), note: String::new(), advance: true }, Action::View(openecraft_core::engine::diff(&session.prj, &viewed))];
    for action in actions {
        st.apply(&mut session, &mut panel, action).unwrap();
    }
    session.commit(true);
    assert_eq!(session.prj.layout.enclosures[0].items[0].x, x);
    assert!(wiring::mark_of(&session.prj, &w).is_some());
}

/// The sizes of the texts a frame of `f` draws, and the size of the heading of the theme.
fn text_sizes(f: impl FnMut(&mut egui::Ui)) -> (Vec<f32>, f32) {
    fn walk(shape: &egui::Shape, sizes: &mut Vec<f32>) {
        match shape {
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, sizes)),
            egui::Shape::Text(t) => sizes.extend(t.galley.job.sections.iter().map(|s| s.format.font_id.size)),
            _ => {}
        }
    }
    let ctx = egui::Context::default();
    let heading = ctx.global_style().text_styles[&egui::TextStyle::Heading].size;
    let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000., 900.))), ..Default::default() }, f);
    let mut sizes = Vec::new();
    std::mem::take(&mut out.shapes).iter().for_each(|s| walk(&s.shape, &mut sizes));
    out.drop_without_applying_deltas();
    (sizes, heading)
}

/// Issue #811: the workbench writes in the text styles of the theme, as the other panes do; its title is a heading.
#[test]
fn the_workbench_writes_no_larger_than_a_heading() {
    let session = demo(openecraft_core::sample::demo_project());
    let (mut st, mut panel) = (WiringUi::default(), PanelUi::default());
    st.sync(&session.prj, &session.analysis, &mut panel);
    assert!(st.current.is_some());
    let (sizes, heading) = text_sizes(|ui| {
        st.workbench(ui, &session.prj, &session.analysis, &mut panel);
    });
    assert!(sizes.iter().all(|&s| s <= heading), "{sizes:?} larger than the heading {heading}");
    assert!(sizes.contains(&heading), "the title is a heading");
}
