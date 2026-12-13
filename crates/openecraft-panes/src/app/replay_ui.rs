//! The conflicts of the replay of the operation journal (plan 3.26, the dialog per property):
//! changes of the journal that the files of a project folder changed otherwise meanwhile (a
//! git pull, another program). The project keeps the files' values; per object and property
//! the user keeps them or takes the journal's, the picked ones as one undo step
//! ([`Session::take_replayed`]). Opened after an opening that replayed with conflicts, and by
//! the command `replay_conflicts` while they wait.

use crate::session::Session;
use egui::RichText;
use openecraft_i18n::{tr, tr_const, tr_fmt};
use openecraft_session::conflicts;
use std::collections::BTreeSet;

/// The most characters of a value a row shows (the whole value on hover).
pub const MAX_CHARS: usize = 80;
/// The most characters of the whole value on hover.
pub const MAX_HOVER: usize = 2000;
/// The hover of Later.
pub const LATER: &str = tr_const!("Closes the dialog; the command Conflicts of the operation journal opens it again while the project stays open. Once it is closed, the files' values stay");

type Key = (u64, u64, u64, openecraft_i18n::Lang);

#[derive(Default)]
pub struct ReplayUi {
    pub open: bool,
    /// The list of conflicts the dialog was opened for ([`Session::replay_list`]): another list
    /// (another opening) opens it again.
    shown: Option<u64>,
    /// The rows that take the journal's value, by index; the others keep the files'.
    pub picked: BTreeSet<usize>,
    /// The rows and what they were built for: the list, the revision of the history (undo,
    /// redo, changes of others), the writes of the project (an edit not committed yet) and the language.
    cache: Option<(Key, Vec<Row>)>,
    /// How many times the rows were built.
    pub builds: usize,
}

/// A conflict as the dialog shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub index: usize,
    pub subject: String,
    pub property: String,
    pub files: String,
    pub journal: String,
    /// The whole values (up to [`MAX_HOVER`] characters), for the hover of a shortened one.
    pub files_full: Option<String>,
    pub journal_full: Option<String>,
    pub takes: bool,
    /// Why the journal's value cannot be taken.
    pub reason: Option<&'static str>,
}

/// The rows of the replay conflicts of the session, translated.
pub fn rows(session: &Session) -> Vec<Row> {
    conflicts::rows(&session.prj, session.replay_conflicts())
        .into_iter()
        .map(|r| Row {
            index: r.index,
            subject: r.subject,
            property: r.property,
            files: shown(r.files.as_deref()),
            journal: shown(r.journal.as_deref()),
            files_full: hover(r.files.as_deref()),
            journal_full: hover(r.journal.as_deref()),
            takes: r.takes,
            reason: (!r.takes).then(|| tr("The journal's value cannot be put there: the object is gone or no longer fits")),
        })
        .collect()
}

/// A value as a row shows it: none as such, a long one shortened.
pub fn shown(v: Option<&str>) -> String {
    match v {
        None => tr("(none)").to_string(),
        Some(v) if v.chars().count() > MAX_CHARS => format!("{}…", v.chars().take(MAX_CHARS - 1).collect::<String>()),
        Some(v) => v.to_string(),
    }
}

/// The whole value on hover of a value the row shortens, itself shortened to [`MAX_HOVER`] characters.
pub fn hover(v: Option<&str>) -> Option<String> {
    let v = v.filter(|v| v.chars().count() > MAX_CHARS)?;
    Some(match v.chars().count() > MAX_HOVER {
        true => format!("{}…", v.chars().take(MAX_HOVER - 1).collect::<String>()),
        false => v.to_string(),
    })
}

/// The hover of the journal's value of a row: why it cannot be taken, and the whole value where the row shortens it.
pub fn journal_hover(r: &Row) -> Option<String> {
    match (&r.journal_full, r.reason) {
        (Some(full), Some(why)) => Some(format!("{why}\n\n{full}")),
        (None, Some(why)) => Some(why.to_string()),
        (Some(full), None) => Some(full.clone()),
        _ => None,
    }
}

impl ReplayUi {
    /// Opens the dialog when the session has replay conflicts it was not opened for yet;
    /// returns whether it opened. Nothing is picked: the files' values stay unless the user picks.
    pub fn notice(&mut self, session: &Session) -> bool {
        if session.replay_conflicts().is_empty() || self.shown == Some(session.replay_list()) {
            return false;
        }
        self.show(session);
        self.open = true;
        true
    }

    /// The dialog shows the list of the session, nothing picked.
    fn show(&mut self, session: &Session) {
        self.shown = Some(session.replay_list());
        self.picked.clear();
    }

    /// The rows of the session's conflicts, built again only when the list, the project or the language changed.
    pub fn rows(&mut self, session: &Session) -> &[Row] {
        let key = (session.replay_list(), session.history.rev, session.prj.writes(), openecraft_i18n::lang());
        if self.cache.as_ref().is_none_or(|(k, _)| *k != key) {
            self.builds += 1;
            let rows = rows(session);
            // A pick that no longer fits the project is dropped.
            self.picked.retain(|i| rows.iter().any(|r| r.index == *i && r.takes));
            self.cache = Some((key, rows));
        }
        self.cache.as_ref().map_or(&[], |(_, rows)| rows.as_slice())
    }

    /// Picks every row that can take the journal's value.
    pub fn select_all(&mut self, session: &Session) {
        self.picked = self.rows(session).iter().filter(|r| r.takes).map(|r| r.index).collect();
    }

    pub fn select_none(&mut self) {
        self.picked.clear();
    }

    /// Row `index` takes the journal's value (`on`) or keeps the files'; a row that cannot take it stays.
    pub fn pick(&mut self, session: &Session, index: usize, on: bool) {
        let takes = self.rows(session).iter().any(|r| r.index == index && r.takes);
        if on && takes {
            self.picked.insert(index);
        } else {
            self.picked.remove(&index);
        }
    }

    /// Takes the journal's values of the picked rows as one undo step named
    /// `replay_conflicts` and keeps the files' values of the others; closes the dialog.
    pub fn apply(&mut self, session: &mut Session) -> Result<String, String> {
        let picked: Vec<usize> = self.picked.iter().copied().collect();
        session.take_replayed(&picked).map_err(|e| tr_fmt!("The values of the operation journal could not be taken: {}", e))?;
        self.picked.clear();
        self.shown = Some(session.replay_list());
        self.cache = None;
        self.open = false;
        Ok(match picked.len() {
            0 => tr("The files' values were kept").to_string(),
            n => tr_fmt!("{} values of the operation journal taken", n),
        })
    }
}

/// What the dialog asks of the app after drawing.
#[derive(Default, Debug, PartialEq)]
pub struct ReplayOut {
    pub notice: Option<String>,
    pub errors: Vec<String>,
}

/// Draws the dialog.
pub fn replay_pane(session: &mut Session, st: &mut ReplayUi, ui: &mut egui::Ui) -> ReplayOut {
    let mut out = ReplayOut::default();
    if session.replay_conflicts().is_empty() {
        ui.weak(tr("No conflicts of the operation journal are waiting."));
        return out;
    }
    // Opened by the command: the list it shows.
    if st.shown != Some(session.replay_list()) {
        st.show(session);
    }
    ui.label(tr("Changes of the operation journal that were not in the files yet conflict with changes made to the files meanwhile, such as a git pull. The project keeps the files' values; choose the journal's where it is to win."));
    ui.horizontal(|ui| {
        if ui.small_button(tr("All")).on_hover_text(tr("Takes the journal's value wherever it can be taken")).clicked() {
            st.select_all(session);
        }
        if ui.small_button(tr("None")).on_hover_text(tr("Keeps the files' values")).clicked() {
            st.select_none();
        }
    });
    st.rows(session);
    let rows = st.cache.as_ref().map_or(&[][..], |(_, rows)| rows.as_slice());
    let picked = &mut st.picked;
    egui::ScrollArea::vertical().auto_shrink([false, false]).max_height(ui.available_height() - 32.0).show(ui, |ui| {
        egui::Grid::new("replay_conflict_rows").striped(true).num_columns(4).show(ui, |ui| {
            ui.label(RichText::new(tr("Object")).strong());
            ui.label(RichText::new(tr("Property")).strong());
            ui.label(RichText::new(tr("Value of the project")).strong());
            ui.label(RichText::new(tr("Value of the journal")).strong());
            ui.end_row();
            for r in rows {
                let on = picked.contains(&r.index);
                ui.label(&r.subject);
                ui.label(&r.property);
                let files = ui.radio(!on, r.files.as_str());
                let files = match &r.files_full {
                    Some(full) => files.on_hover_text(full),
                    _ => files,
                };
                if files.clicked() {
                    picked.remove(&r.index);
                }
                let journal = ui.add_enabled(r.takes, egui::RadioButton::new(on, r.journal.as_str()));
                let journal = match journal_hover(r) {
                    Some(text) if r.takes => journal.on_hover_text(text),
                    Some(text) => journal.on_disabled_hover_text(text),
                    None => journal,
                };
                if journal.clicked() {
                    picked.insert(r.index);
                }
                ui.end_row();
            }
        });
    });
    ui.horizontal(|ui| {
        let n = st.picked.len();
        let apply = ui
            .button(tr_fmt!("Apply ({} of the journal)", n))
            .on_hover_text(tr("Takes the journal's values chosen as one step that can be undone and keeps the files' values of the others"))
            .clicked();
        if ui.button(tr("Later")).on_hover_text(tr(LATER)).clicked() {
            st.open = false;
        }
        if apply {
            match st.apply(session) {
                Ok(msg) => out.notice = Some(msg),
                Err(e) => out.errors.push(e),
            }
        }
    });
    out
}

#[cfg(test)]
mod tests;
