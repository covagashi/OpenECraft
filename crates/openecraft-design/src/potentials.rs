//! Potential definitions: kind, voltage, wire colour and cross-section of a named
//! potential (L1, N, PE, +24V …). Wires without their own colour / cross-section
//! take them from the wires drawn joined to them, else from their connection class
//! ([`ConnectionClass`]) or that of a wire joined to them, else from the potential of
//! their net, otherwise from the project default. A net without a potential of its own takes
//! the one before the poles of a device that passes it on ([`potential_partner`]: the
//! wire after a circuit breaker is still L1).

use openecraft_i18n::{tr_const, tr_fmt};
use crate::model::*;
use crate::netlist::{Net, Netlist, PinRef};
use std::collections::{HashMap, HashSet};
pub use crate::model::potentials::{ColorCode, ConnectionClass, PotentialDef, PotentialKind, Preset, WireDefaults};

/// Wire colour codes of IEC 60757 with a display colour.
pub const COLORS: [(&str, &str, [u8; 3]); 15] = [
    ("BK", tr_const!("black"), [20, 20, 20]),
    ("BN", tr_const!("brown"), [120, 70, 30]),
    ("RD", tr_const!("red"), [210, 30, 30]),
    ("OG", tr_const!("orange"), [240, 130, 0]),
    ("YE", tr_const!("yellow"), [235, 205, 0]),
    ("GN", tr_const!("green"), [30, 150, 50]),
    ("BU", tr_const!("blue"), [30, 90, 210]),
    ("VT", tr_const!("violet"), [130, 50, 170]),
    ("GY", tr_const!("grey"), [130, 130, 130]),
    ("WH", tr_const!("white"), [205, 205, 205]),
    ("PK", tr_const!("pink"), [240, 140, 180]),
    ("GD", tr_const!("gold"), [200, 160, 40]),
    ("TQ", tr_const!("turquoise"), [40, 190, 190]),
    ("SR", tr_const!("silver"), [170, 170, 185]),
    ("GNYE", tr_const!("green-yellow"), [120, 180, 20]),
];

/// Colour code without separators and in upper case: `gn/ye` → `GNYE`.
pub fn normalize_color(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_uppercase()
}

/// Display colour of a colour code of IEC 60757 ([`Palette::rgb`] with those of a project).
pub fn color_rgb(code: &str) -> Option<[u8; 3]> {
    Palette::IEC.rgb(code)
}

/// Display colours of a wire colour code of IEC 60757: one, or two for two-colour codes such
/// as `GNYE` or `WHBU` (base colour first); empty for unknown codes ([`Palette::parts`] with
/// those of a project).
pub fn color_parts(code: &str) -> Vec<[u8; 3]> {
    Palette::IEC.parts(code)
}

/// The wire colour codes of a project: those of IEC 60757 ([`COLORS`]) and its own
/// ([`WireDefaults::colors`], `LBU` light blue).
#[derive(Clone, Copy, Debug)]
pub struct Palette<'a> {
    own: &'a [ColorCode],
}

impl<'a> Palette<'a> {
    /// Only the codes of IEC 60757.
    pub const IEC: Palette<'static> = Palette { own: &[] };

    pub fn of(prj: &'a Project) -> Palette<'a> {
        Palette { own: &prj.wire_defaults.colors }
    }

    pub fn new(own: &'a [ColorCode]) -> Palette<'a> {
        Palette { own }
    }

    /// Display colour of a code with one colour (`GNYE` as one, green-yellow).
    pub fn rgb(&self, code: &str) -> Option<[u8; 3]> {
        let code = normalize_color(code);
        COLORS.iter().find(|c| c.0 == code).map(|c| c.2).or_else(|| self.own.iter().find(|c| !c.code.is_empty() && normalize_color(&c.code) == code).map(|c| c.rgb))
    }

    /// Display colours of a wire colour code: one, or two for two-colour codes such as `GNYE`,
    /// `WHBU` or `WHLBU` (base colour first); empty for unknown codes.
    pub fn parts(&self, code: &str) -> Vec<[u8; 3]> {
        let code = normalize_color(code);
        if let Some(c) = self.rgb(&code).filter(|_| code != "GNYE") {
            return vec![c];
        }
        let single = |part: &str| self.rgb(part).filter(|_| part != "GNYE");
        (1..code.len())
            .filter(|&i| code.is_char_boundary(i))
            .find_map(|i| Some(vec![single(&code[..i])?, single(&code[i..])?]))
            .unwrap_or_default()
    }

    /// A wire colour: a code of the palette or two of them (`WH/BU`).
    pub fn knows(&self, code: &str) -> bool {
        !self.parts(code).is_empty()
    }

    /// Code, name (translated for IEC 60757) and display colour of every code: those of
    /// IEC 60757 first.
    pub fn codes(&self) -> Vec<(String, String, [u8; 3])> {
        let iec = COLORS.iter().map(|(code, name, rgb)| (code.to_string(), openecraft_i18n::tr(name).to_string(), *rgb));
        iec.chain(self.own.iter().filter(|c| !c.code.is_empty()).map(|c| (normalize_color(&c.code), c.name.clone(), c.rgb))).collect()
    }

    /// The project's own codes.
    pub fn own(&self) -> &'a [ColorCode] {
        self.own
    }
}

/// The code of a new wire colour of the project, normalized (`lbu` → `LBU`): one to six
/// letters, none of IEC 60757.
pub fn own_color_code(code: &str) -> Result<String, String> {
    let n = normalize_color(code);
    if n.is_empty() || n.chars().count() > 6 || !n.chars().all(|c| c.is_alphabetic()) {
        return Err(tr_fmt!("Not a wire colour code: {} (one to six letters, e.g. LBU)", code.trim()));
    }
    if COLORS.iter().any(|c| c.0 == n) {
        return Err(tr_fmt!("{} is a colour code of IEC 60757", n));
    }
    Ok(n)
}

/// How many wire colours of the project (wires, connection definitions, potentials and the
/// default) need its own code `code`: unknown without it.
pub fn color_code_uses(prj: &Project, code: &str) -> usize {
    let code = normalize_color(code);
    let palette = Palette::of(prj);
    let others: Vec<ColorCode> = palette.own().iter().filter(|c| normalize_color(&c.code) != code).cloned().collect();
    let without = Palette::new(&others);
    let wires = prj.pages.iter().flat_map(|p| p.wires.iter().map(|w| &w.color).chain(p.conn_defs.iter().map(|c| &c.color)));
    let defs = prj.potentials.iter().map(|d| &d.color).chain(prj.connection_classes.iter().map(|c| &c.color)).chain([&prj.wire_defaults.color]);
    wires.chain(defs).filter(|c| !c.is_empty() && palette.knows(c) && !without.knows(c)).count()
}

/// Wire colour code per wire id, for drawing wires in their colour.
pub fn wire_colors(prj: &Project, nl: &Netlist, open: &Netlist) -> HashMap<u64, String> {
    let mut v = HashMap::new();
    let mut passed = HashMap::new();
    for net in open.nets.iter().filter(|n| !n.wires.is_empty()) {
        let all = crate::wirenum::wires_of(prj, net);
        let runs = if all.iter().any(|w| !w.color.is_empty() || !w.class.is_empty()) { runs(prj, net) } else { vec![net.clone()] };
        for run in &runs {
            let wires = crate::wirenum::wires_of(prj, run);
            let base = connection_props(prj, nl, run, &wires, &mut passed);
            for w in wires {
                let color = own_props(prj, w, base.clone()).color;
                if !color.is_empty() {
                    v.insert(w.id, color);
                }
            }
        }
    }
    v
}

/// Where a wire property comes from.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum Source {
    #[default]
    None,
    /// Set on a wire of the connection.
    Manual,
    /// From this connection class of a wire of the connection.
    Class(String),
    /// From the definition of this potential.
    Potential(String),
    /// From the project default.
    Default,
    /// From this cable: the colour of the core, the cross-section of the cable.
    Cable(String),
}

/// Colour and cross-section a connection is made with.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct WireProps {
    pub color: String,
    pub color_source: Source,
    pub cross_section: String,
    pub cross_section_source: Source,
    /// Potential of the connection (from the netlist with bridged terminals).
    pub potential: String,
    /// The potential is the one before the poles of a device that passes it on
    /// ([`potential_partner`]), not one of the connection itself.
    pub passed: bool,
}

impl WireProps {
    /// Hint for an empty field of the wire properties: `auto: BU (potential N)`.
    pub fn hint(value: &str, source: &Source) -> String {
        match source {
            Source::Potential(p) => tr_fmt!("auto: {} (potential {})", value, p),
            Source::Class(c) => tr_fmt!("auto: {} (connection class {})", value, c),
            Source::Default => tr_fmt!("auto: {} (project default)", value),
            Source::Cable(c) => tr_fmt!("auto: {} (cable {})", value, c),
            Source::Manual => tr_fmt!("{} (set on another wire of this connection)", value),
            Source::None => String::new(),
        }
    }
}

/// Name of the potential of a connection (`open` net) in the bridged netlist: its own,
/// else the one passed on to it through the poles of devices ([`passed_potential`]).
pub fn potential_of(prj: &Project, nl: &Netlist, net: &Net) -> String {
    potential_and_passed(prj, nl, net, &mut HashMap::new()).0
}

/// [`potential_of`] and whether the potential is passed on; `memo` keeps the passed
/// potential of each bridged net looked up.
fn potential_and_passed(prj: &Project, nl: &Netlist, net: &Net, memo: &mut HashMap<usize, Option<String>>) -> (String, bool) {
    let Some(i) = net.wires.iter().find_map(|(_, id)| nl.wire_net.get(id).copied()) else { return Default::default() };
    if nl.nets[i].named {
        return (nl.nets[i].name.clone(), false);
    }
    match memo.entry(i).or_insert_with(|| passed_potential(prj, nl, i)) {
        Some(name) => (name.clone(), true),
        None => Default::default(),
    }
}

/// The potential net `start` of the bridged netlist takes through the poles of devices
/// that pass it on ([`potential_partner`]), when it has none of its own: the nearest one
/// across poles, through other nets without a potential; none where two different
/// potentials are equally near. A protective conductor is never passed on: the N after
/// the pole of a residual current device fed from a PEN is no PEN.
pub fn passed_potential(prj: &Project, nl: &Netlist, start: usize) -> Option<String> {
    let mut seen = HashSet::from([start]);
    let mut level = vec![start];
    while !level.is_empty() {
        let mut next = Vec::new();
        for &n in &level {
            for p in &nl.nets[n].pins {
                // Gone when the symbol was deleted since the netlist was built.
                let Some(s) = prj.pages.get(p.page).and_then(|page| page.symbols.get(p.sym)) else { continue };
                let Some(other) = potential_partner(prj, s, p.pin) else { continue };
                if let Some(&m) = nl.pin_net.get(&(s.id, other)) {
                    if seen.insert(m) {
                        next.push(m);
                    }
                }
            }
        }
        let mut names: Vec<&str> = next.iter().map(|&m| &nl.nets[m]).filter(|n| n.named && !is_protective(prj, &n.name)).map(|n| n.name.as_str()).collect();
        names.sort_unstable();
        names.dedup();
        match names[..] {
            [] => {}
            [name] => return Some(name.to_string()),
            _ => return None,
        }
        level = next;
    }
    None
}

/// The connection point on the other side of the pole of `pin` that the potential continues
/// through: on a device whose function definition passes it on
/// ([`crate::functions::FunctionDef::passes_potential`]), the pair the current passes through
/// of a meter or generic function ([`crate::functions::declared_partner`]), the other end of the
/// primary of a current transformer, else the other side of a main pole by its designation
/// ([`pole_partner`]).
pub fn potential_partner(prj: &Project, s: &SymbolInst, pin: usize) -> Option<usize> {
    let pole = crate::functions::primary_partner(s, pin).or_else(|| pole_partner(s, pin));
    // Most connection points are no poles: the definition is looked up only for the others.
    if pole.is_none() && s.function_def.is_empty() {
        return None;
    }
    let d = crate::functions::of_symbol(prj, s).filter(|d| d.passes_potential())?;
    if crate::functions::passes_through(d.kind) {
        return crate::functions::declared_partner(prj, s, pin);
    }
    pole
}

/// The other side of a main pole by its designation: 1 ↔ 2, 3 ↔ 4 … (one digit: two digits
/// number auxiliary contacts, 13 ↔ 14), N ↔ N'.
fn pole_partner(s: &SymbolInst, pin: usize) -> Option<usize> {
    let d = s.pins.get(pin)?.trim();
    let other = match d.parse::<u32>() {
        Ok(n @ 1..=9) => (if n % 2 == 1 { n + 1 } else { n - 1 }).to_string(),
        Ok(_) => return None,
        Err(_) if d.is_empty() || d == "'" => return None,
        Err(_) => d.strip_suffix('\'').map_or_else(|| format!("{d}'"), String::from),
    };
    (0..s.pins.len()).find(|&j| j != pin && s.pins[j].trim() == other)
}

/// Colour and cross-section of a connection: set on one of its wires, else from the
/// connection class of one of its wires, else from the definition of its potential, else
/// the project default. A connection with cable
/// cores takes only what is set on its wires (the cables define the rest; a single
/// wire of it: [`props_of_wire`]); short circuits (`A / B`) take no potential.
pub fn props_of(prj: &Project, nl: &Netlist, net: &Net) -> WireProps {
    let wires = crate::wirenum::wires_of(prj, net);
    if wires.iter().any(|w| !w.cable.is_empty()) {
        let (potential, passed) = potential_and_passed(prj, nl, net, &mut HashMap::new());
        return WireProps { passed, ..manual_props(potential, wires.iter()) };
    }
    connection_props(prj, nl, net, &wires, &mut HashMap::new())
}

/// The values set on the first of `wires` that has one.
fn manual_props<'a>(potential: String, wires: impl Iterator<Item = &'a &'a Wire> + Clone) -> WireProps {
    let mut props = WireProps { potential, ..Default::default() };
    if let Some(w) = wires.clone().find(|w| !w.color.is_empty()) {
        props.color = w.color.clone();
        props.color_source = Source::Manual;
    }
    if let Some(w) = wires.clone().find(|w| !w.cross_section.is_empty()) {
        props.cross_section = w.cross_section.clone();
        props.cross_section_source = Source::Manual;
    }
    props
}

/// The values of the connection class of `w` where `props` has none yet.
fn class_props(prj: &Project, w: &Wire, props: &mut WireProps) {
    let Some(c) = prj.connection_class(&w.class) else { return };
    if props.color.is_empty() && !c.color.is_empty() {
        (props.color, props.color_source) = (c.color.clone(), Source::Class(c.name.clone()));
    }
    if props.cross_section.is_empty() && !c.cross_section.is_empty() {
        (props.cross_section, props.cross_section_source) = (c.cross_section.clone(), Source::Class(c.name.clone()));
    }
}

/// The wire type of a connection (run) of `wires`: set on one of them, else that of the
/// connection class of the first that has one, as colour and cross-section in
/// [`connection_props`].
pub fn wire_type_of<'a>(prj: &'a Project, wires: &[&'a Wire]) -> &'a str {
    if let Some(w) = wires.iter().copied().find(|w| !w.wire_type.is_empty()) {
        return &w.wire_type;
    }
    wires.iter().filter_map(|w| prj.connection_class(&w.class)).map(|c| c.wire_type.as_str()).find(|t| !t.is_empty()).unwrap_or("")
}

/// The values of a connection without its cable cores: those set on a wire that is
/// no core, else from the connection class of the first such wire that has one, else
/// from the potential, else the project default.
fn connection_props(prj: &Project, nl: &Netlist, net: &Net, wires: &[&Wire], passed: &mut HashMap<usize, Option<String>>) -> WireProps {
    let (potential, passed) = potential_and_passed(prj, nl, net, passed);
    let mut props = WireProps { passed, ..manual_props(potential.clone(), wires.iter().filter(|w| w.cable.is_empty())) };
    if let Some(w) = wires.iter().find(|w| w.cable.is_empty() && prj.connection_class(&w.class).is_some()) {
        class_props(prj, w, &mut props);
    }
    let def = prj.potential(&potential);
    if props.color.is_empty() {
        if let Some(d) = def.filter(|d| !d.color.is_empty()) {
            props.color = d.color.clone();
            props.color_source = Source::Potential(d.name.clone());
        } else if def.is_none() && !prj.wire_defaults.color.is_empty() && !is_pe_name(&potential) {
            props.color = prj.wire_defaults.color.clone();
            props.color_source = Source::Default;
        }
    }
    if props.cross_section.is_empty() {
        if let Some(d) = def.filter(|d| !d.cross_section.is_empty()) {
            props.cross_section = d.cross_section.clone();
            props.cross_section_source = Source::Potential(d.name.clone());
        } else if def.is_none() && !prj.wire_defaults.cross_section.is_empty() {
            props.cross_section = prj.wire_defaults.cross_section.clone();
            props.cross_section_source = Source::Default;
        }
    }
    props
}

/// The values of wire `w` of a connection with the values `props`: a cable core takes
/// what is set on it, else the colour its core designation names (`BN`, `GNYE`) and
/// the cross-section of its cable, else those of the connection. Other wires take
/// those of the connection.
fn core_props(prj: &Project, w: &Wire, mut props: WireProps) -> WireProps {
    if w.cable.is_empty() {
        return props;
    }
    let cable = prj.cable(&w.cable);
    if !w.color.is_empty() {
        props.color = w.color.clone();
        props.color_source = Source::Manual;
    } else if let Some(c) = cable.filter(|_| !color_parts(&w.core).is_empty()) {
        props.color = normalize_color(&w.core);
        props.color_source = Source::Cable(c.tag.clone());
    }
    if !w.cross_section.is_empty() {
        props.cross_section = w.cross_section.clone();
        props.cross_section_source = Source::Manual;
    } else if let Some(c) = cable.filter(|c| !c.cross_section.is_empty()) {
        props.cross_section = c.cross_section.clone();
        props.cross_section_source = Source::Cable(c.tag.clone());
    }
    props
}

/// The values of wire `w` of a connection (run) with the values `props`: a cable core
/// as [`core_props`], another wire what is set on it, else what is set on a wire of the
/// run, else those of its own connection class, else those of the connection. A value
/// set on the run comes before any class, as in [`connection_props`], so that the wire
/// and its connection show the same.
fn own_props(prj: &Project, w: &Wire, mut props: WireProps) -> WireProps {
    if !w.cable.is_empty() {
        return core_props(prj, w, props);
    }
    let mut class = WireProps::default();
    class_props(prj, w, &mut class);
    if !class.color.is_empty() && props.color_source != Source::Manual {
        (props.color, props.color_source) = (class.color, class.color_source);
    }
    if !class.cross_section.is_empty() && props.cross_section_source != Source::Manual {
        (props.cross_section, props.cross_section_source) = (class.cross_section, class.cross_section_source);
    }
    if !w.color.is_empty() {
        (props.color, props.color_source) = (w.color.clone(), Source::Manual);
    }
    if !w.cross_section.is_empty() {
        (props.cross_section, props.cross_section_source) = (w.cross_section.clone(), Source::Manual);
    }
    props
}

/// Wire properties of a single wire (by id): what is set on the wire itself, else what
/// is set on a wire of its run ([`runs`]), else its connection class, else the class of
/// a wire of its run, else from the potential or the project default; cable cores see
/// [`core_props`].
pub fn props_of_wire(prj: &Project, nl: &Netlist, open: &Netlist, wire: u64) -> WireProps {
    let Some(net) = open.net_of_wire(wire) else { return WireProps::default() };
    let all = crate::wirenum::wires_of(prj, net);
    let set = all.iter().any(|w| w.id != wire && sets_values(w));
    let run = set.then(|| runs(prj, net).into_iter().find(|r| r.wires.iter().any(|(_, id)| *id == wire))).flatten();
    let run = run.as_ref().unwrap_or(net);
    let wires = crate::wirenum::wires_of(prj, run);
    let props = connection_props(prj, nl, run, &wires, &mut HashMap::new());
    match wires.iter().find(|w| w.id == wire) {
        Some(w) => own_props(prj, w, props),
        None => props,
    }
}

/// Colour and cross-section of the connection between the connection points `ends` of
/// `net`: from the run ([`runs`]) at the first end that has one, so that a value set
/// on a wire elsewhere in the net (another branch of a potential, another page) is
/// not taken; else the net's ([`props_of`]). Nets with cable cores keep the net's.
pub fn props_at(prj: &Project, nl: &Netlist, net: &Net, ends: &[PinRef]) -> WireProps {
    let wires = crate::wirenum::wires_of(prj, net);
    if !wires.iter().any(|w| sets_values(w)) || wires.iter().any(|w| !w.cable.is_empty()) {
        return props_of(prj, nl, net);
    }
    let runs = runs(prj, net);
    let at = |p: &PinRef| {
        let q = p.world(prj)?;
        runs.iter().find(|r| r.wires.iter().any(|&(pi, id)| pi == p.page && wires.iter().any(|w| w.id == id && (w.a.same(q) || w.b.same(q) || w.contact_inside(q)))))
    };
    match ends.iter().find_map(at) {
        Some(run) => props_of(prj, nl, run),
        None => props_of(prj, nl, net),
    }
}

/// The wire gives its run values: a colour, a cross-section or a connection class. A
/// connection with such a wire is split into its runs ([`runs`]).
pub fn sets_values(w: &Wire) -> bool {
    !w.color.is_empty() || !w.cross_section.is_empty() || !w.class.is_empty()
}

/// The wires of a connection (`open` net) split into runs, the wires a colour or a
/// cross-section set on one of them applies to: wires on one page that meet at an end,
/// at an end on another wire or at a crossing or bridge, and wires continued through
/// interruption points. Potentials of the same name elsewhere (another branch, another
/// page) join the net but not the runs.
pub fn runs(prj: &Project, net: &Net) -> Vec<Net> {
    let wires: Vec<(usize, &Wire)> =
        net.wires.iter().filter_map(|&(pi, id)| prj.pages[pi].wires.iter().find(|w| w.id == id).map(|w| (pi, w))).collect();
    let mut parent: Vec<usize> = (0..wires.len()).collect();
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let join = |parent: &mut Vec<usize>, of: &[usize]| {
        for w in of.windows(2) {
            let (a, b) = (root(parent, w[0]), root(parent, w[1]));
            parent[a] = b;
        }
    };
    let touches = |w: &Wire, q| w.a.same(q) || w.b.same(q) || w.contact_inside(q);
    let mut points: Vec<(usize, _)> = wires.iter().flat_map(|(pi, w)| [(*pi, w.a), (*pi, w.b)]).collect();
    for pi in wires.iter().map(|w| w.0).collect::<HashSet<_>>() {
        points.extend(prj.pages[pi].junctions.iter().filter(|j| j.connects()).map(|j| (pi, j.pos)));
    }
    let mut seen = HashSet::new();
    for (pi, q) in points {
        if seen.insert((pi, q.key())) {
            let at: Vec<usize> = (0..wires.len()).filter(|&i| wires[i].0 == pi && touches(wires[i].1, q)).collect();
            join(&mut parent, &at);
        }
    }
    let interruptions: Vec<(usize, _)> = net
        .pins
        .iter()
        .filter_map(|p| {
            let s = prj.pages.get(p.page)?.symbols.get(p.sym)?;
            prj.symbol(&s.sym).filter(|d| s.func(d).is_interruption())?;
            Some((p.page, p.world(prj)?))
        })
        .collect();
    let continued: Vec<usize> = (0..wires.len()).filter(|&i| interruptions.iter().any(|&(pi, q)| pi == wires[i].0 && touches(wires[i].1, q))).collect();
    join(&mut parent, &continued);
    let mut groups: Vec<(usize, Net)> = Vec::new();
    for (i, &(pi, w)) in wires.iter().enumerate() {
        let r = root(&mut parent, i);
        let g = match groups.iter().position(|g| g.0 == r) {
            Some(g) => g,
            None => {
                groups.push((r, Net { name: net.name.clone(), named: net.named, fluid: net.fluid, mixed: net.mixed, ..Default::default() }));
                groups.len() - 1
            }
        };
        groups[g].1.wires.push((pi, w.id));
    }
    if groups.is_empty() {
        return vec![net.clone()];
    }
    groups.into_iter().map(|g| g.1).collect()
}

fn is_pe_name(name: &str) -> bool {
    matches!(name, "PE" | "PEN")
}

/// Kind of the potential of a net: as defined, otherwise from its name (L1, N, PE …).
pub fn net_kind(prj: &Project, name: &str) -> PotentialKind {
    if let Some(d) = prj.potential(name) {
        return d.kind;
    }
    match name {
        "L" | "L1" | "L2" | "L3" | "L1'" | "L2'" | "L3'" => PotentialKind::L,
        "N" | "N'" => PotentialKind::N,
        "PE" | "PEN" => PotentialKind::Pe,
        _ => PotentialKind::Other,
    }
}

/// The potential is a protective conductor: defined as PE, or named PE / PEN.
pub fn is_protective(prj: &Project, name: &str) -> bool {
    match prj.potential(name) {
        Some(d) => d.kind == PotentialKind::Pe,
        None => is_pe_name(name),
    }
}
