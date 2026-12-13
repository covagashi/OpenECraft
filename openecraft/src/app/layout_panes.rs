use openecraft_core::production::SheetExt;
use super::*;

impl App {
    /// Before the panes are drawn: the assistants mark what is done in the 3D view.
    pub(super) fn layout_frame(&mut self) {
        let workshop = self.pane_shown(Pane::WiringChecklist) || self.pane_shown(Pane::WiringWorkbench);
        if !workshop {
            self.panel_ui.done_wires.clear();
            self.panel_ui.done_items.clear();
        } else if self.mounting_ui.active {
            self.panel_ui.done_wires.clear();
            self.mounting_ui.sync(&self.session.prj, &mut self.panel_ui);
        } else {
            self.panel_ui.selection.clear();
            self.panel_ui.done_items.clear();
            self.wiring_ui.sync(&self.session.prj, &self.session.analysis, &mut self.panel_ui);
        }
    }

    /// Draws a view of the panel layout, shown in `rect` (none: a window of its own), on the copy of the project
    /// (`ViewCopy`): what it changed in a frame it may edit in is an edit that stays open, one undo step when the
    /// gesture ends; otherwise nothing is compared.
    pub(super) fn layout_view(&mut self, ctx: &egui::Context, rect: Option<egui::Rect>, view: impl FnOnce(&mut PanelUi, &mut Project, &openecraft_core::analysis::Analysis, &PartsDb)) {
        let may_edit = match rect {
            Some(rect) => super::view_may_edit(ctx, rect),
            None => super::frame_may_edit(ctx),
        };
        self.layout_view_as(may_edit, view);
    }

    /// [`App::layout_view`] in a frame that `may_edit` or not.
    pub(super) fn layout_view_as(&mut self, may_edit: bool, view: impl FnOnce(&mut PanelUi, &mut Project, &openecraft_core::analysis::Analysis, &PartsDb)) {
        let prj = self.view_copy.get(&self.session);
        view(&mut self.panel_ui, prj, &self.session.analysis, &self.parts_db);
        if let Err(e) = self.view_copy.finish(&mut self.session, may_edit) {
            self.panel_ui.status = e;
        }
    }

    pub(super) fn layout_spaces_pane(&mut self, ui: &mut egui::Ui) {
        use super::buildings_ui::{buildings_on, buildings_step, Step};
        self.panel_ui.buildings_off = !buildings_on(&self.plugins);
        let (ctx, rect) = (ui.ctx().clone(), ui.max_rect());
        self.layout_view(&ctx, Some(rect), |v, prj, _, db| v.navigator(ui, prj, db));
        // New building runs the command of the buildings plugin, as in the Buildings pane.
        if std::mem::take(&mut self.panel_ui.new_building) {
            match buildings_step(&mut self.session, &self.plugins, Step::AddBuilding) {
                Ok(done) => {
                    if let Some(bi) = done.added.and_then(|id| self.session.prj.layout.buildings.iter().position(|b| b.id == id)) {
                        self.panel_ui.building_added(&self.session.prj, bi);
                    }
                }
                Err(e) => self.panel_ui.status = e,
            }
        }
    }

    pub(super) fn layout_properties_pane(&mut self, ui: &mut egui::Ui) {
        // The pane as shown, not the content the scroll area holds.
        let rect = ui.max_rect();
        egui::ScrollArea::vertical().id_salt("panel_props").auto_shrink([false, false]).show(ui, |ui| {
            if !self.roof_properties(ui) {
                let ctx = ui.ctx().clone();
                self.layout_view(&ctx, Some(rect), |v, prj, an, db| v.properties(ui, prj, an, db));
            }
        });
    }

    pub(super) fn layout_view_pane(&mut self, ui: &mut egui::Ui) {
        let (ctx, rect) = (ui.ctx().clone(), ui.max_rect());
        // The active view takes its keys (Delete, Rotate) wherever the pointer is.
        let keys = self.panel_ui.keys_active && ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Key { .. })));
        let may_edit = keys || super::view_may_edit(&ctx, rect);
        self.layout_view_as(may_edit, |v, prj, an, db| v.canvas(ui, prj, an, db));
    }

    pub(super) fn wiring_checklist_pane(&mut self, ui: &mut egui::Ui) {
        self.mounting_ui.mode_switch(ui);
        if self.mounting_ui.active {
            let actions = self.mounting_ui.checklist(ui, &self.session.prj, &mut self.panel_ui);
            self.mounting_actions(ui.ctx(), actions);
        } else {
            let actions = self.wiring_ui.checklist(ui, &self.session.prj, &self.session.analysis, &mut self.panel_ui);
            self.wiring_actions(ui.ctx(), actions);
        }
    }

    pub(super) fn wiring_workbench_pane(&mut self, ui: &mut egui::Ui) {
        // Hidden details stay hidden in both assistants and in the next session.
        self.wiring_ui.details_hidden = self.shell.workbench_details_hidden;
        self.mounting_ui.details_hidden = self.shell.workbench_details_hidden;
        self.workbench(ui);
        self.shell.workbench_details_hidden = if self.mounting_ui.active { self.mounting_ui.details_hidden } else { self.wiring_ui.details_hidden };
    }

    fn workbench(&mut self, ui: &mut egui::Ui) {
        if self.mounting_ui.active {
            let actions = self.mounting_ui.workbench(ui, &self.session.prj, &self.session.analysis, &mut self.panel_ui);
            self.mounting_actions(ui.ctx(), actions);
        } else {
            let actions = self.wiring_ui.workbench(ui, &self.session.prj, &self.session.analysis, &mut self.panel_ui);
            self.wiring_actions(ui.ctx(), actions);
        }
    }

    /// After the panes: the requests of the panel layout and the assistants.
    pub(super) fn layout_requests(&mut self, ctx: &egui::Context, idx: &Index) {
        // Closed, the dialogs change nothing: no copy of the project (a drag on the page keeps its copy).
        if self.panel_ui.dialog_open() {
            self.layout_view(ctx, None, |v, prj, _, db| v.dialogs(ctx, prj, db));
        }
        if let Some(drop) = self.panel_ui.fetch_part.take() {
            self.fetch_enclosure(ctx, drop);
        }
        if let Some(drop) = self.panel_ui.drop_enclosure.take() {
            self.drop_enclosure(ctx, drop);
        }
        self.pv_properties(ctx);
        self.earthing_properties(ctx);
        if std::mem::take(&mut self.mounting_ui.export) {
            let content = openecraft_core::mounting::csv(&self.session.prj, self.mounting_ui.enclosure);
            self.export(ctx, "mounting.csv".into(), ("CSV", "csv"), content);
        }
        if std::mem::take(&mut self.wiring_ui.export) {
            let (prj, an) = (&self.session.prj, &self.session.analysis);
            let content = openecraft_core::wiring::csv(prj, &an.ends, &an.wiring, self.wiring_ui.order);
            self.export(ctx, "wiring.csv".into(), ("CSV", "csv"), content);
        }
        if std::mem::take(&mut self.panel_ui.show_schematic) {
            self.show_selection_in_schematic(ctx);
        }
        if let Some(tag) = self.panel_ui.goto_schematic.take() {
            let target = idx.devices.get(&tag).and_then(|d| d.mains.first().or(d.others.first()).or(d.auxs.first()).copied());
            if let Some(loc) = target {
                self.set_workspace(Workspace::Schematic);
                self.goto(loc.page, loc.sym_id);
            }
        }
        if let Some((ei, face, format)) = self.panel_ui.export.take() {
            if let Some(e) = self.session.prj.layout.enclosures.get(ei) {
                let base: String = e.name.chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect();
                let what = face.key(e);
                match format {
                    NcFormat::Dxf => {
                        let content = openecraft_core::production::nc_dxf(&self.session.prj, ei, face);
                        self.export(ctx, format!("{what}{base}.dxf"), (tr("DXF drawing"), "dxf"), content);
                    }
                    NcFormat::Dwg => {
                        let content = openecraft_dwg::dwg::nc_dwg(&self.session.prj, ei, face);
                        self.export_dwg(ctx, format!("{what}{base}.dwg"), content);
                    }
                    NcFormat::Csv => {
                        let content = openecraft_core::production::nc_csv(&self.session.prj, ei, face);
                        self.export(ctx, format!("{what}{base}_drilling.csv"), ("CSV", "csv"), content);
                    }
                }
            }
        }
        if std::mem::take(&mut self.panel_ui.open_parts) {
            self.run(ctx, crate::commands::Cmd::PartsManagement);
        }
        if std::mem::take(&mut self.panel_ui.open_properties) {
            self.run(ctx, crate::commands::Cmd::LayoutProperties);
        }
        if let Some(id) = self.panel_ui.add_page.take() {
            self.add_page(PageKind::Mounting(id));
            self.set_workspace(Workspace::Schematic);
        }
    }

    /// Runs the clicks of the mounting assistant, one undo step each; a refused one is told.
    fn mounting_actions(&mut self, ctx: &egui::Context, actions: Vec<openecraft_panes::mounting_ui::Action>) {
        for action in actions {
            if let Err(e) = self.mounting_ui.apply(&mut self.session, &self.plugins, &mut self.panel_ui, action) {
                self.notify_error(ctx, e);
            }
        }
    }

    /// Runs the clicks of the wiring assistant, one undo step each; a refused one is told.
    fn wiring_actions(&mut self, ctx: &egui::Context, actions: Vec<openecraft_panes::wiring_ui::Action>) {
        for action in actions {
            if let Err(e) = self.wiring_ui.apply(&mut self.session, &mut self.panel_ui, action) {
                self.notify_error(ctx, e);
            }
        }
    }
}

#[cfg(test)]
mod tests;
