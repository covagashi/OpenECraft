//! Machine readable kinds of the errors of commands (roadmap F24.5): `locked`,
//! `name_conflict`, `not_found`, … for scripts and agents, beside the translated text.
//! Commands return their errors as texts; the place that refuses names the kind with
//! [`coded`], and the front end asks for it with [`kind_of`] (as `model::released` keeps
//! the pages of a refusal).

use std::cell::RefCell;

/// The kind of a failure. The codes ([`ErrorKind::code`]) are not translated.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ErrorKind {
    /// Any other failure.
    #[default]
    Failed,
    /// Released, protected, generated or locked pages and objects, a lock of another user.
    Locked,
    /// The name is taken.
    NameConflict,
    /// No object, item, command or tool of that name or id, or an unknown parameter or value of one.
    NotFound,
    /// The rights of the user do not allow it.
    Refused,
    /// A value outside its range.
    OutOfRange,
    /// The file or plugin needs a newer version.
    NeedsUpgrade,
    /// Stopped before it was done.
    Cancelled,
}

impl ErrorKind {
    pub const ALL: [ErrorKind; 8] = [ErrorKind::Failed, ErrorKind::Locked, ErrorKind::NameConflict, ErrorKind::NotFound, ErrorKind::Refused, ErrorKind::OutOfRange, ErrorKind::NeedsUpgrade, ErrorKind::Cancelled];

    /// The code of the kind in answers: `failed`, `locked`, `name_conflict`, …
    pub fn code(self) -> &'static str {
        match self {
            ErrorKind::Failed => "failed",
            ErrorKind::Locked => "locked",
            ErrorKind::NameConflict => "name_conflict",
            ErrorKind::NotFound => "not_found",
            ErrorKind::Refused => "refused",
            ErrorKind::OutOfRange => "out_of_range",
            ErrorKind::NeedsUpgrade => "needs_upgrade",
            ErrorKind::Cancelled => "cancelled",
        }
    }

    /// The kind of a code; an unknown code is [`ErrorKind::Failed`].
    pub fn from_code(code: &str) -> ErrorKind {
        ErrorKind::ALL.into_iter().find(|k| k.code() == code).unwrap_or_default()
    }

    /// The exit status of the command line for an error of this kind: 1 for
    /// [`ErrorKind::Failed`], as before, 10 and up for the others.
    pub fn exit_code(self) -> u8 {
        match self {
            ErrorKind::Failed => 1,
            ErrorKind::Locked => 10,
            ErrorKind::NameConflict => 11,
            ErrorKind::NotFound => 12,
            ErrorKind::Refused => 13,
            ErrorKind::OutOfRange => 14,
            ErrorKind::NeedsUpgrade => 15,
            ErrorKind::Cancelled => 16,
        }
    }
}

/// The errors named last, newest last; a few are enough for one command.
const KEPT: usize = 16;

thread_local! {
    static CODED: RefCell<Vec<(String, ErrorKind)>> = const { RefCell::new(Vec::new()) };
}

/// The error `message` of the kind `kind`: returns the message as it is and keeps its kind
/// for [`kind_of`].
pub fn coded(kind: ErrorKind, message: String) -> String {
    if kind != ErrorKind::Failed && !message.is_empty() {
        CODED.with(|c| {
            let mut c = c.borrow_mut();
            if c.len() == KEPT {
                c.remove(0);
            }
            c.push((message.clone(), kind));
        });
    }
    message
}

/// The kind of the error `message`: of the message named with [`coded`] that it is or
/// that it holds (an error passed on with more words around it), the newest first.
pub fn kind_of(message: &str) -> ErrorKind {
    CODED.with(|c| {
        let c = c.borrow();
        c.iter().rev().find(|(m, _)| m == message).or_else(|| c.iter().rev().find(|(m, _)| message.contains(m.as_str()))).map_or(ErrorKind::Failed, |(_, k)| *k)
    })
}

/// Forgets the kinds named before, when a new command starts.
pub fn clear() {
    CODED.with(|c| c.borrow_mut().clear());
}

#[cfg(test)]
mod tests;
