//! The dialogs that stay windows (project and page properties, part selection, export
//! parameters, workspaces), the progress of opening a project, the Reports pane and the
//! keyboard shortcuts.

use super::*;
use super::report_page_ui::ReportAction;
use openecraft_core::engine::{FieldValue, Op, TypedOp};
use openecraft_core::grid::Grid;
use openecraft_core::ops;
use openecraft_core::model::report_blocks::ReportPart;
use openecraft_core::structure::PageAspectKind;

/// Least width of the name and value fields of a project property.
pub const PROPERTY_NAME_WIDTH: f32 = 120.0;
pub const PROPERTY_VALUE_WIDTH: f32 = 160.0;
/// Least height of the list of project properties before it scrolls.
pub const PROPERTY_LIST_HEIGHT: f32 = 200.0;

/// Widths of the name and value fields of a project property in a row `width` wide that
/// also holds a button `button` wide, `gap` between them: the name gets two fifths, the
/// value the rest, neither less than its least width. Set explicitly because egui
/// keeps a grid column as narrow as it was in the first frame.
pub fn property_widths(width: f32, button: f32, gap: f32) -> (f32, f32) {
    let rest = width - button - 2.0 * gap;
    let name = (rest * 0.4).max(PROPERTY_NAME_WIDTH);
    (name, (rest - name).max(PROPERTY_VALUE_WIDTH))
}

/// Renames the project property `old` to `new` unless `new` is empty or taken; true
/// when renamed.
pub fn rename_property(props: &mut std::collections::BTreeMap<String, String>, old: &str, new: String) -> bool {
    if new.is_empty() || props.contains_key(&new) {
        return false;
    }
    match props.remove(old) {
        Some(v) => {
            props.insert(new, v);
            true
        }
        None => false,
    }
}

/// The rows of the project info (name to revision) in a grid of two columns: of the
/// open project and of a project of the project server.
pub fn info_rows(ui: &mut egui::Ui, info: &mut openecraft_core::model::ProjectInfo) {
    let line = |ui: &mut egui::Ui, text: &mut String| ui.add(egui::TextEdit::singleline(text).desired_width(f32::INFINITY));
    ui.label(tr("Project name"));
    line(ui, &mut info.name);
    ui.end_row();
    ui.label(tr("Description"));
    ui.add(egui::TextEdit::multiline(&mut info.description).desired_width(f32::INFINITY));
    ui.end_row();
    ui.label(tr("Company"));
    line(ui, &mut info.company);
    ui.end_row();
    ui.label(tr("Created by"));
    line(ui, &mut info.creator);
    ui.end_row();
    ui.label(tr("Date"));
    line(ui, &mut info.date);
    ui.end_row();
    ui.label(tr("Revision"));
    line(ui, &mut info.revision);
    ui.end_row();
}

/// What the user did to the free project properties besides typing a value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PropertyAction {
    /// A new property with a free name (`Property1`, `Property2`, ...).
    Add,
    Remove(String),
    /// Renames the property `old` (the first) to `new`.
    Rename(String, String),
}

impl PropertyAction {
    /// Makes the action on `props`. A rename onto a name that is taken and a property that is gone are refused
    /// and change nothing.
    pub fn apply(&self, props: &mut std::collections::BTreeMap<String, String>) -> Result<(), String> {
        match self {
            PropertyAction::Add => {
                let mut n = props.len() + 1;
                while props.contains_key(&format!("Property{n}")) {
                    n += 1;
                }
                props.insert(format!("Property{n}"), String::new());
            }
            PropertyAction::Remove(k) => {
                props.remove(k).ok_or_else(|| tr_fmt!("Unknown property: {}", k))?;
            }
            PropertyAction::Rename(old, new) => {
                if !props.contains_key(old) {
                    return Err(tr_fmt!("Unknown property: {}", old));
                }
                if !rename_property(props, old, new.clone()) {
                    return Err(tr_fmt!("{} exists already", new));
                }
            }
        }
        Ok(())
    }
}

/// The free project properties: a list at most `height` high that scrolls, and the
/// button that adds one. Values are typed into `props`; adding, removing and renaming
/// are given back to be made after the frame.
pub fn property_list(ui: &mut egui::Ui, props: &mut std::collections::BTreeMap<String, String>, height: f32) -> Vec<PropertyAction> {
    ui.label(RichText::new(tr("Project properties")).strong()).on_hover_text(tr("Shown in title blocks with {prop:Name}"));
    let mut actions = Vec::new();
    egui::ScrollArea::vertical().id_salt("prjprops").max_height(height).auto_shrink([false, true]).show(ui, |ui| {
        let gap = ui.spacing().item_spacing.x;
        // A floating scroll bar is drawn over the rows: keep the remove buttons clear of it.
        let scroll = &ui.spacing().scroll;
        let bar = if scroll.floating { scroll.bar_width + scroll.bar_inner_margin } else { 0.0 };
        let (name_w, value_w) = property_widths(ui.available_width() - bar, ui.spacing().interact_size.y, gap);
        for (k, v) in props.iter_mut() {
            ui.horizontal(|ui| {
                // The name is applied when the field loses focus: renaming
                // re-sorts the rows, so a rename per key stroke would move the
                // text cursor to another property. An empty name keeps the old one.
                let id = ui.make_persistent_id(("prjprop", k.as_str()));
                let mut name = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or_else(|| k.clone());
                let r = ui.add(egui::TextEdit::singleline(&mut name).id(id.with("edit")).desired_width(name_w));
                if r.lost_focus() && !ui.input(|i| i.key_pressed(egui::Key::Escape)) && !name.is_empty() && name != *k {
                    actions.push(PropertyAction::Rename(k.clone(), name.clone()));
                }
                if r.has_focus() {
                    ui.data_mut(|d| d.insert_temp(id, name));
                } else {
                    ui.data_mut(|d| d.remove::<String>(id));
                }
                ui.add(egui::TextEdit::singleline(v).desired_width(value_w));
                if icons::button(ui, Icon::Delete, tr("Remove")).clicked() {
                    actions.push(PropertyAction::Remove(k.clone()));
                }
            });
        }
    });
    if icons::text_button(ui, Icon::Plus, tr("Property")).clicked() {
        actions.push(PropertyAction::Add);
    }
    actions
}

/// The structure section of the page properties: the identifiers per aspect, checked
/// before they can be applied. Returns the structure to apply.
pub fn page_structure_ui(ui: &mut egui::Ui, pg: &Page, pi: usize, page_aspects: &[Aspect], structure_entries: &[openecraft_core::model::structure::StructureSegment]) -> Option<(Dt, bool)> {
    let mut apply = None;
    ui.label(RichText::new(tr("Structure (IEC 81346)")).strong());
    let key = ui.scope_id().with(("page_structure", pi));
    let (mut dt, mut move_devices): (Dt, bool) = ui.data_mut(|d| d.get_temp(key)).unwrap_or_else(|| (Dt::of_page(pg), true));
    let current = Dt::of_page(pg);
    egui::Grid::new("pgstruct").num_columns(3).show(ui, |ui| {
        for a in Aspect::ALL.into_iter().filter(|a| page_aspects.contains(a) || !current.get(*a).is_empty()) {
            ui.label(format!("{}  {}", a.title(), a.prefix()));
            let hint = match a {
                Aspect::Assignment => tr("e.g. PRD, UTIL"),
                Aspect::Function => tr("e.g. A1, PUMP.2"),
                Aspect::Installation => tr("e.g. HALL1, PLANT2"),
                Aspect::Location => tr("e.g. CAB1, FIELD"),
                Aspect::Other => tr("e.g. S1, OPT2"),
                Aspect::Product => tr("e.g. U1, U1-A2"),
            };
            ui.add(egui::TextEdit::singleline(dt.get_mut(a)).hint_text(hint).desired_width(140.0));
            let defined: Vec<_> = structure_entries.iter().filter(|e| e.aspect == a).collect();
            ui.add_enabled_ui(!defined.is_empty(), |ui| {
                let r = icons::button(ui, Icon::ChevronDown, tr("Identifiers of the structure management"));
                egui::Popup::menu(&r).show(|ui| {
                    for e in defined {
                        if ui.button(format!("{}  {}", a.format(&e.identifier), e.description)).clicked() {
                            *dt.get_mut(a) = e.identifier.clone();
                            ui.close();
                        }
                    }
                });
            });
            ui.end_row();
        }
    });
    ui.checkbox(&mut move_devices, tr("Move the devices of this page into the new structure"))
        .on_hover_text(tr("Renames the devices (all their functions, also on other pages)"));
    let mut cleaned = Page::default();
    dt.apply_to(&mut cleaned);
    let changed = Dt::of_page(&cleaned) != current;
    let problem = Aspect::ALL.into_iter().find_map(|a| openecraft_core::structure::check_identifier(a, dt.get(a)).err());
    if let Some(p) = &problem {
        ui.colored_label(crate::style::error(), p);
    }
    if ui.add_enabled(changed && problem.is_none(), egui::Button::new(tr("Apply structure"))).clicked() {
        apply = Some((dt.clone(), move_devices));
    }
    ui.weak(tr("Devices placed on the page get its structure; their tags are shown without it."));
    ui.data_mut(|d| d.insert_temp(key, (dt, move_devices)));
    apply
}

/// The page aspects of the page properties (document kind) the project uses or the
/// page has: a code typed in (taken when the field is left) or one of the defined
/// codes. Returns the code to set.
pub fn page_aspects_ui(ui: &mut egui::Ui, pg: &Page, pi: usize, structures: &openecraft_core::structure::Structures) -> Option<(&'static openecraft_core::structure::PageAspectKind, String)> {
    let mut out = None;
    for kind in openecraft_core::structure::PAGE_ASPECTS.iter().filter(|k| structures.page_aspect(k.key).is_some() || !k.of(pg).is_empty()) {
        ui.horizontal(|ui| {
            ui.label(format!("{}  {}", kind.title(), kind.prefix));
            let key = ui.scope_id().with(("page_aspect", pi, kind.key));
            let mut text: String = ui.data_mut(|d| d.get_temp(key)).unwrap_or_else(|| kind.of(pg).to_string());
            let r = ui.add_enabled(!pg.locked, egui::TextEdit::singleline(&mut text).hint_text(tr("e.g. EFS")).desired_width(80.0));
            if r.has_focus() {
                ui.data_mut(|d| d.insert_temp(key, text.clone()));
            } else {
                ui.data_mut(|d| d.remove::<String>(key));
            }
            if r.lost_focus() && text.trim() != kind.of(pg) {
                out = Some((kind, text.trim().to_string()));
            }
            let codes = structures.page_aspect(kind.key).map(|p| p.entries.as_slice()).unwrap_or_default();
            ui.add_enabled_ui(!codes.is_empty() && !pg.locked, |ui| {
                let r = icons::button(ui, Icon::ChevronDown, tr("Codes of the structure management"));
                egui::Popup::menu(&r).show(|ui| {
                    if ui.button(tr("(none)")).clicked() {
                        out = Some((kind, String::new()));
                        ui.close();
                    }
                    for c in codes {
                        if ui.button(format!("{}  {}", kind.format(&c.id), c.description)).clicked() {
                            out = Some((kind, c.id.clone()));
                            ui.close();
                        }
                    }
                });
            });
            ui.weak(structures.code_description(kind.key, kind.of(pg)));
        });
    }
    out
}

/// The options of a model view page: scale, line-up, the views (direction, doors, overall
/// dimensions, place), section, explosion and the hand dimensions of the first view.
pub fn model_page_options(ui: &mut egui::Ui, pg: &mut openecraft_core::model::Page, layout: &openecraft_core::model::panel::Layout) {
    use openecraft_core::model::{Axis3, HandDim, SectionPlane, ViewDir, ViewPlace};
    if !matches!(pg.kind, PageKind::Model(_)) {
        return;
    }
    let kind = pg.kind;
    ui.horizontal(|ui| {
        ui.label(tr("Scale"));
        let shown = if pg.scale <= 1.0 { tr("Fit onto the page").to_string() } else { openecraft_core::graphics::scale_text(pg.scale) };
        egui::ComboBox::from_id_salt("mvscale").selected_text(shown).show_ui(ui, |ui| {
            ui.selectable_value(&mut pg.scale, 1.0, tr("Fit onto the page"));
            for s in [2.0, 5.0, 10.0, 15.0, 20.0, 25.0, 50.0] {
                ui.selectable_value(&mut pg.scale, s, openecraft_core::graphics::scale_text(s));
            }
        });
        if pg.scale > 1.0 {
            ui.add(egui::DragValue::new(&mut pg.scale).range(2.0..=100_000.0).clamp_existing_to_range(false).speed(0.5).prefix("1 : "));
        }
    });
    let m = &mut pg.model;
    ui.checkbox(&mut m.lineup, tr("Whole line-up")).on_hover_text(tr("The enclosures bayed with this one beside it, as they stand in the line-up"));
    let axis = |ui: &mut egui::Ui, id: &str, a: &mut Axis3| {
        egui::ComboBox::from_id_salt(id).width(40.0).selected_text(a.key()).show_ui(ui, |ui| {
            for x in Axis3::ALL {
                ui.selectable_value(a, x, x.key());
            }
        });
    };
    let (mut places, mut remove_view) = (m.places(), None);
    for (i, v) in places.iter_mut().enumerate() {
        ui.horizontal_wrapped(|ui| {
            ui.label(tr_fmt!("View {}", i + 1));
            egui::ComboBox::from_id_salt(("mvdir", i)).selected_text(tr(v.dir.title())).show_ui(ui, |ui| {
                for d in ViewDir::ALL {
                    ui.selectable_value(&mut v.dir, d, tr(d.title()));
                }
            });
            ui.checkbox(&mut v.doors, tr("Doors closed")).on_hover_text(tr("The doors shown closed (otherwise they are left out and the inside shows)"));
            ui.add_enabled(v.dir != ViewDir::Iso, egui::Checkbox::new(&mut v.overall, tr("Overall dimensions"))).on_hover_text(tr("The overall width and height dimensioned (the depth in a top view; not in an isometric view)"));
            let mut placed = v.at.is_some();
            if ui.checkbox(&mut placed, tr("Placed")).on_hover_text(tr("The middle of the view on the page in mm from the top left corner of the drawing area; otherwise beside the other views")).changed() {
                v.at = placed.then_some([150.0, 100.0]);
            }
            if let Some(at) = &mut v.at {
                ui.add(egui::DragValue::new(&mut at[0]).speed(1.0).prefix("x ").suffix(" mm"));
                ui.add(egui::DragValue::new(&mut at[1]).speed(1.0).prefix("y ").suffix(" mm"));
            }
            if i > 0 && ui.small_button(tr("Delete")).clicked() {
                remove_view = Some(i);
            }
        });
    }
    for (i, v) in places.into_iter().enumerate() {
        m.set_place(i, v);
    }
    if let Some(i) = remove_view {
        m.views.remove(i - 1);
    }
    if ui.button(tr("Add view")).on_hover_text(tr("A further view of the model beside the others, at the same scale")).clicked() {
        let dir = if m.dir == ViewDir::Iso { ViewDir::Front } else { ViewDir::Iso };
        m.views.push(ViewPlace { dir, ..ViewPlace::default() });
    }
    if !m.views.is_empty() {
        ui.weak(tr("Section, exploded view and dimensions below belong to view 1."));
    }
    ui.horizontal(|ui| {
        let mut on = m.section.is_some();
        if ui.checkbox(&mut on, tr("Section")).on_hover_text(tr("Cuts the model open at a plane: what lies beyond it is left out")).changed() {
            let enc = layout.enclosures.iter().find(|e| matches!(kind, PageKind::Model(id) if id == e.id));
            m.section = on.then(|| enc.map_or_else(SectionPlane::default, |e| SectionPlane::through_middle(Axis3::X, e)));
        }
        if let Some(s) = &mut m.section {
            axis(ui, "mvsec", &mut s.axis);
            ui.add(egui::DragValue::new(&mut s.at).speed(1.0).suffix(" mm"));
            ui.checkbox(&mut s.flip, tr("Other side"));
        }
    });
    ui.horizontal(|ui| {
        ui.label(tr("Exploded view"));
        ui.add(egui::DragValue::new(&mut m.explode).range(0.0..=10.0).clamp_existing_to_range(false).speed(0.01)).on_hover_text(tr("How far the parts move apart (0: not exploded)"));
        axis(ui, "mvexp", &mut m.explode_axis);
    });
    let mut remove = None;
    for (i, dim) in m.dimensions.iter_mut().enumerate() {
        ui.horizontal_wrapped(|ui| {
            for (prefix, v) in ["x1 ", "y1 ", "z1 ", "x2 ", "y2 ", "z2 "].into_iter().zip(dim.a.iter_mut().chain(dim.b.iter_mut())) {
                ui.add(egui::DragValue::new(v).speed(1.0).prefix(prefix));
            }
            ui.label(format!("= {:.0} mm", openecraft_core::modelview::length(dim)));
            if ui.small_button(tr("Delete")).clicked() {
                remove = Some(i);
            }
        });
    }
    if let Some(i) = remove {
        m.dimensions.remove(i);
    }
    if ui.button(tr("Add dimension")).on_hover_text(tr("A dimension between two points of the model (x, y, z in mm each)")).clicked() {
        m.dimensions.push(HandDim { a: [0.0; 3], b: [100.0, 0.0, 0.0] });
    }
}

/// The options of an installation plan page: scale, rooms, what is shown and the parts
/// of the device tags.
pub fn plan_page_options(ui: &mut egui::Ui, pg: &mut openecraft_core::model::Page, layout: &openecraft_core::model::panel::Layout, level: u64) {
    ui.horizontal(|ui| {
        ui.label(tr("Scale"));
        let shown = if pg.scale <= 1.0 { tr("Fit onto the page").to_string() } else { openecraft_core::graphics::scale_text(pg.scale) };
        egui::ComboBox::from_id_salt("plscale").selected_text(shown).show_ui(ui, |ui| {
            ui.selectable_value(&mut pg.scale, 1.0, tr("Fit onto the page"));
            for s in [10.0, 20.0, 25.0, 50.0, 75.0, 100.0, 200.0, 250.0, 500.0] {
                ui.selectable_value(&mut pg.scale, s, openecraft_core::graphics::scale_text(s));
            }
        });
        // Asked after the choice: a fitted page has no scale to type (its 1 : 1 would be
        // clamped to the least scale and the choice lost).
        if pg.scale > 1.0 {
            ui.add(egui::DragValue::new(&mut pg.scale).range(2.0..=100_000.0).clamp_existing_to_range(false).speed(0.5).prefix("1 : "));
        }
    });
    ui.horizontal(|ui| {
        ui.label(tr("Building level"));
        let name = |b: &openecraft_core::model::panel::Building, l: &openecraft_core::model::panel::Level| format!("{} {}", b.name, l.name);
        let shown = layout.buildings.iter().find_map(|b| b.levels.iter().find(|l| l.id == level).map(|l| name(b, l))).unwrap_or_else(|| tr("(none)").to_string());
        egui::ComboBox::from_id_salt("pllevel").selected_text(shown).show_ui(ui, |ui| {
            for b in &layout.buildings {
                for l in &b.levels {
                    if ui.selectable_label(l.id == level, name(b, l)).clicked() && l.id != level {
                        pg.kind = PageKind::InstallationPlan(l.id);
                        // The rooms chosen belong to the level before.
                        pg.plan.rooms.clear();
                    }
                }
            }
        });
    });
    let rooms: Vec<&str> = openecraft_core::panel::buildings::rooms_on(layout, level).into_iter().map(|ri| layout.enclosures[ri].name.as_str()).collect();
    ui.horizontal_wrapped(|ui| {
        ui.label(tr("Rooms")).on_hover_text(tr("The page is centred on the rooms ticked; what does not fit is cut off at the edge. None ticked: the whole level."));
        for r in rooms {
            let mut on = pg.plan.rooms.iter().any(|x| x == r);
            if ui.checkbox(&mut on, r).changed() {
                pg.plan.rooms.retain(|x| x != r);
                if on {
                    pg.plan.rooms.push(r.to_string());
                }
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut pg.plan.tags, tr("Device tags"));
        ui.checkbox(&mut pg.plan.circuit_colors, tr("Circuit colours"));
        ui.checkbox(&mut pg.plan.connections, tr("Connections of the circuits"));
        ui.checkbox(&mut pg.plan.room_names, tr("Room identifiers"));
        ui.checkbox(&mut pg.plan.room_descriptions, tr("Room descriptions")).on_hover_text(tr("The descriptions of the location identifiers of the rooms (structure management or the properties of the room)"));
    });
    ui.horizontal(|ui| {
        ui.checkbox(&mut pg.plan.legend, tr("Legend"));
        ui.add_enabled_ui(pg.plan.legend, |ui| {
            egui::ComboBox::from_id_salt("pllegend").selected_text(tr(pg.plan.legend_at.title())).show_ui(ui, |ui| {
                for at in openecraft_core::model::LegendAt::ALL {
                    ui.selectable_value(&mut pg.plan.legend_at, at, tr(at.title()));
                }
            });
        });
    });
    ui.horizontal_wrapped(|ui| {
        ui.label(tr("Font sizes"));
        for (label, v) in [(tr("Device tags"), &mut pg.plan.tag_size), (tr("Rooms"), &mut pg.plan.room_size), (tr("Legend"), &mut pg.plan.legend_size)] {
            ui.label(label);
            ui.add(egui::DragValue::new(v).range(2.0..=72.0).clamp_existing_to_range(false).speed(0.1).max_decimals(1).suffix(" pt"));
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.label(tr("Symbol sizes"));
        for (label, v) in [(tr("Devices"), &mut pg.plan.symbol_scale), (tr("Cabinets"), &mut pg.plan.cabinet_scale)] {
            ui.label(label);
            ui.add(egui::DragValue::new(v).range(10.0..=1000.0).clamp_existing_to_range(false).speed(1.0).max_decimals(0).suffix(" %"));
        }
    });
    // A tag of the level as the example of the choice.
    let example = openecraft_core::panel::buildings::rooms_on(layout, level)
        .into_iter()
        .flat_map(|ri| layout.enclosures[ri].items.iter())
        .map(|it| it.tag.as_str())
        .find(|t| openecraft_core::structure::Dt::parse(t).tag().starts_with('='))
        .unwrap_or("=UV1+W2-X1")
        .to_string();
    ui.add_enabled_ui(pg.plan.tags, |ui| {
        ui.horizontal(|ui| {
            use openecraft_core::model::TagParts;
            ui.label(tr("Tags shown as"));
            let preset = TagParts::PRESETS.iter().find(|(_, t)| *t == pg.plan.tag_parts).map(|(n, _)| tr(n).to_string());
            let shown = format!("{}  ({})", preset.unwrap_or_else(|| tr("Custom").to_string()), pg.plan.tag_parts.apply(&example));
            egui::ComboBox::from_id_salt("pltags").selected_text(shown).show_ui(ui, |ui| {
                for (name, t) in TagParts::PRESETS {
                    ui.selectable_value(&mut pg.plan.tag_parts, t, format!("{}  ({})", tr(name), t.apply(&example)));
                }
            });
        });
        ui.collapsing(tr("Custom"), |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("Parts of the device tags"));
                for asp in openecraft_core::structure::Aspect::ALL {
                    ui.checkbox(pg.plan.tag_parts.get_mut(asp), format!("{} {}", asp.prefix(), asp.title()));
                }
            });
        });
    });
}

/// Whether `a` and `b` hold the same value, a number that is not a number too (`==` never finds such a value equal
/// to itself, its JSON is `null` for both).
fn same_value<T: PartialEq + serde::Serialize>(a: &T, b: &T) -> bool {
    a == b || serde_json::to_value(a).ok() == serde_json::to_value(b).ok()
}

/// Refuses an edit that stays open on a project whose fields beside the pages hold a value that is not equal to
/// itself (a number that is not a number an import left): the commit after it would find that field changed and the
/// edit would stay in the project without a step. A step is refused by its ops alone.
fn fits(session: &Session) -> Result<(), String> {
    match openecraft_core::engine::op::changed_beside_objects(&session.prj, &session.prj).first() {
        Some(c) => Err(openecraft_core::engine::EngineError::Stale(c.field().to_string()).to_string()),
        None => Ok(()),
    }
}

/// Adds the part `number` chosen in the part selection to the device `tag` as the step `assign_part` of the command
/// line; a device no longer in the project is refused.
pub fn assign_part(session: &mut Session, db: &openecraft_core::parts::PartsDb, tag: &str, number: &str) -> Result<(), String> {
    if !session.prj.all_tags().iter().any(|t| t == tag) {
        return Err(tr_fmt!("No device {}", tag));
    }
    edit_copy(session, "assign_part", |prj| {
        parts::add_to_device(prj, db, tag, number, 1);
        Ok(())
    })
}

/// The project info (name to revision, the cover logo's place, the values of the free properties) as the controls
/// leave it `after`, as an edit that stays open while the user types or drags; the editor commits it when its main
/// window sees no gesture.
pub fn open_info(session: &mut Session, after: ProjectInfo) -> Result<(), String> {
    if same_value(&session.prj.info, &after) {
        return Ok(());
    }
    fits(session)?;
    // Made from the project's own field: the op fits.
    let op = TypedOp::set_field(FieldValue::info(session.prj.info.clone()), FieldValue::info(after));
    session.apply_ops(vec![Op::Typed(op)]).map_err(|e| e.to_string())
}

/// The grid connection as the fields leave it `after` (site, reserve), as an edit that stays open like [`open_info`].
pub fn open_grid(session: &mut Session, after: Grid) -> Result<(), String> {
    if same_value(&session.prj.grid, &after) {
        return Ok(());
    }
    fits(session)?;
    let op = TypedOp::set_field(FieldValue::grid(session.prj.grid.clone()), FieldValue::grid(after));
    session.apply_ops(vec![Op::Typed(op)]).map_err(|e| e.to_string())
}

/// A click or a choice of the project properties, run by [`project_step`] as one undo step named by its command.
/// None runs a command of the sheets plugin (`set_cover_logo`, `set_default_title_block`): the window works with
/// that plugin switched off, as it did.
#[derive(Clone, Debug, PartialEq)]
pub enum ProjectStep {
    RemoveLogo,
    /// The logo on the cover page above the project name (none) or at a place of its own (the place it has there
    /// now).
    CoverLogo(Option<CoverLogo>),
    /// The title block of the pages that choose none (the standard one by its name).
    TitleBlock(String),
    /// A country or grid operator chosen: the grid connection as the choice leaves it.
    Grid(Box<Grid>),
    Property(PropertyAction),
}

/// Runs the click `step` as one undo step, an edit still open committed first. A step that is refused gives the
/// reason and changes nothing.
pub fn project_step(session: &mut Session, step: ProjectStep) -> Result<(), String> {
    match step {
        ProjectStep::RemoveLogo => edit_copy(session, "remove_project_logo", |prj| {
            prj.info.logo = None;
            Ok(())
        }),
        ProjectStep::CoverLogo(place) => edit_copy(session, "place_cover_logo", |prj| {
            prj.info.cover_logo = place;
            Ok(())
        }),
        ProjectStep::TitleBlock(name) => edit_copy(session, "choose_default_title_block", |prj| openecraft_core::forms::set_default_title_block(prj, &name)),
        ProjectStep::Grid(grid) => edit_copy(session, "set_grid_connection", |prj| {
            prj.grid = *grid;
            Ok(())
        }),
        ProjectStep::Property(action) => {
            let command = match action {
                PropertyAction::Add => "add_project_property",
                PropertyAction::Remove(_) => "remove_project_property",
                PropertyAction::Rename(..) => "rename_project_property",
            };
            edit_copy(session, command, |prj| action.apply(&mut prj.info.properties))
        }
    }
}

/// A page as the page properties drew it: its row and its id. Old files repeat page ids, so an edit is refused
/// where the page of the row has another id, never made on another page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageAt {
    pub index: usize,
    pub id: u64,
}

impl PageAt {
    pub fn of(prj: &Project, index: usize) -> PageAt {
        PageAt { index, id: prj.pages[index].id }
    }

    /// The row of the page in `prj`: refused when it holds another page.
    pub fn find(self, prj: &Project) -> Result<usize, String> {
        prj.pages.get(self.index).filter(|p| p.id == self.id).map(|_| self.index).ok_or_else(|| tr_fmt!("No page with id {}", self.id))
    }
}

/// The fields of a page the page properties edit by typing and dragging, and those the options of report, model
/// view and installation plan pages change.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct PageFields {
    pub name: String,
    pub description: String,
    pub kind: PageKind,
    pub title_block: String,
    pub frame: String,
    pub scale: f32,
    pub generated: bool,
    pub plan: PlanView,
    pub model: ModelView,
    pub report: Option<ReportPart>,
}

impl PageFields {
    pub fn of(pg: &Page) -> PageFields {
        PageFields {
            name: pg.name.clone(),
            description: pg.description.clone(),
            kind: pg.kind,
            title_block: pg.title_block.clone(),
            frame: pg.frame.clone(),
            scale: pg.scale,
            generated: pg.generated,
            plan: pg.plan.clone(),
            model: pg.model.clone(),
            report: pg.report.clone(),
        }
    }

    /// A page to draw the controls on: these fields, and the structure, page aspects and lock of `pg` they show;
    /// nothing of its contents.
    pub fn page(&self, pg: &Page) -> Page {
        Page {
            id: pg.id,
            name: self.name.clone(),
            description: self.description.clone(),
            kind: self.kind,
            title_block: self.title_block.clone(),
            frame: self.frame.clone(),
            scale: self.scale,
            generated: self.generated,
            plan: self.plan.clone(),
            model: self.model.clone(),
            report: self.report.clone(),
            assignment: pg.assignment.clone(),
            function: pg.function.clone(),
            installation: pg.installation.clone(),
            location: pg.location.clone(),
            other: pg.other.clone(),
            product: pg.product.clone(),
            designation: pg.designation.clone(),
            locked: pg.locked,
            ..Page::default()
        }
    }

    /// Equal, a number that is not a number too.
    pub fn same(&self, other: &PageFields) -> bool {
        same_value(self, other)
    }

    /// Writes into `pg` the fields that differ between `before` and `self`: a field the user did not touch stays as
    /// the page has it.
    fn put_changed(&self, before: &PageFields, pg: &mut Page) {
        macro_rules! put {
            ($($f:ident),*) => {$(if !same_value(&self.$f, &before.$f) {
                pg.$f = self.$f.clone();
            })*};
        }
        put!(name, description, kind, title_block, frame, scale, generated, plan, model, report);
    }
}

/// The fields of the page as the controls leave them `after` (drawn from `before`), as an edit that stays open
/// while the user types or drags; the editor commits it when its main window sees no gesture.
pub fn open_page(session: &mut Session, page: PageAt, before: &PageFields, after: &PageFields) -> Result<(), String> {
    if after.same(before) {
        return Ok(());
    }
    let pi = page.find(&session.prj)?;
    fits(session)?;
    let was = session.prj.pages[pi].clone();
    let mut now = was.clone();
    after.put_changed(before, &mut now);
    let ops = if session.prj.pages.iter().filter(|p| p.id == page.id).count() > 1 {
        // Old files repeat page ids: an op by id would land on the first page that holds it, so the project is
        // compared, which sets the pages whole where ids repeat.
        let mut next = Project::clone(&session.prj);
        next.pages[pi] = now;
        openecraft_core::engine::diff(&session.prj, &next)
    } else {
        // The ops of the page alone, found on projects of that page: the project is not copied.
        let one = |pg: Page| Project { pages: vec![pg], ..Project::default() };
        openecraft_core::engine::ctx::page_set_ops(&one(was), &one(now), &[page.id]).ok_or_else(|| tr_fmt!("No page with id {}", page.id))?
    };
    if ops.is_empty() {
        return Ok(());
    }
    session.apply_ops(ops.into_iter().map(Op::Typed).collect()).map_err(|e| e.to_string())
}

/// A click or a choice of the page properties, run by [`page_step`] as one undo step named by its command. The
/// command `set_page` addresses the page by its name, which old files repeat: these steps address it by its row and
/// id.
#[derive(Clone, Debug)]
pub enum PageStep {
    Kind(PageKind),
    /// The title block of the page (empty: the project default).
    TitleBlock(String),
    /// The plot frame of the page (empty: the project default).
    Frame(String),
    /// A scale picked from the list.
    Scale(f32),
    /// The grid size the page keeps (`Page::grid`; 0: none of its own).
    Grid(f32),
    /// Generated by the configurator or kept (off).
    Generated(bool),
    /// The structure of the page; with true the devices of the page move into it.
    Structure(Dt, bool),
    /// The code of a page aspect (checked first; empty: none).
    Aspect(&'static PageAspectKind, String),
    /// What the report page options ask for beyond the page, with the page's report part as the options left it
    /// (`after`, drawn from `before`): both are one step.
    Report { action: ReportAction, before: Box<Option<ReportPart>>, after: Box<Option<ReportPart>> },
}

/// Runs the click `step` on `page` as one undo step, an edit still open committed first (a report action takes it
/// into its step). A page that is gone or
/// another one at its row, a code that is not valid and a report action that fails are refused and change nothing.
pub fn page_step(session: &mut Session, page: PageAt, step: PageStep) -> Result<(), String> {
    let set = |session: &mut Session, command: &str, f: &dyn Fn(&mut Page)| {
        edit_copy(session, command, |prj| {
            let pi = page.find(prj)?;
            f(&mut prj.pages[pi]);
            Ok(())
        })
    };
    match step {
        // A page that becomes no drawing drops its grid size.
        PageStep::Kind(kind) => set(session, "set_page_type", &|pg| pg.set_kind(kind)),
        PageStep::TitleBlock(name) => set(session, "set_page_title_block", &|pg| pg.title_block.clone_from(&name)),
        PageStep::Frame(name) => set(session, "set_page_frame", &|pg| pg.frame.clone_from(&name)),
        PageStep::Scale(scale) => set(session, "set_page_scale", &|pg| pg.scale = scale),
        PageStep::Grid(grid) => set(session, "set_page_grid", &|pg| pg.grid = grid),
        PageStep::Generated(on) => set(session, "set_page_generated", &|pg| pg.generated = on),
        PageStep::Structure(dt, move_devices) => edit_copy(session, "set_page_structure", |prj| {
            let pi = page.find(prj)?;
            ops::set_page_structure(prj, pi, &dt, move_devices);
            Ok(())
        }),
        PageStep::Aspect(kind, code) => edit_copy(session, "set_page_aspect", |prj| {
            let pi = page.find(prj)?;
            let code = openecraft_core::structure::check_code(kind, &code)?;
            openecraft_core::structure::set_page_aspect(prj, pi, kind, &code);
            Ok(())
        }),
        PageStep::Report { action, before, after } => {
            let command = match action {
                ReportAction::Continue(_) => "continue_report_on_pages",
                ReportAction::Block { .. } => "set_report_block_pages",
                ReportAction::Groups(_) => "set_report_block_groups",
            };
            // The analysis is read while the copy of the project is written: it is put back whatever the step does.
            let an = std::mem::take(&mut session.analysis);
            let next = (|| {
                let mut next = Project::clone(&session.prj);
                let pi = page.find(&next)?;
                if !same_value(&before, &after) {
                    next.pages[pi].report = *after;
                }
                super::report_page_ui::follow_page(&mut next, &an, pi, action)?;
                next.follow_library_ids(&session.prj);
                Ok::<_, String>(next)
            })();
            session.analysis = an;
            let ops = openecraft_core::engine::diff(&session.prj, &next?);
            if ops.is_empty() {
                return Ok(());
            }
            // Not committed first: the page's report typed before (the groups) is part of this step, so one undo takes
            // back the page and its block together.
            session.edit_ops(openecraft_core::engine::Origin::Editor, command, ops.into_iter().map(Op::Typed).collect()).map_err(|e| e.to_string())
        }
    }
}
