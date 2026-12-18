//! The history of the library items of a project folder (roadmap 3.13 PR 3) and the sync of
//! its library from another folder (PR 4): the tools `library_history` and `sync_library`,
//! defined in `openecraft_api::builtin::library` with the editor's host, which answers alike
//! (`openecraft_core::store::{history, library_sync}`). The items with their hashes are the
//! command `list_library_items` of the plugin `library`.

use super::{Args, Tool};
use crate::session::Session;
use openecraft_api::builtin::library::{HISTORY, SYNC};
use serde_json::Value;

pub static TOOLS: &[Tool] = &[
    Tool { name: HISTORY.name, help: HISTORY.help, params: HISTORY.params, needs_project: true, run: library_history },
    Tool { name: SYNC.name, help: SYNC.help, params: SYNC.params, needs_project: true, run: sync_library },
];

fn library_history(s: &mut Session, a: &Args) -> Result<Value, String> {
    openecraft_api::builtin::library::history(s.project()?, s.library_history().as_ref(), a)
}

fn sync_library(s: &mut Session, a: &Args) -> Result<Value, String> {
    let folder = s.folder();
    let outcome = openecraft_api::builtin::library::sync(&openecraft_core::fsys::Native, s.project()?, folder.as_deref(), a)?;
    if let Some((next, notes)) = outcome.taken {
        // The notes before the take: the write of the folder that follows the tool records them.
        s.writer.note_sync(notes);
        let made = super::edit_copy(s, SYNC.name, |prj| {
            *prj = next;
            Ok(())
        });
        if made.is_err() {
            s.writer.note_sync(Vec::new());
        }
        made?;
    }
    Ok(outcome.answer)
}

#[cfg(test)]
mod tests;
