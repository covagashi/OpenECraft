use super::*;

fn key(key: Key) -> Event {
    Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }
}

/// Draws a tree a > b > c and returns the header ids and whether each is open.
fn frame(ctx: &egui::Context, time: f64, events: Vec<Event>) -> Vec<(Id, bool)> {
    let mut out = Vec::new();
    let raw = egui::RawInput { time: Some(time), events, ..Default::default() };
    ctx.run_ui(raw, |ui| {
        let a = node(ui, CollapsingHeader::new("a"), "a", |ui| {
            let b = node(ui, CollapsingHeader::new("b"), "b", |ui| {
                let c = node(ui, CollapsingHeader::new("c"), "c", |ui| ui.label("leaf"));
                (c.header_response.id, c.openness > 0.0)
            });
            (b.header_response.id, b.openness > 0.0, b.body_returned)
        });
        out.push((a.header_response.id, a.openness > 0.0));
        if let Some((b, open, c)) = a.body_returned {
            out.push((b, open));
            if let Some(c) = c {
                out.push(c);
            }
        }
    })
    .textures_delta
    .clear();
    out
}

fn is_open(ctx: &egui::Context, id: Id) -> bool {
    egui::collapsing_header::CollapsingState::load(ctx, id).is_some_and(|s| s.is_open())
}

#[test]
fn the_keypad_opens_and_closes_the_focused_node_and_star_opens_all_below() {
    assert_eq!(tree_key(&key(Key::Plus)), Some(TreeKey::Expand));
    assert_eq!(tree_key(&key(Key::ArrowRight)), Some(TreeKey::Expand));
    assert_eq!(tree_key(&key(Key::Minus)), Some(TreeKey::Collapse));
    assert_eq!(tree_key(&key(Key::ArrowLeft)), Some(TreeKey::Collapse));
    assert_eq!(tree_key(&Event::Text("*".into())), Some(TreeKey::ExpandAll));
    assert_eq!(tree_key(&key(Key::A)), None);
    let ctrl = Event::Key { key: Key::Plus, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND };
    assert_eq!(tree_key(&ctrl), None, "Ctrl+Plus zooms");

    let ctx = egui::Context::default();
    let shown = frame(&ctx, 0.0, vec![]);
    assert_eq!(shown.len(), 1, "closed at first");
    let a = shown[0].0;
    ctx.memory_mut(|m| m.request_focus(a));
    frame(&ctx, 0.1, vec![key(Key::Plus)]);
    assert!(is_open(&ctx, a));
    frame(&ctx, 0.2, vec![key(Key::Minus)]);
    assert!(!is_open(&ctx, a));
    frame(&ctx, 0.3, vec![key(Key::ArrowRight)]);
    assert!(is_open(&ctx, a));
    frame(&ctx, 0.4, vec![key(Key::ArrowLeft)]);
    assert!(!is_open(&ctx, a));
    // * opens the node and every node below it as they appear.
    frame(&ctx, 0.5, vec![Event::Text("*".into())]);
    let mut shown = Vec::new();
    for k in 1..20 {
        shown = frame(&ctx, 0.5 + f64::from(k) * 0.05, vec![]);
    }
    assert_eq!(shown.len(), 3, "{shown:?}");
    assert!(shown.iter().all(|(id, _)| is_open(&ctx, *id)), "{shown:?}");
    // Afterwards they close again one by one.
    let c = shown[2].0;
    ctx.memory_mut(|m| m.request_focus(c));
    frame(&ctx, 3.0, vec![key(Key::Minus)]);
    assert!(!is_open(&ctx, c));
    assert!(is_open(&ctx, a));
}
