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

/// Fields at rest have a frame that stands out from the pane in both themes.
#[test]
fn fields_at_rest_have_a_visible_frame() {
    for dark in [false, true] {
        let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
        frame_fields(&mut v);
        let stroke = v.widgets.inactive.bg_stroke;
        assert!(stroke.width >= 1.0);
        assert!(contrast(stroke.color, v.panel_fill) > 1.4, "dark {dark}: {}", contrast(stroke.color, v.panel_fill));
    }
}

/// The frame, the tab bars and the content of the panes can be told apart in both themes.
#[test]
fn the_zones_of_the_window_have_tones_of_their_own() {
    for v in [egui::Visuals::light(), egui::Visuals::dark()] {
        let t = tones(&v);
        assert!(contrast(t.frame, t.header) > 1.15, "frame and header, dark {}", v.dark_mode);
        assert!(contrast(t.header, t.content) > 1.08, "header and content, dark {}", v.dark_mode);
        assert!(contrast(t.frame, t.content) > 1.1, "frame and content, dark {}", v.dark_mode);
        // The titles of the tabs stay readable at both ends of the text contrast.
        for amount in [0.0, 1.0] {
            let mut v = v.clone();
            contrast_visuals(&mut v, amount);
            assert!(contrast(v.text_color(), t.header) >= 4.5, "tab title, dark {}: {}", v.dark_mode, contrast(v.text_color(), t.header));
        }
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

/// Texts on cards, chips, tabs and badges stay readable in both themes, at both ends of the
/// text contrast.
#[test]
fn the_tones_of_the_widgets_keep_contrast() {
    for base in [egui::Visuals::light(), egui::Visuals::dark()] {
        for amount in [0.0, 1.0] {
            let mut v = base.clone();
            contrast_visuals(&mut v, amount);
            let (t, c, dark) = (tones(&v), colors(v.dark_mode), v.dark_mode);
            assert_ne!(t.card, t.content, "card and content, dark {dark}");
            let mut pairs = vec![
                ("text on a card", v.text_color(), t.card),
                ("text on a row", v.text_color(), t.row_alt),
                ("text on the bar of the tabs", v.text_color(), t.header),
                ("active tab", t.tab_active_fg, t.tab_active_bg),
                ("chip", t.chip_text, t.chip_bg),
                ("button of the main action", t.ok_button_text, t.ok_button),
            ];
            for below in [t.card, t.content] {
                pairs.extend([
                    ("badge", t.accent_fg, over(t.accent_soft, below)),
                    ("error", c.error, over(t.error_bg, below)),
                    ("warning", c.warning, over(t.warning_bg, below)),
                    ("ok", c.ok, over(t.ok_bg, below)),
                ]);
            }
            for below in [t.card, t.content, t.row_alt] {
                pairs.extend([
                    ("error text", c.error, below),
                    ("warning text", c.warning, below),
                    ("ok text", c.ok, below),
                    ("locked text", c.lock, below),
                    ("info text", c.info, below),
                    ("changed text", c.changed, below),
                    ("neutral text", c.neutral, below),
                ]);
            }
            for (what, fg, bg) in pairs {
                assert!(contrast(fg, bg) >= 4.5, "{what}, dark {dark}, text contrast {amount}: {:.2}", contrast(fg, bg));
            }
        }
    }
}

#[test]
fn the_densities_grow_from_compact_to_touch() {
    let sizes = Density::ALL.map(Density::sizes);
    for pair in sizes.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        assert!(a.interact < b.interact && a.button_padding.y < b.button_padding.y && a.item_spacing.y < b.item_spacing.y, "{a:?} {b:?}");
    }
    assert!(Density::Touch.sizes().interact >= 40.0, "a thumb at the workbench");
    assert_eq!(Density::default(), Density::Compact);
}

#[test]
fn a_density_sets_the_spacing_of_both_themes() {
    let ctx = egui::Context::default();
    apply(&ctx);
    for d in [Density::Touch, Density::Comfortable, Density::Compact] {
        density(&ctx, d);
        for theme in [egui::Theme::Light, egui::Theme::Dark] {
            let s = ctx.style_of(theme);
            assert_eq!((s.spacing.interact_size.y, s.spacing.button_padding, s.spacing.item_spacing), (d.sizes().interact, d.sizes().button_padding, d.sizes().item_spacing), "{d:?}");
            assert_eq!(s.spacing.indent, 16.0, "the indent stays");
        }
    }
}

#[test]
fn a_density_is_stored_by_its_name() {
    assert_eq!(serde_json::to_string(&Density::Comfortable).unwrap(), "\"comfortable\"");
    assert_eq!(serde_json::from_str::<Density>("\"touch\"").unwrap(), Density::Touch);
}

fn spacing_of(d: Density) -> egui::style::Spacing {
    let mut s = egui::style::Spacing::default();
    d.apply_to(&mut s);
    s
}

#[test]
fn the_rows_and_frames_of_the_shell_grow_with_the_density() {
    let tokens = |d: Density| {
        let s = spacing_of(d);
        let (card, toolbar) = (card_margin(&s), toolbar_margin(&s));
        [list_row(&s), large_row(&s), side_tab(&s), ribbon_row(&s), f32::from(card.left), f32::from(card.top), f32::from(toolbar.left), f32::from(toolbar.top)]
    };
    // Compact keeps the sizes the shell had before the densities.
    assert_eq!(tokens(Density::Compact), [30.0, 44.0, 24.0, 22.0, 10.0, 8.0, 8.0, 5.0]);
    for pair in Density::ALL.windows(2) {
        let (a, b) = (tokens(pair[0]), tokens(pair[1]));
        assert!(a.iter().zip(&b).all(|(a, b)| a < b), "{:?} {a:?} {:?} {b:?}", pair[0], pair[1]);
    }
}

#[test]
fn the_workbench_is_the_touch_density() {
    let mut s = egui::style::Spacing::default();
    workbench(&mut s);
    let touch = spacing_of(Density::Touch);
    assert_eq!((s.interact_size.y, s.button_padding, s.item_spacing), (touch.interact_size.y, touch.button_padding, touch.item_spacing));
    assert_eq!(Density::Touch.sizes().interact, WORKBENCH_TARGET);
    // As the workbench panes were before the densities.
    assert_eq!((s.button_padding, s.item_spacing), (egui::vec2(12.0, 9.0), egui::vec2(8.0, 8.0)));
}
