use super::App;
use openecraft_core::model::{released::Refusal, Project};
use openecraft_i18n::{tr, tr_fmt};
pub(crate) use openecraft_panes::app::released_ui::*;

impl App {
    /// Offers the next revision for an edit that would change the pages of `refusal`. Pages held by a subproject are never
    /// offered, nor is a shared project (its revisions are the project's, not one user's): the refusal stays an error text.
    pub(super) fn ask_next_revision(&mut self, command: &'static str, refusal: Refusal, retry: impl Fn(&mut Project) -> Result<(), String> + 'static) -> bool {
        if !refusal.can_start_revision() || self.remote.shared.is_some() {
            return false;
        }
        self.released = Some(Prompt { command, refusal, retry: Box::new(retry), error: None });
        true
    }

    pub(super) fn released_window(&mut self, ctx: &egui::Context) {
        let Some(mut prompt) = self.released.take() else { return };
        let (window, esc) = self.dialogs.window(ctx, tr("Released pages"), "released_pages", None);
        let name = openecraft_core::revision::next_for_change(&self.session.prj);
        let (mut open, mut start, mut cancel) = (!esc, false, false);
        window.open(&mut open).resizable(false).show(ctx, |ui| {
            ui.label(tr_fmt!("This change would edit the released pages {}.", prompt.refusal.names.join(", ")));
            ui.label(tr_fmt!("Revision {} keeps what these pages look like now, unlocks them and takes the change. Release it again when you are done.", name));
            if let Some(error) = &prompt.error {
                ui.colored_label(crate::style::error(), error);
            }
            ui.horizontal(|ui| {
                start = ui.button(tr_fmt!("Start revision {}", name)).clicked();
                cancel = ui.button(tr("Cancel")).clicked();
            });
        });
        if start {
            match self.start_revision(&prompt) {
                Ok(()) => return,
                Err(error) => prompt.error = Some(error),
            }
        }
        if open && !cancel {
            self.released = Some(prompt);
        }
    }

    /// Starts the next revision of `prompt` with its change, signed by the user of the editor ([`App::user_name`]).
    pub(super) fn start_revision(&mut self, prompt: &Prompt) -> Result<(), String> {
        let (date, author) = (self.today(), self.user_name());
        start_revision(&mut self.session, prompt, &date, &author)
    }
}

#[cfg(test)]
mod tests;
