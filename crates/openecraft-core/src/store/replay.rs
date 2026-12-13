//! The replay of the operation journal on open (plan 3.26 PR 3): the lines of `journal/`
//! after the last folded number (`journal/seq.json`) are transactions the files of the
//! project folder do not hold yet (the program was ended before their fold). Opening the
//! folder applies them again ([`Pending::replay`], through `engine::replay`): an op whose
//! target holds its new value counts as applied, one that holds its old value is applied, a
//! stale one is merged where it and the files changed different properties and is a
//! conflict otherwise. The hash check ([`ProjectFolder::changed_since_fold`]) tells whether
//! the files changed since the last fold (a `git pull`, a branch switch, another program):
//! the replay is then one over foreign changes. The session folds the replayed project and
//! then drops the segments it replayed ([`drop_replayed`]); until then a crash replays them
//! again, which changes nothing that is applied already.
//!
//! [`ProjectFolder::changed_since_fold`]: crate::store::ProjectFolder::changed_since_fold

use super::journal::{self, segments};
use crate::engine::journal::Line;
use crate::engine::replay::{self, Report};
use crate::fsys::FileSystem;
use crate::model::Project;
use openecraft_i18n::{io_error, tr, tr_fmt};
use std::io;
use std::path::Path;

/// The lines of a journal that are not folded, in the order of their numbers.
#[derive(Debug, Default)]
pub struct Pending {
    lines: Vec<Line>,
    /// The segments read whole: all their lines are replayed or folded, so they go after the next fold.
    segments: Vec<String>,
    /// Segments, or lines of them, that cannot be read: they stay.
    errors: Vec<String>,
    /// The highest number of the lines of the host taken over ([`pending_taken_over`]): how
    /// far the new host read them ([`journal::write_cut`]).
    taken_over: u64,
    /// The lowest number not folded of the segments of sessions that run now
    /// ([`journal::is_live`]): left to their program, neither replayed nor dropped.
    live: Option<u64>,
}

/// What [`Pending::replay`] did.
#[derive(Clone, Debug, Default)]
pub struct Replayed {
    pub report: Report,
    /// The highest number replayed: a fold that records it or a higher one holds the lines.
    pub seq: u64,
    /// The segments read whole ([`drop_replayed`] after the fold).
    pub segments: Vec<String>,
    pub errors: Vec<String>,
    /// The files changed since the last fold (the hash check failed): the lines were replayed over foreign changes.
    pub foreign: bool,
    /// Lines of a session that runs now were left to its program ([`Pending::has_live`]).
    pub live: bool,
}

/// The lines of the journal of the project folder `project_dir` after the folded number; none without a journal.
pub fn pending(fs: &dyn FileSystem, project_dir: &Path) -> io::Result<Pending> {
    pending_taken_over(fs, project_dir, None)
}

/// [`pending`] for the new host of a share that took over from the host of `from` (client
/// and session of its journal): that host's lines are replayed though its program still holds
/// them as live (a host stalled or asleep on another computer; the lease, not the lock, says
/// who writes), up to its last complete line.
pub fn pending_taken_over(fs: &dyn FileSystem, project_dir: &Path, from: Option<(u16, &str)>) -> io::Result<Pending> {
    let folded = journal::folded_seq(fs, project_dir)?;
    let read = segments(fs, project_dir)?;
    let mut pending = Pending { errors: read.unreadable.iter().map(|(name, e)| format!("{name}: {}", io_error(e))).collect(), ..Pending::default() };
    let taken_over = |name: &str| {
        let (other, client, _, session, _, _) = journal::segment_key(name);
        !other && from.is_some_and(|(c, s)| c == client && s == session)
    };
    for segment in read.segments {
        if journal::is_live(fs, project_dir, &segment.name) && !taken_over(&segment.name) {
            // Another program has the folder open: its lines are not in the files yet, and its fold puts them there.
            let first = segment.lines.iter().map(|l| l.seq).filter(|&seq| seq > folded).min();
            pending.live = pending.live.into_iter().chain(first).min();
            continue;
        }
        if taken_over(&segment.name) {
            pending.taken_over = pending.taken_over.max(segment.lines.iter().map(|l| l.seq).max().unwrap_or(0));
        }
        match &segment.error {
            Some(e) => pending.errors.push(format!("{} ({}): {}", segment.name, e.line, e.message)),
            None => pending.segments.push(segment.name.clone()),
        }
        pending.lines.extend(segment.lines.into_iter().filter(|l| l.seq > folded));
    }
    // In the order of their numbers; lines of one number from two sessions in the order of their segments.
    pending.lines.sort_by_key(|l| l.seq);
    Ok(pending)
}

impl Pending {
    /// No line to replay.
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// The segments to drop after the next fold, though no line is replayed (all are folded).
    pub fn segments(&self) -> &[String] {
        &self.segments
    }

    /// The journal holds lines of a session that runs now, not in the files yet: another
    /// program has the folder open ([`journal::is_live`]).
    pub fn has_live(&self) -> bool {
        self.live.is_some()
    }

    /// The highest number of the lines of the host taken over that were read ([`pending_taken_over`]); 0 without one.
    pub fn taken_over_seq(&self) -> u64 {
        self.taken_over
    }

    /// The highest number of the lines to replay; 0 without one.
    pub fn max_seq(&self) -> u64 {
        self.lines.iter().map(|l| l.seq).max().unwrap_or(0)
    }

    /// Replays the lines over `prj` and keeps them: for every state of an undo history (a
    /// takeover, `History::rebase`), [`Pending::replay`] for the report.
    pub fn replay_over(&self, prj: &mut Project) -> Report {
        let mut report = Report::default();
        for line in &self.lines {
            replay::replay(prj, line, &mut report);
        }
        report
    }

    /// Replays the lines over `prj`, the project of the files; `foreign`: the files changed
    /// since the last fold.
    pub fn replay(self, prj: &mut Project, foreign: bool) -> Replayed {
        let report = self.replay_over(prj);
        // Never a number at or above a line of a running session: a fold that records it would count that line as folded.
        let seq = self.lines.iter().map(|l| l.seq).max().unwrap_or(0).min(self.live.map_or(u64::MAX, |first| first - 1));
        Replayed { report, seq, segments: self.segments, errors: self.errors, foreign, live: self.live.is_some() }
    }
}

impl Replayed {
    /// The notes for the user, in the language of the moment.
    pub fn notes(&self) -> Vec<String> {
        let r = &self.report;
        let mut notes = Vec::new();
        if r.changed() {
            notes.push(match self.foreign {
                true => tr_fmt!("{} changes of the operation journal were not in the files yet: they were replayed over the files another program changed since", r.applied + r.merged),
                false => tr_fmt!("{} changes of the operation journal were not in the files yet: they were replayed", r.applied + r.merged),
            });
        }
        if !r.conflicts.is_empty() {
            notes.push(tr_fmt!("{} changes of the operation journal conflict with changes made to the files meanwhile: the files keep their values", r.conflicts.len()));
        }
        if r.lost > 0 {
            notes.push(tr_fmt!("{} changes of whole fields in the operation journal cannot be replayed: the journal does not hold their values", r.lost));
        }
        if self.live {
            notes.push(tr("Another program that has the project open has changes in the operation journal that are not in the files yet: they are left to it").to_string());
        }
        notes.extend(self.errors.iter().map(|e| tr_fmt!("A segment of the operation journal cannot be read and stays: {}", e)));
        notes
    }
}

/// Removes the segments `names` of the journal of `project_dir` once a fold recorded `seq`
/// or a higher number: those whose lines all have such a number. Their lines go to the
/// history first ([`crate::store::history::keep`]). Returns how many went.
pub fn drop_replayed(fs: &dyn FileSystem, project_dir: &Path, names: &[String], seq: u64) -> usize {
    let dir = project_dir.join(journal::DIR);
    let read = |name: &String| Some((name.clone(), fs.read(&dir.join(name)).ok()?));
    // A segment's lines after its cut are never read (a host that lost the folder of a share wrote them).
    let folded: Vec<(String, Vec<u8>)> = names.iter().filter_map(read).filter(|(name, bytes)| journal::counted_max_seq(fs, project_dir, name, bytes) <= seq).collect();
    if journal::remove_kept(fs, project_dir, &folded) == 0 {
        return 0;
    }
    let gone: Vec<&String> = folded.iter().map(|(name, _)| name).filter(|name| !fs.exists(&dir.join(name))).collect();
    for name in &gone {
        // The lock file a killed program left: no other holder has it.
        let (other, client, _, session, _, _) = journal::segment_key(name);
        let live = dir.join(journal::live_name(client, &session));
        if !other && !fs.is_held(&live) {
            _ = fs.remove_file(&live);
            // The cut goes with the last segment of its session, whose program writes no more.
            let left = journal::segments(fs, project_dir).is_ok_and(|read| read.segments.iter().any(|s| journal::segment_key(&s.name).3 == session && journal::segment_key(&s.name).1 == client));
            if !left {
                _ = fs.remove_file(&dir.join(journal::cut_name(client, &session)));
            }
        }
    }
    gone.len()
}

#[cfg(test)]
mod tests;
