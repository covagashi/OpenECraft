//! The cables of the circuit: a core of a cable with a length and a cross-section has
//! the resistance of its conductor, so that what it feeds has less voltage than what
//! feeds it. A net with such cores is no longer one node: its connection points fall
//! into the groups the cores join, each a node of its own.
//!
//! The wires inside a cabinet stay without resistance: their lengths are metres, those
//! of the cables to the plant tens of metres. The reactance of a cable is left out,
//! it counts from cross-sections the simulation of a control cabinet seldom meets.

use super::circuit::Node;
use super::Uf;
use crate::model::Project;
use crate::netlist::{connections, Connection, Netlist, PinRef};
use crate::production::cross_section_mm2;
use crate::symbols::Func;
use std::collections::HashMap;

/// A core of a cable between two nodes.
#[derive(Clone, Debug, PartialEq)]
pub struct Lead {
    pub cable: String,
    pub core: String,
    pub a: usize,
    pub b: usize,
    /// Resistance of the conductor at its temperature in operation, Ω.
    pub ohms: f64,
    /// m.
    pub length: f64,
    /// mm².
    pub cross_section: f64,
}

impl Lead {
    /// Cable and core: `-W1 BN`.
    pub fn name(&self) -> String {
        if self.core.is_empty() { self.cable.clone() } else { format!("{} {}", self.cable, self.core) }
    }
}

/// What the cables make of the nodes.
#[derive(Default)]
pub(super) struct Split {
    pub leads: Vec<Lead>,
    /// The node of a connection point that is not the one of its net.
    pub pins: HashMap<(u64, usize), usize>,
    /// The node of a wire that is not the one of its net, and the core it is.
    pub wire_node: HashMap<u64, usize>,
    pub wire_lead: HashMap<u64, usize>,
}

/// Resistance of a conductor, Ω.
pub fn resistance(prj: &Project, length: f64, mm2: f64) -> f64 {
    f64::from(prj.electrical.conditions.rho_hot()) * length / mm2
}

/// The cores with a resistance among the connections: index of the connection, its
/// length in m and its cross-section in mm².
fn cores(prj: &Project, conns: &[Connection]) -> Vec<(usize, f64, f64)> {
    let mut out = Vec::new();
    for (i, c) in conns.iter().enumerate().filter(|(_, c)| !c.cable.is_empty()) {
        let Some(cable) = prj.cables.iter().find(|k| k.tag == c.cable).filter(|k| k.length > 0.0) else { continue };
        let Some(mm2) = cross_section_mm2(&c.cross_section).or_else(|| cross_section_mm2(&cable.cross_section)) else { continue };
        out.push((i, f64::from(cable.length), f64::from(mm2)));
    }
    out
}

/// Splits the nets with cable cores; `nodes` are those of the nets (net `i` at
/// `i + 1`) and get the new ones.
pub(super) fn split(prj: &Project, nl: &Netlist, nodes: &mut Vec<Node>) -> Split {
    let mut out = Split::default();
    let measured = |c: &crate::model::Cable| c.length > 0.0;
    if !prj.cables.iter().any(measured) {
        return out;
    }
    let open = Netlist::build(prj, false);
    let conns = connections(prj, nl, &open);
    let cores = cores(prj, &conns);
    if cores.is_empty() {
        return out;
    }
    let key = |p: PinRef| (prj.pages[p.page].symbols[p.sym].id, p.pin);
    let net_of = |p: PinRef| nl.pin_net.get(&key(p)).copied();
    let mut by_net: HashMap<usize, Vec<(usize, f64, f64)>> = HashMap::new();
    for &(i, length, mm2) in &cores {
        if let (Some(a), Some(b)) = (net_of(conns[i].a), net_of(conns[i].b)) {
            if a == b && !nl.nets[a].fluid {
                by_net.entry(a).or_default().push((i, length, mm2));
            }
        }
    }
    let mut nets: Vec<usize> = by_net.keys().copied().collect();
    nets.sort_unstable();
    for net in nets {
        let cores = &by_net[&net];
        let pins = &nl.nets[net].pins;
        let index: HashMap<(u64, usize), usize> = pins.iter().enumerate().map(|(i, p)| (key(*p), i)).collect();
        let at = |p: PinRef| index.get(&key(p)).copied();
        let mut uf = Uf::new(pins.len());
        // Connections without resistance join their ends.
        let resistive = |i: usize| cores.iter().any(|c| c.0 == i);
        let mut wired = vec![false; pins.len()];
        for (i, c) in conns.iter().enumerate() {
            let (Some(a), Some(b)) = (at(c.a), at(c.b)) else { continue };
            (wired[a], wired[b]) = (true, true);
            if !resistive(i) {
                uf.union(a, b);
            }
        }
        // A terminal or a plug pin passes the potential from one side to the other.
        let mut through: HashMap<u64, usize> = HashMap::new();
        for (i, p) in pins.iter().enumerate() {
            let s = &prj.pages[p.page].symbols[p.sym];
            if prj.symbol(&s.sym).is_some_and(|d| s.func(&d).is_feedthrough()) {
                match through.get(&s.id) {
                    Some(&first) => uf.union(first, i),
                    None => {
                        through.insert(s.id, i);
                    }
                }
            }
        }
        // What no connection ends at (a potential, a connector) belongs to the first
        // connection point of its physical connection.
        let mut first_of: HashMap<usize, usize> = HashMap::new();
        for wanted in [true, false] {
            for (i, p) in pins.iter().enumerate().filter(|(i, _)| wired[*i] == wanted) {
                let Some(&o) = open.pin_net.get(&key(*p)) else { continue };
                match first_of.get(&o) {
                    Some(&first) if !wanted => uf.union(first, i),
                    Some(_) => {}
                    None => {
                        first_of.insert(o, i);
                    }
                }
            }
        }
        // The group fed from outside keeps the node of the net: the one with the
        // potential, otherwise the largest.
        let roots: Vec<usize> = (0..pins.len()).map(|i| uf.find(i)).collect();
        let size = |root: usize| roots.iter().filter(|r| **r == root).count();
        let potential = pins.iter().position(|p| {
            let s = &prj.pages[p.page].symbols[p.sym];
            prj.symbol(&s.sym).is_some_and(|d| s.func(&d) == Func::Potential)
        });
        let main = match potential {
            Some(i) => roots[i],
            None => roots.iter().copied().fold(roots[0], |best, r| if size(r) > size(best) { r } else { best }),
        };
        let mut node_of: HashMap<usize, usize> = HashMap::from([(main, net + 1)]);
        for (i, p) in pins.iter().enumerate() {
            let node = *node_of.entry(roots[i]).or_insert_with(|| {
                nodes.push(Node { name: nl.nets[net].name.clone(), net: Some(net), ..Default::default() });
                nodes.len() - 1
            });
            if node != net + 1 {
                out.pins.insert(key(*p), node);
            }
        }
        let node = |p: PinRef| at(p).map(|i| node_of[&roots[i]]);
        for &(i, length, mm2) in cores {
            let c = &conns[i];
            let (Some(a), Some(b)) = (node(c.a), node(c.b)) else { continue };
            if a == b {
                continue;
            }
            for (_, wire) in &c.wires {
                out.wire_lead.entry(*wire).or_insert(out.leads.len());
                out.wire_node.entry(*wire).or_insert(b);
            }
            out.leads.push(Lead { cable: c.cable.clone(), core: c.core.clone(), a, b, ohms: resistance(prj, length, mm2), length, cross_section: mm2 });
        }
        // The wires of the other connections are at the node of their ends.
        for c in &conns {
            let Some(n) = node(c.a) else { continue };
            for (_, wire) in &c.wires {
                out.wire_node.entry(*wire).or_insert(n);
            }
        }
        for (o, &first) in &first_of {
            for (_, wire) in &open.nets[*o].wires {
                out.wire_node.entry(*wire).or_insert(node_of[&roots[first]]);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests;
