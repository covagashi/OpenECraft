use super::*;

#[test]
fn state_colours_reach_4_5_to_1_on_the_panel_background() {
    for dark in [false, true] {
        let bg = if dark { egui::Visuals::dark() } else { egui::Visuals::light() }.panel_fill;
        let c = colors(dark);
        for (name, col) in [("error", c.error), ("warning", c.warning), ("ok", c.ok), ("lock", c.lock), ("snap", c.snap)] {
            let ratio = contrast(col, bg);
            assert!(ratio >= 4.5, "{name} on {} background: {ratio:.2}", if dark { "dark" } else { "light" });
        }
    }
}

#[test]
fn contrast_is_symmetric_and_bounded() {
    assert!((contrast(Color32::BLACK, Color32::WHITE) - 21.0).abs() < 0.01);
    assert!((contrast(Color32::WHITE, Color32::BLACK) - 21.0).abs() < 0.01);
    assert!((contrast(Color32::GRAY, Color32::GRAY) - 1.0).abs() < 0.001);
}

#[test]
fn errors_are_shown_in_the_error_colour_not_as_success() {
    for dark in [false, true] {
        let c = colors(dark);
        assert_eq!(Level::Error.color(dark, Color32::GRAY), c.error);
        assert_eq!(Level::Warning.color(dark, Color32::GRAY), c.warning);
        assert_eq!(Level::Ok.color(dark, Color32::GRAY), c.ok);
        assert_eq!(Level::Info.color(dark, Color32::GRAY), Color32::GRAY);
        assert_ne!(Level::Error.color(dark, Color32::GRAY), Level::Ok.color(dark, Color32::GRAY));
    }
}

/// A premultiplied colour (weak text) drawn over an opaque background.
fn over(c: Color32, bg: Color32) -> Color32 {
    let a = c.a() as f32 / 255.0;
    let ch = |f: u8, b: u8| (f as f32 + b as f32 * (1.0 - a)).round() as u8;
    Color32::from_rgb(ch(c.r(), bg.r()), ch(c.g(), bg.g()), ch(c.b(), bg.b()))
}

#[test]
fn no_text_contrast_keeps_the_colours_of_egui() {
    for base in [egui::Visuals::dark(), egui::Visuals::light()] {
        let mut v = base.clone();
        contrast_visuals(&mut v, 0.0);
        assert_eq!(v.text_color(), base.text_color());
        assert_eq!(v.weak_text_color(), base.weak_text_color());
        assert_eq!(v.widgets.inactive.fg_stroke, base.widgets.inactive.fg_stroke);
    }
}

#[test]
fn the_text_of_buttons_and_text_fields_follows_the_slider_and_stays_stronger_than_labels() {
    for base in [egui::Visuals::dark(), egui::Visuals::light()] {
        let mut v = base.clone();
        contrast_visuals(&mut v, 1.0);
        let on_panel = |c: Color32| contrast(c, v.panel_fill);
        let widget = on_panel(v.widgets.inactive.fg_stroke.color);
        let dark = v.dark_mode;
        assert!(widget > on_panel(base.widgets.inactive.fg_stroke.color), "dark {dark}");
        assert!(widget > on_panel(v.text_color()), "dark {dark}: {widget:.2}");
        assert!(widget < on_panel(v.widgets.hovered.fg_stroke.color), "dark {dark}: {widget:.2}");
    }
}

#[test]
fn the_strongest_text_contrast_reaches_10_to_1_and_weak_text_4_5_to_1() {
    for dark in [false, true] {
        let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
        contrast_visuals(&mut v, 1.0);
        let text = contrast(v.text_color(), v.panel_fill);
        let weak = contrast(over(v.weak_text_color(), v.panel_fill), v.panel_fill);
        assert!(text >= 10.0, "text, dark {dark}: {text:.2}");
        assert!(weak >= 4.5, "weak text, dark {dark}: {weak:.2}");
        assert!(weak < text, "weak text stays weaker, dark {dark}");
        assert!((text_ratio(dark, 1.0) - text).abs() < 0.001);
    }
}

#[test]
fn text_contrast_grows_with_the_slider() {
    for dark in [false, true] {
        let ratios: Vec<f32> = (0..=10).map(|i| text_ratio(dark, i as f32 / 10.0)).collect();
        assert!(ratios.windows(2).all(|w| w[1] >= w[0]), "dark {dark}: {ratios:?}");
        assert_eq!(text_ratio(dark, 2.0), text_ratio(dark, 1.0));
    }
}

#[test]
fn text_contrast_is_applied_to_both_themes() {
    let ctx = egui::Context::default();
    text_contrast(&ctx, 1.0);
    let dark = ctx.style_of(egui::Theme::Dark).visuals.text_color();
    let light = ctx.style_of(egui::Theme::Light).visuals.text_color();
    assert_eq!(dark, Color32::from_gray(STRONG_TEXT[0]));
    assert_eq!(light, Color32::from_gray(STRONG_TEXT[1]));
}

/// Tonal cards, chips, active segmented tabs and accordion guide lines keep contrast in both themes.
#[test]
fn tonal_surfaces_and_indent_guides_keep_contrast() {
    for base in [egui::Visuals::light(), egui::Visuals::dark()] {
        let mut v = base.clone();
        apply_indent_guides(&mut v);
        assert!(v.indent_has_left_vline, "indent guide enabled, dark {}", v.dark_mode);
        assert!(v.widgets.noninteractive.bg_stroke.width >= 1.0);
        let s = surface(&v);
        assert_ne!(s.card, v.panel_fill, "card surface distinct from panel, dark {}", v.dark_mode);
        assert!(contrast(v.text_color(), s.card) >= 4.5, "body text on card, dark {}", v.dark_mode);
        assert!(contrast(s.tab_active_fg, s.tab_active_bg) >= 4.5, "active tab contrast, dark {}", v.dark_mode);
        assert!(contrast(s.chip_text, s.chip_bg) >= 4.5, "chip contrast, dark {}", v.dark_mode);
    }
}
