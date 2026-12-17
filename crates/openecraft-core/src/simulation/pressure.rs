//! The pressures and flows of the fluid power plans: compressed air and oil run from
//! the sources through the valves to the cylinders, as the valves stand.
//!
//! Every hose line (a fluid net) is a node with a pressure. What connects two lines
//! lets a flow through that is proportional to the pressure it loses: the hoses by
//! their length and size, the valves and fittings by their flow rate. A cylinder
//! moves when the pressures on its piston overcome its friction; it then takes the
//! flow that fills its chamber, at the speed the forces are even at.
//!
//! The fluid is taken as incompressible, so a flow is the volume at the pressure of
//! its line. Pressure relief valves stay closed, accumulators and hydraulic motors
//! do nothing, P&I diagrams are left out.

use super::ratings::{self, Assumed, Assumption};
use super::solve::System;
use super::{Circuit, Phasor, Uf};
use crate::electrofluid;
use crate::fluid::{self, Medium, PortKind};
use crate::model::{Project, SymbolInst};
use crate::netlist::Netlist;
use crate::symbols::{Category, SymbolDef};
use std::collections::HashMap;

/// What a valve lets through at a pressure loss of 1 bar without data, l/min:
/// compressed air and liquids.
const VALVE_AIR: f64 = 100.0;
const VALVE: f64 = 10.0;
/// Filters, service units and other fittings let this many times more through.
const FITTING: f64 = 3.0;
/// A flow control valve without data is set to this part of what a valve lets
/// through.
const NEEDLE: f64 = 0.007;
/// Friction of a cylinder and the spring of a single-acting one, as parts of its
/// force at the pressure of the system.
const FRICTION: f64 = 0.1;
const SPRING: f64 = 0.15;
/// The fastest a piston moves, m/s: with compressed air and with liquids.
const SPEED_AIR: f64 = 1.0;
const SPEED: f64 = 0.5;
/// Friction factor of a hose.
const LAMBDA: f64 = 0.03;
/// The pressure loss the flow through a hose is taken at, bar: what a line may lose.
const LOSS: f64 = 0.1;
/// Length of a hose without one, m.
const LENGTH: f64 = 1.0;
/// Leakage of every line to the atmosphere, l/min per bar: keeps lines nothing
/// feeds at zero.
const LEAK: f64 = 1e-9;
const ROUNDS: usize = 24;

/// A hose line: a fluid net of the netlist.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub net: usize,
    /// Its hose number, otherwise the name of the net.
    pub name: String,
    pub medium: Medium,
}

/// The port of a device: its line and what the hose there lets through, l/min per
/// bar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Port {
    pub line: usize,
    pub leg: f64,
}

/// How a fitting with two ports lets the flow through.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pass {
    /// Both ways.
    Open,
    /// From `b` to `a` only.
    Check,
    /// From `a` to `b` up to this pressure behind it, bar.
    Regulator(f64),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Passage {
    pub symbol: u64,
    pub a: Port,
    pub b: Port,
    /// l/min per bar.
    pub g: f64,
    pub pass: Pass,
}

/// A directional valve.
#[derive(Clone, Debug, PartialEq)]
pub struct Valve {
    pub symbol: u64,
    pub tag: String,
    /// Its ports in the order of its connection points; none: nothing connected.
    pub ports: Vec<Option<Port>>,
    /// A port without a connection is open to the atmosphere or the tank.
    vents: Vec<bool>,
    /// The ports it connects at rest and actuated.
    rest: &'static [(usize, usize)],
    actuated: &'static [(usize, usize)],
    pub g: f64,
    /// The devices of the circuit that switch it: the first one actuates it; with a
    /// second one it stays where it is until that one puts it back.
    pub coils: Vec<usize>,
}

/// A source of pressure, or the atmosphere or a tank (no pressure).
#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    pub symbol: u64,
    pub tag: String,
    pub port: Port,
    /// bar.
    pub pressure: f64,
    /// The devices of the circuit that drive it: a pump runs with its motor. None:
    /// it always delivers.
    pub drives: Vec<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cylinder {
    pub symbol: u64,
    pub tag: String,
    /// The port that extends it and the one that retracts it.
    pub cap: Option<Port>,
    pub rod: Option<Port>,
    /// Areas of the piston on both sides, cm².
    pub cap_area: f64,
    pub rod_area: f64,
    /// m.
    pub stroke: f64,
    /// N.
    pub friction: f64,
    /// Force of the spring that retracts a single-acting one, N.
    pub spring: f64,
    /// The fastest it moves, m/s.
    pub limit: f64,
    /// A source of pressure reaches it through valves and fittings: the pressures
    /// move it.
    pub driven: bool,
    /// The motion of the circuit that is its piston.
    pub motion: Option<usize>,
}

/// Where a symbol is in the plan.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Spot {
    Line(usize),
    Passage(usize),
    Valve(usize),
    Source(usize),
    Cylinder(usize),
}

/// The fluid power plans of a project.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub lines: Vec<Line>,
    pub passages: Vec<Passage>,
    pub valves: Vec<Valve>,
    pub sources: Vec<Source>,
    pub cylinders: Vec<Cylinder>,
    by_net: HashMap<usize, usize>,
    by_symbol: HashMap<u64, Spot>,
    tags: HashMap<u64, String>,
}

/// A cylinder as the simulation has it now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Piston {
    /// Where it is on its stroke: 0 retracted, 1 extended.
    pub position: f64,
    /// Something else than the pressures moves it: for them it stands.
    pub held: bool,
}

/// The pressures and flows of a plan in one state of its valves.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    /// Per line, bar.
    pub pressure: Vec<f64>,
    /// Per line: what runs through it, l/min.
    pub flow: Vec<f64>,
    /// Per cylinder: its speed, m/s; extending is positive.
    pub speed: Vec<f64>,
    /// Per cylinder: the pressures at its two sides, bar.
    pub chambers: Vec<(f64, f64)>,
    /// Per symbol: the largest flow through it, l/min.
    through: HashMap<u64, f64>,
}

impl State {
    /// The largest flow through a symbol, l/min.
    pub fn through(&self, symbol: u64) -> f64 {
        self.through.get(&symbol).copied().unwrap_or(0.0)
    }
}

impl Plan {
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// The line of a net of the netlist.
    pub fn line(&self, net: usize) -> Option<usize> {
        self.by_net.get(&net).copied()
    }

    /// What a placed symbol is in the plan.
    pub fn spot(&self, symbol: u64) -> Option<Spot> {
        self.by_symbol.get(&symbol).copied()
    }

    /// The tag of a placed symbol of the plan.
    pub fn tag(&self, symbol: u64) -> &str {
        self.tags.get(&symbol).map_or("", String::as_str)
    }

    /// The cylinder with a tag.
    pub fn cylinder(&self, tag: &str) -> Option<usize> {
        self.cylinders.iter().position(|c| c.tag == tag)
    }

    /// The cylinders take the motions of the circuit with their tags.
    pub(super) fn link(&mut self, motions: &[super::motion::Motion]) {
        for c in &mut self.cylinders {
            c.motion = motions.iter().position(|m| m.name == c.tag);
        }
    }

    /// The pressures and flows with the valves as they stand (`valves`: actuated),
    /// the sources that deliver (`running`) and the cylinders where they are.
    pub fn solve(&self, valves: &[bool], running: &[bool], pistons: &[Piston]) -> State {
        let n = self.lines.len();
        let mut edges = self.edges(valves, running);
        let mut modes = vec![Mode::Stands; pistons.len()];
        let mut tries = vec![0; modes.len()];
        let (mut p, mut v) = (vec![0.0; n], vec![0.0; modes.len()]);
        for _ in 0..ROUNDS {
            (p, v) = self.balance(&edges, &modes);
            let mut changed = false;
            for e in &mut edges {
                changed |= e.follow(&p);
            }
            for (k, c) in self.cylinders.iter().enumerate() {
                if pistons[k].held {
                    continue;
                }
                let force = c.force(c.chambers(&p, v[k]));
                let at = pistons[k].position;
                let next = match modes[k] {
                    Mode::Stands if tries[k] < 3 && force > c.friction + 1e-9 && at < 1.0 - 1e-9 => Mode::Moves(1.0),
                    Mode::Stands if tries[k] < 3 && force < -c.friction - 1e-9 && at > 1e-9 => Mode::Moves(-1.0),
                    Mode::Moves(dir) if v[k] * dir <= 1e-12 => Mode::Stands,
                    Mode::Moves(dir) if v[k].abs() > c.limit => Mode::Given(dir * c.limit),
                    mode => mode,
                };
                if next != modes[k] {
                    if matches!(next, Mode::Moves(_)) {
                        tries[k] += 1;
                    }
                    (modes[k], changed) = (next, true);
                }
            }
            if !changed {
                break;
            }
        }
        let mut state = State { flow: vec![0.0; n], chambers: self.cylinders.iter().zip(&v).map(|(c, v)| c.chambers(&p, *v)).collect(), speed: v, pressure: p, ..Default::default() };
        let note = |state: &mut State, symbol: u64, line: usize, q: f64| {
            // What the leakage of the lines takes is no flow.
            let q = if q.abs() < 1e-6 { 0.0 } else { q };
            state.flow[line] += q.abs() / 2.0;
            let most = state.through.entry(symbol).or_default();
            *most = most.max(q.abs());
        };
        for e in &edges {
            let q = e.flow(&state.pressure);
            note(&mut state, e.symbol, e.a, q);
            if let Some(b) = e.b {
                note(&mut state, e.symbol, b, q);
            }
        }
        for (k, c) in self.cylinders.iter().enumerate() {
            let speed = state.speed[k];
            for (port, area) in [(c.cap, c.cap_area), (c.rod, c.rod_area)] {
                if let Some(port) = port {
                    note(&mut state, c.symbol, port.line, 6.0 * area * speed);
                }
            }
        }
        state
    }

    /// What connects the lines in a state of the valves.
    fn edges(&self, valves: &[bool], running: &[bool]) -> Vec<Edge> {
        let mut edges = Vec::new();
        let atmosphere = |symbol: u64, port: Port, g: f64| Edge { symbol, a: port.line, b: None, p: 0.0, g, way: Way::Plain };
        for (i, s) in self.sources.iter().enumerate().filter(|(i, _)| running[*i]) {
            edges.push(Edge { p: s.pressure, ..atmosphere(self.sources[i].symbol, s.port, s.port.leg) });
        }
        for f in &self.passages {
            let way = match f.pass {
                Pass::Open => Way::Plain,
                Pass::Check => Way::Check(false),
                Pass::Regulator(set) => Way::Regulator(set, Regulates::No),
            };
            edges.push(Edge { symbol: f.symbol, a: f.a.line, b: Some(f.b.line), p: 0.0, g: series(&[f.a.leg, f.g, f.b.leg]), way });
        }
        for (i, valve) in self.valves.iter().enumerate() {
            for &(from, to) in if valves[i] { valve.actuated } else { valve.rest } {
                match (valve.ports[from], valve.ports[to]) {
                    (Some(a), Some(b)) => edges.push(Edge { b: Some(b.line), ..atmosphere(valve.symbol, a, series(&[a.leg, valve.g, b.leg])) }),
                    (Some(a), None) if valve.vents[to] => edges.push(atmosphere(valve.symbol, a, series(&[a.leg, valve.g]))),
                    (None, Some(b)) if valve.vents[from] => edges.push(atmosphere(valve.symbol, b, series(&[b.leg, valve.g]))),
                    _ => {}
                }
            }
        }
        edges
    }

    /// The pressures of the lines and the speeds of the cylinders at which the flows
    /// at every line and the forces at every moving piston are even.
    fn balance(&self, edges: &[Edge], modes: &[Mode]) -> (Vec<f64>, Vec<f64>) {
        let n = self.lines.len();
        let moving: Vec<usize> = (0..modes.len()).filter(|&k| matches!(modes[k], Mode::Moves(_))).collect();
        let mut sys = System::new(n + moving.len());
        let add = |sys: &mut System, row: usize, col: usize, y: f64| sys.add(row, col, Phasor::real(y));
        for i in 0..n {
            add(&mut sys, i, i, LEAK);
        }
        for e in edges {
            e.stamp(&mut sys);
        }
        for (k, c) in self.cylinders.iter().enumerate() {
            match modes[k] {
                Mode::Stands => {}
                Mode::Given(v) => {
                    if let Some(port) = c.cap {
                        sys.feed(port.line, Phasor::real(-6.0 * c.cap_area * v));
                    }
                    if let Some(port) = c.rod {
                        sys.feed(port.line, Phasor::real(6.0 * c.rod_area * v));
                    }
                }
                Mode::Moves(dir) => {
                    // The row of the piston: the forces of the pressures in its
                    // chambers against the spring and the friction.
                    let u = n + moving.iter().position(|m| *m == k).unwrap_or(0);
                    let mut drag = 1e-12;
                    for (port, area, side) in [(c.cap, c.cap_area, 1.0), (c.rod, c.rod_area, -1.0)] {
                        if let Some(port) = port {
                            add(&mut sys, port.line, u, side * 6.0 * area);
                            add(&mut sys, u, port.line, side * 10.0 * area);
                            drag += 60.0 * area * area / port.leg;
                        }
                    }
                    add(&mut sys, u, u, -drag);
                    sys.feed(u, Phasor::real(c.spring + dir * c.friction));
                }
            }
        }
        let x = sys.solve();
        let speeds = (0..modes.len())
            .map(|k| match modes[k] {
                Mode::Stands => 0.0,
                Mode::Given(v) => v,
                Mode::Moves(_) => x[n + moving.iter().position(|m| *m == k).unwrap_or(0)].re,
            })
            .collect();
        (x[..n].iter().map(|p| p.re).collect(), speeds)
    }
}

impl Cylinder {
    /// The pressures in its chambers at a speed: what its lines have, less what the
    /// hoses to it lose.
    fn chambers(&self, p: &[f64], v: f64) -> (f64, f64) {
        let cap = self.cap.map_or(0.0, |port| p[port.line] - 6.0 * self.cap_area * v / port.leg);
        let rod = self.rod.map_or(0.0, |port| p[port.line] + 6.0 * self.rod_area * v / port.leg);
        (cap, rod)
    }

    /// The force that extends it, N.
    pub fn force(&self, (cap, rod): (f64, f64)) -> f64 {
        10.0 * (self.cap_area * cap - self.rod_area * rod) - self.spring
    }
}

/// What a cylinder does while the pressures are solved.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Mode {
    Stands,
    /// The pressures move it: extending (1) or retracting (-1).
    Moves(f64),
    /// It moves at this speed, m/s.
    Given(f64),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Regulates {
    /// The pressure before it is below the one it is set to: it is open.
    No,
    Yes,
    /// The pressure behind it is above the one it is set to.
    Closed,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    Plain,
    /// Lets through from `b` to `a`; it is open.
    Check(bool),
    Regulator(f64, Regulates),
}

/// What lets a flow through in one state of the valves: between two lines, or from a
/// line to a given pressure.
struct Edge {
    symbol: u64,
    a: usize,
    b: Option<usize>,
    /// The pressure at the far side without a line there, bar.
    p: f64,
    g: f64,
    way: Way,
}

impl Edge {
    fn stamp(&self, sys: &mut System) {
        let (a, g) = (self.a, Phasor::real(self.g));
        let Some(b) = self.b else {
            sys.add(a, a, g);
            sys.feed(a, Phasor::real(self.g * self.p));
            return;
        };
        match self.way {
            Way::Check(false) | Way::Regulator(_, Regulates::Closed) => {}
            Way::Plain | Way::Check(true) | Way::Regulator(_, Regulates::No) => {
                sys.add(a, a, g);
                sys.add(b, b, g);
                sys.add(a, b, -g);
                sys.add(b, a, -g);
            }
            // It feeds the line behind it like a source of its pressure and takes
            // the flow from the line before it.
            Way::Regulator(set, Regulates::Yes) => {
                sys.add(b, b, g);
                sys.feed(b, Phasor::real(self.g * set));
                sys.add(a, b, -g);
                sys.feed(a, Phasor::real(-self.g * set));
            }
        }
    }

    /// The flow from `a` to `b`, l/min.
    fn flow(&self, p: &[f64]) -> f64 {
        let Some(b) = self.b else { return self.g * (p[self.a] - self.p) };
        match self.way {
            Way::Check(false) | Way::Regulator(_, Regulates::Closed) => 0.0,
            Way::Regulator(set, Regulates::Yes) => self.g * (set - p[b]),
            _ => self.g * (p[self.a] - p[b]),
        }
    }

    /// Lets a check valve or a regulator follow the pressures. True if it changed.
    fn follow(&mut self, p: &[f64]) -> bool {
        let Some(b) = self.b else { return false };
        let (pa, pb) = (p[self.a], p[b]);
        let next = match self.way {
            Way::Plain => Way::Plain,
            Way::Check(false) => Way::Check(pb - pa > 1e-7),
            Way::Check(true) => Way::Check(pb - pa > -1e-9),
            Way::Regulator(set, state) => Way::Regulator(
                set,
                match state {
                    Regulates::No if pb > set + 1e-7 && pa >= pb - 1e-9 => Regulates::Yes,
                    Regulates::Yes if pa < set - 1e-7 => Regulates::No,
                    Regulates::Yes if pb > set + 1e-7 => Regulates::Closed,
                    Regulates::Closed if pb < set - 1e-7 => Regulates::Yes,
                    state => state,
                },
            ),
        };
        let changed = next != self.way;
        self.way = next;
        changed
    }
}

/// What several things in a row let through.
fn series(g: &[f64]) -> f64 {
    1.0 / g.iter().map(|g| 1.0 / g.max(1e-12)).sum::<f64>()
}

/// The pressure of a system without one set in the project, bar.
fn typical_pressure(medium: Medium) -> f64 {
    match medium {
        Medium::Vacuum => -0.8,
        Medium::CompressedAir | Medium::Gas => 6.0,
        Medium::HydraulicOil => 160.0,
        _ => 4.0,
    }
}

fn compressible(medium: Medium) -> bool {
    matches!(medium, Medium::CompressedAir | Medium::Vacuum | Medium::Gas | Medium::Steam)
}

/// kg/m³ at a pressure in bar.
fn density(medium: Medium, pressure: f64) -> f64 {
    match medium {
        m if compressible(m) => 1.2 * (pressure + 1.0).max(0.1),
        Medium::HydraulicOil | Medium::Lubricant => 870.0,
        _ => 1000.0,
    }
}

/// The inner diameter of a hose from its size, mm: `DN 25` is one, `8 mm` or `1/4"`
/// the outer diameter.
pub fn inner_diameter(size: &str) -> f64 {
    let numbers: Vec<f64> = size.split(|c: char| !(c.is_ascii_digit() || c == '.' || c == ',')).filter_map(|t| t.replace(',', ".").parse().ok()).collect();
    let d = match numbers[..] {
        [] => 6.0,
        [d, ..] if size.trim().to_ascii_uppercase().starts_with("DN") => d,
        [a, b, ..] if size.contains('/') && b > 0.0 => a / b * 25.4 * 0.7,
        [d, ..] => d * 0.7,
    };
    d.clamp(1.0, 1000.0)
}

/// What a hose lets through for every bar it loses, l/min: `length` in m, the inner
/// diameter `d` in mm, the density in kg/m³. The loss of a hose grows with the square
/// of the flow; it is taken as even, through the flow that costs [`LOSS`].
pub fn hose(length: f64, d: f64, density: f64) -> f64 {
    let d = d / 1000.0;
    let speed = (2.0e5 * LOSS * d / (LAMBDA * length.max(0.01) * density)).sqrt();
    std::f64::consts::PI * d * d / 4.0 * speed * 60_000.0 / LOSS
}

struct Builder<'a> {
    prj: &'a Project,
    nl: &'a Netlist,
    plan: Plan,
    legs: Vec<f64>,
    assumptions: Vec<Assumption>,
}

impl Builder<'_> {
    /// The pressure of the system a line of a medium belongs to.
    fn system(&self, medium: Medium) -> f64 {
        if self.prj.fluid.pressure != 0.0 { f64::from(self.prj.fluid.pressure) } else { typical_pressure(medium) }
    }

    fn port(&mut self, s: &SymbolInst, pin: usize) -> Option<Port> {
        let net = *self.nl.pin_net.get(&(s.id, pin))?;
        let found = &self.nl.nets[net];
        // A net of one connection point: nothing is connected there.
        if !found.fluid || found.mixed || found.pins.len() < 2 {
            return None;
        }
        if let Some(&line) = self.plan.by_net.get(&net) {
            return Some(Port { line, leg: self.legs[line] });
        }
        let (medium, size, _, length) = fluid::props_of(self.prj, found);
        let number = crate::wirenum::number_of(self.prj, found);
        let length = if length > 0.0 { f64::from(length) } else { LENGTH };
        // A hose from port to port loses what its two halves lose.
        let leg = 2.0 * hose(length, inner_diameter(&size), density(medium, self.system(medium)));
        let line = self.plan.lines.len();
        self.plan.lines.push(Line { net, name: if number.is_empty() { found.name.clone() } else { number }, medium });
        self.plan.by_net.insert(net, line);
        self.legs.push(leg);
        Some(Port { line, leg })
    }

    fn medium(&self, ports: &[Option<Port>]) -> Medium {
        ports.iter().flatten().next().map_or(self.prj.fluid.medium, |p| self.plan.lines[p.line].medium)
    }

    fn assume(&mut self, tag: &str, what: Assumed, value: f64) -> f64 {
        if !tag.is_empty() && !self.assumptions.iter().any(|a| a.device == tag && a.what == what) {
            self.assumptions.push(Assumption { device: tag.into(), what, value });
        }
        value
    }

    /// What a device lets through at a pressure loss of 1 bar, l/min: its flow rate
    /// (of compressed air in normal litres), otherwise `part` of what a valve does.
    fn rate(&mut self, tag: &str, medium: Medium, part: f64, noted: bool) -> f64 {
        // Normal litres are this many times the volume in the line.
        let normal = if compressible(medium) { (self.system(medium) + 1.0).max(0.1) } else { 1.0 };
        if let Some(rate) = ratings::number(self.prj, tag, "device.flow_rate").filter(|r| *r > 0.0) {
            return rate / normal;
        }
        let g = part * if compressible(medium) { VALVE_AIR } else { VALVE };
        if noted {
            self.assume(tag, Assumed::Flow, g * normal);
        }
        g
    }

    fn passage(&mut self, s: &SymbolInst, pass: Pass, part: f64, noted: bool) {
        let ports = [self.port(s, 0), self.port(s, 1)];
        let g = self.rate(&s.tag, self.medium(&ports), part, noted);
        self.plan.by_symbol.entry(s.id).or_insert(Spot::Passage(self.plan.passages.len()));
        if let [Some(a), Some(b)] = ports {
            self.plan.passages.push(Passage { symbol: s.id, a, b, g, pass });
        } else if let Some(port) = ports.into_iter().flatten().next() {
            self.plan.by_symbol.insert(s.id, Spot::Line(port.line));
        } else {
            self.plan.by_symbol.remove(&s.id);
        }
    }

    fn source(&mut self, s: &SymbolInst, pin: usize, pressure: Option<f64>, drives: Vec<usize>) {
        let Some(port) = self.port(s, pin) else { return };
        let medium = self.plan.lines[port.line].medium;
        let pressure = match pressure {
            Some(p) => p,
            None => match ratings::number(self.prj, &s.tag, "device.operating_pressure") {
                Some(p) => p,
                None if self.prj.fluid.pressure != 0.0 => self.system(medium),
                None => self.assume(&s.tag, Assumed::Pressure, typical_pressure(medium)),
            },
        };
        self.plan.by_symbol.insert(s.id, Spot::Source(self.plan.sources.len()));
        self.plan.sources.push(Source { symbol: s.id, tag: s.tag.clone(), port, pressure, drives });
    }

    fn valve(&mut self, s: &SymbolInst, def: &SymbolDef, c: &Circuit, rest: &'static [(usize, usize)], actuated: &'static [(usize, usize)]) {
        let ports: Vec<Option<Port>> = (0..def.pins.len()).map(|i| self.port(s, i)).collect();
        if ports.iter().all(Option::is_none) {
            return;
        }
        let kind = |i: usize| def.fluid_ports.get(&i).copied().unwrap_or_else(|| fluid::port_kind(def, s.pins.get(i).map_or("", String::as_str)));
        let vents = (0..def.pins.len()).map(|i| matches!(kind(i), PortKind::Exhaust | PortKind::Return)).collect();
        let g = self.rate(&s.tag, self.medium(&ports), 1.0, false);
        let coils = electrofluid::linked(self.prj, &s.tag).iter().filter_map(|t| c.find_device(t)).collect();
        self.plan.by_symbol.insert(s.id, Spot::Valve(self.plan.valves.len()));
        self.plan.valves.push(Valve { symbol: s.id, tag: s.tag.clone(), ports, vents, rest, actuated, g, coils });
    }

    fn cylinder(&mut self, s: &SymbolInst, single: bool) {
        let ports = [self.port(s, 0), if single { None } else { self.port(s, 1) }];
        if ports.iter().all(Option::is_none) || self.plan.cylinder(&s.tag).is_some() {
            return;
        }
        let medium = self.medium(&ports);
        let air = compressible(medium);
        let number = |b: &Self, key: &str| ratings::number(b.prj, &s.tag, key).filter(|v| *v > 0.0);
        let bore = number(self, "device.piston_diameter").unwrap_or_else(|| self.assume(&s.tag, Assumed::Piston, if air { 32.0 } else { 50.0 }));
        let rod = number(self, "device.rod_diameter").filter(|r| *r < bore).unwrap_or(bore * if air { 0.375 } else { 0.56 });
        let stroke = number(self, "device.stroke").unwrap_or_else(|| self.assume(&s.tag, Assumed::Stroke, if air { 100.0 } else { 200.0 }));
        // mm to cm².
        let area = |d: f64| std::f64::consts::PI * d * d / 400.0;
        let nominal = 10.0 * area(bore) * self.system(medium).abs();
        self.plan.by_symbol.insert(s.id, Spot::Cylinder(self.plan.cylinders.len()));
        self.plan.cylinders.push(Cylinder {
            symbol: s.id,
            tag: s.tag.clone(),
            cap: ports[0],
            rod: ports[1],
            cap_area: area(bore),
            rod_area: if single { 0.0 } else { area(bore) - area(rod) },
            stroke: stroke / 1000.0,
            friction: FRICTION * nominal,
            spring: if single { SPRING * nominal } else { 0.0 },
            limit: if air { SPEED_AIR } else { SPEED },
            driven: false,
            motion: None,
        });
    }

    fn symbol(&mut self, s: &SymbolInst, c: &Circuit) {
        let Some(def) = self.prj.symbol(&s.sym).filter(|d| d.category == Category::Fluid) else { return };
        match def.key {
            "fl_source" => self.source(s, 0, None, Vec::new()),
            "fl_pump" | "fl_compressor" => {
                let drives = electrofluid::linked(self.prj, &s.tag).iter().filter_map(|t| c.find_device(t)).collect();
                self.source(s, 0, None, drives);
            }
            "fl_tank" | "fl_silencer" => self.source(s, 0, Some(0.0), Vec::new()),
            "fl_cylinder" => self.cylinder(s, false),
            "fl_cylinder_sa" => self.cylinder(s, true),
            // The ports by their place: 2, 1, 3.
            "fl_valve32" => self.valve(s, &def, c, &[(0, 2)], &[(1, 0)]),
            // A, B, P, T.
            "fl_valve42" => self.valve(s, &def, c, &[(2, 0), (1, 3)], &[(2, 1), (0, 3)]),
            // 4, 2, 5, 1, 3.
            "fl_valve52" => self.valve(s, &def, c, &[(3, 1), (0, 2)], &[(3, 0), (1, 4)]),
            "fl_throttle" => {
                self.passage(s, Pass::Open, NEEDLE, true);
                self.passage(s, Pass::Check, 1.0, false);
            }
            "fl_flow_valve" => self.passage(s, Pass::Open, NEEDLE, true),
            "fl_check" => self.passage(s, Pass::Check, 1.0, false),
            "fl_regulator" | "fl_frl" => {
                let pass = ratings::number(self.prj, &s.tag, "device.operating_pressure").map_or(Pass::Open, Pass::Regulator);
                self.passage(s, pass, FITTING, false);
            }
            "fl_filter" | "fl_shutoff" | "fl_dryer" | "fl_lubricator" | "fl_cooler" | "fl_receiver" => self.passage(s, Pass::Open, FITTING, false),
            // Whatever else shows the pressure of its line.
            _ => {
                if let Some(port) = (0..def.pins.len()).find_map(|i| self.port(s, i)) {
                    self.plan.by_symbol.insert(s.id, Spot::Line(port.line));
                }
            }
        }
        if self.plan.by_symbol.contains_key(&s.id) {
            self.plan.tags.insert(s.id, s.tag.clone());
        }
    }

    /// Marks the cylinders a source of pressure reaches through whatever the valves
    /// may connect.
    fn reach(&mut self) {
        let plan = &mut self.plan;
        let mut uf = Uf::new(plan.lines.len());
        for f in &plan.passages {
            uf.union(f.a.line, f.b.line);
        }
        for v in &plan.valves {
            let mut ports = v.ports.iter().flatten();
            if let Some(first) = ports.next() {
                for other in ports {
                    uf.union(first.line, other.line);
                }
            }
        }
        let fed: Vec<usize> = plan.sources.iter().filter(|s| s.pressure != 0.0).map(|s| uf.find(s.port.line)).collect();
        for c in &mut plan.cylinders {
            c.driven = [c.cap, c.rod].into_iter().flatten().any(|p| fed.contains(&uf.find(p.line)));
        }
    }
}

/// The plans of the schematic pages; `nl` is the netlist with the terminals bridged,
/// `c` the circuit with its devices. With what it assumes without data.
pub(super) fn build(prj: &Project, nl: &Netlist, c: &Circuit) -> (Plan, Vec<Assumption>) {
    let mut b = Builder { prj, nl, plan: Plan::default(), legs: Vec::new(), assumptions: Vec::new() };
    for page in prj.pages.iter().filter(|p| prj.analysed(p)) {
        for s in &page.symbols {
            b.symbol(s, c);
        }
    }
    b.reach();
    (b.plan, b.assumptions)
}

#[cfg(test)]
mod tests;
