use super::*;
use crate::panel_ui::View;
use openecraft_core::cross_select::{self, LayoutPick};
use std::collections::BTreeSet;
pub(crate) use openecraft_panes::app::cross_select_ui::*;

impl App {
    /// The page shown (its id) and what is selected on it.
    fn page_selection(&self) -> PageSelection {
        let id = self.session.prj.pages.get(self.session.page).map_or(0, |p| p.id);
        (id, self.editor.selection.iter().copied().collect())
    }

    /// What the selection of the page is in the panel layout, worked out again when the
    /// selection or the analysis changed.
    pub(super) fn page_pick(&mut self) -> LayoutPick {
        let key = (self.page_selection(), self.session.analysis.id);
        if let Some((k, pick)) = &self.cross.page_pick {
            if *k == key {
                return pick.clone();
            }
        }
        let pick = cross_select::in_layout(&self.session.prj, &self.session.analysis, self.session.page, &self.editor.selection);
        self.cross.page_pick = Some((key, pick.clone()));
        pick
    }

    /// The selection of the page has a counterpart in the panel layout (as last worked
    /// out by [`App::page_pick`]).
    pub(super) fn page_pick_shown(&self) -> bool {
        self.cross.page_pick.as_ref().is_some_and(|(_, p)| !p.is_empty())
    }

    /// The layout view in front: where it is seen (beside the page, in a window of its
    /// own), otherwise in the panel layout workspace.
    pub(super) fn bring_layout_view(&mut self) {
        if crate::dock::find(&self.dock, Pane::LayoutView).is_none() && self.shell.windows.find(Pane::LayoutView).is_none() {
            self.set_workspace(Workspace::Panel);
        }
        self.show_pane(Pane::LayoutView);
    }

    /// Show in panel layout / Show in 3D view: what is selected on the page.
    pub(super) fn show_selection_in_layout(&mut self, three_d: bool) {
        let pick = self.page_pick();
        if self.panel_ui.show_pick(&self.session.prj, &self.session.analysis, &pick, three_d) {
            self.bring_layout_view();
            self.cross_in_step();
        }
    }

    /// Show in schematic: what is selected in the panel layout, on the current page if
    /// it is there, otherwise on the page of its main function.
    pub(super) fn show_selection_in_schematic(&mut self, ctx: &egui::Context) {
        let pick = self.panel_ui.pick();
        let found = cross_select::in_schematic(&self.session.prj, &self.session.analysis, &pick, self.session.page);
        match cross_select::on_one_page(&found, self.session.page) {
            Some((page, ids)) => self.goto_items(page, ids),
            None => self.notify(ctx, tr("Not in the schematic").to_string()),
        }
    }

    /// Delete completely: the selection of the panel layout while it is the document
    /// worked in, otherwise the one of the page (its devices with their functions on
    /// all pages and their places; the other items of the page as Delete does).
    pub(super) fn delete_completely(&mut self, ctx: &egui::Context) {
        self.delete_completely_in(ctx, self.active_doc == Pane::LayoutView);
    }

    /// The context menus of the layout and the 3D view only ask for Delete completely; the deletion is the one of the
    /// command, for the panel layout.
    pub(super) fn run_delete_request(&mut self, ctx: &egui::Context) {
        if self.panel_ui.take_delete_request() {
            self.delete_completely_in(ctx, true);
        }
    }

    /// [`App::delete_completely`] for the panel layout (`layout`) or the page.
    fn delete_completely_in(&mut self, ctx: &egui::Context, layout: bool) {
        let step = if layout {
            self.panel_ui.completely_selected(&self.session.prj).map(Step::Layout)
        } else {
            let page = self.session.page;
            Some(Step::Page {
                page,
                id: self.session.prj.pages.get(page).map_or(0, |p| p.id),
                selected: self.editor.selection.iter().copied().collect(),
                items: self.editor.items(&self.session.prj, page),
                editable: self.page_editable(),
            })
        };
        // Without an enclosure in the layout there is nothing to delete and nothing to clear.
        let Some(step) = step else { return self.notify(ctx, crate::panel_ui::PanelUi::deleted_text(Default::default())) };
        let on_layout = matches!(step, Step::Layout(_));
        match delete_step(&mut self.session, step) {
            Ok(done) => {
                if on_layout {
                    self.panel_ui.deleted_completely(done);
                } else {
                    self.editor.selection.clear();
                }
                self.notify(ctx, crate::panel_ui::PanelUi::deleted_text(done));
            }
            Err(e) => self.notify(ctx, e),
        }
    }

    /// Shows page `page` with the items `ids` selected, the first one in the middle (in
    /// a second page while the page worked in is frozen).
    pub(super) fn goto_items(&mut self, page: usize, ids: Vec<u64>) {
        if self.in_dock {
            self.deferred.push(Deferred::Select(page, ids));
            return;
        }
        self.jump(page, ids.first().copied().unwrap_or(0), ids);
        self.cross_in_step();
    }

    /// The selections as they are now count as in step: what Show in … selected in the
    /// other view does not come back to the view it was asked in.
    fn cross_in_step(&mut self) {
        if self.cross.last.is_some() {
            self.cross.last = Some((self.page_selection(), self.panel_ui.pick()));
        }
    }

    /// A double-click on the page that would open the properties: shows the selection in
    /// the panel layout instead where the user chose it (and it is placed there).
    pub(super) fn double_click_shows_layout(&mut self, ctx: &egui::Context) -> bool {
        if !self.shell.double_click_other || self.page_pick().is_empty() {
            return false;
        }
        let cmd = if self.panel_ui.view == View::ThreeD { Cmd::ShowIn3d } else { Cmd::ShowInLayout };
        self.run(ctx, cmd);
        true
    }

    /// A line of the bill of materials was clicked: its device is the probed one, shown
    /// in the page, the layout and the 3D view.
    pub(super) fn probe_bom_line(&mut self, line: usize) {
        let bom = openecraft_integration::integration::bom(&self.session.prj, &self.session.analysis);
        self.session.probe.from_bom(&self.session.prj, &bom, line);
        self.show_probe();
    }

    /// A PLC point was clicked: it is the probed function.
    pub(super) fn probe_plc_point(&mut self, point: &openecraft_core::plc::Point) {
        self.session.probe.from_plc(point);
        self.show_probe();
    }

    /// Selects the probed device in the page and the panel layout (and so its 3D view).
    fn show_probe(&mut self) {
        let shown = self.session.probe.shown(&self.session.prj, &self.session.analysis, self.session.page, &[], &[]);
        if let Some((page, ids)) = cross_select::on_one_page(&shown.schematic, self.session.page) {
            self.goto_items(page, ids);
        }
        if !shown.layout.is_empty() && self.panel_ui.show_pick(&self.session.prj, &self.session.analysis, &shown.layout, false) {
            self.cross_in_step();
        }
        // What was just selected is not a change of the user's to probe from.
        self.cross.probe_seen = Some((self.page_selection(), self.panel_ui.pick()));
    }

    /// The symbols drawn highlighted on the page shown: those of the probed function, with
    /// View › Highlight device the other ones of its device too (the coil selected, its
    /// contacts on every page).
    pub(super) fn probed_on_page(&self) -> BTreeSet<u64> {
        self.session.probe.on_page(&self.session.prj, self.session.page, self.shell.highlight_device)
    }

    /// The device marked in the device tree: the one selected on the page, otherwise the
    /// one selected in another view.
    pub(super) fn tree_tag(&self) -> Option<String> {
        self.selected_tag().or_else(|| self.session.probe.tag.clone())
    }

    /// At the end of a frame: the probe was taken from the selections after the views were
    /// drawn, so a changed one is drawn highlighted by one more frame.
    pub(super) fn probe_repaint(&mut self, ctx: &egui::Context) {
        let drawn = (self.session.probe.clone(), self.shell.highlight_device, self.session.analysis.id);
        if self.cross.probe_drawn != drawn {
            self.panel_ui.linked = self.session.probe.on_layout(&self.session.prj, self.shell.highlight_device);
            self.cross.probe_drawn = drawn;
            ctx.request_repaint();
        }
    }

    /// The probe follows the selection of the page and of the layout, whatever the mode.
    fn probe_frame(&mut self) {
        if self.closed {
            self.cross.probe_seen = None;
            return;
        }
        let page = self.page_selection();
        let layout = self.panel_ui.pick();
        match changed(self.cross.probe_seen.as_ref(), &page, &layout) {
            Changed::Page => self.session.probe.from_schematic(&self.session.prj, self.session.page, &self.editor.selection),
            Changed::Layout => self.session.probe.from_layout(&self.session.prj, &layout),
            Changed::Nothing => {}
        }
        self.cross.probe_seen = Some((page, layout));
    }

    /// After the panes: what was deleted is taken out of the selection of the panel
    /// layout, and in Cross-select mode the selection that changed is taken over by the
    /// other view.
    pub(super) fn cross_select_frame(&mut self) {
        if self.cross.rev != self.session.history.rev {
            self.cross.rev = self.session.history.rev;
            self.panel_ui.drop_missing(&self.session.prj, &self.session.analysis);
        }
        self.probe_frame();
        if !self.shell.cross_select || self.closed {
            self.cross.last = None;
            return;
        }
        // Not while something is being drawn, dragged or moved.
        if self.editor.busy() || self.panel_ui.busy() {
            return;
        }
        let page = self.page_selection();
        let layout = self.panel_ui.pick();
        match changed(self.cross.last.as_ref(), &page, &layout) {
            Changed::Page => {
                let pick = self.page_pick();
                self.panel_ui.cross_select(&self.session.prj, &self.session.analysis, &pick);
            }
            Changed::Layout => {
                let found = cross_select::in_schematic(&self.session.prj, &self.session.analysis, &layout, self.session.page);
                match cross_select::on_one_page(&found, self.session.page) {
                    Some((pi, ids)) => {
                        let other = pi != self.session.page;
                        self.session.page = pi;
                        self.editor.select_items(&self.session.prj, pi, &ids, other);
                    }
                    None => self.editor.selection.clear(),
                }
            }
            Changed::Nothing => {}
        }
        self.cross.last = Some((self.page_selection(), self.panel_ui.pick()));
        // What the mode just selected is not a change of the user's to probe from.
        self.cross.probe_seen = self.cross.last.clone();
    }
}

#[cfg(test)]
mod tests;
