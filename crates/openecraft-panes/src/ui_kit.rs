//! Shared tonal-card UI primitives (dark and light themes) used across panes and dialogs.

use egui::{Color32, CornerRadius, Frame, Margin, RichText, Sense, Stroke, StrokeKind, Ui, Vec2};
use openecraft_shell::style::{self, Level};
use openecraft_ui::icons::{self, Icon};

/// Elevated tonal card with a 1 px border and calm inner spacing.
pub fn card<R>(ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> R {
    let s = style::surface(ui.visuals());
    Frame::new()
        .fill(s.card)
        .stroke(Stroke::new(1.0, s.card_border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 6.0;
            let v = ui.visuals_mut();
            let r = CornerRadius::same(5);
            v.widgets.inactive.corner_radius = r;
            v.widgets.hovered.corner_radius = r;
            v.widgets.active.corner_radius = r;
            v.widgets.open.corner_radius = r;
            body(ui)
        })
        .inner
}

/// Bold section title at the top of a tonal card.
pub fn card_header(ui: &mut Ui, title: &str) {
    ui.label(RichText::new(title).strong());
}

/// Bold section title on the left with a right-aligned action inside a card header.
pub fn card_header_with<R>(ui: &mut Ui, title: &str, right: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).strong());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), right).inner
    })
    .inner
}

/// Hero identity card: vector icon in a soft tinted box, title, subtitle and optional tag chip.
pub fn identity_header<R>(
    ui: &mut Ui,
    icon: Icon,
    title: &str,
    subtitle: &str,
    tag: Option<&str>,
    extra: impl FnOnce(&mut Ui) -> R,
) -> R {
    let s = style::surface(ui.visuals());
    card(ui, |ui| {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::hover());
            ui.painter().rect_filled(rect, CornerRadius::same(6), s.accent_soft);
            icons::paint(ui.painter(), rect.shrink(6.0), icon, s.accent_fg);
            ui.add_space(2.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.label(RichText::new(title).strong());
                if !subtitle.is_empty() {
                    ui.label(RichText::new(subtitle).small().weak());
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let r = extra(ui);
                if let Some(tag) = tag.filter(|t| !t.is_empty()) {
                    chip_mono(ui, tag);
                }
                r
            })
            .inner
        })
        .inner
    })
}

/// Pill chip for monospace identifiers such as device tags or page paths.
pub fn chip_mono(ui: &mut Ui, text: &str) {
    let s = style::surface(ui.visuals());
    Frame::new()
        .fill(s.chip_bg)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).small().monospace().strong().color(s.chip_text));
        });
}

/// Subtle pill chip for short status badges.
pub fn chip(ui: &mut Ui, text: &str) {
    let s = style::surface(ui.visuals());
    Frame::new()
        .fill(s.accent_soft)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(7, 1))
        .show(ui, |ui| {
            ui.label(RichText::new(text).small().color(s.accent_fg));
        });
}

/// Soft tonal filter chip with a subtle 1 px accent border while active.
pub fn severity_chip(ui: &mut Ui, level: Level, text: &str, active: bool) -> egui::Response {
    let dark = ui.visuals().dark_mode;
    let s = style::surface(ui.visuals());
    let c = style::colors(dark);
    let (bg, fg) = match level {
        Level::Error => (s.error_bg, c.error),
        Level::Warning => (s.warning_bg, c.warning),
        Level::Ok => (s.ok_bg, c.ok),
        Level::Info => (s.chip_bg, s.chip_text),
    };
    let fill = if active { bg } else { Color32::TRANSPARENT };
    let text_color = if active { fg } else { ui.visuals().weak_text_color() };
    let stroke = if active { Stroke::new(1.0, fg) } else { Stroke::new(1.0, s.card_border) };
    let btn = egui::Button::new(RichText::new(text).small().color(text_color))
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(10));
    ui.add(btn)
}

/// Segmented pill tab bar with horizontal scroll fallback in narrow panes.
pub fn segmented_tabs<T: Copy + PartialEq>(
    ui: &mut Ui,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    tabs: &[(T, &str)],
    active: &mut T,
) {
    let s = style::surface(ui.visuals());
    let weak = ui.visuals().weak_text_color();
    Frame::new()
        .fill(s.pill_bg)
        .corner_radius(CornerRadius::same(7))
        .inner_margin(Margin::same(3))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            egui::ScrollArea::horizontal()
                .id_salt(id_salt)
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        ui.spacing_mut().button_padding = Vec2::new(8.0, 3.0);
                        for &(val, title) in tabs {
                            let selected = *active == val;
                            let text = if selected {
                                RichText::new(title).small().strong().color(s.tab_active_fg)
                            } else {
                                RichText::new(title).small().color(weak)
                            };
                            let fill = if selected { s.tab_active_bg } else { Color32::TRANSPARENT };
                            let btn = egui::Button::new(text)
                                .fill(fill)
                                .stroke(Stroke::NONE)
                                .corner_radius(CornerRadius::same(5));
                            if ui.add(btn).clicked() {
                                *active = val;
                            }
                        }
                    });
                });
        });
}

/// Subtle tonal top toolbar container for list/table panes.
pub fn toolbar<R>(ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> R {
    let s = style::surface(ui.visuals());
    let r = Frame::new()
        .fill(s.card)
        .stroke(Stroke::new(1.0, s.card_border))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(8, 5))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            body(ui)
        })
        .inner;
    ui.add_space(4.0);
    r
}

/// Floating dialog frame with a crisp border and soft elevation.
pub fn floating_frame(style: &egui::Style) -> Frame {
    let v = &style.visuals;
    let s = style::surface(v);
    let shadow = if v.dark_mode {
        egui::Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha(150) }
    } else {
        egui::Shadow { offset: [0, 6], blur: 20, spread: 0, color: Color32::from_black_alpha(45) }
    };
    Frame::window(style)
        .fill(v.panel_fill)
        .stroke(Stroke::new(1.0, s.card_border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(10))
        .shadow(shadow)
}

/// Hairline horizontal divider inside a card.
pub fn hairline(ui: &mut Ui) {
    let s = style::surface(ui.visuals());
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 6.0), Sense::hover());
    let y = rect.center().y;
    ui.painter().line_segment([egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)], Stroke::new(1.0, s.card_border));
}

/// Compact clickable summary button that expands a detail block below.
pub fn collapse_toggle(ui: &mut Ui, id: egui::Id, summary: &str, badge: &str, highlight_badge: bool) -> bool {
    let mut open: bool = ui.data_mut(|d| d.get_temp(id)).unwrap_or(false);
    let s = style::surface(ui.visuals());
    let h = ui.spacing().interact_size.y.max(22.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width().max(120.0), h), Sense::click());
    if resp.clicked() {
        open = !open;
        ui.data_mut(|d| d.insert_temp(id, open));
    }
    let fill = if resp.hovered() { ui.visuals().widgets.hovered.weak_bg_fill } else { ui.visuals().widgets.inactive.weak_bg_fill };
    ui.painter().rect_filled(rect, CornerRadius::same(5), fill);
    ui.painter().rect_stroke(rect, CornerRadius::same(5), ui.visuals().widgets.inactive.bg_stroke, StrokeKind::Inside);
    let icon = if open { Icon::ChevronDown } else { Icon::ChevronRight };
    let icon_rect = egui::Rect::from_min_size(egui::pos2(rect.left() + 6.0, rect.center().y - 6.0), Vec2::splat(12.0));
    icons::paint(ui.painter(), icon_rect, icon, ui.visuals().weak_text_color());
    let font = egui::TextStyle::Body.resolve(ui.style());
    let text_color = if highlight_badge { ui.visuals().text_color() } else { ui.visuals().weak_text_color() };
    ui.painter().text(egui::pos2(rect.left() + 22.0, rect.center().y), egui::Align2::LEFT_CENTER, summary, font.clone(), text_color);
    if !badge.is_empty() {
        let small = egui::TextStyle::Small.resolve(ui.style());
        let (bg, fg) = if highlight_badge { (s.chip_bg, s.chip_text) } else { (s.accent_soft, s.accent_fg) };
        let g = ui.painter().layout_no_wrap(badge.to_string(), small, fg);
        let bw = g.size().x + 12.0;
        let bh = (g.size().y + 2.0).min(rect.height() - 4.0);
        let brect = egui::Rect::from_min_size(egui::pos2(rect.right() - bw - 4.0, rect.center().y - bh / 2.0), Vec2::new(bw, bh));
        ui.painter().rect_filled(brect, CornerRadius::same(8), bg);
        ui.painter().galley(egui::pos2(brect.left() + 6.0, brect.center().y - g.size().y / 2.0), g, fg);
    }
    open
}

/// High-contrast button colour helper for workshop / tablet primary actions (WCAG >= 4.5:1).
pub fn workshop_ok_colors(dark: bool) -> (Color32, Color32) {
    if dark {
        (Color32::from_rgb(30, 126, 62), Color32::WHITE)
    } else {
        (Color32::from_rgb(24, 118, 54), Color32::WHITE)
    }
}

#[cfg(test)]
mod tests;
