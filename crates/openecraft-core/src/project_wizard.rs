//! The project wizard for meter cabinets and their distribution: a few answers about
//! the site, the building and its loads ([`Wizard`]) become a whole project. The
//! wizard first works out what the installation needs without a manufacturer, under
//! the rules of the country and the grid operator of the site ([`crate::grid`]): the
//! meters and how they are mounted, the selective main circuit breakers, main switches
//! and surge arrester, the circuits and residual current devices of each distribution
//! and the module spaces they take ([`plan`]). Then it looks for the parts in the
//! catalogs of the manufacturers chosen for each role (cabinet system, main circuit
//! breakers, protective devices, surge arrester); a role a manufacturer cannot fill
//! takes a generic part and says so. [`build`] draws the project: cover sheet,
//! single-line overview, the main supply with the meters, a page per group of
//! circuits, the meter cabinets with their panels and devices, bill of materials and
//! device list, with the site and the grid operator set so that the project check
//! compares it with the operator's rules.

use crate::grid::{self, Profile, Rules, Site};
use crate::model::electrical::Earthing;
use crate::parts::cabinet::{self, MeterMounting, Need, PanelData, PanelRole, Role};
use crate::parts::Part;
use openecraft_i18n::{tr, tr_fmt};
use serde::{Deserialize, Serialize};

mod build;
pub use build::{build, project, tag};

/// The kind of building.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Building {
    #[default]
    SingleFamily,
    TwoFamily,
    Apartments,
    Commercial,
}

impl Building {
    pub const ALL: [Building; 4] = [Building::SingleFamily, Building::TwoFamily, Building::Apartments, Building::Commercial];

    pub fn title(self) -> &'static str {
        match self {
            Building::SingleFamily => tr("Single-family house"),
            Building::TwoFamily => tr("Two-family house"),
            Building::Apartments => tr("Apartment building"),
            Building::Commercial => tr("Commercial building"),
        }
    }

    /// Units a building of this kind usually has.
    pub fn units(self) -> u32 {
        match self {
            Building::SingleFamily | Building::Commercial => 1,
            Building::TwoFamily => 2,
            Building::Apartments => 6,
        }
    }
}

/// Which meter a load is connected to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Metering {
    /// There is no such load.
    #[default]
    None,
    /// Behind the meter of the first unit.
    Household,
    /// A meter of its own.
    OwnMeter,
}

impl Metering {
    pub const ALL: [Metering; 3] = [Metering::None, Metering::Household, Metering::OwnMeter];

    pub fn title(self) -> &'static str {
        match self {
            Metering::None => tr("None"),
            Metering::Household => tr("On the household meter"),
            Metering::OwnMeter => tr("Own meter"),
        }
    }
}

/// The manufacturer chosen for each role; empty or `Generic`: the generic parts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Makers {
    /// Meter cabinets and their panels.
    pub cabinet: String,
    /// Selective main circuit breakers.
    pub main_breaker: String,
    /// Miniature circuit breakers, residual current devices and main switches.
    pub protection: String,
    /// Surge arrester.
    pub surge: String,
}

impl Default for Makers {
    fn default() -> Self {
        let g = || GENERIC.to_string();
        Makers { cabinet: g(), main_breaker: g(), protection: g(), surge: g() }
    }
}

/// Manufacturer name of the generic parts.
pub const GENERIC: &str = "Generic";

/// The answers of the wizard.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Wizard {
    /// Name of the project; empty: the street of the site.
    pub name: String,
    /// Date of the project (`2026-11-30`).
    pub date: String,
    pub country: String,
    /// Profile id of the grid operator; empty: the national rules only.
    pub operator: String,
    pub site: Site,
    /// Network system of the installation.
    pub network: Earthing,
    /// Rated current of the service fuse, A.
    pub service_fuse: f32,
    pub building: Building,
    /// Dwelling or commercial units, each with a meter of its own.
    pub units: u32,
    /// A meter for the general supply of the building (stairs, cellar, outside).
    pub general: bool,
    pub heat_pump: Metering,
    /// Electrical power of the heat pump, kW.
    pub heat_pump_kw: f32,
    pub charging: Metering,
    pub charging_points: u32,
    /// Power of a charging point, kW (11 or 22).
    pub charging_kw: f32,
    /// Peak power of a PV system, kWp; 0: none.
    pub pv_kwp: f32,
    /// The PV system feeds all of its energy into the grid over a meter of its own;
    /// else it feeds the surplus over the meter of the first unit.
    pub pv_full_feed_in: bool,
    /// Load of a commercial unit, kW: above the limit of direct metering it gets a
    /// transformer-rated metering.
    pub commercial_kw: f32,
    /// Meter mounting; `None`: the one the grid operator prefers.
    pub mounting: Option<MeterMounting>,
    /// Rated current of the selective main circuit breakers, A; 0: the grid
    /// operator's.
    pub main_breaker: f32,
    pub makers: Makers,
    /// Rows of the cabinets (7 or 9).
    pub rows: u32,
    /// A media field for network devices.
    pub media: bool,
    /// A surge arrester in the main supply.
    pub surge: bool,
    /// Single-phase circuits of a dwelling unit.
    pub circuits: u32,
    /// Module spaces of the distribution to keep free, %.
    pub reserve: f32,
    /// Further grid operator profiles (those of the project or the company).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub profiles: Vec<Profile>,
}

impl Default for Wizard {
    fn default() -> Self {
        Wizard {
            name: String::new(),
            date: String::new(),
            country: "DE".into(),
            operator: String::new(),
            site: Site::default(),
            network: Earthing::TnCS,
            service_fuse: 63.0,
            building: Building::SingleFamily,
            units: 1,
            general: false,
            heat_pump: Metering::None,
            heat_pump_kw: 9.0,
            charging: Metering::None,
            charging_points: 1,
            charging_kw: 11.0,
            pv_kwp: 0.0,
            pv_full_feed_in: false,
            commercial_kw: 30.0,
            mounting: None,
            main_breaker: 0.0,
            makers: Makers::default(),
            rows: 7,
            media: false,
            surge: true,
            circuits: 10,
            reserve: 20.0,
            profiles: Vec::new(),
        }
    }
}

impl Wizard {
    /// The name of the first number among the answers that is no finite number (one too large for an `f32`
    /// arrives infinite from JSON); `Ok` when all are.
    pub fn check(&self) -> Result<(), &'static str> {
        let numbers = [
            ("service_fuse", self.service_fuse),
            ("heat_pump_kw", self.heat_pump_kw),
            ("charging_kw", self.charging_kw),
            ("pv_kwp", self.pv_kwp),
            ("commercial_kw", self.commercial_kw),
            ("main_breaker", self.main_breaker),
            ("reserve", self.reserve),
        ];
        numbers.iter().find(|(_, x)| !x.is_finite()).map_or(Ok(()), |(name, _)| Err(*name))
    }
}

/// What a final circuit feeds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Load {
    Lighting,
    Sockets,
    Cooker,
    Appliance,
    General,
    HeatPump,
    Charging,
    Pv,
}

/// A final circuit of a distribution.
#[derive(Clone, Debug, PartialEq)]
pub struct Circuit {
    pub title: String,
    pub load: Load,
    pub poles: u32,
    pub current: f32,
    /// Characteristics in the order of preference.
    pub characteristics: &'static str,
    /// Index of its residual current device in [`MeterPlan::rcds`]; `None`: none.
    pub rcd: Option<usize>,
    /// Part of the miniature circuit breaker.
    pub part: String,
}

/// A residual current device of a distribution.
#[derive(Clone, Debug, PartialEq)]
pub struct Rcd {
    pub current: f32,
    pub kind: char,
    pub part: String,
}

/// A meter place and the distribution behind it.
#[derive(Clone, Debug, PartialEq)]
pub struct MeterPlan {
    /// Function of its devices (`M1`).
    pub function: String,
    pub title: String,
    pub mounting: MeterMounting,
    /// Transformer-rated metering (no selective main circuit breaker).
    pub transformer: bool,
    /// Rated current of the selective main circuit breaker, A.
    pub main_breaker: f32,
    pub main_breaker_part: String,
    /// Part of the main switch after the meter; empty: none.
    pub main_switch: String,
    pub meter_part: String,
    /// Energy flows both ways (PV surplus).
    pub two_way: bool,
    pub rcds: Vec<Rcd>,
    pub circuits: Vec<Circuit>,
}

impl MeterPlan {
    /// Module spaces its distribution takes.
    pub fn modules(&self, parts: &[Part]) -> f32 {
        let of = |n: &str| parts.iter().find(|p| p.number == n).and_then(cabinet::modules).unwrap_or(1.0);
        self.rcds.iter().map(|r| of(&r.part)).sum::<f32>() + self.circuits.iter().map(|c| of(&c.part)).sum::<f32>()
    }
}

/// A cabinet: its part and the panels of its fields from the left.
#[derive(Clone, Debug, PartialEq)]
pub struct CabinetPlan {
    pub part: String,
    pub panels: Vec<String>,
}

/// What the wizard plans.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub rules: Option<Rules>,
    pub meters: Vec<MeterPlan>,
    /// The surge arrester of the main supply; empty: none.
    pub surge: String,
    pub cabinets: Vec<CabinetPlan>,
    /// Module spaces of the distribution panels and those the devices take.
    pub module_spaces: f32,
    pub modules: f32,
    /// The manufacturer of the cabinets (the generic one when the chosen one lacked a
    /// panel).
    pub cabinet_maker: String,
    /// Parts that took the place of a part of the chosen manufacturer.
    pub generic: Vec<String>,
    /// What the user should know, translated.
    pub notes: Vec<String>,
}

impl Plan {
    /// Free module spaces of the distribution, %.
    pub fn free(&self) -> f32 {
        if self.module_spaces <= 0.0 {
            0.0
        } else {
            100.0 * (self.module_spaces - self.modules).max(0.0) / self.module_spaces
        }
    }

    pub fn meter_places(&self) -> usize {
        self.meters.len()
    }
}

/// The parts the wizard chooses from: the generic catalog and the bundled catalogs of
/// the manufacturers.
pub fn catalog() -> Vec<Part> {
    crate::parts::bundled::default_parts()
}

/// The manufacturers to choose from for a role.
pub fn makers(parts: &[Part], role: Role) -> Vec<String> {
    cabinet::manufacturers_for(parts, role)
}

/// The manufacturers of meter cabinets with meter panels.
pub fn cabinet_makers(parts: &[Part]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for c in parts.iter().filter(|p| cabinet::cabinet(p).is_some()) {
        let meters = c.accessories.iter().any(|a| parts.iter().any(|p| &p.number == a && cabinet::panel(p).is_some_and(|d| d.role == PanelRole::Meter)));
        if meters && !out.iter().any(|m| m.eq_ignore_ascii_case(&c.manufacturer)) {
            out.push(c.manufacturer.clone());
        }
    }
    out.sort_by(|a, b| crate::model::natural_cmp(a, b));
    out
}

fn maker(m: &str) -> &str {
    if m.trim().is_empty() {
        GENERIC
    } else {
        m.trim()
    }
}

/// Chooses parts for needs, the generic one where the manufacturer has none.
struct Chooser<'a> {
    parts: &'a [Part],
    generic: Vec<String>,
    missing: Vec<String>,
}

impl Chooser<'_> {
    fn pick(&mut self, m: &str, need: &Need, what: String) -> String {
        // The manufacturer's part that breaks the short-circuit current, else its best one:
        // the check reports a breaking capacity too low.
        let any_ik = Need { ik: 0.0, ..need.clone() };
        if let Some(p) = cabinet::best(self.parts, maker(m), need).or_else(|| cabinet::best(self.parts, maker(m), &any_ik)) {
            return p.number.clone();
        }
        let generic = |n: &Need| cabinet::best(self.parts, GENERIC, n).or_else(|| cabinet::best(self.parts, "", n));
        match generic(need).or_else(|| generic(&any_ik)) {
            Some(p) => {
                if !self.generic.contains(&p.number) {
                    self.generic.push(p.number.clone());
                }
                p.number.clone()
            }
            None => {
                self.missing.push(what);
                String::new()
            }
        }
    }
}

/// Current of a three-phase load of `kw` at 400 V, cos phi 0.9.
fn amps(kw: f32) -> f32 {
    kw * 1000.0 / (3f32.sqrt() * 400.0 * 0.9)
}

/// The smallest of the ratings at or above `a`.
fn rating(a: f32, ratings: &[f32]) -> f32 {
    ratings.iter().copied().find(|r| *r + 0.01 >= a).unwrap_or(*ratings.last().unwrap_or(&a))
}

fn circuit(title: String, load: Load, poles: u32, current: f32, characteristics: &'static str) -> Circuit {
    Circuit { title, load, poles, current, characteristics, rcd: None, part: String::new() }
}

/// The circuits of a dwelling unit with `n` single-phase circuits.
fn dwelling(n: u32) -> Vec<Circuit> {
    let n = n.max(4);
    let mut v = Vec::new();
    let lights = (n / 4).max(1);
    for i in 1..=lights {
        v.push(circuit(tr_fmt!("Lighting {}", i), Load::Lighting, 1, 10.0, "BC"));
    }
    v.push(circuit(tr("Washing machine").into(), Load::Appliance, 1, 16.0, "BC"));
    v.push(circuit(tr("Dishwasher").into(), Load::Appliance, 1, 16.0, "BC"));
    for i in 1..=(n - lights - 2).max(1) {
        v.push(circuit(tr_fmt!("Sockets {}", i), Load::Sockets, 1, 16.0, "BC"));
    }
    v.push(circuit(tr("Cooker").into(), Load::Cooker, 3, 16.0, "BC"));
    v
}

fn general_supply() -> Vec<Circuit> {
    vec![
        circuit(tr("Stairwell lighting").into(), Load::General, 1, 10.0, "BC"),
        circuit(tr("Outside lighting").into(), Load::General, 1, 10.0, "BC"),
        circuit(tr("Cellar sockets").into(), Load::General, 1, 16.0, "BC"),
        circuit(tr("Heating").into(), Load::General, 1, 16.0, "BC"),
        circuit(tr("Door intercom").into(), Load::General, 1, 10.0, "BC"),
    ]
}

/// Groups the circuits that need one behind residual current devices of 30 mA: at most
/// six single-phase circuits per device, a charging point on one of its own.
fn group(m: &mut MeterPlan) {
    let mut count = 0;
    for i in 0..m.circuits.len() {
        match m.circuits[i].load {
            Load::HeatPump | Load::Pv => {}
            Load::Charging => {
                m.rcds.push(Rcd { current: 40.0, kind: 'A', part: String::new() });
                m.circuits[i].rcd = Some(m.rcds.len() - 1);
            }
            _ => {
                if count % 6 == 0 {
                    m.rcds.push(Rcd { current: 40.0, kind: 'A', part: String::new() });
                }
                m.circuits[i].rcd = Some(m.rcds.len() - 1);
                count += 1;
            }
        }
    }
}

fn meter(n: usize, title: String, mounting: MeterMounting, circuits: Vec<Circuit>) -> MeterPlan {
    MeterPlan {
        function: format!("M{n}"),
        title,
        mounting,
        transformer: false,
        main_breaker: 0.0,
        main_breaker_part: String::new(),
        main_switch: String::new(),
        meter_part: String::new(),
        two_way: false,
        rcds: Vec::new(),
        circuits,
    }
}

/// The meters and their distributions the answers need.
fn meters(w: &Wizard, mounting: MeterMounting) -> Vec<MeterPlan> {
    let mut v: Vec<MeterPlan> = Vec::new();
    let units = w.units.max(1);
    for i in 1..=units {
        let (title, circuits) = if w.building == Building::Commercial {
            (tr_fmt!("Commercial unit {}", i), dwelling(w.circuits))
        } else {
            (tr_fmt!("Dwelling {}", i), dwelling(w.circuits))
        };
        v.push(meter(v.len() + 1, title, mounting, circuits));
    }
    if w.general {
        v.push(meter(v.len() + 1, tr("General supply").into(), mounting, general_supply()));
    }
    let hp = circuit(tr("Heat pump").into(), Load::HeatPump, 3, rating(amps(w.heat_pump_kw.max(1.0)), &[16.0, 20.0, 25.0, 32.0]), "CB");
    match w.heat_pump {
        Metering::None => {}
        Metering::Household => v[0].circuits.push(hp),
        Metering::OwnMeter => v.push(meter(v.len() + 1, tr("Heat pump").into(), mounting, vec![hp])),
    }
    let cp = |i: u32| circuit(tr_fmt!("Charging point {}", i), Load::Charging, 3, if w.charging_kw > 11.5 { 32.0 } else { 16.0 }, "CB");
    let points: Vec<Circuit> = (1..=w.charging_points.max(1)).map(cp).collect();
    match w.charging {
        Metering::None => {}
        Metering::Household => v[0].circuits.extend(points),
        Metering::OwnMeter => v.push(meter(v.len() + 1, tr("Charging points").into(), mounting, points)),
    }
    if w.pv_kwp > 0.0 {
        let pv = circuit(tr("PV inverter").into(), Load::Pv, 3, rating(amps(w.pv_kwp), &[16.0, 20.0, 25.0, 32.0]), "CB");
        if w.pv_full_feed_in {
            let mut m = meter(v.len() + 1, tr("PV generation").into(), mounting, vec![pv]);
            m.two_way = true;
            v.push(m);
        } else {
            v[0].circuits.push(pv);
            v[0].two_way = true;
        }
    }
    v
}

/// The meter panels a set of meters needs: (mounting, meter places). eHZ meters go two
/// to a panel; with a surge arrester one panel has a single place, so that the
/// arrester sits beside its main circuit breaker in the connection room.
pub fn meter_panels(meters: &[MeterPlan], surge: bool) -> Vec<(MeterMounting, u32)> {
    let ehz = meters.iter().filter(|m| m.mounting == MeterMounting::Ehz).count() as u32;
    let three = meters.iter().filter(|m| m.mounting == MeterMounting::ThreePoint).count() as u32;
    let mut v = Vec::new();
    let single = surge && three == 0 && ehz > 0 && ehz.is_multiple_of(2);
    let pairs = if single { ehz / 2 - 1 } else { ehz / 2 };
    for _ in 0..pairs {
        v.push((MeterMounting::Ehz, 2));
    }
    for _ in 0..(ehz - 2 * pairs) {
        v.push((MeterMounting::Ehz, 1));
    }
    for _ in 0..three {
        v.push((MeterMounting::ThreePoint, 1));
    }
    v
}

/// The panels of a cabinet system for the fields.
struct System<'a> {
    cabinets: Vec<&'a Part>,
    panels: Vec<(&'a Part, PanelData)>,
}

fn system<'a>(parts: &'a [Part], maker: &str, rows: u32) -> System<'a> {
    let cabinets: Vec<&Part> = parts
        .iter()
        .filter(|p| p.manufacturer.eq_ignore_ascii_case(maker) && cabinet::cabinet(p).is_some_and(|c| c.rows == rows))
        .collect();
    let mut panels: Vec<(&Part, PanelData)> = Vec::new();
    for c in &cabinets {
        for a in &c.accessories {
            if let Some((p, d)) = parts.iter().find(|p| &p.number == a).and_then(|p| cabinet::panel(p).map(|d| (p, d))) {
                if d.fields == 1 && d.rows == rows && !panels.iter().any(|(q, _)| q.number == p.number) {
                    panels.push((p, d));
                }
            }
        }
    }
    System { cabinets, panels }
}

/// Requirements a panel must meet.
struct PanelNeed<'a> {
    rules: &'a crate::grid::Requirements,
    network: &'a str,
}

impl System<'_> {
    fn meter(&self, mounting: MeterMounting, places: u32, n: &PanelNeed) -> Option<&Part> {
        let rfz = if n.rules.rfz == Some(true) { n.rules.rfz_height.unwrap_or(0.0) } else { 0.0 };
        let wiring = n.rules.meter_wiring.unwrap_or(0.0);
        self.panels
            .iter()
            .filter(|(_, d)| d.role == PanelRole::Meter && d.mounting == Some(mounting) && d.meter_places == places && d.control_places == 0)
            .filter(|(_, d)| cabinet::panel_for_network(d, n.network) && (rfz <= 0.0 || d.rfz + 0.5 >= rfz) && (!d.wired || d.meter_wiring <= 0.0 || d.meter_wiring + 0.01 >= wiring))
            .min_by(|(a, da), (b, db)| (!da.wired, da.reserve_places, da.networks.len()).cmp(&(!db.wired, db.reserve_places, db.networks.len())).then(a.price.total_cmp(&b.price)))
            .map(|(p, _)| *p)
    }

    fn distribution(&self, apz: bool) -> Option<(&Part, &PanelData)> {
        self.panels
            .iter()
            .filter(|(p, d)| d.role == PanelRole::Distribution && d.apz == apz && d.module_spaces > 0 && d.device_rows > 0 && !p.description.to_lowercase().contains("load management"))
            .max_by(|(a, da), (b, db)| da.module_spaces.cmp(&db.module_spaces).then(b.price.total_cmp(&a.price)))
            .map(|(p, d)| (*p, d))
    }

    fn of_role(&self, role: PanelRole) -> Option<&Part> {
        self.panels.iter().filter(|(_, d)| d.role == role).min_by(|(a, _), (b, _)| a.price.total_cmp(&b.price)).map(|(p, _)| *p)
    }

    /// The smallest cabinet with at least `fields` fields.
    fn cabinet(&self, fields: u32) -> Option<&Part> {
        self.cabinets
            .iter()
            .filter(|c| cabinet::cabinet(c).is_some_and(|d| d.fields >= fields))
            .min_by(|a, b| {
                let (fa, fb) = (cabinet::cabinet(a).map_or(0, |d| d.fields), cabinet::cabinet(b).map_or(0, |d| d.fields));
                fa.cmp(&fb).then(a.price.total_cmp(&b.price))
            })
            .copied()
    }

    fn max_fields(&self) -> u32 {
        self.cabinets.iter().filter_map(|c| cabinet::cabinet(c)).map(|d| d.fields).max().unwrap_or(0)
    }
}

/// The panels of the fields: meter panels, then the distribution (the first with the
/// connection point zone), the media panel. None when the system lacks one.
fn fields(sys: &System, meters: &[MeterPlan], w: &Wizard, surge: bool, modules: f32, apz: bool, need: &PanelNeed) -> Option<(Vec<String>, f32)> {
    let (reserve, media) = (w.reserve, w.media);
    let mut out = Vec::new();
    for (mounting, places) in meter_panels(meters, surge) {
        out.push(sys.meter(mounting, places, need)?.number.clone());
    }
    let wanted = modules * (1.0 + reserve.max(0.0) / 100.0);
    let mut spaces = 0.0;
    let mut first = true;
    while spaces < wanted || first {
        let (p, d) = if first && apz { sys.distribution(true)? } else { sys.distribution(false).or_else(|| sys.distribution(true))? };
        out.push(p.number.clone());
        spaces += d.module_spaces as f32;
        first = false;
    }
    if media {
        out.push(sys.of_role(PanelRole::Media)?.number.clone());
    }
    Some((out, spaces))
}

/// Splits the fields over cabinets of the system, blind panels in the fields left.
fn cabinets(sys: &System, panels: &[String]) -> Option<Vec<CabinetPlan>> {
    let most = sys.max_fields().max(1) as usize;
    let mut out = Vec::new();
    for chunk in panels.chunks(most) {
        let c = sys.cabinet(chunk.len() as u32)?;
        let mut list = chunk.to_vec();
        let fields = cabinet::cabinet(c).map_or(0, |d| d.fields) as usize;
        if let Some(blind) = sys.of_role(PanelRole::Blind) {
            while list.len() < fields {
                list.push(blind.number.clone());
            }
        }
        out.push(CabinetPlan { part: c.number.clone(), panels: list });
    }
    Some(out)
}

/// Works out what the answers need and the parts of the chosen manufacturers for it.
pub fn plan(w: &Wizard, parts: &[Part]) -> Plan {
    let lib = grid::merged(&w.profiles);
    let rules = grid::rules_for(&lib, &w.country, &w.operator);
    let rq = rules.as_ref().map(|r| r.rules.clone()).unwrap_or_default();
    let mut notes = Vec::new();
    let allowed = rules.as_ref().map(|r| r.mountings()).unwrap_or_else(|| MeterMounting::ALL.to_vec());
    let mounting = match w.mounting {
        Some(m) if allowed.contains(&m) => m,
        Some(m) => {
            notes.push(tr_fmt!("The grid operator does not allow {}: {} instead", grid::mounting_title(m), grid::mounting_title(allowed[0])));
            allowed[0]
        }
        None => allowed[0],
    };
    let mut meters = meters(w, mounting);
    // A commercial unit above the limit of direct metering: transformer-rated.
    if w.building == Building::Commercial {
        let limit = rq.direct_metering_max.unwrap_or(63.0);
        if amps(w.commercial_kw) > limit {
            meters[0].transformer = true;
            meters[0].mounting = MeterMounting::ThreePoint;
            notes.push(tr_fmt!("{} A of the commercial unit are above the {} A of direct metering: transformer-rated metering", amps(w.commercial_kw).round(), limit));
        }
    }
    let base = if w.main_breaker > 0.0 { w.main_breaker } else { rq.main_breaker_default.unwrap_or(35.0) };
    let most = rq.main_breaker_max.unwrap_or(63.0);
    let mut ch = Chooser { parts, generic: Vec::new(), missing: Vec::new() };
    let three_point_switch = rq.main_switch_three_point == Some(true);
    let every_switch = rq.main_switch_every_meter == Some(true);
    for m in meters.iter_mut() {
        let charging: f32 = m.circuits.iter().filter(|c| c.load == Load::Charging).map(|c| c.current).sum();
        let wanted = if charging > 16.0 { base.max(50.0) } else { base };
        if wanted > most {
            notes.push(tr_fmt!("{}: {} A main circuit breaker above the {} A allowed, {} A taken", m.title, wanted, most, most));
        }
        m.main_breaker = rating(wanted.min(most), &[35.0, 50.0, 63.0]);
        if !m.transformer {
            m.main_breaker_part = ch.pick(&w.makers.main_breaker, &Need::new(Role::MainBreaker, 3, m.main_breaker), tr_fmt!("Selective main circuit breaker {} A", m.main_breaker));
        }
        if every_switch || (three_point_switch && m.mounting == MeterMounting::ThreePoint) {
            m.main_switch = ch.pick(&w.makers.protection, &Need::new(Role::MainSwitch, 3, 63.0), tr("Main switch 63 A").into());
        }
        m.meter_part = match (m.transformer, m.mounting) {
            (true, _) => "GEN.METER-3PT-CT",
            (false, MeterMounting::ThreePoint) => "GEN.METER-3PT",
            (false, MeterMounting::Ehz) => "GEN.METER-EHZ",
        }
        .into();
        group(m);
        for i in 0..m.circuits.len() {
            let c = &m.circuits[i];
            // The supply's short-circuit current, the one `build` gives the project.
            let mut need = Need::new(Role::Breaker, c.poles, c.current).characteristics(c.characteristics);
            need.ik = crate::model::electrical::Supply::default().ik_max;
            let what = tr_fmt!("Circuit breaker {}P {} A", c.poles, c.current);
            m.circuits[i].part = ch.pick(&w.makers.protection, &need, what);
        }
        for r in m.rcds.iter_mut() {
            let mut need = Need::new(Role::ResidualCurrent, 4, r.current);
            need.kind = r.kind;
            r.part = ch.pick(&w.makers.protection, &need, tr_fmt!("Residual current device {} A", r.current));
        }
    }
    let surge_wanted = w.surge || rq.surge_protection == Some(true);
    if !w.surge && surge_wanted {
        notes.push(tr("The rules ask for a surge arrester in the main supply: one is planned").into());
    }
    let surge = if surge_wanted {
        let mut need = Need::new(Role::Surge, if w.network == Earthing::TnC { 3 } else { 4 }, 0.0);
        need.lightning = rq.surge_type1 == Some(true);
        ch.pick(&w.makers.surge, &need, tr("Surge arrester").into())
    } else {
        String::new()
    };
    let modules: f32 = meters.iter().map(|m| m.modules(parts)).sum();
    let rows = if [7, 9].contains(&w.rows) { w.rows } else { 7 };
    let need = PanelNeed { rules: &rq, network: grid::earthing_code(w.network) };
    let apz = rq.apz == Some(true);
    let mut cabinet_maker = maker(&w.makers.cabinet).to_string();
    let mut layout = None;
    for (i, m) in [cabinet_maker.clone(), GENERIC.to_string()].iter().enumerate() {
        if i == 1 && m.eq_ignore_ascii_case(&cabinet_maker) {
            break;
        }
        let sys = system(parts, m, rows);
        if let Some((panels, spaces)) = fields(&sys, &meters, w, !surge.is_empty(), modules, apz, &need) {
            if let Some(c) = cabinets(&sys, &panels) {
                if i == 1 {
                    notes.push(tr_fmt!("{} has no meter cabinet with panels for this plan: the generic cabinet system is used", cabinet_maker));
                }
                cabinet_maker = m.clone();
                layout = Some((c, spaces));
                break;
            }
        }
    }
    let (cabinets, module_spaces) = layout.unwrap_or_default();
    if cabinets.is_empty() {
        notes.push(tr("No meter cabinet fits the plan").into());
    }
    for what in &ch.missing {
        notes.push(tr_fmt!("No part found: {}", what));
    }
    if !ch.generic.is_empty() {
        notes.push(tr_fmt!("Generic parts where the chosen manufacturer has none: {}", ch.generic.join(", ")));
    }
    if let Some(r) = rules.as_ref().filter(|r| !r.verified()) {
        notes.push(tr_fmt!("The rules of {} have not been compared with their documents: check them there", r.name()));
    }
    Plan { rules, meters, surge, cabinets, module_spaces, modules, cabinet_maker, generic: ch.generic, notes }
}
