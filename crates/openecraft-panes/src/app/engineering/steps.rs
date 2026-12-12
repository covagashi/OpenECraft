//! What the engineering panes (macros, terminal strips, marking, PLC overview) do to the project. Drawing only
//! collects [`Open`] edits (typing and dragging: they stay open and become one undo step when the gesture ends) and
//! [`Step`]s (a click: one named undo step); [`open_edit`] and [`engineering_step`] write them after the frame. What
//! is refused changes nothing.

use crate::session::Session;
use openecraft_api::Plugins;
use openecraft_core::engine::{self, FieldValue, Op, TypedOp};
use openecraft_core::macros::MacroLibrary;
use openecraft_core::marking::{Scheme, Settings, WireText};
use openecraft_core::model::*;
use openecraft_core::parts::{self, PartsDb};
use openecraft_core::{macro_boxes, panel, plc, strips};
use openecraft_i18n::{tr, tr_fmt};
use serde_json::{json, Value};

use super::super::plugins_ui::{move_args, run_named};
use super::super::{edit_copy, stale_list};
use super::{wiring_off, SchemeClick};

/// A macro box addressed by the position and id of its page and its own id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoxAt {
    pub page: usize,
    pub page_id: u64,
    pub id: u64,
}

/// A material field of the marking settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Material {
    Device,
    Door,
    Terminal,
    Wire,
    Cable,
}

impl Material {
    pub fn field(self, s: &mut Settings) -> &mut String {
        match self {
            Material::Device => &mut s.device_material,
            Material::Door => &mut s.door_material,
            Material::Terminal => &mut s.terminal_material,
            Material::Wire => &mut s.wire_material,
            Material::Cable => &mut s.cable_material,
        }
    }
}

/// A click of an engineering pane: one undo step each.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// The macro boxes whose macro changed in the library take its new content.
    UpdateBoxes,
    /// The content of the box is saved as its macro in the library.
    SaveBox(BoxAt),
    /// The box is removed (its items stay).
    RemoveBox(BoxAt),
    /// A number left typed for the terminal symbol `id` whose field is no longer shown.
    Number { id: u64, text: String },
    /// End brackets and end plates from the parts of the terminals, or not.
    Accessories { strip: String, automatic: bool },
    /// The PE terminals contact the mounting rail, or not.
    PeRail { strip: String, on: bool },
    JumperKind { strip: String, jumper: u32, kind: JumperKind },
    RenumberJumpers(String),
    /// A terminal (by its designation) moved before another one (none: to the end).
    Move { strip: String, terminal: String, before: Option<String> },
    /// The terminals in the order of their designations.
    Sort(String),
    /// The terminals numbered 1 … n.
    Renumber(String),
    /// The level of the terminal as the strip shows it.
    Level { strip: String, terminal: strips::Terminal, level: u8 },
    /// The key (`3@2`) typed for the terminal symbol `id`.
    Key { strip: String, id: u64, key: String },
    WireText(WireText),
    /// A part of the product group Marking picked as the material: it comes into the project too.
    Material { of: Material, number: String },
    Scheme(SchemeClick),
    /// Consecutive addresses for the card.
    Readdress(String),
}

/// What is typed or dragged in an engineering pane: an edit that stays open until the gesture ends.
#[derive(Clone, Debug, PartialEq)]
pub enum Open {
    Spares { strip: String, spares: u32 },
    /// The jumper of the terminal key (0: none).
    Jumper { strip: String, key: String, jumper: u32 },
    /// The designation typed for the terminal symbol `id` at `sym` of page `page`.
    Relabel { strip: String, page: usize, sym: usize, id: u64, label: String },
    /// The marking settings with what was typed (materials, the name of a scheme).
    Marking(Settings),
    PlcPoint { point: plc::Point, address: String, symbolic: String, comment: String },
}

/// The commands of the terminal strip plugin the strip pane runs are there.
pub fn terminals_on(plugins: &Plugins) -> bool {
    ["set_strip", "set_jumper_kind", "move_terminal", "renumber_strip", "renumber_jumpers"].iter().all(|c| plugins.command(c).is_some())
}

/// Why the clicks of the strip pane that run its commands are unavailable.
pub fn terminals_off() -> String {
    tr_fmt!("The plugin {} is switched off", tr("Terminal strips"))
}

/// The commands of the wiring plugin the scheme editor runs are there.
pub fn wiring_on(plugins: &Plugins) -> bool {
    ["set_marking_scheme", "move_marking_column"].iter().all(|c| plugins.command(c).is_some())
}

/// The command that readdresses a PLC card is there.
pub fn plc_on(plugins: &Plugins) -> bool {
    plugins.command("set_plc_card").is_some()
}

pub fn plc_off() -> &'static str {
    tr("The PLC plugin is switched off")
}

/// Changes a copy of the project by `f` and keeps the ops of the difference open: they become one undo step when the
/// gesture ends, every call of the same gesture adding to them. What `f` refuses changes nothing.
fn open_copy(session: &mut Session, f: impl FnOnce(&mut Project) -> Result<(), String>) -> Result<(), String> {
    let mut next = Project::clone(&session.prj);
    f(&mut next)?;
    let ops = engine::diff(&session.prj, &next);
    if ops.is_empty() {
        return Ok(());
    }
    session.apply_ops(ops.into_iter().map(Op::Typed).collect()).map_err(|e| e.to_string())
}

/// The symbol `sym` of page `page` if it is still the terminal `id` the pane showed.
fn terminal_at(prj: &Project, page: usize, sym: usize, id: u64) -> Result<(), String> {
    match prj.pages.get(page).and_then(|pg| pg.symbols.get(sym)) {
        Some(s) if s.id == id => Ok(()),
        _ => Err(stale_list().to_string()),
    }
}

/// The page of the box, unless another page is there now.
fn box_page(prj: &Project, at: BoxAt) -> Result<(), String> {
    match prj.pages.get(at.page) {
        Some(pg) if pg.id == at.page_id => Ok(()),
        _ => Err(stale_list().to_string()),
    }
}

/// Makes `open` an edit that stays open.
pub fn open_edit(session: &mut Session, open: Open) -> Result<(), String> {
    match open {
        Open::Marking(after) => {
            if after == session.prj.marking {
                return Ok(());
            }
            // Made from the project's own field: the op fits.
            let op = TypedOp::set_field(FieldValue::marking(session.prj.marking.clone()), FieldValue::marking(after));
            session.apply_ops(vec![Op::Typed(op)]).map_err(|e| e.to_string())
        }
        // Spare terminals change the length of the blocks: a placed strip takes it.
        Open::Spares { strip, spares } => open_copy(session, |prj| {
            panel::refitting(prj, &strip, |prj| prj.strips.entry(strip.clone()).or_default().spares = spares);
            Ok(())
        }),
        Open::Jumper { strip, key, jumper } => open_copy(session, |prj| {
            strips::set_jumper(prj, &strip, &key, jumper);
            Ok(())
        }),
        Open::Relabel { strip, page, sym, id, label } => open_copy(session, |prj| {
            terminal_at(prj, page, sym, id)?;
            panel::relabel_terminal(prj, &strip, page, sym, &label)
        }),
        Open::PlcPoint { point, address, symbolic, comment } => open_copy(session, |prj| plc::edit_point(prj, &point, &address, &symbolic, &comment).map(|_| ())),
    }
}

/// The arguments of `set_marking_scheme` that give a scheme all its settings but the byte order mark.
fn scheme_args(s: &Scheme) -> Value {
    let separator = match s.separator.as_str() {
        "\t" => "tab",
        "," => "comma",
        _ => "semicolon",
    };
    let columns: Vec<&str> = s.columns.iter().map(|c| c.code()).collect();
    let categories: Vec<&str> = s.categories.iter().map(|c| c.code()).collect();
    json!({ "name": s.name, "columns": columns.join(","), "separator": separator, "header": s.header, "one_row_per_label": s.one_row_per_label, "categories": categories.join(",") })
}

/// Whether `set_marking_scheme` can make `after` of the project scheme `before`: it finds the scheme by its trimmed
/// name, knows the separators of the pane, has no parameter for the byte order mark and refuses a column listed twice
/// (an old file may have one).
fn by_command(before: &Scheme, after: &Scheme) -> bool {
    after.name == before.name && after.name == after.name.trim() && after.bom == before.bom && [";", ",", "\t"].contains(&after.separator.as_str()) && !after.columns.is_empty()
        && after.columns.iter().enumerate().all(|(i, c)| !after.columns[..i].contains(c))
}

/// Runs the click `step` as one undo step (an edit still open, a text typed, is committed first). Gives the message to
/// show for it, if any; a step that is refused gives the reason and changes nothing. The terminal strip clicks with a
/// command of their own run it, so do the scheme clicks and readdressing a card; they give the reason and change
/// nothing when their plugin is switched off (the panes grey them out). The rest has no command and is a step of the
/// pane. Saving a macro box writes the library `lib` once the box was read, also when its page is protected.
#[allow(clippy::too_many_lines)]
pub fn engineering_step(session: &mut Session, plugins: &Plugins, parts_db: &PartsDb, lib: &mut MacroLibrary, step: Step) -> Result<Option<String>, String> {
    let terminals = |plugins: &Plugins| if terminals_on(plugins) { Ok(()) } else { Err(terminals_off()) };
    let wiring = |plugins: &Plugins| if wiring_on(plugins) { Ok(()) } else { Err(wiring_off().to_string()) };
    match step {
        Step::UpdateBoxes => {
            let mut done = macro_boxes::Updated::default();
            edit_copy(session, "update_macro_boxes", |prj| {
                done = macro_boxes::update(prj, lib);
                Ok(())
            })?;
            let mut msg = tr_fmt!("{} macro boxes updated", done.updated);
            if done.locked > 0 {
                msg = format!("{msg}\n{}", tr_fmt!("{} on released pages were left as they are", done.locked));
            }
            Ok(Some(msg))
        }
        // The library takes the macro once the box was read; a page that may not change (protected) keeps its box as
        // it was, the reason shown with the message, as the commit always took that part back.
        Step::SaveBox(at) => {
            let mut next = None;
            let step = edit_copy(session, "save_macro_box", |prj| {
                box_page(prj, at)?;
                let mut saved = lib.clone();
                macro_boxes::save_to_library(prj, at.page, at.id, &mut saved)?;
                next = Some(saved);
                Ok(())
            });
            let Some(saved) = next else {
                return step.map(|()| None);
            };
            *lib = saved;
            let msg = tr("Macro saved to the library").to_string();
            Ok(Some(match step {
                Ok(()) => msg,
                Err(e) => format!("{msg}\n{e}"),
            }))
        }
        Step::RemoveBox(at) => edit_copy(session, "remove_macro_box", |prj| {
            box_page(prj, at)?;
            if macro_boxes::remove(prj, at.page, at.id) {
                Ok(())
            } else {
                Err(tr("Unknown macro box").to_string())
            }
        })
        .map(|()| None),
        Step::Number { id, text } => edit_copy(session, "set_terminal_number", |prj| super::commit_number(prj, id, &text)).map(|()| None),
        Step::Accessories { strip, automatic } => {
            terminals(plugins)?;
            run_named(session, plugins, "set_strip", json!({ "strip": strip, "automatic_accessories": automatic })).map(|_| None)
        }
        Step::PeRail { strip, on } => {
            terminals(plugins)?;
            run_named(session, plugins, "set_strip", json!({ "strip": strip, "pe_rail": on })).map(|_| None)
        }
        Step::JumperKind { strip, jumper, kind } => {
            terminals(plugins)?;
            run_named(session, plugins, "set_jumper_kind", json!({ "strip": strip, "jumper": jumper, "kind": kind.code() })).map(|_| None)
        }
        Step::RenumberJumpers(strip) => {
            terminals(plugins)?;
            let out = run_named(session, plugins, "renumber_jumpers", json!({ "strip": strip }))?;
            let n = out["renumbered"].as_u64().unwrap_or_default();
            Ok(Some(if n == 1 { tr_fmt!("{}: 1 jumper renumbered", strip) } else { tr_fmt!("{}: {} jumpers renumbered", strip, n) }))
        }
        Step::Move { strip, terminal, before } => {
            terminals(plugins)?;
            // The designations as they are; no `before` for the end.
            run_named(session, plugins, "move_terminal", move_args(json!({ "strip": strip, "terminal": terminal }), before)).map(|_| None)
        }
        Step::Sort(strip) => {
            terminals(plugins)?;
            run_named(session, plugins, "set_strip", json!({ "strip": strip, "order": "" })).map(|_| None)
        }
        Step::Renumber(strip) => {
            terminals(plugins)?;
            let n = match run_named(session, plugins, "renumber_strip", json!({ "strip": strip })) {
                Ok(out) => out["renumbered"].as_u64().unwrap_or_default() as usize,
                // An old project whose ids repeat: the command cannot name the pages it changes.
                Err(e) if repeating(&e) => {
                    let mut n = 0;
                    edit_copy(session, "renumber_terminals", |prj| {
                        n = panel::refitting(prj, &strip, |prj| strips::renumber(prj, &strip));
                        Ok(())
                    })?;
                    n
                }
                Err(e) => return Err(e),
            };
            Ok(Some(tr_fmt!("{}: {} terminals renumbered", strip, n)))
        }
        // Placed in the panel layout, the strip takes the length of its blocks after a change of a level or a key.
        Step::Level { strip, terminal, level } => edit_copy(session, "set_terminal_level", |prj| {
            terminal_at(prj, terminal.page, terminal.sym, terminal.id)?;
            panel::refitting(prj, &strip, |prj| strips::set_level(prj, &strip, &terminal, level))
        })
        .map(|()| None),
        Step::Key { strip, id, key } => edit_copy(session, "set_terminal_key", |prj| panel::set_terminal_key(prj, &strip, id, &key).map(|_| ())).map(|()| None),
        Step::WireText(text) => edit_copy(session, "set_wire_marker_text", |prj| {
            prj.marking.wire_text = text;
            Ok(())
        })
        .map(|()| None),
        Step::Material { of, number } => edit_copy(session, "set_marker_material", |prj| {
            *of.field(&mut prj.marking) = number.clone();
            parts::ensure_in_project(prj, parts_db, &number);
            Ok(())
        })
        .map(|()| None),
        Step::Scheme(click) => scheme_step(session, plugins, click, wiring),
        Step::Readdress(card) => {
            if !plc_on(plugins) {
                return Err(plc_off().to_string());
            }
            let n = match run_named(session, plugins, "set_plc_card", json!({ "card": card, "readdress": true })) {
                Ok(out) => out["addresses_changed"].as_u64().unwrap_or_default() as usize,
                Err(e) if repeating(&e) => {
                    let mut n = 0;
                    edit_copy(session, "readdress_plc_card", |prj| {
                        n = plc::readdress(prj, &card);
                        Ok(())
                    })?;
                    n
                }
                Err(e) => return Err(e),
            };
            Ok(Some(tr_fmt!("{}: {} addresses changed", card, n)))
        }
    }
}

/// A click of the scheme editor as one undo step.
fn scheme_step(session: &mut Session, plugins: &Plugins, click: SchemeClick, wiring: impl Fn(&Plugins) -> Result<(), String>) -> Result<Option<String>, String> {
    match click {
        SchemeClick::Select(name) => {
            wiring(plugins)?;
            run_named(session, plugins, "set_marking_scheme", json!({ "name": name, "select": true })).map(|_| None)
        }
        SchemeClick::Remove(name) => {
            wiring(plugins)?;
            run_named(session, plugins, "set_marking_scheme", json!({ "name": name, "remove": true })).map(|_| None)
        }
        SchemeClick::Move { scheme, column, before } => {
            wiring(plugins)?;
            run_named(session, plugins, "move_marking_column", move_args(json!({ "name": scheme, "column": column }), before)).map(|_| None)
        }
        // The copy keeps the byte order mark, which the command has no parameter for. It selects the copy, so it is
        // refused with the plugin off as choosing a scheme is.
        SchemeClick::Copy(scheme) => {
            wiring(plugins)?;
            edit_copy(session, "copy_marking_scheme", |prj| {
                if marking_names(prj).contains(&scheme.name) {
                    return Err(stale_list().to_string());
                }
                prj.marking.scheme = scheme.name.clone();
                prj.marking.schemes.push(scheme);
                Ok(())
            })
            .map(|()| None)
        }
        SchemeClick::Set(before, after) => {
            if !session.prj.marking.schemes.contains(&before) {
                return Err(stale_list().to_string());
            }
            if by_command(&before, &after) {
                wiring(plugins)?;
                return run_named(session, plugins, "set_marking_scheme", scheme_args(&after)).map(|_| None);
            }
            edit_copy(session, "edit_marking_scheme", |prj| {
                let x = prj.marking.schemes.iter_mut().find(|x| **x == before).ok_or_else(|| stale_list().to_string())?;
                *x = after;
                Ok(())
            })
            .map(|()| None)
        }
    }
}

/// Whether a command was refused because the project repeats ids (pages of an old file all have id 0): it cannot
/// name the objects it changes, a step of the pane sets them whole as the pane always did. That step has a name of its
/// own: a typed command must not set the pages whole.
fn repeating(error: &str) -> bool {
    error == tr("The change gives objects ids that repeat")
}

/// The names of the labeling schemes there are.
fn marking_names(prj: &Project) -> Vec<String> {
    openecraft_core::marking::schemes(&prj.marking).into_iter().map(|s| s.name).collect()
}

#[cfg(test)]
mod tests;
