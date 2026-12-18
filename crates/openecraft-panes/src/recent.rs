//! The recent projects of File › Open and the welcome page (roadmap F01.5): each with the day
//! it was last opened or saved and how it is stored; pinned ones stay at the top and are
//! never pushed out of the list. Lists stored by older versions (plain paths) are read too.

use openecraft_i18n::tr;
use serde::{Deserialize, Deserializer, Serialize};

/// Unpinned projects the list keeps without a setting (`project.recent_projects`).
pub const KEPT: usize = openecraft_core::settings::RECENT_PROJECTS_DEFAULT;

/// A project of the list.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Recent {
    pub path: String,
    /// The day it was last opened or saved (`YYYY-MM-DD`; empty in a list of an older version).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub date: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub pinned: bool,
}

/// An entry as stored: a path (older versions) or a [`Recent`].
#[derive(Deserialize)]
#[serde(untagged)]
enum Stored {
    Path(String),
    Entry {
        path: String,
        #[serde(default)]
        date: String,
        #[serde(default)]
        pinned: bool,
    },
}

impl<'de> Deserialize<'de> for Recent {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Recent, D::Error> {
        Ok(match Stored::deserialize(d)? {
            Stored::Path(path) => Recent { path, ..Default::default() },
            Stored::Entry { path, date, pinned } => Recent { path, date, pinned },
        })
    }
}

impl Recent {
    /// How the project is stored, by its file: the mode the list shows.
    pub fn mode(&self) -> &'static str {
        mode(&self.path)
    }
}

/// How the project of `path` is stored: a project folder, a split project, an archive or
/// a project file.
pub fn mode(path: &str) -> &'static str {
    let ext = std::path::Path::new(path).extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase();
    match ext.as_str() {
        openecraft_core::store::layout::EXT => tr("Project folder"),
        openecraft_core::storage::INDEX_EXT => tr("Split project"),
        openecraft_core::archive::ARCHIVE_EXT => tr("Archive"),
        _ => tr("Project file"),
    }
}

/// Puts `path` at the top of the unpinned projects (a pinned one keeps its place), dated
/// `date`; the oldest unpinned ones beyond the setting `project.recent_projects` go.
pub fn remember(list: &mut Vec<Recent>, path: &str, date: &str) {
    let pinned = list.iter().any(|r| r.path == path && r.pinned);
    if pinned {
        if let Some(r) = list.iter_mut().find(|r| r.path == path) {
            r.date = date.to_string();
        }
        return;
    }
    list.retain(|r| r.path != path);
    let at = list.iter().take_while(|r| r.pinned).count();
    list.insert(at, Recent { path: path.to_string(), date: date.to_string(), pinned: false });
    keep(list, kept());
}

/// The unpinned projects the list keeps: the setting `project.recent_projects`, but none
/// dropped while a settings file could not be read (its default may stand in for it).
pub fn kept() -> usize {
    if openecraft_core::settings::all_read() { openecraft_core::settings::recent_projects() } else { usize::MAX }
}

/// The projects shown: the pinned ones and the first unpinned ones the setting asks for.
pub fn shown(list: &[Recent]) -> impl Iterator<Item = &Recent> {
    let most = openecraft_core::settings::recent_projects();
    let mut unpinned = 0;
    list.iter().filter(move |r| {
        unpinned += usize::from(!r.pinned);
        r.pinned || unpinned <= most
    })
}

/// Keeps the pinned projects and the first `kept` unpinned ones.
pub fn keep(list: &mut Vec<Recent>, kept: usize) {
    let mut unpinned = 0;
    list.retain(|r| {
        unpinned += usize::from(!r.pinned);
        r.pinned || unpinned <= kept
    });
}

/// Pins or unpins `path`: pinned projects come first, in the order they were pinned.
pub fn pin(list: &mut Vec<Recent>, path: &str, pinned: bool) {
    let Some(i) = list.iter().position(|r| r.path == path) else { return };
    let mut r = list.remove(i);
    r.pinned = pinned;
    let at = list.iter().take_while(|r| r.pinned).count();
    list.insert(at, r);
}

/// Removes `path` from the list.
pub fn forget(list: &mut Vec<Recent>, path: &str) {
    list.retain(|r| r.path != path);
}

/// A list stored by any version, pinned projects first.
pub fn read(mut list: Vec<Recent>) -> Vec<Recent> {
    list.sort_by_key(|r| !r.pinned);
    list
}

/// Storage key of the list with days and pins. The plain paths stay under the key of
/// older versions (`RECENT_KEY`, [`plain_paths`]): an older version reads them and keeps
/// its own list.
pub const KEY: &str = "recent_projects_v2";

/// The list as stored: the one of [`KEY`] (`list`) with the projects an older version
/// added to its own list (`older`) since at the top of the unpinned ones, in the order of
/// the older list (it opened them last), nothing left out (a settings file that could not
/// be read must not shorten it: [`shown`] limits what is shown); without the first the
/// older one.
pub fn load(list: Option<Vec<Recent>>, older: Option<Vec<Recent>>) -> Vec<Recent> {
    let mut list = read(list.unwrap_or_default());
    let added: Vec<Recent> = older.unwrap_or_default().into_iter().filter(|r| !list.iter().any(|l| l.path == r.path)).collect();
    let at = list.iter().take_while(|r| r.pinned).count();
    list.splice(at..at, added.into_iter().map(|r| Recent { pinned: false, ..r }));
    list
}

/// The paths of the list, for older versions.
pub fn plain_paths(list: &[Recent]) -> Vec<String> {
    list.iter().map(|r| r.path.clone()).collect()
}

// ------------------------------------------------------------------ basic projects

/// Storage key of the names of the project templates (basic projects) used lately.
pub const TEMPLATES_KEY: &str = "recent_project_templates";

/// Templates the list keeps.
pub const TEMPLATES_KEPT: usize = 5;

/// Puts the template `name` at the top of the templates used lately.
pub fn remember_template(list: &mut Vec<String>, name: &str) {
    list.retain(|n| n != name);
    list.insert(0, name.to_string());
    list.truncate(TEMPLATES_KEPT);
}

/// `items` with those named in `recent` first, in its order, then the others as they were.
pub fn recent_first<T>(items: Vec<T>, name: impl Fn(&T) -> String, recent: &[String]) -> Vec<T> {
    let mut items: Vec<(usize, T)> = items.into_iter().map(|t| (recent.iter().position(|n| *n == name(&t)).unwrap_or(usize::MAX), t)).collect();
    items.sort_by_key(|(rank, _)| *rank);
    items.into_iter().map(|(_, t)| t).collect()
}

/// The group of File › Open a project is listed in, by the day it was last opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum When {
    Pinned,
    Today,
    Yesterday,
    LastWeek,
    Older,
}

impl When {
    pub fn title(self) -> &'static str {
        match self {
            When::Pinned => openecraft_i18n::tr_const!("Pinned"),
            When::Today => openecraft_i18n::tr_const!("Today"),
            When::Yesterday => openecraft_i18n::tr_const!("Yesterday"),
            When::LastWeek => openecraft_i18n::tr_const!("Last 7 days"),
            When::Older => openecraft_i18n::tr_const!("Older"),
        }
    }
}

/// The group of `r` on the day `today` (`YYYY-MM-DD`); one without a day is older.
pub fn when(r: &Recent, today: &str) -> When {
    if r.pinned {
        return When::Pinned;
    }
    match (day_number(&r.date), day_number(today)) {
        (Some(d), Some(t)) if d >= t => When::Today,
        (Some(d), Some(t)) if t - d == 1 => When::Yesterday,
        (Some(d), Some(t)) if t - d <= 7 => When::LastWeek,
        _ => When::Older,
    }
}

/// Days since 1970-01-01 of a day `YYYY-MM-DD` (civil calendar).
fn day_number(day: &str) -> Option<i64> {
    let mut parts = day.trim().splitn(3, '-').map(|p| p.parse::<i64>().ok());
    let (y, m, d) = (parts.next()??, parts.next()??, parts.next()??);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

#[cfg(test)]
mod tests;
