//! The rule of a library sync (roadmap 3.13 PR 4, `docs/roadmap/plans/3-13-library-hashes.md`,
//! section 5): the items of another folder of the same layout (another project folder, or a
//! folder holding `library/<standard>/<kind>/` files) are matched with the project's by ID,
//! else by kind and key, and compared by their hashes and the chains of their histories
//! (`store::history`), so that no sync takes an older copy of an item over a newer one or
//! brings back an item the project removed.
//!
//! [`plan`] is the rule without files: the case of every item ([`Case`]); only the cases
//! [`Case::taken_by_default`] are taken without a decision ([`Row::by_default`]: unless another item
//! of the project holds the key and stays), the others are reported with both
//! dates. [`apply`] gives the project with the items taken (through the library files, as an
//! open reads them: `storage::library::with_files`) and what the save that writes the take
//! records ([`history::Synced`]): the source's revisions of each item the project's history
//! lacks, then one entry of the command `sync_library`. The sync writes no history itself; the
//! front end leaves the notes on its session's writer ([`history::Writer::note_sync`]) before it
//! makes the take one undo step. [`sync`] reads both folders and gives the answer of the tool
//! `sync_library`, the same for the command line and the editor's host.

use crate::fsys::FileSystem;
use crate::model::Project;
use crate::storage::library::{self, Item};
use crate::storage::Files;
use crate::store::history::{self, Entry, LibraryHistory, Line, Synced, VERSION};
use openecraft_i18n::tr_fmt;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::UNIX_EPOCH;

/// One side of a sync: its items with their hashes, its history and its library files.
#[derive(Clone, Debug, Default)]
pub struct Side {
    pub items: Vec<Item>,
    pub history: LibraryHistory,
    /// The time of the file of an item (UTC) by kind and key: the date of an item without revisions.
    pub times: BTreeMap<(String, String), String>,
    /// The library files by their path in the folder: those of the source are what a take copies.
    pub files: Files,
}

impl Side {
    /// Every hash the item had or replaced in the history, its hash now included.
    fn chain(&self, item: &Item) -> BTreeSet<String> {
        let mut chain: BTreeSet<String> = self.history.chain(&item.kind, &item.id).into_iter().map(str::to_string).collect();
        chain.insert(item.hash.clone());
        chain
    }

    /// The date of the item: that of its revision with its hash now, else the time of its file.
    fn changed(&self, item: &Item) -> Option<String> {
        self.history.of(item).changed.or_else(|| self.times.get(&(item.kind.clone(), item.key.clone())).cloned())
    }

    /// The items of `kind` the history ends with a tombstone, with their last revision: removed.
    fn removed<'a>(&'a self, kind: &'a str) -> impl Iterator<Item = (&'a str, &'a history::Revision)> + 'a {
        self.history.items.iter().filter(move |((k, _), _)| k == kind).filter_map(|((_, id), revisions)| revisions.last().filter(|r| r.hash.is_none()).map(|r| (id.as_str(), r)))
    }
}

/// The case of an item in a sync, as the table of the plan names them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Case {
    /// The same hash on both sides: nothing to do.
    Same,
    /// The project's hash is in the source item's chain: the source is newer.
    SourceNewer,
    /// The source's hash is in the project item's chain: the project is newer and kept.
    OlderInSource,
    /// Neither hash is in the other's chain, or each is (a revert on one side): the user decides.
    BothChanged,
    /// Changed on both sides and neither has revisions: the dates of the files, the user decides.
    NoHistory,
    /// Only in the source, and its ID or hash is in the chain of an item the project removed.
    RemovedInProject,
    /// Only in the source otherwise.
    New,
    /// In the project, and the source's history ends the item with a tombstone whose previous
    /// hash is in the project item's chain: removed only when chosen.
    RemovedInSource,
}

impl Case {
    /// Taken (or removed) without a decision.
    pub fn taken_by_default(self) -> bool {
        matches!(self, Case::SourceNewer | Case::New)
    }

    /// A case the user decides, with a side proposed by the newer date.
    pub fn decided(self) -> bool {
        matches!(self, Case::BothChanged | Case::NoHistory)
    }
}

/// One item of a sync.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Row {
    pub kind: String,
    /// The source's key, else the project's.
    pub key: String,
    pub case: Case,
    /// The project's ID of the item, none for an item only in the source.
    pub project_id: Option<String>,
    pub source_id: Option<String>,
    /// The project's key where it differs from the source's (a rename).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project_key: Option<String>,
    pub project_hash: Option<String>,
    pub source_hash: Option<String>,
    /// The date of each side's item ([`Side`]).
    pub project_changed: Option<String>,
    pub source_changed: Option<String>,
    /// For a case the user decides: the side with the newer date (`source`, `project`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proposed: Option<&'static str>,
    /// The project's ID of another item that holds the source's key: the row is taken only
    /// together with a row that removes or renames that item.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub held_by: Option<String>,
    /// Taken without a decision: [`Case::taken_by_default`], unless the item that holds its key stays.
    #[serde(skip)]
    pub by_default: bool,
}

impl Row {
    /// The name `take` gives the row: `<kind>:<key>`.
    pub fn name(&self) -> String {
        format!("{}:{}", self.kind, self.key)
    }

    /// The ID the item has in the project after a take: the project's (matched by key), else the source's.
    fn id(&self) -> &str {
        self.project_id.as_deref().or(self.source_id.as_deref()).unwrap_or_default()
    }
}

/// The items of a sync with their cases, in the order of the source's items, then those removed in the source.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SyncPlan {
    pub rows: Vec<Row>,
}

/// The rule of a sync of the project (`ours`) from `theirs` ([`Case`]).
pub fn plan(ours: &Side, theirs: &Side) -> SyncPlan {
    let by_id: BTreeMap<(&str, &str), &Item> = ours.items.iter().map(|i| ((i.kind.as_str(), i.id.as_str()), i)).collect();
    let by_key: BTreeMap<(&str, &str), &Item> = ours.items.iter().map(|i| ((i.kind.as_str(), i.key.as_str()), i)).collect();
    let current: BTreeSet<(&str, &str)> = by_id.keys().copied().collect();
    // A project item the source holds by its ID is not matched by key with another.
    let source_ids: BTreeSet<(&str, &str)> = theirs.items.iter().map(|t| (t.kind.as_str(), t.id.as_str())).collect();
    let mut matched = BTreeSet::new();
    let mut rows = Vec::new();
    for t in &theirs.items {
        let o = by_id.get(&(t.kind.as_str(), t.id.as_str())).or_else(|| by_key.get(&(t.kind.as_str(), t.key.as_str())).filter(|o| !source_ids.contains(&(o.kind.as_str(), o.id.as_str())))).copied();
        let mut row = Row { kind: t.kind.clone(), key: t.key.clone(), case: Case::New, project_id: None, source_id: Some(t.id.clone()), project_key: None, project_hash: None, source_hash: Some(t.hash.clone()), project_changed: None, source_changed: theirs.changed(t), proposed: None, held_by: None, by_default: false };
        row.held_by = by_key.get(&(t.kind.as_str(), t.key.as_str())).map(|h| h.id.clone()).filter(|h| Some(h) != o.map(|o| &o.id));
        match o {
            Some(o) => {
                matched.insert((o.kind.as_str(), o.id.as_str()));
                row.project_id = Some(o.id.clone());
                row.project_key = (o.key != t.key).then(|| o.key.clone());
                row.project_hash = Some(o.hash.clone());
                row.project_changed = ours.changed(o);
                row.case = if o.hash == t.hash {
                    Case::Same
                } else {
                    // Each hash in the other's chain: the side that has every revision of the other
                    // (the copied ones of an earlier take) went on after it, such as an undo of a take.
                    let lines = |side: &Side, item: &Item| side.history.revisions(&item.kind, &item.id).iter().map(|r| (r.copy.clone(), r.seq)).collect::<BTreeSet<_>>();
                    let (ours_lines, theirs_lines) = (lines(ours, o), lines(theirs, t));
                    match (theirs.chain(t).contains(&o.hash), ours.chain(o).contains(&t.hash)) {
                        (true, false) => Case::SourceNewer,
                        (false, true) => Case::OlderInSource,
                        (true, true) if theirs_lines.is_subset(&ours_lines) && !ours_lines.is_subset(&theirs_lines) => Case::OlderInSource,
                        (true, true) if ours_lines.is_subset(&theirs_lines) && !theirs_lines.is_subset(&ours_lines) => Case::SourceNewer,
                        (false, false) if ours.history.revisions(&o.kind, &o.id).is_empty() && theirs.history.revisions(&t.kind, &t.id).is_empty() => Case::NoHistory,
                        _ => Case::BothChanged,
                    }
                };
                if row.case.decided() {
                    let newer = |a: &Option<String>, b: &Option<String>| a.as_deref().and_then(history::parse_time) > b.as_deref().and_then(history::parse_time);
                    row.proposed = Some(if newer(&row.source_changed, &row.project_changed) { "source" } else { "project" });
                }
            }
            None => {
                let removed = ours.removed(&t.kind).any(|(id, _)| !current.contains(&(t.kind.as_str(), id)) && (id == t.id || ours.history.chain(&t.kind, id).contains(t.hash.as_str())));
                if removed {
                    let last = ours.removed(&t.kind).filter(|(id, _)| *id == t.id).map(|(_, r)| r.time.clone()).next();
                    row.case = Case::RemovedInProject;
                    row.project_changed = last;
                }
            }
        }
        rows.push(row);
    }
    for o in ours.items.iter().filter(|o| !matched.contains(&(o.kind.as_str(), o.id.as_str()))) {
        let chain = ours.chain(o);
        let tombstone = theirs.removed(&o.kind).find(|(id, last)| (*id == o.id || last.key == o.key) && last.prev.iter().any(|p| chain.contains(p)));
        if let Some((id, last)) = tombstone {
            rows.push(Row { kind: o.kind.clone(), key: o.key.clone(), case: Case::RemovedInSource, project_id: Some(o.id.clone()), source_id: Some(id.to_string()), project_key: None, project_hash: Some(o.hash.clone()), source_hash: None, project_changed: ours.changed(o), source_changed: Some(last.time.clone()), proposed: None, held_by: None, by_default: false });
        }
    }
    // A row whose key another item holds is taken by default only when that item's row is.
    let mut taken: Vec<bool> = rows.iter().map(|r| r.case.taken_by_default()).collect();
    loop {
        let freed: BTreeSet<(String, String)> = rows.iter().zip(&taken).filter(|(_, t)| **t).filter_map(|(r, _)| Some((r.kind.clone(), r.project_id.clone()?))).collect();
        let mut changed = false;
        for (r, t) in rows.iter().zip(taken.iter_mut()) {
            if *t && r.held_by.as_ref().is_some_and(|h| !freed.contains(&(r.kind.clone(), h.clone()))) {
                *t = false;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    for (r, t) in rows.iter_mut().zip(taken) {
        r.by_default = t;
    }
    SyncPlan { rows }
}

/// The project with the rows `chosen` of `plan` taken from `theirs` (an item replaced, added,
/// or for [`Case::RemovedInSource`] removed), and the notes for the save that writes it; none
/// when nothing is to be taken. An item matched by key keeps the project's ID.
pub fn apply(prj: &Project, ours: &Side, theirs: &Side, plan: &SyncPlan, chosen: impl Fn(&Row) -> bool) -> Result<Option<(Project, Vec<Synced>)>, String> {
    let rows: Vec<&Row> = plan.rows.iter().filter(|r| r.case != Case::Same && chosen(r)).collect();
    if rows.is_empty() {
        return Ok(None);
    }
    // The source's files by kind and key.
    let mut source: BTreeMap<(String, String), (&String, &Vec<u8>)> = BTreeMap::new();
    for (rel, content) in &theirs.files {
        if let Some(item) = library::item_of_file(rel, content) {
            source.insert((item.kind, item.key), (rel, content));
        }
    }
    // The file of an item that holds the key of a taken one would be overwritten: only when it goes too.
    let freed: BTreeSet<(&str, &str)> = rows.iter().filter_map(|r| Some((r.kind.as_str(), r.project_id.as_deref()?))).collect();
    if let Some(row) = rows.iter().find(|r| r.case != Case::RemovedInSource && r.held_by.as_deref().is_some_and(|h| !freed.contains(&(r.kind.as_str(), h)))) {
        return Err(tr_fmt!("{} cannot be taken: another library item of the project has this key and is kept (take that item's row too, or rename it first)", row.name()));
    }
    let kinds: BTreeSet<String> = rows.iter().map(|r| r.kind.clone()).collect();
    let mut next = library::with_files(prj, &kinds, |files| {
        let mut own: BTreeMap<(String, String), String> = BTreeMap::new();
        for (rel, content) in files.iter() {
            if let Some(item) = library::item_of_file(rel, content) {
                own.insert((item.kind, item.id), rel.clone());
            }
        }
        // Every file taken away before any is written: a removed item's path may be that of a taken one.
        for row in &rows {
            if let Some(rel) = row.project_id.as_ref().and_then(|id| own.get(&(row.kind.clone(), id.clone()))) {
                files.remove(rel);
            }
        }
        for row in rows.iter().filter(|r| r.case != Case::RemovedInSource) {
            let (rel, content) = source.get(&(row.kind.clone(), row.key.clone())).ok_or_else(|| tr_fmt!("The source has no file of the library item {}", row.name()))?;
            let content = match &row.project_id {
                Some(id) if row.source_id.as_ref() != Some(id) => {
                    let mut envelope: Value = serde_json::from_slice(content).map_err(|e| e.to_string())?;
                    envelope["id"] = json!(id);
                    serde_json::to_vec(&envelope).map_err(|e| e.to_string())?
                }
                _ => content.to_vec(),
            };
            files.insert(rel.to_string(), content);
        }
        Ok(())
    })?;
    // An ID derived from the key is no entry of `library_ids`: named there, the front end's fix-up
    // of the IDs (`Project::follow_library_ids`) keeps it instead of giving the new key a new one.
    for row in rows.iter().filter(|r| r.case != Case::RemovedInSource && !Project::ONE_ITEM_KINDS.contains(&r.kind.as_str())) {
        next.library_ids.entry(row.kind.clone()).or_default().entry(row.key.clone()).or_insert_with(|| row.id().to_string());
    }
    let notes = rows.iter().map(|row| synced(ours, theirs, row)).collect();
    Ok(Some((next, notes)))
}

/// What the save that writes the take of `row` records.
fn synced(ours: &Side, theirs: &Side, row: &Row) -> Synced {
    let id = row.id().to_string();
    let known: BTreeSet<(&str, u64)> = ours.history.revisions(&row.kind, &id).iter().map(|r| (r.copy.as_str(), r.seq)).collect();
    let copied = row.source_id.as_ref().map(|sid| theirs.history.revisions(&row.kind, sid)).unwrap_or_default();
    let copied = copied
        .iter()
        .filter(|r| !known.contains(&(r.copy.as_str(), r.seq)))
        .map(|r| Line {
            v: VERSION,
            copy: r.copy.clone(),
            seq: r.seq,
            client: r.client.clone(),
            session: r.session.clone(),
            time: r.time.clone(),
            front_end: r.front_end.clone(),
            author: r.author.clone(),
            command: r.command.clone(),
            library: vec![Entry { kind: row.kind.clone(), id: id.clone(), key: r.key.clone(), hash: r.hash.clone(), prev: r.prev.clone() }],
        })
        .collect();
    // A take over a change of the project names the source's head too: the two chains join.
    let prev = match (row.case.decided(), &row.source_hash) {
        (true, Some(head)) => vec![head.clone()],
        _ => Vec::new(),
    };
    let hash = if row.case == Case::RemovedInSource { None } else { row.source_hash.clone() };
    Synced { kind: row.kind.clone(), id, hash, prev, copied }
}

/// The side of the library files below the folder `dir`, with its history.
pub fn side_of(fs: &dyn FileSystem, dir: &Path) -> Result<Side, String> {
    let mut files = Files::new();
    let mut times = BTreeMap::new();
    let mut stack = vec![dir.join(library::DIR)];
    while let Some(at) = stack.pop() {
        for entry in fs.list(&at).unwrap_or_default() {
            if entry.stat.is_dir {
                stack.push(entry.path);
                continue;
            }
            let rel = entry.path.strip_prefix(dir).map(|p| p.to_string_lossy().replace('\\', "/")).unwrap_or_default();
            if !library::is_file(&rel) {
                continue;
            }
            let content = fs.read(&entry.path).map_err(|e| tr_fmt!("Cannot read {}: {}", entry.path.display(), openecraft_i18n::io_error(&e)))?;
            if let (Some(item), Some(ms)) = (library::item_of_file(&rel, &content), entry.stat.modified.and_then(|m| m.duration_since(UNIX_EPOCH).ok())) {
                times.insert((item.kind, item.key), crate::engine::journal::utc_time(u64::try_from(ms.as_millis()).unwrap_or(u64::MAX)));
            }
            files.insert(rel, content);
        }
    }
    let items = library::items_of(&files)?.items;
    Ok(Side { items, history: history::library(fs, dir), times, files })
}

/// The folder of a source given as a folder or as a file in it (a manifest).
pub fn folder_of(fs: &dyn FileSystem, path: &Path) -> Result<std::path::PathBuf, String> {
    let dir = match fs.stat(path) {
        Ok(stat) if stat.is_dir => path.to_path_buf(),
        Ok(_) => path.parent().map(Path::to_path_buf).unwrap_or_default(),
        Err(e) => return Err(tr_fmt!("Cannot read {}: {}", path.display(), openecraft_i18n::io_error(&e))),
    };
    if !fs.stat(&dir.join(library::DIR)).is_ok_and(|s| s.is_dir) {
        return Err(tr_fmt!("{} holds no library items (no folder library)", dir.display()));
    }
    Ok(dir)
}

/// Both sides of a sync of the project `prj` (in the folder `folder`, none: not in one, no
/// history) from `source` (a folder or a file in it): the source's folder, the project's side
/// with its items as the project holds them now, and the source's side.
pub fn sides(fs: &dyn FileSystem, prj: &Project, folder: Option<&Path>, source: &Path) -> Result<(std::path::PathBuf, Side, Side), String> {
    let source_dir = folder_of(fs, source)?;
    let theirs = side_of(fs, &source_dir)?;
    let mut ours = match folder {
        Some(dir) => side_of(fs, dir)?,
        None => Side::default(),
    };
    // The items as the project holds them now, not as its folder was last written.
    ours.items = library::items(prj)?.items;
    ours.files.clear();
    Ok((source_dir, ours, theirs))
}

/// What a sync gives the tool: its answer and, unless it was a dry run or nothing is taken,
/// the project with the take and the notes for its save.
#[derive(Debug)]
pub struct Outcome {
    pub answer: Value,
    pub taken: Option<(Project, Vec<Synced>)>,
}

/// The tool `sync_library`: the project `prj` (in the folder `folder`, none: not in one, no
/// history) synchronized from the folder `source`; `take` names further rows to take
/// (`<kind>:<key>`, [`Row::name`]) beside those taken by default; `dry_run` takes nothing.
pub fn sync(fs: &dyn FileSystem, prj: &Project, folder: Option<&Path>, source: &Path, dry_run: bool, take: &[String]) -> Result<Outcome, String> {
    let (source_dir, ours, theirs) = sides(fs, prj, folder, source)?;
    let plan = plan(&ours, &theirs);
    let named: BTreeSet<&str> = take.iter().map(|t| t.trim()).filter(|t| !t.is_empty()).collect();
    if let Some(unknown) = named.iter().find(|n| !plan.rows.iter().any(|r| r.name() == **n && r.case != Case::Same)) {
        return Err(tr_fmt!("{} is no library item of the sync that can be taken (names are <kind>:<key>, as the dry run lists them)", unknown));
    }
    let chosen = |r: &Row| r.by_default || named.contains(r.name().as_str());
    let taken = if dry_run { None } else { apply(prj, &ours, &theirs, &plan, chosen)? };
    let answer = sync_json(&plan, &source_dir, dry_run, &chosen);
    Ok(Outcome { answer, taken })
}

/// The answer of the tool `sync_library` for `plan`: every row that is not the same on both
/// sides with whether it is taken (in a dry run: would be), and the counts.
pub fn sync_json(plan: &SyncPlan, source: &Path, dry_run: bool, chosen: &dyn Fn(&Row) -> bool) -> Value {
    let rows: Vec<Value> = plan
        .rows
        .iter()
        .filter(|r| r.case != Case::Same)
        .map(|r| {
            let mut v = json!(r);
            v["name"] = json!(r.name());
            v["taken"] = json!(chosen(r));
            v
        })
        .collect();
    let taken = rows.iter().filter(|r| r["taken"] == true).count();
    let mut notes = Vec::new();
    let undated = plan.rows.iter().filter(|r| r.case == Case::NoHistory).count();
    if undated > 0 {
        notes.push(tr_fmt!("{} library items were changed on both sides without a history: their dates are those of their files", undated));
    }
    json!({
        "source": crate::fsys::display_path(source),
        "dry_run": dry_run,
        "items": rows,
        "same": plan.rows.iter().filter(|r| r.case == Case::Same).count(),
        "taken": taken,
        "kept": plan.rows.iter().filter(|r| r.case != Case::Same).count() - taken,
        "notes": notes,
    })
}

/// The by-name imports of the front ends (3.13 PR 6: company forms, property libraries): the
/// items of `incoming`, the project `prj` with an imported library merged into a copy of it,
/// whose hash differs from that of the project's item of the same kind and key and is in that
/// item's chain in the history of the folder `dir`: older revisions of items the project holds,
/// which the import leaves out. As kind and key; an item the merge added or changed to a hash the
/// history does not know is not older.
pub fn older(fs: &dyn FileSystem, dir: &Path, prj: &Project, incoming: &Project) -> Result<BTreeSet<(String, String)>, String> {
    let history = history::library(fs, dir);
    if history.items.is_empty() {
        return Ok(BTreeSet::new());
    }
    let ours = library::items(prj)?.items;
    let by_key: BTreeMap<(&str, &str), &Item> = ours.iter().map(|i| ((i.kind.as_str(), i.key.as_str()), i)).collect();
    let older = library::items(incoming)?
        .items
        .into_iter()
        .filter(|t| by_key.get(&(t.kind.as_str(), t.key.as_str())).is_some_and(|o| o.hash != t.hash && history.chain(&o.kind, &o.id).contains(t.hash.as_str())))
        .map(|t| (t.kind, t.key))
        .collect();
    Ok(older)
}

#[cfg(test)]
mod tests;
