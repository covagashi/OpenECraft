use super::*;
// uses of the module
use crate::session::Session;
use openecraft_panes::app::keep_refusal;
use openecraft_core::potentials::{ColorCode, Palette, Preset};
use openecraft_core::model::Project;

fn frame(session: &mut Session) -> bool {
    let ctx = egui::Context::default();
    let mut overview = false;
    ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900., 700.))), ..Default::default() }, |ui| {
        overview = potentials_pane(session, ui);
    })
    .drop_without_applying_deltas();
    overview
}

#[test]
fn drawing_the_potentials_of_a_session_is_no_edit() {
    let mut prj = Project::default();
    prj.apply_preset(Preset::ALL[0]);
    assert!(!prj.potentials.is_empty());
    let mut session = Session::new(prj, None);
    let (rev, defs) = (session.history.rev, session.prj.potentials.clone());
    assert!(!frame(&mut session));
    assert_eq!(session.history.rev, rev);
    assert_eq!(session.prj.potentials, defs);
}

fn project(session: &Session) -> Project {
    Project::clone(&session.prj)
}

fn last_command(session: &Session) -> String {
    session.history.log().entries().last().unwrap().txn.command.clone()
}

fn with_potentials() -> Session {
    let mut prj = Project::default();
    prj.apply_preset(Preset::ALL[0]);
    Session::new(prj, None)
}

fn draft(session: &Session) -> Draft {
    Draft { potentials: session.prj.potentials.clone(), wire_colors: session.prj.wire_colors, wire_defaults: session.prj.wire_defaults.clone() }
}

/// Runs `f`, checks that it wrote one undo step named `edit_potentials` that takes the project back exactly, and redoes it.
fn one_step<R>(session: &mut Session, f: impl FnOnce(&mut Session) -> R) -> R {
    let before = project(session);
    let rev = session.history.rev;
    let r = f(session);
    let after = project(session);
    assert_ne!(after, before, "the step changed the project");
    assert_eq!(session.history.rev, rev + 1, "one undo step");
    assert_eq!(last_command(session), "edit_potentials");
    session.undo();
    assert_eq!(project(session), before);
    session.redo();
    assert_eq!(project(session), after);
    r
}

#[test]
fn drawing_the_pane_twice_writes_nothing() {
    let mut session = with_potentials();
    let (rev, writes, before) = (session.history.rev, session.prj.writes(), project(&session));
    frame(&mut session);
    frame(&mut session);
    assert_eq!((session.history.rev, session.prj.writes(), session.has_open_ops()), (rev, writes, false));
    assert_eq!(project(&session), before);
}

#[test]
fn the_clicks_are_one_named_step_each() {
    let mut session = Session::new(Project::default(), None);
    one_step(&mut session, |s| potentials_step(s, Step::Preset(Preset::ALL[0]))).unwrap();
    let n = session.prj.potentials.len();
    assert!(n > 0);
    one_step(&mut session, |s| potentials_step(s, Step::Add)).unwrap();
    assert_eq!(session.prj.potentials.len(), n + 1);
    assert_eq!(session.prj.potentials[n].name, format!("P{}", n + 1));
    let name = session.prj.potentials[1].name.clone();
    one_step(&mut session, |s| potentials_step(s, Step::Remove(1, name.clone()))).unwrap();
    assert_eq!(session.prj.potentials.len(), n);
    assert!(session.prj.potentials.iter().all(|d| d.name != name));
}

#[test]
fn a_removal_of_a_row_that_changed_is_refused_and_changes_nothing() {
    let mut session = with_potentials();
    let (before, rev) = (project(&session), session.history.rev);
    let name = session.prj.potentials[0].name.clone();
    // Another row holds the name, or the row is gone.
    assert!(potentials_step(&mut session, Step::Remove(1, name)).is_err());
    assert!(potentials_step(&mut session, Step::Remove(0, "no such potential".into())).is_err());
    assert!(potentials_step(&mut session, Step::Remove(99, "x".into())).is_err());
    assert_eq!((project(&session), session.history.rev), (before, rev));
    assert!(!session.has_open_ops());
}

#[test]
fn colour_codes_of_the_project_are_added_typed_and_removed_unless_used() {
    // Issue #889.
    let mut session = with_potentials();
    one_step(&mut session, |s| potentials_step(s, Step::AddCode)).unwrap();
    assert_eq!(session.prj.wire_defaults.colors, vec![ColorCode { rgb: NEW_CODE_RGB, ..Default::default() }]);
    let mut d = draft(&session);
    d.wire_defaults.colors[0].code = "LBU".into();
    d.wire_defaults.colors[0].name = "light blue".into();
    d.potentials.iter_mut().find(|p| p.name == "N").unwrap().color = "LBU".into();
    open_potentials(&mut session, d).unwrap();
    session.commit(true);
    assert!(Palette::of(&session.prj).knows("LBU"));
    frame(&mut session);
    let (before, rev) = (project(&session), session.history.rev);
    let refusal = potentials_step(&mut session, Step::RemoveCode(0, "LBU".into())).unwrap_err();
    assert!(refusal.contains("LBU") && refusal.contains('1'), "{refusal}");
    assert!(potentials_step(&mut session, Step::RemoveCode(0, "DBU".into())).is_err(), "another code in the row");
    assert_eq!((project(&session), session.history.rev), (before, rev));
    let mut d = draft(&session);
    d.potentials.iter_mut().find(|p| p.name == "N").unwrap().color = "BU".into();
    open_potentials(&mut session, d).unwrap();
    session.commit(true);
    one_step(&mut session, |s| potentials_step(s, Step::RemoveCode(0, "LBU".into()))).unwrap();
    assert!(session.prj.wire_defaults.colors.is_empty());
}

#[test]
fn typing_is_one_step_when_the_typing_ends() {
    let mut session = with_potentials();
    let before = project(&session);
    let rev = session.history.rev;
    for (text, colors) in [("Mo", false), ("Motor", true)] {
        let mut d = draft(&session);
        d.potentials[0].description = text.into();
        d.wire_colors = colors;
        d.wire_defaults.color = "BU".into();
        open_potentials(&mut session, d).unwrap();
    }
    assert_eq!(session.history.rev, rev, "still open");
    session.commit(true);
    assert_eq!(session.history.rev, rev + 1, "one undo step");
    let after = project(&session);
    assert_eq!((after.potentials[0].description.as_str(), after.wire_colors, after.wire_defaults.color.as_str()), ("Motor", true, "BU"));
    session.undo();
    assert_eq!(project(&session), before);
    session.redo();
    assert_eq!(project(&session), after);
}

#[test]
fn typing_that_changes_nothing_writes_nothing() {
    let mut session = with_potentials();
    let writes = session.prj.writes();
    let same = draft(&session);
    open_potentials(&mut session, same).unwrap();
    assert_eq!(session.prj.writes(), writes);
    assert!(!session.has_open_ops());
}

#[test]
fn a_click_commits_the_typing_before_it_as_a_step_of_its_own() {
    let mut session = with_potentials();
    let rev = session.history.rev;
    let mut d = draft(&session);
    d.potentials[0].description = "typed".into();
    open_potentials(&mut session, d).unwrap();
    potentials_step(&mut session, Step::Add).unwrap();
    assert_eq!(session.history.rev, rev + 2);
    session.undo();
    assert_eq!(session.prj.potentials[0].description, "typed");
}

#[test]
fn a_refusal_stays_on_top_of_the_pane_through_idle_frames_until_the_user_acts() {
    let mut session = with_potentials();
    let ctx = egui::Context::default();
    let shown = |ctx: &egui::Context| ctx.data(|d| d.get_temp::<String>(egui::Id::unique(ERROR_KEY)));
    let refusal = potentials_step(&mut session, Step::Remove(0, "no such potential".into())).unwrap_err();
    keep_refusal(&ctx, ERROR_KEY, Some(refusal.clone()), true);
    for n in 0..3 {
        ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900., 700.))), time: Some(f64::from(n) * 0.1), ..Default::default() }, |ui| {
            potentials_pane(&mut session, ui);
        })
        .drop_without_applying_deltas();
        assert_eq!(shown(&ctx), Some(refusal.clone()), "frame {n}");
    }
    // A click that ran takes it away.
    keep_refusal(&ctx, ERROR_KEY, None, true);
    assert_eq!(shown(&ctx), None);
}
