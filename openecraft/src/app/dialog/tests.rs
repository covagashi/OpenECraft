use super::*;
// uses of the module


fn id(n: u32) -> egui::Id {
    egui::Id::unique(("test_dialog", n))
}

#[test]
fn esc_closes_the_dialog_on_top() {
    let (a, b, pane) = (id(1), id(2), id(3));
    assert_eq!(topmost(&[a, pane, b], &[a, b]), Some(b));
    // A dialog clicked last is moved to the top of the window order.
    assert_eq!(topmost(&[b, pane, a], &[a, b]), Some(a));
    // Not ordered yet (opened in the last frame): the one opened last.
    assert_eq!(topmost(&[pane], &[a, b]), Some(b));
    assert_eq!(topmost(&[a, b], &[]), None);
}

#[test]
fn esc_goes_to_one_dialog_only() {
    let (a, b) = (id(1), id(2));
    let mut d = Dialogs::default();
    assert!(!d.begin(true, &[]), "no dialog: Esc stays with the editor");
    assert!(!d.shown(a) && !d.shown(b));
    assert!(d.opens(a), "a was not shown before this frame");
    assert!(d.begin(true, &[b, a]));
    assert!(!d.opens(a));
    assert!(d.shown(a), "Esc closes a");
    assert!(!d.shown(b), "b stays open");
    // a was closed: the next Esc goes to b.
    assert!(d.begin(true, &[b, a]));
    assert!(d.shown(b));
    assert!(!d.begin(false, &[b]));
    assert!(d.opens(b), "b was closed by the Esc before");
}

#[test]
fn dialogs_recover_previously_collapsed_contents() {
    let ctx = egui::Context::default();
    let mut dialogs = Dialogs::default();
    let id = egui::Id::unique(("dialog", "settings")).with("collapsing");
    egui::collapsing_header::CollapsingState::load_with_default_open(&ctx, id, false).store(&ctx);
    ctx.run_ui(egui::RawInput::default(), |ui| {
        dialogs.begin(false, &[]);
        let (window, esc) = dialogs.window(ui.ctx(), openecraft_i18n::tr("Settings"), "settings", None);
        assert!(!esc);
        assert!(window.show(ui.ctx(), |ui| ui.label(openecraft_i18n::tr("Updates"))).unwrap().inner.is_some());
    }).textures_delta.clear();
    assert!(egui::collapsing_header::CollapsingState::load(&ctx, id).unwrap().is_open());
}

#[test]
fn tab_reaches_the_dialog_on_top_and_stays_in_it() {
    let ctx = egui::Context::default();
    let mut dialogs = Dialogs::default();
    let (ribbon, other, first, second) = (egui::Id::unique("ribbon"), egui::Id::unique("other"), egui::Id::unique("first"), egui::Id::unique("second"));
    let (mut a, mut b, mut c, mut d) = (String::new(), String::new(), String::new(), String::new());
    let tab = || egui::Event::Key { key: egui::Key::Tab, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };
    let back_tab = || egui::Event::Key { key: egui::Key::Tab, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::SHIFT };
    let mut frame = |events: Vec<egui::Event>| {
        let raw = egui::RawInput { events, ..Default::default() };
        ctx.run_ui(raw, |ui| {
            let ctx = ui.ctx().clone();
            dialogs.begin(false, &[]);
            dialogs.tab(&ctx);
            // The editor behind the dialog comes first in the order of the widgets.
            ui.add(egui::TextEdit::singleline(&mut a).id(ribbon));
            ui.add(egui::TextEdit::singleline(&mut b).id(other));
            let (window, _) = dialogs.window(&ctx, "Dialog", "tab_test", None);
            window.show(&ctx, |ui| {
                ui.add(egui::TextEdit::singleline(&mut c).id(first));
                ui.add(egui::TextEdit::singleline(&mut d).id(second));
            });
        })
        .textures_delta
        .clear();
        ctx.memory(|m| m.focused())
    };
    frame(vec![]);
    assert_eq!(frame(vec![]), None, "nothing has the focus when it opens");
    frame(vec![tab()]);
    assert_eq!(frame(vec![]), Some(first), "Tab goes to the first field of the dialog, not the editor");
    assert_eq!(frame(vec![tab()]), Some(second));
    // Past the last field back to the first (egui hands it on in the next frame).
    frame(vec![tab()]);
    frame(vec![]);
    assert_eq!(frame(vec![]), Some(first));
    assert_eq!(frame(vec![tab()]), Some(second));
    // Shift+Tab goes back (egui moves it in the next frame), and from the first field
    // round to the last.
    frame(vec![back_tab()]);
    assert_eq!(frame(vec![]), Some(first));
    frame(vec![back_tab()]);
    frame(vec![]);
    assert_eq!(frame(vec![]), Some(second));
    // A field of the editor clicked keeps Tab in the editor.
    frame(vec![]);
    frame(vec![]);
    frame(vec![]);
    ctx.memory_mut(|m| m.request_focus(ribbon));
    frame(vec![]);
    assert_eq!(frame(vec![tab()]), Some(other));
}
