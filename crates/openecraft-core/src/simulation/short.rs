//! Short circuits of a running simulation: a path without resistance (closed contacts,
//! links, cable cores, a device with a short-circuit or earth fault) that joins two
//! potentials of different voltage, or the two connections of a source, a power
//! supply or a transformer.
//!
//! The currents of such a path follow from the resistance of the supply alone; a
//! protective device on the path trips ([`super::trip`]), one off the path does not, so
//! the run finds them by the path itself and tells them.

use super::circuit::{Circuit, Kind, EARTH};
use super::Run;
use super::Uf;
use crate::model::simulation::Fault;
use openecraft_i18n::tr_fmt;
use std::collections::VecDeque;

/// Two given voltages that differ by less are the same potential, V.
const SAME: f64 = 1.0;

/// A short circuit in the present switching state.
#[derive(Clone, Debug, PartialEq)]
pub struct Short {
    /// When it began, s.
    pub time: f64,
    /// The two nodes the path joins: two potentials of different voltage, or the
    /// connections of the source.
    pub nodes: (usize, usize),
    /// The element whose source or secondary winding is shorted.
    pub source: Option<usize>,
    /// The devices that make the path, from the first node on: a contact that is
    /// closed, a device with a fault.
    pub devices: Vec<usize>,
}

impl Short {
    /// What tells one short circuit from another.
    pub fn key(&self) -> ((usize, usize), Option<usize>) {
        (self.nodes, self.source)
    }

    /// The tags of the devices on the path.
    pub fn through(&self, c: &Circuit) -> Vec<String> {
        self.devices.iter().map(|&d| c.devices[d].tag.clone()).filter(|t| !t.is_empty()).collect()
    }

    /// The short circuit in words: what it joins and through which devices.
    pub fn message(&self, c: &Circuit) -> String {
        let through = self.through(c).join(", ");
        let source = self.source.map(|e| c.elements[e].tag.as_str()).filter(|t| !t.is_empty());
        let (a, b) = (&c.nodes[self.nodes.0].name, &c.nodes[self.nodes.1].name);
        match (source, through.is_empty()) {
            (Some(tag), false) => tr_fmt!("{} is short-circuited through {}", tag, through),
            (Some(tag), true) => tr_fmt!("{} is short-circuited", tag),
            (None, false) => tr_fmt!("Short circuit between {} and {} through {}", a, b, through),
            (None, true) => tr_fmt!("Short circuit between {} and {}", a, b),
        }
    }
}

/// The paths without resistance: per node its neighbours and the device that joins
/// them.
struct Paths {
    next: Vec<Vec<(usize, Option<usize>)>>,
    uf: Uf,
}

impl Paths {
    fn of(run: &Run) -> Paths {
        let c = run.circuit();
        let mut p = Paths { next: vec![Vec::new(); c.nodes.len()], uf: Uf::new(c.nodes.len()) };
        for (i, b) in c.branches.iter().enumerate() {
            let device = c.elements[b.element].device;
            let shorted = run.fault(device) == Some(Fault::Short);
            let closed = match b.kind {
                Kind::Pole { .. } | Kind::Link => true,
                Kind::Load { .. } | Kind::Diode => shorted,
                _ => false,
            };
            if closed && run.conducts(i) {
                p.join(b.a, b.b, Some(device));
            }
        }
        for l in &c.leads {
            p.join(l.a, l.b, None);
        }
        // An earth fault ties the first connection of its device to earth.
        for d in (0..c.devices.len()).filter(|&d| run.fault(d) == Some(Fault::Earth)) {
            if let Some(node) = c.devices[d].elements.first().and_then(|&e| c.elements[e].branches.clone().next()).map(|i| c.branches[i].a) {
                p.join(node, EARTH, Some(d));
            }
        }
        p
    }

    fn join(&mut self, a: usize, b: usize, device: Option<usize>) {
        if a != b {
            self.next[a].push((b, device));
            self.next[b].push((a, device));
            self.uf.union(a, b);
        }
    }

    fn joined(&mut self, a: usize, b: usize) -> bool {
        self.uf.find(a) == self.uf.find(b)
    }

    /// The devices on the shortest path from `a` to `b`, from `a` on.
    fn devices(&self, a: usize, b: usize) -> Vec<usize> {
        let mut from: Vec<Option<(usize, Option<usize>)>> = vec![None; self.next.len()];
        let mut todo = VecDeque::from([a]);
        let mut seen = vec![false; self.next.len()];
        seen[a] = true;
        while let Some(n) = todo.pop_front() {
            if n == b {
                break;
            }
            for &(m, device) in &self.next[n] {
                if !seen[m] {
                    seen[m] = true;
                    from[m] = Some((n, device));
                    todo.push_back(m);
                }
            }
        }
        let mut devices = Vec::new();
        let mut n = b;
        while let Some((prev, device)) = from[n] {
            if let Some(d) = device.filter(|d| !devices.contains(d)) {
                devices.push(d);
            }
            n = prev;
        }
        devices.reverse();
        devices
    }
}

/// The short circuits of the present switching state of a run.
pub fn find(run: &Run) -> Vec<Short> {
    let c = run.circuit();
    let mut paths = Paths::of(run);
    let mut found = Vec::new();
    let mut short = |paths: &Paths, nodes: (usize, usize), source: Option<usize>| {
        found.push(Short { time: run.time(), nodes, source, devices: paths.devices(nodes.0, nodes.1) });
    };
    // Potentials of different voltage: each against the first one of its group.
    let mut first: Vec<Option<usize>> = vec![None; c.nodes.len()];
    for (i, node) in c.nodes.iter().enumerate() {
        let Some(v) = node.fixed else { continue };
        let root = paths.uf.find(i);
        match first[root] {
            None => first[root] = Some(i),
            Some(f) if (c.nodes[f].fixed.unwrap_or(v) - v).abs() > SAME => {
                short(&paths, (f, i), None);
                // One short circuit per group is enough to tell.
                first[root] = Some(usize::MAX);
            }
            Some(_) => {}
        }
    }
    let grouped = |first: &[Option<usize>], root: usize| first[root] == Some(usize::MAX);
    for (i, b) in c.branches.iter().enumerate() {
        if matches!(b.kind, Kind::Source { .. } | Kind::Output { .. }) && run.conducts(i) && paths.joined(b.a, b.b) {
            let root = paths.uf.find(b.a);
            if !grouped(&first, root) {
                short(&paths, (b.a, b.b), Some(b.element));
            }
        }
    }
    for t in &c.transformers {
        let (a, b) = t.secondary;
        if run.fed(a) && paths.joined(a, b) {
            let root = paths.uf.find(a);
            if !grouped(&first, root) {
                short(&paths, (a, b), Some(t.element));
            }
        }
    }
    found
}

#[cfg(test)]
mod tests;
