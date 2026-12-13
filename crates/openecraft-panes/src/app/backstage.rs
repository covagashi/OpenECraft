//! The backstage view behind the File tab: a left column of pages and commands (start,
//! new, open, save, import, export, print, info, settings, help, quit) and the page
//! chosen on the right. Esc or the arrow at the top goes back to the project; while no
//! project is open the backstage stays (File › Start, `start_page`).

use super::*;

/// An entry of the backstage's left column: `selected` is the page shown, `highlighted`
/// the entry Up and Down moved to (Enter opens it); its access character `key` at the right.
pub fn backstage_entry(ui: &mut egui::Ui, icon: Icon, title: &str, key: char, selected: bool, highlighted: bool) -> egui::Response {
    let h = 30.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), h), egui::Sense::click());
    let enabled = ui.is_enabled();
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, selected, title));
    let v = ui.visuals();
    if selected {
        ui.painter().rect_filled(rect, 3.0, v.selection.bg_fill);
    } else if resp.hovered() || highlighted {
        ui.painter().rect_filled(rect, 3.0, v.widgets.hovered.weak_bg_fill);
    }
    if highlighted || resp.has_focus() {
        ui.painter().rect_stroke(rect.shrink(1.0), 3.0, v.selection.stroke, egui::StrokeKind::Inside);
    }
    let color = if enabled { v.text_color() } else { v.weak_text_color() };
    icons::paint(ui.painter(), egui::Rect::from_min_size(rect.min + egui::vec2(8.0, 6.0), egui::Vec2::splat(18.0)), icon, color);
    let font = egui::TextStyle::Button.resolve(ui.style());
    ui.painter().text(egui::pos2(rect.min.x + 34.0, rect.center().y), egui::Align2::LEFT_CENTER, title, font.clone(), color);
    ui.painter().text(egui::pos2(rect.max.x - 10.0, rect.center().y), egui::Align2::RIGHT_CENTER, key, font, v.weak_text_color());
    resp
}

/// The icon of an export: what it puts out.
pub fn export_icon(e: &openecraft_api::Exporter) -> Icon {
    let name: &str = e.name.as_ref();
    match e.extension.to_ascii_lowercase().as_str() {
        _ if name.starts_with("plc") || name == "aml" => Icon::Plc,
        _ if name.starts_with("harness") || name.starts_with("kbl") || name == "nailboard" => Icon::Harness,
        _ if name.starts_with("marking") => Icon::Marking,
        _ if name.starts_with("preplanning") => Icon::Preplanning,
        _ if name == "dictionary" => Icon::Languages,
        _ if name == "device_tags" => Icon::Device,
        _ if name == "manufacturing_package" || name == "copper_bar_program" => Icon::Drill,
        "pdf" | "html" => Icon::Print,
        "svg" => Icon::Image,
        "dxf" | "dwg" => Icon::Line,
        "gltf" | "stp" | "igs" | "ifc" | "jt" | "x_t" | "sc" => Icon::Cube,
        "csv" | "xlsx" => Icon::Table,
        _ => Icon::Upload,
    }
}

/// An entry of the export page: icon, title and the file type.
pub fn export_entry(ui: &mut egui::Ui, icon: Icon, title: &str, extension: &str) -> egui::Response {
    let size = egui::vec2(330.0, 44.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
    let v = ui.visuals();
    let stroke = if resp.hovered() { v.widgets.hovered.bg_stroke } else { v.widgets.noninteractive.bg_stroke };
    ui.painter().rect(rect, 6.0, v.faint_bg_color, stroke, egui::StrokeKind::Inside);
    icons::paint(ui.painter(), egui::Rect::from_center_size(egui::pos2(rect.min.x + 22.0, rect.center().y), egui::Vec2::splat(24.0)), icon, v.text_color());
    let ext = ui.painter().layout_no_wrap(format!(".{extension}"), egui::TextStyle::Small.resolve(ui.style()), v.weak_text_color());
    let galley = ui.painter().layout(title.to_string(), egui::TextStyle::Small.resolve(ui.style()), v.text_color(), size.x - 60.0 - ext.size().x);
    ui.painter().galley(egui::pos2(rect.min.x + 42.0, rect.center().y - galley.size().y / 2.0), galley, v.text_color());
    ui.painter().galley(egui::pos2(rect.max.x - 8.0 - ext.size().x, rect.center().y - ext.size().y / 2.0), ext, v.weak_text_color());
    resp
}

/// A large square tile with an icon and a title (File › Start).
pub fn tile(ui: &mut egui::Ui, icon: Icon, title: &str) -> egui::Response {
    let size = egui::vec2(120.0, 92.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
    let v = ui.visuals();
    let stroke = if resp.hovered() { v.widgets.hovered.bg_stroke } else { v.widgets.noninteractive.bg_stroke };
    ui.painter().rect(rect, 6.0, v.faint_bg_color, stroke, egui::StrokeKind::Inside);
    icons::paint(ui.painter(), egui::Rect::from_center_size(egui::pos2(rect.center().x, rect.min.y + 32.0), egui::Vec2::splat(32.0)), icon, v.text_color());
    let galley = ui.painter().layout(title.to_string(), egui::TextStyle::Small.resolve(ui.style()), v.text_color(), size.x - 10.0);
    ui.painter().galley(egui::pos2(rect.center().x - galley.size().x / 2.0, rect.min.y + 56.0), galley, v.text_color());
    resp
}
