//! Protection of objects and devices (roadmap 2.36, AG-18 in `docs/architecture/properties.md`):
//! a protected object (a page, a function, a structure identifier) cannot be edited or
//! deleted; a protected device keeps its parts and its functions cannot be deleted. Each
//! protection has a source, so a state change can set and clear its own and never the
//! user's. [`refused`] is the guard at the commit points (`Plugins::run_txn`, `Session::commit`).

use super::{Project, SymbolInst};
use openecraft_i18n::tr_fmt;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The command that alone changes the protections.
pub const SET_PROTECTION: &str = "set_protection";

/// Who set a protection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    #[default]
    Manual,
    Automatic,
    #[serde(other)]
    Unknown,
}

/// The protected objects and devices of a project, by id.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Protections {
    /// Pages, functions (symbols) and structure identifier rows.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub objects: BTreeMap<u64, Source>,
    /// Devices by hidden id (`Project::names`).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub devices: BTreeMap<u64, Source>,
}

impl Protections {
    pub fn is_empty(&self) -> bool {
        self.objects.is_empty() && self.devices.is_empty()
    }
}

/// Why the step from `before` to `after`, made by `command`, is refused; `None` when it may be committed.
/// A protected page or function must stay as it was (a page with all it holds), a protected device keeps
/// its parts and every function it has; only [`SET_PROTECTION`] changes the protections. The refusal is of the
/// kind `locked` (`openecraft_base::error_kind`).
pub fn refused(before: &Project, after: &Project, command: &str) -> Option<String> {
    use openecraft_base::error_kind::{coded, ErrorKind};
    reason(before, after, command).map(|r| coded(ErrorKind::Locked, r))
}

// shortcut: a scan of the symbols per protected object, fine for a few hundred; index by id when projects protect thousands.
fn reason(before: &Project, after: &Project, command: &str) -> Option<String> {
    if before.protection != after.protection && command != SET_PROTECTION {
        return Some(tr_fmt!("Only the command {} changes what is protected", SET_PROTECTION));
    }
    let pr = &before.protection;
    for &id in pr.objects.keys() {
        let same = match before.pages.iter().find(|pg| pg.id == id) {
            Some(pg) => after.pages.iter().any(|a| a.id == id && a == pg),
            None => match symbol(before, id) {
                Some(s) => symbol(after, id) == Some(s),
                None => true,
            },
        };
        if !same {
            return Some(refusal(before, id));
        }
    }
    for &id in pr.devices.keys() {
        let Some(tag) = before.names.tag_of(id) else { continue };
        let parts = |p: &Project| p.names.tag_of(id).and_then(|t| p.devices.get(t)).map(|d| d.parts.clone()).unwrap_or_default();
        let functions_kept = before.pages.iter().flat_map(|pg| &pg.symbols).filter(|s| !s.is_placement() && s.device.id() == Some(id)).all(|s| symbol(after, s.id).is_some_and(|a| a.device.id() == Some(id)));
        if parts(before) != parts(after) || !functions_kept {
            return Some(tr_fmt!("Device {} is protected: its parts cannot be changed and its functions cannot be deleted", tag));
        }
    }
    None
}

fn symbol(prj: &Project, id: u64) -> Option<&SymbolInst> {
    prj.pages.iter().flat_map(|pg| &pg.symbols).find(|s| s.id == id)
}

/// Why a change of the protected object `id` is refused: a page named by its name, a function by its device, else by its id
/// (one sentence each, so that the translations agree with the object).
fn refusal(prj: &Project, id: u64) -> String {
    if let Some(pg) = prj.pages.iter().find(|pg| pg.id == id) {
        return tr_fmt!("Page {} is protected: remove its protection to change or delete it", pg.name);
    }
    match symbol(prj, id).and_then(|s| s.device.id()).and_then(|d| prj.names.tag_of(d)) {
        Some(tag) => tr_fmt!("A function of {} is protected: remove its protection to change or delete it", tag),
        None => tr_fmt!("Object {} is protected: remove its protection to change or delete it", id),
    }
}

#[cfg(test)]
mod tests;
