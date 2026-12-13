use super::App;
use openecraft_core::block_format::{self};
use openecraft_core::engine;
use openecraft_core::model::Project;
use openecraft_core::properties::{self, FormatDef, PropDef};
use openecraft_i18n::tr;
pub(crate) use openecraft_panes::app::format_ui::*;

impl App {
    /// Opens the dialog for the definition `key`: for the draft of the property database if
    /// that is the definition being edited there for this project.
    pub(super) fn open_format(&mut self, key: &str) {
        if self.properties_ui.draft_def(self.current).is_some_and(|d| d.key == key) {
            return self.open_format_of_draft();
        }
        let draft = formattable(&self.session.prj).find(|d| d.key == key).map(|d| Draft::new(Target::Definition(d.key.clone()), self.current, &d.format.text));
        self.show_format(draft);
    }

    /// Opens the dialog for the definition being edited in the property database.
    pub(super) fn open_format_of_draft(&mut self) {
        let generation = self.properties_ui.draft_gen();
        let draft = self.properties_ui.draft_def(self.current).map(|d| Draft::new(Target::PropertyDraft(generation), self.current, &d.format.text));
        self.show_format(draft);
    }

    /// Shows the dialog with `next`. An open dialog with something typed stays, with a note
    /// when another definition was asked for; one of the same definition stays as it is.
    fn show_format(&mut self, next: Option<Draft>) {
        let Some(next) = next else { return };
        if let Some(open) = &mut self.format {
            let same = open.target == next.target && open.project == next.project;
            if open.unsaved() && !same {
                open.error = Some(tr("Save or cancel the changes to edit another property.").into());
            }
            if open.unsaved() || same {
                return;
            }
        }
        self.format = Some(next);
    }

    /// Closes the dialog of `project`, which was replaced by another one.
    pub(super) fn close_format(&mut self, project: u32) {
        if self.format.as_ref().is_some_and(|d| d.project == project) {
            self.format = None;
        }
    }

    /// Opens the dialog for the command: the definition being edited, else the first with a
    /// format, else the first.
    pub(super) fn open_format_any(&mut self) {
        let prj = &self.session.prj;
        let editing = self.properties_ui.draft_def(self.current).map(|d| d.key.clone()).filter(|k| formattable(prj).any(|d| d.key == *k));
        let key = editing.or_else(|| formattable(prj).find(|d| !d.format.is_empty()).or_else(|| formattable(prj).next()).map(|d| d.key.clone()));
        if let Some(key) = key {
            self.open_format(&key);
        }
    }

    /// The definition the dialog edits as it is now, in the project in `session`.
    fn format_def(&self, draft: &Draft) -> Option<PropDef> {
        match &draft.target {
            Target::Definition(key) => formattable(&self.session.prj).find(|d| d.key == *key).cloned(),
            Target::PropertyDraft(generation) => self.properties_ui.draft_def(draft.project).filter(|_| *generation == self.properties_ui.draft_gen()).cloned(),
        }
    }

    /// Saves the text of the draft: a definition in one undo step (and into the draft of the
    /// property database of that key), a draft of the property database into that draft.
    /// Refused while an element is refused, when the format changed meanwhile and when the
    /// user may only view the project.
    fn save_format(&mut self, draft: &Draft) -> Result<(), String> {
        if draft.editing.is_some() {
            return Err(tr("Correct the element in its field, or switch to the Text tab to drop it.").into());
        }
        let key = match &draft.target {
            Target::PropertyDraft(generation) => return self.properties_ui.set_draft_format(*generation, &draft.opened, &draft.text),
            Target::Definition(key) => key,
        };
        if draft.project == crate::projects::MAIN && self.main_view_only() {
            return Err(tr("You may only view this project.").into());
        }
        let Some(mut d) = formattable(&self.session.prj).find(|d| d.key == *key && d.format.text == draft.opened).cloned() else {
            return Err(tr("The format changed while this dialog was open. Reopen it to edit the format.").into());
        };
        // `define` keeps the bindings of an unchanged text; a changed one is bound anew.
        if d.format.text != draft.text {
            d.format = FormatDef { text: draft.text.clone(), ..Default::default() };
        }
        self.session.edit_typed(engine::Origin::Editor, "define_property", |prj| {
            let mut next = Project::clone(prj);
            properties::define(&mut next, d)?;
            Ok(engine::diff(prj, &next))
        })?;
        // A draft of the same definition of this project in the property database must not save
        // the old text back.
        if self.properties_ui.draft_def(draft.project).is_some_and(|d| d.key == *key) {
            let _ = self.properties_ui.set_draft_format(self.properties_ui.draft_gen(), &draft.opened, &draft.text);
        }
        Ok(())
    }

    /// The dialog, drawn and saved with its own project in `session`; it closes with that
    /// project.
    pub(super) fn format_window(&mut self, ctx: &egui::Context) {
        let Some(draft) = self.format.take() else { return };
        if self.session_of(draft.project).is_none() {
            return;
        }
        let before = self.current;
        self.activate(draft.project);
        self.format_window_of(ctx, draft);
        self.activate(before);
    }

    fn format_window_of(&mut self, ctx: &egui::Context, mut draft: Draft) {
        let (window, esc) = self.dialogs.window(ctx, tr("Format"), "format", None);
        if esc {
            return;
        }
        if let Some(back) = self.tab_step(super::commands_ui::Tabbed::Format) {
            let tab = openecraft_ui::tabs::cycle(&[Tab::Text, Tab::Elements], draft.tab, back);
            // A row being typed on the Elements tab is dropped with the tab.
            if tab != draft.tab {
                draft.editing = None;
            }
            draft.tab = tab;
        }
        let (mut open, mut save, mut cancel, mut switch, mut edits) = (true, false, false, None, Vec::new());
        let def = self.format_def(&draft);
        // A format that changed meanwhile is followed, or said at once: not only at Save.
        let stale = def.as_ref().is_none_or(|d| draft.follow(&d.format.text));
        let classes = def.as_ref().map(block_format::classes_of).unwrap_or_default();
        let unsaved = draft.unsaved();
        let prj = &self.session.prj;
        let state = self.session.history.state();
        window.open(&mut open).default_width(640.0).show(ctx, |ui| {
            if let Target::Definition(key) = &draft.target {
                ui.horizontal(|ui| {
                    ui.label(tr("Property"));
                    let title = formattable(prj).find(|d| d.key == *key).map_or_else(|| key.clone(), |d| d.title());
                    ui.add_enabled_ui(!unsaved, |ui| {
                        egui::ComboBox::from_id_salt("format_definition").selected_text(title).show_ui(ui, |ui| {
                            for d in formattable(prj) {
                                if ui.selectable_label(d.key == *key, d.title()).on_hover_text(&d.key).clicked() && d.key != *key {
                                    switch = Some(d.key.clone());
                                }
                            }
                        })
                        .response
                        .on_disabled_hover_text(tr("Save or cancel the changes to edit another property."));
                    });
                });
            } else {
                if let Some(d) = &def {
                    ui.horizontal(|ui| {
                        ui.label(tr("Property"));
                        ui.strong(d.title());
                    });
                }
                ui.weak(tr("This format is saved when the property is saved in the property database."));
            }
            ui.horizontal(|ui| {
                let tab = draft.tab;
                ui.selectable_value(&mut draft.tab, Tab::Text, tr("Text"));
                ui.selectable_value(&mut draft.tab, Tab::Elements, tr("Elements"));
                // A row being typed on the Elements tab is dropped with the tab.
                if draft.tab != tab {
                    draft.editing = None;
                }
            });
            ui.separator();
            match draft.tab {
                Tab::Text => text_tab(ui, &mut draft),
                Tab::Elements => edits = elements_tab(ui, prj, &classes, &mut draft),
            }
            ui.separator();
            if stale {
                ui.colored_label(crate::style::error(), tr("The format changed while this dialog was open. Reopen it to edit the format."));
            }
            if let Some(def) = def.as_ref().filter(|_| !draft.text.trim().is_empty()) {
                let checked = draft.checked(prj, state, def);
                for e in &checked.errors {
                    ui.colored_label(crate::style::error(), e);
                }
                if checked.cost > 0 {
                    let cost = checked.cost;
                    ui.horizontal(|ui| {
                        ui.label(tr("Estimated steps"));
                        super::properties_ui::steps_label(ui, cost);
                    });
                }
            }
            if let Some(e) = &draft.error {
                ui.colored_label(crate::style::error(), e);
            }
            ui.horizontal(|ui| {
                save = ui.button(tr("Save")).clicked();
                cancel = ui.button(tr("Cancel")).clicked();
            });
        });
        apply_all(&mut draft, edits);
        if !open || cancel {
            return;
        }
        if save {
            match self.save_format(&draft) {
                Ok(()) => return,
                Err(e) => draft.error = Some(e),
            }
        }
        self.format = Some(draft);
        // Another property is asked for like from any opener: a row still typed keeps the dialog.
        if let Some(key) = switch {
            self.open_format(&key);
        }
    }
}

#[cfg(test)]
mod tests;
