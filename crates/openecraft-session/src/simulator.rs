//! The running simulation of the open project ([`Simulator`]): started and stopped by
//! the user, advanced with the clock of the application and operated by clicks on the
//! page. It is not part of the project and not saved. No UI code; the editor and the
//! website draw what `live` returns.

use openecraft_api::Plugins;
use openecraft_core::analysis::Analysis;
use openecraft_core::model::simulation::{Fault, Motion};
use openecraft_core::model::Project;
use openecraft_core::simulation::live::{self, Live};
use openecraft_core::simulation::models::Model;
use openecraft_core::simulation::plc::{Variable, Watch};
use openecraft_core::simulation::st::Value;
use openecraft_core::simulation::probe::{self, Reading};
use openecraft_core::simulation::scenario::{self, Played};
use openecraft_core::simulation::trace::{Recorder, Signal};
use openecraft_core::simulation::{Circuit, Drive, Kind, Run};
use std::collections::HashMap;

/// How long a push button stays pressed after a click (s of the simulation): longer
/// than a relay needs to pick up.
pub const TAP: f64 = 0.2;
/// What a single step lets pass (s of the simulation).
pub const STEP: f64 = 0.01;
/// The speeds offered: seconds of the simulation per second.
pub const SPEEDS: [f64; 4] = [1.0, 0.5, 0.1, 0.01];

/// What a click on the page meets while the simulation runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// An input or output of the PLC, to set by hand.
    Point(usize),
    /// A device, to operate.
    Device(usize),
}

/// What a click on a device did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operated {
    /// Switched on or off and staying there.
    Set(bool),
    /// Pressed, to be released after `TAP`.
    Tapped,
    /// Nothing but its coil moves the device, or nothing moves it at all.
    Fixed,
}

/// A motion of the running simulation as a list shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct MotionRow {
    pub motion: usize,
    pub name: String,
    /// Where it is on its way, 0 to 1.
    pub position: f64,
    /// 1: it moves forward, -1 back, 0: it rests.
    pub direction: i8,
    /// Made for a cylinder of the project, not stored.
    pub derived: bool,
}

/// A device of the running simulation as a list shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct DeviceRow {
    pub device: usize,
    pub tag: String,
    /// The device has left its rest position; one nothing moves: its loads work.
    pub on: bool,
    /// A click operates it.
    pub operable: bool,
    /// It has a load (a lamp, a motor, a coil): something that works or does not.
    pub load: bool,
    /// It is a motor: its rotor can be blocked.
    pub motor: bool,
    /// Largest voltage (V), largest current (A) and power taken (W).
    pub voltage: f64,
    pub current: f64,
    pub power: f64,
    /// Its first symbol: page and id.
    pub place: Option<(usize, u64)>,
    /// What is wrong with it.
    pub fault: Option<Fault>,
    /// A motor that runs: it turns forward.
    pub forward: Option<bool>,
}

#[derive(Default)]
pub struct Simulator {
    run: Option<Run>,
    /// The time stands still until a single step or until the pause ends.
    pub paused: bool,
    /// Index into `SPEEDS`.
    speed: usize,
    /// The analysis the circuit was built from.
    analysis: u64,
    /// Push buttons to release: time and device.
    releases: Vec<(f64, usize)>,
    /// The scenario played last: its name and what each of its steps found.
    pub played: Option<(String, Vec<Played>)>,
    /// What happened since the start: the states of the devices and the values at
    /// the probes.
    recorder: Recorder,
    /// The live pages of the state `shown` (analysis, changes of the run).
    pages: HashMap<usize, Live>,
    shown: (u64, u64),
    /// The trips of protective devices and the short circuits already told.
    told: usize,
    told_shorts: usize,
}

fn circuit(prj: &Project, an: &Analysis, plugins: &Plugins) -> Circuit {
    let mut models: Vec<Model> = plugins.device_models().cloned().collect();
    // Without the plugin of the simulation the built-in models still apply.
    if models.is_empty() {
        models = openecraft_core::simulation::models::builtin();
    }
    Circuit::build_with(prj, &an.netlist, &models)
}

impl Simulator {
    pub fn running(&self) -> bool {
        self.run.is_some()
    }

    pub fn run(&self) -> Option<&Run> {
        self.run.as_ref()
    }

    /// Seconds of the simulation per second.
    pub fn speed(&self) -> f64 {
        SPEEDS[self.speed.min(SPEEDS.len() - 1)]
    }

    pub fn set_speed(&mut self, speed: f64) {
        self.speed = SPEEDS.iter().position(|s| *s == speed).unwrap_or(0);
    }

    /// Builds the circuit of the project with the device models of the plugins and
    /// starts at rest; a running simulation starts anew.
    pub fn start(&mut self, prj: &Project, an: &Analysis, plugins: &Plugins) {
        let run = Run::new(circuit(prj, an, plugins));
        self.recorder = Recorder::states(&run);
        self.run = Some(run);
        self.analysis = an.id;
        self.releases.clear();
        self.pages.clear();
        self.played = None;
        self.paused = false;
        self.told = 0;
        self.told_shorts = 0;
    }

    pub fn stop(&mut self) {
        *self = Simulator { speed: self.speed, ..Default::default() };
    }

    /// Follows a changed project: the circuit is built anew and starts at rest. True
    /// when it did.
    pub fn follow(&mut self, prj: &Project, an: &Analysis, plugins: &Plugins) -> bool {
        let changed = self.running() && self.analysis != an.id;
        if changed {
            let paused = self.paused;
            self.start(prj, an, plugins);
            self.paused = paused;
        }
        changed
    }

    /// Lets seconds of the simulation pass; push buttons clicked before are released
    /// at their time.
    pub fn advance(&mut self, seconds: f64) {
        let Simulator { run: Some(run), recorder, releases, .. } = self else { return };
        let end = run.time() + seconds.max(0.0);
        releases.sort_by(|a, b| a.0.total_cmp(&b.0));
        while releases.first().is_some_and(|r| r.0 <= end) {
            let (at, device) = releases.remove(0);
            run.advance_observed(at - run.time(), &mut |r| recorder.sample(r));
            run.operate(device, false);
            recorder.sample(run);
        }
        run.advance_observed(end - run.time(), &mut |r| recorder.sample(r));
    }

    /// Lets the time of a frame pass (seconds of the clock) unless paused.
    pub fn tick(&mut self, seconds: f64) {
        if !self.paused {
            self.advance(seconds * self.speed());
        }
    }

    /// A single step while paused.
    pub fn step(&mut self) {
        self.advance(STEP);
    }

    /// The device of a symbol of the page, if it takes part in the simulation.
    pub fn device_of(&self, symbol: u64) -> Option<usize> {
        let c = self.run.as_ref()?.circuit();
        c.element(symbol).map(|e| c.elements[e].device)
    }

    /// A click on a device: a switch, a protective device or a sensor changes over
    /// and stays; a push button is pressed and released after `TAP`, or stays as it
    /// is put with `hold`.
    pub fn operate(&mut self, device: usize, hold: bool) -> Operated {
        let Some(run) = &mut self.run else { return Operated::Fixed };
        let d = &run.circuit().devices[device];
        if matches!(d.drive, Drive::Coil | Drive::None) {
            return Operated::Fixed;
        }
        let stays = d.latching || d.drive != Drive::Hand || hold;
        self.releases.retain(|r| r.1 != device);
        let done = if stays {
            let on = !run.is_on(device);
            run.operate(device, on);
            Operated::Set(on)
        } else {
            run.operate(device, true);
            self.releases.push((run.time() + TAP, device));
            Operated::Tapped
        };
        self.recorder.sample(run);
        done
    }

    /// Puts a fault into a device, or repairs it.
    pub fn set_fault(&mut self, device: usize, fault: Option<Fault>) {
        let Some(run) = &mut self.run else { return };
        run.set_fault(device, fault);
        self.recorder.sample(run);
    }

    /// The protective devices that tripped since this was asked last: tag, time (s)
    /// and current (A).
    pub fn tripped(&mut self) -> Vec<(String, f64, f64)> {
        let Some(run) = &self.run else { return Vec::new() };
        let new = run.trips().get(self.told..).unwrap_or_default();
        self.told = run.trips().len();
        new.iter().map(|t| (run.circuit().devices[t.device].tag.clone(), t.time, t.current)).collect()
    }

    /// The short circuits that began since this was asked last, in words.
    pub fn shorted(&mut self) -> Vec<String> {
        let Some(run) = &self.run else { return Vec::new() };
        let new = run.shorts().get(self.told_shorts..).unwrap_or_default();
        self.told_shorts = run.shorts().len();
        new.iter().map(|s| s.message(run.circuit())).collect()
    }

    /// The devices with a tag, in the order of the circuit.
    pub fn devices(&self) -> Vec<DeviceRow> {
        let Some(run) = &self.run else { return Vec::new() };
        let c = run.circuit();
        let row = |(i, d): (usize, &openecraft_core::simulation::Device)| DeviceRow {
            device: i,
            tag: d.tag.clone(),
            on: if d.drive == Drive::None { run.device_works(i) } else { run.is_on(i) },
            operable: !matches!(d.drive, Drive::Coil | Drive::None),
            load: d.elements.iter().any(|&e| c.elements[e].branches.clone().any(|b| matches!(c.branches[b].kind, Kind::Load { .. }))),
            motor: d.elements.iter().any(|&e| c.machine(e).is_some()),
            voltage: run.device_voltage(i),
            current: run.device_current(i),
            power: run.device_power(i),
            place: d.elements.first().map(|&e| (c.elements[e].page, c.elements[e].id)),
            fault: run.fault(i),
            forward: run.device_rotation(i),
        };
        c.devices.iter().enumerate().filter(|(_, d)| !d.tag.is_empty()).map(row).collect()
    }

    /// What the page shows of the running simulation (nothing of a project that
    /// changed since: `follow`). Kept until the circuit changes.
    pub fn live(&mut self, prj: &Project, an: &Analysis, page: usize) -> Option<Live> {
        let run = self.run.as_ref().filter(|_| self.analysis == an.id)?;
        let state = (an.id, run.changes());
        if self.shown != state {
            self.pages.clear();
            self.shown = state;
        }
        Some(self.pages.entry(page).or_insert_with(|| live::page(run, prj, &an.netlist, page)).clone())
    }

    /// What a measuring instrument shows at a wire or a symbol of a page.
    pub fn reading(&mut self, prj: &Project, an: &Analysis, page: usize, id: u64) -> Option<Reading> {
        let flows = self.live(prj, an, page)?.flows;
        let run = self.run.as_ref()?;
        probe::at(run, &an.netlist, &flows, id).or_else(|| {
            let s = prj.pages.get(page)?.symbols.iter().find(|s| s.id == id)?;
            probe::motion(run, &s.tag)
        })
    }

    /// What the circuit moves.
    pub fn motions(&self) -> Vec<MotionRow> {
        let Some(run) = &self.run else { return Vec::new() };
        let motions = run.circuit().motions.iter().enumerate();
        motions.map(|(m, motion)| MotionRow { motion: m, name: motion.name.clone(), position: run.position(m), direction: run.direction(m), derived: motion.derived }).collect()
    }

    /// A motion as the project stores it, or would.
    pub fn motion_model(&self, prj: &Project, motion: usize) -> Option<Motion> {
        let c = self.run.as_ref()?.circuit();
        Some(openecraft_core::simulation::motion::stored(prj, c, c.motions.get(motion)?))
    }

    /// Puts a motion to a place of its way by hand (0 to 1).
    pub fn set_position(&mut self, motion: usize, position: f64) {
        let Some(run) = &mut self.run else { return };
        if motion < run.circuit().motions.len() {
            run.set_position(motion, position);
            self.recorder.sample(run);
        }
    }

    /// What was recorded since the start.
    pub fn recorder(&self) -> &Recorder {
        &self.recorder
    }

    /// The traces worth a row in the timing diagram: the devices that changed their
    /// state and the probes.
    pub fn diagram(&self) -> Recorder {
        Recorder { traces: self.recorder.traces.iter().filter(|t| !t.signal.digital() || t.points.len() > 1).cloned().collect() }
    }

    /// Puts a probe at a wire (its voltage) or a symbol (the current through its
    /// device), or takes the one there away. True when a probe was put, none where
    /// nothing is measured.
    pub fn probe(&mut self, an: &Analysis, id: u64) -> Option<bool> {
        let run = self.run.as_ref().filter(|_| self.analysis == an.id)?;
        let signal = probe::signal(run, &an.netlist, id)?;
        if self.recorder.has(signal) {
            self.recorder.remove(signal);
            Some(false)
        } else {
            Some(self.recorder.add(run, signal))
        }
    }

    /// The input or output of the PLC at a symbol: of a card with several the one
    /// whose connection point is nearest to `at`.
    pub fn point_at(&self, prj: &Project, symbol: u64, at: openecraft_core::geom::P) -> Option<usize> {
        let c = self.run.as_ref()?.circuit();
        let s = prj.pages.iter().flat_map(|p| &p.symbols).find(|s| s.id == symbol)?;
        let def = prj.symbol(&s.sym)?;
        let far = |pin: usize| def.pins.get(pin).map_or(f32::MAX, |_| (def.pin_world(pin, s.pos, s.rot, s.mirror) - at).len());
        (0..c.points.len()).filter(|&i| c.points[i].symbol == symbol).min_by(|&a, &b| far(c.points[a].pin).total_cmp(&far(c.points[b].pin)))
    }

    /// What a click on a symbol at `at` meets: an input or output of the PLC before
    /// the device of the symbol.
    pub fn target(&self, prj: &Project, symbol: u64, at: openecraft_core::geom::P) -> Option<Target> {
        self.point_at(prj, symbol, at).map(Target::Point).or_else(|| self.device_of(symbol).map(Target::Device))
    }

    /// A click on an input or output of the PLC: forces the opposite of what it is,
    /// or lets a forced one go. What it is forced to now.
    pub fn force_point(&mut self, point: usize) -> Option<Value> {
        let run = self.run.as_mut()?;
        let forced = match run.plc().forced(point) {
            Some(_) => None,
            None => Some(Value::Bool(!run.point_value(point).truth())),
        };
        run.force(point, forced);
        self.recorder.sample(run);
        forced
    }

    /// The watch table of the PLC: its inputs and outputs, then the variables of its
    /// program.
    pub fn watch(&self) -> Vec<Watch> {
        self.run.as_ref().map(Run::watch).unwrap_or_default()
    }

    /// Sets a variable of the PLC by hand (an input or output is forced), or lets a
    /// forced one go.
    pub fn set_variable(&mut self, variable: Variable, value: Option<Value>) {
        let Some(run) = &mut self.run else { return };
        match (variable, value) {
            (_, Some(value)) => run.set_variable(variable, value),
            (Variable::Point(point), None) => run.force(point, None),
            (Variable::Slot(_), None) => {}
        }
        self.recorder.sample(run);
    }

    /// Takes a probe away.
    pub fn remove_probe(&mut self, signal: Signal) {
        if !signal.digital() {
            self.recorder.remove(signal);
        }
    }

    /// Plays a scenario of the project from rest and stays in the state it ends in,
    /// paused. False for an unknown scenario.
    pub fn play(&mut self, prj: &Project, an: &Analysis, plugins: &Plugins, name: &str) -> bool {
        let Some(s) = prj.simulation.scenario(name) else { return false };
        // The probes stay where they are while the circuit is the same.
        let kept = self.run.is_some() && self.analysis == an.id;
        let probes: Vec<Signal> = self.recorder.traces.iter().map(|t| t.signal).filter(|s| kept && !s.digital()).collect();
        let mut recorded: Option<Recorder> = None;
        let outcome = scenario::play_with(circuit(prj, an, plugins), &s.steps, &mut |run| match recorded.as_mut() {
            Some(rec) => rec.sample(run),
            None => {
                let mut rec = Recorder::states(run);
                for signal in &probes {
                    rec.add(run, *signal);
                }
                recorded = Some(rec);
            }
        });
        self.recorder = recorded.unwrap_or_default();
        self.pages.clear();
        self.run = Some(outcome.run);
        self.analysis = an.id;
        self.releases.clear();
        self.told = 0;
        self.played = Some((s.name.clone(), outcome.steps));
        self.paused = true;
        true
    }
}

#[cfg(test)]
mod tests;
