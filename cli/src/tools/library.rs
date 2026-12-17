//! The history of the library items of a project folder (roadmap 3.13 PR 3): their revisions,
//! changed dates and what the check of the history finds, read from the folder's `history/`
//! (`openecraft_core::store::history`). The items with their hashes are the command
//! `list_library_items` of the plugin `library`.

use super::{optional, Args, Kind, Tool};
use crate::session::Session;
use openecraft_core::storage::library;
use openecraft_core::store::history;
use openecraft_i18n::{tr, tr_const, tr_fmt};
use serde_json::Value;

pub static TOOLS: &[Tool] = &[Tool {
    name: "library_history",
    help: tr_const!("Shows the history of the library items of a project folder: every item with its hash, changed date and number of revisions, or with kind and key the revisions of one item (date, author, front end, command, hash and previous hash); items changed outside the history and lines that could not be read are named in notes"),
    params: &[
        optional("kind", Kind::Str, tr_const!("Only the items of this kind, e.g. part, symbol or title_block")),
        optional("key", Kind::Str, tr_const!("The key of one item (with kind): its revisions")),
    ],
    needs_project: true,
    run: library_history,
}];

fn library_history(s: &mut Session, a: &Args) -> Result<Value, String> {
    let kind = a.str("kind").filter(|k| !k.is_empty());
    let key = a.str("key").filter(|k| !k.is_empty());
    let kinds = library::kinds();
    if let Some(kind) = kind.filter(|k| !kinds.contains(k)) {
        return Err(tr_fmt!("Unknown kind of library item: {} (kinds: {})", kind, kinds.join(", ")));
    }
    let items: Vec<library::Item> = library::items(s.project()?)?.items.into_iter().filter(|i| kind.is_none_or(|k| i.kind == k)).collect();
    let select = match (kind, key) {
        (Some(kind), Some(key)) => Some((kind, key)),
        (None, Some(_)) => return Err(tr("The key of a library item needs its kind").to_string()),
        _ => None,
    };
    history::history_json(s.library_history().as_ref(), &items, select)
}

#[cfg(test)]
mod tests;
