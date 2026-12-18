//! The key of a point-to-point connection (roadmap 2.20, ADR 0009): derived from the
//! drawing, never stored with the connection itself; and the values its definition
//! points give, read through one funnel ([`effective`]).

use super::{ConnDef, Project, Wire, P};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt;
use std::str::FromStr;

/// Names a connection by its two connection points, sorted, so that exchanging the
/// source and target ends keeps the key. A connection point is `(symbol id, pin index)`
/// until connection points get IDs of their own (roadmap 2.43); callers use only the
/// type, its text form (`12:0-34:1`) and serde. Parallel cable cores between the same
/// two points are connections with the same key.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ConnectionKey {
    lo: (u64, usize),
    hi: (u64, usize),
}

impl ConnectionKey {
    pub fn new(a: (u64, usize), b: (u64, usize)) -> ConnectionKey {
        ConnectionKey { lo: a.min(b), hi: a.max(b) }
    }

    /// The two connection points, the lower first.
    pub fn ends(&self) -> [(u64, usize); 2] {
        [self.lo, self.hi]
    }
}

impl fmt::Display for ConnectionKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}-{}:{}", self.lo.0, self.lo.1, self.hi.0, self.hi.1)
    }
}

impl FromStr for ConnectionKey {
    type Err = ();

    /// Reads `<symbol id>:<pin>-<symbol id>:<pin>`, the ends in any order; they are two different connection points.
    fn from_str(text: &str) -> Result<ConnectionKey, ()> {
        let (a, b) = text.split_once('-').ok_or(())?;
        let (a, b) = (a.parse::<PinKey>()?, b.parse::<PinKey>()?);
        if a == b { Err(()) } else { Ok(ConnectionKey::new(a.into(), b.into())) }
    }
}

/// One connection point, `(symbol id, pin index)`, written `12:0`: an end of a
/// pre-planned connection ([`ConnDef::from`], [`ConnDef::to`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PinKey(pub u64, pub usize);

impl From<PinKey> for (u64, usize) {
    fn from(p: PinKey) -> (u64, usize) {
        (p.0, p.1)
    }
}

impl fmt::Display for PinKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.0, self.1)
    }
}

impl FromStr for PinKey {
    type Err = ();

    fn from_str(text: &str) -> Result<PinKey, ()> {
        let (s, p) = text.trim().split_once(':').ok_or(())?;
        Ok(PinKey(s.trim().parse().map_err(|_| ())?, p.trim().parse().map_err(|_| ())?))
    }
}

impl Serialize for PinKey {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for PinKey {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<PinKey, D::Error> {
        let text = String::deserialize(d)?;
        text.parse().map_err(|()| serde::de::Error::custom(format!("not a connection point: {text}")))
    }
}

impl Serialize for ConnectionKey {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for ConnectionKey {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<ConnectionKey, D::Error> {
        let text = String::deserialize(d)?;
        text.parse().map_err(|()| serde::de::Error::custom(format!("not a connection key: {text}")))
    }
}

/// Where the connection point `end` is (page index, symbol index), when its symbol is
/// placed and has the pin.
pub fn locate(prj: &Project, end: PinKey) -> Option<(usize, usize)> {
    let (pi, si) = prj.pages.iter().enumerate().find_map(|(pi, pg)| pg.symbols.iter().position(|s| s.id == end.0).map(|si| (pi, si)))?;
    prj.symbol(&prj.pages[pi].symbols[si].sym).is_some_and(|d| end.1 < d.pins.len()).then_some((pi, si))
}

/// The points bound to their line, by (page, line), built once per query run. A point
/// whose `line` names a wire it does not lie on is left out (an orphan).
#[derive(Default)]
pub struct Index<'a>(HashMap<(usize, u64), Vec<&'a ConnDef>>);

impl<'a> Index<'a> {
    /// The points of the pages `pages`.
    pub fn new(prj: &'a Project, pages: impl IntoIterator<Item = usize>) -> Self {
        let mut map: HashMap<(usize, u64), Vec<&'a ConnDef>> = HashMap::new();
        for pi in pages.into_iter().collect::<BTreeSet<_>>() {
            let Some(pg) = prj.pages.get(pi).filter(|pg| !pg.conn_defs.is_empty()) else { continue };
            let wires: HashMap<u64, &Wire> = pg.wires.iter().map(|w| (w.id, w)).collect();
            for cd in pg.conn_defs.iter().filter(|c| c.line != 0 && wires.get(&c.line).is_some_and(|w| c.lies_on(w))) {
                map.entry((pi, cd.line)).or_default().push(cd);
            }
        }
        Index(map)
    }

    /// The points of the whole project.
    pub fn all(prj: &'a Project) -> Self {
        Self::new(prj, 0..prj.pages.len())
    }
}

/// The points on the wires `wires` of a connection (page index, wire ID): those placed by
/// hand first, then those placed for a number ([`ConnDef::hidden`]), each lowest ID first.
pub fn definition_points_of<'a>(index: &Index<'a>, wires: &[(usize, u64)]) -> Vec<&'a ConnDef> {
    let mut v: Vec<&ConnDef> = wires.iter().filter_map(|w| index.0.get(w)).flatten().copied().collect();
    v.sort_by_key(|c| (c.hidden, c.id));
    v.dedup_by_key(|c| c.id);
    v
}

/// Where a value of a connection comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Source {
    #[default]
    None,
    /// The definition point of this ID.
    Point(u64),
    /// Its wires (and what they inherit: cable, class, potential, project).
    Wire,
}

/// A value with its source.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Value {
    pub text: String,
    pub source: Source,
}

/// The values the definition points of a connection give.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Values {
    pub number: Value,
    pub color: Value,
    pub cross_section: Value,
    pub class: Value,
    pub cable: Value,
    pub core: Value,
}

/// The values of the points `points` ([`definition_points_of`]): each from the first
/// point that sets it; empty values define nothing.
pub fn values_of(points: &[&ConnDef]) -> Values {
    let first = |f: fn(&ConnDef) -> &String| {
        points.iter().find(|c| !f(c).is_empty()).map(|c| Value { text: f(c).clone(), source: Source::Point(c.id) }).unwrap_or_default()
    };
    Values {
        number: first(|c| &c.number),
        color: first(|c| &c.color),
        cross_section: first(|c| &c.cross_section),
        class: first(|c| &c.class),
        cable: first(|c| &c.cable),
        core: first(|c| &c.core),
    }
}

/// The value a connection shows: that of its definition point, else the one read from
/// its wires, `wire` (decision 7 of plan 2.20).
pub fn effective(point: &Value, wire: String) -> Value {
    if !point.text.is_empty() {
        return point.clone();
    }
    Value { source: if wire.is_empty() { Source::None } else { Source::Wire }, text: wire }
}

/// Gives the connection of the wires `wires` (page index, wire ID) the number `number`,
/// set by hand when `fixed` (decision 9 of plan 2.20). Its points placed by hand that give
/// a number take it, but not an automatic one: they give none then, so that the next numbering
/// can change it. Without such a point, one placed for the number does, in the middle of the
/// longest wire of its first page, and the other points placed for a number go. An empty
/// number takes it away: points placed for a number go. Returns the number of points
/// changed.
pub fn set_number(prj: &mut Project, wires: &[(usize, u64)], number: &str, fixed: bool) -> usize {
    set_numbers(prj, &[(wires, number)], fixed)
}

/// [`set_number`] for many connections at once (renumbering), each by its wires.
pub fn set_numbers(prj: &mut Project, numbers: &[(&[(usize, u64)], &str)], fixed: bool) -> usize {
    // The wires and the points of each line, by (page, line), found once.
    let mut lines: HashMap<(usize, u64), &Wire> = HashMap::new();
    let mut at: HashMap<(usize, u64), Vec<usize>> = HashMap::new();
    for pi in numbers.iter().flat_map(|(wires, _)| wires.iter().map(|w| w.0)).collect::<BTreeSet<_>>() {
        let pg = &prj.pages[pi];
        lines.extend(pg.wires.iter().map(|w| ((pi, w.id), w)));
        for (i, c) in pg.conn_defs.iter().enumerate().filter(|(_, c)| c.line != 0 && lines.get(&(pi, c.line)).is_some_and(|w| c.lies_on(w))) {
            at.entry((pi, c.line)).or_default().push(i);
        }
    }
    let mut set: Vec<(usize, usize, &str)> = Vec::new();
    let mut gone: HashSet<(usize, usize)> = HashSet::new();
    let mut placed: Vec<((usize, u64), P, &str)> = Vec::new();
    for &(wires, number) in numbers {
        let points: Vec<(usize, usize)> = wires.iter().flat_map(|&(pi, line)| at.get(&(pi, line)).into_iter().flatten().map(move |&i| (pi, i))).collect();
        let point = |&(pi, i): &(usize, usize)| &prj.pages[pi].conn_defs[i];
        let by_hand: Vec<(usize, usize)> = points.iter().copied().filter(|p| !point(p).hidden && !point(p).number.is_empty()).collect();
        let mut hidden: Vec<(usize, usize)> = points.iter().copied().filter(|p| point(p).hidden).collect();
        hidden.sort_by_key(|p| point(p).id);
        set.extend(by_hand.iter().map(|&(pi, i)| (pi, i, if fixed { number } else { "" })));
        let on_placed = (by_hand.is_empty() || !fixed) && !number.is_empty();
        let keep = on_placed.then(|| hidden.first().copied()).flatten();
        gone.extend(hidden.iter().filter(|&&p| Some(p) != keep));
        match keep {
            Some((pi, i)) => set.push((pi, i, number)),
            None if on_placed => placed.extend(label_line(&lines, wires).map(|(l, w)| (l, w.at_share(0.5), number))),
            None => {}
        }
    }
    drop(lines);
    let mut n = 0;
    for (pi, i, number) in set {
        let c = &mut prj.pages[pi].conn_defs[i];
        // A point placed by hand keeps what it says about being fixed ([`ConnDef::fixes_number`]).
        let fixed = if c.hidden { fixed } else { c.fixed };
        if c.number != number || c.fixed != fixed {
            (c.number, c.fixed) = (number.to_string(), fixed);
            n += 1;
        }
    }
    n += gone.len();
    for pi in gone.iter().map(|g| g.0).collect::<BTreeSet<_>>() {
        let mut i = 0;
        prj.pages[pi].conn_defs.retain(|_| {
            i += 1;
            !gone.contains(&(pi, i - 1))
        });
    }
    for ((pi, line), pos, number) in placed {
        // The same on every computer and in every branch, as in `Project::migrate_wire_numbers`.
        let own = crate::objectid::derived(line).filter(|id| !prj.pages[pi].conn_defs.iter().any(|c| c.id == *id));
        let id = own.unwrap_or_else(|| prj.new_id());
        prj.pages[pi].conn_defs.push(ConnDef { id, pos, line, t: 0.5, hidden: true, fixed, number: number.to_string(), ..Default::default() });
        n += 1;
    }
    // A number an older clip or a project built in code left on a wire is read no more.
    for &(pi, line) in numbers.iter().flat_map(|(wires, _)| wires.iter()) {
        if let Some(w) = prj.pages[pi].wires.iter_mut().find(|w| w.id == line && w.has_legacy_number()) {
            w.clear_legacy_number();
        }
    }
    n
}

/// Removes the points placed for another number than `number`, the one a point placed by hand
/// gives the connection of the wires `wires`; those of a number set by hand only with
/// `include_fixed`.
pub fn remove_overridden(prj: &mut Project, wires: &[(usize, u64)], number: &str, include_fixed: bool) {
    for &(pi, line) in wires {
        prj.pages[pi].conn_defs.retain(|c| !(c.hidden && c.line == line && c.number != number && (include_fixed || !c.fixed)));
    }
}

/// Keeps one point placed for a number on each of the lines `lines`, which several wires became:
/// an automatic number goes where another point placed for a number is.
pub fn join_numbers(points: &mut Vec<ConnDef>, lines: &HashSet<u64>) {
    let mut held: HashSet<u64> = points.iter().filter(|c| c.hidden && c.fixed && lines.contains(&c.line)).map(|c| c.line).collect();
    points.retain(|c| !c.hidden || c.fixed || !lines.contains(&c.line) || held.insert(c.line));
}

/// The page [`set_number`] places a point on for the number `number` of the connection of
/// the wires `wires`, when it places one: none of its points gives a number by hand or is
/// placed for one.
pub fn placing_page(prj: &Project, wires: &[(usize, u64)], number: &str) -> Option<usize> {
    let points = definition_points_of(&Index::new(prj, wires.iter().map(|w| w.0)), wires);
    if number.is_empty() || points.iter().any(|c| c.hidden || !c.number.is_empty()) {
        return None;
    }
    let lines: HashMap<(usize, u64), &Wire> = wires.iter().filter_map(|&(pi, id)| prj.pages.get(pi)?.wires.iter().find(|w| w.id == id).map(|w| ((pi, id), w))).collect();
    label_line(&lines, wires).map(|((pi, _), _)| pi)
}

/// The wire of `wires` a point placed for the number sits on: the longest one of the
/// first page with wires that have a length (`wirenum::label_wire` draws the number).
fn label_line<'a>(lines: &HashMap<(usize, u64), &'a Wire>, wires: &[(usize, u64)]) -> Option<((usize, u64), &'a Wire)> {
    let len = |w: &Wire| w.a.dist(w.b);
    let found: Vec<((usize, u64), &Wire)> = wires.iter().filter_map(|w| lines.get(w).map(|&l| (*w, l))).filter(|(_, w)| len(w) > 0.0).collect();
    let first = found.iter().map(|f| f.0 .0).min()?;
    found.into_iter().filter(|f| f.0 .0 == first).max_by(|a, b| (!a.1.hide_labels).cmp(&!b.1.hide_labels).then(len(a.1).total_cmp(&len(b.1))).then(b.1.id.cmp(&a.1.id)))
}

#[cfg(test)]
mod tests;
