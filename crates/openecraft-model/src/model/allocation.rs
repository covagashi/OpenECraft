//! The counters of automatic values and the tag formats of new devices (roadmap 2.31,
//! `docs/architecture/operations.md#allocation`): the data of the module `allocation`, which gives
//! the values. Counters are kept per group and scope key, preview their next value and reuse freed
//! values when they fill gaps; the values a step gives are kept until the engine makes each an
//! `TypedOp::Allocate`, the mark of a value given automatically. A counter of a tag in a structure is kept under
//! the ids of the structure's rows ([`scope_by_ids`]), so that renaming a level keeps it.

use std::collections::{BTreeMap, BTreeSet};

use super::structure::{Aspect, Dt, Structures};

use openecraft_i18n::{tr, tr_fmt};
use serde::{Deserialize, Serialize};


/// The group of device tags.
pub const DEVICE: &str = "device";

/// Whether a freed value is given again.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reuse {
    /// Never: the counter goes on after the highest value it gave.
    #[default]
    Never,
    /// The lowest free value is given (the gaps deleted or renamed objects left).
    FillGaps,
}

/// A value given automatically by the step being made (not stored): the engine makes it an `Allocate` op.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Given {
    pub group: String,
    pub scope: String,
    pub value: String,
    /// Where the counter of the scope stands after it.
    pub next: Option<u64>,
}

/// The counters of the project: the next number by group and scope key.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Numbering {
    pub counters: BTreeMap<String, BTreeMap<String, u64>>,
    /// The values given automatically since the last step (never stored, never compared).
    #[serde(skip)]
    pub given: Vec<Given>,
}

impl PartialEq for Numbering {
    fn eq(&self, other: &Numbering) -> bool {
        self.counters == other.counters
    }
}

impl Numbering {
    pub fn is_empty(&self) -> bool {
        self.counters.is_empty()
    }

    /// Where the counter of `group` and `scope` stands; `None`: it gave nothing yet.
    pub fn counter(&self, group: &str, scope: &str) -> Option<u64> {
        self.counters.get(group)?.get(scope).copied()
    }

    /// Puts the counter of `group` and `scope` at `next` (`None` takes it away).
    pub fn set_counter(&mut self, group: &str, scope: &str, next: Option<u64>) {
        match next {
            Some(n) => {
                self.counters.entry(group.to_string()).or_default().insert(scope.to_string(), n);
            }
            None => {
                if let Some(g) = self.counters.get_mut(group) {
                    g.remove(scope);
                    if g.is_empty() {
                        self.counters.remove(group);
                    }
                }
            }
        }
    }

    /// Takes over the counters of `other` that stand further (a merge: no value either side gave is given again).
    pub fn merge(&mut self, other: &Numbering) {
        for (group, scopes) in &other.counters {
            for (scope, next) in scopes {
                if self.counter(group, scope).is_none_or(|n| n < *next) {
                    self.set_counter(group, scope, Some(*next));
                }
            }
        }
    }

    /// The number `counter` gives next, nothing changes: with [`Reuse::FillGaps`] the lowest free one from its start,
    /// otherwise the first free one after where the counter stands (after the highest in use when it gave nothing yet).
    /// A number is free when no name of `names` and no value given in this step has it.
    pub fn preview<'n>(&self, counter: &Counter, names: impl IntoIterator<Item = &'n str>) -> u64 {
        let scope = counter.scope();
        let mut used: BTreeSet<u64> = names.into_iter().filter_map(|t| counter.number(t)).collect();
        used.extend(self.given.iter().filter(|g| g.group == counter.group && g.scope == scope).filter_map(|g| counter.number(&g.value)));
        let step = counter.step.max(1);
        let mut n = match counter.reuse {
            Reuse::FillGaps => counter.start,
            // A counter still under its text (its rows came after it) counts too.
            Reuse::Never => match [scope, counter.pattern()].iter().filter_map(|s| self.counter(&counter.group, s)).max() {
                Some(next) => next.max(counter.start),
                None => used.last().map_or(counter.start, |m| (m + step).max(counter.start)),
            },
        };
        while used.contains(&n) {
            n += step;
        }
        n
    }

    /// Files the counters kept under the text of a structure (`=A1-K{n}`, as written before) under the ids of its rows
    /// (`@=12-K{n}`) where every level has one, keeping the further of two that meet. Changes nothing when all are.
    pub fn key_by_ids(&mut self, structures: &Structures) {
        for scopes in self.counters.values_mut() {
            let moved: Vec<(String, String)> = scopes.keys().filter_map(|s| scope_by_ids(structures, s).map(|k| (s.clone(), k))).collect();
            for (old, new) in moved {
                let Some(next) = scopes.remove(&old) else { continue };
                let n = scopes.entry(new).or_insert(next);
                *n = (*n).max(next);
            }
        }
    }

    /// The ids of the structure rows the counters are kept under: the rows stay while a counter names them, so that
    /// an identifier no longer used keeps its counter when it comes back.
    pub fn row_ids(&self) -> BTreeSet<u64> {
        self.counters.values().flat_map(|scopes| scopes.keys()).flat_map(|k| scope_ids(k)).collect()
    }

    /// Moves the counters of the rows that went into another one (`joined`: the row that went, the one it joined, as
    /// [`Structures::rename_rows`] gives them) to that one, keeping the further of two that meet.
    pub fn join_rows(&mut self, joined: &[(u64, u64)]) {
        if joined.is_empty() {
            return;
        }
        let to = |id: u64| joined.iter().find(|(gone, _)| *gone == id).map_or(id, |(_, kept)| *kept);
        for scopes in self.counters.values_mut() {
            let moved: Vec<(String, String)> = scopes.keys().filter_map(|k| Some((k.clone(), map_ids(k, to)?))).filter(|(a, b)| a != b).collect();
            for (old, new) in moved {
                let Some(next) = scopes.remove(&old) else { continue };
                let n = scopes.entry(new).or_insert(next);
                *n = (*n).max(next);
            }
        }
    }

    /// Gives the next value of `counter` ([`Numbering::preview`]) and marks it as given automatically.
    pub fn allocate<'n>(&mut self, counter: &Counter, names: impl IntoIterator<Item = &'n str>) -> String {
        let n = self.preview(counter, names);
        let value = counter.value(n);
        self.record(&counter.group, &counter.scope(), &value, Some(n + counter.step.max(1)));
        value
    }

    /// Marks `value` as given automatically in `scope` of `group`; the counter moves on to `next` (it never goes back).
    pub fn record(&mut self, group: &str, scope: &str, value: &str, next: Option<u64>) {
        if let Some(n) = next {
            let n = self.counter(group, scope).map_or(n, |c| c.max(n));
            self.set_counter(group, scope, Some(n));
        }
        self.given.push(Given { group: group.into(), scope: scope.into(), value: value.into(), next: self.counter(group, scope) });
    }
}

/// The first character of a scope key that writes its structure by the ids of the rows.
const BY_ID: char = '@';

/// The scope key of the pattern `pattern` (`=A1+CAB1-K{n}`) with its structure, the text before the last `-` ahead of
/// the counter, written by the ids of the rows of its levels (`@=12+15-K{n}`), so that a rename of a level changes
/// nothing; `None` without a structure, when a level has no row yet or when it is one already.
pub fn scope_by_ids(structures: &Structures, pattern: &str) -> Option<String> {
    let head = pattern.split("{n}").next()?;
    let (structure, rest) = pattern.split_at(head.rfind('-')?);
    let dt = Dt::parse_structure(structure);
    if structure.is_empty() || structure.starts_with(BY_ID) || dt.structure() != structure {
        return None;
    }
    let mut key = String::from(BY_ID);
    for a in Aspect::ALL.into_iter().filter(|a| !dt.get(*a).is_empty()) {
        let id = structures.segment(a, dt.get(a)).map(|row| row.id).filter(|id| *id != 0)?;
        key.push_str(&a.format(&id.to_string()));
    }
    Some(key + rest)
}

/// The structure of a scope key by ids (`=12+15` of `@=12+15-K{n}`); none for a key of text.
fn id_structure(key: &str) -> Option<&str> {
    let rest = key.strip_prefix(BY_ID)?;
    let head = rest.split("{n}").next()?;
    Some(&rest[..head.rfind('-')?])
}

/// The ids of the rows a scope key names (12 and 15 of `@=12+15-K{n}`).
pub fn scope_ids(key: &str) -> Vec<u64> {
    id_structure(key).map_or_else(Vec::new, |s| s.split(|c: char| !c.is_ascii_digit()).filter_map(|d| d.parse().ok()).collect())
}

/// `key` with each id of its structure replaced by `f` of it; none for a key of text.
fn map_ids(key: &str, f: impl Fn(u64) -> u64) -> Option<String> {
    let structure = id_structure(key)?;
    let mut out = String::from(BY_ID);
    let mut digits = String::new();
    for c in structure.chars().chain([' ']) {
        if c.is_ascii_digit() {
            digits.push(c);
            continue;
        }
        if !digits.is_empty() {
            out.push_str(&digits.parse().map_or(digits.clone(), |id| f(id).to_string()));
            digits.clear();
        }
        if c != ' ' {
            out.push(c);
        }
    }
    Some(out + &key[1 + structure.len()..])
}

/// A counter of a group: the values `prefix`, number, `suffix`, counted per scope key.
#[derive(Clone, Debug, PartialEq)]
pub struct Counter {
    pub group: String,
    pub prefix: String,
    pub suffix: String,
    /// Least digits of the number (leading zeros).
    pub digits: usize,
    pub start: u64,
    pub step: u64,
    pub reuse: Reuse,
    /// The scope key when it is not the pattern: the structure by the ids of its rows ([`scope_by_ids`]).
    pub key: Option<String>,
}

impl Counter {
    /// The pattern of the values (`=A1-K{n}`).
    pub fn pattern(&self) -> String {
        format!("{}{{n}}{}", self.prefix, self.suffix)
    }

    /// The scope key the counter is kept under: [`Counter::key`], else the pattern.
    pub fn scope(&self) -> String {
        self.key.clone().unwrap_or_else(|| self.pattern())
    }

    pub fn value(&self, n: u64) -> String {
        format!("{}{n:0width$}{}", self.prefix, self.suffix, width = self.digits)
    }

    /// The number of `value` when it has the pattern of the counter.
    pub fn number(&self, value: &str) -> Option<u64> {
        let digits = value.strip_prefix(&self.prefix)?.strip_suffix(&self.suffix)?;
        (!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())).then(|| digits.parse().ok()).flatten()
    }
}

/// A part of the device tag format, `{name}` or `{name:width}`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    /// The identifying letters.
    Letter,
    /// The counter.
    N,
    /// The name of the page.
    Page,
    /// The column and row of the frame where the device is placed.
    Column,
    Row,
}

#[derive(Clone, Debug, PartialEq)]
enum Part {
    Text(String),
    Field(Field, usize),
}

/// A device tag format: fixed text and the fields `{letter}`, `{n}`, `{page}`, `{column}` and `{row}`, each with an
/// optional least width (`{page:2}` writes page 9 as `09`).
#[derive(Clone, Debug, PartialEq)]
pub struct TagFormat {
    parts: Vec<Part>,
}

/// What a format makes of a place: the tag before the counter, and when it has one, the digits of the counter and the
/// text after it.
#[derive(Clone, Debug, PartialEq)]
pub struct Filled {
    pub head: String,
    pub counter: Option<(usize, String)>,
}

/// The characters that separate the structure identifiers of a tag: a format must not write them.
const SEPARATORS: [char; 5] = ['=', '+', '-', '&', '#'];

impl TagFormat {
    /// Reads a format; the reason when it is not one.
    pub fn parse(s: &str) -> Result<TagFormat, String> {
        let mut parts = Vec::new();
        let mut rest = s;
        let text = |t: &str, parts: &mut Vec<Part>| -> Result<(), String> {
            if t.contains('}') {
                return Err(tr("A brace of the format is not closed").into());
            }
            if let Some(c) = t.chars().find(|c| SEPARATORS.contains(c) || c.is_whitespace()) {
                return Err(tr_fmt!("The format must not contain '{}'", c));
            }
            if !t.is_empty() {
                parts.push(Part::Text(t.into()));
            }
            Ok(())
        };
        while let Some(open) = rest.find('{') {
            text(&rest[..open], &mut parts)?;
            let Some(len) = rest[open..].find('}') else { return Err(tr("A brace of the format is not closed").into()) };
            let inner = &rest[open + 1..open + len];
            let unknown = || tr_fmt!("Unknown field {} in the format", format!("{{{inner}}}"));
            let (name, width) = inner.split_once(':').map_or((inner, None), |(n, w)| (n, Some(w)));
            let field = match name {
                "letter" => Field::Letter,
                "n" => Field::N,
                "page" => Field::Page,
                "column" => Field::Column,
                "row" => Field::Row,
                _ => return Err(unknown()),
            };
            let width = match width {
                None => 0,
                Some(w) => w.parse::<usize>().ok().filter(|w| (1..=9).contains(w)).ok_or_else(unknown)?,
            };
            parts.push(Part::Field(field, width));
            rest = &rest[open + len + 1..];
        }
        text(rest, &mut parts)?;
        let count = |f: Field| parts.iter().filter(|p| matches!(p, Part::Field(x, _) if *x == f)).count();
        if count(Field::Letter) == 0 {
            return Err(tr_fmt!("The format needs {}", "{letter}"));
        }
        if count(Field::N) > 1 {
            return Err(tr_fmt!("The format may hold {} once only", "{n}"));
        }
        Ok(TagFormat { parts })
    }

    /// Whether the format writes `field`.
    pub fn has(&self, field: Field) -> bool {
        self.parts.iter().any(|p| matches!(p, Part::Field(f, _) if *f == field))
    }

    /// Whether the tag depends on where the device is placed.
    pub fn by_place(&self) -> bool {
        self.has(Field::Page) || self.has(Field::Column) || self.has(Field::Row)
    }

    /// The tag of a device of `letter` on the page `page` in `column` and `row`, split at the counter.
    pub fn fill(&self, letter: &str, page: &str, column: &str, row: &str) -> Filled {
        let mut out = Filled { head: String::new(), counter: None };
        for part in &self.parts {
            let piece = match part {
                Part::Text(t) => t.clone(),
                Part::Field(Field::N, width) => {
                    out.counter = Some((*width, String::new()));
                    continue;
                }
                Part::Field(Field::Letter, _) => letter.to_string(),
                Part::Field(Field::Page, w) => pad(page, *w),
                Part::Field(Field::Column, w) => pad(column, *w),
                Part::Field(Field::Row, w) => pad(row, *w),
            };
            match &mut out.counter {
                Some((_, after)) => after.push_str(&piece),
                None => out.head.push_str(&piece),
            }
        }
        out
    }
}

/// `value` with its leading digits filled up to `width` with zeros (`9` → `09`, `3.a` → `03.a`).
fn pad(value: &str, width: usize) -> String {
    let digits = value.bytes().take_while(u8::is_ascii_digit).count();
    if digits == 0 || digits >= width {
        return value.to_string();
    }
    format!("{}{value}", "0".repeat(width - digits))
}

/// How the tags of new devices are made (roadmap F25.7 and F25.8, first part).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DeviceTags {
    /// New devices get their tag by the format; off: identifying letters and a counter per structure (`-K1`).
    pub by_format: bool,
    pub format: String,
    /// Formats of single identifying letters (`Q`), before `format`.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub letters: BTreeMap<String, String>,
    pub start: u32,
    pub step: u32,
    pub reuse: Reuse,
}

/// The format of tags without position: letters and counter.
pub const PLAIN: &str = "{letter}{n}";

impl Default for DeviceTags {
    fn default() -> DeviceTags {
        DeviceTags { by_format: false, format: "{letter}{page}.{column}{row}".into(), letters: BTreeMap::new(), start: 1, step: 1, reuse: Reuse::Never }
    }
}

impl DeviceTags {
    pub fn is_default(&self) -> bool {
        *self == DeviceTags::default()
    }

    /// The format of the identifying letters `letter` as written ([`PLAIN`] when tags are not made by format).
    pub fn format_of(&self, letter: &str) -> &str {
        if !self.by_format {
            return PLAIN;
        }
        self.letters.iter().find(|(l, _)| l.eq_ignore_ascii_case(letter)).map_or(&self.format, |(_, f)| f)
    }

    /// Whether every format can be read; the first reason when one cannot.
    pub fn check(&self) -> Result<(), String> {
        TagFormat::parse(&self.format)?;
        for (letter, f) in &self.letters {
            if letter.is_empty() || !letter.chars().all(|c| c.is_alphabetic()) {
                return Err(tr_fmt!("'{}' is not an identifying letter", letter));
            }
            TagFormat::parse(f).map_err(|e| tr_fmt!("Format of {}: {}", letter, e))?;
        }
        if self.step == 0 {
            return Err(tr("The step must be 1 or more").into());
        }
        Ok(())
    }
}
