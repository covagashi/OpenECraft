//! The welcome page, a pane beside the page: shown at the start (Settings › On startup)
//! and when the project is closed, also from Help › Welcome page. New projects, the
//! recent projects beside the demo and the example projects, the tutorial chapters and
//! what is new, under the logo drawn as a part of a schematic.

use super::*;

/// Below this width the recent projects and the examples are one column.
pub const TWO_COLUMNS: f32 = 720.0;

/// The widest the content of the welcome page gets.
pub const CONTENT_WIDTH: f32 = 1120.0;

/// The logo of the editor as a part of a schematic: a sheet with its grid and column
/// numbers, the contact of the logo between two potentials with a lamp, their tags and
/// connection numbers, and a title block naming the editor and its version.
pub fn ecad_logo(ui: &mut egui::Ui, version: &str) -> egui::Response {
    let size = egui::vec2(300.0, 210.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::hover());
    let v = ui.visuals();
    let dark = v.dark_mode;
    let sheet = if dark { egui::Color32::from_gray(22) } else { egui::Color32::WHITE };
    let ink = v.strong_text_color();
    let faint = v.weak_text_color();
    let wire = if dark { egui::Color32::from_rgb(110, 160, 245) } else { egui::Color32::from_rgb(30, 80, 190) };
    let amber = egui::Color32::from_rgb(245, 184, 46);
    let p = ui.painter();
    let thin = egui::Stroke::new(1.0, faint);
    p.rect(rect, 2.0, sheet, thin, egui::StrokeKind::Inside);
    // The frame: a strip of column numbers on top, the title block at the bottom.
    let block_h = 34.0;
    let inner = egui::Rect::from_min_max(rect.min + egui::vec2(8.0, 18.0), rect.max - egui::vec2(8.0, block_h + 6.0));
    p.rect_stroke(inner, 0.0, thin, egui::StrokeKind::Inside);
    let small = egui::FontId::monospace(9.0);
    let columns = 4;
    for c in 0..columns {
        let x0 = inner.left() + inner.width() * c as f32 / columns as f32;
        if c > 0 {
            p.line_segment([egui::pos2(x0, rect.top() + 6.0), egui::pos2(x0, inner.top())], thin);
        }
        let x = x0 + inner.width() / columns as f32 / 2.0;
        p.text(egui::pos2(x, rect.top() + 12.0), egui::Align2::CENTER_CENTER, (c + 1).to_string(), small.clone(), faint);
    }
    // The grid of the sheet.
    let dot = faint.gamma_multiply(0.45);
    let mut y = inner.top() + 8.0;
    while y < inner.bottom() - 2.0 {
        let mut x = inner.left() + 8.0;
        while x < inner.right() - 2.0 {
            p.rect_filled(egui::Rect::from_center_size(egui::pos2(x, y), egui::Vec2::splat(1.0)), 0.0, dot);
            x += 8.0;
        }
        y += 8.0;
    }
    // Two potentials and the circuit between them.
    let (top, bottom) = (inner.top() + 16.0, inner.bottom() - 12.0);
    let wire_stroke = egui::Stroke::new(1.4, wire);
    let label = egui::FontId::monospace(10.0);
    for (y, name) in [(top, "L+"), (bottom, "M")] {
        p.line_segment([egui::pos2(inner.left() + 24.0, y), egui::pos2(inner.right() - 6.0, y)], wire_stroke);
        p.text(egui::pos2(inner.left() + 6.0, y), egui::Align2::LEFT_CENTER, name, label.clone(), wire);
    }
    let x = inner.left() + inner.width() * 0.42;
    // The contact of the logo (its 256 units), scaled to the upper part of the branch.
    let s = 82.0 / 184.32;
    let at = |ux: f32, uy: f32| egui::pos2(x + (ux - 128.0) * s, top + (uy - 35.84) * s);
    let lead = egui::Stroke::new(1.6, ink);
    p.line_segment([at(128.0, 35.84), at(128.0, 97.28)], lead);
    p.line_segment([at(128.0, 97.28), at(99.84, 97.28)], lead);
    p.line_segment([at(128.0, 158.72), at(128.0, 220.16)], lead);
    p.line_segment([at(128.0, 158.72), at(79.36, 84.48)], egui::Stroke::new(2.2, amber));
    // The lamp below it.
    let lamp = egui::pos2(x, at(128.0, 220.16).y + 22.0);
    let r = 9.0;
    p.line_segment([at(128.0, 220.16), egui::pos2(x, lamp.y - r)], lead);
    p.circle_stroke(lamp, r, lead);
    let d = r * std::f32::consts::FRAC_1_SQRT_2;
    p.line_segment([lamp + egui::vec2(-d, -d), lamp + egui::vec2(d, d)], lead);
    p.line_segment([lamp + egui::vec2(-d, d), lamp + egui::vec2(d, -d)], lead);
    p.line_segment([egui::pos2(x, lamp.y + r), egui::pos2(x, bottom)], lead);
    for y in [top, bottom] {
        p.circle_filled(egui::pos2(x, y), 2.6, wire);
    }
    // Tags and connection numbers, as the editor writes them.
    let mid = at(128.0, 128.0);
    p.text(mid + egui::vec2(-34.0, 0.0), egui::Align2::RIGHT_CENTER, "-S1", label.clone(), ink);
    p.text(at(128.0, 60.0) + egui::vec2(4.0, 0.0), egui::Align2::LEFT_CENTER, "13", small.clone(), faint);
    p.text(at(128.0, 200.0) + egui::vec2(4.0, 0.0), egui::Align2::LEFT_CENTER, "14", small.clone(), faint);
    p.text(lamp + egui::vec2(-r - 8.0, 0.0), egui::Align2::RIGHT_CENTER, "-H1", label.clone(), ink);
    p.text(egui::pos2(x + 40.0, mid.y - 6.0), egui::Align2::LEFT_CENTER, "OpenECraft", egui::FontId::proportional(17.0), ink);
    p.text(egui::pos2(x + 40.0, mid.y + 12.0), egui::Align2::LEFT_CENTER, tr("Electrical CAE"), egui::FontId::proportional(11.0), faint);
    // The title block.
    let block = egui::Rect::from_min_max(egui::pos2(rect.left() + 8.0, rect.bottom() - block_h - 2.0), rect.max - egui::vec2(8.0, 4.0));
    p.rect_stroke(block, 0.0, thin, egui::StrokeKind::Inside);
    let split = [0.0, 0.5, 0.75, 1.0].map(|f| block.left() + block.width() * f);
    for x in &split[1..3] {
        p.line_segment([egui::pos2(*x, block.top()), egui::pos2(*x, block.bottom())], thin);
    }
    let cells = [(tr("Project"), "OpenECraft"), (tr("Version"), version), (tr("Sheet"), "1 / 1")];
    for (i, (k, v)) in cells.iter().enumerate() {
        let left = split[i] + 4.0;
        p.text(egui::pos2(left, block.top() + 8.0), egui::Align2::LEFT_CENTER, k, egui::FontId::proportional(8.0), faint);
        p.text(egui::pos2(left, block.top() + 22.0), egui::Align2::LEFT_CENTER, *v, egui::FontId::proportional(12.0), ink);
    }
    resp
}

/// An action of the welcome page as a wide card: its icon and title.
pub fn action_card(ui: &mut egui::Ui, icon: Icon, title: &str) -> egui::Response {
    let size = egui::vec2(196.0, 48.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
    let v = ui.visuals();
    let stroke = if resp.hovered() || resp.has_focus() { egui::Stroke::new(1.0, v.selection.stroke.color) } else { v.widgets.noninteractive.bg_stroke };
    let fill = if resp.hovered() { v.widgets.hovered.weak_bg_fill } else { v.extreme_bg_color };
    ui.painter().rect(rect, 6.0, fill, stroke, egui::StrokeKind::Inside);
    icons::paint(ui.painter(), egui::Rect::from_center_size(egui::pos2(rect.left() + 26.0, rect.center().y), egui::Vec2::splat(24.0)), icon, v.selection.stroke.color);
    let clip = rect.shrink(4.0);
    ui.painter().with_clip_rect(clip).text(egui::pos2(rect.left() + 48.0, rect.center().y), egui::Align2::LEFT_CENTER, title, egui::TextStyle::Button.resolve(ui.style()), v.strong_text_color());
    resp
}
