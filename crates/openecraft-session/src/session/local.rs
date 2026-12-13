//! The session as the host of its project folder for the other programs on this computer
//! that open it (plan 3.26 PR 5, `openecraft_core::store::local`): a command line run or an
//! agent asks it to fold before it reads the files and sends it its transactions, which
//! become steps of this session's history and lines of its journal. Also the flush and
//! fold when the window goes to the background ([`Session::window_focused`]).

use super::Session;
use openecraft_core::store::{journal, local};
use openecraft_i18n::tr;
use std::path::Path;
use std::sync::Arc;

impl Session {
    /// Hosts the project folder `dir` for the journal of this session; none when another
    /// program hosts it or no host can start (no sockets, as in the browser).
    pub(super) fn start_host(&mut self, dir: &Path) -> Option<local::Host> {
        self.requests.clear();
        let journal = self.journal.as_ref()?;
        let slot = Arc::clone(&self.wake);
        let wake: local::Wake = Arc::new(move || {
            if let Some(wake) = slot.lock().ok().and_then(|w| w.clone()) {
                wake();
            }
        });
        local::Host::start(openecraft_core::fsys::native(), dir, journal.client(), journal.session(), "editor", wake).ok().flatten()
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
        !self.requests.is_empty()
    }

    /// Whether this session hosts its folder for other programs on this computer.
    pub fn is_host(&self) -> bool {
        self.host.is_some()
    }

    /// Answers the requests of the other programs that joined this session's folder: a fold
    /// now, or a transaction applied as a step of the history (coming from the program's
    /// origin) and written to the journal before the answer. While an edit is open
    /// (`can_commit` false, or ops of a gesture) they wait; one that waits too long is
    /// withdrawn and not done. Returns whether the project changed.
    pub fn serve_clients(&mut self, can_commit: bool) -> bool {
        if let Some(host) = &self.host {
            self.requests.extend(host.poll());
        }
        // The other program heard that a withdrawn request is not done.
        self.requests.retain(|r| !r.reply.withdrawn());
        if self.requests.is_empty() || !can_commit || self.has_open_ops() {
            return false;
        }
        // Every edit of this program is committed (no op is open): this writes what the files lack before them.
        let mut changed = self.commit(true);
        for local::Incoming { request, reply } in std::mem::take(&mut self.requests) {
            if !reply.take() {
                continue;
            }
            let answer = match request {
                local::Request::Fold => self.fold_for_client(),
                local::Request::Apply(txn) => self.apply_for_client(txn),
            };
            changed |= matches!(answer, local::Answer::Applied { .. });
            reply.answer(answer);
        }
        if changed {
            self.clamp_page();
        }
        changed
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
    /// it is confirmed (others act on it). An op whose value changed here meanwhile refuses it whole.
    fn apply_for_client(&mut self, txn: openecraft_core::engine::Txn) -> local::Answer {
        let command = if txn.command.is_empty() { "client" } else { txn.command.as_str() };
        if let Err(e) = self.edit_ops(txn.origin, command, txn.ops) {
            return local::Answer::Refused(e.to_string());
        }
        // A journal that cannot write keeps the line in memory and the folds write the change: applied all the same.
        let seq = self.journal.as_mut().map_or(0, |j| {
            _ = j.flush();
            j.seq()
        });
        local::Answer::Applied { seq }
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

#[cfg(test)]
mod tests;
