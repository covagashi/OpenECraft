use super::*;

fn app(prj: openecraft_core::model::Project) -> (egui::Context, App) {
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    app.replace_project(prj, None);
    app.session.commit(true);
    app.session.page = 1;
    (ctx, app)
}

/// A frame of the page pane with `events`.
fn frame(app: &mut App, ctx: &egui::Context, events: Vec<egui::Event>) {
    let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400., 900.))), events, ..Default::default() };
    ctx.run_ui(input, |ui| {
        let idx = std::mem::take(&mut app.session.index);
        app.page_pane(ui, &idx);
        app.session.index = idx;
    })
    .drop_without_applying_deltas();
}

fn right() -> egui::Event {
    egui::Event::Key { key: egui::Key::ArrowRight, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }
}

#[test]
fn drawing_the_page_writes_nothing() {
    let (ctx, mut app) = app(openecraft_core::sample::demo_project());
    let (prj, rev, writes) = (app.session.prj.clone(), app.session.history.rev, app.session.prj.writes());
    frame(&mut app, &ctx, vec![]);
    frame(&mut app, &ctx, vec![]);
    assert!(!app.session.has_open_ops());
    assert_eq!(app.session.prj.writes(), writes, "an idle frame copies and writes nothing");
    assert!(!app.session.commit(true));
    assert_eq!((app.session.prj.clone(), app.session.history.rev), (prj, rev));
}

/// Moves the first symbol of the page shown by the arrow key: one undo step, undone and redone exactly.
fn nudge_is_one_step(prj: openecraft_core::model::Project) {
    let ids: Vec<u64> = prj.pages.iter().map(|p| p.id).collect();
    let (ctx, mut app) = app(prj);
    assert_eq!(app.session.prj.pages.iter().map(|p| p.id).collect::<Vec<_>>(), ids, "opened as it was");
    let page = app.session.page;
    let sym = app.session.prj.pages[page].symbols[0].clone();
    app.editor.selection.insert(sym.id);
    app.editor.keys_active = true;
    let (before, rev) = (app.session.prj.clone(), app.session.history.rev);
    frame(&mut app, &ctx, vec![right()]);
    assert!(app.session.has_open_ops(), "the move stays open until the frame commits");
    assert!(app.session.commit(true));
    assert_eq!(app.session.history.rev, rev + 1, "one undo step");
    let after = app.session.prj.clone();
    assert!(after.pages[page].symbols[0].pos.x > sym.pos.x, "moved right");
    app.session.undo();
    assert_eq!(app.session.prj, before, "undone");
    app.session.redo();
    assert_eq!(app.session.prj, after, "redone");
}

#[test]
fn a_move_on_the_page_is_one_step_with_exact_undo_and_redo() {
    nudge_is_one_step(openecraft_core::sample::demo_project());
}

#[test]
fn a_move_on_a_page_of_an_old_project_with_repeated_page_ids_and_names_is_one_step() {
    let mut prj = openecraft_core::sample::demo_project();
    for page in &mut prj.pages {
        page.id = 0;
        page.name = "1".into();
    }
    nudge_is_one_step(prj);
}

/// A whole frame of the application, as the window draws it.
fn app_frame(app: &mut App, ctx: &egui::Context, events: Vec<egui::Event>, time: f64) {
    let mut frame = eframe::Frame::_new_kittest();
    let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400., 900.))), events, time: Some(time), ..Default::default() };
    ctx.run_ui(input, |ui| eframe::App::ui(app, ui, &mut frame)).drop_without_applying_deltas();
}

/// Whether the copy of the page drag is kept, as the next frame takes it; it stays kept.
fn copy_kept(app: &mut App) -> bool {
    let copy = app.page_copy.take(&app.session.prj);
    let kept = copy.is_some();
    app.page_copy.keep(&app.session.prj, copy);
    kept
}

#[test]
fn the_frames_of_a_drag_in_the_application_copy_the_project_once() {
    let (ctx, mut app) = app(openecraft_core::sample::demo_project());
    app.session.wait_opened(&app.plugins);
    for i in 0..3 {
        app_frame(&mut app, &ctx, vec![], f64::from(i));
    }
    let page = app.session.page;
    let sym = app.session.prj.pages[page].symbols[0].clone();
    let at = openecraft_core::ops::item_bounds(&app.session.prj.symbol_table(), &app.session.prj.pages[page], sym.id).expect("drawn").center();
    let from = app.editor.to_screen(at);
    let (before, rev) = (app.session.prj.clone(), app.session.history.rev);
    let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    let mut time = 3.0;
    let mut next = |app: &mut App, events| {
        time += 0.1;
        app_frame(app, &ctx, events, time);
    };
    next(&mut app, vec![egui::Event::PointerMoved(from)]);
    next(&mut app, vec![button(from, true)]);
    for i in 1..=6 {
        next(&mut app, vec![egui::Event::PointerMoved(from + egui::vec2(15.0 * i as f32, 0.0))]);
        if i > 1 {
            assert!(copy_kept(&mut app), "frame {i} of the drag: the copy of the project is kept for the next one");
        }
    }
    let to = from + egui::vec2(90.0, 0.0);
    next(&mut app, vec![button(to, false)]);
    next(&mut app, vec![]);
    assert!(!copy_kept(&mut app), "the end of the drag drops the copy");
    assert_eq!(app.session.history.rev, rev + 1, "the drag is one undo step");
    let moved = app.session.prj.pages[page].symbols.iter().find(|s| s.id == sym.id).unwrap().pos;
    assert!(moved.x > sym.pos.x, "moved right");
    let after = app.session.prj.clone();
    app.session.undo();
    assert_eq!(app.session.prj, before);
    app.session.redo();
    assert_eq!(app.session.prj, after);
}
