//! The navigator tabs: pages, devices, connections, cables, layers, check, review,
//! unplaced functions, strips / plugs and PLC (each a docked pane).

use super::*;

/// What a row of the page list asks for.
pub enum PageAction {
    None,
    Goto(usize),
    Properties(usize),
    Lock(openecraft_core::collab::Target, bool),
    Table,
    Section(sections_ui::SectionAction),
    /// A page command on this page (new page after it, delete, renumber).
    Run(usize, crate::commands::Cmd),
    /// Copies the page into another open project.
    CopyTo(usize, u32),
    /// Ctrl+click (`false`) or Shift+click (`true`) on a page: marks it with others.
    Mark(usize, bool),
}

impl PageAction {
    pub fn or(self, other: PageAction) -> PageAction {
        match self {
            PageAction::None => other,
            a => a,
        }
    }
}

/// The devices of the levels of the structure tree, each with the levels below it.
pub fn device_nodes(ui: &mut egui::Ui, nodes: &[openecraft_view::Node<&String>], device: &mut dyn FnMut(&mut egui::Ui, &String)) {
    for node in nodes {
        let title = if node.structure.is_empty() { tr("(no structure)").to_string() } else { node.title.clone() };
        openecraft_ui::tree::node(ui, egui::CollapsingHeader::new(RichText::new(title).strong()).default_open(true), ("structure", node.structure.as_str()), |ui| {
            for tag in &node.items {
                device(ui, tag);
            }
            device_nodes(ui, &node.children, device);
        });
    }
}

/// The pages marked in the page list (Ctrl+click, Shift+click), by their places: copied
/// and duplicated together. They hold for one state of the page list, its `stamp` (the
/// project and the order of its pages, [`PageMarks::stamp`]), and are forgotten when it
/// changes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PageMarks {
    marked: std::collections::BTreeSet<usize>,
    stamp: u64,
}

impl PageMarks {
    /// The state of the page list the marks hold for: the project (`project`, its open
    /// window and file) and its pages in their order.
    pub fn stamp(project: impl std::hash::Hash, prj: &Project) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        project.hash(&mut h);
        prj.pages.len().hash(&mut h);
        for pg in &prj.pages {
            (pg.id, &pg.name, &pg.description, pg.section).hash(&mut h);
        }
        h.finish()
    }

    /// Forgets the marks when the page list is no longer in the state `stamp`.
    pub fn follow(&mut self, stamp: u64) {
        if self.stamp != stamp {
            self.marked.clear();
            self.stamp = stamp;
        }
    }

    /// A click on page `i`, `current` shown, the rows shown in the order `rows`: Ctrl
    /// marks or unmarks it (the current page is marked with the first), Shift marks the
    /// rows from the current page's to it, a plain click forgets the marks.
    pub fn click(&mut self, i: usize, current: usize, stamp: u64, rows: &[usize], ctrl: bool, shift: bool) {
        self.follow(stamp);
        if shift {
            let at = |p: usize| rows.iter().position(|&r| r == p);
            self.marked = match (at(current), at(i)) {
                (Some(a), Some(b)) => rows[a.min(b)..=a.max(b)].iter().copied().collect(),
                _ => [i].into(),
            };
        } else if ctrl {
            if self.marked.is_empty() {
                self.marked.insert(current);
            }
            if !self.marked.remove(&i) {
                self.marked.insert(i);
            }
        } else {
            self.marked.clear();
        }
    }

    /// Whether page `i` is marked (after [`PageMarks::follow`]).
    pub fn is_marked(&self, i: usize) -> bool {
        self.marked.contains(&i)
    }

    /// The pages chosen in the state `stamp` of `count` pages: those marked, else the page
    /// `current`.
    pub fn chosen(&self, current: usize, count: usize, stamp: u64) -> Vec<usize> {
        let marked: Vec<usize> = self.marked.iter().copied().filter(|&i| self.stamp == stamp && i < count).collect();
        match (marked.is_empty(), current < count) {
            (false, _) => marked,
            (true, true) => vec![current],
            (true, false) => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests;
