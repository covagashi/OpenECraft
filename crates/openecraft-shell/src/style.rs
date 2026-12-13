//! The look of the editor: the colours of states (errors, warnings, locks, success) in a
//! light and a dark variant with enough contrast against the panel background, and the
//! spacing of the shell. No widgets.

use egui::Color32;
use std::sync::atomic::{AtomicBool, Ordering};

/// Colours of states.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StateColors {
    pub error: Color32,
    pub warning: Color32,
    pub ok: Color32,
    pub lock: Color32,
    /// Marker of the object snap the pointer is on.
    pub snap: Color32,
}

/// The theme shown (set by the app every frame, read by the colour functions below).
static DARK: AtomicBool = AtomicBool::new(true);

pub fn set_dark(dark: bool) {
    DARK.store(dark, Ordering::Relaxed);
}

/// Colour of errors in the theme shown.
pub fn error() -> Color32 {
    colors(DARK.load(Ordering::Relaxed)).error
}

pub fn warning() -> Color32 {
    colors(DARK.load(Ordering::Relaxed)).warning
}

pub fn ok() -> Color32 {
    colors(DARK.load(Ordering::Relaxed)).ok
}

/// Locked, released and open (not connected) states.
pub fn lock() -> Color32 {
    colors(DARK.load(Ordering::Relaxed)).lock
}

/// Marker of the object snap the pointer is on.
pub fn snap() -> Color32 {
    colors(DARK.load(Ordering::Relaxed)).snap
}

/// The state colours for a light or a dark theme.
pub fn colors(dark: bool) -> StateColors {
    if dark {
        StateColors {
            error: Color32::from_rgb(240, 110, 105),
            warning: Color32::from_rgb(235, 175, 60),
            ok: Color32::from_rgb(110, 200, 130),
            lock: Color32::from_rgb(235, 165, 70),
            snap: Color32::from_rgb(90, 200, 235),
        }
    } else {
        StateColors {
            error: Color32::from_rgb(190, 30, 30),
            warning: Color32::from_rgb(150, 95, 0),
            ok: Color32::from_rgb(30, 120, 55),
            lock: Color32::from_rgb(160, 90, 0),
            snap: Color32::from_rgb(0, 105, 150),
        }
    }
}

/// Severity of a status message.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Level {
    #[default]
    Info,
    /// Something was done (saved, opened, exported).
    Ok,
    Warning,
    /// Something failed.
    Error,
}

impl Level {
    /// Colour of a message of this level; info messages keep `normal`.
    pub fn color(self, dark: bool, normal: Color32) -> Color32 {
        let c = colors(dark);
        match self {
            Level::Info => normal,
            Level::Ok => c.ok,
            Level::Warning => c.warning,
            Level::Error => c.error,
        }
    }
}

/// Relative luminance (WCAG 2.1).
pub fn luminance(c: Color32) -> f32 {
    let ch = |v: u8| {
        let s = v as f32 / 255.0;
        if s <= 0.039_28 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * ch(c.r()) + 0.7152 * ch(c.g()) + 0.0722 * ch(c.b())
}

/// Contrast ratio of two colours (1 … 21).
pub fn contrast(a: Color32, b: Color32) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// Normal text of the strongest text contrast: about 10 : 1 against the panel in the
/// dark theme, 14 : 1 in the light one.
const STRONG_TEXT: [u8; 2] = [200, 30];
/// Text of buttons, menus and text fields at the strongest text contrast: stronger than
/// the normal text, as in egui's colours, and weaker than that of a hovered widget.
const STRONG_WIDGET_TEXT: [u8; 2] = [230, 20];
/// Weak text (hints, group names) at the strongest text contrast, as a share of the
/// normal text; egui's 0.6 stays at the weakest.
const STRONG_WEAK_ALPHA: f32 = 0.75;

/// The text colours of a theme made stronger by `amount` (0 egui's colours, 1 the
/// strongest): normal text and the text of buttons, menus and text fields lighter in the
/// dark theme and darker in the light one, weak text following it, so that it stays
/// weaker than the normal text.
pub fn contrast_visuals(v: &mut egui::Visuals, amount: f32) {
    let base = if v.dark_mode { egui::Visuals::dark() } else { egui::Visuals::light() };
    let (t, theme) = (amount.clamp(0.0, 1.0), usize::from(!v.dark_mode));
    let towards = |from: Color32, to: u8| {
        let gray = |c: u8| (c as f32 + (to as f32 - c as f32) * t).round() as u8;
        Color32::from_rgb(gray(from.r()), gray(from.g()), gray(from.b()))
    };
    v.widgets.noninteractive.fg_stroke.color = towards(base.widgets.noninteractive.fg_stroke.color, STRONG_TEXT[theme]);
    v.widgets.inactive.fg_stroke.color = towards(base.widgets.inactive.fg_stroke.color, STRONG_WIDGET_TEXT[theme]);
    v.weak_text_alpha = base.weak_text_alpha + (STRONG_WEAK_ALPHA - base.weak_text_alpha) * t;
}

/// Applies the text contrast to both themes.
pub fn text_contrast(ctx: &egui::Context, amount: f32) {
    for theme in [egui::Theme::Dark, egui::Theme::Light] {
        ctx.style_mut_of(theme, |s| contrast_visuals(&mut s.visuals, amount));
    }
}

/// Contrast ratio of the normal text against the panel at a text contrast.
pub fn text_ratio(dark: bool, amount: f32) -> f32 {
    let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    contrast_visuals(&mut v, amount);
    contrast(v.text_color(), v.panel_fill)
}

/// Spacing and accordion guide lines of the shell (applied once at start).
pub fn apply(ctx: &egui::Context) {
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = egui::vec2(6.0, 4.0);
        s.spacing.button_padding = egui::vec2(6.0, 3.0);
        s.spacing.interact_size.y = 20.0;
        s.spacing.indent = 16.0;
    });
    for theme in [egui::Theme::Light, egui::Theme::Dark] {
        ctx.style_mut_of(theme, |s| apply_indent_guides(&mut s.visuals));
    }
}

/// Enables subtle vertical guide lines inside every collapsing tree / accordion.
pub fn apply_indent_guides(v: &mut egui::Visuals) {
    v.indent_has_left_vline = true;
    let guide = if v.dark_mode { egui::Color32::from_gray(58) } else { egui::Color32::from_gray(204) };
    v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, guide);
}

/// Tonal card, chip, segmented-tab and soft status tokens for both dark and light themes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    pub card: Color32,
    pub card_border: Color32,
    pub row_alt: Color32,
    pub pill_bg: Color32,
    pub tab_active_bg: Color32,
    pub tab_active_fg: Color32,
    pub chip_bg: Color32,
    pub chip_text: Color32,
    pub accent_soft: Color32,
    pub accent_fg: Color32,
    pub error_bg: Color32,
    pub warning_bg: Color32,
    pub ok_bg: Color32,
}

pub fn surface(v: &egui::Visuals) -> Surface {
    if v.dark_mode {
        Surface {
            card: Color32::from_gray(35),
            card_border: Color32::from_gray(52),
            row_alt: Color32::from_gray(32),
            pill_bg: Color32::from_gray(38),
            tab_active_bg: Color32::from_rgb(34, 121, 189),
            tab_active_fg: Color32::WHITE,
            chip_bg: Color32::from_rgb(28, 52, 74),
            chip_text: Color32::from_rgb(125, 195, 248),
            accent_soft: Color32::from_rgba_unmultiplied(59, 150, 221, 44),
            accent_fg: Color32::from_rgb(105, 185, 248),
            error_bg: Color32::from_rgba_unmultiplied(240, 110, 105, 42),
            warning_bg: Color32::from_rgba_unmultiplied(235, 175, 60, 42),
            ok_bg: Color32::from_rgba_unmultiplied(110, 200, 130, 42),
        }
    } else {
        Surface {
            card: Color32::WHITE,
            card_border: Color32::from_gray(220),
            row_alt: Color32::from_rgb(240, 241, 243),
            pill_bg: Color32::from_gray(232),
            tab_active_bg: Color32::from_rgb(23, 105, 170),
            tab_active_fg: Color32::WHITE,
            chip_bg: Color32::from_rgb(218, 236, 250),
            chip_text: Color32::from_rgb(18, 82, 135),
            accent_soft: Color32::from_rgba_unmultiplied(23, 105, 170, 28),
            accent_fg: Color32::from_rgb(20, 96, 160),
            error_bg: Color32::from_rgba_unmultiplied(190, 30, 30, 28),
            warning_bg: Color32::from_rgba_unmultiplied(150, 95, 0, 30),
            ok_bg: Color32::from_rgba_unmultiplied(30, 120, 55, 30),
        }
    }
}

/// Touch sizes (tablet mode at the workbench): larger buttons and rows, no smaller
/// than 40 points.
pub fn touch(ctx: &egui::Context, on: bool) {
    ctx.all_styles_mut(|s| {
        if on {
            s.spacing.interact_size.y = 40.0;
            s.spacing.button_padding = egui::vec2(12.0, 8.0);
            s.spacing.item_spacing = egui::vec2(10.0, 8.0);
        } else {
            s.spacing.interact_size.y = 20.0;
            s.spacing.button_padding = egui::vec2(6.0, 3.0);
            s.spacing.item_spacing = egui::vec2(6.0, 4.0);
        }
    });
}

#[cfg(test)]
mod tests;
