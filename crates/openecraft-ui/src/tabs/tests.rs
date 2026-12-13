use super::*;

#[test]
fn ctrl_tab_goes_round_the_tabs_of_the_window_in_front() {
    let tabs = ['a', 'b', 'c'];
    assert_eq!(cycle(&tabs, 'a', false), 'b');
    assert_eq!(cycle(&tabs, 'c', false), 'a');
    assert_eq!(cycle(&tabs, 'a', true), 'c');
    assert_eq!(cycle(&tabs, 'x', false), 'a', "an unknown tab goes to the first");

    let ctx = egui::Context::default();
    let press = |shift: bool| egui::Event::Key {
        key: egui::Key::Tab,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: if shift { egui::Modifiers::COMMAND | egui::Modifiers::SHIFT } else { egui::Modifiers::COMMAND },
    };
    let (mut front, mut back) = ('a', 'a');
    let frame = |events: Vec<egui::Event>, front: &mut char, back: &mut char| {
        let raw = egui::RawInput { events, ..Default::default() };
        ctx.run_ui(raw, |ui| {
            let ctx = ui.ctx().clone();
            egui::Window::new("back").show(&ctx, |ui| ctrl_tab(ui, back, &tabs));
            egui::Window::new("front").show(&ctx, |ui| ctrl_tab(ui, front, &tabs));
            // The panel behind the windows does not switch.
            let mut panel = 'a';
            assert!(!ctrl_tab(ui, &mut panel, &tabs));
        })
        .textures_delta
        .clear();
    };
    frame(vec![], &mut front, &mut back);
    frame(vec![press(false)], &mut front, &mut back);
    assert_eq!((front, back), ('b', 'a'), "only the window in front");
    frame(vec![press(true)], &mut front, &mut back);
    frame(vec![press(true)], &mut front, &mut back);
    assert_eq!(front, 'c');
}
