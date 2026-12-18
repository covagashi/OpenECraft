//! Synchronize library… (roadmap 3.13 PR 5): the library items of the project synchronized
//! from another project folder or library folder by the rule of `openecraft_core::store::library_sync`.
//! The dialog shows every item that is not the same on both sides with its case and both dates
//! and a choice per item: the items newer in the source and the new ones are chosen, an item
//! changed on both sides starts at the side with the newer date, the others are kept until
//! chosen. The take is one undo step; the save that writes it records the sync in the history
//! of the folder. The choices ([`SyncDialog`]) are kept apart from the drawing. Desktop only:
//! the browser has no folders yet.

use super::library_items_ui::time_text;
use crate::session::Session;
use openecraft_core::fsys::Fs;
use openecraft_core::model::Project;
use openecraft_core::store::history::Synced;
use openecraft_core::store::layout;
use openecraft_core::store::library_sync::{self, Case, Row, Side, SyncPlan};
use openecraft_i18n::{tr, tr_fmt};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The plan of a sync and what the user chose.
pub struct SyncDialog {
    fs: Fs,
    /// The project folder of the project; none: not in one (no history).
    folder: Option<PathBuf>,
    /// The folder synchronized from.
    pub source: PathBuf,
    pub plan: SyncPlan,
    ours: Side,
    theirs: Side,
    /// Whether the row of each name ([`Row::name`]) is taken (for a row removed in the source: removed).
    chosen: BTreeMap<String, bool>,
    /// The writes of the project the plan was made for.
    made: (u64, u64),
}

impl SyncDialog {
    /// The plan of a sync of the session's project from `source` (a folder or a file in it).
    /// What the journal holds is folded into the folder first: the dates of the project's items
    /// are those of its history.
    pub fn read(fs: Fs, session: &mut Session, source: &Path) -> Result<SyncDialog, String> {
        session.fold_now();
        let folder = folder_of(session);
        let (source, ours, theirs) = library_sync::sides(&*fs, &session.prj, folder.as_deref(), source)?;
        let plan = library_sync::plan(&ours, &theirs);
        let chosen = plan.rows.iter().filter(|r| r.case != Case::Same).map(|r| (r.name(), proposed(r))).collect();
        Ok(SyncDialog { fs, folder, source, plan, ours, theirs, chosen, made: writes(session) })
    }

    /// The rows shown: every item that is not the same on both sides.
    pub fn rows(&self) -> impl Iterator<Item = &Row> {
        self.plan.rows.iter().filter(|r| r.case != Case::Same)
    }

    /// The number of items that are the same on both sides.
    pub fn same(&self) -> usize {
        self.plan.rows.iter().filter(|r| r.case == Case::Same).count()
    }

    /// Whether `row` is taken (removed for a row removed in the source).
    pub fn is_chosen(&self, row: &Row) -> bool {
        self.chosen.get(&row.name()).copied().unwrap_or(false)
    }

    /// Takes (or keeps) the row of the name `name`.
    pub fn choose(&mut self, name: &str, take: bool) {
        if let Some(c) = self.chosen.get_mut(name) {
            *c = take;
        }
    }

    /// The choices back at what the dialog proposed.
    pub fn reset(&mut self) {
        for r in self.plan.rows.iter().filter(|r| r.case != Case::Same) {
            self.chosen.insert(r.name(), proposed(r));
        }
    }

    /// The number of rows chosen.
    pub fn taken(&self) -> usize {
        self.chosen.values().filter(|c| **c).count()
    }

    /// The project with the chosen rows taken and the notes for the save that writes it; none:
    /// nothing chosen.
    pub fn take(&self, prj: &Project) -> Result<Option<(Project, Vec<Synced>)>, String> {
        library_sync::apply(prj, &self.ours, &self.theirs, &self.plan, |r| self.is_chosen(r))
    }

    /// Takes the chosen rows into the session's project as one undo step `sync_library`, the
    /// notes left on its writer for the save; gives the number of items taken. When the project
    /// changed since the plan was made, the plan is made again (keeping the choices of the rows
    /// it still has) and nothing is taken.
    pub fn apply(&mut self, session: &mut Session) -> Result<usize, String> {
        if writes(session) != self.made || folder_of(session) != self.folder {
            let chosen = std::mem::take(&mut self.chosen);
            *self = SyncDialog::read(self.fs.clone(), session, &self.source.clone())?;
            for (name, c) in chosen {
                self.choose(&name, c);
            }
            return Err(super::stale_list().to_string());
        }
        let Some((next, notes)) = self.take(&session.prj)? else { return Ok(0) };
        let n = notes.len();
        // The notes before the take: the editor writes its folder with the edit. Not in a folder:
        // no history, and no notes left for a later save (Save as a folder).
        let in_folder = self.folder.is_some();
        if in_folder {
            session.writer.note_sync(notes);
        }
        if let Err(e) = super::edit_copy(session, openecraft_api::builtin::library::SYNC.name, |prj| {
            *prj = next;
            Ok(())
        }) {
            if in_folder {
                session.writer.note_sync(Vec::new());
            }
            return Err(e);
        }
        // Folded now, so that the sync's notes are written with its take.
        session.fold_now();
        Ok(n)
    }
}

/// A row is first chosen when the rule takes it by default or, changed on both sides, when the source's date is newer.
fn proposed(r: &Row) -> bool {
    r.by_default || (r.case.decided() && r.proposed == Some("source") && r.held_by.is_none())
}

fn writes(session: &Session) -> (u64, u64) {
    (session.prj.writes(), session.prj.generation())
}

/// The project folder of the session's project; none when it is not in one.
pub fn folder_of(session: &Session) -> Option<PathBuf> {
    let manifest = session.file_name.as_deref().map(Path::new).filter(|f| layout::is_manifest(f))?;
    manifest.parent().map(Path::to_path_buf)
}

/// The case of a row as shown.
pub fn case_text(case: Case) -> &'static str {
    match case {
        Case::Same => tr("Same on both sides"),
        Case::SourceNewer => tr("Newer in the source"),
        Case::OlderInSource => tr("Older in the source"),
        Case::BothChanged => tr("Changed on both sides"),
        Case::NoHistory => tr("Changed on both sides, no history"),
        Case::RemovedInProject => tr("Removed in the project"),
        Case::New => tr("New in the source"),
        Case::RemovedInSource => tr("Removed in the source"),
    }
}

/// What a choice of a row does, for its hover text.
pub fn choice_text(row: &Row) -> String {
    match row.case {
        Case::RemovedInSource => tr("Chosen: the item is removed from the project, as in the source").to_string(),
        _ => match &row.held_by {
            Some(id) => tr_fmt!("Chosen: the source's item replaces the project's; another item of the project has its key ({}) and must be taken or removed too", id),
            None => tr("Chosen: the source's item replaces the project's (or is added)").to_string(),
        },
    }
}

/// The side the dialog proposes for a row changed on both sides, as shown.
pub fn proposal_text(row: &Row) -> String {
    match row.proposed {
        Some("source") => tr("Source (newer)").to_string(),
        Some(_) => tr("Project (newer)").to_string(),
        None => String::new(),
    }
}

/// The dialog's state in the editor.
#[derive(Default)]
pub struct LibrarySyncUi {
    pub dialog: Option<SyncDialog>,
    /// Why the last take or reading failed.
    pub error: Option<String>,
}

/// What a click in the dialog asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Apply,
    Close,
    /// Another source folder.
    Choose,
}

/// The body of the dialog.
pub fn library_sync_body(st: &mut LibrarySyncUi, ui: &mut egui::Ui) -> Option<Action> {
    let mut action = None;
    let Some(d) = st.dialog.as_mut() else { return Some(Action::Close) };
    ui.label(tr_fmt!("Source: {}", d.source.display()));
    if d.folder.is_none() {
        ui.weak(tr("The project is not in a project folder: its items have no history, and the sync records none."));
    }
    if let Some(e) = &st.error {
        ui.colored_label(ui.visuals().error_fg_color, e);
    }
    ui.weak(tr_fmt!("{} library items are the same on both sides.", d.same()));
    if d.rows().any(|r| r.case == Case::NoHistory) {
        ui.colored_label(ui.visuals().warn_fg_color, tr("Items changed on both sides without a history are dated by their files: check the proposal."));
    }
    ui.separator();
    let rows: Vec<Row> = d.rows().cloned().collect();
    if rows.is_empty() {
        ui.label(tr("Nothing to synchronize: the library of the project is up to date."));
    } else {
        egui::ScrollArea::vertical().id_salt("library_sync_rows").max_height(ui.available_height() - 40.0).auto_shrink([false, true]).show(ui, |ui| {
            egui::Grid::new("library_sync_grid").striped(true).num_columns(7).show(ui, |ui| {
                for title in [tr("Take"), tr("Kind"), tr("Key"), tr("Case"), tr("Project"), tr("Source"), tr("Proposed")] {
                    ui.strong(title);
                }
                ui.end_row();
                for r in &rows {
                    let mut take = d.is_chosen(r);
                    if ui.checkbox(&mut take, "").on_hover_text(choice_text(r)).changed() {
                        d.choose(&r.name(), take);
                    }
                    ui.label(&r.kind);
                    let key = ui.label(&r.key);
                    if let Some(old) = &r.project_key {
                        key.on_hover_text(tr_fmt!("Named {} in the project", old));
                    }
                    if r.case.taken_by_default() {
                        ui.label(case_text(r.case));
                    } else {
                        ui.colored_label(ui.visuals().warn_fg_color, case_text(r.case));
                    }
                    ui.label(r.project_changed.as_deref().map(time_text).unwrap_or_default());
                    ui.label(r.source_changed.as_deref().map(time_text).unwrap_or_default());
                    ui.label(proposal_text(r));
                    ui.end_row();
                }
            });
        });
    }
    ui.separator();
    ui.horizontal(|ui| {
        let n = d.taken();
        if ui.add_enabled(n > 0, egui::Button::new(tr("Synchronize"))).clicked() {
            action = Some(Action::Apply);
        }
        ui.weak(tr_fmt!("{} of {} items chosen", n, d.rows().count()));
        if ui.button(tr("Proposal")).on_hover_text(tr("Sets every choice back to what the sync proposes")).clicked() {
            d.reset();
        }
        if ui.button(tr("Other folder…")).clicked() {
            action = Some(Action::Choose);
        }
        if ui.button(tr("Cancel")).clicked() {
            action = Some(Action::Close);
        }
    });
    action
}

#[cfg(test)]
mod tests;
