use super::*;
// uses of the module
use super::super::App;
use openecraft_core::symbols::{self, PictureSource};
use openecraft_core::symlib;
use egui::vec2;

const BOARD: &str = r#"<svg viewBox="0 0 20 10"><rect x="0" y="0" width="20" height="10" fill="none" stroke="black"/></svg>"#;

/// Loads `BOARD` as a symbol, draws the pane at `width` x `height` and checks the symbol fills most of the canvas.
fn picture_is_fitted(ctx: &egui::Context, app: &mut App, width: f32, height: f32) {
    // The canvas was zoomed in and panned elsewhere before.
    (app.symed.zoom, app.symed.pan) = (40.0, vec2(300.0, -200.0));
    app.symbol_image_loaded(ctx, "board.svg", BOARD.as_bytes());
    ctx.run_ui(screen(width, height), |ui| app.symbol_editor_pane(ui)).drop_without_applying_deltas();
    let se = &app.symed;
    let u = app.session.prj.symbols.iter().find(|u| se.sel.as_ref() == Some(&u.key)).expect("selected");
    let b = symbols::bounds_of(&u.prims, u.pins.iter().map(|pin| pin.pos));
    let view = se.view.size();
    for q in [b.min, b.max] {
        let s = view / 2.0 + se.pan + vec2(q.x, q.y) * se.zoom;
        assert!((0.0..=view.x).contains(&s.x) && (0.0..=view.y).contains(&s.y), "{q:?} at {s:?} in {view:?}");
    }
    let (w, h) = ((b.max.x - b.min.x) * se.zoom, (b.max.y - b.min.y) * se.zoom);
    assert!(w > view.x / 2.0 || h > view.y / 2.0, "{w}x{h} in {view:?}");
}

#[test]
fn a_symbol_made_from_a_picture_is_shown_whole() {
    let (ctx, mut app) = app_with_symbols();
    picture_is_fitted(&ctx, &mut app, 1400.0, 1000.0);
}

#[test]
fn the_first_symbol_of_a_project_is_fitted_to_the_canvas_drawn_after_it() {
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    let mut prj = openecraft_core::sample::demo_project();
    prj.symbols.clear();
    app.replace_project(prj, None);
    app.session.commit(true);
    // No canvas was drawn yet: it is the large one of the window that counts, not the default.
    picture_is_fitted(&ctx, &mut app, 1800.0, 1200.0);
    assert!(app.symed.view.size().x > CANVAS.x * 2.0);
}

fn app_with_symbols() -> (egui::Context, App) {
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    let mut prj = openecraft_core::sample::demo_project();
    prj.symbols.clear();
    let def = symbols::library().first().expect("a built-in symbol");
    let u = symlib::from_def(def, &prj.symbols);
    prj.symbols.push(u);
    let mut pic = prj.symbols[0].clone();
    pic.key = "picture".into();
    pic.prims.push(Prim::PartPicture { corners: [p(-4.0, -4.0), p(4.0, -4.0), p(4.0, 4.0), p(-4.0, 4.0)], source: PictureSource::Part(1), name: String::new(), data: Default::default() });
    prj.symbols.push(pic);
    app.replace_project(prj, None);
    app.session.commit(true);
    (ctx, app)
}

fn frame(app: &mut App, ctx: &egui::Context) {
    let input = egui::RawInput { time: Some(0.0), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400., 1000.))), ..Default::default() };
    ctx.run_ui(input, |ui| app.symbol_editor_pane(ui)).drop_without_applying_deltas();
}

/// Runs `act`, checks it was one undo step with the name `command` that undoes and redoes exactly.
fn one_step(app: &mut App, command: &str, act: impl FnOnce(&mut App)) {
    let (before, rev) = (app.session.prj.clone(), app.session.history.rev);
    let told = app.messages.len();
    act(app);
    assert_eq!(app.messages.len(), told, "{command} refused");
    assert_eq!(app.session.history.rev, rev + 1, "{command} is one undo step");
    assert_eq!(app.session.history.log().entries().last().unwrap().txn.command, command);
    let after = app.session.prj.clone();
    assert_ne!(after, before);
    app.session.undo();
    assert_eq!(app.session.prj, before, "{command} undone");
    app.session.redo();
    assert_eq!(app.session.prj, after, "{command} redone");
}

#[test]
fn drawing_the_pane_writes_nothing() {
    let (ctx, mut app) = app_with_symbols();
    let (prj, rev) = (app.session.prj.clone(), app.session.history.rev);
    frame(&mut app, &ctx);
    frame(&mut app, &ctx);
    assert!(!app.session.has_open_ops());
    assert_eq!((app.session.prj.clone(), app.session.history.rev), (prj, rev));
}

fn file() -> openecraft_core::document::Document {
    openecraft_core::document::Document { name: "a.png".into(), data: "AAAA".to_string().into() }
}

#[test]
fn each_library_action_is_one_named_undo_step() {
    let (ctx, mut app) = app_with_symbols();
    let key = app.session.prj.symbols[0].key.clone();
    one_step(&mut app, "copy_user_symbol", |app| app.symbol_step(&ctx, Step::Copy { index: 0, key }));
    assert_eq!(app.session.prj.symbols.len(), 3);
    assert_eq!(app.symed.sel.as_ref(), Some(&app.session.prj.symbols[2].key));
    let copy = app.session.prj.symbols[2].key.clone();
    one_step(&mut app, "remove_user_symbol", |app| app.symbol_step(&ctx, Step::Remove { index: 2, key: copy }));
    // New and Copy built-in: the symbols the pane builds while it is drawn.
    for (command, name) in [("new_user_symbol", "Symbol"), ("copy_builtin_symbol", "Built-in")] {
        let mut u = UserSymbol::default();
        u.name = name.into();
        u.key = symlib::new_key(&app.session.prj.symbols, &u.name);
        let key = u.key.clone();
        one_step(&mut app, command, |app| app.symbol_step(&ctx, Step::Add { command, symbol: Box::new(u) }));
        assert_eq!(app.symed.sel, Some(key));
    }
    let svg = r#"<svg viewBox="0 0 20 10"><rect x="0" y="0" width="20" height="10"/></svg>"#;
    let u = openecraft_core::symbol_image::symbol(&app.session.prj.symbols, "board", "board.svg", svg.as_bytes(), openecraft_core::symbol_image::WIDTH, None, Vec::new()).unwrap();
    one_step(&mut app, "create_symbol_from_image", |app| app.symbol_step(&ctx, Step::Add { command: "create_symbol_from_image", symbol: Box::new(u) }));
}

#[test]
fn the_fallback_image_goes_to_the_part_picture_chosen_when_the_dialog_opened() {
    let (ctx, mut app) = app_with_symbols();
    let prim = app.session.prj.symbols[1].prims.len() - 1;
    app.symed.picture_target = Some(("picture".into(), prim));
    one_step(&mut app, "set_part_picture", |app| app.symbol_picture_loaded(&ctx, file()));
    let Prim::PartPicture { name, data, .. } = &app.session.prj.symbols[1].prims[prim] else { panic!("part picture") };
    assert_eq!((name.as_str(), data.as_str()), ("a.png", "AAAA"));
    assert!(app.symed.picture_target.is_none());
}

#[test]
fn a_part_picture_removed_while_the_dialog_was_open_is_refused() {
    let (ctx, mut app) = app_with_symbols();
    let prim = app.session.prj.symbols[1].prims.len() - 1;
    app.symed.picture_target = Some(("picture".into(), prim));
    app.session.edit(openecraft_core::engine::Origin::Editor, "remove_prim", |prj| { prj.symbols[1].prims.truncate(prim); });
    let (prj, rev, told) = (app.session.prj.clone(), app.session.history.rev, app.messages.len());
    app.symbol_picture_loaded(&ctx, file());
    assert_eq!(app.messages.len(), told + 1, "an error is told");
    assert_eq!((app.session.prj.clone(), app.session.history.rev), (prj, rev));
    // No dialog was opened for it either: told, not silent.
    app.symbol_picture_loaded(&ctx, file());
    assert_eq!(app.messages.len(), told + 2);
    assert_eq!(app.session.history.rev, rev);
}

#[test]
fn a_symbol_still_placed_is_not_removed() {
    let (ctx, mut app) = app_with_symbols();
    let key = app.session.prj.symbols[0].key.clone();
    app.session.edit(openecraft_core::engine::Origin::Editor, "place", |prj| prj.pages[0].symbols.push(openecraft_core::model::SymbolInst { sym: key.clone(), ..Default::default() }));
    assert_eq!(symlib::usage(&app.session.prj, &key), 1);
    let (prj, rev, told) = (app.session.prj.clone(), app.session.history.rev, app.messages.len());
    app.symbol_step(&ctx, Step::Remove { index: 0, key });
    assert_eq!(app.messages.len(), told + 1);
    assert_eq!((app.session.prj.clone(), app.session.history.rev), (prj, rev));
}

#[test]
fn a_stale_target_is_refused_and_changes_nothing() {
    let (ctx, mut app) = app_with_symbols();
    let file = file;
    let stale = vec![
        Step::Copy { index: 0, key: "other".into() },
        Step::Copy { index: 9, key: "other".into() },
        Step::Remove { index: 1, key: "other".into() },
        Step::PartPicture { key: "gone".into(), prim: 0, file: file() },
        Step::PartPicture { key: "picture".into(), prim: 0, file: file() },
        Step::PartPicture { key: "picture".into(), prim: 99, file: file() },
    ];
    for step in stale {
        let (prj, rev, told) = (app.session.prj.clone(), app.session.history.rev, app.messages.len());
        app.symbol_step(&ctx, step);
        assert_eq!(app.messages.len(), told + 1, "an error is told");
        assert_eq!((app.session.prj.clone(), app.session.history.rev), (prj, rev));
    }
}

fn screen(width: f32, height: f32) -> egui::RawInput {
    egui::RawInput { time: Some(0.0), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height))), ..Default::default() }
}

fn canvas_after_frame(width: f32, height: f32) -> egui::Rect {
    let (ctx, mut app) = app_with_symbols();
    ctx.run_ui(screen(width, height), |ui| app.symbol_editor_pane(ui)).drop_without_applying_deltas();
    app.symed.view
}

#[test]
fn the_canvas_grows_with_the_window() {
    let (small, large) = (canvas_after_frame(900.0, 600.0).size(), canvas_after_frame(1800.0, 1200.0).size());
    assert!(large.x > small.x + 500.0 && large.y > small.y + 300.0, "{small:?} -> {large:?}");
    assert!(large.x > CANVAS.x && large.y > CANVAS.y);
}

#[test]
fn the_canvas_leaves_the_properties_alone_in_a_narrow_pane() {
    for width in [400.0, 435.0, 550.0, 700.0] {
        let (ctx, mut app) = app_with_symbols();
        ctx.run_ui(screen(width, 700.0), |ui| app.symbol_editor_pane(ui)).drop_without_applying_deltas();
        let se = &app.symed;
        assert!(se.list.max.x <= se.props.min.x + 0.5, "{width}: list {:?} over properties {:?}", se.list, se.props);
        assert!(se.view.max.x <= se.props.min.x + 0.5, "{width}: canvas {:?} over properties {:?}", se.view, se.props);
        assert!(se.view.width() > 20.0 || width < 500.0, "{width}: canvas {:?}", se.view);
    }
}

#[test]
fn a_floating_window_does_not_grow_by_itself() {
    let (ctx, mut app) = app_with_symbols();
    let mut sizes = Vec::new();
    for i in 0..6 {
        let mut input = screen(1400.0, 1000.0);
        input.time = Some(f64::from(i) * 0.1);
        let mut size = egui::Vec2::ZERO;
        ctx.run_ui(input, |ui| {
            let r = egui::Window::new("symbols").default_size([960.0, 640.0]).max_size([1300.0, 900.0]).show(ui.ctx(), |ui| app.symbol_editor_pane(ui));
            size = r.map(|r| r.response.rect.size()).unwrap_or_default();
        })
        .drop_without_applying_deltas();
        sizes.push(size);
    }
    assert!(sizes.windows(2).all(|w| (w[1] - w[0]).abs().max_elem() < 1.0), "{sizes:?}");
}

#[test]
fn an_edit_in_the_symbol_stays_open_and_is_one_step_when_the_gesture_ends() {
    let (ctx, mut app) = app_with_symbols();
    let (before, rev) = (app.session.prj.clone(), app.session.history.rev);
    // Two frames of typing the name: one open edit.
    for name in ["M", "Motor"] {
        let mut u = app.session.prj.symbols[0].clone();
        u.name = name.into();
        open_symbol(&mut app.session, 0, u).unwrap();
        frame(&mut app, &ctx);
    }
    assert!(app.session.has_open_ops());
    assert_eq!(app.session.history.rev, rev, "nothing committed while typing");
    assert!(app.session.commit(true));
    assert_eq!(app.session.history.rev, rev + 1);
    let after = app.session.prj.clone();
    assert_eq!(after.symbols[0].name, "Motor");
    app.session.undo();
    assert_eq!(app.session.prj, before);
    app.session.redo();
    assert_eq!(app.session.prj, after);
}

#[test]
fn an_edit_of_a_symbol_no_longer_there_is_refused_and_changes_nothing() {
    let (_, mut app) = app_with_symbols();
    let before = app.session.prj.clone();
    let mut u = app.session.prj.symbols[0].clone();
    u.key = "gone".into();
    assert!(open_symbol(&mut app.session, 0, u).is_err());
    let first = app.session.prj.symbols[0].clone();
    assert!(open_symbol(&mut app.session, 7, first).is_err());
    assert!(!app.session.has_open_ops());
    assert_eq!(app.session.prj, before);
}

#[test]
fn a_symbol_with_a_measure_that_is_not_a_number_is_drawn_without_writing() {
    let (ctx, mut app) = app_with_symbols();
    let mut prj = openecraft_core::model::Project::clone(&app.session.prj);
    prj.symbols[0].prims.push(Prim::Line { a: p(f32::NAN, 0.0), b: p(1.0, 1.0), dashed: false });
    app.replace_project(prj, None);
    app.session.commit(true);
    app.symed.sel = Some(app.session.prj.symbols[0].key.clone());
    let (writes, rev) = (app.session.prj.writes(), app.session.history.rev);
    frame(&mut app, &ctx);
    frame(&mut app, &ctx);
    assert!(!app.session.has_open_ops());
    assert_eq!((app.session.prj.writes(), app.session.history.rev), (writes, rev));
}

#[test]
fn selecting_a_field_or_text_does_not_overflow_the_properties_panel() {
    use openecraft_core::symbols::{Anchor, BlockAlign, BlockRow, FieldKind, PropertyBlock};
    use openecraft_core::symlib::Hit;

    let cases: [(&str, Prim); 3] = [
        ("field", Prim::Field { kind: FieldKind::Tag, pos: p(4.0, 4.0), size: 2.5, anchor: Anchor::Left, angle: None }),
        ("text", Prim::Text { pos: p(0.0, 0.0), text: "Sample".into(), size: 2.5, anchor: Anchor::Left, angle: None, color: None }),
        ("block", Prim::PropertyBlock(PropertyBlock {
            rows: vec![BlockRow::Field(FieldKind::FunctionText)],
            pos: p(4.0, 4.0), step: p(0.0, 3.0), size: 2.5, anchor: Anchor::Left, angle: 0.0, align: BlockAlign::Start, color: None,
        })),
    ];

    for width in [700.0, 960.0] {
        for (name, prim) in cases.clone() {
            let (ctx, mut app) = app_with_symbols();
            let mut prj = openecraft_core::model::Project::clone(&app.session.prj);
            let idx = prj.symbols[0].prims.len();
            prj.symbols[0].prims.push(prim);
            let key = prj.symbols[0].key.clone();
            app.replace_project(prj, None);
            app.session.commit(true);
            app.symed.sel = Some(key);

            // First two frames with nothing selected to establish baseline panel width.
            for i in 0..2 {
                let mut input = screen(width, 700.0);
                input.time = Some(f64::from(i) * 0.1);
                ctx.run_ui(input, |ui| app.symbol_editor_pane(ui)).drop_without_applying_deltas();
            }
            let baseline_props = app.symed.props;

            // Now select the element and render three more frames.
            app.symed.hit = Some(Hit::Prim(idx));
            for i in 2..5 {
                let mut input = screen(width, 700.0);
                input.time = Some(f64::from(i) * 0.1);
                ctx.run_ui(input, |ui| app.symbol_editor_pane(ui)).drop_without_applying_deltas();
            }
            let se = &app.symed;
            assert!(se.view.max.x <= se.props.min.x + 0.5, "{width}/{name}: canvas {:?} overlaps props {:?}", se.view, se.props);
            assert!(se.props.max.x <= width + 0.5, "{width}/{name}: props {:?} overflow right edge {width}", se.props);
            assert!(
                se.props.width() <= baseline_props.width() + 5.0,
                "{width}/{name}: props widened from {:.1} to {:.1} (baseline={baseline_props:?}, now={:?})",
                baseline_props.width(),
                se.props.width(),
                se.props,
            );
        }
    }
}

#[test]
fn a_copy_and_a_symbol_of_another_library_have_no_place_in_the_manual_order() {
    let (ctx, mut app) = app_with_symbols();
    let key = app.session.prj.symbols[0].key.clone();
    app.session.edit(openecraft_core::engine::Origin::Editor, "order", |prj| prj.symbols[0].sort_key = "V".into());
    app.symbol_step(&ctx, Step::Copy { index: 0, key });
    assert!(app.session.prj.symbols.last().unwrap().sort_key.is_empty());
    let mut u = app.session.prj.symbols[0].clone();
    u.name = "Motor".into();
    open_symbol(&mut app.session, 0, u.clone()).unwrap();
    assert_eq!(app.session.prj.symbols[0].sort_key, "V", "another name keeps the place");
    u.library = "Another library".into();
    open_symbol(&mut app.session, 0, u).unwrap();
    assert!(app.session.prj.symbols[0].sort_key.is_empty());
}
