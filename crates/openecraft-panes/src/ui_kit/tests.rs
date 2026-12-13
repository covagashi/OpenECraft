use super::*;

#[test]
fn primitives_render_in_dark_and_light_themes() {
    for dark in [true, false] {
        let ctx = egui::Context::default();
        style::apply(&ctx);
        ctx.set_visuals(if dark { egui::Visuals::dark() } else { egui::Visuals::light() });
        let mut active = 0u8;
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let _frame = floating_frame(ui.style());
            egui::CentralPanel::default().show(ui, |ui| {
                identity_header(ui, Icon::Symbol, "Relay", "10 / 20 mm", Some("-K1"), |_| {});
                segmented_tabs(ui, "test_tabs", &[(0, "One"), (1, "Two")], &mut active);
                toolbar(ui, |ui| {
                    let _ = severity_chip(ui, Level::Error, "1 error", true);
                    let _ = severity_chip(ui, Level::Warning, "2 warnings", false);
                });
                card(ui, |ui| {
                    card_header(ui, "Section");
                    card_header_with(ui, "Device", |ui| chip(ui, "OK"));
                    hairline(ui);
                    let _ = collapse_toggle(ui, ui.make_persistent_id("toggle"), "Default", "2", false);
                });
            });
        });
        out.textures_delta.clear();
        assert_eq!(active, 0);
    }
}

#[test]
fn workshop_ok_button_meets_wcag_aa_contrast() {
    let luminance = |c: Color32| {
        let ch = |v: u8| {
            let s = f64::from(v) / 255.0;
            if s <= 0.03928 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * ch(c.r()) + 0.7152 * ch(c.g()) + 0.0722 * ch(c.b())
    };
    for dark in [true, false] {
        let (bg, fg) = workshop_ok_colors(dark);
        let (l1, l2) = (luminance(bg), luminance(fg));
        let ratio = (l1.max(l2) + 0.05) / (l1.min(l2) + 0.05);
        assert!(ratio >= 4.5, "workshop ok button contrast too low in dark={dark}: {ratio:.2}");
    }
}
