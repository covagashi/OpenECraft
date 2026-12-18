//! Settings of the project check stored with the project: the check schemes (library kind
//! `check_scheme`, roadmap 2.34) with the one the project uses, and messages accepted as
//! checked (in the spirit of EPLAN's check schemes and message management). A scheme says per
//! check whether it runs, the level of its messages and its category, and per kind of message
//! its level. The checks switched off and the message levels of the project itself, as files of
//! earlier versions hold them, become the scheme [`OWN`] on load ([`CheckSettings::upgrade`]).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Level a message is shown with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Level {
    Error,
    Warning,
    Info,
    /// Not shown at all.
    Off,
}

impl Level {
    /// The word of the level in the commands of the check settings (`set_message_level`).
    pub fn key(self) -> &'static str {
        match self {
            Level::Error => "error",
            Level::Warning => "warning",
            Level::Info => "info",
            Level::Off => "off",
        }
    }
}

/// A finding accepted as checked, the state record of its key (roadmap 2.34): hidden from
/// the open messages as long as the check finds it with the same key (same check, objects
/// and discriminator, by default the arguments of the message).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Accepted {
    /// Key of the finding (`Issue::finding_key`); the fingerprints of earlier versions are keys
    /// of the same form, so they are taken as they are.
    pub id: String,
    /// The message as it was shown when it was accepted.
    pub message: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub note: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub user: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub date: String,
}

/// The name of the scheme the checks switched off and the message levels of a project of an
/// earlier version become, and of the one a change of a project without a scheme makes.
pub const OWN: &str = "project";

/// What a check scheme says about one check.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CheckEntry {
    /// The check runs.
    #[serde(skip_serializing_if = "is_true")]
    pub enabled: bool,
    /// The level of all its messages; a level of a kind of message ([`CheckScheme::levels`]) comes first.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub severity: Option<Level>,
    /// The category the message list groups its messages by.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub category: String,
}

fn is_true(b: &bool) -> bool {
    *b
}

impl Default for CheckEntry {
    fn default() -> Self {
        CheckEntry { enabled: true, severity: None, category: String::new() }
    }
}

/// A check scheme, a library item (`check_scheme`) keyed by its name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct CheckScheme {
    pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// Check name → what the scheme says about it; a check without an entry runs as it is.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub checks: BTreeMap<String, CheckEntry>,
    /// Message code (`Issue::code`) → level it is shown with.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub levels: BTreeMap<String, Level>,
}

impl CheckScheme {
    /// The check runs under this scheme.
    pub fn enabled(&self, check: &str) -> bool {
        self.checks.get(check).is_none_or(|e| e.enabled)
    }

    /// The level of the messages of code `code` (`check.hash`): that of the kind of message,
    /// else that of its check, else none (the check's own).
    pub fn level(&self, code: &str) -> Option<Level> {
        self.levels.get(code).copied().or_else(|| self.checks.get(code.split('.').next().unwrap_or_default()).and_then(|e| e.severity))
    }

    /// Changes the entry of `check`; an entry that says nothing goes.
    pub fn change(&mut self, check: &str, f: impl FnOnce(&mut CheckEntry)) {
        let entry = self.checks.entry(check.to_string()).or_default();
        f(entry);
        if *entry == CheckEntry::default() {
            self.checks.remove(check);
        }
    }

    /// The names of the checks switched off, sorted.
    pub fn disabled(&self) -> Vec<String> {
        self.checks.iter().filter(|(_, e)| !e.enabled).map(|(n, _)| n.clone()).collect()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct CheckSettings {
    /// Names of the checks that do not run, as files of earlier versions hold them; empty after
    /// [`CheckSettings::upgrade`].
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub disabled: Vec<String>,
    /// Message code (`Issue::code`) → level it is shown with, as files of earlier versions hold
    /// them; empty after [`CheckSettings::upgrade`].
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub levels: BTreeMap<String, Level>,
    /// The name of the check scheme the project uses; empty: none, every check as it is.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub scheme: String,
    /// The check schemes of the project (library kind `check_scheme`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub schemes: Vec<CheckScheme>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub accepted: Vec<Accepted>,
}

impl CheckSettings {
    pub fn is_default(&self) -> bool {
        self.disabled.is_empty() && self.levels.is_empty() && self.scheme.is_empty() && self.schemes.is_empty() && self.accepted.is_empty()
    }

    /// The scheme the project uses, none when it names none or one it lacks.
    pub fn active(&self) -> Option<&CheckScheme> {
        (!self.scheme.is_empty()).then(|| self.schemes.iter().find(|s| s.name == self.scheme)).flatten()
    }

    /// The scheme the project uses to be changed: made ([`OWN`], or the name the project gives)
    /// when there is none.
    pub fn active_mut(&mut self) -> &mut CheckScheme {
        if self.scheme.is_empty() {
            self.scheme = OWN.into();
        }
        let at = match self.schemes.iter().position(|s| s.name == self.scheme) {
            Some(at) => at,
            None => {
                self.schemes.push(CheckScheme { name: self.scheme.clone(), ..CheckScheme::default() });
                self.schemes.len() - 1
            }
        };
        &mut self.schemes[at]
    }

    /// Moves the checks switched off and the message levels of a file of an earlier version
    /// into the scheme the project uses (made as [`OWN`]); the scheme's own levels stay.
    pub fn upgrade(&mut self) {
        if self.disabled.is_empty() && self.levels.is_empty() {
            return;
        }
        let (disabled, levels) = (std::mem::take(&mut self.disabled), std::mem::take(&mut self.levels));
        let scheme = self.active_mut();
        for name in disabled {
            scheme.change(&name, |e| e.enabled = false);
        }
        for (code, level) in levels {
            scheme.levels.entry(code).or_insert(level);
        }
    }

    /// The check runs.
    pub fn is_enabled(&self, check: &str) -> bool {
        !self.disabled.iter().any(|d| d == check) && self.active().is_none_or(|s| s.enabled(check))
    }

    /// The level messages of code `code` are shown with, none: their own.
    pub fn level(&self, code: &str) -> Option<Level> {
        let check = || self.active().and_then(|s| s.checks.get(code.split('.').next().unwrap_or_default())).and_then(|e| e.severity);
        self.active().and_then(|s| s.levels.get(code).copied()).or_else(|| self.levels.get(code).copied()).or_else(check)
    }

    /// The names of the checks switched off, sorted.
    pub fn disabled_checks(&self) -> Vec<String> {
        let mut out = self.active().map(CheckScheme::disabled).unwrap_or_default();
        out.extend(self.disabled.iter().cloned());
        out.sort();
        out.dedup();
        out
    }

    /// The levels of the kinds of messages.
    pub fn message_levels(&self) -> BTreeMap<String, Level> {
        let mut out = self.levels.clone();
        out.extend(self.active().map(|s| s.levels.clone()).unwrap_or_default());
        out
    }

    /// The category of the messages of `check`; empty: none.
    pub fn category(&self, check: &str) -> &str {
        self.active().and_then(|s| s.checks.get(check)).map(|e| e.category.as_str()).unwrap_or_default()
    }

    /// Switches a check on or off in the scheme the project uses.
    pub fn set_enabled(&mut self, check: &str, on: bool) {
        self.upgrade();
        self.active_mut().change(check, |e| e.enabled = on);
    }

    /// Changes the level of a kind of message in the scheme the project uses; none takes the change back.
    pub fn set_level(&mut self, code: &str, level: Option<Level>) {
        self.upgrade();
        let levels = &mut self.active_mut().levels;
        match level {
            Some(l) => levels.insert(code.to_string(), l),
            None => levels.remove(code),
        };
    }

    /// Switches off exactly the checks `names` in the scheme the project uses.
    pub fn set_disabled(&mut self, names: &[String]) {
        self.upgrade();
        let scheme = self.active_mut();
        for name in scheme.disabled() {
            scheme.change(&name, |e| e.enabled = true);
        }
        for name in names {
            scheme.change(name, |e| e.enabled = false);
        }
    }

    /// Sets the levels of the kinds of messages of the scheme the project uses.
    pub fn set_levels(&mut self, levels: BTreeMap<String, Level>) {
        self.upgrade();
        self.active_mut().levels = levels;
    }
}

#[cfg(test)]
mod tests;
