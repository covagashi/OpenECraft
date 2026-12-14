//! The key of a point-to-point connection (roadmap 2.20, ADR 0009): derived from the
//! drawing, never stored with the connection itself.

use serde::{Deserialize, Deserializer, Serialize, Serializer};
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

#[cfg(test)]
mod tests;
