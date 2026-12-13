//! Jobs that run elsewhere (roadmap 1.6): in the browser a page has one thread and a
//! [`Runner`](crate::Runner) cannot hand a closure to a Web Worker, so a job that is to
//! run there is a named [`Kind`] whose input and output are text. The worker runs the
//! kind by its name ([`run`]); the caller sends the input, takes the output back and
//! cancels by stopping the worker. No dependencies, no platform code.

use std::panic::{catch_unwind, AssertUnwindSafe};

/// A kind of job that runs elsewhere: its name, which the worker finds it by, and the work
/// from its input to its output.
#[derive(Clone, Copy)]
pub struct Kind {
    pub name: &'static str,
    pub run: fn(&str) -> Result<String, String>,
}

/// The start of the error of [`run`] for a kind that is not there.
pub const UNKNOWN_KIND: &str = "unknown job kind: ";

/// Runs the job of kind `name` of `kinds` on `input`: its output, or an error for a kind
/// that is not there ([`UNKNOWN_KIND`]), a failed job or one that panicked.
pub fn run(kinds: &[Kind], name: &str, input: &str) -> Result<String, String> {
    let kind = kinds.iter().find(|k| k.name == name).ok_or_else(|| format!("{UNKNOWN_KIND}{name}"))?;
    catch_unwind(AssertUnwindSafe(|| (kind.run)(input))).unwrap_or_else(|e| Err(crate::engine::panic_text(e.as_ref())))
}

#[cfg(test)]
mod tests;
