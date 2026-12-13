//! Library items: the items of the project's library (parts, symbols, forms, macros and the
//! other kinds of `openecraft_core::storage::library`) with their IDs and content hashes.

use crate::params::{optional, param, Args, Kind, Param};
use crate::{Info, Plugin, Registry};
use super::{add_ctx_commands, info, CtxSpec};
use openecraft_core::model::Project;
use openecraft_core::fsys::FileSystem;
use openecraft_core::storage::library;
use openecraft_core::store::{self, history::LibraryHistory, library_sync};
use std::path::Path;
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

/// A tool on the project folder, offered by the hosts that have one: the command line's tool
/// and the editor's host take its name, help text and parameters from here and answer alike.
pub struct FolderTool {
    pub name: &'static str,
    pub help: &'static str,
    pub params: &'static [Param],
}

/// The revisions of the library items of the project folder (3.13 PR 3).
pub const HISTORY: FolderTool = FolderTool {
    name: "library_history",
    help: tr_const!("Shows the history of the library items of a project folder: every item with its hash, changed date and number of revisions, or with kind and key the revisions of one item (date, author, front end, command, hash and previous hash); items changed outside the history and lines that could not be read are named in notes"),
    params: &[
        optional("kind", Kind::Str, tr_const!("Only the items of this kind, e.g. part, symbol or title_block")),
        optional("key", Kind::Str, tr_const!("The key of one item (with kind): its revisions")),
    ],
};

/// The sync of the project's library from another folder (3.13 PR 4).
pub const SYNC: FolderTool = FolderTool {
    name: "sync_library",
    help: tr_const!("Synchronizes the library items of the project from another project folder or library folder: an item newer in the source or new is taken, one the project changed later, removed or that changed on both sides is kept and listed with its case and both dates (older_in_source, removed_in_project, removed_in_source, both_changed, no_history); take names further items to take (or remove) despite their case"),
    params: &[
        param("source", Kind::Str, tr_const!("The project folder (or its manifest) or library folder to synchronize from")),
        optional("dry_run", Kind::Bool, tr_const!("Only list what the sync would take and keep; nothing is changed")),
        optional("take", Kind::Str, tr_const!("Further items to take despite their case, as <kind>:<key> separated by commas (the names the answer lists)")),
    ],
};

/// The answer of [`HISTORY`] for the project `prj` and the history of its folder (none: not in one).
pub fn history(prj: &Project, folder: Option<&LibraryHistory>, a: &Args) -> Result<Value, String> {
    store::history::answer(folder, prj, a.str("kind"), a.str("key"))
}

/// [`SYNC`] of the project `prj` in the folder `folder` (none: not in one) on the file system
/// `fs`: the answer and the take, which the host makes one undo step after it left the notes
/// on its writer (`Writer::note_sync`).
pub fn sync(fs: &dyn FileSystem, prj: &Project, folder: Option<&Path>, a: &Args) -> Result<library_sync::Outcome, String> {
    let take: Vec<String> = a.str("take").unwrap_or_default().split(',').map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect();
    library_sync::sync(fs, prj, folder, Path::new(a.req("source")), a.flag("dry_run"), &take)
}

#[cfg(test)]
mod tests;
