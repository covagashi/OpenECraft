//! The session as the host of its project folder for the other programs on this computer
//! that open it (plan 3.26 PR 5, `openecraft_core::store::local`): a command line run or an
//! agent asks it to fold before it reads the files and sends it its transactions, which
//! become steps of this session's history and lines of its journal. Also the flush and
//! fold when the window goes to the background ([`Session::window_focused`]).
//!
//! A session that opens a folder another program hosts (a second editor) follows it as a
//! guest ([`Joined`]) instead of journaling beside it: its transactions go to the host, and
//! the host's come back as changes no undo takes back. When the host goes, the session
//! takes over ([`Session::take_over_host`]): it hosts the folder, replays what the old
//! host's journal holds that it lacks, numbers its lines after every number it saw and
//! journals what the old host never confirmed; or it follows the program that took over first.

use super::Session;
use openecraft_core::engine::journal::Line;
use openecraft_core::engine::{self, log, replay as engine_replay, Txn};
use openecraft_core::model::Project;
use openecraft_core::store::local::guest::{Event, Guest};
use openecraft_core::store::{journal, layout, local, replay, share, ProjectFolderStore, ProjectStore};
use openecraft_i18n::{tr, tr_fmt};
use std::collections::{BTreeMap, VecDeque};
use std::path::Path;
use std::sync::Arc;

/// The host a session follows ([`Session::follows_host`]).
pub(crate) struct Joined {
    guest: Guest,
    /// The transactions sent that the host did not confirm yet, by the number of their step in the log.
    unconfirmed: Vec<(u64, Txn)>,
    /// The highest number of the host's journal this session holds: the files read and the transactions after them, its own too.
    received: u64,
    /// The highest number of the host's journal this session heard of (also of its own transactions).
    seen: u64,
    /// The number the host gave the last of this session's transactions it confirmed: the
    /// host confirms them in order, so a transaction it published up to this number that is
    /// not this session's own is another program's.
    own: u64,
    /// This session's transactions the host confirmed and has not published yet (nor do the
    /// files read last hold them), by the number it gave them: steps of its history already.
    mine: BTreeMap<u64, Txn>,
    /// Transactions the host published, oldest first, not sorted yet into this session's own
    /// (a step of its history already) and those of the others: one after [`Joined::own`]
    /// while a sent one is not confirmed may be its own ([`Joined::sort_published`]).
    held: VecDeque<(u64, Txn)>,
    /// The transactions the host published, for files read again that do not hold them yet (read before they came).
    recent: VecDeque<Line>,
    /// Events kept for the end of an edit.
    waiting: Vec<Event>,
    /// Whether the session was told that the host does not take its changes ([`Event::NotAdmitted`]): told once.
    not_admitted: bool,
}

impl Joined {
    /// Sorts the transactions the host published, oldest first, as far as it can: one in
    /// the files read again is dropped; this session's own is a step of its history
    /// already, which a replay over its undo states would empty, and is kept for files read
    /// again only; another program's goes to `lines` too. It stops at one that may still be
    /// this session's own.
    fn sort_published(&mut self, lines: &mut Vec<Line>) {
        while let Some((seq, txn)) = self.held.front() {
            let seq = *seq;
            if seq > self.received {
                let own = self.mine.remove(&seq).is_some();
                if !own && seq > self.own && !self.unconfirmed.is_empty() {
                    return;
                }
                let line = Line::at(seq, 0, "", txn, txn.time_ms);
                self.recent.push_back(line.clone());
                if self.recent.len() > RECENT {
                    self.recent.pop_front();
                }
                if !own {
                    lines.push(line);
                }
            }
            self.received = self.received.max(seq);
            self.held.pop_front();
        }
    }
}

/// A session whose folder lies on a share that could neither host it under the lease nor join
/// its host ([`Session::host_or_join_share`]: the share failed for a moment, the old host's
/// journal could not be read at a takeover): without a lease nothing fences a write, so it
/// writes nothing to the folder, neither journal nor fold, and tries again
/// ([`Session::retry_hosting`]), sending or journaling what it holds then.
pub(crate) struct Unhosted {
    /// The transactions no host confirmed, by step.
    resend: Vec<(u64, Txn)>,
    /// The highest number of a host's journal the session saw.
    seen: u64,
    /// The last step of the log then: those after it go along.
    step: u64,
    /// When it tries again (milliseconds of the session's clock).
    at: u64,
    /// Why, in the language of the moment.
    why: String,
}

impl Unhosted {
    pub(crate) fn retry_at(&self) -> u64 {
        self.at
    }

    /// Why no fold writes the folder.
    pub(crate) fn why(&self) -> String {
        self.why.clone()
    }
}

/// How long a session waits before it tries a folder on a share again that it could neither host nor join (milliseconds).
const UNHOSTED_RETRY: u64 = 2_000;

/// The host's transactions a guest keeps for files read again ([`Joined::recent`]).
const RECENT: usize = 4096;

/// How often a session asks for the host that holds the lock of the folder but has not
/// written its session file yet ([`Session::host_or_join`]), and how long it waits between.
const ANNOUNCE_TRIES: usize = 250;
const ANNOUNCE_WAIT: std::time::Duration = std::time::Duration::from_millis(20);

/// How long a host that closes answers the guests of this program at most ([`Session::answer_last_requests`]).
const LAST_ANSWERS: std::time::Duration = std::time::Duration::from_secs(10);

/// The transaction of a step of the log to send or journal: an undo or redo with the command
/// `undo` or `redo`.
pub(super) fn step_txn(entry: &log::Entry) -> Txn {
    match entry.kind {
        log::Kind::Do => entry.txn.clone(),
        log::Kind::Undo => Txn { command: "undo".into(), ..entry.txn.clone() },
        log::Kind::Redo => Txn { command: "redo".into(), ..entry.txn.clone() },
    }
}

/// Keeps the line `seq` of the step `step` a host on a share journaled ([`Session::leave_lost_host`]), at most [`RECENT`].
pub(super) fn keep_own_line(lines: &mut VecDeque<(u64, u64, Txn)>, seq: u64, step: u64, txn: &Txn) {
    lines.push_back((seq, step, txn.clone()));
    if lines.len() > RECENT {
        lines.pop_front();
    }
}

/// Whether a guest sends the step: not a change of others or a replacement.
fn sent(txn: &Txn) -> bool {
    txn.ops.iter().all(|op| matches!(op, openecraft_core::engine::Op::Typed(_)))
}

impl Session {
    /// Hosts the project folder of `manifest` for the journal of this session ([`Session::is_host`]),
    /// or follows the program that hosts it, sending it `resend` first: the host it follows.
    /// Neither without a journal or when no host can start (no sockets, as in the browser),
    /// nor when the program that holds the lock does not say where it listens within
    /// [`ANNOUNCE_TRIES`]: a program that took the lock writes its session file a moment later.
    pub(super) fn host_or_join(&mut self, manifest: &Path, resend: Vec<(u64, Txn)>) -> Option<Joined> {
        self.leave_host();
        let dir = manifest.parent()?;
        let options = self.share.clone().or_else(|| share::on_share(&openecraft_core::fsys::Native, dir).then(share::Options::default));
        if let Some(options) = options {
            return self.host_or_join_share(manifest, dir, resend, &options);
        }
        for _ in 0..ANNOUNCE_TRIES {
            let journal = self.journal.as_ref()?;
            match local::Host::start(openecraft_core::fsys::native(), dir, journal.client(), journal.session(), journal.seq(), "editor", self.wake_fn()) {
                Ok(Some(host)) => {
                    self.host = Some(host);
                    return None;
                }
                Ok(None) => {}
                Err(_) => return None,
            }
            match local::Client::join(&openecraft_core::fsys::Native, dir) {
                Ok(local::Join::Joined(client)) => {
                    let guest = Guest::start(client, manifest, resend.clone(), self.wake_fn()).ok()?;
                    return Some(Joined { guest, unconfirmed: resend, received: 0, seen: 0, own: 0, mine: BTreeMap::new(), held: VecDeque::new(), recent: VecDeque::new(), waiting: Vec::new(), not_admitted: false });
                }
                // The host closed meanwhile: this session may host now.
                Ok(local::Join::Alone) => {}
                // Its session file is not written yet.
                Err(_) => std::thread::sleep(ANNOUNCE_WAIT),
            }
        }
        None
    }

    /// [`Session::host_or_join`] of a folder on a network share: hosts it under the lease, whose
    /// folds are staged in its fence ([`Session::host_under_lease`]), or follows its host over the network.
    /// Only a host that has not written where it is reached yet is asked again; a share that
    /// cannot be read is not (each try waits for the share).
    /// shortcut: a guest whose host went without handing over asks again at every frame until
    /// the lease runs out (2 minutes), then takes over
    /// shortcut: the claim and the connection run on the thread of the session (a job of `openecraft-jobs` is to come)
    fn host_or_join_share(&mut self, manifest: &Path, dir: &Path, resend: Vec<(u64, Txn)>, options: &share::Options) -> Option<Joined> {
        if self.journal.is_none() {
            match journal::Journal::open(openecraft_core::fsys::native(), dir, self.prj.client) {
                Ok(journal) => self.journal = Some(journal),
                Err(e) => return self.unhost(resend, openecraft_i18n::io_error(&e)),
            }
        }
        let mut why = String::new();
        for _ in 0..ANNOUNCE_TRIES {
            let journal = self.journal.as_ref()?;
            let me = share::Me { client: journal.client(), session: journal.session(), seq: journal.seq(), app: "editor" };
            let clock = Arc::clone(&self.clock);
            match share::open(openecraft_core::fsys::native(), dir, &me, options, Arc::new(move || clock()), self.wake_fn()) {
                Ok(share::Opened::Host(host)) => {
                    self.lease = host.lease().cloned();
                    self.host = Some(*host);
                    return None;
                }
                Ok(share::Opened::Guest(client)) => match Guest::start(client, manifest, resend.clone(), self.wake_fn()) {
                    Ok(guest) => {
                        self.unhosted = None;
                        return Some(Joined { guest, unconfirmed: resend, received: 0, seen: 0, own: 0, mine: BTreeMap::new(), held: VecDeque::new(), recent: VecDeque::new(), waiting: Vec::new(), not_admitted: false });
                    }
                    Err(e) => return self.unhost(resend, openecraft_i18n::io_error(&e)),
                },
                // The host has not written where it is reached yet.
                Err(share::Unopened::NotAnnounced(not)) => {
                    why = not;
                    std::thread::sleep(ANNOUNCE_WAIT);
                }
                Err(share::Unopened::Failed(failed)) => return self.unhost(resend, failed),
            }
        }
        self.unhost(resend, why)
    }

    /// This session could neither host its folder on a share nor join its host, for `why`: it
    /// drops its journal and writes nothing to the folder until it tries again ([`Unhosted`]),
    /// told once, not at every try. Never a guest (none).
    fn unhost(&mut self, resend: Vec<(u64, Txn)>, why: String) -> Option<Joined> {
        let why = tr_fmt!("This window can neither host the project on the share nor reach the program that hosts it ({}): it writes nothing to the project folder and tries again", why);
        if self.unhosted.is_none() {
            self.replay_notes.push(why.clone());
        }
        let seen = self.unhosted.as_ref().map_or(0, |u| u.seen);
        let step = self.history.log().entries().last().map_or(0, |e| e.seq);
        self.journal = None;
        self.unhosted = Some(Unhosted { resend, seen, step, at: (self.clock)().saturating_add(UNHOSTED_RETRY), why });
        None
    }

    /// A session that could neither host nor join its folder on a share tries again when it is
    /// time ([`Unhosted`]): it hosts and journals what no host confirmed and the steps made
    /// meanwhile (the next fold writes them), or follows the host and sends them. It stays
    /// unhosted until either is done.
    fn retry_hosting(&mut self) -> bool {
        let now = (self.clock)();
        let Some(u) = self.unhosted.as_mut().filter(|u| now >= u.at) else { return false };
        u.at = u64::MAX;
        let (mut resend, seen, step) = (u.resend.clone(), u.seen, u.step);
        let entries = self.history.log().entries();
        // The log starts anew with a replacement: all of it is after.
        let restarted = entries.last().is_some_and(|last| last.seq < step);
        resend.extend(entries.iter().filter(|e| restarted || e.seq > step).map(|e| (e.seq, step_txn(e))).filter(|(_, txn)| sent(txn)));
        self.host_or_follow_after(resend, seen);
        true
    }

    /// A new host on a share that could not read the journal of the host before or record how
    /// far it read it ([`share::taken_over_lines`]): it does not host (its next fold would count
    /// the old host's lines it did not read as folded) and hands the lease back.
    fn give_up_share(&mut self, resend: Vec<(u64, Txn)>, seen: u64, why: String) {
        self.requests.clear();
        self.host = None;
        self.lease = None;
        self.replayed.clear();
        self.unhost(resend, why);
        if let Some(u) = &mut self.unhosted {
            u.seen = u.seen.max(seen);
        }
    }

    /// Calls the wake of the front end, when it is set ([`Session::set_wake`]).
    fn wake_fn(&self) -> local::Wake {
        let slot = Arc::clone(&self.wake);
        Arc::new(move || {
            if let Some(wake) = slot.lock().ok().and_then(|w| w.clone()) {
                wake();
            }
        })
    }

    /// Whether this session writes the project folder of the manifest `file`, as its host or
    /// a guest. A front end opens such a folder in this session's window instead of in a
    /// second session of the same program, which would follow this one as a guest.
    pub fn has_folder_of(&self, file: &Path) -> bool {
        let folder = |manifest: &Path| manifest.parent().map(|dir| std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf()));
        self.stored.is_some() && layout::is_manifest(file) && self.stored_at.as_deref().is_some_and(|own| folder(own) == folder(file))
    }

    /// Whether this session follows another program that hosts its folder.
    pub fn follows_host(&self) -> bool {
        self.guest.is_some()
    }

    /// Sends the steps of the log after `journaled` to the host this session follows.
    pub(super) fn send_to_host(&mut self, fresh: &[(u64, Txn)]) {
        let Some(joined) = &mut self.guest else { return };
        for (step, txn) in fresh.iter().filter(|(_, t)| sent(t)) {
            joined.guest.send(*step, txn.clone());
            joined.unconfirmed.push((*step, txn.clone()));
        }
    }

    /// Hands the lines the journal took to the guests of this host, on the disk first when
    /// a guest follows; a line the journal refused, or a flush that failed, makes the guests
    /// read the files again. On a share the host also checks its lease after the flush: one
    /// that lost it publishes nothing (the new host does not replay what it wrote then), and a
    /// check that failed for a moment (the share) makes the guests read the files again, as a
    /// line not published would leave a gap in what they follow.
    pub(super) fn publish(&mut self, recorded: Vec<(u64, Txn)>, refused: bool) {
        let (Some(host), Some(journal)) = (&self.host, &mut self.journal) else { return };
        let guests = host.has_guests();
        if refused || (guests && journal.flush().is_err()) || (guests && host.confirm().is_err()) {
            return host.reset(journal.seq());
        }
        for (seq, txn) in &recorded {
            host.publish(*seq, txn);
        }
    }

    /// Takes what the host this session follows answered and published: confirmations,
    /// refusals, the host's transactions (changes no undo takes back) and the files read
    /// again. While an edit is open they wait. When the host is gone the session takes over.
    /// Returns whether the project changed.
    fn follow(&mut self, can_commit: bool) -> bool {
        let Some(mut joined) = self.guest.take() else { return false };
        joined.waiting.extend(joined.guest.events());
        if joined.waiting.is_empty() || !can_commit || self.has_open_ops() {
            self.guest = Some(joined);
            return false;
        }
        // The edits of this program before them are sent first.
        self.guest = Some(joined);
        let mut changed = self.commit(true);
        let Some(mut joined) = self.guest.take() else { return changed };
        let mut lines: Vec<Line> = Vec::new();
        for event in std::mem::take(&mut joined.waiting) {
            match event {
                Event::Applied { id, seq } => {
                    let txn = joined.unconfirmed.iter().position(|(step, _)| *step == id).map(|i| joined.unconfirmed.remove(i).1);
                    joined.seen = joined.seen.max(seq);
                    joined.own = joined.own.max(seq);
                    if seq > joined.received {
                        joined.mine.insert(seq, txn.unwrap_or_default());
                    }
                    joined.sort_published(&mut lines);
                }
                Event::Refused { ids, why } => {
                    joined.unconfirmed.retain(|(step, _)| !ids.contains(step));
                    self.refused.push(tr_fmt!("{}: the project was read again from the program that has it open", why));
                    joined.sort_published(&mut lines);
                }
                // This program cannot write to the folder: its changes are taken back by the
                // files read again (which follow), told once, not at every edit.
                Event::NotAdmitted { ids, why } => {
                    joined.unconfirmed.retain(|(step, _)| !ids.contains(step));
                    if !std::mem::replace(&mut joined.not_admitted, true) {
                        self.refused.push(tr_fmt!("{}: the project was read again from the program that has it open", why));
                    }
                    joined.sort_published(&mut lines);
                }
                // In the files read again.
                Event::Txn { seq, .. } if seq <= joined.received => {}
                Event::Txn { seq, txn } => {
                    joined.seen = joined.seen.max(seq);
                    joined.held.push_back((seq, txn));
                    joined.sort_published(&mut lines);
                }
                Event::Reload { seq, project } => {
                    changed |= self.replay_lines(&std::mem::take(&mut lines)).changed();
                    let mut project = *project;
                    project.normalize();
                    (joined.received, joined.seen) = (joined.received.max(seq), joined.seen.max(seq));
                    let received = joined.received;
                    joined.recent.retain(|l| l.seq > seq);
                    joined.mine.retain(|own, _| *own > received);
                    // The files with what came after they were read and this session's own
                    // steps they lack (not published or not confirmed yet): its steps stay undoable.
                    let own = joined.mine.iter().map(|(seq, txn)| (*seq, txn)).chain(joined.unconfirmed.iter().map(|(_, txn)| (0, txn)));
                    let later: Vec<Line> = joined.recent.iter().cloned().chain(own.map(|(seq, txn)| Line::at(seq, 0, "", txn, txn.time_ms))).collect();
                    let mut report = engine_replay::Report::default();
                    for line in &later {
                        engine_replay::replay(&mut project, line, &mut report);
                    }
                    changed |= self.rebase_onto(project);
                    joined.sort_published(&mut lines);
                    changed |= self.replay_lines(&std::mem::take(&mut lines)).changed();
                }
                Event::Gone(_) => {
                    // Not sorted yet: what is no unconfirmed transaction of this session is another program's.
                    for (seq, txn) in std::mem::take(&mut joined.held) {
                        if !joined.mine.contains_key(&seq) && !joined.unconfirmed.iter().any(|(_, own)| own.ops == txn.ops) {
                            lines.push(Line::at(seq, 0, "", &txn, txn.time_ms));
                        }
                    }
                    self.replay_lines(&lines);
                    self.take_over_host(joined);
                    return true;
                }
            }
        }
        changed |= self.replay_lines(&lines).changed();
        if joined.unconfirmed.is_empty() {
            self.mark_saved();
        }
        self.guest = Some(joined);
        changed
    }

    /// Makes `project` (the files read again, with what this session holds that they lack)
    /// the project, and what it changes a change of others for the undo and redo steps
    /// ([`Session::replay_lines`]): the steps of this session stay undoable. Where the
    /// replay cannot give `project` (fields set whole), every undo state becomes it.
    /// Returns whether the project changed.
    fn rebase_onto(&mut self, project: Project) -> bool {
        if project == self.prj.project {
            return false;
        }
        self.replay_lines(&[diff_line(&self.prj.project, &project)]);
        if project != self.prj.project {
            self.sync(|_| project.clone());
        }
        true
    }

    /// Applies `lines` (changes of others) to the project and its undo and redo steps by the
    /// rule of the final values ([`engine_replay`]); what they did to the project. A change
    /// that meets another value (a state before a step of this session that the change
    /// overwrote) puts its value there all the same, where the conflict has an op that puts
    /// it ([`engine_replay::Conflict::ours`]; not for a renamed device or structure level,
    /// nor for an object that is gone there): the step is left without that change, and no
    /// undo takes the change back.
    fn replay_lines(&mut self, lines: &[Line]) -> engine_replay::Report {
        self.replay_over_steps(lines, true)
    }

    /// [`Session::replay_lines`]; with `theirs` false a state that holds another value keeps
    /// it (the session's own transactions replayed: its earlier steps keep their values).
    fn replay_over_steps(&mut self, lines: &[Line], theirs: bool) -> engine_replay::Report {
        let mut report = engine_replay::Report::default();
        if lines.is_empty() {
            return report;
        }
        let replay = |p: &Project, report: &mut engine_replay::Report| {
            let mut p = p.clone();
            for line in lines {
                if theirs {
                    engine_replay::replay_theirs(&mut p, line, report);
                } else {
                    engine_replay::replay(&mut p, line, report);
                }
            }
            p
        };
        replay(&self.prj.project, &mut report);
        if report.changed() {
            self.sync(|p| replay(p, &mut engine_replay::Report::default()));
        }
        report
    }

    /// The host this session followed is gone: it hosts the folder now, or follows the
    /// program that took it over first. A new host reads the files as the base of its
    /// next fold, replays the lines of the old host's journal it lacks (none, when the old
    /// host closed and folded), journals the transactions the old host never confirmed and
    /// numbers its lines after every number it saw, so that no number is given twice.
    pub(super) fn take_over_host(&mut self, joined: Joined) {
        let Joined { guest, unconfirmed, seen, .. } = joined;
        drop(guest);
        if self.host_or_follow_after(unconfirmed, seen) {
            self.replay_notes.push(tr("The program that had the project open closed: this window writes the project folder now").to_string());
        }
    }

    /// [`Session::take_over_host`] with the transactions `unconfirmed` (by step) no host
    /// confirmed, after the highest number `seen` of the journal of the host before. Whether
    /// this session hosts the folder now; on a share neither host nor guest when the share
    /// fails ([`Unhosted`]).
    fn host_or_follow_after(&mut self, unconfirmed: Vec<(u64, Txn)>, seen: u64) -> bool {
        let Some(manifest) = self.stored_at.clone() else { return false };
        let Some(dir) = manifest.parent().map(Path::to_path_buf) else { return false };
        let fs = openecraft_core::fsys::Native;
        self.journal = journal::Journal::open(openecraft_core::fsys::native(), &dir, self.prj.client).ok();
        if let Some(joined) = self.host_or_join(&manifest, unconfirmed.clone()) {
            self.journal = None;
            self.guest = Some(joined);
            return false;
        }
        if self.host.is_none() {
            if let Some(u) = &mut self.unhosted {
                u.seen = u.seen.max(seen);
                return false;
            }
        }
        // The lines the old host left (a crash; on a share also a host asleep that still holds
        // them), and what it never confirmed. A new host on a share that cannot read them, or
        // record how far it did, does not host.
        let pending = match &self.host {
            Some(host) if host.on_share() => match share::taken_over_lines(&fs, &dir, host) {
                Ok(pending) => Some(pending),
                Err(e) => {
                    self.give_up_share(unconfirmed, seen, openecraft_i18n::io_error(&e));
                    return false;
                }
            },
            _ => replay::pending(&fs, &dir).ok(),
        };
        self.unhosted = None;
        let own: Vec<Line> = unconfirmed.iter().map(|(_, txn)| Line::at(0, 0, "", txn, txn.time_ms)).collect();
        let report = pending.as_ref().map(|pending| self.replay_pending(pending)).unwrap_or_default();
        // Its own, steps of the history already: only what the old host's lines put over them
        // goes back, as one change (replayed over the states before them, they would become
        // part of those states); the steps before them keep their values.
        let mut mine = self.prj.project.clone();
        for line in &own {
            engine_replay::replay(&mut mine, line, &mut engine_replay::Report::default());
        }
        if mine != self.prj.project {
            self.replay_over_steps(&[diff_line(&self.prj.project, &mine)], false);
        }
        if let Some(journal) = &mut self.journal {
            journal.go_on_after(seen.max(pending.as_ref().map_or(0, replay::Pending::max_seq)));
            for (_, txn) in &unconfirmed {
                _ = journal.record(txn);
            }
        }
        self.journaled = self.history.log().entries().last().map_or(0, |e| e.seq);
        // The files as they are: the base of the next fold, which compares the whole project.
        if let Ok(loaded) = ProjectFolderStore::open(&manifest).and_then(|f| f.load()) {
            let mut disk = loaded.project;
            disk.normalize();
            self.stored = Some(disk);
        }
        self.folded_rev = None;
        self.stored_checked = false;
        self.unfolded_since = Some(0);
        self.last_edit = 0;
        if report.changed() {
            self.replay_notes.push(tr_fmt!("{} changes of the operation journal were not in the files yet: they were replayed", report.applied + report.merged));
        }
        true
    }

    /// Replays the lines of `pending` over the project and every undo state; their segments go
    /// after the next fold. What the replay did to the project.
    fn replay_pending(&mut self, pending: &replay::Pending) -> engine_replay::Report {
        let all = |p: &Project| {
            let mut p = p.clone();
            pending.replay_over(&mut p);
            p
        };
        let mut probe = self.prj.project.clone();
        let report = pending.replay_over(&mut probe);
        if report.changed() {
            self.sync(all);
        }
        self.replayed = pending.segments().to_vec();
        report
    }

    /// A session that opened a folder on a share and took it over from a host whose lease ran
    /// out (asleep on another computer, its program still holds its journal) replays that host's
    /// lines, which the replay on opening left to it, and records how far it read them
    /// ([`share::taken_over_lines`]): the old host sends what it writes later to this one. One
    /// that cannot read them, or record how far it did, does not host ([`Unhosted`]).
    pub(super) fn replay_taken_over(&mut self) {
        let Some(dir) = self.stored_at.as_deref().and_then(Path::parent).map(Path::to_path_buf) else { return };
        let Some(host) = self.host.as_ref().filter(|h| h.on_share() && h.taken_over().is_some()) else { return };
        let pending = match share::taken_over_lines(&openecraft_core::fsys::Native, &dir, host) {
            Ok(pending) => pending,
            Err(e) => return self.give_up_share(Vec::new(), 0, openecraft_i18n::io_error(&e)),
        };
        let report = self.replay_pending(&pending);
        if let Some(journal) = &mut self.journal {
            journal.go_on_after(pending.max_seq());
        }
        // The folder lacks what was replayed: the next fold writes it.
        self.unfolded_since = Some(0);
        if report.changed() {
            self.replay_notes.push(tr_fmt!("{} changes of the operation journal were not in the files yet: they were replayed", report.applied + report.merged));
        }
    }

    /// Wakes the front end when another program asks something (a repaint), so that
    /// [`Session::serve_clients`] answers it soon.
    pub fn set_wake(&mut self, wake: local::Wake) {
        if let Ok(mut slot) = self.wake.lock() {
            *slot = Some(wake);
        }
    }

    /// Whether a wake is set ([`Session::set_wake`]).
    pub fn has_wake(&self) -> bool {
        self.wake.lock().is_ok_and(|w| w.is_some())
    }

    /// Whether requests of other programs wait for the end of an edit ([`Session::serve_clients`]).
    pub fn has_requests(&self) -> bool {
        !self.requests.is_empty() || self.guest.as_ref().is_some_and(|j| !j.waiting.is_empty())
    }

    /// Whether this session hosts its folder for other programs on this computer.
    pub fn is_host(&self) -> bool {
        self.host.is_some()
    }

    /// Answers the requests of the other programs that joined this session's folder: a fold
    /// now, or a transaction applied as a step of the history (coming from the program's
    /// origin) and written to the journal before the answer. While an edit is open
    /// (`can_commit` false, or ops of a gesture) they wait; one that waits too long is
    /// withdrawn and not done. A session that follows a host takes what it answered and
    /// published ([`Session::follows_host`]). Returns whether the project changed.
    pub fn serve_clients(&mut self, can_commit: bool) -> bool {
        let retried = self.retry_hosting();
        let followed = self.follow(can_commit) || retried;
        if followed {
            self.clamp_page();
        }
        // Another program took the folder of the share over (this computer slept past the lease).
        if self.host.as_ref().is_some_and(local::Host::lost) {
            self.leave_lost_host();
            return true;
        }
        if let Some(host) = &self.host {
            self.requests.extend(host.poll());
        }
        // The other program heard that a withdrawn request is not done.
        self.requests.retain(|r| !r.reply.withdrawn());
        if self.requests.is_empty() || !can_commit || self.has_open_ops() {
            return followed;
        }
        // Every edit of this program is committed (no op is open): this writes what the files lack before them.
        let mut changed = self.commit(true) | followed;
        for local::Incoming { request, reply } in std::mem::take(&mut self.requests) {
            if !reply.take() {
                continue;
            }
            let answer = match request {
                // A host that lost the lease answers nothing: the guest asks the new host.
                _ if self.host.as_ref().is_some_and(local::Host::lost) => None,
                local::Request::Fold => Some(self.fold_for_client()),
                local::Request::Apply(txn) => self.apply_for_client(txn),
                // Answered by the listener.
                local::Request::Since { .. } => Some(local::Answer::Refused(String::new())),
            };
            changed |= matches!(answer, Some(local::Answer::Applied { .. }));
            // Without an answer the connection closes: the guest hears none ([`local::Failed::Unanswered`]).
            if let Some(answer) = answer {
                reply.answer(answer);
            }
        }
        if self.host.as_ref().is_some_and(local::Host::lost) {
            self.leave_lost_host();
            return true;
        }
        if changed {
            self.clamp_page();
        }
        changed
    }

    /// This session hosted its folder on a share, and another program took it over (this
    /// computer slept past the lease): it writes and confirms nothing more. The requests it
    /// holds go unanswered and its listener closes, so that its guests take their transactions
    /// to the new host. It follows the new host too ([`Session::host_or_follow_after`]) and sends it its
    /// own steps that host did not read from its journal: those after the point it recorded
    /// ([`journal::write_cut`]). Without that point it sends all those the files lack: the new
    /// host has not read the journal yet (it reads them too, and those sent again are refused
    /// as stale), or took over without the session file of this one, whose lines it leaves to
    /// this program. Its journal goes: its lines after that point are never read.
    fn leave_lost_host(&mut self) {
        self.requests.clear();
        let Some(host) = self.host.take() else { return };
        drop(host);
        self.lease = None;
        let dir = self.stored_at.as_deref().and_then(Path::parent).map(Path::to_path_buf);
        let (mut own, mut seen) = (Vec::new(), 0);
        if let (Some(mut journal), Some(dir)) = (self.journal.take(), dir) {
            _ = journal.flush();
            seen = journal.seq();
            let fs = openecraft_core::fsys::Native;
            // A folded number that cannot be read sends all it kept.
            let after = journal::cut(&fs, &dir, journal.client(), journal.session()).unwrap_or_else(|| journal::folded_seq(&fs, &dir).unwrap_or(0));
            own = self.own_lines.iter().filter(|(seq, _, txn)| *seq > after && sent(txn)).map(|(_, step, txn)| (*step, txn.clone())).collect();
        }
        self.own_lines.clear();
        self.replay_notes.push(tr("Another program took over the project on the share while this one did not renew its session: this window follows it now").to_string());
        self.host_or_follow_after(own, seen);
    }

    /// Every way a session gives up its host (close, another project, another folder) goes
    /// through here: it answers the guests of this program first ([`Session::answer_last_requests`])
    /// and folds what they sent into the folder they edit, then drops the host and the requests
    /// it holds (a guest of another program asks its next host again). A host that lost the
    /// lease of a share leaves through [`Session::leave_lost_host`].
    pub(super) fn leave_host(&mut self) {
        if self.host.is_some() {
            self.answer_last_requests();
            self.fold_now();
        }
        self.requests.clear();
        // The lease of a share went with the host (handed over, unless lost).
        if self.host.take().is_some_and(|host| host.on_share()) {
            self.lease = None;
        }
    }

    /// Before a host closes: answers what guests of this program sent it that it has not
    /// answered yet ([`local::Awaited`]), up to [`LAST_ANSWERS`]. Such a guest does not wait
    /// for its host when it closes (the host answers on the same thread), so a window closed
    /// in the same frame as the host's, or just before, would lose its last steps.
    fn answer_last_requests(&mut self) {
        let deadline = std::time::Instant::now() + LAST_ANSWERS;
        while self.host.as_ref().is_some_and(|h| h.awaited() > 0) && std::time::Instant::now() < deadline {
            // An open gesture is the last step of this session.
            self.commit(true);
            self.serve_clients(true);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }

    fn fold_for_client(&mut self) -> local::Answer {
        self.fold_now();
        if self.unfolded() {
            let why = self.save_error.clone().unwrap_or_else(|| tr("The changes could not be written to the files of the project").to_string());
            return local::Answer::Refused(why);
        }
        let Some(dir) = self.stored_at.as_deref().and_then(Path::parent) else { return local::Answer::Folded { seq: 0 } };
        match journal::folded_seq(&openecraft_core::fsys::Native, dir) {
            Ok(seq) => local::Answer::Folded { seq },
            Err(e) => local::Answer::Refused(openecraft_i18n::io_error(&e)),
        }
    }

    /// Applies a transaction of another program as one step, journaled and flushed before
    /// it is confirmed (others act on it). An op whose value changed here meanwhile refuses it
    /// whole. On a share only while this session holds the lease (`share::confirmed`): one that
    /// lost it, or cannot check it for a moment (the share), answers nothing (none), and the
    /// guest sends it again, to this host or the new one. A check of the lease that fails after
    /// the line is written answers nothing either: whether the new host read the line is not
    /// known, and a transaction sent again that is in the project already is refused as stale,
    /// after which the guest reads the files.
    fn apply_for_client(&mut self, txn: openecraft_core::engine::Txn) -> Option<local::Answer> {
        let lease = |s: &Self| s.host.as_ref().map_or(Ok(()), local::Host::confirm);
        let apply = |s: &mut Self| {
            let command = if txn.command.is_empty() { "client" } else { txn.command.as_str() };
            s.edit_ops(txn.origin, command, txn.ops).map_err(|e| e.to_string())?;
            // The guest's step, not this session's own ([`Session::leave_lost_host`]).
            let step = s.history.log().entries().last().map_or(0, |e| e.seq);
            s.own_lines.retain(|(_, own, _)| *own != step);
            // A journal that cannot write keeps the line in memory and the folds write the change: applied all the same.
            Ok(s.journal.as_mut().map_or(0, |j| {
                _ = j.flush();
                j.seq()
            }))
        };
        match share::confirmed(self, lease, apply) {
            share::Confirmed::Applied(seq) => Some(local::Answer::Applied { seq }),
            share::Confirmed::Refused(why) => Some(local::Answer::Refused(why)),
            share::Confirmed::Unanswered => None,
        }
    }

    /// The window has the focus (`focused`) in this frame. When it loses it (another program
    /// comes to the front, the window is minimised, the page of the browser is hidden) the
    /// journal is flushed to the disk and folded, as on close: the system may end a program
    /// in the background without notice, and a program the user turns to may read the files.
    pub fn window_focused(&mut self, focused: bool) {
        if self.focused && !focused {
            self.suspend();
        }
        self.focused = focused;
    }

    /// Flushes the journal to the disk and folds what the folder lacks (the app goes to the background).
    pub fn suspend(&mut self) {
        if let Some(journal) = &mut self.journal {
            _ = journal.flush();
        }
        self.fold_now();
    }
}

/// The ops that make `to` of `from`, as one line.
fn diff_line(from: &Project, to: &Project) -> Line {
    let ops = engine::diff(from, to).into_iter().map(engine::Op::Typed).collect();
    Line::at(0, 0, "", &Txn::new(engine::ClientId(0), engine::Origin::Editor, "reload", 0, ops), 0)
}

#[cfg(test)]
mod tests;
