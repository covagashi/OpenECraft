use super::*;
// uses of the module
use super::super::App;
use crate::session::Session;
use openecraft_core::model::Project;

fn app() -> (egui::Context, App) {
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    app.replace_project(openecraft_core::sample::demo_project(), None);
    (ctx, app)
}

fn project(session: &Session) -> Project {
    Project::clone(&session.prj)
}

#[test]
fn drawing_the_pane_writes_nothing() {
    let (ctx, mut app) = app();
    let (rev, writes) = (app.session.history.rev, app.session.prj.writes());
    let before = project(&app.session);
    for _ in 0..2 {
        ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900., 1200.))), ..Default::default() }, |ui| {
            app.xref_body(ui);
        })
        .drop_without_applying_deltas();
    }
    assert_eq!((app.session.history.rev, app.session.prj.writes()), (rev, writes));
    assert!(!app.session.has_open_ops());
    assert_eq!(project(&app.session), before);
}

#[test]
fn typing_and_clicking_are_one_step_when_the_gesture_ends() {
    let mut session = Session::new(openecraft_core::sample::demo_project(), None);
    let before = project(&session);
    let rev = session.history.rev;
    for prefix in ["=", "=/"] {
        let mut x = session.prj.xref.clone();
        x.prefix = prefix.into();
        x.row = true;
        x.row_separator = Some(String::new());
        x.interruptions = InterruptionMode::Star;
        open_xref(&mut session, x).unwrap();
    }
    assert_eq!(session.history.rev, rev, "still open");
    session.commit(true);
    assert_eq!(session.history.rev, rev + 1, "one undo step");
    let after = project(&session);
    assert_eq!((session.prj.xref.prefix.as_str(), session.prj.xref.row, session.prj.xref.row_separator.as_deref(), session.prj.xref.interruptions), ("=/", true, Some(""), InterruptionMode::Star));
    session.undo();
    assert_eq!(project(&session), before);
    session.redo();
    assert_eq!(project(&session), after);
}

#[test]
fn the_same_settings_again_are_no_edit_and_a_change_back_leaves_no_step() {
    let mut session = Session::new(openecraft_core::sample::demo_project(), None);
    let rev = session.history.rev;
    let same = session.prj.xref.clone();
    open_xref(&mut session, same.clone()).unwrap();
    assert!(!session.has_open_ops());
    let mut x = same.clone();
    x.separator = "-".into();
    open_xref(&mut session, x).unwrap();
    assert!(session.has_open_ops());
    open_xref(&mut session, same).unwrap();
    session.commit(true);
    assert_eq!(session.history.rev, rev);
}
