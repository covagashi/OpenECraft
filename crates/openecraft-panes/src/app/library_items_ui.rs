//! Library items pane (roadmap 3.13 PR 3): the library items of the project by kind with key,
//! ID, short hash, changed date and number of revisions, the selected item's revisions below
//! (`openecraft_core::store::history`). The items are hashed and the history is read from the
//! project folder on demand, by a job beside the window: while the pane is shown after a change
//! (every [`EVERY`] seconds at most), or by *Refresh*; the list before stays until it is done. A
//! project not in a folder shows the hashes and no history. The rows ([`Listing`]) are kept
//! apart from the drawing.

use crate::jobs::Job;
use crate::session::Session;
use egui::RichText;
use openecraft_core::model::Project;
use openecraft_core::storage::library;
use openecraft_core::store::history::{self, LibraryHistory, Revision};
use openecraft_core::store::layout;
use openecraft_i18n::{lang, tr, tr_fmt, with_lang, Lang};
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

/// The folder of the session's project; none when it is not in one.
fn folder(session: &Session) -> Option<PathBuf> {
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

/// Seconds between two listings while the project is being changed.
pub const EVERY: f64 = 2.0;

/// The project a listing was made for and the language of its notes.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Made {
    writes: u64,
    generation: u64,
    /// The project has changes the folder or its history does not hold yet.
    unsaved: bool,
    file: Option<String>,
    lang: Lang,
}

#[derive(Default)]
pub struct LibraryItemsUi {
    pub open: bool,
    pub filter: String,
    /// The kind and ID of the selected item.
    pub selected: Option<(String, String)>,
    /// The rows shown.
    listing: Option<Listing>,
    /// What the rows, or those the job makes, are made for.
    made: Option<Made>,
    job: Option<Job<Listing>>,
    /// When the last job was started (the time of the window, seconds).
    begun: f64,
}

impl LibraryItemsUi {
    /// The rows last made; none while the first are being made.
    pub fn listing(&self) -> Option<&Listing> {
        self.listing.as_ref()
    }

    /// Takes the rows a job has made and starts the next one when the project changed or was
    /// saved since; `now` is the time of the window.
    pub fn update(&mut self, session: &Session, ctx: &egui::Context, now: f64) {
        let state = Made {
            writes: session.prj.writes(),
            generation: session.prj.generation(),
            unsaved: session.dirty() || session.writer.pending() > 0,
            file: session.file_name.clone(),
            lang: lang(),
        };
        if self.made.as_ref().is_some_and(|m| m.file != state.file) {
            // Another project: not the rows of the one before.
            (self.listing, self.job, self.made) = (None, None, None);
        }
        if let Some(done) = self.job.as_ref().and_then(|job| job.take()) {
            self.job = None;
            self.listing = Some(done.unwrap_or_else(|e| Listing { error: Some(e), ..Listing::default() }));
        }
        if self.job.is_some() || self.made.as_ref() == Some(&state) {
            return;
        }
        let wait = self.begun + EVERY - now;
        if self.made.is_some() && wait > 0.0 {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait));
            return;
        }
        let (prj, folder, unsaved, lang) = (Project::clone(&session.prj), folder(session), state.unsaved, state.lang);
        self.job = Some(Job::start(tr("Library items").to_string(), ctx, move || {
            let history = folder.map(|dir| LibraryHistory { unsaved, ..history::library(&openecraft_core::fsys::Native, &dir) });
            with_lang(lang, || Listing::of(&prj, history))
        }));
        (self.made, self.begun) = (Some(state), now);
    }

    /// Reads the history again at the next frame.
    pub fn refresh(&mut self) {
        self.made = None;
        self.job = None;
    }
}

/// A cell of a list, `width` wide.
fn cell<R>(ui: &mut egui::Ui, width: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let size = egui::vec2(width, ui.spacing().interact_size.y);
    ui.allocate_ui_with_layout(size, egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_min_width(width);
        ui.set_max_width(width);
        add(ui)
    })
    .inner
}

fn text(ui: &mut egui::Ui, width: f32, text: impl Into<egui::WidgetText>) -> egui::Response {
    cell(ui, width, |ui| ui.add(egui::Label::new(text).truncate()))
}

/// The widths of the columns with the one at `wide` taking what the pane leaves; all narrower
/// in a pane without room for them.
fn columns<const N: usize>(ui: &egui::Ui, mut widths: [f32; N], wide: usize) -> [f32; N] {
    let room = ui.available_width() - ui.spacing().item_spacing.x * N as f32 - ui.spacing().scroll.allocated_width();
    let sum: f32 = widths.iter().sum();
    if room >= sum {
        widths[wide] += room - sum;
        return widths;
    }
    let narrower = (room / sum).max(0.2);
    widths.map(|w| w * narrower)
}

/// The pane.
pub fn library_items_pane(session: &Session, st: &mut LibraryItemsUi, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.add(egui::TextEdit::singleline(&mut st.filter).hint_text(tr("Filter by kind, key or hash")).desired_width(240.0));
        if ui.button(tr("Refresh")).on_hover_text(tr("Reads the history of the project folder again")).clicked() {
            st.refresh();
        }
    });
    let now = ui.input(|i| i.time);
    st.update(session, ui.ctx(), now);
    let Some(listing) = &st.listing else {
        ui.spinner();
        return;
    };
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
    // An item that is gone (removed, another project) is selected no longer.
    let mut selected = st.selected.clone().filter(|(kind, id)| listing.rows.iter().any(|r| r.kind == *kind && r.id == *id));
    let rows: Vec<&Row> = listing.filtered(&st.filter).collect();
    let list_height = if selected.is_some() { ui.available_height() * 0.6 } else { ui.available_height() };
    let row_height = ui.spacing().interact_size.y;
    let widths = columns(ui, [120.0, 160.0, 110.0, 190.0, 70.0], 1);
    ui.push_id("library_items_list", |ui| {
        ui.horizontal(|ui| {
            for (title, width) in [tr("Kind"), tr("Key"), tr("Hash"), tr("Changed"), tr("Revisions")].into_iter().zip(widths) {
                text(ui, width, RichText::new(title).strong());
            }
        });
        // Only the rows in view are drawn: a project may have thousands of items.
        let height = (list_height - row_height - ui.spacing().item_spacing.y).max(row_height);
        egui::ScrollArea::vertical().max_height(height).auto_shrink([false, true]).show_rows(ui, row_height, rows.len(), |ui, range| {
            for r in &rows[range] {
                let this = (r.kind.clone(), r.id.clone());
                let on = selected.as_ref() == Some(&this);
                ui.horizontal(|ui| {
                    text(ui, widths[0], &r.kind);
                    if cell(ui, widths[1], |ui| ui.add(egui::Button::selectable(on, r.key.as_str()).truncate())).on_hover_text(tr_fmt!("ID {}", r.id)).clicked() {
                        selected = if on { None } else { Some(this) };
                    }
                    let hash = egui::Label::new(RichText::new(r.short_hash()).monospace()).sense(egui::Sense::click());
                    if cell(ui, widths[2], |ui| ui.add(hash)).on_hover_text(tr_fmt!("{} (click to copy)", r.hash)).clicked() {
                        ui.ctx().copy_text(r.hash.clone());
                    }
                    let changed = RichText::new(r.changed_text());
                    let changed = if r.outside { changed.color(ui.visuals().warn_fg_color) } else { changed };
                    text(ui, widths[3], changed);
                    text(ui, widths[4], r.revisions.to_string());
                });
            }
        });
    });
    if let Some((kind, id)) = &selected {
        ui.separator();
        let revisions = listing.revisions(kind, id);
        if revisions.is_empty() {
            ui.weak(tr("No revisions: the item was not changed since the history of the folder began."));
        } else {
            revision_list(ui, revisions);
        }
    }
    st.selected = selected;
}

/// The revisions of the selected item, the latest first.
fn revision_list(ui: &mut egui::Ui, revisions: &[Revision]) {
    let row_height = ui.spacing().interact_size.y;
    let widths = columns(ui, [150.0, 110.0, 90.0, 130.0, 120.0, 110.0, 110.0], 4);
    ui.push_id("library_item_revisions", |ui| {
        ui.horizontal(|ui| {
            for (title, width) in [tr("Date"), tr("Author"), tr("Front end"), tr("Command"), tr("Key"), tr("Hash"), tr("Previous hash")].into_iter().zip(widths) {
                text(ui, width, RichText::new(title).strong());
            }
        });
        egui::ScrollArea::vertical().auto_shrink([false, true]).show_rows(ui, row_height, revisions.len(), |ui, range| {
            for r in revisions.iter().rev().skip(range.start).take(range.len()) {
                ui.horizontal(|ui| {
                    text(ui, widths[0], time_text(&r.time));
                    text(ui, widths[1], &r.author);
                    text(ui, widths[2], &r.front_end);
                    text(ui, widths[3], &r.command);
                    text(ui, widths[4], &r.key);
                    match &r.hash {
                        Some(h) => text(ui, widths[5], RichText::new(short(h)).monospace()).on_hover_text(h.as_str()),
                        None => text(ui, widths[5], RichText::new(tr("removed")).weak()),
                    };
                    let prev = r.prev.iter().map(|p| short(p)).collect::<Vec<_>>().join(", ");
                    text(ui, widths[6], RichText::new(prev).monospace()).on_hover_text(r.prev.join("\n"));
                });
            }
        });
    });
}

#[cfg(test)]
mod tests;
