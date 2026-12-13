use super::*;
use crate::commands;
use crate::updater::{Install, Policy, State, Wish};
pub(crate) use openecraft_panes::app::update_ui::*;

impl App {
    /// Tells what the update came to: news always, the rest only after File › Help ›
    /// Check for updates (a check at start without a connection stays quiet).
    pub(super) fn poll_update(&mut self, ctx: &egui::Context) {
        let Some(state) = self.updater.poll() else { return };
        let manual = self.updater.manual;
        match state {
            State::UpToDate if manual => self.notify_ok(ctx, tr_fmt!("OpenECraft {} is up to date", VERSION)),
            State::Available { version, .. } | State::Offered { version, .. } => self.notify(ctx, tr_fmt!("OpenECraft {} is available", version)),
            State::Ready { version, .. } => {
                let text = self.update_ready_text(&version);
                self.notify_ok(ctx, text);
            }
            State::Failed { error, page } if manual || !page.is_empty() => self.notify_failure(ctx, tr("The update failed"), error),
            State::Downloaded { version, error, .. } => self.notify_failure(ctx, tr_fmt!("OpenECraft {} is downloaded but could not be installed", version), error),
            _ => {}
        }
    }

    /// Opens the disk image of an update macOS did not let install.
    fn open_update_download(&mut self, ctx: &egui::Context) {
        if let Err(error) = self.updater.open_download() {
            self.notify_failure(ctx, tr("The disk image could not be opened"), error);
        }
    }

    fn update_ready_text(&self, version: &str) -> String {
        match self.updater.install() {
            Install::WindowsSetup(_) if self.updater.hold => tr_fmt!("OpenECraft {} is not installed when you close OpenECraft this time", version),
            Install::WindowsSetup(_) => tr_fmt!("OpenECraft {} is installed when you close OpenECraft", version),
            _ => tr_fmt!("OpenECraft {} is installed and starts next time", version),
        }
    }

    pub(super) fn check_for_updates(&mut self, ctx: &egui::Context) {
        let wish = self.shell.updates.wish(true, &self.shell.skipped_version);
        if !self.updater.start(ctx, true, wish) {
            if let State::Ready { version, .. } = self.updater.state() {
                let text = self.update_ready_text(&version);
                self.notify_ok(ctx, text);
            }
        }
    }

    /// Closes the editor (asking for unsaved changes first); it starts again updated.
    /// Cancelling the question keeps the editor from starting again on a later close.
    pub(super) fn restart_to_update(&mut self, ctx: &egui::Context) {
        self.updater.hold = false;
        self.request_replace(ctx, Replace::Close { restart: true });
    }

    /// Install update: downloads the offered release and installs it as automatic
    /// updates do (again, after macOS refused it); a skip of it ends.
    pub(super) fn download_update(&mut self, ctx: &egui::Context) {
        if let State::Offered { version, .. } | State::Downloaded { version, .. } = self.updater.state() {
            if self.shell.skipped_version == version {
                self.shell.skipped_version.clear();
            }
        }
        self.updater.hold = false;
        self.updater.start(ctx, true, Wish::default());
    }

    /// Skip this version: the release is not offered again at start (a newer one is).
    pub(super) fn skip_update(&mut self, ctx: &egui::Context) {
        let Some(version) = self.updater.skippable() else { return };
        self.updater.skip(&version);
        self.notify(ctx, tr_fmt!("OpenECraft {} is skipped", version));
        self.shell.skipped_version = version;
    }

    /// Not this time: the downloaded Windows setup does not run when the editor ends.
    pub(super) fn postpone_update(&mut self, ctx: &egui::Context) {
        self.updater.hold = true;
        if let State::Ready { version, .. } = self.updater.state() {
            let text = self.update_ready_text(&version);
            self.notify(ctx, text);
        }
    }

    /// The segment of the status bar (right to left): the download, the update to
    /// restart for or the release to fetch by hand.
    pub(super) fn update_status(&mut self, ui: &mut egui::Ui) {
        match self.updater.state() {
            State::Downloading { version } => {
                ui.label(RichText::new(tr_fmt!("Downloading OpenECraft {}", version)).small());
                ui.add(egui::Spinner::new().size(12.0));
                ui.separator();
            }
            State::Ready { version, .. } => {
                let color = crate::style::Level::Ok.color(self.dark, ui.visuals().text_color());
                let r = icons::button(ui, Icon::Download, tr("Restart and update"));
                let hint = self.update_ready_text(&version);
                let label = ui.add(egui::Button::new(RichText::new(tr("Restart and update")).small().color(color)).frame(false)).on_hover_text(&hint);
                if r.on_hover_text(&hint).clicked() || label.clicked() {
                    self.restart_to_update(ui.ctx());
                }
                if self.updater.postponable() && icons::button(ui, Icon::Clock, tr(commands::def(Cmd::PostponeUpdate).tip)).clicked() {
                    self.postpone_update(&ui.ctx().clone());
                }
                ui.separator();
            }
            State::Offered { version, .. } => {
                let ctx = ui.ctx().clone();
                if icons::button(ui, Icon::Close, tr(commands::def(Cmd::SkipUpdate).tip)).clicked() {
                    self.skip_update(&ctx);
                }
                let r = icons::button(ui, Icon::Download, tr(commands::def(Cmd::DownloadUpdate).tip));
                let label = ui.add(egui::Button::new(RichText::new(tr_fmt!("Install OpenECraft {}", version)).small()).frame(false));
                if r.clicked() || label.on_hover_text(tr(commands::def(Cmd::DownloadUpdate).tip)).clicked() {
                    self.download_update(&ctx);
                }
                ui.separator();
            }
            State::Downloaded { version, error, .. } => {
                let color = crate::style::Level::Error.color(self.dark, ui.visuals().text_color());
                let hint = format!("{}\n\n{error}", tr("Opens the downloaded disk image: drag OpenECraft into Applications"));
                let r = icons::button(ui, Icon::Download, &hint);
                let label = ui.add(egui::Button::new(RichText::new(tr_fmt!("Install OpenECraft {} by hand", version)).small().color(color)).frame(false)).on_hover_text(&hint);
                if r.clicked() || label.clicked() {
                    self.open_update_download(&ui.ctx().clone());
                }
                ui.separator();
            }
            State::Available { version, page } => {
                let r = ui.add(egui::Button::new(RichText::new(tr_fmt!("OpenECraft {} is available", version)).small()).frame(false));
                if r.on_hover_text(tr("Opens the page of the release")).clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(page));
                }
                ui.separator();
            }
            _ => {}
        }
    }

    /// Settings › Updates.
    pub(super) fn update_settings(&mut self, ui: &mut egui::Ui) {
        if !crate::updater::supported() {
            openecraft_panes::ui_kit::card(ui, |ui| {
                ui.label(RichText::new(tr_fmt!("Version {}", VERSION)).strong());
                ui.label(tr("The web version is updated on its server."));
            });
            return;
        }
        openecraft_panes::ui_kit::card(ui, |ui| {
            ui.label(RichText::new(tr_fmt!("Version {}", VERSION)).strong());
            openecraft_panes::ui_kit::hairline(ui);
            for policy in Policy::ALL {
                ui.radio_value(&mut self.shell.updates, policy, policy.title());
            }
            // What the start does, as the start decides it: the variable, then the installation file.
            let installation = crate::updater::Installation::get();
            let env_off = !crate::updater::allowed_at_start();
            let at_start = crate::updater::at_start(self.shell.updates, installation.update_check, env_off);
            let file = installation.file.as_ref().map(|f| f.display().to_string()).unwrap_or_default();
            if env_off {
                ui.colored_label(crate::style::warning(), tr_fmt!("Switched off on this computer ({})", crate::updater::DISABLE_VAR));
            } else if installation.update_check == Some(false) {
                ui.colored_label(crate::style::warning(), tr_fmt!("Switched off for this installation ({})", file));
            } else if installation.update_check == Some(true) && self.shell.updates == Policy::Off {
                ui.weak(tr_fmt!("Updates are looked for at every start of this installation ({})", file));
            }
            if let Some(error) = &installation.error {
                ui.colored_label(crate::style::warning(), tr_fmt!("The installation file {} could not be read and switches nothing", file)).on_hover_text(error.as_str());
            }
            if let Some(value) = &installation.bad_value {
                ui.colored_label(crate::style::warning(), tr_fmt!("The installation file {} has a value of update_check OpenECraft does not know: {}", file, value));
            }
            if !installation.unknown.is_empty() {
                ui.colored_label(crate::style::warning(), tr_fmt!("The installation file {} has settings OpenECraft does not know: {}", file, installation.unknown.join(", ")));
            }
            ui.weak(match (at_start, self.updater.install()) {
                (None, _) => tr("OpenECraft does not look for new releases on its own; Check for updates looks when you ask."),
                (_, Install::Other) => tr("This installation is updated by its package manager or by hand: OpenECraft only tells of a new release."),
                // `at_start` never looks with Off: a check forced by the installation file asks.
                (Some(Policy::Ask), _) => tr("A new release is shown in the status bar; Install update downloads and installs it."),
                (_, Install::WindowsSetup(_)) => tr("A new release is downloaded in the background and installed when you close OpenECraft."),
                (_, Install::AppImage(_) | Install::MacBundle(_)) => tr("A new release is downloaded in the background and replaces this installation; it is used from the next start."),
            });
            if !self.shell.skipped_version.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(tr_fmt!("OpenECraft {} is skipped", self.shell.skipped_version));
                    if ui.button(tr("Offer it again")).clicked() {
                        self.shell.skipped_version.clear();
                    }
                });
            }
        });
        openecraft_panes::ui_kit::card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                self.cmd_button(ui, Cmd::CheckForUpdates);
                match self.updater.state() {
                    State::Idle => {}
                    State::Checking => {
                        ui.add(egui::Spinner::new().size(12.0));
                        ui.label(tr("Looking for updates…"));
                    }
                    State::UpToDate => {
                        ui.label(tr_fmt!("OpenECraft {} is up to date", VERSION));
                    }
                    State::Available { version, page } => {
                        ui.label(tr_fmt!("OpenECraft {} is available", version));
                        ui.hyperlink_to(tr("Release page"), page);
                        self.cmd_button(ui, Cmd::SkipUpdate);
                    }
                    State::Offered { version, page } => {
                        ui.label(tr_fmt!("OpenECraft {} is available", version));
                        ui.hyperlink_to(tr("Release page"), page);
                        self.cmd_button(ui, Cmd::DownloadUpdate);
                        self.cmd_button(ui, Cmd::SkipUpdate);
                    }
                    State::Skipped { version, page } => {
                        ui.label(tr_fmt!("OpenECraft {} is skipped", version));
                        if !page.is_empty() {
                            ui.hyperlink_to(tr("Release page"), page);
                        }
                    }
                    State::Downloading { version } => {
                        ui.add(egui::Spinner::new().size(12.0));
                        ui.label(tr_fmt!("Downloading OpenECraft {}", version));
                    }
                    State::Ready { version, .. } => {
                        ui.label(self.update_ready_text(&version));
                        self.cmd_button(ui, Cmd::InstallUpdate);
                        if self.updater.postponable() {
                            self.cmd_button(ui, Cmd::PostponeUpdate);
                        }
                        if self.updater.skippable().is_some() {
                            self.cmd_button(ui, Cmd::SkipUpdate);
                        }
                    }
                    State::Downloaded { version, page, error, .. } => {
                        ui.colored_label(crate::style::Level::Error.color(self.dark, ui.visuals().text_color()), tr_fmt!("OpenECraft {} is downloaded but could not be installed", version)).on_hover_text(&error);
                        if ui.button(tr("Open the disk image")).on_hover_text(tr("Opens the downloaded disk image: drag OpenECraft into Applications")).clicked() {
                            self.open_update_download(&ui.ctx().clone());
                        }
                        self.cmd_button(ui, Cmd::DownloadUpdate);
                        ui.hyperlink_to(tr("Release page"), page);
                        self.cmd_button(ui, Cmd::SkipUpdate);
                    }
                    State::Failed { error, page } => {
                        ui.colored_label(crate::style::Level::Error.color(self.dark, ui.visuals().text_color()), tr("The update failed")).on_hover_text(&error);
                        if !page.is_empty() {
                            ui.hyperlink_to(tr("Release page"), page);
                        }
                    }
                }
            });
        });
    }
}
