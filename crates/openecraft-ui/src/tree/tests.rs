use super::*;

fn key(key: Key) -> Event {
    Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }
}

fn frame(ctx: &egui::Context, events: Vec<Event>) -> Vec<(Id, egui::Rect)> {
    frame_at(ctx, None, events)
}

/// Draws a tree a > b > c at `time` and returns the header ids and rects of the nodes shown.
fn frame_at(ctx: &egui::Context, time: Option<f64>, events: Vec<Event>) -> Vec<(Id, egui::Rect)> {
    let mut out = Vec::new();
    let raw = egui::RawInput { time, events, screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 400.0))), ..Default::default() };
    ctx.run_ui(raw, |ui| {
        // The tree in a pane of its own at the top left.
        let pane = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(200.0, 200.0));
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(pane));
        ui.set_clip_rect(pane);
        let ui = &mut ui;
        let a = node(ui, CollapsingHeader::new("a"), "a", |ui| {
            let b = node(ui, CollapsingHeader::new("b"), "b", |ui| {
                let c = node(ui, CollapsingHeader::new("c"), "c", |ui| ui.label("leaf"));
                (c.header_response.id, c.header_response.rect)
            });
            ((b.header_response.id, b.header_response.rect), b.body_returned)
        });
        out.push((a.header_response.id, a.header_response.rect));
        if let Some((b, c)) = a.body_returned {
            out.push(b);
            out.extend(c);
        }
    })
    .textures_delta
    .clear();
    out
}

fn is_open(ctx: &egui::Context, id: Id) -> bool {
    egui::collapsing_header::CollapsingState::load(ctx, id).is_some_and(|s| s.is_open())
}

fn click(ctx: &egui::Context, at: egui::Pos2) {
    let button = |pressed| Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    frame(ctx, vec![Event::PointerMoved(at), button(true)]);
    frame(ctx, vec![button(false)]);
}

#[test]
fn the_keys_of_a_tree() {
    assert_eq!(tree_key(&key(Key::Plus), false), Some(TreeKey::Expand));
    assert_eq!(tree_key(&key(Key::Minus), false), Some(TreeKey::Collapse));
    assert_eq!(tree_key(&key(Key::ArrowRight), false), None, "the arrows of a clicked node stay with the page");
    assert_eq!(tree_key(&key(Key::ArrowRight), true), Some(TreeKey::Expand));
    assert_eq!(tree_key(&key(Key::ArrowLeft), true), Some(TreeKey::Collapse));
    assert_eq!(tree_key(&Event::Text("*".into()), false), Some(TreeKey::ExpandAll));
    assert_eq!(tree_key(&key(Key::A), true), None);
    let ctrl = Event::Key { key: Key::Plus, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND };
    assert_eq!(tree_key(&ctrl, true), None, "Ctrl+Plus zooms");
}

#[test]
fn a_clicked_node_answers_the_keypad_without_taking_the_keyboard() {
    let ctx = egui::Context::default();
    let shown = frame(&ctx, vec![]);
    assert_eq!(shown.len(), 1, "closed at first");
    let (a, rect) = shown[0];
    click(&ctx, rect.center());
    assert!(is_open(&ctx, a), "the click opens it");
    assert_eq!(current(&ctx), Some(a));
    assert!(!ctx.egui_wants_keyboard_input(), "the keys of the page stay with the page");
    frame(&ctx, vec![key(Key::Minus)]);
    assert!(!is_open(&ctx, a));
    frame(&ctx, vec![key(Key::Plus)]);
    assert!(is_open(&ctx, a));
    frame(&ctx, vec![key(Key::ArrowLeft)]);
    assert!(is_open(&ctx, a), "Left moves the selection of the page, not the tree");
    // With the pointer elsewhere the keypad is left to the page.
    frame(&ctx, vec![Event::PointerMoved(egui::pos2(390.0, 390.0)), key(Key::Minus)]);
    assert!(is_open(&ctx, a));
    // Reached by Tab, the node also answers the arrow keys.
    ctx.memory_mut(|m| m.request_focus(a));
    frame(&ctx, vec![key(Key::ArrowLeft)]);
    assert!(!is_open(&ctx, a));
    frame(&ctx, vec![key(Key::ArrowRight)]);
    assert!(is_open(&ctx, a));
}

#[test]
fn star_opens_every_node_below_however_slow_the_frames() {
    let ctx = egui::Context::default();
    let (a, _) = frame(&ctx, vec![])[0];
    ctx.memory_mut(|m| m.request_focus(a));
    frame_at(&ctx, Some(0.0), vec![Event::Text("*".into())]);
    // Frames seconds apart: the nodes still open level by level, there is no deadline.
    let mut shown = Vec::new();
    for k in 1..40 {
        shown = frame_at(&ctx, Some(5.0 * f64::from(k)), vec![]);
    }
    assert_eq!(shown.len(), 3, "{shown:?}");
    assert!(shown.iter().all(|(id, _)| is_open(&ctx, *id)), "{shown:?}");
    assert!(ctx.data(|d| d.get_temp::<ExpandAll>(mark_id())).is_none(), "done once all are open");
    // Afterwards a node closes again on its own.
    let c = shown[2].0;
    ctx.memory_mut(|m| m.request_focus(c));
    frame(&ctx, vec![key(Key::Minus)]);
    assert!(!is_open(&ctx, c));
    assert!(is_open(&ctx, a));
}

/// A one-node tree in the pane at the top left, a text field beside it and, with `cover`,
/// an area in front of the pane. Returns the header id and rect of the node and the id of the field.
fn frame_beside(ctx: &egui::Context, text: &mut String, cover: bool, events: Vec<Event>) -> (Id, egui::Rect, Id) {
    let mut out = (Id::NULL, egui::Rect::NOTHING, Id::NULL);
    let raw = egui::RawInput { events, screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 400.0))), ..Default::default() };
    ctx.run_ui(raw, |ui| {
        let pane = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(200.0, 200.0));
        let mut tree = ui.new_child(egui::UiBuilder::new().max_rect(pane));
        tree.set_clip_rect(pane);
        let a = node(&mut tree, CollapsingHeader::new("a"), "a", |ui| ui.label("leaf"));
        let mut side = ui.new_child(egui::UiBuilder::new().max_rect(egui::Rect::from_min_size(egui::pos2(250.0, 0.0), egui::vec2(140.0, 40.0))));
        let field = side.add(egui::TextEdit::singleline(text)).id;
        out = (a.header_response.id, a.header_response.rect, field);
        if cover {
            egui::Area::new(Id::unique("tree_cover")).order(egui::Order::Foreground).fixed_pos(egui::Pos2::ZERO).show(ui.ctx(), |ui| {
                ui.allocate_exact_size(pane.size(), egui::Sense::click());
            });
        }
    })
    .textures_delta
    .clear();
    out
}

#[test]
fn keys_typed_into_a_text_field_or_over_a_window_stay_there() {
    let ctx = egui::Context::default();
    let mut text = String::new();
    let (a, rect, field) = frame_beside(&ctx, &mut text, false, vec![]);
    let button = |pressed| Event::PointerButton { pos: rect.center(), button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    frame_beside(&ctx, &mut text, false, vec![Event::PointerMoved(rect.center()), button(true)]);
    frame_beside(&ctx, &mut text, false, vec![button(false)]);
    assert!(is_open(&ctx, a));
    assert_eq!(current(&ctx), Some(a));
    // The pointer stays over the tree while a designation is typed into the field.
    ctx.memory_mut(|m| m.request_focus(field));
    let typed = |k: Key, t: &str| vec![key(k), Event::Text(t.into())];
    frame_beside(&ctx, &mut text, false, typed(Key::Minus, "-"));
    frame_beside(&ctx, &mut text, false, typed(Key::Plus, "+"));
    frame_beside(&ctx, &mut text, false, vec![Event::Text("*".into())]);
    assert_eq!(text, "-+*", "the field keeps what is typed");
    assert!(is_open(&ctx, a), "the node does not close");
    // A window in front of the tree takes the keypad too.
    ctx.memory_mut(|m| m.surrender_focus(field));
    // A new area is invisible in its first frame (egui sizes it) and the tree, drawn before it,
    // sees the layers of the frame before: the window counts from its third frame on.
    frame_beside(&ctx, &mut text, true, vec![]);
    frame_beside(&ctx, &mut text, true, vec![]);
    frame_beside(&ctx, &mut text, true, vec![key(Key::Minus)]);
    assert!(is_open(&ctx, a), "Minus pressed over the window in front");
    frame_beside(&ctx, &mut text, false, vec![]);
    frame_beside(&ctx, &mut text, false, vec![key(Key::Minus)]);
    assert!(!is_open(&ctx, a), "over the tree again");
}
