//! What a page shows of a running simulation: the wires in the colour of their state,
//! the working loads and the actuated contacts, the paths that conduct through the
//! devices and the currents through the wires. Drawn through `render::Draw`, so the
//! canvas and the exports agree.

use super::flow::{self, Flow};
use super::{Kind, Run};
use crate::geom::{p, P};
use crate::model::Project;
use crate::netlist::Netlist;
use crate::render::{Draw, Ink, Opts, WIRE_W};
use std::collections::HashMap;

/// Wire with a voltage against earth or against the reference of its circuit.
pub const LIVE: [u8; 3] = [214, 48, 49];
/// Wire connected to a source without a voltage of its own: the return path.
pub const RETURN: [u8; 3] = [38, 110, 214];
/// Wire no source reaches.
pub const DEAD: [u8; 3] = [150, 150, 150];
/// Load that works: the lamp is lit, the coil is energised, the motor runs.
pub const WORKING: [u8; 3] = [232, 150, 0];
/// Contact or switch that left its rest position.
pub const ACTUATED: [u8; 3] = [30, 150, 70];
/// Device with a fault put into it, or on the path of a short circuit.
pub const FAULT: [u8; 3] = [190, 40, 200];

/// Below this voltage a wire counts as the return path (V).
const NO_VOLTAGE: f64 = 0.5;
/// Below this pressure a hose counts as vented (bar).
const NO_PRESSURE: f64 = 0.05;

/// The live state of a page: the colours that replace the ones of its wires and
/// symbols, and the paths through its symbols that conduct.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Live {
    pub wires: HashMap<u64, Ink>,
    pub symbols: HashMap<u64, Ink>,
    /// From connection point to connection point, in the colour of the wire there.
    pub paths: Vec<(P, P, Ink)>,
    /// The currents through the pieces of the wires.
    pub flows: Vec<Flow>,
}

impl Live {
    /// The page drawn with the colours of the live state.
    pub fn opts(&self) -> Opts {
        Opts { wire_inks: self.wires.clone(), symbol_inks: self.symbols.clone(), ..Opts::default() }
    }
}

/// The colour of whatever is connected to a node.
pub fn node_color(run: &Run, node: usize) -> [u8; 3] {
    if !run.fed(node) {
        DEAD
    } else if run.voltage(node).abs() < NO_VOLTAGE {
        RETURN
    } else {
        LIVE
    }
}

/// The live state of a page of the project the simulation was built from.
pub fn page(run: &Run, prj: &Project, nl: &Netlist, page_i: usize) -> Live {
    let c = run.circuit();
    let mut live = Live::default();
    let Some(page) = prj.pages.get(page_i) else { return live };
    live.flows = flow::page(run, prj, nl, page_i);
    for w in &page.wires {
        let Some(&net) = nl.wire_net.get(&w.id) else { continue };
        if !nl.nets[net].fluid {
            live.wires.insert(w.id, Ink::Color(node_color(run, c.wire_node(w.id, net))));
        } else if let Some(p) = c.fluid.line(net).and_then(|l| run.fluid().pressure.get(l)) {
            // A hose under pressure, or one that is vented.
            live.wires.insert(w.id, Ink::Color(if p.abs() < NO_PRESSURE { RETURN } else { LIVE }));
        }
    }
    for (i, valve) in c.fluid.valves.iter().enumerate() {
        if run.valve(i) && page.symbols.iter().any(|s| s.id == valve.symbol) {
            live.symbols.insert(valve.symbol, Ink::Color(ACTUATED));
        }
    }
    let shorted: Vec<usize> = run.shorted().iter().flat_map(|s| s.devices.iter().copied()).collect();
    for (i, e) in c.elements.iter().enumerate().filter(|(_, e)| e.page == page_i) {
        let Some(s) = page.symbols.iter().find(|s| s.id == e.id) else { continue };
        let Some(def) = prj.symbol(&s.sym) else { continue };
        let pin = |i: usize| def.pin_world(i, s.pos, s.rot, s.mirror);
        // An input or output of the PLC that is on, also one set by hand.
        let driven = c.points.iter().enumerate().any(|(p, point)| point.symbol == e.id && !point.analog() && run.point_value(p).truth());
        let (mut loads, mut poles) = (false, false);
        for b in e.branches.clone() {
            let branch = &c.branches[b];
            match branch.kind {
                Kind::Load { .. } | Kind::Input { .. } => loads = true,
                Kind::Pole { .. } => poles = true,
                _ => {}
            }
            if let (Kind::Pole { .. } | Kind::Link, (from, Some(to))) = (branch.kind, branch.pins) {
                if run.conducts(b) {
                    live.paths.push((pin(from), pin(to), Ink::Color(node_color(run, branch.a))));
                }
            }
        }
        if run.fault(e.device).is_some() || shorted.contains(&e.device) {
            live.symbols.insert(e.id, Ink::Color(FAULT));
        } else if driven || loads && run.works(i) {
            live.symbols.insert(e.id, Ink::Color(WORKING));
        } else if poles && run.actuated(i) {
            live.symbols.insert(e.id, Ink::Color(ACTUATED));
        }
    }
    // What a motion has moved from its start: the cylinder with its name.
    for (m, motion) in c.motions.iter().enumerate() {
        if run.position(m) > 1e-9 || run.direction(m) == 1 {
            for s in page.symbols.iter().filter(|s| s.tag == motion.name) {
                live.symbols.insert(s.id, Ink::Color(ACTUATED));
            }
        }
    }
    live
}

/// Distance of the beads that mark a current (mm), their radius and the length of an
/// arrowhead.
const BEADS: f32 = 6.0;
const BEAD: f32 = 0.55;
const ARROW: f32 = 2.4;

/// Draws the conducting paths over the page (the wires and the symbols take their
/// colours from `render::Opts`) and marks the currents through the wires. With a
/// `phase` (0 to 1, counted up with the clock) beads run along the wires the way a
/// direct current flows and swing with an alternating one; without, a still picture
/// gets an arrowhead on every piece a direct current runs through.
pub fn draw(d: &mut dyn Draw, live: &Live, phase: Option<f32>) {
    for (a, b, ink) in &live.paths {
        d.line(*a, *b, WIRE_W * 2.0, *ink, false);
    }
    for f in &live.flows {
        let ink = live.wires.get(&f.wire).copied().unwrap_or(Ink::Wire);
        let (dx, dy) = (f.to.x - f.from.x, f.to.y - f.from.y);
        let len = (dx * dx + dy * dy).sqrt();
        if len < 1e-3 {
            continue;
        }
        let (ux, uy) = (dx / len, dy / len);
        let at = |s: f32| p(f.from.x + ux * s, f.from.y + uy * s);
        match phase {
            Some(phase) => {
                let shift = if f.alternating { 0.5 + 0.3 * (phase * std::f32::consts::TAU).sin() } else { phase.rem_euclid(1.0) };
                let mut s = shift * BEADS;
                while s < len {
                    d.circle(at(s), BEAD, 0.0, ink, true);
                    s += BEADS;
                }
            }
            None if !f.alternating && len >= ARROW * 1.5 => {
                let (tip, base) = (at(len / 2.0 + ARROW / 2.0), at(len / 2.0 - ARROW / 2.0));
                let side = |k: f32| p(base.x - uy * k, base.y + ux * k);
                d.poly(&[tip, side(ARROW * 0.35), side(-ARROW * 0.35)], true, 0.0, ink, true);
            }
            None => {}
        }
    }
}

#[cfg(test)]
mod tests;
