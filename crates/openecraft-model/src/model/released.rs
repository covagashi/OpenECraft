//! The refusal of an edit that would change released pages (see `docs/architecture.md`): which pages,
//! and whether the next revision may unlock them.

use super::Project;
use openecraft_i18n::tr_fmt;
use std::cell::RefCell;

/// An edit that would change pages locked by a release. The pages a subproject holds are listed
/// apart: no revision unlocks them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Refusal {
    /// Ids of the released pages the edit would change, in page order.
    pub pages: Vec<u64>,
    /// Their names.
    pub names: Vec<String>,
    /// Page and subproject of the locked pages the edit would change that a subproject holds.
    pub held: Vec<(String, String)>,
}

thread_local! {
    static LAST: RefCell<Option<(String, Refusal)>> = const { RefCell::new(None) };
}

impl Project {
    /// The subproject that holds the page `id` (it is locked while the subproject is out).
    pub fn subproject_holding(&self, id: u64) -> Option<&str> {
        self.subprojects.children.iter().find(|c| c.out && c.pages.contains(&id)).map(|c| c.name.as_str())
    }
}

impl Refusal {
    /// The refusal for the locked pages among `ids` (an id that is no locked page is left out).
    pub fn of(prj: &Project, ids: impl IntoIterator<Item = u64>) -> Refusal {
        let ids: Vec<u64> = ids.into_iter().collect();
        let mut out = Refusal::default();
        for pg in prj.pages.iter().filter(|p| p.locked && ids.contains(&p.id)) {
            match prj.subproject_holding(pg.id) {
                Some(sub) => out.held.push((pg.name.clone(), sub.to_string())),
                None => {
                    out.pages.push(pg.id);
                    out.names.push(pg.name.clone());
                }
            }
        }
        out
    }

    /// Nothing to refuse: no locked page is touched.
    pub fn is_empty(&self) -> bool {
        self.pages.is_empty() && self.held.is_empty()
    }

    /// The next revision may unlock the pages: no subproject holds one of them.
    pub fn can_start_revision(&self) -> bool {
        self.held.is_empty() && !self.pages.is_empty()
    }

    /// Adds the pages of `other` (the rows of one edit refuse one by one).
    pub fn merge(&mut self, other: Refusal) {
        for (id, name) in other.pages.into_iter().zip(other.names) {
            if !self.pages.contains(&id) {
                self.pages.push(id);
                self.names.push(name);
            }
        }
        for held in other.held {
            if !self.held.contains(&held) {
                self.held.push(held);
            }
        }
    }

    /// The refusal as text, the same wherever it is shown: the editor asks what to do instead of naming a parameter.
    pub fn message(&self) -> String {
        if let Some((page, sub)) = self.held.first() {
            return tr_fmt!("Page {} is out in subproject {}: insert or discard the subproject first", page, sub);
        }
        tr_fmt!("The edit would change the released pages {}: start the next revision to change them", self.names.join(", "))
    }

    /// The refusal as text for the command line and MCP: it names the parameter that says yes.
    pub fn command_message(&self) -> String {
        if !self.can_start_revision() {
            return self.message();
        }
        tr_fmt!("The edit would change the released pages {}: start the next revision (parameter start_revision) to change them", self.names.join(", "))
    }

    /// The message of this refusal, which the host and the session take back with [`take`] to find the
    /// pages. Commands return their errors as texts; this is how the text keeps its type.
    pub fn refuse(self) -> String {
        let message = openecraft_base::error_kind::coded(openecraft_base::error_kind::ErrorKind::Locked, self.message());
        LAST.with(|l| *l.borrow_mut() = Some((message.clone(), self)));
        message
    }
}

/// The refusal that made the error `message` (the one [`Refusal::refuse`] returned last), if any.
pub fn take(message: &str) -> Option<Refusal> {
    LAST.with(|l| l.borrow_mut().take()).filter(|(m, _)| m == message).map(|(_, r)| r)
}

/// Forgets a refusal nobody asked for, before a command runs.
pub fn clear() {
    LAST.with(|l| *l.borrow_mut() = None);
}
