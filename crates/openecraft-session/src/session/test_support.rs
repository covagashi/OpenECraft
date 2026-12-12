//! The setup of the tests of the session and of the crates above it (feature `test-support`): writes to the open
//! project that are recorded as typed ops, as `Ctx::edit` records a core function. Never compiled into an application;
//! the write guard of the conventions tests counts every use outside a test.

use super::{Prj, Session};
use openecraft_core::engine::Op;
use openecraft_core::model::Project;

impl Prj {
    /// The setup of a test: writes to the project in place, and what the write changed becomes typed
    /// ops kept open for the next commit when the guard is dropped (`engine::diff` against a copy taken
    /// now, as `Ctx::edit` does). Only tests may use it (the write guard of the conventions tests).
    pub fn test_edit(&mut self) -> TestEdit<'_> {
        let before = self.project.clone();
        TestEdit { prj: self, before }
    }
}

/// A write of a test to the open project ([`Prj::test_edit`]): readable and writable as the project; dropped, it
/// records what changed as open typed ops.
pub struct TestEdit<'a> {
    prj: &'a mut Prj,
    before: Project,
}

impl std::ops::Deref for TestEdit<'_> {
    type Target = Project;
    fn deref(&self) -> &Project {
        &self.prj.project
    }
}

impl std::ops::DerefMut for TestEdit<'_> {
    fn deref_mut(&mut self) -> &mut Project {
        &mut self.prj.project
    }
}

impl Drop for TestEdit<'_> {
    fn drop(&mut self) {
        let ops = openecraft_core::engine::diff(&self.before, &self.prj.project);
        if ops.is_empty() {
            return;
        }
        self.prj.writes += 1;
        self.prj.changed();
        ops.into_iter().for_each(|op| self.prj.open_op(Op::Typed(op)));
    }
}

impl Session {
    /// The setup of a test: changes the project by `f` and commits it at once as one undo step named `command`,
    /// recorded as coming from `origin`; what `f` changed is recorded as typed ops ([`Prj::test_edit`]).
    pub fn edit<R>(&mut self, origin: openecraft_core::engine::Origin, command: &str, f: impl FnOnce(&mut Project) -> R) -> R {
        let r = f(&mut self.prj.test_edit());
        let before = std::mem::replace(&mut self.history.origin, origin);
        self.commit_as(true, command);
        self.history.origin = before;
        r
    }
}
