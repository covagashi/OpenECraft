//! Library items: the items of the project's library (parts, symbols, forms, macros and the
//! other kinds of `openecraft_core::storage::library`) with their IDs and content hashes.

use crate::params::{optional, Args, Kind};
use crate::{Info, Plugin, Registry};
use super::{add_ctx_commands, info, CtxSpec};
use openecraft_core::model::Project;
use openecraft_core::storage::library;
use openecraft_i18n::{tr_const, tr_fmt};
use serde_json::{json, Value};

pub struct Library;

impl Plugin for Library {
    fn info(&self) -> Info {
        info("library", tr_const!("Library items"), tr_const!("The library items of the project with their IDs and content hashes"))
    }

    fn register(&self, reg: &mut Registry) -> Result<(), String> {
        add_ctx_commands(reg, CTX_COMMANDS)
    }
}

pub static CTX_COMMANDS: &[CtxSpec] = &[CtxSpec {
    name: "list_library_items",
    help: tr_const!("Lists the library items of the project with kind, key, ID and content hash; the hash changes with every change of the item, a rename included where the item holds its name"),
    params: &[optional("kind", Kind::Str, tr_const!("Only the items of this kind, e.g. part, symbol or title_block"))],
    run: |c, a| list(c.project(), a),
}];

fn list(prj: &Project, a: &Args) -> Result<Value, String> {
    let kind = a.str("kind").filter(|k| !k.is_empty());
    let kinds = library::kinds();
    if let Some(kind) = kind.filter(|k| !kinds.contains(k)) {
        return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown kind of library item: {} (kinds: {})", kind, kinds.join(", "))));
    }
    let listed = library::items(prj)?;
    let items: Vec<Value> = listed.items.into_iter().filter(|i| kind.is_none_or(|k| i.kind == k)).map(|i| json!(i)).collect();
    let skipped: Vec<Value> = listed.skipped.into_iter().filter(|s| kind.is_none_or(|k| s.kind == k)).map(|s| json!(s)).collect();
    Ok(json!({ "items": items, "skipped": skipped }))
}

#[cfg(test)]
mod tests;
