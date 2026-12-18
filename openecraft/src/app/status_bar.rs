use super::*;
use crate::commands::Cmd;
use crate::remote::Link;
use crate::server_save::State;
pub(crate) use openecraft_panes::app::status_bar::*;

impl App {
    #[allow(clippy::too_many_lines)]
    pub(super) fn status_bar(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        // Without an open project (File › Close project) no document is worked in.
        let on_page = self.active_doc.is_page() && !self.closed;
        let in_layout = self.active_doc == Pane::LayoutView && !self.closed;
        let in_lighting = self.active_doc == Pane::LightingView && !self.closed;
        // The hint fills the space between the left and the right segments; a tool
        // other than Select keeps its hint before what is under the pointer.
        let hint = if in_layout {
            // The panel layout: what the tool expects, then the position or the last message.
            let tool = LAYOUT_TOOLS.iter().find(|c| self.cmd_checked(**c) == Some(true)).map(|c| tr(crate::commands::def(*c).tip)).unwrap_or("");
            match (tool.is_empty(), self.panel_ui.status.is_empty()) {
                (true, _) => self.panel_ui.status.clone(),
                (false, true) => tool.to_string(),
                (false, false) => format!("{}   |   {}", tool, self.panel_ui.status),
            }
        } else if in_lighting {
            // The illuminance under the pointer, the place of a luminaire being moved.
            self.lighting.view.status.clone()
        } else if !on_page {
            self.panel_ui.status.clone()
        } else if self.editor.status.is_empty() {
            self.editor.hint()
        } else if self.editor.tool == Tool::Select && !self.editor.coords.picking_base {
            self.editor.status.clone()
        } else {
            format!("{}   |   {}", self.editor.hint(), self.editor.status)
        };
        // Narrow windows leave out the less needed segments instead of drawing them
        // over each other (the typed coordinates, the layer, the grid, the file name).
        let width = ui.available_width();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if on_page {
                // Relative to the base point (marked Δ), in mm or in steps of the grid.
                let page_id = self.page_id().unwrap_or_default();
                let (coords, grid) = (&self.editor.coords, self.page_grid());
                let pos = coords.readout(page_id, self.editor.hover, grid, width > 900.0);
                let tip = match (coords.base_on(page_id).is_some(), coords.grid_units && grid > 0.0) {
                    (true, true) => tr_fmt!("Position of the cursor from the base point, in steps of the grid ({} mm)", grid),
                    (false, true) => tr_fmt!("Position of the cursor in steps of the grid ({} mm)", grid),
                    (true, false) => tr("Position of the cursor from the base point").to_string(),
                    (false, false) => tr("Position of the cursor").to_string(),
                };
                ui.monospace(pos).on_hover_text(tip);
                if width > 1100.0 {
                    self.coordinate_field(ui);
                } else {
                    // Narrow windows: the field opens from a button.
                    let r = icons::button(ui, Icon::Keyboard, tr("Type a point"));
                    egui::Popup::menu(&r).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| self.coordinate_field(ui));
                }
                ui.separator();
                if width > 800.0 {
                    let grid = if self.editor.show_grid { tr_fmt!("Grid {} mm", self.page_grid()) } else { tr("Grid off").to_string() };
                    let r = ui.add(egui::Button::new(grid).frame(false)).on_hover_text(tr("Grid size"));
                    egui::Popup::menu(&r).show(|ui| {
                        self.cmd_button(ui, Cmd::Grid);
                        self.cmd_menu(ui, Cmd::GridSize);
                    });
                }
                if width > 1000.0 {
                    let layer = if self.editor.active_layer.is_empty() { tr("(default)").to_string() } else { self.editor.active_layer.clone() };
                    let r = ui.add(egui::Button::new(tr_fmt!("Layer: {}", layer)).frame(false)).on_hover_text(tr("Layer"));
                    egui::Popup::menu(&r).show(|ui| self.cmd_menu(ui, Cmd::ActiveLayer));
                }
                let r = ui.add(egui::Button::new(format!("{:.0} %", self.editor.zoom / crate::editor::ZOOM_ACTUAL * 100.0)).frame(false)).on_hover_text(tr("Zoom: 100% ≈ real size on a 96 dpi screen. Click fits the page."));
                if r.clicked() {
                    self.editor.fit_pending = true;
                }
                ui.separator();
            }
            if width > 700.0 {
                self.command_line_field(ui);
                ui.separator();
            } else {
                // Narrow windows: the field opens from a button, also for Ctrl + Shift + K.
                let r = icons::button(ui, Icon::Terminal, tr("Command…"));
                if self.search.line_focus {
                    egui::Popup::open_id(ui.ctx(), egui::Popup::default_response_id(&r));
                }
                egui::Popup::menu(&r).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| self.command_line_field(ui));
            }
            if in_layout {
                if let Some(z) = self.panel_ui.zoom_percent() {
                    if ui.add(egui::Button::new(format!("{z:.0} %")).frame(false)).on_hover_text(tr("Zoom: click fits the view.")).clicked() {
                        self.panel_ui.fit();
                    }
                    ui.separator();
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // Messages of the session: the newest for a few seconds, all on click.
                let r = icons::button(ui, Icon::List, tr("Messages of this session"));
                egui::Popup::menu(&r).show(|ui| {
                    egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                        let normal = ui.visuals().text_color();
                        for m in self.messages.iter().rev() {
                            ui.horizontal(|ui| {
                                if m.level == crate::style::Level::Error {
                                    icons::show(ui, Icon::Error, 14.0);
                                }
                                let r = ui.label(RichText::new(&m.text).color(m.level.color(self.dark, normal)));
                                if !m.detail.is_empty() {
                                    r.on_hover_text(&m.detail);
                                }
                            });
                            if !m.detail.is_empty() {
                                ui.weak(&m.detail);
                            }
                        }
                        if self.messages.is_empty() {
                            ui.weak(tr("(no entries)"));
                        }
                    });
                });
                if let Some((msg, t)) = &self.message {
                    // Errors stay longer than the other messages.
                    let shown = if msg.level == crate::style::Level::Error { 12.0 } else { 6.0 };
                    if ctx.input(|i| i.time) - t < shown {
                        let r = ui.label(RichText::new(&msg.text).color(msg.level.color(self.dark, ui.visuals().text_color())));
                        if !msg.detail.is_empty() {
                            r.on_hover_text(&msg.detail);
                        }
                    }
                }
                ui.separator();
                // Where the project is and where Save puts it, in words (not only a colour):
                // a local file, the project server or a local copy of a server project.
                if !self.closed && self.source_segment(ui) {
                    self.show_pane(Pane::Tool(ToolPane::ProjectServer));
                }
                ui.separator();
                let lang = openecraft_i18n::lang();
                let r = ui.add(egui::Button::new(lang.native_name()).frame(false)).on_hover_text(tr("Language"));
                egui::Popup::menu(&r).show(|ui| self.cmd_menu(ui, Cmd::Language));
                if on_page {
                    let pg = &self.session.prj.pages[self.session.page];
                    if pg.locked {
                        icons::show(ui, Icon::Lock, 14.0).on_hover_text(tr("Released page – read only"));
                    } else if let Some(user) = self.page_locked_by() {
                        icons::show(ui, Icon::Lock, 14.0).on_hover_text(tr_fmt!("Locked by {} – read only", user));
                    }
                }
                self.update_status(ui);
                for job in self.jobs_running() {
                    let progress = job.progress();
                    let text = if progress.label.is_empty() { job.label.clone() } else { format!("{}: {}", job.label, progress.label) };
                    ui.label(RichText::new(text).small());
                    if progress.fraction > 0.0 {
                        ui.add(egui::ProgressBar::new(progress.fraction).desired_width(60.0).desired_height(8.0));
                    } else {
                        ui.add(egui::Spinner::new().size(12.0));
                    }
                    if job.is_cancelled() {
                        ui.label(RichText::new(tr("Cancelling")).small().weak());
                    } else if job.cancellable && ui.add(egui::Button::new(RichText::new(tr("Cancel")).small()).frame(false)).on_hover_text(tr("Stop this job at its next step")).clicked() {
                        job.cancel();
                    }
                    ui.separator();
                }
                if self.session.checking() {
                    let why = if self.session.checks_in_worker() {
                        tr("The project is checked in a worker beside the page; the results shown are those of an earlier state until it ends. After pages, devices or wires were added or deleted, messages that point at a place are hidden until the project is checked again.")
                    } else {
                        tr("The project is analysed and checked in the background; the results shown are those of an earlier state until that ends. After pages, devices or wires were added or deleted, the views that need the analysis stay empty until it is done.")
                    };
                    ui.label(RichText::new(tr("Checking the project")).small()).on_hover_text(why);
                    ui.add(egui::Spinner::new().size(12.0));
                    if self.session.checks_in_worker() && ui.add(egui::Button::new(RichText::new(tr("Cancel")).small()).frame(false)).on_hover_text(tr("Stop the check at once; the results shown stay those of an earlier state until the next change")).clicked() {
                        self.cancel_checks(&ctx);
                    }
                    ui.separator();
                }
                if let Some(label) = self.lighting.results.label() {
                    ui.label(RichText::new(label).small()).on_hover_text(tr("The light of the rooms is calculated in the background; until then the lighting view shows their earlier results."));
                    ui.add(egui::Spinner::new().size(12.0));
                    if ui.add(egui::Button::new(RichText::new(tr("Cancel")).small()).frame(false)).on_hover_text(tr("Stops the calculation of the lighting; Calculate in the Lighting tab starts it again")).clicked() {
                        self.lighting.results.stop();
                    }
                    ui.separator();
                }
                if let Some(done) = self.lighting.years.progress_of_all() {
                    ui.label(RichText::new(tr("Calculating the daylight of a year")).small()).on_hover_text(tr("The daylight of the rooms over the year of weather of the plot is calculated sky patch by sky patch; the lighting view and the pane of the year show it when it is done."));
                    ui.add(egui::ProgressBar::new(done).desired_width(60.0).desired_height(8.0));
                    if ui.add(egui::Button::new(RichText::new(tr("Cancel")).small()).frame(false)).on_hover_text(tr("Stops the calculation of the lighting; Calculate in the Lighting tab starts it again")).clicked() {
                        self.lighting.years.stop();
                    }
                    ui.separator();
                }
                if self.session.routing() {
                    ui.label(RichText::new(tr("Updating the 3D routing")).small()).on_hover_text(tr("Cables and pipes are routed again in the background; until then the 3D view shows their earlier routes."));
                    ui.add(egui::Spinner::new().size(12.0));
                    ui.separator();
                }
                // The project check applies in every workspace, while a project is open.
                if !self.closed {
                    let n = self.session.analysis.issues.iter().filter(|i| i.severity == Severity::Error && !i.accepted).count();
                    let w = self.session.analysis.issues.iter().filter(|i| i.severity == Severity::Warning && !i.accepted).count();
                    let c = crate::style::colors(self.dark);
                    // After a cancelled check the counts are of an earlier state, or of fewer messages.
                    let outdated = self.session.issues_outdated();
                    let (text, color) = if outdated { (format!("{} ?", super::errors_warnings(n, w)), ui.visuals().weak_text_color()) } else { (super::errors_warnings(n, w), if n > 0 { c.error } else if w > 0 { c.warning } else { ui.visuals().weak_text_color() }) };
                    let r = ui.add(egui::Button::new(RichText::new(text).color(color)).frame(false));
                    let why = if outdated { tr("Results of an earlier state: the project changed since it was last checked") } else { tr("Results of the project check") };
                    if r.on_hover_text(why).clicked() {
                        self.show_tab(LeftTab::Check);
                    }
                    if outdated && ui.add(egui::Button::new(RichText::new(tr("Check again")).small()).frame(false)).on_hover_text(tr("Check the project as it is now")).clicked() {
                        self.session.plugins_changed();
                    }
                    ui.separator();
                }
                if on_page {
                    // Work area: the navigators show its pages and devices.
                    let areas: Vec<String> = self.session.prj.structures.work_areas.iter().map(|w| w.name.clone()).collect();
                    if (!areas.is_empty() || !self.work_area.is_empty()) && width > 900.0 {
                        let shown = if self.work_area.is_empty() { tr("(whole project)").to_string() } else { self.work_area.clone() };
                        egui::ComboBox::from_id_salt("status_work_area").selected_text(shown).show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.work_area, String::new(), tr("(whole project)"));
                            for a in areas {
                                ui.selectable_value(&mut self.work_area, a.clone(), a);
                            }
                        });
                        ui.label(tr("Work area"));
                    }
                }
                // Long hints are cut off (the whole text shows on hover).
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add(egui::Label::new(RichText::new(hint).small()).truncate());
                });
            });
        });
    }
}

impl App {
    /// The source of the open project; true when clicked on a server project.
    fn source_segment(&self, ui: &mut egui::Ui) -> bool {
        use crate::startup::Origin;
        let origin = self.origin();
        let c = crate::style::colors(self.dark);
        let (color, tip) = match origin {
            Origin::Server { link: Link::Offline, .. } => (c.error, tr("The project server does not answer: changes are not saved on it until the connection is back").to_string()),
            Origin::Server { link: Link::Ended, .. } => (c.warning, tr("The project session has ended (it expired or the server restarted). The project is opened again with your sign-in; your changes are kept.").to_string()),
            Origin::Server { link: Link::SignedOut, .. } => (c.error, tr("Your sign-in to the project server is no longer valid. Sign in again in the Project server pane; your changes are kept.").to_string()),
            Origin::Server { link: Link::Refused, .. } => (c.error, tr("The project server does not open this project again. Try again, or keep working on a local copy.").to_string()),
            Origin::Server { name, .. } => (ui.visuals().text_color(), tr_fmt!("{} (project server, revision {})", name, self.remote.shared.as_ref().map_or(0, |s| s.revision))),
            Origin::Recovery(_) => (c.warning, tr("Not the shared project: changes are saved locally until it is opened on the project server again").to_string()),
            Origin::File(path) => (ui.visuals().text_color(), path.to_string()),
            Origin::New => (ui.visuals().weak_text_color(), tr("Save asks for a file").to_string()),
        };
        // Whether the changes are on the server, apart from the connection.
        let state = origin.is_server().then(|| self.save_state());
        let tip = match (state, &self.remote.last_saved) {
            (Some(_), Some(time)) => format!("{tip}\n{}\n{}", self.save_state_text(), tr_fmt!("Last save confirmed by the project server: {}", time)),
            (Some(_), None) => format!("{tip}\n{}", self.save_state_text()),
            _ => tip,
        };
        let color = match state {
            Some(State::Failed | State::Offline) => c.error,
            Some(State::Partial) => c.warning,
            _ => color,
        };
        let icon = match origin {
            Origin::Server { link: Link::Online, .. } => Some(Icon::Server),
            Origin::Server { link: Link::Ended, .. } => Some(Icon::Warning),
            Origin::Server { .. } => Some(Icon::Error),
            Origin::Recovery(_) => Some(Icon::Warning),
            _ => None,
        };
        let mut text = format!("{}{}", origin.label(), if self.session.dirty() { " *" } else { "" });
        if let Some(state) = state {
            text = format!("{text} – {}", state.label());
        } else if self.session.awaiting_disk() {
            // Written, not yet confirmed by the browser's file system.
            text = format!("{text} – {}", tr("Saving…"));
        }
        let r = ui.add(egui::Button::new(RichText::new(text).color(color)).frame(false)).on_hover_text(tip);
        if let Some(icon) = icon {
            icons::show(ui, icon, 14.0);
        }
        r.clicked() && origin.is_server()
    }
}
