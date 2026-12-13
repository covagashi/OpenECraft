//! The built-in report tables (device list, BOM, terminal diagram, ...) as registry
//! entries. The derived data they read is [`openecraft_core::analysis::Analysis`], the project
//! checks are in [`crate::checks`].

use openecraft_core::production::SheetExt;
use openecraft_core::manufacturing::bars::CopperBarExt;
use openecraft_i18n::{tr, tr_const, tr_fmt};
use openecraft_core::ext::{ReadsFn, Report};
use openecraft_core::report_queries::{Area, Reader};
use openecraft_core::index::Index;
use openecraft_core::panel::{self, OpenWire, RoutedWire};
use openecraft_core::model::*;
use openecraft_core::netlist::{pin_designation, Connection, Net, Netlist, PinRef};
use openecraft_core::params::Text;
use openecraft_core::symbols::Func;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

pub(crate) use fluid_reports::tubing_cells;
use crate::report_def::text_value;
use openecraft_core::format_lang::Value;

mod diagrams;
mod electrical_reports;
mod fluid_reports;
mod structure_overview;
mod totals;

pub use openecraft_core::analysis::Analysis;
pub use openecraft_core::issue::{Issue, Severity};
pub use openecraft_core::table::Table;

/// The table of a built-in report.
pub fn table(prj: &Project, an: &Analysis, kind: ReportKind) -> Table {
    let (idx, netlist, open, conns) = (&an.index, &an.netlist, &an.open, &an.connections);
    match kind {
        ReportKind::TableOfContents => toc(prj),
        ReportKind::DeviceList => device_list(prj, idx, &openecraft_core::tables::ViewUnits::new()),
        ReportKind::BillOfMaterials => bom(prj, idx, &an.wiring, conns),
        ReportKind::TerminalDiagram => terminal_diagram(prj, netlist, open, conns),
        ReportKind::TerminalLineup => diagrams::terminal_lineup(prj),
        ReportKind::TerminalStripOverview => diagrams::strip_overview(prj, netlist, open),
        ReportKind::TerminalConnections => diagrams::terminal_connections(prj, conns),
        ReportKind::PlugDiagram => plug_diagram(prj, netlist, open),
        ReportKind::PinConnections => diagrams::pin_connections(prj, conns),
        ReportKind::ConnectionList => connection_list(prj, conns),
        ReportKind::DeviceConnections => diagrams::device_connections(prj, idx, conns),
        ReportKind::PlcAssignment => plc_list(prj, netlist),
        ReportKind::RevisionOverview => revision_overview(prj),
        ReportKind::PotentialList => potential_list(prj, netlist),
        ReportKind::PanelWiring => panel_wiring(prj, &an.wiring, &an.open_wires),
        ReportKind::CableOverview => cable_overview(prj, conns),
        ReportKind::CableDiagram => cable_diagram(prj, conns),
        ReportKind::CableConnections => diagrams::cable_connections_report(prj, conns),
        ReportKind::CableSizing => cable_sizing(prj, conns),
        ReportKind::HarnessData => harness_data(prj, an),
        ReportKind::DuctFill => duct_fill_report(prj, &an.duct_fill),
        ReportKind::PanelLegend => diagrams::panel_legend(prj, idx),
        ReportKind::DrillingPattern => drilling_pattern(prj),
        ReportKind::Climate => climate_report(prj),
        ReportKind::TemperatureRise => openecraft_core::climate::rise::table(prj),
        ReportKind::Marking => marking_report(&openecraft_core::marking::markers(prj, idx, conns)),
        ReportKind::HoseList => hose_list(prj, open),
        ReportKind::PctLoops => pct_loops(prj, idx),
        ReportKind::FluidNetlist => fluid_reports::netlist(prj, open),
        ReportKind::HoseConfiguration => fluid_reports::configuration(prj, open),
        ReportKind::TubingList => fluid_reports::tubing(prj, open),
        ReportKind::FluidDeviceGroups => fluid_reports::groups(prj, idx),
        ReportKind::ElectroFluid => fluid_reports::electro_fluid(prj, idx),
        ReportKind::RoutingList => routing_list(prj, &an.routing),
        ReportKind::BundleList => bundle_list(&an.routing),
        ReportKind::ShortCircuit => electrical_reports::short_circuit(prj, netlist, conns),
        ReportKind::Selectivity => electrical_reports::selectivity(prj, netlist, conns),
        ReportKind::LoadCalculation => electrical_reports::load_calculation(prj, netlist),
        ReportKind::PowerSupplyBudget => electrical_reports::power_supply_budget(prj, netlist),
        ReportKind::SafetyFunctions => electrical_reports::safety_functions(prj),
        ReportKind::Verification => electrical_reports::verification(prj, conns),
        ReportKind::Inspection => openecraft_core::inspection::circuit_table(&openecraft_core::inspection::circuits(prj, netlist, conns)),
        ReportKind::InspectionSummary => openecraft_core::inspection::summary_table(&openecraft_core::inspection::Report::of(prj, netlist, conns)),
        ReportKind::InspectionSources => openecraft_core::inspection::source_table(&openecraft_core::inspection::sources(prj)),
        ReportKind::FieldRouting => field_routing(prj, &an.field),
        ReportKind::Bonding => bonding_list(prj),
        ReportKind::RackElevation => rack_elevation(prj),
        ReportKind::PvStrings => pv_strings(prj),
        ReportKind::InstallationCircuits => installation_circuits(prj, an),
        ReportKind::Lighting => openecraft_core::lighting::report::table(prj),
        ReportKind::StructureOverview => structure_overview::structure_overview(prj),
        ReportKind::CableTotals => totals::cable_totals(prj),
        ReportKind::DuctsRailsTotals => totals::ducts_rails_totals(prj),
        ReportKind::BoardOverview => electrical_reports::board_overview(prj, an),
        ReportKind::CopperBars => copper_bars(prj),
        ReportKind::AssemblyRatings => openecraft_core::assembly::plate(prj, netlist, conns),
    }
}

/// The device list with the quantities of the defined properties in the units of
/// `units` (property key → unit symbol; the display unit of a definition by default).
pub fn device_list_in(prj: &Project, an: &Analysis, units: &openecraft_core::tables::ViewUnits) -> Table {
    device_list(prj, &an.index, units)
}

/// The built-in reports as registry entries, in the order of the Reports menu.
pub fn builtin() -> Vec<Report> {
    ReportKind::ALL
        .into_iter()
        .map(|k| {
            let (areas, reads) = reads(k).unzip();
            Report {
                name: k.name().into(),
                title: Text::Borrowed(k.title_key()),
                keywords: keywords(k).iter().map(|w| (*w).to_string()).collect(),
                run: Arc::new(move |prj, an| Ok(table(prj, an, k))),
                reads,
                areas: areas.unwrap_or_default(),
                stamp: None,
                key: None,
            }
        })
        .collect()
}

/// The built-in reports that declare what they read, with the areas their function takes from the
/// [`openecraft_core::report_queries::Reader`]; the others are wrapped (see
/// `openecraft/src/conventions/reads_everything.txt`). A function gets a [`Reader::view`] of its areas, so a
/// field it did not declare is empty and a test on the examples shows it.
fn reads(k: ReportKind) -> Option<(Vec<Area>, Arc<ReadsFn>)> {
    use Area::{Connections, Index, Info, Layout, Netlist, Open, Pages, Parts, Rest};
    let layout_and_parts = |f: fn(&Project) -> Table| -> Option<(Vec<Area>, Arc<ReadsFn>)> { Some((vec![Layout, Parts], Arc::new(move |rd: &Reader| Ok(f(&rd.view(&[Layout, Parts])))))) };
    let project: [Area; 2] = [Pages, Rest];
    match k {
        ReportKind::RackElevation => layout_and_parts(rack_elevation),
        ReportKind::PvStrings => layout_and_parts(pv_strings),
        ReportKind::Lighting => layout_and_parts(openecraft_core::lighting::report::table),
        ReportKind::TerminalDiagram => Some((vec![Pages, Rest, Netlist, Open, Connections], Arc::new(move |rd: &Reader| Ok(terminal_diagram(&rd.view(&project), rd.netlist(), rd.open(), rd.connections()))))),
        ReportKind::TerminalStripOverview => Some((vec![Pages, Rest, Netlist, Open], Arc::new(move |rd: &Reader| Ok(diagrams::strip_overview(&rd.view(&project), rd.netlist(), rd.open()))))),
        ReportKind::DeviceConnections => Some((vec![Pages, Rest, Index, Connections], Arc::new(move |rd: &Reader| Ok(diagrams::device_connections(&rd.view(&project), rd.index(), rd.connections()))))),
        ReportKind::CopperBars => layout_and_parts(copper_bars),
        ReportKind::ElectroFluid => Some((vec![Pages, Rest, Index], Arc::new(move |rd: &Reader| Ok(fluid_reports::electro_fluid(&rd.view(&project), rd.index()))))),
        ReportKind::PotentialList => Some((vec![Pages, Rest, Netlist], Arc::new(move |rd: &Reader| Ok(potential_list(&rd.view(&project), rd.netlist()))))),
        ReportKind::TerminalLineup => Some((vec![Pages, Rest], Arc::new(move |rd: &Reader| Ok(diagrams::terminal_lineup(&rd.view(&project)))))),
        // The property columns read the project information when a format shows it (`project.name`).
        ReportKind::DeviceList => Some((vec![Pages, Rest, Info, Index], Arc::new(move |rd: &Reader| Ok(device_list(&rd.view(&[Pages, Rest, Info]), rd.index(), &openecraft_core::tables::ViewUnits::new()))))),
        ReportKind::StructureOverview => Some((vec![Pages, Rest], Arc::new(move |rd: &Reader| Ok(structure_overview::structure_overview(&rd.view(&project)))))),
        _ => None,
    }
}

/// The search terms of a built-in report besides its title: the standards it follows
/// (with their national editions) and other names of it.
pub fn keywords(k: ReportKind) -> &'static [&'static str] {
    use ReportKind as K;
    match k {
        K::Inspection | K::InspectionSummary | K::InspectionSources => &[
            "DIN VDE 0100-600",
            "IEC 60364-6",
            "HD 60364-6",
            "ÖVE E 8101",
            "BS 7671",
            "Initial verification",
            "Erstprüfung",
            "Prüfprotokoll",
            "Messprotokoll",
        ],
        K::ShortCircuit => &["IEC 60909-0", "DIN EN 60909-0", "VDE 0102", "IEC 60364-4-41", "DIN VDE 0100-410"],
        K::BoardOverview => &["Fuse overview", "Circuit list", "Breaker schedule", "Panel schedule", "Sicherungsübersicht", "Stromkreisverteiler", "Sicherungsplan"],
        K::Selectivity => &["Discrimination", "IEC 60364-4-43", "DIN VDE 0100-430"],
        K::CableSizing => &["Voltage drop", "IEC 60204-1", "IEC 60364-5-52", "DIN VDE 0100-520", "DIN VDE 0298-4"],
        K::LoadCalculation => &["Diversity factor", "IEC 61439-1", "DIN EN 61439-1"],
        K::TemperatureRise => &["IEC 61439-1", "DIN EN 61439-1", "IEC/TR 60890", "DIN IEC/TR 60890", "VDE 0660-507", "Heat dissipation", "Erwärmungsnachweis", "Verlustleistung"],
        K::SafetyFunctions => &["ISO 13849-1", "DIN EN ISO 13849-1", "Performance level", "SIL"],
        K::Verification => &["IEC 60204-1", "IEC 61439-1", "UL 508A", "NFPA 79", "ISO 13849-1"],
        K::BillOfMaterials => &["BOM", "Parts list"],
        K::DrillingPattern => &["Drilling plan", "Hole pattern", "Bohrbild", "NC"],
        K::StructureOverview => &["IEC 81346", "IEC 61355", "Legend", "Strukturkennzeichenübersicht"],
        K::CableTotals => &["Cable drums", "Kabeltrommel"],
        K::DuctsRailsTotals => &["Wiring duct", "Mounting rail", "Cut list", "Kabelkanal", "Tragschiene"],
        K::AssemblyRatings => &["IEC 61439-1", "IEC 61439-2", "DIN EN 61439", "Rating plate", "Typenschild", "InA", "Icw", "Icc", "Rated diversity factor"],
        K::CopperBars => &["Busbar", "Flat pattern", "Copper unfolding", "Kupferschiene", "Abwicklung"],
        K::Lighting => &["Illuminance", "Lux", "Uniformity", "Luminaires", "EN 12464-1", "DIN EN 12464-1", "Beleuchtungsstärke", "Lichtberechnung", "Leuchten"],
        _ => &[],
    }
}

/// The copper bars: profile, count, developed length, the number of bends, holes and
/// slots, and the problems of each; its graphical form draws each bar from its geometry
/// (the bar and the rules it is developed by, the last column).
fn copper_bars(prj: &Project) -> Table {
    use openecraft_core::manufacturing::num;
    let mut t = Table::with_widths(&[
        (tr_const!("Copper bar"), 1.0),
        (tr_const!("Enclosure"), 0.7),
        (tr_const!("Profile (mm)"), 0.7),
        (tr_const!("Count"), 0.4),
        (tr_const!("Developed length (mm)"), 0.8),
        (tr_const!("Bends"), 0.4),
        (tr_const!("Holes"), 0.4),
        (tr_const!("Slotted holes"), 0.5),
        (tr_const!("Problems"), 2.6),
        (tr_const!("Geometry"), 1.0),
    ]);
    let mf = &prj.layout.manufacturing;
    for b in &mf.bars {
        let f = b.flat(&mf.bar_rules);
        let slots = f.holes.iter().filter(|h| h.slot > h.diameter).count();
        let row = vec![
            b.name.clone(),
            b.enclosure.clone(),
            format!("{} x {}", num(b.width), num(b.thickness)),
            b.count.max(1).to_string(),
            num(f.length),
            f.bends.len().to_string(),
            (f.holes.len() - slots).to_string(),
            slots.to_string(),
            f.problems.join("; "),
            openecraft_core::manufacturing::bars::geometry_text(b, &mf.bar_rules),
        ];
        t.push(row, None);
    }
    t
}

/// Every hole and cutout of the faces of the enclosures: its kind (the letter of the
/// drilling pattern page), its dimensions from the bottom left corner of the face (as
/// the NC data), size, thread and how it is made, and the item it is for; each kind
/// closed by its count.
fn drilling_pattern(prj: &Project) -> Table {
    let mut t = Table::with_widths(&[
        (tr_const!("Enclosure"), 0.7),
        (tr_const!("Face"), 0.9),
        (tr_const!("Kind"), 0.4),
        (tr_const!("X (mm)"), 0.6),
        (tr_const!("Y (mm)"), 0.6),
        (tr_const!("Size"), 0.8),
        (tr_const!("Thread"), 0.5),
        (tr_const!("Operation"), 1.3),
        (tr_const!("Item"), 0.9),
    ]);
    for e in &prj.layout.enclosures {
        // Jumps go to the drilling pattern page of the enclosure, else to its layout.
        let page = prj.pages.iter().position(|pg| pg.kind == PageKind::Drilling(e.id)).or_else(|| prj.pages.iter().position(|pg| pg.kind == PageKind::Mounting(e.id)));
        for f in openecraft_core::production::drilling(e, &prj.parts) {
            let face = panel::Sheet { face: f.face, leaf: f.leaf }.front_title(e);
            for (k, kind) in f.kinds.iter().enumerate() {
                for x in f.features.iter().filter(|x| x.kind == k) {
                    let item = e.item(x.item).map(|i| if i.tag.is_empty() { i.kind.title().to_string() } else { i.tag.clone() }).or_else(|| panel::plane(e, x.item).map(|pl| pl.name.clone())).unwrap_or_default();
                    let row = vec![e.name.clone(), face.clone(), kind.label.clone(), openecraft_core::production::dim(x.x), openecraft_core::production::dim(x.y), kind.size(), kind.thread(), kind.operation().to_string(), item];
                    t.push(row, page.map(|pg| (pg, x.item)));
                }
                let total = vec![e.name.clone(), face.clone(), kind.label.clone(), String::new(), String::new(), kind.size(), kind.thread(), tr_fmt!("{} in all", kind.count), String::new()];
                t.push(total, None);
            }
        }
    }
    t
}

fn hose_list(prj: &Project, open: &Netlist) -> Table {
    let mut t = Table::with_widths(&[
        (tr_const!("Hose no."), 0.7),
        (tr_const!("From"), 1.4),
        (tr_const!("To"), 1.4),
        (tr_const!("Medium"), 1.1),
        (tr_const!("Nominal size"), 0.8),
        (tr_const!("Colour"), 0.6),
        (tr_const!("Length (m)"), 0.7),
        (tr_const!("Page"), 0.6),
    ]);
    let mut total = 0.0;
    for h in openecraft_core::fluid::hoses(prj, open) {
        let length = h.effective_length();
        total += length;
        let cells = hose_cells(prj, &h).map(|(k, v)| if k == "length" { openecraft_core::fluid::length_text(length) } else { v.text() });
        t.push(cells.into(), Some((h.a.page, prj.pages[h.a.page].symbols[h.a.sym].id)));
    }
    if total > 0.0 {
        let mut last = vec![String::new(); 8];
        last[5] = tr("Total").into();
        last[6] = format!("{total:.2}");
        t.push(last, None);
    }
    t
}

/// The cells of a hose in the hose list, each with its property name in a report definition;
/// `length` is a number in metres, empty when it is not set.
pub(crate) fn hose_cells(prj: &Project, h: &openecraft_core::fluid::Hose) -> [(&'static str, Value); 8] {
    let length = h.effective_length();
    let s = &prj.pages[h.a.page].symbols[h.a.sym];
    [
        ("number", text_value(&h.number)),
        ("from", text_value(&h.from)),
        ("to", text_value(&h.to)),
        ("medium", text_value(h.medium.title())),
        ("size", text_value(&h.size)),
        ("color", text_value(&h.color)),
        ("length", if length > 0.0 { Value::Num(f64::from(length)) } else { Value::Empty }),
        ("page", text_value(&loc_str(prj, h.a.page, s.pos))),
    ]
}

/// Routing list: every routed wire, cable and tube with its ends, class, enclosures,
/// lengths and how it is routed (cut lengths for production).
fn routing_list(prj: &Project, r: &openecraft_core::routing3d::Routing) -> Table {
    let mut t = Table::with_widths(&[
        (tr_const!("Kind"), 0.5),
        (tr_const!("Designation"), 1.2),
        (tr_const!("From"), 1.0),
        (tr_const!("To"), 1.0),
        (tr_const!("Class"), 0.6),
        (tr_const!("Enclosures"), 0.9),
        (tr_const!("Length (mm)"), 0.7),
        (tr_const!("Cut length (mm)"), 0.7),
        (tr_const!("Free air (mm)"), 0.6),
        (tr_const!("Bundles"), 0.5),
        (tr_const!("Status"), 1.2),
    ]);
    for (i, it) in r.items.iter().enumerate() {
        let names: Vec<&str> = it.enclosures.iter().filter_map(|&k| prj.layout.enclosures.get(k)).map(|e| e.name.as_str()).collect();
        let routed = it.routed();
        let mm = |v: f32| if routed { format!("{v:.0}") } else { "–".into() };
        t.push(
            vec![
                it.kind.title().into(),
                it.label.clone(),
                it.ends[0].tag.clone(),
                it.ends[1].tag.clone(),
                it.class.title().into(),
                names.join(" / "),
                mm(it.length),
                mm(it.cut),
                mm(it.free),
                r.bundles_of(i).len().to_string(),
                it.status_text(),
            ],
            None,
        );
    }
    t
}

/// Field cables: ends, route through the network, lengths and status.
fn field_routing(prj: &Project, plan: &openecraft_core::field::Plan) -> Table {
    let f = &prj.field;
    let mut t = Table::with_widths(&[
        (tr_const!("Cable"), 0.8),
        (tr_const!("From"), 1.0),
        (tr_const!("To"), 1.0),
        (tr_const!("Class"), 0.6),
        (tr_const!("Route"), 2.6),
        (tr_const!("Network (m)"), 0.7),
        (tr_const!("Length (m)"), 0.7),
        (tr_const!("Cut length (m)"), 0.7),
        (tr_const!("Status"), 1.4),
    ]);
    for c in &plan.cables {
        let route: Vec<String> = c.segments.iter().map(|&s| f.segment_name(s)).collect();
        let m = |v: f32| if c.routed() { format!("{v:.1}") } else { "–".into() };
        t.push(
            vec![c.cable.clone(), c.ends[0].clone(), c.ends[1].clone(), c.class.title().into(), route.join(" › "), m(c.network), m(c.length), m(c.cut), c.status_text()],
            None,
        );
    }
    t
}

/// The 19-inch racks from the top unit down: what each part takes, then the free units.
fn rack_elevation(prj: &Project) -> Table {
    let mut t = Table::with_widths(&[
        (tr_const!("Rack"), 0.7),
        (tr_const!("Units"), 0.6),
        (tr_const!("Device"), 0.8),
        (tr_const!("Part"), 1.1),
        (tr_const!("Description"), 2.2),
        (tr_const!("Depth (mm)"), 0.6),
    ]);
    for e in prj.layout.enclosures.iter().filter(|e| panel::is_rack(e)) {
        // The front of the rack, then what is mounted from its rear (if anything).
        for face in panel::RACK_FACES {
            let taken = panel::rack::occupied_on(e, face);
            let rear = face == panel::Face::Rear;
            if rear && taken.is_empty() {
                continue;
            }
            for &(first, n, id) in &taken {
                let Some(it) = e.item(id) else { continue };
                let units = if n > 1 { format!("{} – {}", first + n - 1, first) } else { first.to_string() };
                let units = if rear { tr_fmt!("{} (rear)", units) } else { units };
                let desc = panel::part_by_number(prj, &it.part).map(|p| p.description.clone()).unwrap_or_default();
                t.push(vec![e.name.clone(), units, it.tag.clone(), it.part.clone(), desc, format!("{:.0}", it.d)], None);
            }
            let used: u32 = taken.iter().map(|o| o.1).sum();
            let total = panel::rack_units(e);
            let free = if rear { tr("free on the rear") } else { tr("free") };
            t.push(vec![e.name.clone(), format!("{} / {} U", total.saturating_sub(used), total), String::new(), String::new(), free.to_string(), String::new()], None);
        }
    }
    t
}

/// The strings of the PV arrays with their modules, inverter and tracker, their voltages
/// (highest: open circuit at the lowest temperature; lowest and mean: at maximum power at
/// the highest and the mean temperature), currents and power, then the total power and
/// the design temperatures.
/// The final circuits of the installation (from the schematic): protective device, its
/// cables, the rooms of their devices, length (routed in 3D, else estimated), current
/// and voltage drop.
fn installation_circuits(prj: &Project, an: &Analysis) -> Table {
    let mut t = Table::with_widths(&[
        (tr_const!("Circuit"), 1.0),
        (tr_const!("Protective device"), 0.7),
        (tr_const!("Rated current (A)"), 0.6),
        (tr_const!("Cable"), 1.1),
        (tr_const!("Rooms"), 1.2),
        (tr_const!("Devices"), 0.4),
        (tr_const!("Length (m)"), 0.5),
        (tr_const!("Current (A)"), 0.5),
        (tr_const!("Voltage drop (%)"), 0.6),
        (tr_const!("From the supply (%)"), 0.6),
    ]);
    let mut total = 0.0;
    let list = openecraft_core::installation::circuits(prj, &an.netlist, &an.connections, Some(&|k: &str| an.routing.routed_length(k)));
    let supply = openecraft_core::installation::Supply::of(prj, &an.netlist, &an.connections);
    for c in &list {
        let r = openecraft_core::installation::run(prj, &supply, c);
        let mut rooms: Vec<&str> = c.devices.iter().filter_map(|d| d.placed).map(|(ri, _)| prj.layout.enclosures[ri].name.as_str()).collect();
        rooms.sort();
        rooms.dedup();
        let mut cables: Vec<String> = c.legs.iter().filter(|l| !l.cable.is_empty()).map(|l| format!("{} {}", l.cable, l.cable_type).trim().to_string()).collect();
        cables.dedup();
        total += r.length;
        let length = if r.routed { format!("{:.1}", r.length) } else { format!("~{:.1}", r.length) };
        t.push(
            vec![
                c.text.clone(),
                c.breaker.clone(),
                r.rated.map_or_else(String::new, |v| format!("{v:.0}")),
                cables.join(", "),
                rooms.join(", "),
                format!("{}/{}", c.placed(), c.devices.len()),
                length,
                r.current.map_or_else(String::new, |v| format!("{v:.1}")),
                r.drop.map_or_else(String::new, |d| format!("{:.2}", d.1)),
                r.total().map_or_else(String::new, |v| format!("{v:.2}")),
            ],
            None,
        );
    }
    if total > 0.0 {
        let mut last = vec![String::new(); 10];
        last[5] = tr("Total").into();
        last[6] = format!("{total:.1}");
        t.push(last, None);
    }
    t
}

fn pv_strings(prj: &Project) -> Table {
    use openecraft_core::panel::solar::strings;
    let mut t = Table::with_widths(&[
        (tr_const!("Building"), 0.6),
        (tr_const!("PV array"), 0.6),
        (tr_const!("String"), 0.5),
        (tr_const!("Modules"), 0.6),
        (tr_const!("Module"), 1.3),
        (tr_const!("Inverter"), 0.8),
        (tr_const!("MPPT"), 0.4),
        (tr_const!("U max (V)"), 0.6),
        (tr_const!("U mean (V)"), 0.6),
        (tr_const!("U min (V)"), 0.6),
        (tr_const!("I mpp (A)"), 0.6),
        (tr_const!("I sc max (A)"), 0.6),
        (tr_const!("Power (kWp)"), 0.6),
    ]);
    let mut total = 0.0;
    for row in strings::all_strings(prj) {
        let s = row.string;
        let nums = row.values.map_or_else(
            || vec![String::new(); 6],
            |v| {
                total += v.power;
                vec![format!("{:.0}", v.voc_max), format!("{:.0}", v.vmp_mean), format!("{:.0}", v.vmp_min), format!("{:.1}", v.imp), format!("{:.1}", v.isc_max), format!("{:.2}", v.power / 1000.0)]
            },
        );
        let mut cells = vec![openecraft_core::panel::solar::place_name(&prj.layout, row.support), row.array.name.clone(), s.name.clone(), format!("{} × {}", s.series, s.parallel), row.array.module.clone(), s.inverter.clone(), s.mppt.to_string()];
        cells.extend(nums);
        t.push(cells, None);
    }
    let d = &prj.layout.pv_design;
    let mut sum = vec![String::new(); 13];
    sum[0] = tr("Total").to_string();
    sum[12] = format!("{:.2}", total / 1000.0);
    t.push(sum, None);
    let mut temps = vec![String::new(); 13];
    temps[0] = tr_fmt!("Cell temperatures: {} °C (U max), {} °C (U mean), {} °C (U min)", format!("{:.0}", d.t_min), format!("{:.0}", d.t_mean), format!("{:.0}", d.t_max));
    t.push(temps, None);
    t
}

/// Bonding conductors, then the bonding points with their connection to the main
/// earthing terminal.
fn bonding_list(prj: &Project) -> Table {
    let mut t = Table::with_widths(&[(tr_const!("From"), 1.2), (tr_const!("To"), 1.2), (tr_const!("Kind"), 1.2), (tr_const!("Cross-section"), 0.7), (tr_const!("Length (m)"), 0.6), (tr_const!("Part"), 1.0)]);
    for b in &prj.field.bonds {
        t.push(vec![b.a.clone(), b.b.clone(), b.kind.title().into(), b.cross_section.clone(), format!("{:.1}", b.length), b.part.clone()], None);
    }
    for p in openecraft_core::field::bonding::points(prj) {
        let state = if p.bonded { tr("bonded") } else { tr("not bonded") };
        t.push(vec![p.name, String::new(), p.kind.title().into(), String::new(), String::new(), state.into()], None);
    }
    t
}

/// Bundles: stretches shared by several wires, cables and tubes, with their
/// diameter, the branches at their ends and the cable ties that hold those which run
/// freely.
fn bundle_list(r: &openecraft_core::routing3d::Routing) -> Table {
    let mut t = Table::with_widths(&[(tr_const!("Bundle"), 0.5), (tr_const!("Items"), 0.5), (tr_const!("Diameter (mm)"), 0.7), (tr_const!("Length (mm)"), 0.7), (tr_const!("Classes"), 1.0), (tr_const!("Branches"), 0.6), (tr_const!("Cable ties"), 0.6), (tr_const!("Contents"), 3.0)]);
    for (bi, b) in r.bundles.iter().enumerate() {
        let classes: Vec<&str> = b.classes.iter().map(|c| c.title()).collect();
        let branches = r.branches.iter().filter(|x| x.bundles.contains(&bi)).count();
        let labels: Vec<&str> = b.items.iter().map(|&i| r.items[i].label.as_str()).collect();
        t.push(
            vec![
                format!("B{}", bi + 1),
                b.items.len().to_string(),
                format!("{:.1}", b.diameter),
                format!("{:.0}", b.length),
                classes.join(", "),
                branches.to_string(),
                b.ties.len().to_string(),
                labels.join(", "),
            ],
            None,
        );
    }
    t
}

fn pct_loops(prj: &Project, idx: &Index) -> Table {
    let mut t = Table::with_widths(&[
        (tr_const!("PCT loop"), 0.6),
        (tr_const!("Description"), 1.6),
        (tr_const!("Functions"), 0.9),
        (tr_const!("Measured variable"), 0.9),
        (tr_const!("Range"), 0.9),
        (tr_const!("Devices"), 1.3),
        (tr_const!("Status"), 0.9),
    ]);
    for l in openecraft_core::process::loops(prj, idx) {
        t.push(pct_loop_cells(&l).map(|(_, v)| v.text()).into(), l.target);
    }
    t
}

/// The cells of a PCT loop in the PCT loop list, each with its property name in a report
/// definition.
pub(crate) fn pct_loop_cells(l: &openecraft_core::process::LoopInfo) -> [(&'static str, Value); 7] {
    let first = l.functions.first().map(String::as_str).unwrap_or("");
    [
        ("name", text_value(&l.name)),
        ("description", text_value(&l.description)),
        ("functions", text_value(&l.functions.join(", "))),
        ("variable", text_value(openecraft_core::process::variable(first))),
        ("range", text_value(&l.range)),
        ("devices", text_value(&l.devices.join(", "))),
        ("status", text_value(l.status.title())),
    ]
}

pub(crate) fn loc_str(prj: &Project, page: usize, pos: openecraft_core::geom::P) -> String {
    openecraft_core::frame::reference(prj, page, pos)
}

/// The pages with a column per level of the page tree, or per page aspect in use
/// when the project chooses no levels.
fn toc(prj: &Project) -> Table {
    use openecraft_core::page_tree::Level;
    let mut levels = openecraft_core::page_tree::levels(&prj.structures);
    if levels.is_empty() {
        levels = openecraft_core::structure::PAGE_ASPECTS.iter().filter(|k| prj.structures.page_aspect(k.key).is_some() || prj.pages.iter().any(|p| !k.of(p).is_empty())).map(Level::Page).collect();
    }
    let mut cols = vec![(tr_const!("Page"), 1.0)];
    cols.extend(levels.iter().map(|l| (l.title_key(), 1.0)));
    cols.extend([(tr_const!("Description"), 4.0), (tr_const!("Type"), 2.0), (tr_const!("Devices"), 1.0)]);
    let mut t = Table::with_widths(&cols);
    for (i, pg) in prj.pages.iter().enumerate() {
        let mut row = vec![pg.name.clone()];
        row.extend(levels.iter().map(|l| l.of(pg)));
        row.extend([pg.description.clone(), pg.kind.label(), pg.symbols.len().to_string()]);
        t.push(row, Some((i, 0)));
    }
    t
}

/// The device list; the columns of the type designations and the further reference
/// designations once a device has its own.
fn device_list(prj: &Project, idx: &Index, units: &openecraft_core::tables::ViewUnits) -> Table {
    use openecraft_core::structure::{FURTHER_DESIGNATIONS, TYPE_DESIGNATION};
    let has = |key: &str| prj.devices.values().any(|d| d.values.get(key).is_some_and(|v| !v.trim().is_empty()));
    let (typed, further) = (has(TYPE_DESIGNATION), has(FURTHER_DESIGNATIONS));
    let mut cols = vec![
        (tr_const!("Device tag"), 1.2),
        (tr_const!("Main function"), 2.0),
        (tr_const!("Function text"), 2.0),
        (tr_const!("Location"), 1.0),
        (tr_const!("Aux. functions"), 1.6),
        (tr_const!("Part number"), 1.6),
    ];
    let listed = || idx.sorted_tags().into_iter().filter_map(|tag| prj.devices.get(tag)).flat_map(|d| &d.parts).filter_map(|r| openecraft_core::parts::find_part(prj, None, &r.number));
    let part_cols: Vec<_> = PART_COLUMNS.iter().filter(|c| listed().any(|p| !(c.2)(p).trim().is_empty())).collect();
    cols.extend(part_cols.iter().map(|c| (c.0, c.1)));
    if typed {
        cols.push((tr_const!("Type designation (%)"), 1.6));
    }
    if further {
        cols.push((tr_const!("Further reference designations"), 2.0));
    }
    cols.push((tr_const!("Description"), 3.0));
    let mut t = Table::with_widths(&cols);
    t.device_link_columns = vec![0];
    // A column per property defined for devices, a quantity in the unit asked for.
    let props = openecraft_core::tables::property_columns(prj, openecraft_core::tables::TableKind::Devices, units);
    for c in &props {
        t.headers.push(c.name.clone().into());
        t.widths.push(1.2);
    }
    for tag in idx.sorted_tags() {
        let dev = &idx.devices[tag];
        let first = dev.mains.first().or(dev.others.first()).or(dev.auxs.first()).or(dev.overviews.first()).copied();
        let Some(loc) = first else { continue };
        let inst = prj.pages[loc.page].symbols.iter().find(|s| s.id == loc.sym_id);
        let (name, ftext) = inst
            .map(|s| (prj.symbol(&s.sym).map(|d| tr(d.name)).unwrap_or("?").to_string(), openecraft_core::text::function_text(prj, loc.page, s).to_string()))
            .unwrap_or_default();
        let name = if dev.mains.is_empty() && !dev.others.is_empty() {
            format!("{name} ×{}", dev.others.len())
        } else if dev.mains.is_empty() {
            "(missing main function)".into()
        } else {
            name
        };
        let data = prj.devices.get(tag).cloned().unwrap_or_default();
        // One row per part: the device's own values in the first, the tag in every row
        // (forms leave it blank in the further rows with `blank_repeats`).
        let refs: Vec<Option<&openecraft_core::model::PartRef>> = if data.parts.is_empty() { vec![None] } else { data.parts.iter().map(Some).collect() };
        for (i, r) in refs.into_iter().enumerate() {
            let part = r.and_then(|r| openecraft_core::parts::find_part(prj, None, &r.number));
            let number = r.map(|r| if r.count > 1 { format!("{}× {}", r.count, r.number) } else { r.number.clone() }).unwrap_or_default();
            let part_desc = part.map(|p| p.description.clone()).unwrap_or_default();
            let mut row = if i == 0 {
                vec![tag.clone(), name.clone(), ftext.replace('\n', " "), loc_str(prj, loc.page, loc.pos), dev.auxs.len().to_string(), number]
            } else {
                vec![tag.clone(), String::new(), String::new(), String::new(), String::new(), number]
            };
            row.extend(part_cols.iter().map(|c| part.map(|p| (c.2)(p).to_string()).unwrap_or_default()));
            if typed {
                row.push(if i == 0 { openecraft_core::structure::type_designation(prj, tag).unwrap_or_default() } else { String::new() });
            }
            if further {
                row.push(if i == 0 { openecraft_core::structure::further_designations(prj, tag).join(", ") } else { String::new() });
            }
            row.push(if i == 0 && !data.description.is_empty() { data.description.clone() } else { part_desc });
            if i == 0 {
                let obj = openecraft_core::tables::object_of(prj, openecraft_core::tables::TableKind::Devices, tag);
                row.extend(props.iter().map(|c| obj.as_ref().map(|o| openecraft_core::tables::property_cell(prj, o, c)).unwrap_or_default()));
            } else {
                row.resize(row.len() + props.len(), String::new());
            }
            t.push(row, Some((loc.page, loc.sym_id)));
        }
    }
    t
}

/// The columns of the device list and the panel legend taken from a device's part:
/// header, relative width and value. Shown when a listed part has a value.
type PartColumn = (&'static str, f32, fn(&openecraft_core::parts::Part) -> &str);
pub(crate) const PART_COLUMNS: [PartColumn; 3] = [
    (tr_const!("Manufacturer"), 1.2, |p| &p.manufacturer),
    (tr_const!("Type number"), 1.4, |p| &p.type_number),
    (tr_const!("Order number"), 1.4, |p| &p.order_number),
];

fn undrawn_panel_terminals(prj:&Project,tag:&str,number:&str,layout:&[openecraft_core::strips::Element])->usize {
    // A terminal placed by hand is named by its block, also one without a terminal on level 1.
    let blocks=layout.iter().filter_map(|e|match &e.kind {openecraft_core::strips::ElementKind::Terminal(l)|openecraft_core::strips::ElementKind::Spare(l)=>Some(l.as_str()),_=>None});
    let drawn:std::collections::BTreeSet<_>=layout.iter().flat_map(|e|e.designations()).chain(blocks).collect();
    prj.layout.enclosures.iter().flat_map(|e|&e.items)
        .filter(|i|i.kind==panel::ItemKind::Device && i.tag==tag && i.part==number && !i.terminal.is_empty() && !drawn.contains(i.terminal.as_str()))
        .map(|i|i.terminal.as_str()).collect::<std::collections::BTreeSet<_>>().len()
}

fn device_material(prj:&Project,idx:&Index)->BTreeMap<String,(f32,Vec<String>)> {
    let mut groups: BTreeMap<String, (f32, Vec<String>)> = BTreeMap::new();
    let physical_parts:std::collections::BTreeSet<_>=prj.layout.enclosures.iter().flat_map(|e| {
        std::iter::once((e.device_tag.as_str(),e.part.as_str())).filter(|_|!e.is_assembly() && !e.is_room() && !e.bom_excluded && !openecraft_core::parts::excluded_from_bom(prj,&e.device_tag))
            .chain(e.items.iter().filter(|i|i.kind!=panel::ItemKind::Device && !i.bom_excluded && !openecraft_core::parts::excluded_from_bom(prj,&i.tag)).map(|i|(i.tag.as_str(),i.part.as_str())))
    }).filter(|(tag,part)|!tag.is_empty() && !part.is_empty()).collect();
    let mut tags=idx.sorted_tags();
    tags.extend(prj.devices.iter().filter(|(tag,d)|!idx.devices.contains_key(*tag) && openecraft_core::parts::is_material_device(d)).map(|(tag,_)|tag));
    tags.extend(panel::material_tags(prj));tags.sort();tags.dedup();
    tags.sort_by(|a,b|openecraft_core::model::natural_cmp(a,b));
    let empty=openecraft_core::index::DeviceEntry::default();
    for tag in tags {
        let Some(data) = prj.devices.get(tag) else { continue };
        if openecraft_core::parts::excluded_from_bom(prj,tag) {continue;}
        if data.parts.is_empty() {
            continue;
        }
        let dev = idx.devices.get(tag).unwrap_or(&empty);
        // Terminal strips are ordered per terminal, everything else per device.
        let terminals = dev
            .others
            .iter()
            .filter(|l| {
                prj.pages[l.page]
                    .symbols
                    .iter()
                    .find(|s| s.id == l.sym_id)
                    .and_then(|s| prj.symbol(&s.sym))
                    .map(|d| d.func == Func::Terminal)
                    .unwrap_or(false)
            })
            .count();
        let strip = dev.mains.is_empty() && terminals > 0;
        let layout = if strip { openecraft_core::strips::strip_layout(prj, tag) } else { Vec::new() };
        let jumpers = if strip { openecraft_core::strips::strip_jumpers(prj, tag) } else { Vec::new() };
        // End brackets, end plates and jumpers of the strip.
        let mut accessories: Vec<&str> = layout
            .iter()
            .filter(|e| matches!(e.kind, openecraft_core::strips::ElementKind::EndBracket | openecraft_core::strips::ElementKind::EndPlate))
            .map(|e| e.part.as_str())
            .collect();
        accessories.extend(jumpers.iter().filter(|j| !j.part.is_empty() && j.kind != openecraft_core::model::JumperKind::Busbar).map(|j| j.part.as_str()));
        // Busbars by their length (metres).
        for j in jumpers.iter().filter(|j| !j.part.is_empty() && j.kind == openecraft_core::model::JumperKind::Busbar) {
            let g = groups.entry(j.part.clone()).or_default();
            g.0 += j.length / 1000.0;
            if !g.1.contains(tag) {
                g.1.push(tag.clone());
            }
        }
        for part in &accessories {
            let g = groups.entry(part.to_string()).or_default();
            g.0 += 1.0;
            if !g.1.contains(tag) {
                g.1.push(tag.clone());
            }
        }
        for r in data.parts.iter().filter(|r| r.quantity()>0 && (r.total || !accessories.contains(&r.number.as_str()))) {
            if !r.total && physical_parts.contains(&(tag.as_str(),r.number.as_str())) {continue;}
            // Terminal parts as often as the strip layout uses them (PE terminals their
            // own part), other parts once.
            let used = layout.iter().filter(|e| matches!(e.kind, openecraft_core::strips::ElementKind::Terminal(_) | openecraft_core::strips::ElementKind::Spare(_)) && e.part == r.number).count()
                + undrawn_panel_terminals(prj,tag,&r.number,&layout);
            let terminal_part = !layout.is_empty() && prj.parts.iter().chain(openecraft_core::parts::catalog()).any(|p| p.number == r.number && openecraft_core::strips::is_terminal_part(p));
            let per_device = if r.total {1} else if used > 0 || terminal_part { used } else { 1 };
            if per_device == 0 {
                continue;
            }
            let g = groups.entry(r.number.clone()).or_default();
            g.0 += (per_device * r.quantity() as usize) as f32;
            if !g.1.contains(tag) {
                g.1.push(tag.clone());
            }
        }
    }
    groups
}

/// The part data the forms of the bill of materials name (its standard form and its schemes)
/// that are not columns of its own, in the order they are named.
fn bom_part_columns(prj: &Project, own: &[Text]) -> Vec<&'static openecraft_core::properties::PropDef> {
    use openecraft_core::forms;
    let id = ReportId::from(ReportKind::BillOfMaterials);
    let named = prj.forms.reports.get(&id).into_iter().chain(prj.forms.schemes.iter().filter(|s| s.kind == id).map(|s| &s.form)).flat_map(forms::named_columns);
    let mut out: Vec<&'static openecraft_core::properties::PropDef> = Vec::new();
    for d in named.filter(|n| !own.iter().any(|h| openecraft_core::table::header_matches(h, n))).filter_map(forms::part_column) {
        if !out.iter().any(|o| o.key == d.key) {
            out.push(d);
        }
    }
    out
}

/// The bill of materials; besides its own columns the part data its forms name (identifier,
/// order number, supplier, weight …), shown only by the forms that choose them.
fn bom(prj: &Project, idx: &Index, wiring: &[RoutedWire], conns: &[Connection]) -> Table {
    let mut t = Table::with_widths(&[
        (tr_const!("Pos"), 0.5),
        (tr_const!("Qty"), 0.6),
        (tr_const!("Unit"), 0.5),
        (tr_const!("Part number"), 1.8),
        (tr_const!("Type number"), 1.4),
        (tr_const!("Manufacturer"), 1.0),
        (tr_const!("Description"), 3.2),
        (tr_const!("Devices"), 2.0),
        (tr_const!("Unit price"), 0.9),
        (tr_const!("Total"), 0.9),
    ]);
    t.device_link_columns = vec![7];
    let extra = bom_part_columns(prj, &t.headers);
    for d in &extra {
        t.on_demand.push(t.headers.len());
        t.headers.push(Text::Borrowed(d.name.as_str()));
        t.widths.push(1.2);
    }
    let part_cells = |p: &Part| extra.iter().map(|d| openecraft_core::properties::part_field(p, &d.key)).collect::<Vec<_>>();
    let mut groups=device_material(prj,idx);
    // Finished harnesses per piece.
    for h in prj.harnesses.iter().filter(|h| !h.part.is_empty()) {
        let g = groups.entry(h.part.clone()).or_default();
        g.0 += 1.0;
        g.1.push(h.tag.clone());
    }
    let catalog = openecraft_core::parts::catalog();
    let mut unknown_lengths = BTreeSet::new();
    // Metered cable without a length must not become one metre of material.
    for c in prj.cables.iter().filter(|c| !c.part.is_empty()) {
        let g = groups.entry(c.part.clone()).or_default();
        let metered = prj.parts.iter().chain(catalog.iter()).find(|p| p.number == c.part).is_some_and(|p| p.quantity_unit == "m");
        if c.length.is_finite() && c.length > 0.0 {
            g.0 += c.length;
        } else if metered {
            unknown_lengths.insert(c.part.clone());
        } else {
            g.0 += 1.0;
        }
        g.1.push(c.tag.clone());
    }
    // Cable carriers, bonding conductors and cable accessories in the field.
    for (part, qty, used) in openecraft_core::field::material(prj) {
        let g = groups.entry(part).or_default();
        g.0 += qty;
        g.1.extend(used);
    }
    // Enclosures, rails, ducts and busbars of the panel layout.
    for (part, qty, used) in panel::layout_material(prj) {
        let g = groups.entry(part).or_default();
        g.0 += qty;
        g.1.extend(used);
    }
    // Ferrules and terminals of the routed panel wiring.
    for (part, n) in openecraft_core::production::terminal_material(prj, &openecraft_core::production::Ends::new(prj, conns), wiring) {
        let g = groups.entry(part).or_default();
        g.0 += n as f32;
        g.1.push("wiring".into());
    }
    // Marker material.
    for (part, n) in openecraft_core::marking::material(&openecraft_core::marking::markers(prj, idx, conns)) {
        let g = groups.entry(part).or_default();
        g.0 += n as f32;
        g.1.push("marking".into());
    }
    // Wiring and mounting material may come straight from the built-in catalog.
    let cuts = panel::cut_pieces(prj);
    // Totals per currency: prices in different currencies are never added up.
    let mut sums: BTreeMap<String, (f32, bool)> = BTreeMap::new();
    for (i, (part, (qty, tags))) in groups.iter().enumerate() {
        let pd = prj.parts.iter().chain(catalog.iter()).find(|p| &p.number == part).cloned().unwrap_or_else(|| Part {
            description: "(part not in project – synchronize parts)".into(),
            ..Default::default()
        });
        let total = pd.total_price(*qty);
        let unknown = unknown_lengths.contains(part);
        if total != 0.0 || unknown {
            let s = sums.entry(pd.currency.clone()).or_default();
            // The totals as the lines show them, so that the column adds up to the sum.
            s.0 += (total * 100.0).round() / 100.0;
            s.1 |= unknown;
        }
        let uncertain = |value: String, zero: bool| if !unknown { value } else if zero { "?".into() } else { format!("{value} + ?") };
        let unit_price = if pd.price_unit > 1 { format!("{:.2}/{}", pd.price, pd.price_unit) } else { format!("{:.2}", pd.price) };
        let cells = part_cells(&pd);
        t.push(
            [vec![
                (i + 1).to_string(),
                uncertain(if qty.fract() == 0.0 { format!("{qty:.0}") } else { format!("{qty:.2}") }, *qty == 0.0),
                pd.quantity_unit.clone(),
                part.clone(),
                pd.type_number,
                pd.manufacturer,
                pd.description,
                tags.join(", "),
                format!("{unit_price} {}", pd.currency),
                uncertain(format!("{total:.2}"), *qty == 0.0),
            ], cells].concat(),
            None,
        );
        // Components of an assembly below it, included in its price.
        let components = openecraft_core::parts::assembly_components(prj, part, *qty);
        let first_cut = components.len() + 1;
        for (k, (sub, n)) in components.into_iter().enumerate() {
            let sd = prj.parts.iter().chain(catalog.iter()).find(|p| p.number == sub).cloned().unwrap_or_default();
            let cells = part_cells(&sd);
            t.push(
                [vec![
                    format!("{}.{}", i + 1, k + 1),
                    uncertain(if n.fract() == 0.0 { format!("{n:.0}") } else { format!("{n:.2}") }, *qty == 0.0),
                    sd.quantity_unit.clone(),
                    sub,
                    sd.type_number,
                    sd.manufacturer,
                    sd.description,
                    tr_fmt!("in {}", part),
                    String::new(),
                    tr("incl.").to_string(),
                ], cells].concat(),
                None,
            );
        }
        // Rails, ducts and busbars: the pieces to cut from it, per enclosure (no part
        // number: the material is the row above).
        for (k, (_, enclosure, length, n)) in cuts.iter().filter(|c| &c.0 == part).enumerate() {
            t.push(
                [vec![
                    format!("{}.{}", i + 1, first_cut + k),
                    n.to_string(),
                    tr("pcs").to_string(),
                    String::new(),
                    String::new(),
                    String::new(),
                    tr_fmt!("Cut length {} mm", panel::mm_text(*length)),
                    enclosure.clone(),
                    String::new(),
                    tr("incl.").to_string(),
                ], vec![String::new(); extra.len()]].concat(),
                None,
            );
        }
    }
    if !groups.is_empty() {
        let text = |sum: f32, unknown: bool| if !unknown { format!("{sum:.2}") } else if sum == 0.0 { "?".into() } else { format!("{sum:.2} + ?") };
        let mixed = sums.len() > 1;
        if sums.is_empty() {
            sums.insert(String::new(), (0.0, false));
        }
        // One sum per currency, each naming its currency, when the lines are priced in several.
        for (currency, (sum, unknown)) in sums {
            let mut last = vec![String::new(); 10 + extra.len()];
            last[6] = tr("Sum").into();
            last[9] = if mixed { format!("{} {currency}", text(sum, unknown)) } else { text(sum, unknown) };
            t.push(last, None);
            t.sum_rows += 1;
        }
    }
    // The totals of a report form add up the prices per currency of the unit price.
    t.units = vec![(9, 8)];
    t
}

fn marking_report(markers: &[openecraft_core::marking::Marker]) -> Table {
    let mut t = Table::with_widths(&[
        (tr_const!("Material"), 1.2),
        (tr_const!("Category"), 1.0),
        (tr_const!("Text"), 1.6),
        (tr_const!("Count"), 0.5),
        (tr_const!("Enclosure"), 0.8),
        (tr_const!("Belongs to"), 1.6),
    ]);
    for m in markers {
        t.push(marking_cells(m).map(|(_, v)| v.text()).into(), None);
    }
    t
}

/// The cells of a marker in the marking report, each with its property name in a report
/// definition; `count` is a number.
pub(crate) fn marking_cells(m: &openecraft_core::marking::Marker) -> [(&'static str, Value); 6] {
    [
        ("material", text_value(&m.material)),
        ("category", text_value(m.category.title())),
        ("text", text_value(&m.text)),
        ("count", Value::Num(f64::from(m.count))),
        ("enclosure", text_value(&m.enclosure)),
        ("group", text_value(&m.group)),
    ]
}

/// Middle of the fullest stretch of a duct, on its centre line (plate coordinates).
pub(crate) fn fill_spot(prj: &Project, f: &panel::DuctFill) -> openecraft_core::geom::P {
    let e = &prj.layout.enclosures[f.enclosure];
    let mid = (f.from + f.to) / 2.0;
    match e.item(f.duct) {
        Some(d) if d.horizontal() => openecraft_core::geom::p(mid, d.center().y),
        Some(d) => openecraft_core::geom::p(d.center().x, mid),
        None => openecraft_core::geom::p(0.0, 0.0),
    }
}

fn duct_fill_report(prj: &Project, fill: &[panel::DuctFill]) -> Table {
    let mut t = Table::with_widths(&[
        (tr_const!("Enclosure"), 0.8),
        (tr_const!("Cable duct"), 1.2),
        (tr_const!("Position (mm)"), 0.9),
        (tr_const!("Length (mm)"), 0.8),
        (tr_const!("Wires"), 0.6),
        (tr_const!("Fullest stretch (mm)"), 1.0),
        (tr_const!("Fill level (%)"), 0.8),
        (tr_const!("Limit (%)"), 0.6),
    ]);
    for f in fill {
        let e = &prj.layout.enclosures[f.enclosure];
        let Some(d) = e.item(f.duct) else { continue };
        let at = fill_spot(prj, f);
        t.push(
            vec![
                e.name.clone(),
                if d.face == panel::Face::Door { format!("{} ({})", d.part, d.face.title()) } else { d.part.clone() },
                format!("{:.0} / {:.0}", at.x, at.y),
                format!("{:.0}", d.length()),
                f.total_wires.to_string(),
                format!("{:.0} – {:.0}", f.from, f.to),
                format!("{:.0}", f.percent),
                format!("{:.0}", prj.layout.duct_fill_limit),
            ],
            None,
        );
    }
    t
}

fn panel_wiring(prj: &Project, wiring: &[RoutedWire], open: &[OpenWire]) -> Table {
    let mut t = Table::with_widths(&[
        (tr_const!("Enclosure"), 0.8),
        (tr_const!("Wire no."), 0.7),
        (tr_const!("From"), 1.4),
        (tr_const!("To"), 1.4),
        (tr_const!("Potential"), 0.9),
        (tr_const!("Colour"), 0.6),
        ("Cross-section", 0.9),
        (tr_const!("Length (mm)"), 0.9),
        (tr_const!("Routing"), 1.2),
    ]);
    let mut total = 0.0;
    for w in wiring {
        total += w.length;
        t.push(
            vec![
                w.enclosure_names(&prj.layout),
                w.number.clone(),
                w.from.clone(),
                w.to.clone(),
                w.net.clone(),
                w.color.clone(),
                w.cross_section.clone(),
                format!("{:.0}", w.length),
                w.routing().into(),
            ],
            None,
        );
    }
    if !wiring.is_empty() {
        let mut last = vec![String::new(); 9];
        last[6] = tr("Total").into();
        last[7] = format!("{total:.0}");
        t.push(last, None);
    }
    for w in open {
        t.push(
            vec![String::new(), w.number.clone(), w.from.clone(), w.to.clone(), w.net.clone(), String::new(), String::new(), "–".into(), w.reason.into()],
            None,
        );
    }
    t
}

fn terminal_diagram(prj: &Project, nl: &Netlist, open: &Netlist, conns: &[Connection]) -> Table {
    let mut t = Table::with_widths(&[
        (tr_const!("Strip"), 0.8),
        (tr_const!("Terminal"), 0.7),
        (tr_const!("Level"), 0.4),
        (tr_const!("Jumper"), 0.5),
        (tr_const!("External (top)"), 3.0),
        (tr_const!("Internal (bottom)"), 3.0),
        (tr_const!("Potential"), 1.0),
        (tr_const!("Location"), 0.8),
        (tr_const!("Function text"), 1.6),
        (tr_const!("Jumper kind"), 0.8),
        (tr_const!("Conductor kind"), 0.5),
        (tr_const!("External wired"), 2.0),
        (tr_const!("Internal wired"), 2.0),
    ]);
    use openecraft_core::strips::ElementKind;
    let mut phases = None;
    for strip in openecraft_core::strips::strip_tags(prj) {
        let mut rows = openecraft_core::strips::rows(prj, &strip, nl, open);
        let strip_jumpers = openecraft_core::strips::strip_jumpers(prj, &strip);
        let phases = phases.get_or_insert_with(|| diagrams::phases_by_net(prj, nl));
        // In the order of the strip on the rail, with its end brackets and end plates.
        for e in openecraft_core::strips::strip_layout(prj, &strip) {
            let accessory = |title: &str| {
                let mut v = vec![strip.clone(), title.to_string(), String::new(), String::new(), e.part.clone()];
                v.resize(13, String::new());
                v
            };
            match &e.kind {
                ElementKind::Terminal(_) | ElementKind::Spare(_) => {
                    // Every level of a multi-level block, the bottom level first.
                    for label in e.designations() {
                        let Some(i) = rows.iter().position(|r| r.terminal.as_ref().map_or(r.label.as_str(), |t| t.key.as_str()) == label) else { continue };
                        let r = rows.remove(i);
                        let target = r.terminal.as_ref().map(|t| (t.page, t.id));
                        let jumper = if r.jumper > 0 { r.jumper.to_string() } else { String::new() };
                        let level = if e.levels.is_empty() { String::new() } else { r.level.to_string() };
                        let name = r.terminal.as_ref().map_or(r.label.clone(), |t| t.key.clone());
                        let [kind, conductor, ext_wired, int_wired] = diagrams::terminal_extras(prj, conns, &strip, &r, &strip_jumpers, r.terminal.as_ref().and_then(|t| nl.pin_net.get(&(prj.pages[t.page].symbols[t.sym].id, 0))).and_then(|n| phases.get(n)).map(String::as_str));
                        t.push(vec![strip.clone(), name, level, jumper, r.external, r.internal, r.potential, r.location, r.function_text, kind, conductor, ext_wired, int_wired], target);
                    }
                }
                ElementKind::EndBracket => t.push(accessory(tr("End bracket")), None),
                ElementKind::EndPlate => t.push(accessory(tr("End plate")), None),
            }
        }
        // Jumpers: part, length and the teeth to break off.
        for j in strip_jumpers {
            let level = if j.level > 1 { j.level.to_string() } else { String::new() };
            let mut row = vec![strip.clone(), openecraft_core::strips::jumper_kind_title(j.kind).into(), level, j.number.to_string(), j.part.clone(), j.length_text(), String::new(), j.broken_text(), j.span_text()];
            row.resize(13, String::new());
            t.push(row, None);
        }
    }
    t
}
fn plug_diagram(prj: &Project, nl: &Netlist, open: &Netlist) -> Table {
    let mut t = Table::with_widths(&[
        (tr_const!("Plug"), 0.8),
        (tr_const!("Pin"), 0.6),
        (tr_const!("Socket side"), 3.0),
        (tr_const!("Pin side"), 3.0),
        (tr_const!("Potential"), 1.0),
        (tr_const!("Location"), 0.8),
        (tr_const!("Function text"), 1.6),
    ]);
    for plug in openecraft_core::plugs::plug_tags(prj) {
        for r in openecraft_core::plugs::rows(prj, &plug, nl, open) {
            let target = r.pins.first().map(|p| (p.page, p.id));
            t.push(vec![plug.clone(), r.label, r.socket, r.pin, r.potential, r.location, r.function_text], target);
        }
    }
    t
}

fn connection_list(prj: &Project, conns: &[Connection]) -> Table {
    let mut t = Table::with_widths(&[
        (tr_const!("Wire no."), 0.8),
        (tr_const!("Potential"), 1.0),
        (tr_const!("From"), 1.6),
        (tr_const!("To"), 1.6),
        (tr_const!("Page"), 0.8),
        (tr_const!("Colour"), 0.8),
        ("Cross-section", 1.0),
        (tr_const!("Cable"), 1.0),
        (tr_const!("Core"), 0.6),
        (tr_const!("Wire type"), 1.0),
    ]);
    for c in conns {
        let s = &prj.pages[c.a.page].symbols[c.a.sym];
        t.push(
            vec![
                c.number.clone(),
                c.net.clone(),
                pin_designation(prj, c.a),
                pin_designation(prj, c.b),
                loc_str(prj, c.a.page, s.pos),
                c.color.clone(),
                c.cross_section.clone(),
                c.cable.clone(),
                c.core.clone(),
                c.wire_type.clone(),
            ],
            Some((c.a.page, s.id)),
        );
    }
    t
}

/// Device of a connection end (`-X1:3` → `-X1`).
fn device_of(prj: &Project, pin: PinRef) -> String {
    prj.pages[pin.page].symbols[pin.sym].tag.clone()
}

/// Connections of a cable, oriented alike: the end at the device where the first
/// connection starts comes first.
fn cable_connections(prj: &Project, conns: &[Connection], cable: &str) -> Vec<Connection> {
    let mut v: Vec<Connection> = conns.iter().filter(|c| c.cable == cable).cloned().collect();
    if let Some(first) = v.first() {
        let (from, to) = (device_of(prj, first.a), device_of(prj, first.b));
        for c in &mut v {
            if device_of(prj, c.b) == from || device_of(prj, c.a) == to {
                std::mem::swap(&mut c.a, &mut c.b);
            }
        }
    }
    v
}

fn sorted_cables(prj: &Project) -> Vec<&Cable> {
    let mut v: Vec<&Cable> = prj.cables.iter().collect();
    v.sort_by(|a, b| natural_cmp(&a.tag, &b.tag));
    v
}

fn cable_overview(prj: &Project, conns: &[Connection]) -> Table {
    let mut t = Table::with_widths(&[
        (tr_const!("Cable"), 1.0),
        (tr_const!("Type"), 1.6),
        (tr_const!("Cores used"), 0.8),
        ("Cross-section", 0.9),
        (tr_const!("Length (m)"), 0.8),
        (tr_const!("From"), 1.6),
        (tr_const!("To"), 1.6),
        (tr_const!("Part number"), 1.4),
        (tr_const!("Description"), 2.0),
    ]);
    for cable in sorted_cables(prj) {
        let used = cable_connections(prj, conns, &cable.tag);
        let ends = |f: fn(&Connection) -> PinRef| {
            let mut v: Vec<String> = used.iter().map(|c| device_of(prj, f(c))).collect();
            v.sort_by(|a, b| natural_cmp(a, b));
            v.dedup();
            v.join(", ")
        };
        let cores: BTreeSet<&str> = used.iter().map(|c| c.core.as_str()).collect();
        let target = used.first().map(|c| (c.a.page, prj.pages[c.a.page].symbols[c.a.sym].id));
        // Bus cables: all cores, ends at the ports.
        let links = openecraft_core::plc_hw::cable_links(prj, &cable.tag);
        let port_ends = |f: fn(&openecraft_core::plc_hw::BusConnection) -> &openecraft_core::plc_hw::PortRef| {
            links.iter().map(|c| openecraft_core::plc_hw::port_label(prj, f(c))).collect::<Vec<_>>().join(", ")
        };
        let (from, to, cores_used) = if used.is_empty() && !links.is_empty() {
            (port_ends(|c| &c.a), port_ends(|c| &c.b), cable.core_list().len())
        } else {
            (ends(|c| c.a), ends(|c| c.b), cores.len())
        };
        t.push(
            vec![
                cable.tag.clone(),
                cable.cable_type.clone(),
                format!("{}/{}", cores_used, cable.core_list().len()),
                cable.cross_section.clone(),
                if cable.length > 0.0 { format!("{}", cable.length) } else { String::new() },
                from,
                to,
                cable.part.clone(),
                cable.description.clone(),
            ],
            target,
        );
    }
    t
}

fn cable_diagram(prj: &Project, conns: &[Connection]) -> Table {
    let mut t = Table::with_widths(&[
        (tr_const!("Cable"), 1.0),
        (tr_const!("Core"), 0.6),
        (tr_const!("From"), 1.6),
        (tr_const!("To"), 1.6),
        (tr_const!("Potential"), 1.0),
        (tr_const!("Wire no."), 0.8),
        ("Cross-section", 0.9),
    ]);
    for cable in sorted_cables(prj) {
        let used = cable_connections(prj, conns, &cable.tag);
        let mut cores = cable.core_list();
        // Cores in use that the cable does not list (shown by the project check).
        for c in &used {
            if !cores.contains(&c.core) {
                cores.push(c.core.clone());
            }
        }
        let links = openecraft_core::plc_hw::cable_links(prj, &cable.tag);
        if used.is_empty() && !links.is_empty() {
            for link in links {
                for core in &cores {
                    let ends = (openecraft_core::plc_hw::port_label(prj, &link.a), openecraft_core::plc_hw::port_label(prj, &link.b));
                    t.push(vec![cable.tag.clone(), core.clone(), ends.0, ends.1, link.network.clone(), String::new(), cable.cross_section.clone()], None);
                }
            }
            continue;
        }
        for core in cores {
            let on_core: Vec<&Connection> = used.iter().filter(|c| c.core == core).collect();
            if on_core.is_empty() {
                t.push(vec![cable.tag.clone(), core.clone(), "reserve".into(), String::new(), String::new(), String::new(), cable.cross_section.clone()], None);
            }
            for c in on_core {
                let cs = if c.cross_section.is_empty() { cable.cross_section.clone() } else { c.cross_section.clone() };
                t.push(
                    vec![
                        cable.tag.clone(),
                        core.clone(),
                        pin_designation(prj, c.a),
                        pin_designation(prj, c.b),
                        c.net.clone(),
                        c.number.clone(),
                        cs,
                    ],
                    Some((c.a.page, prj.pages[c.a.page].symbols[c.a.sym].id)),
                );
            }
        }
    }
    t
}

fn plc_list(prj: &Project, nl: &Netlist) -> Table {
    let mut t = Table::with_widths(&[
        (tr_const!("PLC card"), 1.0),
        (tr_const!("Address"), 1.0),
        (tr_const!("Type"), 0.8),
        (tr_const!("Function text"), 2.5),
        (tr_const!("Connected to"), 3.0),
        (tr_const!("Location"), 0.8),
    ]);
    for p in openecraft_core::plc::points(prj, nl) {
        t.push(plc_cells(&p).map(|(_, v)| v).into(), Some((p.page, p.id)));
    }
    t
}

/// The cells of a PLC point in the PLC assignment, each with its property name in a report
/// definition.
pub(crate) fn plc_cells(p: &openecraft_core::plc::Point) -> [(&'static str, String); 6] {
    [
        ("card", p.card.clone()),
        ("address", p.address.clone()),
        ("type", p.io_kind().into()),
        ("function_text", p.function_text.clone()),
        ("connected", p.connected.clone()),
        ("location", p.location.clone()),
    ]
}

fn revision_overview(prj: &Project) -> Table {
    let since = openecraft_core::revision::last_released(prj).map(|r| r.name.as_str()).unwrap_or("-");
    let mut t = Table::with_widths(&[(tr_const!("Page"), 0.8), (tr_const!("Change"), 0.8), (tr_const!("Item"), 0.8), (if since.is_empty() { tr_const!("Description") } else { tr_const!("Description (since last revision)") }, 3.0)]);
    for (page, kind, what, label, target) in openecraft_core::revision::overview(prj) {
        t.push(vec![page, kind, what, label], target);
    }
    t
}

/// Harness data: per harness its wires with lengths and end treatment, and a
/// summary row (wires, connectors, total length, bundle diameter).
fn harness_data(prj: &Project, an: &Analysis) -> Table {
    let mut t = Table::with_widths(&[
        (tr_const!("Harness"), 0.9),
        (tr_const!("Wire no."), 0.7),
        (tr_const!("From"), 1.4),
        (tr_const!("To"), 1.4),
        (tr_const!("Colour"), 0.6),
        ("Cross-section", 0.9),
        (tr_const!("Length (mm)"), 0.8),
        (tr_const!("End treatment"), 1.6),
    ]);
    let ends = &an.ends;
    for h in &prj.harnesses {
        let ws = openecraft_core::harness::wires(prj, an, &h.tag);
        for w in &ws {
            let fmt_end = |e: &(String, String)| if e.1.is_empty() { e.0.clone() } else { format!("{}:{}", e.0, e.1) };
            let end = [(&w.from, &w.to), (&w.to, &w.from)]
                .map(|(at, other)| {
                    ends.end(prj, &fmt_end(at), &fmt_end(other), &w.cross_section)
                        .map(|e| tr_fmt!("strip {} mm, {}", format!("{:.0}", e.strip), e.describe()))
                        .unwrap_or_default()
                })
                .join(" / ");
            let length = if w.length > 0.0 { format!("{:.0}{}", w.length, if w.routed { "" } else { " *" }) } else { "?".into() };
            let fmt = |e: &(String, String)| if e.1.is_empty() { e.0.clone() } else { format!("{}:{}", e.0, e.1) };
            t.push(vec![h.tag.clone(), w.number.clone(), fmt(&w.from), fmt(&w.to), w.color.clone(), w.cross_section.clone(), length, end], w.target);
        }
        let total: f32 = ws.iter().map(|w| w.length).sum();
        let summary = format!(
            "{} wires, {} connectors, Ø {:.1} mm",
            ws.len(),
            openecraft_core::harness::connectors(&ws).len(),
            openecraft_core::harness::bundle_diameter(&ws)
        );
        t.push(vec![h.tag.clone(), String::new(), summary, String::new(), String::new(), tr("Total").into(), format!("{total:.0}"), h.description.clone()], None);
    }
    t
}

fn potential_list(prj: &Project, nl: &Netlist) -> Table {
    let mut t = Table::with_widths(&[
        (tr_const!("Potential"), 1.0),
        (tr_const!("Type"), 1.2),
        (tr_const!("Voltage"), 0.9),
        (tr_const!("Colour"), 0.6),
        (tr_const!("Cross-section"), 0.9),
        (tr_const!("Connection points"), 4.0),
        (tr_const!("Pages"), 1.5),
    ]);
    let mut nets: Vec<_> = nl.nets.iter().filter(|n| n.named).collect();
    nets.sort_by(|a, b| natural_cmp(&a.name, &b.name));
    for net in nets {
        let (pins, pages) = potential_cells(prj, net);
        let def = prj.potential(&net.name).cloned().unwrap_or_default();
        let kind = if prj.potential(&net.name).is_some() { def.kind.title().to_string() } else { String::new() };
        t.push(vec![net.name.clone(), kind, def.voltage, def.color, def.cross_section, pins, pages], None);
    }
    t
}

/// The connection points (tagged pins) and the pages of a net, as the potential list shows them.
pub(crate) fn potential_cells(prj: &Project, net: &Net) -> (String, String) {
    let mut pins: Vec<String> = net
        .pins
        .iter()
        .filter(|p| {
            let s = &prj.pages[p.page].symbols[p.sym];
            prj.symbol(&s.sym).map(|d| d.func.has_tag()).unwrap_or(false)
        })
        .map(|p| pin_designation(prj, *p))
        .collect();
    pins.sort_by(|a, b| natural_cmp(a, b));
    pins.dedup();
    let pages: BTreeSet<usize> = net.pins.iter().map(|p| p.page).chain(net.wires.iter().map(|w| w.0)).collect();
    let pages: Vec<String> = pages.iter().map(|&p| prj.pages[p].name.clone()).collect();
    (pins.join(", "), pages.join(", "))
}

fn cable_sizing(prj: &Project, conns: &[Connection]) -> Table {
    let mut t = Table::with_widths(&[
        (tr_const!("Cable"), 0.9),
        (tr_const!("Length (m)"), 0.7),
        (tr_const!("Cross-section"), 0.9),
        (tr_const!("Load"), 0.8),
        (tr_const!("Current (A)"), 0.7),
        (tr_const!("Voltage (V)"), 0.7),
        (tr_const!("Voltage drop (V)"), 0.8),
        (tr_const!("Voltage drop (%)"), 0.8),
        (tr_const!("Current capacity (A)"), 0.9),
    ]);
    let num = |v: Option<f32>, digits: usize| v.map(|x| format!("{x:.digits$}")).unwrap_or_else(|| "–".into());
    for d in openecraft_core::sizing::cable_drops(prj, conns) {
        t.push(
            vec![
                d.cable,
                format!("{:.1}", d.length),
                d.cross_section,
                d.load,
                num(d.current, 1),
                num(d.voltage, 0),
                num(d.drop.map(|x| x.0), 2),
                num(d.drop.map(|x| x.1), 2),
                num(d.ampacity, 1),
            ],
            None,
        );
    }
    t
}

fn climate_report(prj: &Project) -> Table {
    let mut t = Table::with_widths(&[
        (tr_const!("Enclosure"), 0.9),
        (tr_const!("Surface (m²)"), 0.8),
        (tr_const!("Power loss (W)"), 0.8),
        (tr_const!("Inside (°C)"), 0.7),
        (tr_const!("Highest (°C)"), 0.7),
        (tr_const!("Cooling"), 1.4),
        (tr_const!("Heating (W)"), 0.7),
        (tr_const!("Dew point (°C)"), 0.7),
        (tr_const!("Devices without power loss"), 2.0),
    ]);
    for e in prj.layout.enclosures.iter().filter(|e| !e.is_room()) {
        let r = openecraft_core::climate::calculate(prj, e);
        t.push(
            vec![
                e.name.clone(),
                if r.open { "–".into() } else { format!("{:.2}", r.surface) },
                format!("{:.0}", r.loss),
                format!("{:.1}", r.inside),
                format!("{:.0}", e.climate.inside_max),
                r.cooling.text(),
                if r.heating > 0.0 { format!("{:.0}", r.heating) } else { "–".into() },
                r.dew_point.map(|d| format!("{d:.1}")).unwrap_or_else(|| "–".into()),
                r.without_data.join(", "),
            ],
            None,
        );
    }
    t
}

#[cfg(test)]
mod tests;
