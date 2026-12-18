use super::*;
use super::whats_new::{self, VERSION};
use crate::shortcuts;
use openecraft_parts::changelog;
use openecraft_ui::ui_kit::{card, card_header};
pub(crate) use openecraft_panes::app::help_pane::*;
use openecraft_panes::app::help_pane::Section;

impl App {
    /// Shows the version (Help › About).
    pub(super) fn help_about(&mut self) {
        self.help.section = Section::About;
        self.help.scroll_top = true;
        self.show_pane(Pane::Tool(ToolPane::Help));
    }

    /// Shows the legal notice, the disclaimer and the privacy notice (Help › Legal and privacy).
    pub(super) fn help_legal(&mut self) {
        self.help.section = Section::Legal;
        self.help.scroll_top = true;
        self.show_pane(Pane::Tool(ToolPane::Help));
    }

    /// Shows a version of the history (`None`: the overview of all; Help › Version history).
    pub(super) fn help_version(&mut self, version: Option<usize>) {
        self.help.section = version.map_or(Section::Versions, Section::Version);
        self.help.scroll_top = true;
        self.show_pane(Pane::Tool(ToolPane::Help));
    }

    /// Opens the help at the chapter of a pane.
    pub(super) fn help_for(&mut self, pane: Pane) {
        self.help_chapter(chapter_of(pane));
    }

    /// Opens a chapter of the tutorial in the Help pane.
    pub(super) fn help_chapter(&mut self, chapter: usize) {
        self.help.section = Section::Tutorial(chapter);
        self.help.scroll_top = true;
        self.show_pane(Pane::Tool(ToolPane::Help));
    }

    pub(super) fn help_pane(&mut self, ui: &mut egui::Ui) {
        let chapters = chapters();
        egui::Panel::left("help_sections").resizable(true).default_size(220.0).show(ui, |ui| {
            egui::ScrollArea::vertical().id_salt("help_sections").auto_shrink([false, false]).show(ui, |ui| {
                card(ui, |ui| {
                    for (s, title) in [(Section::Guide, tr("Quick guide")), (Section::Shortcuts, tr("Keyboard shortcuts")), (Section::About, tr("About OpenECraft")), (Section::Legal, tr("Legal and privacy"))] {
                        if ui.selectable_label(self.help.section == s, title).clicked() {
                            self.help.section = s;
                            self.help.scroll_top = true;
                        }
                    }
                });
                ui.add_space(6.0);
                card(ui, |ui| {
                    card_header(ui, tr("Tutorial"));
                    for (i, (title, _)) in chapters.iter().enumerate() {
                        let title = if i == 0 { tr("Introduction").to_string() } else { title.clone() };
                        if ui.selectable_label(self.help.section == Section::Tutorial(i), title).clicked() {
                            self.help.section = Section::Tutorial(i);
                            self.help.scroll_top = true;
                        }
                    }
                });
                ui.add_space(6.0);
                card(ui, |ui| {
                    self.version_tree(ui);
                });
            });
        });
        egui::CentralPanel::default().show(ui, |ui| {
            let mut area = egui::ScrollArea::vertical().id_salt("help_text").auto_shrink([false, false]);
            if std::mem::take(&mut self.help.scroll_top) {
                area = area.vertical_scroll_offset(0.0);
            }
            area.show(ui, |ui| {
                // Lines of a readable length, within a narrow pane too.
                ui.set_max_width(ui.available_width().min(760.0));
                card(ui, |ui| match self.help.section {
                    Section::Guide => self.quick_guide(ui),
                    Section::Tutorial(i) => {
                        if let Some((title, lines)) = chapters.get(i) {
                            ui.heading(title);
                            markdown(ui, lines);
                        }
                    }
                    Section::Shortcuts => self.shortcut_list(ui),
                    Section::About => {
                        ui.heading(PRODUCT);
                        ui.label(tr_fmt!("Version {}", env!("CARGO_PKG_VERSION")));
                        if let Some(build) = openecraft_core::store::cache::build_id().filter(|build| *build != env!("CARGO_PKG_VERSION")) {
                            ui.label(tr_fmt!("Build {}", build));
                        }
                        ui.label(tr("An open electrical CAE editor in the spirit of EPLAN Electric P8."));
                        ui.hyperlink("https://github.com/nilres/OpenECraft");
                    }
                    Section::Legal => {
                        let notice = self.help.legal.get_or_insert_with(openecraft_ui::io::site_legal);
                        openecraft_ui::legal::show(ui, notice, openecraft_ui::legal::Program::Editor);
                    }
                    Section::Versions => self.version_overview(ui),
                    Section::Version(i) => self.version_page(ui, i),
                });
            });
        });
    }

    /// The versions in the list of sections: the overview, below it the series (`0.1`)
    /// with their versions; the series of the version shown is open.
    fn version_tree(&mut self, ui: &mut egui::Ui) {
        if ui.selectable_label(self.help.section == Section::Versions, RichText::new(tr("Version history")).strong()).clicked() {
            self.help.section = Section::Versions;
            self.help.scroll_top = true;
        }
        let history = whats_new::history();
        for (n, (series, versions)) in changelog::series(history).into_iter().enumerate() {
            let shown = matches!(self.help.section, Section::Version(i) if versions.contains(&i));
            let mut header = egui::CollapsingHeader::new(tr_fmt!("OpenECraft {}", series)).id_salt(("help_series", &series)).default_open(n == 0);
            if shown && self.help.scroll_top {
                header = header.open(Some(true));
            }
            header.show(ui, |ui| {
                for i in versions {
                    if ui.selectable_label(self.help.section == Section::Version(i), whats_new::title(&history[i])).clicked() {
                        self.help.section = Section::Version(i);
                        self.help.scroll_top = true;
                    }
                }
            });
        }
    }

    /// Every version with what its changes are about; a click opens its page.
    fn version_overview(&mut self, ui: &mut egui::Ui) {
        ui.heading(tr("Version history"));
        ui.label(tr_fmt!("You use OpenECraft {}. Each version has a page with its changes.", VERSION));
        whats_new::english_note(ui);
        let history = whats_new::history();
        let mut open = None;
        for (series, versions) in changelog::series(history) {
            ui.add_space(8.0);
            ui.label(RichText::new(tr_fmt!("OpenECraft {}", series)).strong().size(16.0));
            for i in versions {
                ui.add_space(4.0);
                if ui.link(RichText::new(tr_fmt!("OpenECraft {}", whats_new::title(&history[i]))).strong()).clicked() {
                    open = Some(i);
                }
                for headline in history[i].headlines() {
                    ui.label(format!("•  {headline}"));
                }
            }
        }
        if let Some(i) = open {
            self.help_version(Some(i));
        }
    }

    /// The changes of a version, with the ways to the newer and the older one.
    fn version_page(&mut self, ui: &mut egui::Ui, i: usize) {
        let history = whats_new::history();
        let Some(release) = history.get(i) else { return };
        ui.heading(tr_fmt!("OpenECraft {}", release.version));
        match &release.date {
            Some(date) => ui.label(tr_fmt!("Released on {}", date)),
            None => ui.label(tr("In development: not released yet")),
        };
        whats_new::english_note(ui);
        ui.add_space(6.0);
        whats_new::changes(ui, release);
        ui.add_space(8.0);
        ui.separator();
        let mut go = None;
        ui.horizontal(|ui| {
            if i > 0 && ui.button(tr_fmt!("Newer version: {}", history[i - 1].version)).clicked() {
                go = Some(Some(i - 1));
            }
            if i + 1 < history.len() && ui.button(tr_fmt!("Older version: {}", history[i + 1].version)).clicked() {
                go = Some(Some(i + 1));
            }
            if ui.button(tr("Version history")).clicked() {
                go = Some(None);
            }
        });
        if let Some(version) = go {
            self.help_version(version);
        }
    }

    /// The first hour in eight steps, each with a link to its tutorial chapter.
    fn quick_guide(&mut self, ui: &mut egui::Ui) {
        ui.label(tr("The ribbon: File opens, saves, imports, exports and prints; the tabs hold the commands by topic. Alt shows the key tips, Ctrl+Shift+P finds any command, F6 moves between the panes, F1 opens the help of the pane in use."));
        ui.add_space(6.0);
        ui.label(RichText::new(tr("The first hour")).strong());
        let sc = &self.editor.shortcuts;
        let place = tr_fmt!("3. Insert › Insert center ({}): search a symbol and click into the page to place it. Select a coil, then place contacts: they are assigned to it and numbered.", sc.cmd_text(Cmd::InsertCenter));
        let wires = tr_fmt!("4. Draw wires with the wire tool ({}); they end on connection points. Potentials and interruption points name the nets across pages.", sc.cmd_text(Cmd::WireTool));
        let steps: [(String, usize); 8] = [
            (tr("1. File › New creates a project (or open the demo from the welcome page).").to_string(), 1),
            (tr("2. Home › Page adds pages; the page properties give them a structure (=A1 +CAB1).").to_string(), 2),
            (place, 3),
            (wires, 4),
            (tr("5. Assign parts in the properties (Parts tab) or with Devices › Part selection.").to_string(), 5),
            (tr("6. Project data › Check: the Messages pane lists what is missing; a click shows the place.").to_string(), 8),
            (tr("7. Project data › Reports: device list, bill of materials, terminals and more, inserted as report pages.").to_string(), 9),
            (tr("8. File › Export and Print: PDF, DXF / DWG, SVG and the production data.").to_string(), 11),
        ];
        let chapters = chapters();
        let mut open = None;
        for (text, chapter) in &steps {
            ui.label(text);
            if let Some((title, _)) = chapters.get(*chapter) {
                if ui.link(tr_fmt!("Tutorial: {}", title)).clicked() {
                    open = Some(*chapter);
                }
            }
            ui.add_space(4.0);
        }
        ui.add_space(4.0);
        ui.weak(tr("The tutorial goes on with terminals, PLC, the panel layout, revisions and automation."));
        if let Some(chapter) = open {
            self.help_chapter(chapter);
        }
    }

    fn shortcut_list(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::horizontal().id_salt("help_keys_h").auto_shrink([false, true]).show(ui, |ui| {
            egui::Grid::new("help_keys").striped(true).show(ui, |ui| {
                let sc = &self.editor.shortcuts;
                let configured: Vec<(String, &str)> = shortcuts::binding_ids().into_iter().map(|id| (sc.text(id), tr(shortcuts::title(id)))).filter(|(k, _)| !k.is_empty()).collect();
                // The mouse gestures and modifiers as set in Keys and gestures.
                let g = &self.editor.gestures;
                let mouse = crate::gestures::MouseAction::ALL.into_iter().filter_map(|a| {
                    let keys: Vec<String> = g.mouse(a).iter().map(crate::gestures::Binding::text).collect();
                    (!keys.is_empty()).then(|| (format!("{} ({})", keys.join(" / "), tr(a.kind().title())), tr(a.title())))
                });
                let mods = crate::gestures::Role::ALL.into_iter().filter_map(|r| g.modifier(r).map(|m| (m.name().to_string(), tr(r.title()))));
                let fixed: Vec<(String, &str)> = [(tr("Esc"), tr("Cancel / select tool / clear selection")), ("Alt / F10", tr("Key tips of the ribbon"))]
                .into_iter()
                .map(|(k, v)| (k.to_string(), v))
                .collect();
                for (k, v) in configured.into_iter().chain(mouse).chain(mods).chain(fixed) {
                    ui.label(RichText::new(k).monospace());
                    ui.label(v);
                    ui.end_row();
                }
            });
        });
        ui.add_space(8.0);
        if ui.button(tr("Keyboard shortcuts…")).clicked() {
            self.settings.open_at(settings_ui::Node::Shortcuts);
        }
    }
}

#[cfg(test)]
mod tests;
