//! The conflicts of a replay of the operation journal as rows (plan 3.26, the dialog per
//! property): what each addresses, the property, the files' value and the journal's, and
//! whether the journal's can be taken. The editor's dialog and the tools of the command
//! line and the MCP server show them; [`crate::session::Session::take_replayed`] takes the
//! picked ones. Translated when they are made.

use openecraft_core::engine::object::{find, Object, ObjectKind, Place, TypedOp};
use openecraft_core::engine::replay::{Conflict, Retaken};
use openecraft_core::model::Project;
use openecraft_core::structure::page_full_name;
use openecraft_i18n::{tr, tr_fmt};
use serde_json::Value as Json;
use std::collections::{BTreeSet, HashSet};

/// A conflict of a replay as a row.
#[derive(Clone, Debug, PartialEq)]
pub struct ConflictRow {
    /// The index of the conflict (what [`crate::session::Session::take_replayed`] takes).
    pub index: usize,
    /// The sequence number of the journal line.
    pub seq: u64,
    /// The object, device, field or row the conflict addresses, with its page.
    pub subject: String,
    /// The property or properties that differ, as the engine names them.
    pub property: String,
    /// The files' value (the project keeps it); none: there is none (the object is gone).
    pub files: Option<String>,
    /// The journal's value; none: the journal deleted it.
    pub journal: Option<String>,
    /// Whether the journal's value can be taken (there is an op that puts it over the files).
    pub takes: bool,
}

/// The rows of `conflicts` of the replay over `p`, in their order. A row takes the journal's
/// value when its op fits `p` as it is now (an edit since may have changed the object).
pub fn rows(p: &Project, conflicts: &[Conflict]) -> Vec<ConflictRow> {
    let mut scratch = None;
    conflicts
        .iter()
        .enumerate()
        .map(|(index, c)| {
            let (files, journal) = c.values(p);
            let (files, journal) = match is_place(c) {
                true => (files.map(|v| place_text(p, v)), journal.map(|v| place_text(p, v))),
                false => (files.map(text), journal.map(text)),
            };
            let takes = c.ours.as_ref().is_some_and(|op| fits(scratch.get_or_insert_with(|| p.clone()), op));
            ConflictRow { index, seq: c.seq, subject: subject(p, c), property: property_title(c), files, journal, takes }
        })
        .collect()
}

/// The ops that take the journal's values of the conflicts `picked` (indices of `conflicts`,
/// each once, in their order) over `p`, one after the other: a later conflict of an object
/// taken before is built over what the earlier ones put. An error for an index that is not
/// there or a conflict whose value no longer fits `p`.
pub fn take_ops(p: &Project, conflicts: &[Conflict], picked: &[usize]) -> Result<Vec<TypedOp>, String> {
    let picked: BTreeSet<usize> = picked.iter().copied().collect();
    let (mut next, mut check) = (p.clone(), p.clone());
    let mut touched = HashSet::new();
    let mut ops = Vec::new();
    for i in picked {
        let c = conflicts.get(i).ok_or_else(|| tr_fmt!("There is no conflict {}", i))?;
        // Each fits the project as it is; one of an object taken before is built over that.
        let fits = c.ours.as_ref().is_some_and(|op| touched.contains(&c.target) || fits(&mut check, op));
        let taken = if fits { c.take(&mut next) } else { Retaken::Not };
        match taken {
            Retaken::Put(op) => ops.push(op),
            Retaken::Already => {}
            Retaken::Not => return Err(tr_fmt!("The journal's value of conflict {} cannot be put there: the object is gone or no longer fits", i)),
        }
        touched.insert(c.target.clone());
    }
    Ok(ops)
}

/// Whether `op` applies to `p` (tried, then taken back).
fn fits(p: &mut Project, op: &TypedOp) -> bool {
    let fits = op.apply(p).is_ok();
    if fits {
        _ = op.inverse().apply(p);
    }
    fits
}

/// A value as text: a string as it is, anything else as JSON.
fn text(v: Json) -> String {
    match v {
        Json::String(s) => s,
        v => v.to_string(),
    }
}

/// Whether the values of `c` are places (a move or reorder).
fn is_place(c: &Conflict) -> bool {
    c.property == "place" && matches!(c.line, TypedOp::Move { .. } | TypedOp::Reorder { .. })
}

/// A place as text: the page and the position in it.
fn place_text(p: &Project, v: Json) -> String {
    let Ok(at) = serde_json::from_value::<Place>(v.clone()) else { return text(v) };
    match p.pages.iter().find(|pg| pg.id == at.parent) {
        Some(pg) => tr_fmt!("Page {}, position {}", page_full_name(pg), at.index + 1),
        None => tr_fmt!("Position {}", at.index + 1),
    }
}

/// The property of a conflict as the dialog names it: the names of the engine where they are
/// the property, a word where it is a place, a device row or the object itself.
fn property_title(c: &Conflict) -> String {
    match c.property.as_str() {
        "place" => tr("Place").to_string(),
        "tag" => tr("Device tag").to_string(),
        "identifier" => tr("Identifier").to_string(),
        "object" => tr("Object").to_string(),
        "id" => tr("Device ID").to_string(),
        "" => match c.line {
            TypedOp::Delete { .. } => tr("Deleted").to_string(),
            TypedOp::Create { .. } => tr("Created").to_string(),
            _ => tr("All properties").to_string(),
        },
        other => other.to_string(),
    }
}

fn subject(p: &Project, c: &Conflict) -> String {
    let target = c.target.as_str();
    if let Ok(id) = target.parse::<u64>() {
        return match find(p, id) {
            Some((_, Object::Page(pg))) => tr_fmt!("Page {}", page_full_name(&pg)),
            Some((at, o)) => {
                let page = p.pages.iter().find(|pg| pg.id == at.parent).map(page_full_name).unwrap_or_default();
                match &o {
                    Object::Symbol(s) if !s.tag.is_empty() => tr_fmt!("{} {} on page {}", kind_title(o.kind()), s.tag, page),
                    _ => tr_fmt!("{} on page {}", kind_title(o.kind()), page),
                }
            }
            None => tr_fmt!("Object {}", id),
        };
    }
    let (kind, rest) = target.split_once(':').unwrap_or(("", target));
    match kind {
        "device" => tr_fmt!("Device {}", rest),
        "field" => tr_fmt!("Project data {}", rest),
        "part" => tr_fmt!("Part row {}", rest.parse::<usize>().map_or(rest.to_string(), |i| (i + 1).to_string())),
        "segment" => {
            let id = rest.parse::<u64>().ok();
            let name = p.structures.segments.iter().find(|s| Some(s.id) == id).map_or(rest, |s| s.identifier.as_str());
            tr_fmt!("Structure identifier {}", name)
        }
        "foreign_key" => tr_fmt!("ID of another system {}", rest),
        _ => target.to_string(),
    }
}

/// What kind of object of a page it is, e.g. "Symbol".
pub fn kind_title(kind: ObjectKind) -> &'static str {
    match kind {
        ObjectKind::Page => tr("Page"),
        ObjectKind::Symbol => tr("Symbol"),
        ObjectKind::Wire => tr("Wire"),
        ObjectKind::Text => tr("Text"),
        ObjectKind::Shape => tr("Shape"),
        ObjectKind::Dimension => tr("Dimension"),
        ObjectKind::Image => tr("Image"),
        ObjectKind::RefDrawing => tr("Reference drawing"),
        ObjectKind::ConnDef => tr("Connection definition"),
        ObjectKind::CableDef => tr("Cable definition"),
        ObjectKind::Junction => tr("Junction"),
        ObjectKind::StructureBox => tr("Structure box"),
        ObjectKind::MacroBox => tr("Macro box"),
        ObjectKind::Region => tr("Region"),
    }
}

#[cfg(test)]
mod tests;
