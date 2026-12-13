use super::*;
use crate::page_views::{self, Place, Target};
use crate::projects::MAIN;
pub(crate) use openecraft_panes::app::page_views_ui::*;

impl App {
    /// The page pane worked in.
    pub(super) fn page_pane_id(&self) -> Pane {
        page_views::pane(self.views.state.focus)
    }

    /// The page panes open in the workspace shown: docked, floating or in a window.
    fn open_views(&self) -> Vec<u32> {
        let mut panes = crate::dock::panes(&self.dock);
        panes.extend(self.floating.iter().copied());
        panes.extend(self.shell.windows.panes());
        let mut open: Vec<u32> = panes.into_iter().filter_map(page_views::view_of).collect();
        open.sort_unstable();
        open.dedup();
        open
    }

    /// Every number of a page pane in use: open, waiting, or in another workspace.
    fn taken_views(&self) -> Vec<u32> {
        let mut taken = self.open_views();
        taken.extend(self.views.slots.iter().map(|s| s.view));
        taken.extend(self.views.stored.iter().map(|s| s.0));
        let others = self.docks.values().flat_map(crate::dock::panes).chain(self.shell.sides.window_panes());
        taken.extend(others.filter_map(page_views::view_of));
        taken
    }

    /// The name of the page that page pane `n` shows, for its tab (none while another
    /// project is in front).
    pub(super) fn view_page_name(&self, n: u32) -> String {
        if self.current != MAIN {
            return String::new();
        }
        let id = if n == self.views.state.focus { self.page_id() } else { self.views.slots.iter().find(|s| s.view == n).map(|s| s.page).or_else(|| self.page_id()) };
        id.and_then(|id| self.session.prj.pages.iter().find(|p| p.id == id)).map(structure::page_full_name).unwrap_or_default()
    }

    /// The id of the page worked in (None without pages).
    pub(super) fn page_id(&self) -> Option<u64> {
        self.session.prj.pages.get(self.session.page).map(|p| p.id)
    }

    fn page_index(&self, id: u64) -> Option<usize> {
        self.session.prj.pages.iter().position(|p| p.id == id)
    }

    /// The waiting state of page pane `n`; a page pane drawn for the first time shows
    /// the page it had when the editor was closed, or the page worked in.
    fn take_slot(&mut self, n: u32) -> Slot {
        if let Some(i) = self.views.slots.iter().position(|s| s.view == n) {
            return self.views.slots.remove(i);
        }
        let stored = self.views.stored.iter().find(|s| s.0 == n).map(|s| s.1).filter(|id| self.page_index(*id).is_some());
        let page = stored.or_else(|| self.page_id()).unwrap_or_default();
        Slot { view: n, page, editor: self.editor.for_second_page(), tabs: vec![page] }
    }

    /// Page pane `n` is put into `session.page`, `editor` and `page_tabs`; the one there
    /// waits. `worked_in`: it is the one worked in from now on (a press into it), and
    /// takes over the tool and the settings; otherwise it is only drawn.
    fn swap_view(&mut self, n: u32, worked_in: bool) {
        let from = self.views.state.focus;
        if self.current != MAIN || n == from {
            if worked_in && n == from {
                self.views.state.focus(n);
            }
            return;
        }
        let mut slot = self.take_slot(n);
        let page = self.page_id();
        std::mem::swap(&mut self.editor, &mut slot.editor);
        std::mem::swap(&mut self.page_tabs, &mut slot.tabs);
        // A page deleted meanwhile: the page pane shows the page of the one before.
        if let Some(i) = self.page_index(slot.page) {
            self.session.page = i;
        }
        if worked_in {
            slot.editor.hand_over(&mut self.editor);
            self.views.state.focus(n);
            self.views.jumped = None;
        } else {
            self.views.state.focus = n;
        }
        slot.view = from;
        slot.page = page.unwrap_or(slot.page);
        self.views.slots.push(slot);
    }

    /// Before page pane `pane` is drawn: puts it in place of the one worked in; `pressed`:
    /// a press went into it, so it is the one worked in from now on. The page pane to put
    /// back after it is drawn (`leave_page_view`).
    pub(super) fn enter_page_view(&mut self, pane: Pane, pressed: bool) -> Option<u32> {
        let n = page_views::view_of(pane)?;
        let focus = self.views.state.focus;
        if self.current != MAIN || n == focus {
            if pressed {
                self.views.jumped = None;
            }
            self.editor.linked = self.probed_on_page();
            return None;
        }
        let (page, selection) = (self.session.page, self.editor.selection.clone());
        self.swap_view(n, pressed);
        self.editor.linked = self.probed_on_page();
        if pressed {
            return None;
        }
        // The keys go to the page pane worked in; this one marks its devices.
        self.editor.keys_active = false;
        if self.shell.highlight_device {
            self.editor.linked.extend(openecraft_core::cross_select::same_devices(&self.session.prj, page, &selection, self.session.page));
        }
        Some(focus)
    }

    /// After a page pane is drawn: the page pane worked in is back in place.
    pub(super) fn leave_page_view(&mut self, back: Option<u32>) {
        match back {
            Some(focus) => self.swap_view(focus, false),
            // The page pane worked in changed its own view: View back is its own again.
            None if self.editor.take_view_moved() => self.views.jumped = None,
            None => {}
        }
    }

    /// The page pane worked in is open; otherwise the page is the one worked in (its
    /// second page was closed or is in another workspace).
    pub(super) fn views_frame(&mut self) {
        let focus = self.views.state.focus;
        if self.current == MAIN && focus != 0 && !self.open_views().contains(&focus) {
            self.swap_view(0, true);
        }
    }

    /// Another project replaces the main one: its page ids mean nothing there.
    pub(super) fn views_reset(&mut self) {
        if self.current != MAIN {
            return;
        }
        self.swap_view(0, true);
        self.views.jumped = None;
        for s in std::mem::take(&mut self.views.slots) {
            self.views.state.forget(s.view);
        }
        self.views.state.set_frozen(0, false);
    }

    /// The pages of the second pages, kept for the next start.
    pub(super) fn views_to_store(&self) -> Vec<(u32, u64)> {
        let mut pages: Vec<(u32, u64)> = self.views.slots.iter().filter(|s| s.view != 0).map(|s| (s.view, s.page)).collect();
        if let (n @ 1.., Some(id)) = (self.views.state.focus, self.page_id()) {
            pages.push((n, id));
        }
        for s in &self.views.stored {
            if !pages.iter().any(|p| p.0 == s.0) {
                pages.push(*s);
            }
        }
        pages.sort_unstable();
        pages
    }

    /// Opens page `page` (id) in a second page beside the page pane worked in, below it
    /// or in a window of its own; its number. The page pane worked in stays.
    pub(super) fn open_second_page(&mut self, place: Place, page: u64) -> Option<u32> {
        if self.current != MAIN || self.closed || self.page_index(page).is_none() {
            return None;
        }
        let n = page_views::next(&self.taken_views());
        if self.in_dock {
            self.deferred.push(Deferred::SecondPage(place, page));
            return Some(n);
        }
        self.views.slots.push(Slot { view: n, page, editor: self.editor.for_second_page(), tabs: vec![page] });
        let pane = Pane::PageView(n);
        let anchor = self.page_pane_id();
        let doc = self.active_doc;
        match place {
            Place::Window if self.own_windows => {
                if let Some(id) = self.shell.windows.open(&mut self.dock, pane) {
                    self.raise_window = Some(id);
                }
            }
            _ => {
                let dir = if place == Place::Below { egui_tiles::LinearDir::Vertical } else { egui_tiles::LinearDir::Horizontal };
                let tree = match self.shell.windows.find(anchor) {
                    Some(id) => self.shell.windows.get_mut(id).map(|w| &mut w.tree),
                    None => Some(&mut self.dock),
                };
                if !tree.is_some_and(|t| crate::dock::split_beside(t, anchor, pane, dir)) {
                    self.show_pane(pane);
                }
            }
        }
        self.active_doc = doc;
        Some(n)
    }

    /// The commands of the ribbon: the page worked in as a second page.
    pub(super) fn second_page_command(&mut self, place: Place) {
        if let Some(page) = self.page_id() {
            self.open_second_page(place, page);
        }
    }

    pub(super) fn page_frozen(&self) -> bool {
        self.views.state.is_frozen(self.views.state.focus)
    }

    /// Freeze page: the page pane worked in keeps its page.
    pub(super) fn toggle_freeze(&mut self) {
        let focus = self.views.state.focus;
        let on = !self.views.state.is_frozen(focus);
        self.views.state.set_frozen(focus, on);
    }

    /// Shows item `id` (0: the page only) of page `page`, with the items `select`
    /// selected: a cross reference, Go to, a message, a result found. It opens in the
    /// page pane worked in; one that is frozen sends it to another page pane, opening a
    /// second page if there is none.
    pub(super) fn jump(&mut self, page: usize, id: u64, select: Vec<u64>) {
        if page >= self.session.prj.pages.len() {
            return;
        }
        if self.in_dock {
            self.deferred.push(if select.is_empty() { Deferred::Goto(page, id) } else { Deferred::Select(page, select) });
            return;
        }
        let target = if self.current == MAIN && !self.closed { self.views.state.jump_target(&self.open_views()) } else { Target::Here };
        let pid = self.session.prj.pages[page].id;
        let view = match target {
            Target::Here => None,
            Target::View(n) => Some(n),
            Target::New => self.open_second_page(Place::Right, pid),
        };
        self.views.jumped = view.filter(|n| *n != self.views.state.focus);
        match view {
            Some(n) if n != self.views.state.focus => {
                // The page pane that receives the page goes to the window marked as main
                // working window; the frozen one stays where it is.
                let pane = page_views::pane(n);
                if self.shell.windows.page_to_main(&mut self.dock, pane) {
                    self.floating.retain(|p| *p != pane);
                }
                self.show_in_view(n, page, id, select);
            }
            _ => {
                self.goto_page(page, id);
                self.editor.selection.extend(select);
            }
        }
    }

    /// Shows item `id` of page `page` in the waiting page pane `n`; the page pane worked
    /// in stays the one worked in.
    fn show_in_view(&mut self, n: u32, page: usize, id: u64, select: Vec<u64>) {
        let mut slot = self.take_slot(n);
        slot.turn_to(self.session.prj.pages[page].id);
        slot.editor.show_item(&self.session.prj, page, id);
        slot.editor.selection.extend(select);
        self.views.slots.push(slot);
        let doc = self.active_doc;
        self.show_pane(page_views::pane(n));
        self.active_doc = doc;
    }

    /// The page pane View back and View forward act on when it is not the one worked
    /// in: the one that took the last jump of the frozen page pane worked in.
    pub(super) fn stepped_view(&self) -> Option<u32> {
        let open = |n: &u32| self.open_views().contains(n) && self.views.slots.iter().any(|s| s.view == *n);
        self.views.jumped.filter(|n| self.current == MAIN && *n != self.views.state.focus && open(n))
    }

    /// View back (`forward`: View forward) can go somewhere in the page pane it acts on.
    pub(super) fn can_step_view(&self, forward: bool) -> bool {
        let editor = self.stepped_view().and_then(|n| self.views.slots.iter().find(|s| s.view == n)).map_or(&self.editor, |s| &s.editor);
        editor.can_step_view(&self.session.prj, forward)
    }

    /// View back (`forward`: View forward) in the page pane it acts on; a view of another
    /// page turns that pane to it.
    pub(super) fn step_view(&mut self, forward: bool) {
        let Some(n) = self.stepped_view() else {
            if let Some(to) = self.editor.step_view(&self.session.prj, forward).filter(|to| *to != self.session.page) {
                self.turn_page(to, 0);
            }
            return;
        };
        let mut slot = self.take_slot(n);
        if let Some(to) = slot.editor.step_view(&self.session.prj, forward) {
            let id = self.session.prj.pages[to].id;
            if id != slot.page {
                slot.editor.show_item(&self.session.prj, to, 0);
            }
            slot.turn_to(id);
        }
        self.views.slots.push(slot);
        let doc = self.active_doc;
        self.show_pane(page_views::pane(n));
        self.active_doc = doc;
    }
}

#[cfg(test)]
mod tests;
