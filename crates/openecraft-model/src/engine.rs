//! The engine owns a project and changes it only by applying transactions
//! of typed operations (`docs/roadmap/plans/2-3-operations.md`). `Op::Typed` (`object.rs`)
//! creates, deletes, sets, moves and reorders the pages and what they hold, addressed by
//! hidden id, and sets the other fields of the project; [`diff`] finds the ops between two
//! states. `Ctx` is what a command works on: its methods make typed ops.

pub mod cow;
pub mod ctx;
pub mod journal;
pub mod log;
pub mod object;
pub mod op;
pub mod stats;
pub mod tables;
pub mod txn;

use std::collections::BTreeMap;

use crate::model::Project;

pub use cow::CopyOnWrite;
pub use ctx::{diff, diff_pages, project_ops, Ctx};
pub use tables::table_ops;
pub use object::{copy_objects, find, id_count, page_ops, page_props, ObjectKind, Object, Place, PropRef, TypedOp, Value, PROJECT};
pub use log::{Entry, Kind, Log};
pub use op::{Change, EngineError, FieldValue, Op, Patch};
pub use txn::{ClientId, Origin, Txn};

pub struct Engine {
    prj: Project,
    log: Log,
    /// Applied transactions of each client, newest last; undo applies their inverse.
    undo: BTreeMap<ClientId, Vec<Txn>>,
    redo: BTreeMap<ClientId, Vec<Txn>>,
    /// Most steps kept in an undo stack, and twice that in the log.
    limit: usize,
    /// Commands that must not set the pages, device rows or parts whole (debug and test builds).
    typed: &'static [&'static str],
}

impl Engine {
    pub fn new(prj: Project) -> Engine {
        Engine { prj, log: Log::default(), undo: BTreeMap::new(), redo: BTreeMap::new(), limit: usize::MAX, typed: &[] }
    }

    /// Keeps at most `steps` undo steps per client (the oldest are dropped).
    pub fn with_limit(mut self, steps: usize) -> Engine {
        self.set_limit(steps);
        self
    }

    /// Changes the most undo steps kept per client from the next recorded step on; the
    /// steps there are now stay until then ([`Engine::trim`]).
    pub fn set_limit(&mut self, steps: usize) {
        self.limit = steps;
        self.log.limit = steps.saturating_mul(2);
    }

    /// Keeps at most `steps` undo steps of `client`, the oldest dropped; its redo steps
    /// stay (`History` keeps one step beyond its own limit in the engine until it knows
    /// whether the next change joins the last step).
    pub fn trim(&mut self, client: ClientId, steps: usize) {
        if let Some(stack) = self.undo.get_mut(&client) {
            cap(stack, steps);
        }
    }

    /// Replaces the list of typed commands: in debug and test builds a transaction of one
    /// of them that sets the pages, device rows or parts whole panics (the commands of
    /// `openecraft_api::builtin::TYPED`).
    pub fn with_typed(mut self, typed: &'static [&'static str]) -> Engine {
        self.typed = typed;
        self
    }

    pub fn set_typed(&mut self, typed: &'static [&'static str]) {
        self.typed = typed;
    }

    pub fn project(&self) -> &Project {
        &self.prj
    }

    /// [`Project::unload_graphics`] of the committed project.
    pub fn unload_graphics(&mut self, of: &std::sync::Arc<dyn crate::model::page_graphics::GraphicsSource>, keep: impl Fn(u64) -> bool) -> usize {
        self.prj.unload_graphics(of, keep)
    }

    /// [`Project::retry_graphics`] of the committed project.
    pub fn retry_graphics(&mut self, page: u64) -> bool {
        self.prj.retry_graphics(page)
    }

    pub fn log(&self) -> &Log {
        &self.log
    }

    /// Applies all ops or none. Returns the sequence number of the log entry, or
    /// `None` for an empty transaction (not logged, redo stays).
    pub fn apply(&mut self, txn: Txn) -> Result<Option<u64>, EngineError> {
        if txn.ops.is_empty() {
            return Ok(None);
        }
        self.check_typed(&txn);
        self.run(&txn)?;
        Ok(Some(self.record(txn)))
    }

    /// Like [`Engine::apply`] for ops that were applied to a working copy of the project,
    /// `working`, as well: what the working copy holds beyond the ops (the fixups that
    /// follow a change, such as the ids of new devices) joins the transaction as typed ops
    /// ([`diff`]), so that the step undoes it too. `None` when nothing changed.
    pub fn apply_over(&mut self, txn: Txn, working: &Project) -> Result<Option<u64>, EngineError> {
        self.apply_over_in(txn, working, None)
    }

    /// [`Engine::apply_over`] where `working` is known to differ from the engine's project beyond
    /// the ops only in the pages `pages`, the fields beside the pages, device rows and
    /// parts: only those are compared (a cost in proportion to them, [`diff_pages`]). `None`
    /// compares the whole project.
    pub fn apply_over_in(&mut self, mut txn: Txn, working: &Project, pages: Option<&[u64]>) -> Result<Option<u64>, EngineError> {
        self.check_typed(&txn);
        // Ops on what pages hold change the devices of those pages only: their tags before the ops (a tag an op took away
        // may lose its id in `working`) and after them are the rows compared. Other ops compare the device tables whole.
        let tags = pages.filter(|_| txn.ops.iter().all(op::on_page)).map(|pages| ctx::page_tags(&self.prj, pages));
        // A comparison of the whole project costs as much as a copy; the pages-only one must not.
        let snapshot = pages.is_none().then(|| self.prj.clone());
        self.run(&txn)?;
        let beyond = match pages {
            Some(pages) => ctx::diff_pages_with(&self.prj, working, pages, tags),
            None => diff(&self.prj, working),
        };
        let beyond: Vec<Op> = beyond.into_iter().map(Op::Typed).collect();
        // `diff` checked its ops against the engine's own project, so they fit; a value that is not equal to itself (a NaN)
        // makes them stale: the step is refused and the ops that ran are taken back.
        if let Err(e) = self.prj.apply_step(&beyond) {
            match snapshot {
                Some(before) => self.prj = before,
                None => _ = self.prj.apply_step(&txn.ops.iter().rev().map(Op::inverse).collect::<Vec<_>>()),
            }
            return Err(e);
        }
        txn.ops.extend(beyond);
        Ok((!txn.ops.is_empty()).then(|| self.record(txn)))
    }

    /// Debug and test builds: a typed command must not set the pages, device rows or parts whole.
    fn check_typed(&self, txn: &Txn) {
        debug_assert!(
            !(self.typed.contains(&txn.command.as_str()) && txn.ops.iter().any(|o| matches!(o, Op::Typed(t) if t.is_whole_objects()))),
            "command {} is typed but set the pages, devices or parts whole",
            txn.command
        );
    }

    /// Logs an applied transaction and makes it the newest undo step of its client.
    fn record(&mut self, txn: Txn) -> u64 {
        self.redo.remove(&txn.client);
        let seq = self.log.push(Kind::Do, txn.clone());
        let stack = self.undo.entry(txn.client).or_default();
        stack.push(txn);
        cap(stack, self.limit);
        seq
    }

    /// Joins the newest undo step of `client` into the one before it, so that undo takes
    /// both back at once (a change that follows from the last one, `History::join_last`).
    pub fn join_last(&mut self, client: ClientId) {
        if let Some(stack) = self.undo.get_mut(&client).filter(|s| s.len() > 1) {
            let last = stack.pop().expect("two steps");
            stack.last_mut().expect("one step").ops.extend(last.ops);
        }
    }

    /// Names the newest undo step of `client` `command` (a batch of steps joined into one).
    pub fn name_last(&mut self, client: ClientId, command: &str) {
        if let Some(t) = self.undo.get_mut(&client).and_then(|s| s.last_mut()) {
            t.command = command.into();
        }
    }

    /// The redo steps of `client`, oldest first.
    pub fn redo_stack(&self, client: ClientId) -> &[Txn] {
        self.redo.get(&client).map_or(&[], Vec::as_slice)
    }

    /// Sets the redo steps of `client` (those [`Engine::redo_stack`] gave before a change that was taken back).
    pub fn set_redo(&mut self, client: ClientId, steps: Vec<Txn>) {
        self.redo.insert(client, steps);
    }

    pub fn undo_steps(&self, client: ClientId) -> usize {
        self.undo.get(&client).map_or(0, Vec::len)
    }

    pub fn redo_steps(&self, client: ClientId) -> usize {
        self.redo.get(&client).map_or(0, Vec::len)
    }

    pub fn can_undo(&self, client: ClientId) -> bool {
        self.undo.get(&client).is_some_and(|s| !s.is_empty())
    }

    pub fn can_redo(&self, client: ClientId) -> bool {
        self.redo.get(&client).is_some_and(|s| !s.is_empty())
    }

    /// The step [`Engine::undo`] of `client` takes back next.
    pub fn next_undo(&self, client: ClientId) -> Option<&Txn> {
        self.undo.get(&client).and_then(|s| s.last())
    }

    /// The step [`Engine::redo`] of `client` applies next.
    pub fn next_redo(&self, client: ClientId) -> Option<&Txn> {
        self.redo.get(&client).and_then(|s| s.last())
    }

    /// Takes back the last transaction of `client`; `Ok(None)` when there is none.
    /// Fails, leaving everything as it was, when another client changed what it touched.
    /// The step then stays on top of the stack (and so blocks the older ones of this
    /// client) until the other change is undone: the barrier a later rebase may replace.
    pub fn undo(&mut self, client: ClientId, time_ms: u64) -> Result<Option<u64>, EngineError> {
        let Some(txn) = self.undo.get(&client).and_then(|s| s.last()).cloned() else { return Ok(None) };
        let mut inv = txn.inverse();
        inv.time_ms = time_ms;
        self.run(&inv)?;
        self.undo.get_mut(&client).and_then(Vec::pop);
        self.redo.entry(client).or_default().push(txn);
        Ok(Some(self.log.push(Kind::Undo, inv)))
    }

    pub fn redo(&mut self, client: ClientId, time_ms: u64) -> Result<Option<u64>, EngineError> {
        let Some(txn) = self.redo.get(&client).and_then(|s| s.last()).cloned() else { return Ok(None) };
        let mut again = txn.clone();
        again.time_ms = time_ms;
        self.run(&again)?;
        self.redo.get_mut(&client).and_then(Vec::pop);
        self.undo.entry(client).or_default().push(txn);
        Ok(Some(self.log.push(Kind::Redo, again)))
    }

    /// Changes the project by `f` and rewrites the steps of `client` the same way, so that
    /// undo and redo keep what `f` did (changes of other users of a shared project). The
    /// other clients' steps are dropped: they cannot be undone across it, and so are the steps
    /// `f` leaves without a change (an edit the server refused). Logged as one `Op::Rebase`.
    /// Gives which undo and which redo steps of `client` stay, in the order of the stacks.
    pub fn rebase(&mut self, client: ClientId, origin: Origin, time_ms: u64, f: impl Fn(&Project) -> Project) -> (Vec<bool>, Vec<bool>) {
        // The states before each undo step and after each redo step, newest first.
        let mut backwards = vec![self.prj.clone()];
        for t in self.undo.get(&client).into_iter().flatten().rev() {
            let mut p = backwards.last().cloned().unwrap_or_default();
            // Steps were applied to exactly these states, so the checks hold.
            _ = p.apply_step(&t.inverse().ops);
            backwards.push(p);
        }
        let mut forwards = vec![self.prj.clone()];
        for t in self.redo.get(&client).into_iter().flatten().rev() {
            let mut p = forwards.last().cloned().unwrap_or_default();
            _ = p.apply_step(&t.ops);
            forwards.push(p);
        }
        let (backwards, forwards): (Vec<_>, Vec<_>) = (backwards.iter().map(&f).collect(), forwards.iter().map(&f).collect());
        let steps = |txns: Option<&mut Vec<Txn>>, states: &[Project], newest_first: bool| {
            let Some(txns) = txns else { return };
            let n = txns.len();
            for (i, t) in txns.iter_mut().enumerate() {
                // `states` run away from the current project: step i of n lies between entries n-i-1 and n-i.
                let (from, to) = if newest_first { (&states[n - i], &states[n - i - 1]) } else { (&states[n - i - 1], &states[n - i]) };
                t.ops = diff(from, to).into_iter().map(Op::Typed).collect();
            }
        };
        steps(self.undo.get_mut(&client), &backwards, true);
        steps(self.redo.get_mut(&client), &forwards, false);
        self.undo.retain(|c, _| *c == client);
        self.redo.retain(|c, _| *c == client);
        let kept = |txns: Option<&mut Vec<Txn>>| {
            let Some(txns) = txns else { return Vec::new() };
            let stay: Vec<bool> = txns.iter().map(|t| !t.ops.is_empty()).collect();
            txns.retain(|t| !t.ops.is_empty());
            stay
        };
        let stays = (kept(self.undo.get_mut(&client)), kept(self.redo.get_mut(&client)));
        let after = backwards[0].clone();
        let patch = Patch::between(&self.prj, &after).unwrap_or_default();
        self.prj = after;
        self.log.push(Kind::Do, Txn::new(client, origin, "rebase", time_ms, vec![Op::Rebase(Box::new(patch))]));
        stays
    }

    /// Replaces the project. No step can be undone across it: the stacks and the log start
    /// anew, with this one entry (`Op::ReplaceProject`).
    pub fn replace(&mut self, client: ClientId, origin: Origin, command: &str, time_ms: u64, prj: Project) {
        self.prj = prj;
        self.undo.clear();
        self.redo.clear();
        self.log.clear();
        self.log.push(Kind::Do, Txn::new(client, origin, command, time_ms, vec![Op::ReplaceProject]));
    }

    /// Applies the ops of `txn` as one step ([`Project::apply_step`]): all or none.
    fn run(&mut self, txn: &Txn) -> Result<(), EngineError> {
        self.prj.apply_step(&txn.ops)
    }
}

/// Drops the oldest entries of an undo stack beyond `steps`.
fn cap<T>(stack: &mut Vec<T>, steps: usize) {
    let over = stack.len().saturating_sub(steps);
    stack.drain(..over);
}
