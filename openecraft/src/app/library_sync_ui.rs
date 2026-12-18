use super::App;
use openecraft_i18n::{tr, tr_fmt};
pub(crate) use openecraft_panes::app::library_sync_ui::*;

impl App {
    /// Synchronize library…: asks for the folder to synchronize from and shows the plan.
    pub(super) fn start_library_sync(&mut self, ctx: &egui::Context) {
        let Some(folder) = openecraft_ui::io::pick_folder() else { return };
        match SyncDialog::read(openecraft_core::fsys::native(), &mut self.session, std::path::Path::new(&folder)) {
            Ok(dialog) => {
                self.library_sync.dialog = Some(dialog);
                self.library_sync.error = None;
            }
            Err(e) => self.notify_error(ctx, e),
        }
    }

    /// The dialog of the sync while it has a plan.
    pub(super) fn library_sync_window(&mut self, ctx: &egui::Context) {
        if self.library_sync.dialog.is_none() {
            return;
        }
        let (window, esc) = self.dialogs.window(ctx, tr("Synchronize library"), "library_sync", None);
        let mut open = !esc;
        let mut action = None;
        window.open(&mut open).default_size([820.0, 520.0]).resizable(true).show(ctx, |ui| {
            action = library_sync_body(&mut self.library_sync, ui);
        });
        match action {
            Some(Action::Apply) => {
                let Some(dialog) = self.library_sync.dialog.as_mut() else { return };
                match dialog.apply(&mut self.session) {
                    Ok(n) => {
                        self.library_sync = LibrarySyncUi::default();
                        self.session.refresh_analysis(&self.plugins);
                        self.notify_ok(ctx, tr_fmt!("{} library items synchronized", n));
                    }
                    Err(e) => self.library_sync.error = Some(e),
                }
            }
            Some(Action::Choose) => self.start_library_sync(ctx),
            Some(Action::Close) => open = false,
            None => {}
        }
        if !open {
            self.library_sync = LibrarySyncUi::default();
        }
    }
}
