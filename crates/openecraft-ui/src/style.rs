//! The look of the editor: the colours of states (errors, warnings, locks, success, work in
//! progress, changes and neutral ones) in a light and a dark variant with enough contrast
//! against the panel background, and the spacing of the shell in its densities. No widgets.

use egui::Color32;
use std::sync::atomic::{AtomicBool, Ordering};

/// Colours of states.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StateColors {
    pub error: Color32,
    pub warning: Color32,
    pub ok: Color32,
    pub lock: Color32,
    /// Work in progress (in review, in work).
    pub info: Color32,
    /// Something changed or modified (a difference, a value to take over).
    pub changed: Color32,
    /// A state that asks for nothing (planned, draft, unchanged, closed).
    pub neutral: Color32,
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

/// Work in progress.
pub fn info() -> Color32 {
    colors(DARK.load(Ordering::Relaxed)).info
}

/// Something changed.
pub fn changed() -> Color32 {
    colors(DARK.load(Ordering::Relaxed)).changed
}

/// A state that asks for nothing.
pub fn neutral() -> Color32 {
    colors(DARK.load(Ordering::Relaxed)).neutral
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
            info: Color32::from_rgb(110, 170, 245),
            changed: Color32::from_rgb(165, 150, 245),
            neutral: Color32::from_rgb(150, 150, 160),
            snap: Color32::from_rgb(90, 200, 235),
        }
    } else {
        StateColors {
            error: Color32::from_rgb(190, 30, 30),
            warning: Color32::from_rgb(150, 95, 0),
            ok: Color32::from_rgb(30, 120, 55),
            lock: Color32::from_rgb(160, 90, 0),
            info: Color32::from_rgb(25, 95, 180),
            changed: Color32::from_rgb(100, 70, 190),
            neutral: Color32::from_rgb(105, 105, 115),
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

/// Spacing of the shell (applied once at start).
pub fn apply(ctx: &egui::Context) {
    ctx.all_styles_mut(|s| {
        Density::Compact.apply_to(&mut s.spacing);
        s.spacing.indent = 16.0;
    });
    for theme in [egui::Theme::Light, egui::Theme::Dark] {
        ctx.style_mut_of(theme, |s| frame_fields(&mut s.visuals));
    }
}

/// Text fields, combo boxes and buttons with a thin frame also at rest, so that a filter
/// or a value field stands out from the pane it is on (egui draws none in the light theme).
pub fn frame_fields(v: &mut egui::Visuals) {
    let c = if v.dark_mode { egui::Color32::from_gray(78) } else { egui::Color32::from_gray(196) };
    v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, c);
}

/// The tones of the surfaces. Those of the window's zones, darkest to lightest in the light
/// theme, are the frame between the panes, the tab bars of the panes and their content (the
/// panel fill); the others are what the widgets of [`crate::ui_kit`] draw on the content.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tones {
    pub frame: Color32,
    pub header: Color32,
    pub content: Color32,
    pub card: Color32,
    pub card_border: Color32,
    /// Every other row of a table.
    pub row_alt: Color32,
    pub tab_active_bg: Color32,
    pub tab_active_fg: Color32,
    pub chip_bg: Color32,
    pub chip_text: Color32,
    /// Behind an icon or a badge in the accent colour `accent_fg`.
    pub accent_soft: Color32,
    pub accent_fg: Color32,
    /// Behind a text in the state colour of the same name ([`colors`]).
    pub error_bg: Color32,
    pub warning_bg: Color32,
    pub ok_bg: Color32,
    /// The button of the main action at the workbench (tablet mode) and its text.
    pub ok_button: Color32,
    pub ok_button_text: Color32,
}

pub fn tones(v: &egui::Visuals) -> Tones {
    if v.dark_mode {
        Tones {
            frame: Color32::from_gray(12),
            header: Color32::from_gray(36),
            content: v.panel_fill,
            card: Color32::from_gray(35),
            card_border: Color32::from_gray(52),
            row_alt: Color32::from_gray(32),
            tab_active_bg: Color32::from_rgb(34, 121, 189),
            tab_active_fg: Color32::WHITE,
            chip_bg: Color32::from_rgb(28, 52, 74),
            chip_text: Color32::from_rgb(125, 195, 248),
            accent_soft: Color32::from_rgba_unmultiplied(59, 150, 221, 44),
            accent_fg: Color32::from_rgb(105, 185, 248),
            error_bg: Color32::from_rgba_unmultiplied(240, 110, 105, 26),
            warning_bg: Color32::from_rgba_unmultiplied(235, 175, 60, 26),
            ok_bg: Color32::from_rgba_unmultiplied(110, 200, 130, 26),
            ok_button: Color32::from_rgb(30, 126, 62),
            ok_button_text: Color32::WHITE,
        }
    } else {
        Tones {
            frame: Color32::from_gray(206),
            header: Color32::from_gray(232),
            content: v.panel_fill,
            card: Color32::WHITE,
            card_border: Color32::from_gray(220),
            row_alt: Color32::from_rgb(240, 241, 243),
            tab_active_bg: Color32::from_rgb(23, 105, 170),
            tab_active_fg: Color32::WHITE,
            chip_bg: Color32::from_rgb(218, 236, 250),
            chip_text: Color32::from_rgb(18, 82, 135),
            accent_soft: Color32::from_rgba_unmultiplied(23, 105, 170, 28),
            accent_fg: Color32::from_rgb(20, 96, 160),
            error_bg: Color32::from_rgba_unmultiplied(190, 30, 30, 16),
            warning_bg: Color32::from_rgba_unmultiplied(150, 95, 0, 16),
            ok_bg: Color32::from_rgba_unmultiplied(30, 120, 55, 16),
            ok_button: Color32::from_rgb(24, 118, 54),
            ok_button_text: Color32::WHITE,
        }
    }
}

/// How much room the shell gives its rows and buttons: compact on the desktop, comfortable
/// for a larger look, touch for a touch screen (tablet mode at the workbench). Every pane that
/// takes its sizes from egui's spacing or the widgets of [`crate::ui_kit`] follows it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Density {
    #[default]
    Compact,
    Comfortable,
    Touch,
}

/// The sizes of a [`Density`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sizes {
    /// The least height of a button, a field or a row.
    pub interact: f32,
    pub button_padding: egui::Vec2,
    pub item_spacing: egui::Vec2,
}

impl Density {
    pub const ALL: [Density; 3] = [Density::Compact, Density::Comfortable, Density::Touch];

    pub fn title(self) -> &'static str {
        match self {
            Density::Compact => openecraft_i18n::tr_const!("Compact (desktop)"),
            Density::Comfortable => openecraft_i18n::tr_const!("Comfortable"),
            Density::Touch => openecraft_i18n::tr_const!("Touch (tablet)"),
        }
    }

    pub fn sizes(self) -> Sizes {
        let (interact, button_padding, item_spacing) = match self {
            Density::Compact => (20.0, egui::vec2(6.0, 3.0), egui::vec2(6.0, 4.0)),
            Density::Comfortable => (28.0, egui::vec2(9.0, 5.0), egui::vec2(8.0, 6.0)),
            // What is pressed at the workbench (wiring, mounting), with gloves or a thumb.
            Density::Touch => (WORKBENCH_TARGET, egui::vec2(12.0, 9.0), egui::vec2(8.0, 8.0)),
        };
        Sizes { interact, button_padding, item_spacing }
    }

    /// The sizes in egui's spacing.
    pub fn apply_to(self, s: &mut egui::style::Spacing) {
        let z = self.sizes();
        s.interact_size.y = z.interact;
        s.button_padding = z.button_padding;
        s.item_spacing = z.item_spacing;
    }
}

/// Gives every style of the context the sizes of `density`.
pub fn density(ctx: &egui::Context, density: Density) {
    ctx.all_styles_mut(|s| density.apply_to(&mut s.spacing));
}

/// The smallest side of what is pressed at the workbench (wiring, mounting), with gloves or a thumb:
/// the height of a row in [`Density::Touch`].
pub const WORKBENCH_TARGET: f32 = 44.0;

/// The sizes of the workbench panes, in tablet mode or not: those of [`Density::Touch`].
pub fn workbench(s: &mut egui::style::Spacing) {
    Density::Touch.apply_to(s);
}

// The sizes of the shell's own rows and frames, from the spacing of the density (`Density::apply_to`).
// Each is what it was before the densities at `Density::Compact`.

/// A row of a list with an icon and one line (the entries of File).
pub fn list_row(s: &egui::style::Spacing) -> f32 {
    s.interact_size.y + 10.0
}

/// A row of two lines (a recent project), an entry with a large icon (an export) or a square
/// preview to pick (a junction).
pub fn large_row(s: &egui::style::Spacing) -> f32 {
    s.interact_size.y + 24.0
}

/// A tab in a list of tabs on the left (the pages of Settings).
pub fn side_tab(s: &egui::style::Spacing) -> f32 {
    s.interact_size.y + 4.0
}

/// One of the three rows of a ribbon tab: the height of a small button.
pub fn ribbon_row(s: &egui::style::Spacing) -> f32 {
    s.interact_size.y + 2.0
}

/// The margin inside a card.
pub fn card_margin(s: &egui::style::Spacing) -> egui::Margin {
    margin(s.button_padding + egui::vec2(4.0, 5.0))
}

/// The margin inside a toolbar.
pub fn toolbar_margin(s: &egui::style::Spacing) -> egui::Margin {
    margin(s.button_padding + egui::vec2(2.0, 2.0))
}

fn margin(v: egui::Vec2) -> egui::Margin {
    egui::Margin::symmetric(v.x.round() as i8, v.y.round() as i8)
}

#[cfg(test)]
mod tests;
