use super::*;

/// Draws a frame of a canvas without a window.
fn frame(ctx: &egui::Context, kind: Kind, studio: &mut Studio) {
    let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 600.0))), ..Default::default() };
    ctx.run_ui(input, |ui| show(ui, kind, studio, false)).drop_without_applying_deltas();
}

#[test]
fn both_views_draw_the_examples() {
    let ctx = egui::Context::default();
    setup(&ctx);
    let mut studio = Studio::default();
    // A first circuit, the project the page starts with and one with a line-up and rooms.
    let shown = ["lamp_circuit", crate::studio::FIRST_EXAMPLE, "cabinet_lineup"];
    for example in openecraft_core::sample::EXAMPLES.iter().filter(|e| shown.contains(&e.key)) {
        studio.open(example.key).unwrap();
        // The frame while the project opens shows the progress.
        frame(&ctx, Kind::Schematic, &mut studio);
        studio.settle();
        let before = studio.session.prj.clone();
        for kind in [Kind::Schematic, Kind::Layout] {
            frame(&ctx, kind, &mut studio);
            frame(&ctx, kind, &mut studio);
        }
        assert!(studio.session.prj == before, "{}: drawing changes nothing", example.key);
        assert!(!studio.session.history.can_undo(), "{}", example.key);
    }
}

#[test]
fn views_have_names() {
    assert_eq!(Kind::from_name("schematic"), Some(Kind::Schematic));
    assert_eq!(Kind::from_name("layout"), Some(Kind::Layout));
    assert_eq!(Kind::from_name("x"), None);
}

#[test]
fn the_page_editor_shows_the_running_simulation() {
    let ctx = egui::Context::default();
    setup(&ctx);
    let mut studio = Studio::default();
    studio.settle();
    frame(&ctx, Kind::Schematic, &mut studio);
    assert!(studio.editor.live.is_none() && !studio.editor.read_only);
    studio.simulate(true).unwrap();
    let before = studio.session.prj.clone();
    frame(&ctx, Kind::Schematic, &mut studio);
    frame(&ctx, Kind::Schematic, &mut studio);
    assert!(studio.editor.live.is_some() && studio.editor.read_only);
    assert!(studio.session.prj == before && !studio.session.history.can_undo(), "simulating changes nothing");
    studio.simulate(false).unwrap();
    frame(&ctx, Kind::Schematic, &mut studio);
    assert!(studio.editor.live.is_none() && !studio.editor.read_only);
}

fn right() -> egui::Event {
    egui::Event::Key { key: egui::Key::ArrowRight, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }
}

/// A frame of a canvas with `events`.
fn frame_with(ctx: &egui::Context, kind: Kind, studio: &mut Studio, events: Vec<egui::Event>) {
    let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 600.0))), events, ..Default::default() };
    ctx.run_ui(input, |ui| show(ui, kind, studio, false)).drop_without_applying_deltas();
}

/// Checks that `act` made one undo step (with the name `command`, when given) that undoes and redoes exactly.
fn one_step(studio: &mut Studio, command: Option<&str>, act: impl FnOnce(&mut Studio)) {
    let (before, rev) = (studio.session.prj.clone(), studio.session.history.rev);
    act(studio);
    assert_eq!(studio.session.history.rev, rev + 1, "one undo step");
    if let Some(command) = command {
        assert_eq!(studio.session.history.log().entries().last().unwrap().txn.command, command);
    }
    let after = studio.session.prj.clone();
    assert_ne!(after, before);
    studio.session.undo();
    assert_eq!(studio.session.prj, before, "undone");
    studio.session.redo();
    assert_eq!(studio.session.prj, after, "redone");
}

#[test]
fn a_move_in_the_schematic_is_one_undo_step() {
    let ctx = egui::Context::default();
    setup(&ctx);
    let mut studio = Studio::default();
    studio.settle();
    frame(&ctx, Kind::Schematic, &mut studio);
    let page = studio.session.page;
    let id = studio.session.prj.pages[page].symbols[0].id;
    studio.editor.selection.insert(id);
    one_step(&mut studio, None, |studio| frame_with(&ctx, Kind::Schematic, studio, vec![right()]));
}

#[test]
fn delete_completely_in_the_layout_is_the_named_step_of_the_editor() {
    let ctx = egui::Context::default();
    setup(&ctx);
    let mut studio = Studio::default();
    studio.open("cabinet_lineup").unwrap();
    frame(&ctx, Kind::Layout, &mut studio);
    studio.settle();
    frame(&ctx, Kind::Layout, &mut studio);
    let prj = &studio.session.prj;
    let item = prj.layout.enclosures.iter().enumerate().find_map(|(ei, e)| e.items.iter().find(|i| !i.tag.is_empty() && openecraft_core::panel::locate(prj, &i.tag).is_some_and(|(k, x)| k == ei && x.id == i.id)).map(|i| (ei, i.id))).expect("a placed device");
    let pick = openecraft_core::cross_select::LayoutPick { items: vec![item], ..Default::default() };
    assert!(studio.panel.cross_select(&studio.session.prj, &studio.session.analysis, &pick));
    studio.panel.request_delete();
    one_step(&mut studio, Some("delete_layout_completely"), |studio| frame(&ctx, Kind::Layout, studio));
    assert!(studio.panel.selection.is_empty());
}
