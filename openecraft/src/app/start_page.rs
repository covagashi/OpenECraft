use super::*;
use crate::commands;
use openecraft_panes::ui_kit::{card, card_header};
pub(crate) use openecraft_panes::app::start_page::*;

impl App {
    pub(super) fn start_page(&mut self, ui: &mut egui::Ui) {
        card(ui, |ui| {
            card_header(ui, tr("Welcome to OpenECraft"));
            ui.label(tr("An open electrical CAE editor in the spirit of EPLAN Electric P8."));
            if !self.closed {
                ui.weak(tr_fmt!("Project: {}", self.session.prj.info.name));
            }
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                for c in [Cmd::NewProject, Cmd::ProjectWizard, Cmd::Open, Cmd::OpenDemo, Cmd::NewFromTemplateFile] {
                    let d = commands::def(c);
                    let r = super::backstage::tile(ui, d.icon, tr(d.title));
                    let r = if d.tip.is_empty() { r } else { r.on_hover_text(tr(d.tip)) };
                    if r.clicked() {
                        self.run(&ui.ctx().clone(), c);
                    }
                }
            });
        });
        ui.add_space(10.0);
        if ui.available_width() >= TWO_COLUMNS {
            // Columns are justified: their texts would be spread to the full width.
            let layout = egui::Layout::top_down(egui::Align::Min);
            ui.columns(2, |cols| {
                cols[0].with_layout(layout, |ui| card(ui, |ui| self.recent_list(ui)));
                cols[1].with_layout(layout, |ui| card(ui, |ui| self.demo_and_examples(ui)));
            });
        } else {
            card(ui, |ui| self.recent_list(ui));
            ui.add_space(10.0);
            card(ui, |ui| self.demo_and_examples(ui));
        }
        ui.add_space(10.0);
        card(ui, |ui| self.server_projects(ui));
        ui.add_space(10.0);
        card(ui, |ui| {
            card_header(ui, tr("Getting started"));
            ui.horizontal_wrapped(|ui| {
                // All chapters of docs/tutorial.md, numbered like there.
                for (n, icon, title) in [
                    (1, Icon::FileNew, tr("A new project")),
                    (2, Icon::PageProperties, tr("Pages and structure")),
                    (3, Icon::InsertCenter, tr("Placing symbols")),
                    (4, Icon::Wire, tr("Wires and potentials")),
                    (5, Icon::Parts, tr("Parts")),
                    (6, Icon::Terminal, tr("Terminals and plugs")),
                    (7, Icon::Plc, tr("PLC")),
                    (8, Icon::Check, tr("The project check")),
                    (9, Icon::Report, tr("Reports")),
                    (10, Icon::Enclosure, tr("Panel layout")),
                    (11, Icon::Upload, tr("Printing and export")),
                    (12, Icon::Compare, tr("Changes and review")),
                    (13, Icon::Plugin, tr("Automation")),
                ] {
                    if super::backstage::tile(ui, icon, &format!("{n}. {title}")).clicked() {
                        self.help_chapter(n);
                    }
                }
            });
        });
        ui.add_space(10.0);
        card(ui, |ui| {
            card_header(ui, tr("What is new"));
            for line in [
                tr("The ribbon with the File tab replaces the menus; Ctrl+Shift+P finds any command."),
                tr("Every tool is a pane: drag its tab beside the page, into the navigators or out as a window."),
                tr("Workspaces for the schematic, the panel layout, the wiring and mounting assistants, the review and the pre-planning."),
                tr("The Insert center finds symbols, macros, devices and unplaced functions; favorites and recently used ones come first."),
            ] {
                ui.label(format!("•  {line}"));
            }
        });
    }

    /// The projects of the project server, apart from the local files: a click opens
    /// one there (asking before unsaved changes are dropped).
    fn server_projects(&mut self, ui: &mut egui::Ui) {
        card_header(ui, &tr_fmt!("Projects on the project server {}", self.remote.url));
        let has_user = self.remote.named();
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled_ui(!self.remote.busy(), |ui| icons::text_button(ui, Icon::Rotate, tr("List projects"))).inner.clicked() {
                self.remote.list();
            }
            let d = commands::def(Cmd::ProjectServer);
            if icons::text_button(ui, d.icon, tr(d.title)).on_hover_text(tr("Server address and sign-in")).clicked() {
                self.run(&ui.ctx().clone(), Cmd::ProjectServer);
            }
            if self.remote.busy() {
                ui.spinner();
            }
            ui.weak(&self.remote.status);
        });
        if !has_user {
            ui.colored_label(crate::style::lock(), tr("Enter a user name: other users see it on your locks."));
        }
        let mut open = None;
        for p in &self.remote.projects {
            ui.horizontal(|ui| {
                icons::show(ui, Icon::Server, 16.0);
                let r = ui.add_enabled(has_user, egui::Link::new(&p.name));
                if r.on_hover_text(tr_fmt!("{} pages, users: {}", p.pages, p.users.join(", "))).clicked() {
                    open = Some(p.name.clone());
                }
                ui.weak(&p.title);
            });
        }
        if let Some(name) = open {
            self.request_replace(&ui.ctx().clone(), Replace::Shared(name));
        }
    }

    /// The demo project above the example projects, beside the recent projects.
    fn demo_and_examples(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new(tr("Demo and example projects")).strong());
        let demo = commands::def(Cmd::OpenDemo);
        ui.horizontal(|ui| {
            icons::show(ui, demo.icon, 16.0);
            if ui.link(tr(demo.title)).clicked() {
                self.run(&ui.ctx().clone(), Cmd::OpenDemo);
            }
        });
        ui.indent("demo", |ui| {
            ui.weak(tr("A conveyor: direct-on-line motor starter with control circuit and PLC inputs and outputs."));
        });
        self.example_rows(ui);
    }

    /// The example projects, simplest first: a click opens one (asking before unsaved
    /// changes are dropped).
    pub(super) fn example_list(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new(tr("Example projects")).strong());
        ui.weak(tr("Each example builds on the one before and shows more of the features."));
        self.example_rows(ui);
    }

    fn example_rows(&mut self, ui: &mut egui::Ui) {
        let mut chosen = None;
        for e in &sample::EXAMPLES {
            ui.horizontal(|ui| {
                icons::show(ui, Icon::Book, 16.0);
                if ui.link(tr(e.title)).clicked() {
                    chosen = Some(e.key);
                }
            });
            ui.indent(e.key, |ui| {
                ui.weak(tr(e.description));
            });
        }
        if let Some(key) = chosen {
            self.pending_example = Some(key);
            self.backstage = None;
            self.run(&ui.ctx().clone(), Cmd::OpenExample);
        }
    }
}

#[cfg(test)]
mod tests;
