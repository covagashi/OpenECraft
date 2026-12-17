//! Schematic editing beyond symbols and wires: drawing tools, layers, dimensions,
//! images, connection and cable definitions, property placement, and the
//! connection / cable / layer navigators.

use openecraft_i18n::tr;
use openecraft_core::graphics::{self};
use openecraft_core::model::*;
use openecraft_core::symbols::Anchor;
use openecraft_core::render::{self, Draw, Ink};
use openecraft_core::{forms, structure};
use egui::RichText;

/// A small T with the diagonal of a variant and the targets numbered as in the
/// connection symbols of EPLAN (the source port has no number).
pub fn junction_preview(ui: &mut egui::Ui, j: &Junction, selected: bool) -> egui::Response {
    use openecraft_core::geom::{p, P};
    let size = egui::vec2(44.0, 44.0);
    let (resp, painter) = ui.allocate_painter(size, egui::Sense::click());
    let rect = resp.rect;
    let stroke = if selected { ui.visuals().selection.stroke } else { ui.visuals().widgets.inactive.fg_stroke };
    painter.rect_stroke(rect, 3.0, stroke, egui::StrokeKind::Inside);
    let c = rect.center();
    let k = 1.6;
    let at = |q: P| egui::pos2(c.x + q.x * k, c.y + q.y * k);
    struct Painter<'a>(&'a egui::Painter, &'a dyn Fn(P) -> egui::Pos2, egui::Color32);
    impl Draw for Painter<'_> {
        fn line(&mut self, a: P, b: P, width: f32, _ink: Ink, _dashed: bool) {
            self.0.line_segment([(self.1)(a), (self.1)(b)], egui::Stroke::new(width * 4.0, self.2));
        }
        fn poly(&mut self, _pts: &[P], _closed: bool, _width: f32, _ink: Ink, _fill: bool) {}
        fn circle(&mut self, c: P, r: f32, _width: f32, _ink: Ink, _fill: bool) {
            self.0.circle_filled((self.1)(c), r * 1.6, self.2);
        }
        fn text(&mut self, pos: P, text: &str, size: f32, _h: openecraft_core::symbols::Anchor, _v: openecraft_core::render::VAnchor, _ink: Ink) {
            self.0.text((self.1)(pos), egui::Align2::CENTER_CENTER, text, egui::FontId::proportional(size * 3.0), self.2);
        }
    }
    let color = stroke.color;
    let mut d = Painter(&painter, &at, color);
    let reach = render::JUNCTION_R * 4.0;
    let flat = Junction { pos: p(0.0, 0.0), dot: false, ..j.clone() };
    for (a, b) in render::junction_arms(&flat, reach) {
        d.line(a, b, render::WIRE_W, Ink::Wire, false);
    }
    if j.is_corner() {
        return resp;
    }
    render::junction_symbol(&mut d, &flat, Ink::Wire, true, false);
    // The targets numbered: of a T-junction and a bridge from their source; a crossing
    // has none, every end is a source.
    if j.kind != JunctionKind::Crossing {
        for (i, (_, target)) in j.links().into_iter().enumerate() {
            let v = target.vector();
            let side = p(-v.y, v.x) * 2.6;
            d.text(v * (reach - 2.0) + side, &(i + 1).to_string(), 2.2, openecraft_core::symbols::Anchor::Center, openecraft_core::render::VAnchor::Middle, Ink::Text);
        }
    }
    resp
}

/// Selection of the layer of an item ("" is the default layer).
pub fn layer_combo(ui: &mut egui::Ui, id_source: &str, layer: &mut String, names: &[String]) {
    let shown = if layer.is_empty() { tr("(default)").to_string() } else { layer.clone() };
    egui::ComboBox::from_id_salt(id_source).selected_text(shown).show_ui(ui, |ui| {
        ui.selectable_value(layer, String::new(), tr("(default)"));
        for n in names.iter().filter(|n| !n.is_empty()) {
            ui.selectable_value(layer, n.clone(), n);
        }
    });
}

/// Sizes of a shape at the drawing scale `scale` of its page: width and height of
/// rectangles and ellipses, the length of lines and the radius of circles, arcs and
/// sectors can be changed; the outline length of arcs, sectors, polylines, polygons and
/// splines is shown.
pub fn shape_size_rows(ui: &mut egui::Ui, s: &mut Shape, scale: f32) {
    use openecraft_core::geom::{p, R};
    let size = |ui: &mut egui::Ui, v: &mut f32| ui.add(egui::DragValue::new(v).range(0.01..=1_000_000.0).clamp_existing_to_range(false).speed(0.5 * scale).suffix(" mm")).changed();
    let (extent, length) = graphics::shape_size(s);
    match s.kind {
        ShapeKind::Rect | ShapeKind::Ellipse => {
            let r = R::from_points(s.a, s.b);
            let (mut w, mut h) = (r.width() * scale, r.height() * scale);
            ui.label(tr("Width"));
            let cw = size(ui, &mut w);
            ui.end_row();
            ui.label(tr("Height"));
            let ch = size(ui, &mut h);
            ui.end_row();
            if cw || ch {
                // A turned shape keeps its middle.
                let size = p(w / scale, h / scale);
                let min = if s.angle == 0.0 { r.min } else { r.center() - size * 0.5 };
                (s.a, s.b) = (min, min + size);
            }
            angle_row(ui, &mut s.angle);
        }
        ShapeKind::Line => {
            let mut l = length * scale;
            ui.label(tr("Length"));
            if size(ui, &mut l) && length > 0.0 {
                s.b = s.a + (s.b - s.a) * (l / scale / length);
            }
            ui.end_row();
        }
        ShapeKind::Circle => {
            let mut r = s.a.dist(s.b) * scale;
            ui.label(tr("Radius"));
            if size(ui, &mut r) {
                s.b = s.a + p(r / scale, 0.0);
            }
            ui.end_row();
        }
        ShapeKind::Arc => {
            let mut r = s.a.dist(s.b) * scale;
            ui.label(tr("Radius"));
            if size(ui, &mut r) {
                graphics::set_radius(s, r / scale);
            }
            ui.end_row();
            ui.label(tr("Length"));
            ui.label(format!("{:.1} mm", length * scale));
            ui.end_row();
        }
        ShapeKind::Polyline | ShapeKind::Polygon | ShapeKind::Other(_) => {
            ui.label(tr("Size"));
            ui.label(format!("{:.1} × {:.1} mm", extent.x * scale, extent.y * scale));
            ui.end_row();
            ui.label(tr("Length"));
            ui.label(format!("{:.1} mm", length * scale));
            ui.end_row();
        }
    }
}

/// The angle an item is turned by, counter-clockwise.
pub fn angle_row(ui: &mut egui::Ui, angle: &mut f32) {
    ui.label(tr("Rotation"));
    if ui.add(egui::DragValue::new(angle).range(-360.0..=360.0).clamp_existing_to_range(false).speed(1.0).suffix(" °")).changed() {
        *angle = openecraft_core::grips::normal_angle(*angle);
    }
    ui.end_row();
}

/// Own colour of an item (none: the layer's or the normal colour).
pub fn color_field(ui: &mut egui::Ui, color: &mut Option<[u8; 3]>) {
    ui.horizontal(|ui| {
        let mut own = color.is_some();
        if ui.checkbox(&mut own, tr("Own colour")).changed() {
            *color = own.then_some([200, 30, 30]);
        }
        if let Some(c) = color {
            ui.color_edit_button_srgb(c);
        }
    });
}

pub fn corner_title(c: structure::BoxCorner) -> &'static str {
    match c {
        structure::BoxCorner::TopLeft => tr("Top left"),
        structure::BoxCorner::TopRight => tr("Top right"),
        structure::BoxCorner::BottomLeft => tr("Bottom left"),
        structure::BoxCorner::BottomRight => tr("Bottom right"),
    }
}

pub fn box_line_title(l: structure::BoxLine) -> &'static str {
    match l {
        structure::BoxLine::DashDot => tr("Dash-dot"),
        structure::BoxLine::Dashed => tr("Dashed"),
        structure::BoxLine::Solid => tr("Solid"),
    }
}

pub fn anchor_title(a: Anchor) -> &'static str {
    match a {
        Anchor::Left => tr("Left"),
        Anchor::Center => tr("Centred"),
        Anchor::Right => tr("Right"),
    }
}

pub fn valign_title(v: VAnchor) -> &'static str {
    match v {
        VAnchor::Top => tr("Top"),
        VAnchor::Middle => tr("Middle"),
        VAnchor::Bottom => tr("Bottom"),
    }
}

/// Properties of a free text: content with placeholders, height, rotation,
/// alignment, wrapping, style, frame, hyperlink, layer and path function text.
pub fn text_properties(ui: &mut egui::Ui, t: &mut TextItem, names: &[String]) {
    ui.label(RichText::new(if t.path_function { tr("Path function text") } else { tr("Text") }).strong());
    ui.add(egui::TextEdit::multiline(&mut t.text).desired_rows(3));
    egui::ComboBox::from_id_salt("tph")
        .selected_text(tr("Insert placeholder…"))
        .width(200.0)
        .show_ui(ui, |ui| {
            for (ph, meaning) in forms::PLACEHOLDERS.iter().filter(|(ph, _)| *ph != "{{ }}") {
                if ui.button(format!("{}  {}", tr(meaning), ph)).clicked() {
                    t.text.push_str(ph);
                }
            }
        })
        .response
        .on_hover_text(tr("Special text: project and page properties such as {page} or {prop:Name} are filled in when the page is drawn"));
    egui::Grid::new("txtprops").num_columns(2).show(ui, |ui| {
        ui.label(tr("Height (mm)"));
        ui.add(egui::DragValue::new(&mut t.size).range(1.0..=50.0).clamp_existing_to_range(false).speed(0.1));
        ui.end_row();
        ui.label(tr("Angle"));
        ui.horizontal(|ui| {
            ui.add(egui::DragValue::new(&mut t.angle).range(0.0..=359.9).clamp_existing_to_range(false).speed(1.0).suffix(" °"));
            for a in [0.0, 90.0, 180.0, 270.0] {
                ui.selectable_value(&mut t.angle, a, format!("{a:.0}°"));
            }
        });
        ui.end_row();
        ui.label(tr("Alignment"));
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("talign").selected_text(anchor_title(t.align)).show_ui(ui, |ui| {
                for a in [Anchor::Left, Anchor::Center, Anchor::Right] {
                    ui.selectable_value(&mut t.align, a, anchor_title(a));
                }
            });
            egui::ComboBox::from_id_salt("tvalign").selected_text(valign_title(t.valign)).show_ui(ui, |ui| {
                for v in [VAnchor::Top, VAnchor::Middle, VAnchor::Bottom] {
                    ui.selectable_value(&mut t.valign, v, valign_title(v));
                }
            });
        });
        ui.end_row();
        ui.label(tr("Wrap width (mm)"));
        ui.add(egui::DragValue::new(&mut t.width).range(0.0..=400.0).clamp_existing_to_range(false).speed(1.0)).on_hover_text(tr("0: no wrapping"));
        ui.end_row();
        ui.label(tr("Width factor"));
        ui.add(egui::DragValue::new(&mut t.width_factor).range(openecraft_core::model::WIDTH_FACTOR).clamp_existing_to_range(false).speed(0.01).max_decimals(2))
            .on_hover_text(tr("Width of the letters to their usual width (0.8: narrow lettering)"));
        ui.end_row();
        ui.label(tr("Style"));
        ui.horizontal(|ui| {
            ui.checkbox(&mut t.bold, tr("Bold"));
            ui.checkbox(&mut t.italic, tr("Italic"));
            ui.checkbox(&mut t.underline, tr("Underline"));
        });
        ui.end_row();
        ui.label(tr("Frame"));
        ui.horizontal(|ui| {
            ui.checkbox(&mut t.frame, tr("Border"));
            ui.checkbox(&mut t.background, tr("Background")).on_hover_text(tr("Covers what is behind the text"));
        });
        ui.end_row();
        ui.label(tr("Link"));
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut t.link).desired_width(150.0));
            if openecraft_parts::api::is_web_link(&t.link) {
                if ui.button(tr("Open link")).on_hover_text(tr("Ctrl + click on the text opens it as well")).clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(t.link.trim().to_string()));
                }
            } else if !t.link.trim().is_empty() {
                ui.colored_label(crate::style::warning(), tr("Only web and e-mail addresses (http, https, mailto) are links"));
            }
        });
        ui.end_row();
        ui.label(tr("Layer"));
        layer_combo(ui, "tlayer", &mut t.layer, names);
        ui.end_row();
    });
    ui.checkbox(&mut t.path_function, tr("Path function text"))
        .on_hover_text(tr("Function text of the functions in this column that have none of their own (device list, terminal, plug and PLC diagrams)"));
    color_field(ui, &mut t.color);
}

/// What the context menu of a device in the navigator asks for.
#[derive(Clone, Copy)]
pub enum DeviceAction {
    Select,
    Place,
    StopPlacing,
    Rename,
}

/// Context menu of a device in the device navigator.
pub fn device_menu(ui: &mut egui::Ui, placing: bool) -> Option<DeviceAction> {
    let mut a = None;
    if ui.button(tr("Select on this page")).clicked() {
        a = Some(DeviceAction::Select);
    }
    if ui.button(tr("Place functions of this device")).on_hover_text(tr("Symbols placed next get this device tag (contacts are numbered on)")).clicked() {
        a = Some(DeviceAction::Place);
    }
    if placing && ui.button(tr("Stop placing for this device")).clicked() {
        a = Some(DeviceAction::StopPlacing);
    }
    if ui.button(tr("Rename…")).clicked() {
        a = Some(DeviceAction::Rename);
    }
    if a.is_some() {
        ui.close();
    }
    a
}

pub fn shape_title(s: &Shape) -> &'static str {
    match s.kind {
        ShapeKind::Line => tr("Graphic line"),
        ShapeKind::Rect => tr("Graphic rectangle"),
        ShapeKind::Circle => tr("Circle"),
        ShapeKind::Ellipse => tr("Ellipse"),
        ShapeKind::Arc if s.pie => tr("Sector"),
        ShapeKind::Arc => tr("Arc"),
        ShapeKind::Polyline | ShapeKind::Polygon if s.spline => tr("Spline"),
        ShapeKind::Polyline => tr("Polyline"),
        ShapeKind::Polygon => tr("Polygon"),
        ShapeKind::Other(_) => tr("Shape"),
    }
}

pub fn dim_title(kind: DimKind) -> &'static str {
    match kind {
        DimKind::Aligned => tr("Aligned"),
        DimKind::Horizontal => tr("Horizontal"),
        DimKind::Vertical => tr("Vertical"),
    }
}

pub fn side_title(side: Option<LabelSide>) -> &'static str {
    match side {
        None => tr("Automatic"),
        Some(LabelSide::Left) => tr("Left"),
        Some(LabelSide::Right) => tr("Right"),
        Some(LabelSide::Above) => tr("Above"),
        Some(LabelSide::Below) => tr("Below"),
    }
}

/// Side of each connection point designation of a symbol (as seen on the page) and
/// the reset to automatic placement.
/// Place of the contact image of a coil or another main function.
pub fn contact_image_placement(ui: &mut egui::Ui, s: &mut SymbolInst) {
    use super::xref_ui::contact_image_place_title;
    ui.horizontal(|ui| {
        ui.label(tr("Contact image"));
        let title = s.contact_image_place.map_or(tr("As set for the project"), contact_image_place_title);
        egui::ComboBox::from_id_salt("contact_image_place").selected_text(title).show_ui(ui, |ui| {
            let mut place = s.contact_image_place;
            ui.selectable_value(&mut place, None, tr("As set for the project"));
            for p in ContactImagePlace::ALL {
                ui.selectable_value(&mut place, Some(p), contact_image_place_title(p));
            }
            if place != s.contact_image_place {
                s.contact_image_place = place;
                s.contact_image_offset = None;
            }
        });
    });
    ui.horizontal(|ui| {
        if s.contact_image_offset.is_some() {
            ui.weak(tr("Contact image placed by hand"));
            if ui.small_button(tr("Reset")).on_hover_text(tr("Back to its automatic place")).clicked() {
                s.contact_image_offset = None;
            }
        } else {
            ui.weak(tr("Drag the contact image of the selected symbol to place it."));
        }
    });
}

/// The places of the designations `stacks` ([`render::pin_label_stacks`]), each stored on
/// the first pin of its point.
pub fn pin_label_placement(ui: &mut egui::Ui, s: &mut SymbolInst, stacks: &[(usize, String)]) {
    ui.label(tr("Connection point designations"));
    ui.weak(tr("Drag a connection point designation of the selected symbol to place it."));
    egui::Grid::new("pinlabels").num_columns(3).show(ui, |ui| {
        for &(i, ref text) in stacks {
            let label = s.pin_placement(i);
            let shown = label.side.map(|x| x.on_page(s.rot, s.mirror));
            let mut side = shown;
            ui.label(text);
            egui::ComboBox::from_id_salt(("pinside", i)).selected_text(side_title(side)).show_ui(ui, |ui| {
                ui.selectable_value(&mut side, None, side_title(None));
                for x in LabelSide::ALL {
                    ui.selectable_value(&mut side, Some(x), side_title(Some(x)));
                }
            });
            if side != shown {
                s.set_pin_placement(i, PinPlacement { side: side.map(|x| x.in_symbol(s.rot, s.mirror)), offset: Default::default() });
            }
            if ui.add_enabled(!label.is_auto(), egui::Button::new(tr("Reset")).small()).on_hover_text(tr("Automatic placement")).clicked() {
                s.set_pin_placement(i, PinPlacement::default());
            }
            ui.end_row();
        }
    });
}
