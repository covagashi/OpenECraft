//! Library items pane (roadmap 3.13 PR 3): the library items of the project by kind with key,
//! ID, short hash, changed date and number of revisions, the selected item's revisions below
//! (`openecraft_core::store::history`). The history is read from the project folder on demand:
//! when the pane is shown after a change, or by *Refresh*. A project not in a folder shows the
//! hashes and no history. The rows ([`Listing`]) are kept apart from the drawing.

use crate::session::Session;
use egui::RichText;
use openecraft_core::model::Project;
use openecraft_core::storage::library;
use openecraft_core::store::history::{self, LibraryHistory, Revision};
use openecraft_core::store::layout;
use openecraft_i18n::{tr, tr_fmt};
use std::path::{Path, PathBuf};

/// One item of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub kind: String,
    pub key: String,
    pub id: String,
    pub hash: String,
    /// The time of its latest revision with its hash now, as written ([`time_text`] shows it).
    pub changed: Option<String>,
    pub revisions: usize,
    /// Changed outside the history.
    pub outside: bool,
}

impl Row {
    /// The first 12 digits of the hash.
    pub fn short_hash(&self) -> &str {
        short(&self.hash)
    }

    /// The changed date as shown: the date and time, "changed outside the history" or nothing.
    pub fn changed_text(&self) -> String {
        match (&self.changed, self.outside) {
            (Some(t), _) => time_text(t),
            (None, true) => tr("changed outside the history").to_string(),
            (None, false) => String::new(),
        }
    }
}

/// The rows of the pane and what the history of the folder says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Listing {
    pub rows: Vec<Row>,
    /// The history of the folder; none: the project is not in a folder.
    pub history: Option<LibraryHistory>,
    /// What the check of the history reports (lines skipped, items changed outside it).
    pub notes: Vec<String>,
    /// Why the items could not be listed.
    pub error: Option<String>,
}

impl Listing {
    /// The rows of the project's items with the history `history` of its folder.
    pub fn of(prj: &Project, history: Option<LibraryHistory>) -> Listing {
        let items = match library::items(prj) {
            Ok(items) => items.items,
            Err(e) => return Listing { error: Some(e), history, ..Listing::default() },
        };
        let empty = LibraryHistory::default();
        let h = history.as_ref().unwrap_or(&empty);
        let rows = items
            .iter()
            .map(|item| {
                let i = h.of(item);
                Row { kind: i.kind, key: i.key, id: i.id, hash: i.hash, changed: i.changed, revisions: i.revisions.len(), outside: i.outside }
            })
            .collect();
        let notes = h.check(&items);
        Listing { rows, history, notes, error: None }
    }

    /// The rows whose kind, key or hash contains `filter` (no case).
    pub fn filtered<'a>(&'a self, filter: &str) -> impl Iterator<Item = &'a Row> {
        let filter = filter.trim().to_lowercase();
        self.rows.iter().filter(move |r| filter.is_empty() || [&r.kind, &r.key, &r.hash].iter().any(|t| t.to_lowercase().contains(&filter)))
    }

    /// The revisions of the item of `kind` with `id`, in their order.
    pub fn revisions(&self, kind: &str, id: &str) -> &[Revision] {
        self.history.as_ref().map_or(&[], |h| h.revisions(kind, id))
    }
}

/// The history of the folder of the session's project, read now; none when it is not in a folder.
pub fn read_history(session: &Session) -> Option<LibraryHistory> {
    Some(history::library(&openecraft_core::fsys::Native, &folder(session)?))
}

/// The project folder of the session's project; none when it is not in one.
pub fn folder(session: &Session) -> Option<PathBuf> {
    let manifest = session.file_name.as_deref().map(Path::new).filter(|f| layout::is_manifest(f) && f.is_file())?;
    manifest.parent().map(Path::to_path_buf)
}

/// A time of the history as shown: `YYYY-MM-DD HH:MM` in UTC, or as written when it does not read.
pub fn time_text(time: &str) -> String {
    match history::parse_time(time).and_then(|ms| u64::try_from(ms.div_euclid(1000)).ok()) {
        Some(secs) => tr_fmt!("{} UTC", openecraft_parts::date_time_from_unix(secs)),
        None => time.to_string(),
    }
}

fn short(hash: &str) -> &str {
    hash.get(..12).unwrap_or(hash)
}

/// The writes, legacy writes, unsaved state and file name of the project a listing was made for.
type Made = (u64, u64, bool, Option<String>);

#[derive(Default)]
pub struct LibraryItemsUi {
    pub open: bool,
    pub filter: String,
    /// The kind and ID of the selected item.
    pub selected: Option<(String, String)>,
    /// The rows and the state of the project they were made for.
    listing: Option<(Made, Listing)>,
}

impl LibraryItemsUi {
    /// The rows for the project as it is now: made again after a change or a save.
    pub fn listing(&mut self, session: &Session) -> &Listing {
        let state = (session.prj.writes(), session.prj.generation(), session.dirty(), session.file_name.clone());
        if self.listing.as_ref().is_none_or(|(s, _)| *s != state) {
            self.listing = Some((state, Listing::of(&session.prj, read_history(session))));
        }
        &self.listing.as_ref().expect("made above").1
    }

    /// Reads the history again at the next frame.
    pub fn refresh(&mut self) {
        self.listing = None;
    }
}

/// The pane.
pub fn library_items_pane(session: &Session, st: &mut LibraryItemsUi, ui: &mut egui::Ui) {
    let mut refresh = false;
    ui.horizontal(|ui| {
        ui.add(egui::TextEdit::singleline(&mut st.filter).hint_text(tr("Filter by kind, key or hash")).desired_width(240.0));
        if ui.button(tr("Refresh")).on_hover_text(tr("Reads the history of the project folder again")).clicked() {
            refresh = true;
        }
    });
    if refresh {
        st.refresh();
    }
    let filter = st.filter.clone();
    let mut selected = st.selected.clone();
    let listing = st.listing(session);
    if let Some(e) = &listing.error {
        ui.colored_label(ui.visuals().error_fg_color, e);
        return;
    }
    if listing.history.is_none() {
        ui.weak(tr("The project is not in a project folder: the items show their hashes and no history."));
    }
    for note in &listing.notes {
        ui.colored_label(ui.visuals().warn_fg_color, note);
    }
    ui.separator();
    let rows: Vec<&Row> = listing.filtered(&filter).collect();
    let list_height = if selected.is_some() { ui.available_height() * 0.6 } else { ui.available_height() };
    egui::ScrollArea::vertical().id_salt("library_items_list").max_height(list_height).auto_shrink([false, true]).show(ui, |ui| {
        egui::Grid::new("library_items_grid").striped(true).num_columns(5).show(ui, |ui| {
            for title in [tr("Kind"), tr("Key"), tr("Hash"), tr("Changed"), tr("Revisions")] {
                ui.strong(title);
            }
            ui.end_row();
            for r in &rows {
                let this = (r.kind.clone(), r.id.clone());
                ui.label(&r.kind);
                if ui.selectable_label(selected.as_ref() == Some(&this), &r.key).on_hover_text(tr_fmt!("ID {}", r.id)).clicked() {
                    selected = if selected.as_ref() == Some(&this) { None } else { Some(this) };
                }
                if ui.add(egui::Label::new(RichText::new(r.short_hash()).monospace()).sense(egui::Sense::click())).on_hover_text(tr_fmt!("{} (click to copy)", r.hash)).clicked() {
                    ui.ctx().copy_text(r.hash.clone());
                }
                let changed = r.changed_text();
                if r.outside {
                    ui.colored_label(ui.visuals().warn_fg_color, changed);
                } else {
                    ui.label(changed);
                }
                ui.label(r.revisions.to_string());
                ui.end_row();
            }
        });
    });
    if let Some((kind, id)) = &selected {
        ui.separator();
        let revisions = listing.revisions(kind, id);
        if revisions.is_empty() {
            ui.weak(tr("No revisions: the item was not changed since the history of the folder began."));
        }
        egui::ScrollArea::vertical().id_salt("library_item_revisions").auto_shrink([false, true]).show(ui, |ui| {
            egui::Grid::new("library_item_revisions_grid").striped(true).num_columns(7).show(ui, |ui| {
                for title in [tr("Date"), tr("Author"), tr("Front end"), tr("Command"), tr("Key"), tr("Hash"), tr("Previous hash")] {
                    ui.strong(title);
                }
                ui.end_row();
                for r in revisions.iter().rev() {
                    ui.label(time_text(&r.time));
                    ui.label(&r.author);
                    ui.label(&r.front_end);
                    ui.label(&r.command);
                    ui.label(&r.key);
                    match &r.hash {
                        Some(h) => ui.monospace(short(h)).on_hover_text(h.as_str()),
                        None => ui.weak(tr("removed")),
                    };
                    let prev = r.prev.iter().map(|p| short(p)).collect::<Vec<_>>().join(", ");
                    ui.monospace(prev).on_hover_text(r.prev.join("\n"));
                    ui.end_row();
                }
            });
        });
    }
    st.selected = selected;
}

#[cfg(test)]
mod tests;
