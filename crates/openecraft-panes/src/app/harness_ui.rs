//! Harness window: harnesses with their wires, connectors (pin assignment), lengths
//! and bundle diameter; the 3D topology with protections, fixings and end treatment;
//! KBL, harness interface, wire processing list and 3D exports.

use openecraft_ui::icons::{self, Icon};
use openecraft_i18n::{tr, tr_fmt};
use super::edit_copy;
use crate::session::Session;
use openecraft_api::Plugins;
use openecraft_core::engine::{FieldValue, Op, TypedOp};
use openecraft_core::harness::topology::{self, Source, Topology};
use openecraft_core::harness::{self, FixingKind, Harness, ProtectionKind};
use openecraft_core::model::harness::End;
use openecraft_core::model::Project;
use openecraft_core::structure;
use egui::{Color32, RichText};
use serde_json::json;

#[derive(Default)]
pub struct HarnessUi {
    pub open: bool,
    /// Tag of the harness whose connectors are shown.
    pub sel: Option<String>,
    /// Projection of the topology preview: 0 front, 1 top, 2 side.
    pub view: usize,
}

/// What the pane asks of the app after drawing.
#[derive(Default)]
pub struct HarnessOut {
    /// Show the harness data report.
    pub report: bool,
    /// Harness whose nailboard is to be saved.
    pub nailboard: Option<String>,
    /// Exporter to run (name of the registry entry) and the harness it is for.
    pub export: Option<(&'static str, Option<String>)>,
    /// Reasons a click or an edit was refused.
    pub errors: Vec<String>,
}

/// A click of the pane: one undo step each. A harness is addressed by its row and id: a step refuses a row that
/// holds another harness now.
pub enum Step {
    /// A new harness in the structure given.
    Add(String),
    /// Deletes the harness (its wires are removed from it).
    Remove(usize, u64),
    /// Takes the connection (both ends as texts) out of the harness.
    Unassign(usize, u64, [String; 2]),
    /// Stores the derived topology in the harness.
    Store(usize, u64),
    /// Drops the stored topology.
    Clear(usize, u64),
    /// A new protection.
    AddProtection(usize, u64),
    /// Removes the protection of the index and the id.
    RemoveProtection(usize, u64, usize, String),
    /// A new fixing on the segment given.
    AddFixing(usize, u64, String),
    /// Removes the fixing of the index and the id.
    RemoveFixing(usize, u64, usize, String),
}

/// The harness a section draws: its row and id for the steps, and whether the commands of the plugin are there.
#[derive(Clone, Copy)]
pub struct At {
    pub row: usize,
    pub id: u64,
    pub commands: bool,
}

/// The commands the clicks of the pane run are there (the plugin of the harnesses is switched on).
pub fn commands_on(plugins: &Plugins) -> bool {
    ["store_harness_topology", "clear_harness_topology", "set_harness_protection", "set_harness_fixing"].iter().all(|c| plugins.command(c).is_some())
}

/// Why the clicks that run its commands are unavailable.
pub fn plugin_off() -> &'static str {
    tr("The plugin Harnesses is switched off")
}

/// Draws the pane. What is typed or dragged is an edit that stays open ([`open_harnesses`]), the clicks are steps
/// ([`harness_step`]); nothing is written while drawing.
#[allow(clippy::too_many_lines)]
pub fn harness_pane(session: &mut Session, plugins: &Plugins, st: &mut HarnessUi, ui: &mut egui::Ui) -> HarnessOut {
    let mut out = HarnessOut::default();
    let mut steps = Vec::new();
    let mut report = false;
    let mut export: Option<(&'static str, Option<String>)> = None;
    let mut nailboard: Option<String> = None;
    let commands = commands_on(plugins);
    let structure = structure::page_structure(&session.prj.pages[session.page]);
    let mut after = session.prj.harnesses.clone();
    ui.scope(|ui| {
        openecraft_ui::ui_kit::toolbar(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if icons::text_button(ui, Icon::Plus, tr("New harness")).on_hover_text(tr("In the structure of the current page")).clicked() {
                    steps.push(Step::Add(structure.clone()));
                }
                report = icons::text_button(ui, Icon::Report, tr("Harness data")).on_hover_text(tr("Report with all harness wires")).clicked();
                let any = !session.prj.harnesses.is_empty();
                if ui.add_enabled_ui(any, |ui| icons::text_button(ui, Icon::Download, tr("All as KBL (ZIP)…"))).inner.on_hover_text(tr("One KBL file (VDA 4964) per harness")).clicked() {
                    export = Some(("kbl_zip", None));
                }
                if ui.add_enabled_ui(any, |ui| icons::text_button(ui, Icon::Download, tr("Wire processing list (CSV)…"))).inner.on_hover_text(tr("All harness wires in processing order for cutting, stripping and crimping machines")).clicked() {
                    export = Some(("harness_processing", None));
                }
                ui.weak(tr("Assign connections: select the wires between two devices in the schematic › Assign to harness."));
            });
        });
        let an = &session.analysis;
        // Wires, connectors and bundle diameter per harness.
        let stats: Vec<(usize, usize, f32)> = session
            .prj
            .harnesses
            .iter()
            .map(|h| {
                let ws = harness::wires(&session.prj, an, &h.tag);
                (ws.len(), harness::connectors(&ws).len(), harness::bundle_diameter(&ws))
            })
            .collect();
        egui::ScrollArea::vertical().id_salt("harness_pane").auto_shrink([false, false]).show(ui, |ui| {
            openecraft_ui::ui_kit::card(ui, |ui| {
                egui::ScrollArea::horizontal().id_salt("harnesses_scroll").auto_shrink([false, true]).show(ui, |ui| {
                    egui::Grid::new("harnesses").striped(true).num_columns(8).spacing([8.0, 4.0]).show(ui, |ui| {
                        for h in [tr("Harness"), tr("Description"), tr("Field length"), tr("Part"), tr("Wires"), tr("Connectors"), tr("Bundle Ø"), ""] {
                            ui.label(RichText::new(h).strong());
                        }
                        ui.end_row();
                        for (i, h) in after.iter_mut().enumerate() {
                            let sel = st.sel.as_deref() == Some(session.prj.harnesses[i].tag.as_str());
                            let tag_edit = ui
                                .horizontal(|ui| {
                                    if ui.selectable_label(sel, "▶").on_hover_text(tr("Show connectors")).clicked() {
                                        st.sel = Some(session.prj.harnesses[i].tag.clone());
                                    }
                                    ui.add_sized([100.0, ui.spacing().interact_size.y], egui::TextEdit::singleline(&mut h.tag).font(egui::TextStyle::Monospace))
                                })
                                .inner;
                            if tag_edit.lost_focus() {
                                trim_tag(h);
                            }
                            ui.add_sized([180.0, ui.spacing().interact_size.y], egui::TextEdit::singleline(&mut h.description));
                            ui.add(egui::DragValue::new(&mut h.length).speed(0.1).range(0.0..=1000.0).clamp_existing_to_range(false).suffix(" m"))
                                .on_hover_text(tr("Length of wires that are not routed in the panel layout"));
                            ui.add_sized([110.0, ui.spacing().interact_size.y], egui::TextEdit::singleline(&mut h.part).hint_text(tr("part number")));
                            let (n, c, dia) = stats[i];
                            ui.label(n.to_string());
                            ui.label(c.to_string());
                            ui.label(format!("{dia:.1} mm"));
                            if icons::button(ui, Icon::Delete, tr("Delete harness (its wires are removed from it)")).clicked() {
                                steps.push(Step::Remove(i, h.id));
                            }
                            ui.end_row();
                        }
                    });
                });
                if session.prj.harnesses.is_empty() {
                    ui.weak(tr("No harnesses defined."));
                }
            });
            // Connectors of the selected harness
            if let Some(tag) = st.sel.clone().filter(|t| session.prj.harnesses.iter().any(|h| &h.tag == t)) {
                ui.add_space(6.0);
                let ws = harness::wires(&session.prj, an, &tag);
                let total: f32 = ws.iter().map(|w| w.length).sum();
                openecraft_ui::ui_kit::card(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        openecraft_ui::ui_kit::card_header(ui, &tr_fmt!("{}: {} wires, {} m wire in total", tag, ws.len(), format!("{:.2}", total / 1000.0)));
                        if ui.add_enabled_ui(!ws.is_empty(), |ui| icons::text_button(ui, Icon::Dimension, tr("Nailboard (SVG)…"))).inner.on_hover_text(tr("Formboard drawing of the harness to scale with branch lengths and the pin tables of the connectors")).clicked() {
                            nailboard = Some(tag.clone());
                        }
                        for (name, label, hover) in [
                            ("kbl", tr("KBL (XML)…"), tr("KBL (VDA 4964) for harness manufacturing: parts, connectors, wires, connections and the 3D topology")),
                            ("harness_json", tr("Harness interface (JSON)…"), tr("Complete harness data for machines and tools")),
                            ("harness_gltf", tr("3D (glTF)…"), tr("The bundle with protections, fixings and connectors in 3D")),
                        ] {
                            if icons::text_button(ui, Icon::Download, label).on_hover_text(hover).clicked() {
                                export = Some((name, Some(tag.clone())));
                            }
                        }
                    });
                    if ws.iter().any(|w| w.length <= 0.0) {
                        ui.colored_label(crate::style::lock(), tr("Some wires have no length: place their devices in the panel layout or set the field length."));
                    }
                    let hi = session.prj.harnesses.iter().position(|h| h.tag == tag).unwrap_or(0);
                    let at = At { row: hi, id: session.prj.harnesses[hi].id, commands };
                    let stale = harness::stale(&session.prj, an);
                    ui.collapsing(tr_fmt!("Connections ({})", session.prj.harnesses[hi].connections.len()), |ui| {
                        egui::ScrollArea::vertical().id_salt("hlist").max_height(180.0).show(ui, |ui| {
                            for k in session.prj.harnesses[hi].connections.iter().map(harness::texts) {
                                ui.horizontal(|ui| {
                                    ui.monospace(format!("{} – {}", k[0], k[1]));
                                    if stale.iter().any(|(t, c)| *t == tag && *c == k) {
                                        ui.colored_label(crate::style::lock(), tr("not in the schematic"));
                                    }
                                    if icons::button(ui, Icon::Delete, tr("Remove from the harness")).clicked() {
                                        steps.push(Step::Unassign(hi, at.id, k.clone()));
                                    }
                                });
                            }
                        });
                    });
                    let t = topology::build(&session.prj, an, &session.prj.harnesses[hi], &ws);
                    let problems = topology::problems(&session.prj, an, &session.prj.harnesses[hi]).len();
                    let devices: Vec<String> = harness::connectors(&ws).into_iter().map(|c| c.device).collect();
                    let h = &mut after[hi];
                    ui.collapsing(tr("3D topology"), |ui| topology_section(ui, &mut st.view, h, &t, problems, at, &mut steps));
                    ui.collapsing(tr_fmt!("Protections and fixings ({})", h.protections.len() + h.fixings.len()), |ui| protections_section(ui, h, &t, at, &mut steps));
                    ui.collapsing(tr("End treatment of the connectors"), |ui| ends_section(ui, h, &devices));
                    openecraft_ui::ui_kit::hairline(ui);
                    ui.horizontal_wrapped(|ui| {
                        for c in harness::connectors(&ws) {
                            ui.group(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(RichText::new(&c.device).monospace().strong());
                                    egui::Grid::new(("hpins", &c.device)).striped(true).show(ui, |ui| {
                                        for (pin, number, other) in &c.pins {
                                            ui.monospace(if pin.is_empty() { "–" } else { pin });
                                            ui.monospace(number);
                                            ui.label(format!("– {other}"));
                                            ui.end_row();
                                        }
                                    });
                                });
                            });
                        }
                    });
                });
            }
        });
    });
    if let Err(error) = edit_harnesses(session, st, after) {
        out.errors.push(error);
    }
    for step in steps {
        match harness_step(session, plugins, step) {
            Ok(Some(tag)) => st.sel = Some(tag),
            Ok(None) => {}
            Err(error) => out.errors.push(error),
        }
    }
    out.report = report;
    out.nailboard = nailboard;
    out.export = export;
    out
}

/// Takes the blanks from around the tag of `h`: the commands find a harness by its trimmed tag. The pane does it when the
/// tag field loses focus, not while the tag is typed (a blank inside a tag is typed one character at a time).
pub fn trim_tag(h: &mut Harness) {
    if h.tag != h.tag.trim() {
        let tag = h.tag.trim().to_string();
        *h = Harness { tag, ..std::mem::take(h) };
    }
}

/// The harnesses `after` instead of the project's ([`open_harnesses`]); the selection follows a harness whose tag was
/// typed. When the edit is refused the selection stays.
pub fn edit_harnesses(session: &mut Session, st: &mut HarnessUi, after: Vec<Harness>) -> Result<(), String> {
    let renamed: Vec<(String, String)> = session.prj.harnesses.iter().zip(&after).filter(|(old, now)| old.tag != now.tag).map(|(old, now)| (old.tag.clone(), now.tag.clone())).collect();
    open_harnesses(session, after)?;
    for (old, new) in renamed {
        if st.sel.as_deref() == Some(old.as_str()) {
            st.sel = Some(new);
        }
    }
    Ok(())
}

/// The harnesses `after` (the project's in the same order, edited) instead of the project's, as an edit that stays
/// open while the user types or drags: one undo step at the commit after the gesture.
pub fn open_harnesses(session: &mut Session, after: Vec<Harness>) -> Result<(), String> {
    if Harness::same_list(&after, &session.prj.harnesses) {
        return Ok(());
    }
    // Made from the project's own field: the op fits.
    let op = TypedOp::set_field(FieldValue::harnesses(session.prj.harnesses.clone()), FieldValue::harnesses(after));
    session.apply_ops(vec![Op::Typed(op)]).map_err(|e| e.to_string())
}

/// Whether the command of the plugin removes exactly the entry at `index` of `ids`: it removes every entry of the id
/// it is given, after trimming it (an id of an old file may be empty, repeated or have blanks around it).
pub fn by_command(ids: &[&str], index: usize) -> bool {
    ids.get(index).is_some_and(|id| !id.is_empty() && *id == id.trim() && ids.iter().filter(|x| *x == id).count() == 1)
}

/// The harness of the row, unless another one is there now.
fn at_ref(prj: &Project, row: usize, id: u64) -> Result<&Harness, String> {
    prj.harnesses.get(row).filter(|h| h.id == id).ok_or_else(|| tr("Unknown harness").to_string())
}

/// The harness of the row, unless another one is there now.
fn at_mut(prj: &mut Project, row: usize, id: u64) -> Result<&mut Harness, String> {
    prj.harnesses.get_mut(row).filter(|h| h.id == id).ok_or_else(|| tr("Unknown harness").to_string())
}

/// The tag the commands of the plugin name the harness of the row by; refused when they would reach another one (they
/// find the first harness of the trimmed tag).
fn command_tag(prj: &Project, row: usize, id: u64) -> Result<String, String> {
    let h = at_ref(prj, row, id)?;
    if h.tag != h.tag.trim() {
        return Err(tr_fmt!("Harness {} has blanks around its tag: remove them", h.tag));
    }
    if prj.harnesses.iter().filter(|x| x.tag == h.tag).count() != 1 {
        return Err(tr_fmt!("Harness {} cannot be told from another one by its tag: rename it", h.tag));
    }
    Ok(h.tag.clone())
}

/// Runs the click `step` as one undo step (an edit still open, a name typed, is committed first). Storing and dropping
/// the topology and adding a protection or a fixing run the commands of the harness plugin; with the plugin switched
/// off they give [`plugin_off`] and change nothing (the pane disables them); so does removing a protection or a fixing
/// ([`by_command`]). The rest has no command that acts on a row (the commands find a harness by its tag, a protection by
/// its id) and is a step of the pane. Gives the tag of the harness a step added.
pub fn harness_step(session: &mut Session, plugins: &Plugins, step: Step) -> Result<Option<String>, String> {
    // Removing an entry runs a command only where the command does the same (`by_command`).
    let command_step = match &step {
        Step::Store(..) | Step::Clear(..) | Step::AddProtection(..) | Step::AddFixing(..) => true,
        Step::RemoveProtection(row, id, index, _) => at_ref(&session.prj, *row, *id).is_ok_and(|h| by_command(&h.protections.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), *index)),
        Step::RemoveFixing(row, id, index, _) => at_ref(&session.prj, *row, *id).is_ok_and(|h| by_command(&h.fixings.iter().map(|f| f.id.as_str()).collect::<Vec<_>>(), *index)),
        _ => false,
    };
    if command_step && !commands_on(plugins) {
        return Err(plugin_off().to_string());
    }
    let command = |session: &mut Session, name: &str, row: usize, id: u64, extra: serde_json::Value| {
        let tag = command_tag(&session.prj, row, id)?;
        let mut args = json!({ "harness": tag });
        if let (Some(args), Some(extra)) = (args.as_object_mut(), extra.as_object()) {
            args.extend(extra.clone());
        }
        super::plugins_ui::run_named(session, plugins, name, args).map(|_| None)
    };
    match step {
        Step::Add(structure) => {
            let mut added = None;
            edit_copy(session, "add_harness", |prj| {
                let tag = prj.next_tag(&structure, "WH");
                let id = prj.new_id();
                prj.harnesses.push(Harness { id, tag: tag.clone(), ..Default::default() });
                added = Some(tag);
                Ok(())
            })?;
            Ok(added)
        }
        Step::Remove(row, id) => edit_copy(session, "remove_harness", |prj| {
            at_mut(prj, row, id)?;
            prj.harnesses.remove(row);
            Ok(())
        })
        .map(|()| None),
        Step::Unassign(row, id, connection) => edit_copy(session, "unassign_harness_connection", |prj| {
            let h = at_mut(prj, row, id)?;
            let before = h.connections.len();
            h.connections.retain(|c| harness::texts(c) != connection);
            if h.connections.len() == before {
                return Err(tr("Unknown connection").to_string());
            }
            Ok(())
        })
        .map(|()| None),
        Step::Store(row, id) => command(session, "store_harness_topology", row, id, json!({})),
        Step::Clear(row, id) => command(session, "clear_harness_topology", row, id, json!({})),
        Step::AddProtection(row, id) => {
            let new = session.prj.harnesses.get(row).map_or_else(String::new, |h| next_id("P", &h.protections.iter().map(|p| p.id.as_str()).collect::<Vec<_>>()));
            command(session, "set_harness_protection", row, id, json!({ "id": new }))
        }
        Step::AddFixing(row, id, segment) => {
            let new = session.prj.harnesses.get(row).map_or_else(String::new, |h| next_id("F", &h.fixings.iter().map(|f| f.id.as_str()).collect::<Vec<_>>()));
            command(session, "set_harness_fixing", row, id, json!({ "id": new, "segment": segment }))
        }
        Step::RemoveProtection(row, id, index, protection) => {
            let ids: Vec<&str> = at_ref(&session.prj, row, id)?.protections.iter().map(|p| p.id.as_str()).collect();
            if ids.get(index) != Some(&protection.as_str()) {
                return Err(tr_fmt!("No protection {}", protection));
            }
            if by_command(&ids, index) {
                return command(session, "set_harness_protection", row, id, json!({ "id": protection, "remove": true }));
            }
            edit_copy(session, "remove_harness_protection", |prj| {
                at_mut(prj, row, id)?.protections.remove(index);
                Ok(())
            })
            .map(|()| None)
        }
        Step::RemoveFixing(row, id, index, fixing) => {
            let ids: Vec<&str> = at_ref(&session.prj, row, id)?.fixings.iter().map(|f| f.id.as_str()).collect();
            if ids.get(index) != Some(&fixing.as_str()) {
                return Err(tr_fmt!("No fixing {}", fixing));
            }
            if by_command(&ids, index) {
                return command(session, "set_harness_fixing", row, id, json!({ "id": fixing, "remove": true }));
            }
            edit_copy(session, "remove_harness_fixing", |prj| {
                at_mut(prj, row, id)?.fixings.remove(index);
                Ok(())
            })
            .map(|()| None)
        }
    }
}

pub fn source_text(s: Source) -> &'static str {
    match s {
        Source::Stored => tr("Stored and edited in the harness"),
        Source::Layout => tr("Derived from the routes of the panel layout"),
        Source::Generated => tr("Generated around a common node (no connector in the panel layout)"),
    }
}

pub fn topology_section(ui: &mut egui::Ui, view: &mut usize, h: &mut Harness, t: &Topology, problems: usize, at: At, steps: &mut Vec<Step>) {
    ui.horizontal_wrapped(|ui| {
        ui.label(source_text(t.source));
        ui.label(tr_fmt!("{} nodes, {} segments, {} m bundle", t.nodes.len(), t.segments.len(), format!("{:.2}", t.length() / 1000.0)));
        if t.source == Source::Stored {
            if ui.add_enabled_ui(at.commands, |ui| icons::text_button(ui, Icon::Rotate, tr("Derive again"))).inner.on_hover_text(tr("Drops the stored topology")).on_disabled_hover_text(plugin_off()).clicked() {
                steps.push(Step::Clear(at.row, at.id));
            }
        } else if ui.add_enabled_ui(at.commands, |ui| icons::text_button(ui, Icon::Markup, tr("Store for editing"))).inner.on_hover_text(tr("Stores the derived topology in the harness, so nodes and segments can be edited")).on_disabled_hover_text(plugin_off()).clicked() {
            steps.push(Step::Store(at.row, at.id));
        }
        if problems > 0 {
            ui.colored_label(crate::style::lock(), tr_fmt!("{} problems: see the check results", problems));
        }
    });
    openecraft_ui::ui_kit::segmented_tabs(ui, "htopo_view", &[(0, tr("Front")), (1, tr("Top")), (2, tr("Side"))], view);
    preview(ui, *view, t);
    let editable = t.source == Source::Stored;
    egui::ScrollArea::vertical().id_salt("htopo").max_height(200.0).show(ui, |ui| {
        egui::Grid::new("hnodes").striped(true).num_columns(6).show(ui, |ui| {
            for head in [tr("Node"), "x", "y", "z", tr("Bend radius"), tr("Connectors")] {
                ui.label(RichText::new(head).strong());
            }
            ui.end_row();
            for (i, n) in t.nodes.iter().enumerate() {
                ui.monospace(&n.id);
                match h.nodes.get_mut(i).filter(|s| editable && s.id == n.id) {
                    Some(s) => {
                        for p in &mut s.pos {
                            ui.add(egui::DragValue::new(p).speed(1.0).suffix(" mm"));
                        }
                        ui.add(egui::DragValue::new(&mut s.bend_radius).speed(1.0).range(0.0..=10_000.0).clamp_existing_to_range(false).suffix(" mm"));
                    }
                    None => {
                        for p in n.pos {
                            ui.label(format!("{p:.0}"));
                        }
                        ui.label(if n.bend_radius > 0.0 { format!("{:.0} mm", n.bend_radius) } else { "–".into() });
                    }
                }
                ui.label(n.connectors.join(", "));
                ui.end_row();
            }
        });
        ui.separator();
        egui::Grid::new("hsegments").striped(true).num_columns(6).show(ui, |ui| {
            for head in [tr("Segment"), tr("Nodes"), tr("Formboard length"), tr("Centre curve"), tr("Bundle Ø"), tr("Wires")] {
                ui.label(RichText::new(head).strong());
            }
            ui.end_row();
            for (i, s) in t.segments.iter().enumerate() {
                ui.monospace(&s.id);
                ui.label(format!("{} – {}", t.nodes[s.start].id, t.nodes[s.end].id));
                match h.segments.get_mut(i).filter(|x| editable && x.id == s.id) {
                    Some(x) => {
                        ui.add(egui::DragValue::new(&mut x.length).speed(1.0).range(0.0..=1e6).clamp_existing_to_range(false).suffix(" mm")).on_hover_text(tr("0: the length of the centre curve"));
                    }
                    None => {
                        ui.label(format!("{:.0} mm", s.length));
                    }
                }
                ui.label(format!("{:.0} mm", s.physical));
                ui.label(format!("{:.1} mm", s.diameter));
                ui.label(s.wires.len().to_string());
                ui.end_row();
            }
        });
    });
}

/// The topology projected onto a plane, scaled to fit.
pub fn preview(ui: &mut egui::Ui, view: usize, t: &Topology) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width().min(560.0), 220.0), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 2.0, ui.visuals().extreme_bg_color);
    let project = |q: [f32; 3]| -> (f32, f32) {
        match view {
            1 => (q[0], -q[2]),
            2 => (q[2], q[1]),
            _ => (q[0], q[1]),
        }
    };
    let all: Vec<(f32, f32)> = t.segments.iter().flat_map(|s| s.points.iter().map(|q| project(*q))).chain(t.nodes.iter().map(|n| project(n.pos))).collect();
    if all.is_empty() {
        return;
    }
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for (x, y) in &all {
        x0 = x0.min(*x);
        y0 = y0.min(*y);
        x1 = x1.max(*x);
        y1 = y1.max(*y);
    }
    let inner = rect.shrink(16.0);
    let scale = (inner.width() / (x1 - x0).max(1.0)).min(inner.height() / (y1 - y0).max(1.0));
    let at = |q: [f32; 3]| {
        let (x, y) = project(q);
        egui::pos2(inner.center().x + (x - (x0 + x1) / 2.0) * scale, inner.center().y + (y - (y0 + y1) / 2.0) * scale)
    };
    let ink = ui.visuals().text_color();
    for s in &t.segments {
        let pts: Vec<egui::Pos2> = s.points.iter().map(|q| at(*q)).collect();
        painter.add(egui::Shape::line(pts, egui::Stroke::new((s.diameter * scale).clamp(1.5, 8.0), ink)));
    }
    for n in &t.nodes {
        let p = at(n.pos);
        if n.connectors.is_empty() {
            painter.circle_filled(p, 3.0, ink);
        } else {
            painter.rect_filled(egui::Rect::from_center_size(p, egui::vec2(8.0, 8.0)), 1.0, Color32::from_rgb(200, 150, 40));
            painter.text(p + egui::vec2(6.0, -6.0), egui::Align2::LEFT_BOTTOM, n.connectors.join(", "), egui::FontId::monospace(10.0), ink);
        }
    }
}

pub fn segment_combo(ui: &mut egui::Ui, id_source: (&str, usize), value: &mut String, t: &Topology, all: bool) {
    let shown = if value.is_empty() { tr("All segments").to_string() } else { value.clone() };
    egui::ComboBox::from_id_salt(id_source).selected_text(shown).show_ui(ui, |ui| {
        if all {
            ui.selectable_value(value, String::new(), tr("All segments"));
        }
        for s in &t.segments {
            ui.selectable_value(value, s.id.clone(), &s.id);
        }
    });
}

pub fn next_id(prefix: &str, taken: &[&str]) -> String {
    (1..).map(|i| format!("{prefix}{i}")).find(|id| !taken.contains(&id.as_str())).unwrap_or_default()
}

pub fn protections_section(ui: &mut egui::Ui, h: &mut Harness, t: &Topology, at: At, steps: &mut Vec<Step>) {
    if t.source != Source::Stored && (!h.protections.is_empty() || !h.fixings.is_empty()) {
        ui.weak(tr("Segment ids of a derived topology may change: store the topology before placing parts on single segments."));
    }
    let protection_ids: Vec<String> = h.protections.iter().map(|p| p.id.clone()).collect();
    let protection_ids: Vec<&str> = protection_ids.iter().map(String::as_str).collect();
    egui::Grid::new("hprot").striped(true).num_columns(6).show(ui, |ui| {
        for (i, p) in h.protections.iter_mut().enumerate() {
            ui.monospace(&p.id);
            egui::ComboBox::from_id_salt(("hpk", i)).selected_text(p.kind.title()).show_ui(ui, |ui| {
                for k in ProtectionKind::ALL {
                    ui.selectable_value(&mut p.kind, k, k.title());
                }
            });
            ui.add_sized([110.0, ui.spacing().interact_size.y], egui::TextEdit::singleline(&mut p.part).hint_text(tr("part number")));
            segment_combo(ui, ("hps", i), &mut p.segment, t, true);
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut p.start).speed(0.01).range(0.0..=1.0).clamp_existing_to_range(false));
                ui.label("…");
                ui.add(egui::DragValue::new(&mut p.end).speed(0.01).range(0.0..=1.0).clamp_existing_to_range(false));
            });
            let command = by_command(&protection_ids, i);
            if ui.add_enabled_ui(at.commands || !command, |ui| icons::button(ui, Icon::Delete, tr("Remove"))).inner.on_disabled_hover_text(plugin_off()).clicked() {
                steps.push(Step::RemoveProtection(at.row, at.id, i, p.id.clone()));
            }
            ui.end_row();
        }
    });
    let fixing_ids: Vec<String> = h.fixings.iter().map(|f| f.id.clone()).collect();
    let fixing_ids: Vec<&str> = fixing_ids.iter().map(String::as_str).collect();
    egui::Grid::new("hfix").striped(true).num_columns(6).show(ui, |ui| {
        for (i, f) in h.fixings.iter_mut().enumerate() {
            ui.monospace(&f.id);
            egui::ComboBox::from_id_salt(("hfk", i)).selected_text(f.kind.title()).show_ui(ui, |ui| {
                for k in FixingKind::ALL {
                    ui.selectable_value(&mut f.kind, k, k.title());
                }
            });
            ui.add_sized([110.0, ui.spacing().interact_size.y], egui::TextEdit::singleline(&mut f.part).hint_text(tr("part number")));
            segment_combo(ui, ("hfs", i), &mut f.segment, t, false);
            ui.add(egui::DragValue::new(&mut f.location).speed(0.01).range(0.0..=1.0).clamp_existing_to_range(false)).on_hover_text(tr("Location along the segment, 0 … 1"));
            let command = by_command(&fixing_ids, i);
            if ui.add_enabled_ui(at.commands || !command, |ui| icons::button(ui, Icon::Delete, tr("Remove"))).inner.on_disabled_hover_text(plugin_off()).clicked() {
                steps.push(Step::RemoveFixing(at.row, at.id, i, f.id.clone()));
            }
            ui.end_row();
        }
    });
    ui.horizontal(|ui| {
        if ui.add_enabled_ui(at.commands, |ui| icons::text_button(ui, Icon::Plus, tr("Protection"))).inner.on_disabled_hover_text(plugin_off()).clicked() {
            steps.push(Step::AddProtection(at.row, at.id));
        }
        let segment = t.segments.first().map(|s| s.id.clone());
        let add = ui.add_enabled_ui(at.commands && segment.is_some(), |ui| icons::text_button(ui, Icon::Plus, tr("Fixing"))).inner;
        if (if at.commands { add } else { add.on_disabled_hover_text(plugin_off()) }).clicked() {
            steps.extend(segment.map(|segment| Step::AddFixing(at.row, at.id, segment)));
        }
    });
}

pub fn ends_section(ui: &mut egui::Ui, h: &mut Harness, devices: &[String]) {
    let before = h.ends.clone();
    egui::Grid::new("hends").striped(true).num_columns(5).show(ui, |ui| {
        for head in [tr("Connector"), tr("Terminal"), tr("Seal"), tr("Cavity plug"), tr("KBL usage")] {
            ui.label(RichText::new(head).strong());
        }
        ui.end_row();
        for d in devices {
            let i = match h.ends.iter().position(|e| e.device == *d && e.pin.is_empty()) {
                Some(i) => i,
                None => {
                    h.ends.push(End { device: d.clone(), ..Default::default() });
                    h.ends.len() - 1
                }
            };
            let e = &mut h.ends[i];
            ui.monospace(d);
            ui.add_sized([120.0, ui.spacing().interact_size.y], egui::TextEdit::singleline(&mut e.terminal).hint_text(tr("from the cross-section")));
            ui.add_sized([100.0, ui.spacing().interact_size.y], egui::TextEdit::singleline(&mut e.seal));
            ui.add_sized([100.0, ui.spacing().interact_size.y], egui::TextEdit::singleline(&mut e.cavity_plug));
            egui::ComboBox::from_id_salt(("husage", d)).selected_text(if e.usage.is_empty() { "–" } else { e.usage.as_str() }).show_ui(ui, |ui| {
                ui.selectable_value(&mut e.usage, String::new(), "–");
                for u in harness::USAGES {
                    ui.selectable_value(&mut e.usage, u.to_string(), u);
                }
            });
            ui.end_row();
        }
    });
    // Entries without any setting are not kept (those the project holds as they are stay: drawing changes nothing).
    h.ends.retain(|e| !e.pin.is_empty() || !(e.terminal.is_empty() && e.seal.is_empty() && e.cavity_plug.is_empty() && e.usage.is_empty() && e.strip == 0.0) || before.contains(e));
}
