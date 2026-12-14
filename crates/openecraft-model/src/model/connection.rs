//! The key of a point-to-point connection (roadmap 2.20, ADR 0009): derived from the
//! drawing, never stored with the connection itself; and the values its definition
//! points give, read through one funnel ([`effective`]).

use super::{ConnDef, Project, Wire, ON_WIRE};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::{BTreeSet, HashMap};
use std::fmt;
use std::str::FromStr;

/// Names a connection by its two connection points, sorted, so that exchanging the
/// source and target ends keeps the key. A connection point is `(symbol id, pin index)`
/// until connection points get IDs of their own (roadmap 2.43); callers use only the
/// type, its text form (`12:0-34:1`) and serde.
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

    /// Reads `<symbol id>:<pin>-<symbol id>:<pin>`, the ends in any order.
    fn from_str(text: &str) -> Result<ConnectionKey, ()> {
        let end = |t: &str| -> Result<(u64, usize), ()> {
            let (s, p) = t.trim().split_once(':').ok_or(())?;
            Ok((s.trim().parse().map_err(|_| ())?, p.trim().parse().map_err(|_| ())?))
        };
        let (a, b) = text.split_once('-').ok_or(())?;
        Ok(ConnectionKey::new(end(a)?, end(b)?))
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
            for cd in pg.conn_defs.iter().filter(|c| c.line != 0 && wires.get(&c.line).is_some_and(|w| w.distance_to(c.pos) < ON_WIRE)) {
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

/// The points on the wires `wires` of a connection (page index, wire ID), lowest ID first.
pub fn definition_points_of<'a>(index: &Index<'a>, wires: &[(usize, u64)]) -> Vec<&'a ConnDef> {
    let mut v: Vec<&ConnDef> = wires.iter().filter_map(|w| index.0.get(w)).flatten().copied().collect();
    v.sort_by_key(|c| c.id);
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
/// point that sets it (lowest ID); empty values define nothing.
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

/// Gives the points on `wires` that set a number the number `number` (empty: none), so
/// that a number typed for the connection shows. Returns the number of points changed.
pub fn set_number(prj: &mut Project, wires: &[(usize, u64)], number: &str) -> usize {
    let mut n = 0;
    for &(pi, line) in wires {
        let pg = &mut prj.pages[pi];
        let on: Vec<u64> = pg.conn_defs.iter().filter(|c| c.line == line && !c.number.is_empty() && c.number != number && c.on_line(&pg.wires)).map(|c| c.id).collect();
        for c in pg.conn_defs.iter_mut().filter(|c| on.contains(&c.id)) {
            c.number = number.to_string();
            n += 1;
        }
    }
    n
}

#[cfg(test)]
mod tests;
