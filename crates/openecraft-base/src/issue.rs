//! What a check found: an [`Issue`] with its [`Severity`], a message and, if it belongs
//! to one item, the page and item to show. Used by every module that reports problems.
//! The message of a built-in check is an English template with its arguments
//! ([`issue!`](crate::issue!)), translated where it is shown, so that the analysis
//! survives a language change and clients can tell issues apart by their key; plain
//! texts (plugins, generated texts) are kept as they are.

use openecraft_i18n::tr_args;
use std::fmt::Display;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Error,
    Warning,
    Info,
}

impl Severity {
    /// Machine readable name ("error", "warning", "info").
    pub fn key(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Info => "info",
        }
    }

    /// The severity of a [`Severity::key`]; none for another text.
    pub fn from_key(key: &str) -> Option<Severity> {
        match key {
            "error" => Some(Severity::Error),
            "warning" => Some(Severity::Warning),
            "info" => Some(Severity::Info),
            _ => None,
        }
    }
}

/// The text of an issue.
#[derive(Clone, Debug, PartialEq)]
pub enum IssueText {
    /// A catalog entry with `{}` placeholders and the arguments that fill them.
    Template { key: &'static str, args: Vec<String> },
    /// A finished text.
    Plain(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Issue {
    pub severity: Severity,
    pub text: IssueText,
    pub target: Option<(usize, u64)>,
    /// Name of the check that found it (set by the host).
    pub check: String,
    /// Accepted as checked (project check settings).
    pub accepted: bool,
    /// The objects the finding is about besides the item of its target, as ids: with that item
    /// they are part of its key ([`Issue::finding_key`]).
    pub objects: Vec<u64>,
    /// What tells findings of one check about the same objects apart in the key; none: the
    /// arguments of the message (or its text).
    pub discriminator: Option<String>,
}

/// FNV-1a hash of a text (stable across versions and platforms).
fn hash(text: &str) -> u32 {
    text.bytes().fold(0x811c_9dc5u32, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193))
}

impl Issue {
    /// An issue with a translatable message (`key` is an English catalog entry, see the
    /// [`issue!`](crate::issue!) macro).
    pub fn new(severity: Severity, key: &'static str, args: Vec<String>, target: Option<(usize, u64)>) -> Issue {
        Issue { severity, text: IssueText::Template { key, args }, target, check: String::new(), accepted: false, objects: Vec::new(), discriminator: None }
    }

    /// An issue with a finished text.
    pub fn plain(severity: Severity, message: impl Into<String>, target: Option<(usize, u64)>) -> Issue {
        Issue { severity, text: IssueText::Plain(message.into()), target, check: String::new(), accepted: false, objects: Vec::new(), discriminator: None }
    }

    /// Code of the kind of message, e.g. `wires.3f9a1c`: the check and a hash of the
    /// English template, the same in every language and for every occurrence. Plain
    /// texts have the check's name as code.
    pub fn code(&self) -> String {
        let check = if self.check.is_empty() { "project" } else { self.check.as_str() };
        match &self.text {
            IssueText::Template { key, .. } => format!("{check}.{:06x}", hash(key) & 0x00ff_ffff),
            IssueText::Plain(_) => check.to_string(),
        }
    }

    /// The finding is also about the objects `ids` (a duplicate names every object that has the name).
    pub fn about(mut self, ids: impl IntoIterator<Item = u64>) -> Issue {
        self.objects.extend(ids);
        self
    }

    /// Tells this finding apart from others of its check about the same objects by `by` instead of by
    /// its arguments, so that its key stays when an argument (a name, a place) changes.
    pub fn discriminated(mut self, by: impl Into<String>) -> Issue {
        self.discriminator = Some(by.into());
        self
    }

    /// The objects the finding is about: the item of its target and [`Issue::objects`], sorted, each once.
    pub fn object_ids(&self) -> Vec<u64> {
        let mut ids: Vec<u64> = self.target.map(|t| t.1).into_iter().chain(self.objects.iter().copied()).filter(|id| *id != 0).collect();
        ids.sort_unstable();
        ids.dedup();
        ids
    }

    /// Key of this finding, the same in every run while the finding holds (roadmap 2.34):
    /// `code:discriminator:objects`, the hash of the discriminator (by default the arguments, or
    /// the text) and the ids of [`Issue::object_ids`] joined by `+` (`0` for none). An accepted
    /// finding is stored by it. Its parts stay readable: a working copy renumbers the ids in it
    /// and a run of completed findings reads the check ([`key_check`]). A finding with one object
    /// and no discriminator of its own has the key the fingerprints of earlier versions had.
    pub fn finding_key(&self) -> String {
        let what = match (&self.discriminator, &self.text) {
            (Some(by), _) => by.clone(),
            (None, IssueText::Template { args, .. }) => args.join("|"),
            (None, IssueText::Plain(text)) => text.clone(),
        };
        key_of(&self.code(), hash(&what), &self.object_ids())
    }

    /// The message in the current language.
    pub fn message(&self) -> String {
        match &self.text {
            IssueText::Template { key, args } => {
                let args: Vec<&dyn Display> = args.iter().map(|a| a as &dyn Display).collect();
                tr_args(key, &args)
            }
            IssueText::Plain(text) => text.clone(),
        }
    }

    /// The English template of the message (stable across languages); `None` for a
    /// plain text.
    pub fn key(&self) -> Option<&'static str> {
        match &self.text {
            IssueText::Template { key, .. } => Some(key),
            IssueText::Plain(_) => None,
        }
    }

    /// The arguments of the template (empty for a plain text).
    pub fn args(&self) -> &[String] {
        match &self.text {
            IssueText::Template { args, .. } => args,
            IssueText::Plain(_) => &[],
        }
    }
}

/// A finding key ([`Issue::finding_key`]) of its parts.
fn key_of(code: &str, what: u32, ids: &[u64]) -> String {
    let ids = if ids.is_empty() { "0".to_string() } else { ids.iter().map(u64::to_string).collect::<Vec<_>>().join("+") };
    format!("{code}:{what:08x}:{ids}")
}

/// The parts of a finding key: its code, the hash of its discriminator and its object ids
/// (empty for `0`); none for a text of another form.
pub fn parse_key(key: &str) -> Option<(&str, u32, Vec<u64>)> {
    let mut parts = key.split(':');
    let (code, what, ids) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() || code.is_empty() || what.len() != 8 {
        return None;
    }
    let what = u32::from_str_radix(what, 16).ok()?;
    let ids: Vec<u64> = ids.split('+').map(|id| id.parse::<u64>().ok()).collect::<Option<_>>()?;
    Some((code, what, ids.into_iter().filter(|id| *id != 0).collect()))
}

/// The name of the check of a finding key (or of a code).
pub fn key_check(key: &str) -> &str {
    key.split(':').next().unwrap_or_default().split('.').next().unwrap_or_default()
}

/// The key with its object ids replaced by `new` (an id it does not give stays); a text that is no
/// key stays as it is.
pub fn renumber_key(key: &str, new: impl Fn(u64) -> Option<u64>) -> String {
    match parse_key(key) {
        Some((code, what, ids)) => {
            let mut ids: Vec<u64> = ids.into_iter().map(|id| new(id).unwrap_or(id)).collect();
            ids.sort_unstable();
            ids.dedup();
            key_of(code, what, &ids)
        }
        None => key.to_string(),
    }
}

/// `issue!(Severity::Error, target, "Cable {} defined {} times", tag, n)`: an issue whose
/// message is an English catalog entry with `{}` placeholders, filled with the
/// arguments (anything that implements `Display`) and translated where it is shown.
#[macro_export]
macro_rules! issue {
    ($severity:expr, $target:expr, $text:literal $(, $arg:expr)* $(,)?) => {
        $crate::issue::Issue::new($severity, $text, vec![$(($arg).to_string()),*], $target)
    };
}

#[cfg(test)]
mod tests;
