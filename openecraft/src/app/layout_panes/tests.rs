use super::*;
// uses of the module
use super::super::test_steps::project;

fn app() -> (egui::Context, App) {
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    app.replace_project(openecraft_core::sample::demo_project(), None);
    (ctx, app)
}

fn draw(ctx: &egui::Context, app: &mut App, events: Vec<egui::Event>, f: impl FnMut(&mut App, &mut egui::Ui)) {
    let mut f = f;
    ctx.run_ui(egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200., 900.))), events, ..Default::default() }, |ui| f(app, ui))
        .drop_without_applying_deltas();
}

/// The column of the screen view `i` of [`all_views`] is drawn in, 300 wide.
fn column(i: usize) -> egui::Rect {
    egui::Rect::from_min_size(egui::pos2(300. * i as f32, 0.), egui::vec2(300., 900.))
}

/// Spaces, properties, the 2D / 3D view and the parts pane side by side, then the dialogs.
fn all_views(app: &mut App, ui: &mut egui::Ui) {
    let views: [fn(&mut App, &mut egui::Ui); 4] = [App::layout_spaces_pane, App::layout_properties_pane, App::layout_view_pane, App::parts_pane];
    for (i, view) in views.into_iter().enumerate() {
        ui.scope_builder(egui::UiBuilder::new().max_rect(column(i)), |ui| view(app, ui));
    }
    // As `layout_requests` draws them: only while one is open.
    if app.panel_ui.dialog_open() {
        let ctx = ui.ctx().clone();
        app.layout_view(&ctx, None, |v, prj, _, db| v.dialogs(&ctx, prj, db));
    }
}

#[test]
fn drawing_the_layout_views_writes_nothing() {
    let (ctx, mut app) = app();
    let (rev, writes) = (app.session.history.rev, app.session.prj.writes());
    let before = project(&app.session);
    // The pointer moves over the views: frames that may edit, compared with a fresh copy.
    for _ in 0..2 {
        draw(&ctx, &mut app, vec![egui::Event::PointerMoved(egui::pos2(300., 300.))], all_views);
    }
    assert_eq!((app.session.history.rev, app.session.prj.writes()), (rev, writes));
    assert!(!app.session.has_open_ops());
    assert_eq!(project(&app.session), before);
}

#[test]
fn a_frame_without_input_neither_copies_nor_compares_the_project() {
    use openecraft_core::engine::stats;
    let (ctx, mut app) = app();
    draw(&ctx, &mut app, Vec::new(), all_views);
    stats::reset();
    for _ in 0..3 {
        draw(&ctx, &mut app, Vec::new(), all_views);
    }
    let counts = stats::counts();
    assert_eq!((counts.projects_cloned, counts.pages_compared), (0, 0), "{counts:?}");
    // The dialogs of the panel layout are closed: `layout_requests` draws them on no copy, even in a frame with input.
    assert!(!app.panel_ui.dialog_open());
    // The pointer moves over the 2D / 3D view: it alone compares, on the copy kept; no view clones.
    stats::reset();
    draw(&ctx, &mut app, vec![egui::Event::PointerMoved(column(2).center())], all_views);
    let counts = stats::counts();
    assert_eq!((counts.projects_cloned, counts.pages_compared), (0, app.session.prj.pages.len()), "{counts:?}");
    // A drag begun in the 2D / 3D view and released over the parts pane: the 2D / 3D view alone compares.
    let button = |pressed| egui::Event::PointerButton { pos: column(2).center(), button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    draw(&ctx, &mut app, vec![button(true)], all_views);
    stats::reset();
    let end = column(3).center();
    let release = egui::Event::PointerButton { pos: end, button: egui::PointerButton::Primary, pressed: false, modifiers: Default::default() };
    draw(&ctx, &mut app, vec![egui::Event::PointerMoved(end), release], all_views);
    assert_eq!(stats::counts().pages_compared, 2 * app.session.prj.pages.len(), "the view of the press and the one under the pointer");
    // Over no view: nothing is compared.
    stats::reset();
    draw(&ctx, &mut app, vec![egui::Event::PointerMoved(egui::pos2(1250., 300.))], all_views);
    assert_eq!(stats::counts().pages_compared, 0);
    // A key with the pointer over no view: the active 2D / 3D view takes it, it alone compares.
    assert!(app.panel_ui.keys_active);
    stats::reset();
    let key = egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
    draw(&ctx, &mut app, vec![key], all_views);
    assert_eq!(stats::counts().pages_compared, app.session.prj.pages.len());
    // A change of the project in between: the next frame draws on a new copy.
    app.layout_view_as(true, |v, prj, _, _| v.new_room(prj));
    app.session.commit(true);
    stats::reset();
    draw(&ctx, &mut app, Vec::new(), all_views);
    assert_eq!(stats::counts().projects_cloned, 1);
}

/// A menu, context menu or combo box of a view is drawn beyond its rectangle: a click on one of its entries there may
/// edit the view, so the views compare while a popup is open (else the edit stayed on the copy and was lost at the next
/// write elsewhere).
#[test]
fn a_click_in_an_open_popup_outside_the_views_compares_them() {
    use openecraft_core::engine::stats;
    let (ctx, mut app) = app();
    draw(&ctx, &mut app, Vec::new(), all_views);
    let at = egui::pos2(1250., 300.);
    let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    // No popup open: a click over no view compares nothing.
    stats::reset();
    draw(&ctx, &mut app, vec![egui::Event::PointerMoved(at), button(true)], all_views);
    draw(&ctx, &mut app, vec![button(false)], all_views);
    assert_eq!(stats::counts().pages_compared, 0);
    // The same click with a popup open (an entry of a menu that reaches past the view): the views compare.
    egui::Popup::open_id(&ctx, egui::Id::unique("a menu of a view"));
    stats::reset();
    draw(&ctx, &mut app, vec![button(true)], all_views);
    assert!(stats::counts().pages_compared >= app.session.prj.pages.len(), "{:?}", stats::counts());
}

#[test]
fn a_change_of_a_view_stays_open_and_is_one_step_when_the_gesture_ends() {
    let (_, mut app) = app();
    let before = project(&app.session);
    let rev = app.session.history.rev;
    let rooms = before.layout.enclosures.len();
    app.layout_view_as(true, |v, prj, _, _| v.new_room(prj));
    assert!(app.session.has_open_ops(), "an open edit");
    assert_eq!(app.session.history.rev, rev, "still open");
    assert_eq!(app.session.prj.layout.enclosures.len(), rooms + 1);
    // The copy kept, not cloned again, is the project after the open edit: no later comparison writes old values back.
    openecraft_core::engine::stats::reset();
    let kept = app.view_copy.get(&app.session).clone();
    assert_eq!(openecraft_core::engine::stats::counts().projects_cloned, 0, "the copy is kept");
    assert!(openecraft_core::engine::diff(&app.session.prj, &kept).is_empty(), "the copy is the project");
    app.session.commit(true);
    assert_eq!(app.session.history.rev, rev + 1, "one undo step");
    let after = project(&app.session);
    app.session.undo();
    assert_eq!(project(&app.session), before);
    app.session.redo();
    assert_eq!(project(&app.session), after);
}

#[test]
fn a_refused_change_on_the_copy_changes_nothing() {
    let (_, mut app) = app();
    let (before, rev, writes) = (project(&app.session), app.session.history.rev, app.session.prj.writes());
    let error = super::super::open_copy(&mut app.session, |prj| {
        prj.layout.enclosures.clear();
        Err("no".to_string())
    });
    assert_eq!(error, Err("no".to_string()));
    assert_eq!((project(&app.session), app.session.history.rev, app.session.prj.writes()), (before, rev, writes));
    assert!(!app.session.has_open_ops());
}

/// A NaN in the project (a part read from a BMEcat file without a width): drawing writes nothing and says nothing,
/// an edit still goes in.
#[test]
fn a_nan_in_the_project_is_no_change_and_edits_still_go_in() {
    let (ctx, mut app) = app();
    let mut prj = openecraft_core::sample::demo_project();
    prj.parts.push(openecraft_core::parts::Part { number: "NAN.WIDTH".into(), width: f32::NAN, ..Default::default() });
    app.replace_project(prj, None);
    assert!(app.session.prj.parts.iter().any(|p| p.width.is_nan()), "the project holds the NaN");
    let (rev, writes, notes) = (app.session.history.rev, app.session.prj.writes(), app.messages.len());
    assert_eq!(super::super::open_copy(&mut app.session, |_| Ok(())), Ok(()));
    for _ in 0..2 {
        draw(&ctx, &mut app, vec![egui::Event::PointerMoved(egui::pos2(300., 300.))], all_views);
    }
    assert_eq!((app.session.history.rev, app.session.prj.writes(), app.messages.len()), (rev, writes, notes));
    assert!(!app.session.has_open_ops());
    assert!(app.panel_ui.status.is_empty(), "{}", app.panel_ui.status);
    let rooms = app.session.prj.layout.enclosures.len();
    app.layout_view_as(true, |v, prj, _, _| v.new_room(prj));
    // The edit goes in as an open edit; the engine records no step while a part differs from itself (as on master).
    assert!(app.session.has_open_ops(), "the edit went in: {}", app.panel_ui.status);
    assert_eq!(app.session.prj.layout.enclosures.len(), rooms + 1);
}

