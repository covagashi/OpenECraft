use super::*;

fn tab(modifiers: egui::Modifiers) -> egui::Event {
    egui::Event::Key { key: egui::Key::Tab, physical_key: None, pressed: true, repeat: false, modifiers }
}

#[test]
fn ctrl_tab_goes_round_the_tabs() {
    let tabs = ['a', 'b', 'c'];
    assert_eq!(cycle(&tabs, 'a', false), 'b');
    assert_eq!(cycle(&tabs, 'c', false), 'a');
    assert_eq!(cycle(&tabs, 'a', true), 'c');
    assert_eq!(cycle(&tabs, 'x', false), 'a', "an unknown tab goes to the first");
}

#[test]
fn the_ctrl_key_itself_switches_tabs_on_every_system() {
    // Windows and Linux: Ctrl is also the command key.
    assert_eq!(ctrl_tab(&tab(egui::Modifiers::CTRL | egui::Modifiers::COMMAND)), Some(false));
    // macOS: Ctrl without Cmd; Cmd+Tab is the application switcher.
    assert_eq!(ctrl_tab(&tab(egui::Modifiers::CTRL)), Some(false));
    assert_eq!(ctrl_tab(&tab(egui::Modifiers::CTRL | egui::Modifiers::SHIFT)), Some(true));
    assert_eq!(ctrl_tab(&tab(egui::Modifiers::MAC_CMD | egui::Modifiers::COMMAND)), None);
    assert_eq!(ctrl_tab(&tab(egui::Modifiers::NONE)), None, "Tab moves the focus");
    assert_eq!(ctrl_tab(&tab(egui::Modifiers::SHIFT)), None);

    let ctx = egui::Context::default();
    let raw = egui::RawInput { events: vec![tab(egui::Modifiers::CTRL), tab(egui::Modifiers::NONE)], ..Default::default() };
    ctx.run_ui(raw, |ui| {
        assert_eq!(take(ui.ctx()), Some(false));
        assert_eq!(take(ui.ctx()), None, "taken once");
        assert!(ui.input(|i| i.key_pressed(egui::Key::Tab)), "plain Tab stays");
    })
    .textures_delta
    .clear();
}
