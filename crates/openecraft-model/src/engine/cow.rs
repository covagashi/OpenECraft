//! The project of a view that is drawn every frame and may write it (the page editor, the panel
//! layout): read where it lies, copied at its first write, so that a frame that writes nothing
//! copies and compares nothing, and one that writes gives its change as typed ops
//! ([`CopyOnWrite::ops`]) for the front end to apply as an edit.

use crate::model::Project;

use super::ctx::{diff, diff_pages};
use super::object::TypedOp;

pub struct CopyOnWrite<'a> {
    base: Base<'a>,
    /// The copy: equal to the project read until written.
    copy: Option<Box<Project>>,
    written: Written,
}

enum Base<'a> {
    Read(&'a Project),
    /// A front end that still writes the project in place: writes go to it.
    Write(&'a mut Project),
}

/// What was written to the copy.
#[derive(Clone, Copy, PartialEq)]
enum Written {
    Nothing,
    /// The page of this index alone (and the fields beside the pages, such as the id counter).
    Page(usize),
    Anything,
}

impl<'a> CopyOnWrite<'a> {
    /// Reads `prj`; the first write copies it.
    pub fn new(prj: &'a Project) -> CopyOnWrite<'a> {
        CopyOnWrite { base: Base::Read(prj), copy: None, written: Written::Nothing }
    }

    /// Reads `prj` with `copy`, a copy of it kept from an earlier frame ([`CopyOnWrite::into_copy`]), so
    /// that a write copies nothing; the caller makes sure that `copy` is still equal to `prj`.
    pub fn with_copy(prj: &'a Project, copy: Option<Box<Project>>) -> CopyOnWrite<'a> {
        CopyOnWrite { base: Base::Read(prj), copy, written: Written::Nothing }
    }

    /// Writes go to `prj` itself, with no copy and no ops: for a caller that hands the view a
    /// project it writes in place.
    pub fn direct(prj: &'a mut Project) -> CopyOnWrite<'a> {
        CopyOnWrite { base: Base::Write(prj), copy: None, written: Written::Nothing }
    }

    /// The project to write anything in: the copy, made now when there is none.
    pub fn write(&mut self) -> &mut Project {
        self.written = Written::Anything;
        self.copy_mut()
    }

    /// The project to write the page of index `page` in, and the fields beside the pages: its ops are
    /// found by comparing that page alone ([`diff_pages`]). A write of another page is a mistake: its
    /// ops miss it, which the assertion of [`diff_pages`] reports in debug and test builds only.
    pub fn write_page(&mut self, page: usize) -> &mut Project {
        self.written = match self.written {
            Written::Nothing => Written::Page(page),
            Written::Page(p) if p == page => Written::Page(page),
            _ => Written::Anything,
        };
        self.copy_mut()
    }

    fn copy_mut(&mut self) -> &mut Project {
        match &mut self.base {
            Base::Write(prj) => prj,
            Base::Read(prj) => self.copy.get_or_insert_with(|| Box::new(Project::clone(prj))),
        }
    }

    /// Whether the copy was written (always false for [`CopyOnWrite::direct`]).
    pub fn written(&self) -> bool {
        self.copy.is_some() && self.written != Written::Nothing
    }

    /// The typed ops from the project read to the copy written ([`diff`], or [`diff_pages`] of the page
    /// written alone); none when nothing was written or the writes changed nothing.
    pub fn ops(&self) -> Vec<TypedOp> {
        match (&self.base, &self.copy, self.written) {
            (Base::Read(_), _, Written::Nothing) | (Base::Write(_), ..) | (_, None, _) => Vec::new(),
            // Pages are compared by id: where the id repeats (old projects) the project is compared whole.
            (Base::Read(prj), Some(copy), Written::Page(i)) => match prj.pages.get(i).map(|pg| pg.id) {
                Some(id) if [*prj, &**copy].iter().all(|p| p.pages.iter().filter(|pg| pg.id == id).count() == 1) => diff_pages(prj, copy, &[id]),
                _ => diff(prj, copy),
            },
            (Base::Read(prj), Some(copy), Written::Anything) => diff(prj, copy),
        }
    }

    /// The copy, to read the next frame with ([`CopyOnWrite::with_copy`]) once the ops are applied.
    pub fn into_copy(self) -> Option<Box<Project>> {
        // The values given automatically are marks of the ops now: the next frame gives its own.
        self.copy.map(|mut copy| {
            copy.numbering.given.clear();
            copy
        })
    }
}

impl std::ops::Deref for CopyOnWrite<'_> {
    type Target = Project;
    fn deref(&self) -> &Project {
        match (&self.base, &self.copy) {
            (Base::Write(prj), _) => prj,
            (_, Some(copy)) => copy,
            (Base::Read(prj), None) => prj,
        }
    }
}

#[cfg(test)]
mod tests;
