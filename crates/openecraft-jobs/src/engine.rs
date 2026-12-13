//! Jobs (roadmap 2.5): work that runs beside the window and reports while it runs.
//!
//! A job is a closure that gets a [`Ctx`]: it reports [`Ctx::progress`] (a fraction and a
//! label) and [`Ctx::partial`] results, and stops at its next [`Ctx::cancelled`] check
//! once somebody cancelled it (cooperative: nothing is killed). The caller keeps the
//! [`Handle`]: it reads the progress, takes the partial results while the job runs, and
//! takes the [`Outcome`] when it is over; a panic is an outcome, not a crash.
//!
//! Where the work runs is the [`Runner`]'s business: the editor injects its thread spawn
//! (`openecraft_ui::io::background`, which runs the work at once in the browser) and a
//! repaint request; [`Runner::inline`] runs the work at once on the calling thread, which
//! is also the path without threads. [`Slots`] keeps one job per key: a newer job of the
//! same key (a revision, a page) cancels the older one. No dependencies, no UI code.

use std::any::Any;
use std::collections::HashMap;
use std::hash::Hash;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// A piece of work to run somewhere.
pub type Work = Box<dyn FnOnce() + Send + 'static>;

/// Where jobs run and how the window hears of news.
#[derive(Clone)]
pub struct Runner {
    spawn: Arc<dyn Fn(Work) + Send + Sync>,
    notify: Arc<dyn Fn() + Send + Sync>,
}

impl Runner {
    /// Runs work with `spawn`; `notify` is called whenever a job reports or ends (a
    /// repaint request).
    pub fn new(spawn: impl Fn(Work) + Send + Sync + 'static, notify: impl Fn() + Send + Sync + 'static) -> Runner {
        Runner { spawn: Arc::new(spawn), notify: Arc::new(notify) }
    }

    /// Runs the work at once on the calling thread: no threads (the browser) and tests.
    pub fn inline() -> Runner {
        Runner::new(|work| work(), || {})
    }

    /// Starts `work`. It gets a [`Ctx`] and gives the result the handle takes.
    pub fn start<T, P>(&self, label: impl Into<String>, work: impl FnOnce(&Ctx<P>) -> T + Send + 'static) -> Handle<T, P>
    where
        T: Send + 'static,
        P: Send + 'static,
    {
        let shared = Arc::new(Shared { state: Mutex::new(State { progress: Progress::default(), partials: Vec::new() }), cancel: AtomicBool::new(false) });
        let outcome = Arc::new(Mutex::new(None));
        let ctx = Ctx { shared: shared.clone(), notify: self.notify.clone() };
        let (notify, end, out) = (self.notify.clone(), shared.clone(), outcome.clone());
        let handle = Handle { label: label.into(), shared, outcome };
        (self.spawn)(Box::new(move || {
            let done = catch_unwind(AssertUnwindSafe(|| work(&ctx)));
            let result = match done {
                Err(e) => Outcome::Failed(panic_text(e.as_ref())),
                Ok(_) if end.cancel.load(Ordering::Acquire) => Outcome::Cancelled,
                Ok(v) => Outcome::Done(v),
            };
            if let Ok(mut o) = out.lock() {
                *o = Some(result);
            }
            notify();
        }));
        handle
    }
}

/// How far a job is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Progress {
    /// 0 … 1; 0 until the job says.
    pub fraction: f32,
    /// What the job is doing now; empty until the job says.
    pub label: String,
}

/// How a job ended.
#[derive(Debug, PartialEq)]
pub enum Outcome<T> {
    Done(T),
    /// It was cancelled; whatever it gave at the end is dropped.
    Cancelled,
    /// It panicked, with the message.
    Failed(String),
}

struct State<P> {
    progress: Progress,
    partials: Vec<P>,
}

struct Shared<P> {
    state: Mutex<State<P>>,
    cancel: AtomicBool,
}

/// What a running job sees: the cancel flag and where to report.
pub struct Ctx<P = ()> {
    shared: Arc<Shared<P>>,
    notify: Arc<dyn Fn() + Send + Sync>,
}

impl<P> Ctx<P> {
    /// Cancel was asked for: the job stops at this check.
    pub fn cancelled(&self) -> bool {
        self.shared.cancel.load(Ordering::Acquire)
    }

    /// `Err` once cancelled, to leave with `?`.
    pub fn check(&self) -> Result<(), Cancelled> {
        if self.cancelled() {
            Err(Cancelled)
        } else {
            Ok(())
        }
    }

    /// Reports how far the job is.
    pub fn progress(&self, fraction: f32, label: &str) {
        if let Ok(mut s) = self.shared.state.lock() {
            s.progress = Progress { fraction: fraction.clamp(0.0, 1.0), label: label.to_string() };
        }
        (self.notify)();
    }

    /// Gives a result before the end; the handle takes it with [`Handle::take_partials`].
    pub fn partial(&self, part: P) {
        if let Ok(mut s) = self.shared.state.lock() {
            s.partials.push(part);
        }
        (self.notify)();
    }
}

/// The error of [`Ctx::check`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cancelled;

/// The caller's end of a job.
pub struct Handle<T, P = ()> {
    /// What is being done, for the status bar.
    pub label: String,
    shared: Arc<Shared<P>>,
    outcome: Arc<Mutex<Option<Outcome<T>>>>,
}

impl<T, P> Handle<T, P> {
    /// Asks the job to stop at its next check; it ends as [`Outcome::Cancelled`].
    pub fn cancel(&self) {
        self.shared.cancel.store(true, Ordering::Release);
    }

    pub fn is_cancelled(&self) -> bool {
        self.shared.cancel.load(Ordering::Acquire)
    }

    /// What the job reported last.
    pub fn progress(&self) -> Progress {
        self.shared.state.lock().map(|s| s.progress.clone()).unwrap_or_default()
    }

    /// The partial results given since the last call, in order.
    pub fn take_partials(&self) -> Vec<P> {
        self.shared.state.lock().map(|mut s| std::mem::take(&mut s.partials)).unwrap_or_default()
    }

    /// The outcome once the job is over; once.
    pub fn take(&self) -> Option<Outcome<T>> {
        self.outcome.lock().ok()?.take()
    }
}

/// One job per key; starting a job of a key cancels the one running under it.
pub struct Slots<K, T, P = ()> {
    jobs: HashMap<K, Handle<T, P>>,
}

impl<K, T, P> Default for Slots<K, T, P> {
    fn default() -> Self {
        Slots { jobs: HashMap::new() }
    }
}

impl<K: Hash + Eq + Clone, T: Send + 'static, P: Send + 'static> Slots<K, T, P> {
    /// Starts `work` under `key`; an older job of the key is cancelled and replaced, so
    /// its outcome is never seen.
    pub fn start(&mut self, runner: &Runner, key: K, label: impl Into<String>, work: impl FnOnce(&Ctx<P>) -> T + Send + 'static) {
        self.cancel(&key);
        self.jobs.insert(key, runner.start(label, work));
    }

    /// The job of `key`.
    pub fn get(&self, key: &K) -> Option<&Handle<T, P>> {
        self.jobs.get(key)
    }

    /// Cancels and forgets the job of `key`.
    pub fn cancel(&mut self, key: &K) {
        if let Some(old) = self.jobs.remove(key) {
            old.cancel();
        }
    }

    /// The jobs that are over, with their keys and outcomes; they leave the slots.
    pub fn finished(&mut self) -> Vec<(K, Outcome<T>)> {
        let mut out = Vec::new();
        self.jobs.retain(|k, h| match h.take() {
            Some(o) => {
                out.push((k.clone(), o));
                false
            }
            None => true,
        });
        out
    }

    pub fn len(&self) -> usize {
        self.jobs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.jobs.is_empty()
    }
}

/// The message of a panic.
pub(crate) fn panic_text(e: &(dyn Any + Send)) -> String {
    e.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| e.downcast_ref::<String>().cloned()).unwrap_or_default()
}

#[cfg(test)]
mod tests;
