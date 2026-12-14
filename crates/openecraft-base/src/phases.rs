//! The time an open of a project takes in each of its phases (plan 3.27 PR 5): list, read,
//! parse, convert, resolve, normalise, the open-time indexes, the session's indexes and the
//! analysis. Code marks a phase with [`time`]; only a caller that [`measure`]s (a benchmark, a
//! test, the log of the open cache) pays for the clock, so a phase costs nothing otherwise
//! (and the browser, whose `Instant` has no clock, never reads one).

use std::cell::RefCell;
use std::fmt;
use std::time::{Duration, Instant};

thread_local! {
    /// The phases measured on this thread, while a [`measure`] runs.
    static MEASURED: RefCell<Option<Phases>> = const { RefCell::new(None) };
    /// The phases being timed on this thread, outermost first, for the names of those inside.
    static CURRENT: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
}

/// The phases of one measurement in the order they first ran, with their times; a phase that
/// ran more than once has the sum of its runs. A phase inside another is named
/// `outer/inner` and its time is part of the outer one's.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Phases(Vec<(String, Duration)>);

impl Phases {
    /// Adds `time` to the phase `name`.
    pub fn add(&mut self, name: &str, time: Duration) {
        match self.0.iter_mut().find(|(n, _)| n == name) {
            Some((_, t)) => *t += time,
            None => self.0.push((name.to_string(), time)),
        }
    }

    /// The time of the phase `name`, if it ran.
    pub fn get(&self, name: &str) -> Option<Duration> {
        self.0.iter().find(|(n, _)| n == name).map(|(_, t)| *t)
    }

    /// The names of the phases that ran, in their order.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(|(n, _)| n.as_str())
    }

    /// The phases and their times, in their order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, Duration)> {
        self.0.iter().map(|(n, t)| (n.as_str(), *t))
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl fmt::Display for Phases {
    /// `list 1.2 ms, read 30.0 ms, …`
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, (name, time)) in self.0.iter().enumerate() {
            write!(f, "{}{name} {:.1} ms", if i == 0 { "" } else { ", " }, time.as_secs_f64() * 1000.0)?;
        }
        Ok(())
    }
}

/// Whether a [`measure`] runs on this thread.
pub fn measuring() -> bool {
    MEASURED.with(|m| m.borrow().is_some())
}

/// Runs `f` as the phase `name`: its time is added to the [`measure`] that runs on this thread,
/// under the name of the phase it runs in (`outer/name`). Without one only `f` runs. Work `f`
/// hands to other threads counts in its time; phases those threads mark are not measured. A
/// phase that panics is not counted and leaves the names of later ones as they were.
pub fn time<R>(name: &'static str, f: impl FnOnce() -> R) -> R {
    if !measuring() {
        return f();
    }
    /// Ends the phase, also when `f` panics.
    struct End;
    impl Drop for End {
        fn drop(&mut self) {
            CURRENT.with(|c| c.borrow_mut().pop());
        }
    }
    let full = CURRENT.with(|c| {
        let mut c = c.borrow_mut();
        c.push(name);
        c.join("/")
    });
    let end = End;
    let at = Instant::now();
    let out = f();
    let took = at.elapsed();
    drop(end);
    MEASURED.with(|m| {
        if let Some(phases) = m.borrow_mut().as_mut() {
            phases.add(&full, took);
        }
    });
    out
}

/// Runs `f` and gives the [`time`]s of the phases it ran on this thread. Inside another
/// measurement the phases count in both. When `f` panics the measurement ends without a
/// result and the outer one goes on.
pub fn measure<R>(f: impl FnOnce() -> R) -> (R, Phases) {
    /// Gives the thread back the outer measurement and its phase, also when `f` panics.
    struct Restore(Option<Phases>, Vec<&'static str>);
    impl Drop for Restore {
        fn drop(&mut self) {
            CURRENT.with(|c| *c.borrow_mut() = std::mem::take(&mut self.1));
            MEASURED.with(|m| *m.borrow_mut() = self.0.take());
        }
    }
    let outer = MEASURED.with(|m| m.borrow_mut().replace(Phases::default()));
    let depth = CURRENT.with(|c| std::mem::take(&mut *c.borrow_mut()));
    let restore = Restore(outer, depth);
    let out = f();
    let phases = MEASURED.with(|m| m.borrow_mut().take()).unwrap_or_default();
    drop(restore);
    MEASURED.with(|m| {
        if let Some(outer) = m.borrow_mut().as_mut() {
            for (name, time) in phases.iter() {
                outer.add(name, time);
            }
        }
    });
    (out, phases)
}

#[cfg(test)]
mod tests;
