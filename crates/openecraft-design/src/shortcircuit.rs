//! Short-circuit currents and protection coordination of the mains (IEC 60909-0,
//! IEC 60364-4-41, -4-43) for radial networks: the source from the short-circuit
//! currents at the supply point or from the transformer and the network upstream,
//! the cables from the supply to each protective device and on to the end of its
//! circuit, the contribution of asynchronous motors. Checked are the highest
//! short-circuit current and its peak at each device against the breaking and making
//! capacity (or the back-up protection of the device upstream), the lowest fault
//! current at the end of its circuit against the disconnection time of table 41.1
//! (second fault in IT systems), the energy let through against the short-circuit
//! withstand of the cables (k²S²) and the selectivity of each device with the one
//! upstream: from the manufacturer's tables, the pre-arcing energy of fuses or the
//! time-current curves.

use openecraft_i18n::tr;
use crate::electrical::{circuits, Circuit, Coordination, Earthing, Supply};
use crate::model::*;
use crate::netlist::{Connection, Netlist};
use crate::parts::FnKind;
use crate::protection::{Protection, NO_TRIP};
use crate::issue::{Issue, Severity};
use std::collections::{BTreeMap, BTreeSet};

/// Voltage factors of IEC 60909-0 for low voltage (tolerance ±10 %).
pub const C_MAX: f32 = 1.1;
pub const C_MIN: f32 = 0.95;
/// Reactance of a conductor, Ω/m.
const X_CABLE: f32 = 0.08e-3;
/// Locked-rotor to rated current and peak factor of low-voltage motors
/// (IEC 60909-0, 3.8.2: ILR / IrM = 5, RM / XM = 0.42).
const MOTOR_ILR: f32 = 5.0;
const KAPPA_MOTOR: f32 = 1.3;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Z {
    r: f32,
    x: f32,
}

impl Z {
    fn abs(self) -> f32 {
        self.r.hypot(self.x)
    }

    fn add(self, o: Z) -> Z {
        Z { r: self.r + o.r, x: self.x + o.x }
    }

    fn scale(self, f: f32) -> Z {
        Z { r: self.r * f, x: self.x * f }
    }

    /// Impedance of magnitude `abs` with this R/X.
    fn with_rx(abs: f32, rx: f32) -> Z {
        let x = abs / (1.0 + rx * rx).sqrt();
        Z { r: x * rx, x }
    }

    /// Peak factor κ (IEC 60909-0, equation 55).
    fn kappa(self) -> f32 {
        if self.x <= 0.0 {
            return 1.02;
        }
        1.02 + 0.98 * (-3.0 * self.r / self.x).exp()
    }
}

/// Impedances of the supply at the incoming terminals.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Source {
    /// Positive-sequence impedance (highest short-circuit current), Ω.
    z: Z,
    /// Line-to-PE loop impedance (lowest fault current), Ω.
    z_loop: Z,
    /// Highest three-phase short-circuit current, A.
    pub ik3: f32,
    /// Lowest line-to-PE fault current, A.
    pub ik1: f32,
}

impl Source {
    pub fn of(s: &Supply) -> Source {
        let (z, z_loop) = match &s.transformer {
            Some(t) if t.power > 0.0 && t.uk > 0.0 => {
                let un2 = s.voltage * s.voltage;
                let zq = if t.network > 0.0 { C_MAX * un2 / (t.network * 1e6) } else { 0.0 };
                let zq = Z { r: 0.0995 * zq, x: 0.995 * zq };
                let sr = t.power * 1000.0;
                let zt = t.uk / 100.0 * un2 / sr;
                let rt = (t.load_losses() * un2 / (sr * sr)).min(zt);
                let zt = Z { r: rt, x: (zt * zt - rt * rt).max(0.0).sqrt() };
                // Correction factor of the transformer (equation 12a).
                let kt = 0.95 * C_MAX / (1.0 + 0.6 * zt.x / (un2 / sr));
                // Zero sequence of a Dyn transformer about its positive sequence; the
                // network upstream has none.
                (zq.add(zt.scale(kt)), zq.add(zt).scale(2.0).add(zt).scale(1.0 / 3.0))
            }
            _ => {
                let rx = if s.rx > 0.0 { s.rx } else { 0.1 };
                let z = Z::with_rx(C_MAX * s.voltage / (3f32.sqrt() * s.ik_max.max(0.01) * 1000.0), rx);
                (z, if s.ik_min > 0.0 { Z::with_rx(C_MIN * s.u0() / (s.ik_min * 1000.0), rx) } else { z.scale(2.0) })
            }
        };
        let ik3 = match &s.transformer {
            Some(t) if t.power > 0.0 && t.uk > 0.0 => C_MAX * s.voltage / (3f32.sqrt() * z.abs()),
            _ => s.ik_max.max(0.01) * 1000.0,
        };
        Source { z, z_loop, ik3, ik1: C_MIN * s.u0() / z_loop.abs() }
    }
}

/// The short-circuit currents at a point of the mains, A.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    /// Highest three-phase short-circuit current.
    pub ik_max: f32,
    /// Its peak (κ from R/X).
    pub ip: f32,
    /// Lowest line-to-PE fault current.
    pub ik_min: f32,
}

impl Source {
    /// The currents behind a cable of `length` m and `mm2` from the supply point, its
    /// protective conductor of the same cross-section (TN and TT systems); at the
    /// supply point itself without a length. The highest current with the conductors
    /// at 20 °C, the lowest with them at operating temperature, as [`faults`] has them.
    pub fn behind(&self, s: &Supply, conditions: &crate::electrical::Conditions, length: f32, mm2: f32) -> Point {
        let run = Run { per_mm2: length.max(0.0) / mm2.max(1e-3), length: length.max(0.0) };
        let z = self.z.add(run.z(conditions.material.rho20()));
        let ik_max = self.ik3 * self.z.abs() / z.abs();
        let cable_loop = run.z(conditions.rho_hot()).scale(2.0);
        Point { ik_max, ip: 2f32.sqrt() * z.kappa() * ik_max, ik_min: C_MIN * s.u0() / self.z_loop.add(cable_loop).abs() }
    }
}

/// Longest disconnection time of a final circuit (IEC 60364-4-41, table 41.1, AC) by
/// the line-to-earth voltage.
pub fn final_disconnection(u0: f32, tt: bool) -> f32 {
    let band = [132.0, 253.0, 440.0].iter().filter(|b| u0 > **b).count();
    if tt {
        [0.3, 0.2, 0.07, 0.04][band]
    } else {
        [0.8, 0.4, 0.2, 0.1][band]
    }
}

/// Short-circuit data of a circuit.
#[derive(Clone, Debug, PartialEq)]
pub struct Fault {
    pub device: String,
    pub target: (usize, u64),
    pub protection: Protection,
    /// Highest short-circuit current at the device, A.
    pub ik_max: f32,
    /// Peak short-circuit current at the device, A.
    pub ip: f32,
    /// Part of `ik_max` fed by motors, A.
    pub ik_motors: f32,
    /// Cables from the supply to the device.
    pub feeders: Vec<String>,
    /// Cable at the end of the circuit (highest impedance), empty: none.
    pub cable: String,
    pub cross_section: f32,
    /// Highest short-circuit current at the end of the circuit, A.
    pub ik_max_end: f32,
    /// Lowest fault current at the end of the circuit (line to PE; IT system: the
    /// second fault), A.
    pub ik_min_end: f32,
    /// IT system: the disconnection is checked for the second fault.
    pub second_fault: bool,
    /// The device upstream protects this one where its breaking capacity is too low
    /// (manufacturer's table).
    pub backup: Option<String>,
    /// Longest permitted disconnection time, s.
    pub limit: Option<f32>,
    /// Current that disconnects within the limit, A.
    pub trip_current: f32,
    /// Longest disconnection time at the lowest fault current, s.
    pub time: f32,
    /// The lowest fault current lies beyond the curve of a fuse: it disconnects in
    /// less than `time`, the shortest time of the curve.
    pub beyond_curve: bool,
    /// Rated residual current of a residual current device protecting the circuit, mA.
    pub residual: Option<f32>,
    /// TT system without a residual current device: the earth fault loop is unknown.
    pub needs_rcd: bool,
    /// Energy let through and what the end cable withstands (k²S²), A²s.
    pub energy: Option<(f32, f32)>,
}

impl Fault {
    /// Breaking capacity at least the short-circuit current, or back-up protection
    /// by the device upstream (`None`: no data).
    pub fn breaks(&self) -> Option<bool> {
        if self.backup.is_some() {
            return Some(true);
        }
        self.protection.breaking.map(|b| b * 1000.0 + 0.5 >= self.ik_max)
    }

    /// Making capacity at least the peak short-circuit current (`None`: no data).
    pub fn makes(&self) -> Option<bool> {
        if self.backup.is_some() {
            return Some(true);
        }
        self.protection.making.map(|m| m * 1000.0 + 0.5 >= self.ip)
    }

    pub fn disconnects(&self) -> bool {
        !self.needs_rcd && (self.limit.is_none() || self.residual.is_some() || self.limit.is_some_and(|l| self.time <= l))
    }

    pub fn withstands(&self) -> bool {
        self.energy.is_none_or(|(e, k)| e <= k)
    }

    /// All checks pass.
    pub fn is_ok(&self) -> bool {
        self.breaks() != Some(false) && self.makes() != Some(false) && self.disconnects() && self.withstands()
    }
}

/// Cable runs in series: Σ length / mm² and Σ length, m.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Run {
    per_mm2: f32,
    length: f32,
}

impl Run {
    fn of(cb: &Cable, mm2: f32) -> Run {
        Run { per_mm2: cb.length / mm2, length: cb.length }
    }

    fn add(self, o: Run) -> Run {
        Run { per_mm2: self.per_mm2 + o.per_mm2, length: self.length + o.length }
    }

    /// Impedance of one conductor at the resistivity `rho`.
    fn z(self, rho: f32) -> Z {
        Z { r: rho * self.per_mm2, x: X_CABLE * self.length }
    }
}

/// Cables with a core on one of the nets, with their cross-section (mm²).
fn cables_at<'a>(prj: &'a Project, nl: &Netlist, conns: &[Connection], nets: &BTreeSet<usize>) -> Vec<(&'a Cable, f32)> {
    let mut tags: Vec<&str> = conns
        .iter()
        .filter(|k| !k.cable.is_empty())
        .filter(|k| [k.a, k.b].iter().any(|p| nl.pin_net.get(&(prj.pages[p.page].symbols[p.sym].id, p.pin)).is_some_and(|n| nets.contains(n))))
        .map(|k| k.cable.as_str())
        .collect();
    tags.sort();
    tags.dedup();
    tags.into_iter()
        .filter_map(|t| prj.cable(t))
        .filter_map(|cb| crate::production::cross_section_mm2(&cb.cross_section).filter(|a| *a > 0.0 && cb.length > 0.0).map(|a| (cb, a)))
        .collect()
}

/// The cable with the highest impedance.
fn longest<'a>(cables: &[(&'a Cable, f32)]) -> Option<(&'a Cable, f32)> {
    cables.iter().copied().max_by(|a, b| (a.0.length / a.1).total_cmp(&(b.0.length / b.1)))
}

/// The nets from `line` up through pass-through devices (isolating strips with solid
/// links, the primaries of current transformers, direct energy meters, main contacts)
/// within `within`, the nets of the circuit upstream.
fn way_up(prj: &Project, nl: &Netlist, line: &BTreeSet<usize>, within: &BTreeSet<usize>) -> BTreeSet<usize> {
    let mut seen = BTreeSet::new();
    let mut todo: Vec<usize> = line.iter().copied().collect();
    while let Some(n) = todo.pop() {
        if !seen.insert(n) {
            continue;
        }
        for p in &nl.nets[n].pins {
            let s = &prj.pages[p.page].symbols[p.sym];
            if !crate::sizing::passes_current(prj, s) && crate::sizing::conductor_partner(prj, s, p.pin).is_none() {
                continue;
            }
            if let Some(&m) = crate::sizing::through_partner(prj, s, p.pin).and_then(|j| nl.pin_net.get(&(s.id, j))).filter(|m| within.contains(m)) {
                todo.push(m);
            }
        }
    }
    seen
}

/// Cables from the supply to each protective device: the cable of the circuit
/// upstream that reaches its line side (also through pass-through devices, [`way_up`]),
/// and so on up to the supply.
fn feeders<'a>(prj: &'a Project, nl: &Netlist, conns: &[Connection], cs: &[Circuit]) -> Vec<(Run, Vec<&'a Cable>)> {
    let behind: Vec<Vec<(&Cable, f32)>> = cs.iter().map(|c| cables_at(prj, nl, conns, &c.nets)).collect();
    let own: Vec<Option<(&Cable, f32)>> = cs
        .iter()
        .map(|c| {
            let parent = c.parent?;
            let up = &behind[parent];
            let nets = way_up(prj, nl, &c.line, &cs[parent].nets);
            let line: Vec<(&Cable, f32)> = cables_at(prj, nl, conns, &nets).into_iter().filter(|x| up.iter().any(|u| u.0.tag == x.0.tag)).collect();
            longest(&line)
        })
        .collect();
    (0..cs.len())
        .map(|i| {
            let (mut run, mut tags) = (Run::default(), Vec::new());
            let (mut at, mut depth) = (i, 0);
            while let (Some(up), true) = (cs[at].parent, depth < cs.len()) {
                if let Some((cb, mm2)) = own[at] {
                    run = run.add(Run::of(cb, mm2));
                    tags.insert(0, cb);
                }
                at = up;
                depth += 1;
            }
            (run, tags)
        })
        .collect()
}

/// A cable on the way from the supply to a protective device: its tag, length (m),
/// cross-section (mm²), the protective device upstream feeding through it and the
/// number of phases it carries.
#[derive(Clone, Debug, PartialEq)]
pub struct FeederCable {
    pub tag: String,
    pub length: f32,
    pub mm2: f32,
    pub device: String,
    pub phases: usize,
}

/// Reactance of a cable per metre, Ω (IEC 60909: 0.08 mΩ/m).
pub const CABLE_REACTANCE: f32 = X_CABLE;

/// The cables from the supply to each protective device of the mains (by its tag),
/// the one nearest the supply first.
pub fn feeder_cables(prj: &Project, nl: &Netlist, conns: &[Connection]) -> std::collections::HashMap<String, Vec<FeederCable>> {
    let cs = crate::electrical::circuits(prj, nl);
    let behind: Vec<Vec<(&Cable, f32)>> = cs.iter().map(|c| cables_at(prj, nl, conns, &c.nets)).collect();
    let mut out = std::collections::HashMap::new();
    for i in 0..cs.len() {
        let (mut at, mut depth, mut chain) = (i, 0, Vec::new());
        while let (Some(up), true) = (cs[at].parent, depth < cs.len()) {
            let line: Vec<(&Cable, f32)> = cables_at(prj, nl, conns, &cs[at].line).into_iter().filter(|x| behind[up].iter().any(|u| u.0.tag == x.0.tag)).collect();
            if let Some((cb, mm2)) = longest(&line) {
                chain.insert(0, FeederCable { tag: cb.tag.clone(), length: cb.length, mm2, device: cs[up].device.clone(), phases: cs[up].phases.len() });
            }
            at = up;
            depth += 1;
        }
        out.insert(cs[i].device.clone(), chain);
    }
    out
}

/// Locked-rotor current of a motor (`Locked rotor current: 7.2 x In` or in A).
fn locked_rotor(prj: &Project, tag: &str, rated: f32) -> f32 {
    crate::sizing::device_parts(prj, tag)
        .iter()
        .find_map(|p| {
            let v = p.tech_value("Locked rotor current")?;
            crate::electrical::value_with_unit(v, "A").filter(|a| *a > rated).or_else(|| first_value(v).map(|m| m * rated))
        })
        .unwrap_or(MOTOR_ILR * rated)
}

fn first_value(text: &str) -> Option<f32> {
    let start = text.find(|c: char| c.is_ascii_digit())?;
    text[start..].chars().take_while(|c| c.is_ascii_digit() || matches!(c, '.' | ',')).collect::<String>().replace(',', ".").parse().ok()
}

/// Short-circuit current fed by the asynchronous motors on the mains (IEC 60909-0,
/// 3.8.2: neglected up to 1 % of the current from the supply), A.
fn motor_current(prj: &Project, nl: &Netlist, ik3: f32) -> f32 {
    if !prj.electrical.supply.motors {
        return 0.0;
    }
    let motors: Vec<(f32, f32)> = crate::loads::calculate(prj, nl)
        .loads
        .iter()
        .filter(|l| matches!(l.kind, FnKind::Motor3 | FnKind::SoftStarter))
        .map(|l| (l.current, locked_rotor(prj, &l.device, l.current)))
        .collect();
    let rated: f32 = motors.iter().map(|m| m.0).sum();
    if rated <= 0.01 * ik3 {
        return 0.0;
    }
    C_MAX * motors.iter().map(|m| m.1).sum::<f32>()
}

/// Entry of the manufacturer's tables for two devices.
pub fn coordination<'a>(table: &'a [Coordination], up: &Protection, down: &Protection) -> Option<&'a Coordination> {
    (!up.part.is_empty() && !down.part.is_empty()).then(|| table.iter().find(|c| c.upstream.trim() == up.part && c.downstream.trim() == down.part)).flatten()
}

/// Short-circuit data of every circuit of the mains.
pub fn faults(prj: &Project, nl: &Netlist, conns: &[Connection]) -> Vec<Fault> {
    let el = &prj.electrical;
    let s = &el.supply;
    let limits = crate::rules::limits(prj);
    let src = Source::of(s);
    let rho20 = el.conditions.material.rho20();
    let rho_hot = el.conditions.rho_hot();
    let k = el.conditions.k();
    let motors = motor_current(prj, nl, src.ik3);
    let cs = circuits(prj, nl);
    let feeds = feeders(prj, nl, conns, &cs);
    let ik_at = |z: Z| src.ik3 * src.z.abs() / z.abs();
    cs.iter()
        .zip(&feeds)
        .map(|(c, (feed, feed_cables))| {
            let end = longest(&cables_at(prj, nl, conns, &c.nets));
            let (cable, mm2) = end.map(|(cb, a)| (cb.tag.clone(), a)).unwrap_or_default();
            let end_run = end.map(|(cb, a)| Run::of(cb, a)).unwrap_or_default();
            let z_device = src.z.add(feed.z(rho20));
            let from_supply = ik_at(z_device);
            let ik_max = from_supply + motors;
            let ip = 2f32.sqrt() * (z_device.kappa() * from_supply + KAPPA_MOTOR * motors);
            let ik_max_end = ik_at(z_device.add(end_run.z(rho20))) + motors;
            // Phase and protective conductor of the cables (same cross-section).
            let cable_loop = feed.add(end_run).z(rho_hot).scale(2.0);
            let second_fault = s.earthing == Earthing::It;
            let ik_min_end = if second_fault {
                // Two faults on different phases in circuits alike (411.6.4).
                let u = if s.neutral { s.u0() } else { s.voltage };
                C_MIN * u / cable_loop.add(src.z).scale(2.0).abs()
            } else {
                C_MIN * s.u0() / src.z_loop.add(cable_loop).abs()
            };
            let tt = s.earthing == Earthing::Tt;
            let limit = if c.is_final() {
                limits.disconnect_final.min(final_disconnection(s.u0(), tt))
            } else if tt {
                limits.disconnect_distribution.min(1.0)
            } else {
                limits.disconnect_distribution
            };
            let p = &c.protection;
            let trip_current = p.current_for(limit);
            let time = p.trip_time(ik_min_end).1;
            // The cable must withstand what the device lets through at the lowest and
            // the highest fault current.
            let energy = (mm2 > 0.0)
                .then(|| [ik_min_end, ik_max_end].iter().filter_map(|&i| p.energy(i)).reduce(f32::max))
                .flatten()
                .map(|e| (e, (k * mm2).powi(2)));
            let backup = c
                .parent
                .map(|u| &cs[u])
                .filter(|u| coordination(&el.coordination, &u.protection, p).is_some_and(|x| x.backup * 1000.0 + 0.5 >= ik_max))
                .map(|u| u.device.clone());
            Fault {
                device: c.device.clone(),
                target: (c.page, c.symbol),
                protection: c.protection.clone(),
                ik_max,
                ip,
                ik_motors: motors,
                feeders: feed_cables.iter().map(|cb| cb.tag.clone()).collect(),
                cable,
                cross_section: mm2,
                ik_max_end,
                ik_min_end,
                second_fault,
                backup,
                limit: Some(limit),
                trip_current,
                time,
                beyond_curve: p.beyond_curve(ik_min_end),
                residual: c.residual,
                needs_rcd: tt && c.residual.is_none(),
                energy,
            }
        })
        .collect()
}

/// What the selectivity of two devices is based on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Basis {
    /// Manufacturer's selectivity table.
    Table,
    /// Fuses with a rated current ratio of at least 1.6.
    FuseRatio,
    /// The energy let through downstream stays below the pre-arcing energy of the
    /// fuse upstream.
    Energy,
    /// Time-current bands.
    Curves,
}

impl Basis {
    pub fn title(self) -> &'static str {
        match self {
            Basis::Table => tr("Manufacturer's table"),
            Basis::FuseRatio => tr("Fuse ratio 1.6"),
            Basis::Energy => tr("Pre-arcing energy"),
            Basis::Curves => tr("Time-current curves"),
        }
    }
}

/// Selectivity of a protective device with the one upstream.
#[derive(Clone, Debug, PartialEq)]
pub struct Selectivity {
    pub upstream: String,
    pub downstream: String,
    pub target: (usize, u64),
    /// The devices are selective up to this current, A.
    pub limit: f32,
    /// Highest short-circuit current at the downstream device, A.
    pub ik: f32,
    pub basis: Basis,
}

impl Selectivity {
    pub fn is_total(&self) -> bool {
        self.limit >= self.ik
    }

    /// Not even overloads of the downstream device are selective.
    pub fn is_none(&self, down: &Protection) -> bool {
        self.limit < down.rated * 2.0
    }
}

/// The downstream device trips before the upstream device at the current `i`.
fn selective_at(up: &Protection, down: &Protection, i: f32) -> bool {
    let (up_min, _) = up.trip_time(i);
    let (_, down_max) = down.trip_time(i);
    (up_min == NO_TRIP && down_max == NO_TRIP) || up_min > down_max
}

/// Current up to which two devices are selective (`ik` when they are throughout).
pub fn selectivity_limit(up: &Protection, down: &Protection, ik: f32) -> f32 {
    // Fuses with a rated current ratio of 1.6 are selective (IEC 60269-1, gG).
    if up.characteristic.is_fuse() && down.characteristic.is_fuse() && up.rated >= 1.6 * down.rated - 1e-3 {
        return ik;
    }
    let start = down.rated * 1.05;
    if ik <= start {
        return ik;
    }
    let steps = 400;
    let f = (ik / start).powf(1.0 / steps as f32);
    let mut i = start;
    let mut last = start;
    for _ in 0..=steps {
        if !selective_at(up, down, i) {
            return last;
        }
        last = i;
        i *= f;
    }
    ik
}

/// Selectivity of two devices up to the short-circuit current `ik`: the
/// manufacturer's table, fuses by their ratio, the pre-arcing energy of a fuse
/// upstream, otherwise the time-current curves.
pub fn coordinate(table: &[Coordination], up: &Protection, down: &Protection, ik: f32) -> (f32, Basis) {
    if let Some(c) = coordination(table, up, down).filter(|c| c.selectivity > 0.0) {
        return ((c.selectivity * 1000.0).min(ik), Basis::Table);
    }
    let limit = selectivity_limit(up, down, ik);
    if up.characteristic.is_fuse() && down.characteristic.is_fuse() && limit >= ik && ik > down.rated * 1.05 {
        return (limit, Basis::FuseRatio);
    }
    if limit < ik && up.pre_arcing.is_some_and(|pa| down.energy(ik).is_some_and(|e| e <= pa)) {
        return (ik, Basis::Energy);
    }
    (limit, Basis::Curves)
}

/// Selectivity of every protective device with the device upstream.
pub fn selectivity(prj: &Project, nl: &Netlist, conns: &[Connection]) -> Vec<Selectivity> {
    let cs = circuits(prj, nl);
    let ik: BTreeMap<String, f32> = faults(prj, nl, conns).into_iter().map(|f| (f.device, f.ik_max)).collect();
    cs.iter()
        .filter_map(|c| {
            let up = &cs[c.parent?];
            let ik = ik.get(&c.device).copied().unwrap_or(0.0);
            let (limit, basis) = coordinate(&prj.electrical.coordination, &up.protection, &c.protection, ik);
            Some(Selectivity { upstream: up.device.clone(), downstream: c.device.clone(), target: (c.page, c.symbol), limit, ik, basis })
        })
        .collect()
}

fn ka(a: f32) -> String {
    format!("{:.2}", a / 1000.0)
}

fn amps(a: f32) -> String {
    if a.is_finite() {
        format!("{a:.0}")
    } else {
        "–".into()
    }
}

/// The busbar systems of the panel layout for the short-circuit calculation.
pub fn busbar_systems(prj: &Project, nl: &Netlist) -> Vec<Bars> {
    crate::panel::busbars::uses(prj, nl)
        .into_iter()
        .map(|u| Bars { place: prj.layout.enclosures[u.enclosure].name.clone(), part: u.part, nets: u.conductors, devices: u.devices, incoming: u.incoming })
        .collect()
}

/// A busbar system for [`busbar_problems`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bars {
    /// Where it is (the enclosure).
    pub place: String,
    /// Part number of the system.
    pub part: String,
    /// Every net of the conductors on its bars.
    pub nets: BTreeSet<usize>,
    /// The devices on it.
    pub devices: Vec<String>,
    /// The devices that feed it (their outgoing side is on the bars).
    pub incoming: Vec<String>,
}

/// The ratings of a busbar system (IEC 61439-1, 5.3): rated current, A; rated
/// short-time withstand current Icw, A, with its time, s; rated peak withstand current
/// Ipk, A. From the part data `Rated current: 800 A`, `Rated short-time withstand
/// current: 25 kA 1 s` (or `Icw`) and `Rated peak withstand current: 52.5 kA` (`Ipk`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BarRatings {
    pub current: Option<f32>,
    pub icw: Option<(f32, f32)>,
    pub ipk: Option<f32>,
}

impl BarRatings {
    pub fn of(part: &crate::parts::Part) -> BarRatings {
        let text = |keys: &[&str]| keys.iter().find_map(|k| part.tech_value(k));
        let ka = |v: &str| crate::electrical::value_with_unit(v, "kA").map(|k| k * 1000.0);
        let current = text(&["Rated current"]).and_then(|v| crate::electrical::value_with_unit(v, "A")).or_else(|| crate::sizing::parse_current(&part.current));
        let icw = text(&["Rated short-time withstand current", "Icw"]).and_then(|v| Some((ka(v)?, crate::electrical::value_with_unit(v, "s").filter(|t| *t > 0.0).unwrap_or(1.0))));
        let ipk = text(&["Rated peak withstand current", "Ipk"]).and_then(ka);
        BarRatings { current: current.filter(|c| *c > 0.0), icw: icw.filter(|i| i.0 > 0.0), ipk: ipk.filter(|i| *i > 0.0) }
    }
}

/// The short-circuit currents at the bars of a busbar system, A, and the protective
/// device upstream of them.
#[derive(Clone, Debug, PartialEq)]
pub struct AtBars {
    pub ik_max: f32,
    pub ip: f32,
    pub upstream: Option<(String, Protection)>,
}

/// The short-circuit currents at the bars of each busbar system with a phase conductor
/// (`None`: neutral, protective or DC conductors only, or no conductors): those at the
/// devices fed from the bars, otherwise those at the nearest protective device
/// upstream, otherwise those of the supply (the current at the bars is not higher).
pub fn at_bars(prj: &Project, nl: &Netlist, conns: &[Connection], bars: &[Bars]) -> Vec<Option<AtBars>> {
    let phase = |n: &usize| matches!(crate::electrical::net_kind(prj, &nl.nets[*n].name), crate::model::potentials::PotentialKind::L | crate::model::potentials::PotentialKind::Other);
    let cs = circuits(prj, nl);
    let faults = faults(prj, nl, conns);
    let s = &prj.electrical.supply;
    let supply = Source::of(s).behind(s, &prj.electrical.conditions, 0.0, 1.0);
    bars.iter()
        .map(|b| {
            let fed = |i: &usize| !cs[*i].line.is_disjoint(&b.nets) && !b.incoming.contains(&cs[*i].device);
            let on: Vec<usize> = (0..cs.len()).filter(fed).collect();
            let up = (0..cs.len()).filter(|&i| !cs[i].nets.is_disjoint(&b.nets)).min_by_key(|&i| cs[i].nets.len());
            if !b.nets.iter().any(phase) {
                return None;
            }
            let (ik_max, ip) = if !on.is_empty() {
                on.iter().map(|&i| (faults[i].ik_max, faults[i].ip)).fold((0f32, 0f32), |a, f| (a.0.max(f.0), a.1.max(f.1)))
            } else if let Some(u) = up {
                (faults[u].ik_max, faults[u].ip)
            } else {
                (supply.ik_max, supply.ip)
            };
            Some(AtBars { ik_max, ip, upstream: up.map(|u| (cs[u].device.clone(), cs[u].protection.clone())) })
        })
        .collect()
}

/// Busbar systems whose ratings are below the short-circuit currents at their bars
/// (IEC 61439-1, 10.11: Icw for its time or the energy the device upstream lets
/// through, Ipk) or below the rated currents of the devices they feed with the
/// diversity factor (IEC 61439-1, 5.4; at most the rated current of the devices
/// feeding them).
pub fn busbar_problems(prj: &Project, nl: &Netlist, conns: &[Connection], bars: &[Bars]) -> Vec<Issue> {
    let mut out = Vec::new();
    let mut without = 0;
    let target = |b: &Bars| prj.pages.iter().enumerate().find_map(|(pi, pg)| pg.symbols.iter().find(|s| b.devices.contains(&s.tag)).map(|s| (pi, s.id)));
    for (b, at) in bars.iter().zip(at_bars(prj, nl, conns, bars)) {
        let Some(part) = crate::sizing::part(prj, &b.part) else { continue };
        let r = BarRatings::of(part);
        let rated = |tag: &String| crate::protection::of_device(prj, tag).map(|p| p.rated);
        let outgoing: Vec<f32> = b.devices.iter().filter(|t| !b.incoming.contains(t)).filter_map(rated).collect();
        if let (Some(current), false) = (r.current, outgoing.is_empty()) {
            let factor = crate::loads::diversity(&prj.electrical, outgoing.len());
            let feeding: Vec<f32> = b.incoming.iter().filter_map(rated).collect();
            let mut load = outgoing.iter().sum::<f32>() * factor;
            if !feeding.is_empty() {
                load = load.min(feeding.iter().sum());
            }
            if load > current + 0.5 {
                out.push(crate::issue!(
                    Severity::Warning,
                    target(b),
                    "{}: the devices on the busbar system {} take {} A with the diversity factor {}, above its rated current {} A",
                    b.place,
                    b.part,
                    amps(load),
                    format!("{factor}"),
                    amps(current)
                ));
            }
        }
        let Some(at) = at else { continue };
        if r.icw.is_none() && r.ipk.is_none() {
            without += 1;
        }
        if let Some((icw, t)) = r.icw {
            let withstands = icw * icw * t;
            match at.upstream.as_ref().and_then(|(tag, p)| Some((tag, p.energy(at.ik_max)?))) {
                Some((tag, e)) if e > withstands => out.push(crate::issue!(
                    Severity::Error,
                    target(b),
                    "{}: {} lets through {} A²s at {} kA, the busbar system {} withstands {} A²s",
                    b.place,
                    tag,
                    format!("{e:.0}"),
                    ka(at.ik_max),
                    b.part,
                    format!("{withstands:.0}")
                )),
                None if at.ik_max > icw + 0.5 => out.push(crate::issue!(
                    Severity::Error,
                    target(b),
                    "{}: short-circuit current {} kA at the busbar system {} above its rated short-time withstand current {} kA",
                    b.place,
                    ka(at.ik_max),
                    b.part,
                    ka(icw)
                )),
                _ => {}
            }
        }
        if let Some(ipk) = r.ipk.filter(|ipk| at.ip > ipk + 0.5) {
            out.push(crate::issue!(
                Severity::Error,
                target(b),
                "{}: peak short-circuit current {} kA at the busbar system {} above its rated peak withstand current {} kA",
                b.place,
                ka(at.ip),
                b.part,
                ka(ipk)
            ));
        }
    }
    if without > 0 {
        out.push(crate::issue!(Severity::Info, None, "{} busbar systems have no short-circuit withstand data", without));
    }
    out
}

/// Check messages: breaking capacity, disconnection, withstand, selectivity.
pub fn problems(prj: &Project, nl: &Netlist, conns: &[Connection]) -> Vec<Issue> {
    let limits = crate::rules::limits(prj);
    let mut out = Vec::new();
    let faults = faults(prj, nl, conns);
    let mut without = 0;
    // Pairs that do not fit the definition are not followed (`functions::fitting_pairs`).
    for (pi, page) in prj.pages.iter().enumerate() {
        for s in &page.symbols {
            if crate::sizing::unfitting_pairs(prj, s) {
                out.push(crate::issue!(Severity::Warning, Some((pi, s.id)), "{}: the pairs the current passes through do not fit the connection points of its function definition, the calculations stop there", s.tag));
            }
        }
    }
    for f in &faults {
        match f.breaks() {
            Some(false) => out.push(crate::issue!(Severity::Error, Some(f.target), "{}: breaking capacity {} kA below the short-circuit current {} kA", f.device, format!("{}", f.protection.breaking.unwrap_or(0.0)), ka(f.ik_max))),
            None => without += 1,
            _ => {}
        }
        if f.makes() == Some(false) {
            out.push(crate::issue!(Severity::Error, Some(f.target), "{}: making capacity {} kA below the peak short-circuit current {} kA", f.device, format!("{}", f.protection.making.unwrap_or(0.0)), ka(f.ip)));
        }
        if f.needs_rcd {
            out.push(crate::issue!(Severity::Error, Some(f.target), "{}: a TT system needs a residual current device", f.device));
        } else if !f.disconnects() {
            let at = if f.cable.is_empty() { f.device.clone() } else { f.cable.clone() };
            let limit = format!("{}", f.limit.unwrap_or(0.0));
            out.push(if f.second_fault {
                crate::issue!(Severity::Error, Some(f.target), "{}: second fault current {} A at {} does not disconnect within {} s (needs {} A)", f.device, amps(f.ik_min_end), at, limit, amps(f.trip_current))
            } else {
                crate::issue!(Severity::Error, Some(f.target), "{}: fault current {} A at {} does not disconnect within {} s (needs {} A)", f.device, amps(f.ik_min_end), at, limit, amps(f.trip_current))
            });
        }
        if let Some((e, k)) = f.energy.filter(|_| !f.withstands()) {
            out.push(crate::issue!(Severity::Error, Some(f.target), "{}: lets through {} A²s, cable {} withstands {} A²s", f.device, format!("{e:.0}"), f.cable, format!("{k:.0}")));
        }
    }
    if without > 0 {
        out.push(crate::issue!(Severity::Info, None, "{} protective devices of the mains have no breaking capacity data", without));
    }
    let downs: BTreeMap<&str, &Protection> = faults.iter().map(|f| (f.device.as_str(), &f.protection)).collect();
    for s in selectivity(prj, nl, conns) {
        if s.is_total() {
            continue;
        }
        let none = downs.get(s.downstream.as_str()).is_some_and(|p| s.is_none(p));
        let severity = if none || limits.total_selectivity { Severity::Warning } else { Severity::Info };
        out.push(if none {
            crate::issue!(severity, Some(s.target), "{} and {} are not selective", s.upstream, s.downstream)
        } else {
            crate::issue!(severity, Some(s.target), "{} is selective to {} only up to {} A (short-circuit current {} A)", s.downstream, s.upstream, amps(s.limit), amps(s.ik))
        });
    }
    out
}
