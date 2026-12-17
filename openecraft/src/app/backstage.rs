use super::*;
use crate::commands;
use crate::ribbon::{Entry, Page, BACKSTAGE};
pub(crate) use openecraft_panes::app::backstage::*;

impl App {
    pub(super) fn backstage_ui(&mut self, ui: &mut egui::Ui, page: Page) {
        let ctx = ui.ctx().clone();
        // The rail of File in the tone of the tab bars, the page beside it in the content's.
        let rail = egui::Frame::side_top_panel(ui.style()).fill(crate::style::tones(ui.visuals()).header).inner_margin(egui::Margin::symmetric(10, 4));
        egui::Panel::left("backstage_nav").exact_size(250.0).frame(rail).show_separator_line(false).show(ui, |ui| {
            ui.add_space(6.0);
            let back = ui.add_enabled_ui(!self.closed, |ui| icons::text_button(ui, Icon::ChevronLeft, tr("Back"))).inner;
            if back.on_hover_text(tr("Back to the project (Esc)")).on_disabled_hover_text(tr("No project is open: open or create one")).clicked() {
                self.backstage = None;
            }
            ui.add_space(8.0);
            let keys = crate::ribbon::backstage_keys();
            let mut at = 0;
            for e in BACKSTAGE {
                if *e == Entry::Separator {
                    ui.separator();
                    continue;
                }
                let (key, highlighted) = (keys[at], self.backstage_cursor == Some(at));
                at += 1;
                let enabled = self.backstage_enabled(*e);
                let r = match *e {
                    Entry::Page(p) => ui.add_enabled_ui(enabled, |ui| backstage_entry(ui, p.icon(), tr(p.title()), key, p == page, highlighted)).inner,
                    Entry::Command(c) => {
                        let title = self.save_title(c);
                        let r = ui.add_enabled_ui(enabled, |ui| backstage_entry(ui, commands::def(c).icon, &title, key, false, highlighted)).inner;
                        let tip = self.cmd_tip(c);
                        if tip.is_empty() { r } else { r.on_hover_text(tip) }
                    }
                    Entry::Separator => continue,
                };
                if r.clicked() {
                    // The mouse takes over from the highlight of the keys.
                    self.backstage_cursor = None;
                    self.open_backstage_entry(&ctx, *e);
                }
            }
        });
        egui::CentralPanel::default().frame(egui::Frame::central_panel(ui.style()).inner_margin(egui::Margin::symmetric(24, 8))).show(ui, |ui| {
            egui::ScrollArea::vertical().id_salt("backstage_page").auto_shrink([false, false]).show(ui, |ui| {
                ui.add_space(12.0);
                ui.label(RichText::new(tr(page.title())).size(30.0));
                ui.add_space(12.0);
                match page {
                    Page::Start => self.start_page(ui),
                    Page::New => self.backstage_new(ui),
                    Page::Open => self.backstage_open(ui),
                    Page::Export => self.backstage_export(ui),
                    Page::Info => self.backstage_info(ui),
                    _ => {}
                }
                if !matches!(page, Page::Start) {
                    ui.add_space(12.0);
                    for &c in page.commands() {
                        self.backstage_command(ui, c);
                    }
                }
            });
        });
    }

    /// An entry of the backstage can be chosen: a page that shows the project not while
    /// none is open, a command while it is enabled.
    fn backstage_enabled(&self, e: Entry) -> bool {
        match e {
            Entry::Page(p) => !(self.closed && p.needs_project()),
            Entry::Command(c) => self.cmd_enabled(c),
            Entry::Separator => false,
        }
    }

    /// Opens the page of an entry of the backstage or runs its command.
    fn open_backstage_entry(&mut self, ctx: &egui::Context, e: Entry) {
        match e {
            Entry::Page(p) => {
                self.backstage = Some(p);
                // Templates saved meanwhile (also by the command line) show.
                self.templates_ui.reload();
            }
            Entry::Command(c) => self.run(ctx, c),
            Entry::Separator => {}
        }
    }

    /// The keys of the backstage: the access character of an entry (with Alt, or alone
    /// while no text field has the keyboard) opens it; Up and Down move the highlight
    /// and Enter opens the highlighted entry while no widget has the keyboard focus. Not
    /// while a dialog or a question is in front of the backstage: the keys are theirs.
    pub(super) fn backstage_keys(&mut self, ctx: &egui::Context) {
        let Some(page) = self.backstage_page() else {
            self.backstage_cursor = None;
            return;
        };
        if self.dialogs.top.is_some() || ctx.memory(|m| m.top_modal_layer().is_some()) {
            return;
        }
        let entries = crate::ribbon::backstage_entries();
        let keys = crate::ribbon::backstage_keys();
        let enabled: Vec<bool> = entries.iter().map(|e| self.backstage_enabled(*e)).collect();
        let text = ctx.text_edit_focused();
        let free = ctx.memory(|m| m.focused().is_none());
        let (mut chosen, mut step, mut alt) = (None, 0, false);
        ctx.input_mut(|i| {
            i.events.retain(|e| {
                let egui::Event::Key { key, pressed: true, modifiers, .. } = e else { return true };
                if modifiers.command || modifiers.ctrl || chosen.is_some() {
                    return true;
                }
                match key {
                    Key::ArrowUp | Key::ArrowDown if free && modifiers.is_none() => step += if *key == Key::ArrowUp { -1 } else { 1 },
                    Key::Enter if free && modifiers.is_none() && self.backstage_cursor.is_some_and(|at| enabled[at]) => chosen = self.backstage_cursor,
                    k => match openecraft_panes::app::ribbon_ui::key_char(*k).and_then(|c| keys.iter().position(|x| *x == c)) {
                        // The key of a disabled entry stays for others.
                        Some(at) if (modifiers.alt || !text) && enabled[at] => {
                            chosen = Some(at);
                            alt = modifiers.alt;
                        }
                        _ => return true,
                    },
                }
                false
            })
        });
        if step != 0 {
            let from = self.backstage_cursor.or_else(|| entries.iter().position(|e| *e == Entry::Page(page))).unwrap_or(0);
            self.backstage_cursor = crate::ribbon::backstage_step(&enabled, from, step);
            // Not moved again by egui's own arrow keys.
            ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
        }
        if alt {
            // Alt+letter types a character on macOS: not into a field of the page.
            ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Text(_))));
        }
        if let Some(at) = chosen {
            self.backstage_cursor = Some(at);
            self.open_backstage_entry(ctx, entries[at]);
        }
    }

    /// Tooltip of a command; the one of Save says where the project goes.
    pub(super) fn cmd_tip(&self, c: Cmd) -> String {
        if c != Cmd::Save {
            return tr(commands::def(c).tip).to_string();
        }
        let check_in = self.vault.origin.is_some() && self.vault.signed_in && self.remote.shared.is_none() && self.session.file_name.is_none();
        if check_in {
            self.save_title(c)
        } else {
            self.origin().save_tip()
        }
    }

    /// Title of the save command: where the project goes (file, project server, Vault, download).
    fn save_title(&self, c: Cmd) -> String {
        if c != Cmd::Save {
            return tr(commands::def(c).title).to_string();
        }
        let check_in = self.vault.origin.as_ref().filter(|_| self.vault.signed_in && self.remote.shared.is_none() && self.session.file_name.is_none());
        if self.remote.shared.is_some() {
            tr("Save to project server").to_string()
        } else if let Some(o) = check_in {
            tr_fmt!("Check in {} to Vault", o.name)
        } else if FileIo::can_save_in_place() || self.kept_in_browser() {
            tr("Save").to_string()
        } else {
            tr("Download project").to_string()
        }
    }

    /// A command as a wide row with its tooltip below the title.
    fn backstage_command(&mut self, ui: &mut egui::Ui, c: Cmd) {
        let d = commands::def(c);
        let enabled = self.cmd_enabled(c);
        ui.add_enabled_ui(enabled, |ui| {
            ui.horizontal(|ui| {
                let r = icons::text_button(ui, d.icon, &self.save_title(c));
                let tip = self.cmd_tip(c);
                if !tip.is_empty() {
                    ui.weak(tip);
                }
                if r.clicked() {
                    self.run(&ui.ctx().clone(), c);
                }
            });
        });
    }

    /// Projects opened or saved lately (desktop: open by click), pinned ones first, each
    /// with the day it was last opened and how it is stored.
    pub(super) fn recent_list(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new(tr("Recent projects")).strong());
        if self.recent.is_empty() {
            ui.weak(tr("Projects you open or save appear here."));
            return;
        }
        let (mut open, mut forget, mut pin) = (None, None, None);
        for r in crate::recent::shown(&self.recent) {
            ui.horizontal(|ui| {
                let (icon, tip) = if r.pinned { (Icon::StarFilled, tr("Unpin from the top of the list")) } else { (Icon::Star, tr("Pin to the top of the list")) };
                if icons::button(ui, icon, tip).clicked() {
                    pin = Some((r.path.clone(), !r.pinned));
                }
                let link = ui.link(io::short_name(&r.path)).on_hover_text(&r.path);
                if link.clicked() {
                    open = Some(r.path.clone());
                }
                if icons::button(ui, Icon::Close, tr("Remove from the list")).clicked() {
                    forget = Some(r.path.clone());
                }
                ui.weak(r.mode());
                if !r.date.is_empty() {
                    ui.weak(&r.date);
                }
                ui.add(egui::Label::new(RichText::new(&r.path).weak()).truncate());
            });
        }
        if let Some(p) = open {
            self.request_replace(&ui.ctx().clone(), Replace::Path(p));
        }
        if let Some(p) = forget {
            crate::recent::forget(&mut self.recent, &p);
        }
        if let Some((p, on)) = pin {
            crate::recent::pin(&mut self.recent, &p, on);
        }
    }

    /// The project folders kept on the browser's private file system (none on the desktop),
    /// copied in last first, each with the day it was copied: a click opens one again.
    fn browser_list(&mut self, ui: &mut egui::Ui) {
        let Some(browser) = &self.browser else { return };
        ui.label(RichText::new(tr("Projects in the browser")).strong());
        let (kept, opening) = (browser.kept(), browser.opening());
        if kept.is_empty() {
            ui.weak(tr("Project folders you open in the browser are kept here."));
        }
        let mut open = None;
        for k in &kept {
            let in_use = browser.in_use(std::path::Path::new(&k.manifest));
            ui.horizontal(|ui| {
                if ui.add_enabled(!opening, egui::Link::new(&k.name)).on_hover_text(&k.manifest).clicked() {
                    open = Some(k.manifest.clone());
                }
                // Not the one open here.
                ui.add_enabled_ui(!in_use, |ui| {
                    if icons::button(ui, Icon::Delete, tr("Remove from the browser")).clicked() {
                        self.browser_remove = Some(k.clone());
                    }
                });
                ui.weak(openecraft_core::engine::journal::utc_time(k.kept).get(..10).unwrap_or_default());
            });
        }
        if let Some(manifest) = open {
            // Unsaved changes of the open project are asked about first.
            self.request_replace(&ui.ctx().clone(), Replace::Browser(manifest));
        }
        self.browser_remove_window(&ui.ctx().clone());
        ui.add_space(8.0);
    }

    /// Asks before a project kept in the browser is removed with the changes made there.
    fn browser_remove_window(&mut self, ctx: &egui::Context) {
        let Some(kept) = self.browser_remove.clone() else { return };
        let mut answer = None;
        egui::Modal::new(egui::Id::unique("confirm_remove_from_browser")).show(ctx, |ui| {
            ui.set_width(380.0);
            ui.label(tr_fmt!("Remove {} from the browser? The copy kept there is deleted with the changes made to it; this cannot be undone.", kept.name));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button(tr("Remove")).clicked() {
                    answer = Some(true);
                }
                if ui.button(tr("Cancel")).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    answer = Some(false);
                }
            });
        });
        let Some(remove) = answer else { return };
        self.browser_remove = None;
        if let (true, Some(Err(e))) = (remove, self.browser.as_mut().map(|b| b.remove(&kept))) {
            self.notify_error(ctx, tr_fmt!("{} could not be removed from the browser: {}", kept.name, e));
        }
    }

    fn backstage_new(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new(tr("New project from template")).strong());
        self.backstage_templates(ui);
        self.backstage_examples(ui);
    }

    fn backstage_examples(&mut self, ui: &mut egui::Ui) {
        ui.add_space(12.0);
        self.example_list(ui);
    }

    fn backstage_open(&mut self, ui: &mut egui::Ui) {
        self.recent_list(ui);
        ui.add_space(8.0);
        self.browser_list(ui);
        if let Some(sh) = &self.remote.shared {
            ui.label(tr_fmt!("{} (project server, revision {})", sh.name, sh.revision));
        }
    }

    fn backstage_export(&mut self, ui: &mut egui::Ui) {
        let exporters: Vec<openecraft_api::Exporter> = self.plugins.exporters().cloned().collect();
        ui.horizontal_wrapped(|ui| {
            for e in exporters {
                if export_entry(ui, export_icon(&e), &format!("{}…", text(&e.title)), &e.extension).clicked() {
                    let ctx = ui.ctx().clone();
                    self.run_exporter(&ctx, &e, None);
                }
            }
        });
        // The export profiles of the project: an export with its settings for one target.
        let profiles = self.session.prj.integration.export_profiles.clone();
        if profiles.is_empty() {
            return;
        }
        ui.add_space(12.0);
        ui.label(egui::RichText::new(tr("Export profiles of the project")).strong());
        let mut chosen = None;
        ui.horizontal_wrapped(|ui| {
            for p in profiles {
                let e = self.plugins.exporter(&p.exporter).cloned();
                let (icon, extension) = e.as_ref().map_or((Icon::Download, String::new()), |e| (export_icon(e), e.extension.clone()));
                if export_entry(ui, icon, &tr_fmt!("{} (profile)", p.name), &extension).clicked() {
                    chosen = Some((p, e));
                }
            }
        });
        if let Some((p, e)) = chosen {
            let ctx = ui.ctx().clone();
            self.run_profile(&ctx, &p, e.as_ref());
        }
    }

    /// Runs the export of a profile with its language, parameters and characters.
    pub(super) fn run_profile(&mut self, ctx: &egui::Context, p: &openecraft_core::model::integration::ExportProfile, e: Option<&openecraft_api::Exporter>) {
        let Some(e) = e else { return self.notify_error(ctx, tr_fmt!("Unknown format: {}", p.exporter)) };
        match profile_run(p, e) {
            Ok((lang, args)) => self.run_exporter_with(ctx, e, lang, args),
            Err(err) => self.notify_error(ctx, err),
        }
    }

    fn backstage_info(&mut self, ui: &mut egui::Ui) {
        let prj = &self.session.prj;
        let errors = self.session.analysis.issues.iter().filter(|i| i.severity == Severity::Error && !i.accepted).count();
        let warnings = self.session.analysis.issues.iter().filter(|i| i.severity == Severity::Warning && !i.accepted).count();
        let source = self.origin().label();
        let unknown = openecraft_core::properties::unknown_rows(prj);
        egui::Grid::new("backstage_info").num_columns(2).spacing([16.0, 4.0]).show(ui, |ui| {
            for (k, v) in [
                (tr("Project name"), prj.info.name.clone()),
                (tr("Description"), prj.info.description.clone()),
                (tr("Company"), prj.info.company.clone()),
                (tr("Created by"), prj.info.creator.clone()),
                (tr("Revision"), prj.info.revision.clone()),
                (tr("Pages"), prj.pages.len().to_string()),
                (tr("Devices"), self.session.index.devices.len().to_string()),
                (tr("Messages"), if !self.session.issues_outdated() { super::errors_warnings(errors, warnings) } else { format!("{} ?", super::errors_warnings(errors, warnings)) }),
                (tr("File"), self.session.file_name.clone().unwrap_or_else(|| tr("unsaved").to_string())),
                (tr("Saved to"), source.clone()),
            ] {
                ui.label(RichText::new(k).strong());
                ui.label(v);
                ui.end_row();
            }
            // Values of a removed property or a plugin: kept and written back, read only.
            if unknown > 0 {
                ui.label(RichText::new(tr("Unreadable property values")).strong());
                ui.label(unknown.to_string()).on_hover_text(tr("Kept in the file and written back, but this version cannot show them"));
                ui.end_row();
            }
        });
    }
}

/// The language and the arguments an export runs with by a profile: its parameters, and
/// its characters if the export writes names in those of its target. A parameter the
/// export needs comes from the profile, except the page and the file name, which the
/// editor gives.
pub(super) fn profile_run<'a>(p: &'a openecraft_core::model::integration::ExportProfile, e: &openecraft_api::Exporter) -> Result<(Option<&'a str>, Map<String, serde_json::Value>), String> {
    let mut args = openecraft_core::interchange::profile_args(p, &e.params)?;
    if e.accepts.is_none() {
        args.remove(openecraft_core::interchange::CHARSET);
    }
    if let Some(q) = e.params.iter().find(|q| q.required && q.name != "page" && q.name != "file" && !args.contains_key(q.name.as_ref())) {
        return Err(tr_fmt!("Missing parameter: {}", q.name));
    }
    Ok((Some(p.language.as_str()).filter(|l| !l.is_empty()), args))
}

#[cfg(test)]
mod tests;
