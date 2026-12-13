//! The standards of the project (roadmap 3.6): the ordered list that every lookup of a
//! library item walks down to General, the lists of single kinds, pinned items and the
//! items of the standards other than General (`openecraft_core::model::standards`). A
//! standard holds the kinds of `standards::HELD` only; the commands refuse the others.

use crate::params::{optional, param, Args, Kind};
use crate::{Info, Plugin, Registry};
use super::{add_ctx_commands, info, CtxSpec};
use openecraft_core::model::standards::{Library, Standards, GENERAL, HELD, KINDS};
use openecraft_core::frame;
use openecraft_core::model::Project;
use openecraft_i18n::{tr_const, tr_fmt};
use serde_json::{json, Value};

pub struct StandardsPlugin;

impl Plugin for StandardsPlugin {
    fn info(&self) -> Info {
        info("standards", tr_const!("Standards"), tr_const!("The ordered standards of the project that library items are looked up in, first match down to General"))
    }

    fn register(&self, reg: &mut Registry) -> Result<(), String> {
        add_ctx_commands(reg, CTX_COMMANDS)
    }
}

const KIND: &str = tr_const!("Kind of library item a standard can hold: plot_frame, macro, page_template or plot_style_table");
const KEY: &str = tr_const!("Key of the item: its name; project for the plot style table");

pub static CTX_COMMANDS: &[CtxSpec] = &[
    CtxSpec {
        name: "list_standards",
        help: tr_const!("Shows the standards of the project in their order, the lists of single kinds, the pinned items and how many items each standard holds"),
        params: &[],
        run: |c, _| Ok(show(c.project())),
    },
    CtxSpec {
        name: "set_standards",
        help: tr_const!("Sets the standards of the project in their order; General always comes last and may only be named there"),
        params: &[
            param("order", Kind::Str, tr_const!("Standards separated by commas, first match wins, e.g. acme, nfpa; empty: General alone; names are written in lower case and hold letters, digits, _ - . only")),
            optional("kind", Kind::Str, tr_const!("Only for this kind of library item (e.g. plot_frame): general alone gives it General alone, an empty order takes it back to the project's list")),
        ],
        run: |c, a| c.edit(|p| set_order(p, a)),
    },
    CtxSpec {
        name: "pin_library_item",
        help: tr_const!("Pins a library item to a standard of its kind's list, so that its key resolves from there whatever stands in front of it"),
        params: &[
            param("kind", Kind::Str, KIND),
            param("key", Kind::Str, KEY),
            param("standard", Kind::Str, tr_const!("The standard; empty takes the pin back")),
        ],
        run: |c, a| c.edit(|p| pin(p, a)),
    },
    CtxSpec {
        name: "copy_library_item",
        help: tr_const!("Copies a library item into a standard other than General, as the project resolves it now or from another standard"),
        params: &[
            param("kind", Kind::Str, KIND),
            param("key", Kind::Str, KEY),
            param("standard", Kind::Str, tr_const!("The standard to copy it into")),
            optional("from", Kind::Str, tr_const!("The standard to copy it from (default: the one it resolves from)")),
        ],
        run: |c, a| c.edit(|p| copy(p, a)),
    },
    CtxSpec {
        name: "remove_library_item",
        help: tr_const!("Removes a library item from a standard other than General"),
        params: &[
            param("kind", Kind::Str, KIND),
            param("key", Kind::Str, KEY),
            param("standard", Kind::Str, tr_const!("The standard to remove it from")),
        ],
        run: |c, a| c.edit(|p| remove(p, a)),
    },
    CtxSpec {
        name: "resolve_library_item",
        help: tr_const!("Shows which standard a key of a library item resolves from and which standards have it"),
        params: &[param("kind", Kind::Str, KIND), param("key", Kind::Str, KEY)],
        run: |c, a| resolve(c.project(), a),
    },
];

fn show(prj: &Project) -> Value {
    let s = &prj.standards;
    let count = |lib: &Library| -> serde_json::Map<String, Value> { lib.shelf().keys().into_iter().filter(|(_, keys)| !keys.is_empty()).map(|(kind, keys)| (kind.to_string(), json!(keys.len()))).collect() };
    json!({
        "order": s.list(""),
        "kinds": s.kinds.keys().map(|k| (k.clone(), json!(s.list(k)))).collect::<serde_json::Map<_, _>>(),
        "pins": s.pins,
        "items": s.libraries.iter().map(|(name, lib)| (name.clone(), Value::Object(count(lib)))).collect::<serde_json::Map<_, _>>(),
    })
}

fn kind_of(a: &Args, name: &str) -> Result<&'static str, String> {
    let kind = a.req(name).trim();
    if KINDS.contains(&kind) && !Standards::holds_kind(kind) {
        return Err(tr_fmt!("A standard cannot hold {} yet: only {}", kind, HELD.join(", ")));
    }
    HELD.iter().copied().find(|k| *k == kind).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown kind of library item: {} (one of {})", kind, HELD.join(", "))))
}

fn standard_of(text: &str) -> Result<String, String> {
    Standards::name(text).ok_or_else(|| tr_fmt!("Not a name of a standard: {} (letters, digits, _ - . only)", text.trim()))
}

/// The standards of `text` in their order, General left out; `None` for an empty text.
/// General may only be named last.
fn order_of(text: &str) -> Result<Option<Vec<String>>, String> {
    let names: Vec<String> = text.split(',').filter(|n| !n.trim().is_empty()).map(standard_of).collect::<Result<_, _>>()?;
    if names.is_empty() {
        return Ok(None);
    }
    if names.iter().rev().skip(1).any(|n| n == GENERAL) {
        return Err(tr_fmt!("General always comes last: {}", names.join(", ")));
    }
    let mut order: Vec<String> = Vec::new();
    for name in names {
        if name != GENERAL && !order.contains(&name) {
            order.push(name);
        }
    }
    Ok(Some(order))
}

/// The frames the pages use (by their name) that the project finds now: a change of the
/// standards that loses one is refused ([`keep_frames`]).
fn found_frames(prj: &Project) -> Vec<String> {
    let mut names: Vec<String> = (0..prj.pages.len()).map(|i| frame::page_frame_name(prj, i).to_string()).filter(|n| prj.library_plot_frame(n).is_some()).collect();
    names.sort();
    names.dedup();
    names
}

/// Refuses, naming the pages, a change of the standards after which a frame the pages use
/// (`before`: [`found_frames`]) is no longer found: the pages would fall back to another
/// frame without a word, which `delete_frame` refuses too.
fn keep_frames(prj: &Project, before: &[String]) -> Result<(), String> {
    let Some(lost) = before.iter().find(|n| prj.library_plot_frame(n).is_none()) else { return Ok(()) };
    let pages: Vec<&str> = (0..prj.pages.len()).filter(|&i| frame::page_frame_name(prj, i) == lost.as_str()).map(|i| prj.pages[i].name.as_str()).collect();
    let shown = if pages.len() > 5 { format!("{}, …", pages[..5].join(", ")) } else { pages.join(", ") };
    Err(tr_fmt!("The plot frame {} is used by the pages {}: after this change no standard of the project would have it", lost, shown))
}

fn set_order(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let order = order_of(a.req("order"))?;
    let before = found_frames(prj);
    match a.str("kind").filter(|k| !k.trim().is_empty()) {
        Some(_) => {
            let kind = kind_of(a, "kind")?;
            let kinds = &mut prj.standards.kinds;
            match order {
                Some(order) => kinds.insert(kind.to_string(), order),
                None => kinds.remove(kind),
            };
        }
        None => prj.standards.order = order.unwrap_or_default(),
    }
    keep_frames(prj, &before)?;
    Ok(show(prj))
}

/// Takes the pin of the item `key` of `kind` back.
fn unpin(prj: &mut Project, kind: &str, key: &str) {
    if let Some(pins) = prj.standards.pins.get_mut(kind) {
        pins.remove(key);
        if pins.is_empty() {
            prj.standards.pins.remove(kind);
        }
    }
}

fn pin(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let kind = kind_of(a, "kind")?;
    let key = a.req("key").trim().to_string();
    let standard = a.req("standard");
    if standard.trim().is_empty() {
        if prj.standards.pins.get(kind).is_none_or(|p| !p.contains_key(&key)) {
            return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No {} {} is pinned", kind, key)));
        }
        unpin(prj, kind, &key);
        return Ok(show(prj));
    }
    let standard = standard_of(standard)?;
    let list = prj.standards.list(kind);
    if !list.contains(&standard.as_str()) {
        return Err(tr_fmt!("The standard {} is not in the list of {}: {}", standard, kind, list.join(", ")));
    }
    if !prj.shelf(&standard).is_some_and(|s| s.has(kind, &key)) {
        return Err(tr_fmt!("The standard {} has no {} {}", standard, kind, key));
    }
    prj.standards.pins.entry(kind.to_string()).or_default().insert(key, standard);
    Ok(show(prj))
}

/// The item `key` of `kind` of the standard `standard` as JSON.
fn item_json(prj: &Project, kind: &str, key: &str, standard: &str) -> Result<Option<Value>, String> {
    let Some(shelf) = prj.shelf(standard).filter(|s| s.has(kind, key)) else { return Ok(None) };
    let value = match kind {
        "plot_style_table" => serde_json::to_value(shelf.plot_style_table),
        "plot_frame" => serde_json::to_value(shelf.plot_frame.iter().find(|x| x.name == key)),
        "macro" => serde_json::to_value(shelf.macros.iter().find(|x| x.name == key)),
        _ => serde_json::to_value(shelf.page_template.iter().find(|x| x.name == key)),
    };
    value.map(Some).map_err(|e| e.to_string())
}

/// Puts `item` (`None`: takes the item out) as the item `key` of `kind` into `lib`.
fn put(lib: &mut Library, kind: &str, key: &str, item: Option<Value>) -> Result<(), String> {
    let mut all = serde_json::to_value(&*lib).map_err(|e| e.to_string())?;
    let map = all.as_object_mut().ok_or("library")?;
    if kind == "plot_style_table" {
        match item {
            Some(item) => map.insert(kind.to_string(), item),
            None => map.remove(kind),
        };
    } else {
        let list = map.entry(kind).or_insert_with(|| json!([]));
        let list = list.as_array_mut().ok_or("list")?;
        match (list.iter().position(|x| x["name"] == key), item) {
            (Some(i), Some(item)) => list[i] = item,
            (None, Some(item)) => list.push(item),
            (Some(i), None) => {
                list.remove(i);
            }
            (None, None) => {}
        }
    }
    *lib = serde_json::from_value(all).map_err(|e| e.to_string())?;
    Ok(())
}

fn other_standard(a: &Args) -> Result<String, String> {
    let standard = standard_of(a.req("standard"))?;
    if standard == GENERAL {
        return Err(tr_fmt!("The items of General are the project's own: edit them where they are"));
    }
    Ok(standard)
}

fn copy(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let kind = kind_of(a, "kind")?;
    let key = a.req("key").trim();
    let standard = other_standard(a)?;
    // Only into a standard of the kind's list: one no list names would hold it unused.
    let list = prj.standards.list(kind);
    if !list.contains(&standard.as_str()) {
        return Err(tr_fmt!("The standard {} is not in the list of {}: {}", standard, kind, list.join(", ")));
    }
    let from = match a.str("from").filter(|f| !f.trim().is_empty()) {
        Some(from) => standard_of(from)?,
        None => prj.resolve(kind, key).map(|r| r.standard.to_string()).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No standard of the project has {} {}", kind, key)))?,
    };
    let item = item_json(prj, kind, key, &from)?.ok_or_else(|| tr_fmt!("The standard {} has no {} {}", from, kind, key))?;
    put(prj.standards.libraries.entry(standard).or_default(), kind, key, Some(item))?;
    resolve_of(prj, kind, key)
}

fn remove(prj: &mut Project, a: &Args) -> Result<Value, String> {
    let kind = kind_of(a, "kind")?;
    let key = a.req("key").trim();
    let standard = other_standard(a)?;
    let before = found_frames(prj);
    let lib = prj.standards.libraries.get_mut(&standard).filter(|l| l.shelf().has(kind, key)).ok_or_else(|| tr_fmt!("The standard {} has no {} {}", standard, kind, key))?;
    put(lib, kind, key, None)?;
    if lib.is_empty() {
        prj.standards.libraries.remove(&standard);
    }
    if prj.standards.pins.get(kind).and_then(|p| p.get(key)) == Some(&standard) {
        unpin(prj, kind, key);
    }
    keep_frames(prj, &before)?;
    resolve_of(prj, kind, key)
}

fn resolve(prj: &Project, a: &Args) -> Result<Value, String> {
    resolve_of(prj, kind_of(a, "kind")?, a.req("key").trim())
}

fn resolve_of(prj: &Project, kind: &str, key: &str) -> Result<Value, String> {
    let at = prj.resolve(kind, key);
    let list = prj.standards.list(kind);
    let have: Vec<&str> = list.iter().copied().filter(|s| prj.shelf(s).is_some_and(|shelf| shelf.has(kind, key))).collect();
    Ok(json!({
        "kind": kind,
        "key": key,
        "standard": at.as_ref().map(|r| r.standard),
        "pinned": at.as_ref().is_some_and(|r| r.pinned),
        "list": list,
        "in": have,
    }))
}

#[cfg(test)]
mod tests;
