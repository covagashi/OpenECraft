//! The project of a plan: pages, devices with their parts, the meter cabinets with
//! their panels and the devices placed in them.

use super::*;
use crate::geom::{p, R};
use crate::model::grid::Grid;
use crate::model::{DeviceData, PageKind, PartRef, Project, ReportKind};
use crate::panel::{self, fit::Place, ItemKind};
use crate::parts::PartsDb;
use crate::sample::{add_page, number_wires, Pg};
use crate::structure::Aspect;

/// The project the answers lead to; why not when no meter cabinet fits.
pub fn build(w: &Wizard, parts: &[Part]) -> Result<Project, String> {
    let plan = plan(w, parts);
    if plan.cabinets.is_empty() {
        return Err(plan.notes.join("\n"));
    }
    Ok(project(w, &plan, parts))
}

/// Tag of a device of a meter's function in the meter cabinet.
pub fn tag(function: &str, name: &str) -> String {
    format!("={function}+ZS-{name}")
}

fn page(prj: &mut Project, section: u64, n: usize, desc: &str, kind: PageKind, function: &str) -> usize {
    let name = format!("{}{n}", crate::sections::prefix(prj, section));
    let i = add_page(prj, &name, desc, kind);
    let pg = &mut prj.pages[i];
    pg.section = section;
    pg.function = function.into();
    pg.location = if function.is_empty() { String::new() } else { "ZS".into() };
    i
}

/// The project of a plan.
pub fn project(w: &Wizard, plan: &Plan, parts: &[Part]) -> Project {
    let mut prj = Project { pages: Vec::new(), ..Default::default() };
    let street = w.site.street.trim();
    prj.info.name = if !w.name.trim().is_empty() {
        w.name.trim().into()
    } else if !street.is_empty() {
        street.into()
    } else {
        tr("Meter cabinet").into()
    };
    prj.info.description = tr_fmt!("{}, {} meter places", w.building.title(), plan.meters.len());
    prj.info.date = w.date.clone();
    prj.info.revision = "A".into();
    prj.apply_preset(crate::potentials::Preset::Iec60204);
    let s = &mut prj.electrical.supply;
    (s.voltage, s.frequency, s.earthing, s.rated_current) = (400.0, 50.0, w.network, w.service_fuse);
    prj.electrical.conditions.ambient = 25.0;
    let town = format!("{} {}", w.site.postcode.trim(), w.site.town.trim()).trim().to_string();
    let props = &mut prj.info.properties;
    props.insert("project.network".into(), grid::earthing_code(w.network).into());
    props.insert("project.mains_voltage".into(), "400".into());
    if !town.is_empty() {
        props.insert("project.site".into(), town.clone());
    }
    let address: Vec<&str> = [street, town.as_str()].into_iter().filter(|s| !s.is_empty()).collect();
    if !address.is_empty() {
        props.insert("project.site_address".into(), address.join("\n"));
    }
    prj.grid = Grid { country: w.country.clone(), operator: w.operator.clone(), site: w.site.clone(), profiles: w.profiles.clone(), reserve: w.reserve };
    prj.structures.define(Aspect::Function, "GRID", tr("Main supply"));
    for m in &plan.meters {
        prj.structures.define(Aspect::Function, &m.function, &m.title);
    }
    prj.structures.define(Aspect::Location, "ZS", tr("Meter cabinet"));
    prj.structures.define(Aspect::Location, "H", tr("Building"));

    let general = crate::sections::add(&mut prj, 0, tr("General"));
    let supply = crate::sections::add(&mut prj, 0, tr("Main supply and metering"));
    let dist = crate::sections::add(&mut prj, 0, tr("Distribution"));
    let layout = crate::sections::add(&mut prj, 0, tr("Panel layout"));
    let reports = crate::sections::add(&mut prj, 0, tr("Reports"));
    page(&mut prj, general, 1, tr("Cover sheet"), PageKind::Cover, "");
    single_line(&mut prj, general, w, plan);
    supply_pages(&mut prj, supply, w, plan);
    let mut n = 1;
    for m in &plan.meters {
        n = distribution(&mut prj, dist, n, m);
    }
    for (i, (desc, kind)) in [(tr("Bill of materials"), ReportKind::BillOfMaterials), (tr("Device list"), ReportKind::DeviceList)].into_iter().enumerate() {
        page(&mut prj, reports, i + 1, desc, PageKind::Report(kind.into()), "");
    }

    let db = PartsDb { parts: parts.to_vec() };
    devices(&mut prj, &db, plan);
    cabinets(&mut prj, &db, plan);
    let ids: Vec<(u64, String)> = prj.layout.enclosures.iter().map(|e| (e.id, e.name.clone())).collect();
    for (i, (id, name)) in ids.iter().enumerate() {
        page(&mut prj, layout, i + 1, &tr_fmt!("Mounting layout {}", name), PageKind::Mounting(*id), "");
    }
    crate::sections::sort_pages(&mut prj);
    crate::sizing::size_wires(&mut prj);
    number_wires(&mut prj);
    prj.normalize();
    prj
}

fn device(prj: &mut Project, db: &PartsDb, tag: String, numbers: &[&str]) {
    let numbers: Vec<&str> = numbers.iter().copied().filter(|n| !n.is_empty()).collect();
    if numbers.is_empty() {
        return;
    }
    for n in &numbers {
        crate::parts::ensure_in_project(prj, db, n);
    }
    let parts = numbers.iter().map(|n| PartRef { number: n.to_string(), count: 1, total: false }).collect();
    prj.devices.insert(tag, DeviceData { parts, ..Default::default() });
}

fn devices(prj: &mut Project, db: &PartsDb, plan: &Plan) {
    device(prj, db, tag("GRID", "F1"), &[&plan.surge]);
    for m in &plan.meters {
        let f = &m.function;
        if m.transformer {
            device(prj, db, tag(f, "T1"), &["GEN.CT-SET-250-5A"]);
        } else {
            device(prj, db, tag(f, "Q1"), &[&m.main_breaker_part]);
        }
        device(prj, db, tag(f, "P1"), &[&m.meter_part]);
        device(prj, db, tag(f, "Q2"), &[&m.main_switch]);
        for (i, r) in m.rcds.iter().enumerate() {
            device(prj, db, tag(f, &format!("F{}", i + 1)), &[&r.part]);
        }
        for (i, c) in m.circuits.iter().enumerate() {
            device(prj, db, tag(f, &format!("F{}", 11 + i)), &[&c.part]);
        }
    }
}

/// Rails of the main supply: L1 24 … PE 56.
const RAILS: [(&str, f32); 5] = [("L1", 24.0), ("L2", 32.0), ("L3", 40.0), ("N", 48.0), ("PE", 56.0)];

/// Conductors from the interruption points `{from}-L1` … on the left to x `end`.
fn rails(g: &mut Pg, from: &str, end: f32) {
    for (name, y) in RAILS {
        // Pointing out of the page: its texts along the rail, not into the next one.
        g.sym("intr", 20.0, y, 1, "", &format!("{from}-{name}"), "");
        g.w(20.0, y, end, y);
    }
}

fn single_line(prj: &mut Project, section: u64, w: &Wizard, plan: &Plan) {
    let i = page(prj, section, 2, tr("Single-line diagram"), PageKind::Overview, "");
    let mut g = Pg { prj, page: i };
    let n = plan.meters.len().max(1) as f32;
    let step = (330.0 / n).min(72.0);
    let end = 60.0 + step * (n - 1.0) + 20.0;
    g.text(30.0, 24.0, &tr_fmt!("3/N/PE AC 400 V 50 Hz, {}; service fuse {} A", grid::earthing_code(w.network), w.service_fuse), 2.5);
    g.w(30.0, 40.0, end, 40.0);
    for (k, m) in plan.meters.iter().enumerate() {
        let x = 60.0 + step * k as f32;
        g.w(x, 40.0, x, 52.0);
        if m.transformer {
            g.w(x, 52.0, x, 68.0);
        } else {
            g.sym("sl_cb", x, 60.0, 0, &tag(&m.function, "Q1"), "", &format!("E {} A", m.main_breaker));
        }
        g.w(x, 68.0, x, 82.0);
        g.sym("sl_meter", x, 90.0, 0, &tag(&m.function, "P1"), "", "");
        let mut y = 98.0;
        if !m.main_switch.is_empty() {
            g.w(x, 98.0, x, 112.0);
            g.sym("sl_disc", x, 120.0, 0, &tag(&m.function, "Q2"), "", "");
            y = 128.0;
        }
        g.text(x - 6.0, y + 10.0, &m.title, 2.5);
    }
    if !plan.surge.is_empty() {
        g.text(30.0, 32.0, tr("Surge arrester in the main supply"), 2.5);
    }
}

/// The main supply with the surge arrester and the meters, four to a page.
fn supply_pages(prj: &mut Project, section: u64, w: &Wizard, plan: &Plan) {
    for (pi, chunk) in plan.meters.chunks(4).enumerate() {
        let i = page(prj, section, pi + 1, tr("Main supply and meters"), PageKind::Schematic, "GRID");
        let mut g = Pg { prj, page: i };
        for (key, (_, y)) in ["pot_l1", "pot_l2", "pot_l3", "pot_n", "pot_pe"].into_iter().zip(RAILS) {
            g.sym(key, 20.0, y, 3, "", "", "").w(24.0, y, 400.0, y);
        }
        g.text(30.0, 16.0, &tr_fmt!("From the house connection box, service fuse {} A, {}", w.service_fuse, grid::earthing_code(w.network)), 2.5);
        if pi == 0 && !plan.surge.is_empty() {
            let poles: &[(&str, f32)] = if w.network == Earthing::TnC { &RAILS[..3] } else { &RAILS[..4] };
            for (k, (name, y)) in poles.iter().enumerate() {
                let x = 40.0 + 8.0 * k as f32;
                g.sym("spd", x, 80.0, 0, &tag("GRID", "F1"), "", if k == 0 { tr("Surge arrester") } else { "" }).pins(&[name, "PE"]);
                g.w(x, *y, x, 76.0).w(x, 84.0, x, 92.0);
            }
            let last = 40.0 + 8.0 * (poles.len() - 1) as f32;
            g.w(40.0, 92.0, 80.0, 92.0).w(80.0, 56.0, 80.0, 92.0);
            if last > 72.0 {
                g.w(last, 92.0, 80.0, 92.0);
            }
        }
        for (k, m) in chunk.iter().enumerate() {
            meter_column(&mut g, 110.0 + 72.0 * k as f32, m);
        }
    }
}

/// Height of the interruption points (L1 … PE) below a meter: in one row, low enough
/// that their texts along the conductors end below the meter and the wire numbers.
const OUT_Y: f32 = 200.0;

/// One meter: selective main circuit breaker (or current transformers), meter, main
/// switch, the interruption points to its distribution.
fn meter_column(g: &mut Pg, x: f32, m: &MeterPlan) {
    let f = &m.function;
    let out = |g: &mut Pg, xs: [f32; 3], from: f32| {
        for (xi, (name, _)) in xs.iter().zip(RAILS) {
            g.w(*xi, from, *xi, OUT_Y);
            // Its texts along the conductor, clear of the conductors beside it.
            g.sym("intr", *xi, OUT_Y, 0, "", &format!("{f}-{name}"), "").along();
        }
    };
    if m.transformer {
        let xs = [x, x + 12.0, x + 24.0];
        for (k, (xi, (_, y))) in xs.iter().zip(RAILS).enumerate() {
            let n = k + 1;
            g.w(*xi, y, *xi, 82.0);
            g.sym("ct", *xi, 90.0, 0, &tag(f, "T1"), "", "").pins(&[&format!("{n}P1"), &format!("{n}P2"), &format!("{n}S1"), &format!("{n}S2")]);
        }
        out(g, xs, 98.0);
        g.w(x + 36.0, 48.0, x + 36.0, OUT_Y);
        g.sym("intr", x + 36.0, OUT_Y, 0, "", &format!("{f}-N"), "").along();
        g.sym("kwh3_ct", x, 230.0, 0, &tag(f, "P1"), "", tr("Transformer-rated metering"));
    } else {
        let xs = [x, x + 8.0, x + 16.0];
        g.sym("cb3", x, 80.0, 0, &tag(f, "Q1"), "", &format!("E {} A", m.main_breaker));
        for (xi, (_, y)) in xs.iter().zip(RAILS) {
            g.w(*xi, y, *xi, 76.0).w(*xi, 84.0, *xi, 104.0);
        }
        g.sym("kwh3", x, 108.0, 0, &tag(f, "P1"), "", "");
        g.w(x + 24.0, 48.0, x + 24.0, 104.0).w(x + 24.0, 124.0, x + 24.0, OUT_Y);
        g.sym("intr", x + 24.0, OUT_Y, 0, "", &format!("{f}-N"), "").along();
        if m.main_switch.is_empty() {
            out(g, xs, 124.0);
        } else {
            g.sym("disc3", x, 140.0, 0, &tag(f, "Q2"), "", "");
            for xi in xs {
                g.w(xi, 124.0, xi, 136.0);
            }
            out(g, xs, 144.0);
        }
    }
    let pe = x + if m.transformer { 44.0 } else { 32.0 };
    g.w(pe, 56.0, pe, OUT_Y);
    g.sym("intr", pe, OUT_Y, 0, "", &format!("{f}-PE"), "").along();
    g.text(x - 4.0, OUT_Y + 16.0, &m.title, 2.5);
}

/// The residual current devices of a distribution: right of the cross references of
/// the interruption points of the rails.
const RCD_X: f32 = 72.0;

/// The distribution of a meter: a page per residual current device with its circuits,
/// one for the circuits without. The number of the next page.
fn distribution(prj: &mut Project, section: u64, mut n: usize, m: &MeterPlan) -> usize {
    let (mut terminal, mut load) = (1, 1);
    let groups: Vec<Option<usize>> = (0..m.rcds.len()).map(Some).chain(m.circuits.iter().any(|c| c.rcd.is_none()).then_some(None)).collect();
    for group in groups {
        let desc = match group {
            Some(r) => tr_fmt!("{}: residual current device {}", m.title, r + 1),
            None => m.title.clone(),
        };
        let i = page(prj, section, n, &desc, PageKind::Schematic, &m.function);
        n += 1;
        let mut g = Pg { prj, page: i };
        rails(&mut g, &m.function, 400.0);
        // The buses of the circuits: behind the residual current device or the rails.
        // Their conductors start right of the cross references of the rails.
        let (bus, mut free) = match group {
            Some(r) => {
                let rcd = &m.rcds[r];
                g.sym("rcd4", RCD_X, 80.0, 0, &format!("-F{}", r + 1), "", &tr_fmt!("{} A, 30 mA, type {}", rcd.current, rcd.kind));
                for (k, (_, y)) in RAILS[..4].iter().enumerate() {
                    let x = RCD_X + 8.0 * k as f32;
                    let by = 100.0 + 8.0 * k as f32;
                    g.w(x, *y, x, 76.0).path(&[(x, 84.0), (x, by), (400.0, by)]);
                }
                ([100.0, 108.0, 116.0, 124.0], RCD_X + 26.0)
            }
            None => ([24.0, 32.0, 40.0, 48.0], RCD_X),
        };
        // The wire numbers in the middle of the buses, which no circuit may cross.
        let numbers: Vec<f32> = match group {
            Some(_) => (0..4).map(|k| (RCD_X + 8.0 * k as f32 + 400.0) / 2.0).collect(),
            None => vec![(20.0 + 400.0) / 2.0],
        };
        let mut phase = 0;
        for (ci, c) in m.circuits.iter().enumerate().filter(|(_, c)| c.rcd == group) {
            let t = format!("-F{}", 11 + ci);
            // The consumer in the building behind the terminals.
            let consumer = format!("={}+H-E{load}", m.function);
            load += 1;
            // Its tag and title left of the breaker, clear of the circuit before.
            let mut cx = free + 10.0 + 1.4 * t.chars().count().max(c.title.chars().count()) as f32;
            let width = if c.poles == 1 { 16.0 } else { 32.0 };
            while let Some(n) = numbers.iter().find(|n| (cx - 3.0..cx + width + 3.0).contains(*n)) {
                cx = n + 4.0;
            }
            if c.poles == 1 {
                g.sym("cb1", cx, 150.0, 0, &t, "", &c.title).w(cx, bus[phase % 3], cx, 146.0).w(cx, 154.0, cx, 176.0);
                g.sym("term", cx, 180.0, 0, "-X1", &terminal.to_string(), "").w(cx, 184.0, cx, 210.0);
                g.w(cx + 8.0, bus[3], cx + 8.0, 176.0);
                g.sym("term_n", cx + 8.0, 180.0, 0, "-X1", &format!("N{terminal}"), "").w(cx + 8.0, 184.0, cx + 8.0, 210.0);
                g.w(cx + 16.0, 56.0, cx + 16.0, 210.0);
                g.sym("socket", cx, 214.0, 0, &consumer, "", "");
                terminal += 1;
                phase += 1;
                free = cx + width + 2.0;
            } else {
                g.sym("cb3", cx, 150.0, 0, &t, "", &c.title);
                for (k, by) in bus[..3].iter().enumerate() {
                    let x = cx + 8.0 * k as f32;
                    g.w(x, *by, x, 146.0).w(x, 154.0, x, 176.0);
                    g.sym("term", x, 180.0, 0, "-X1", &terminal.to_string(), "").w(x, 184.0, x, 210.0);
                    terminal += 1;
                }
                g.w(cx + 24.0, bus[3], cx + 24.0, 176.0);
                g.sym("term_n", cx + 24.0, 180.0, 0, "-X1", &format!("N{terminal}"), "").w(cx + 24.0, 184.0, cx + 24.0, 210.0);
                g.w(cx + 32.0, 56.0, cx + 32.0, 210.0);
                g.sym("socket3", cx, 214.0, 0, &consumer, "", "");
                free = cx + width + 2.0;
            }
        }
    }
    n
}

/// Collision classes: the devices and the busbar of the connection room before the
/// meters sit inside the frame of their meter panel.
const METER_PANEL: &str = "meter_panel";
const CONNECTION_ROOM: &str = "connection_room";

fn set_class(prj: &mut Project, ei: usize, id: u64, class: &str) {
    if let Some(it) = prj.layout.enclosures[ei].items.iter_mut().find(|i| i.id == id) {
        it.class = class.into();
    }
}

/// Busbar system of the connection rooms before the meters: 40 mm centre distance,
/// as the selective main circuit breakers are made for.
const NAR_BUSBAR: &str = "GEN.BB-4X12X5";

/// The cabinets with their panels and the devices placed in them.
fn cabinets(prj: &mut Project, db: &PartsDb, plan: &Plan) {
    // Meter panels and distribution rails in the order of the fields.
    let mut meter_slots: Vec<(usize, R, u32, Option<u64>)> = Vec::new();
    let mut rails: Vec<(usize, u64)> = Vec::new();
    for (ci, c) in plan.cabinets.iter().enumerate() {
        crate::parts::ensure_in_project(prj, db, &c.part);
        let e = panel::new_enclosure(prj, &c.part, &format!("+ZS{}", ci + 1));
        prj.layout.enclosures.push(e);
        let ei = prj.layout.enclosures.len() - 1;
        let Some((_, rows, cw, ch)) = panel::fit::field_grid(prj, &prj.layout.enclosures[ei]) else { continue };
        for (k, number) in c.panels.iter().enumerate() {
            crate::parts::ensure_in_project(prj, db, number);
            let r = R::from_points(p(k as f32 * cw, 0.0), p((k + 1) as f32 * cw, rows as f32 * ch));
            let Ok(id) = panel::fit::put(prj, db, ei, number, &Place::Slot(r), r.center()) else { continue };
            let data = db.parts.iter().find(|p| &p.number == number).and_then(cabinet::panel);
            match data {
                Some(d) if d.role == PanelRole::Meter => {
                    set_class(prj, ei, id, METER_PANEL);
                    // The rail of its connection room after the meters (AAR).
                    let aar = prj.layout.enclosures[ei].items.iter().find(|i| i.kind == ItemKind::Rail && i.mounted_on == id).map(|i| i.id);
                    meter_slots.push((ei, r, d.meter_places, aar));
                }
                Some(d) if d.role == PanelRole::Distribution => {
                    let e = &prj.layout.enclosures[ei];
                    let mut own: Vec<(f32, u64)> = e.items.iter().filter(|i| i.kind == ItemKind::Rail && i.mounted_on == id).map(|i| (i.y, i.id)).collect();
                    own.sort_by(|a, b| a.0.total_cmp(&b.0));
                    rails.extend(own.into_iter().map(|(_, rid)| (ei, rid)));
                }
                _ => {}
            }
        }
    }
    // The 5-pole busbar of the connection rooms before the meters (NAR) across the
    // meter panels of a cabinet: the selective main circuit breakers sit on it.
    for (ei, _, _, _) in &meter_slots {
        if prj.layout.enclosures[*ei].items.iter().any(|i| i.kind == ItemKind::Busbar) {
            continue;
        }
        let slots: Vec<R> = meter_slots.iter().filter(|(k, _, _, _)| k == ei).map(|(_, r, _, _)| *r).collect();
        let (x0, x1) = (slots.iter().map(|r| r.min.x).fold(f32::MAX, f32::min), slots.iter().map(|r| r.max.x).fold(0.0, f32::max));
        let y = slots[0].max.y - 85.0;
        crate::parts::ensure_in_project(prj, db, NAR_BUSBAR);
        let mut bar = panel::new_profile(prj, ItemKind::Busbar, NAR_BUSBAR, p(x0 + 5.0, y), p(x1 - 5.0, y));
        bar.bom_excluded = true;
        bar.class = CONNECTION_ROOM.into();
        prj.layout.enclosures[*ei].items.push(bar);
    }
    if !meter_slots.is_empty() {
        prj.layout.checks.classes.push(crate::model::panel::ClassRule { a: METER_PANEL.into(), b: CONNECTION_ROOM.into(), distance: 0.0, ignore: true });
    }
    // The meters in the order of their panels: eHZ first, then 3-point mounting.
    let mut order: Vec<&MeterPlan> = plan.meters.iter().filter(|m| m.mounting == MeterMounting::Ehz).collect();
    order.extend(plan.meters.iter().filter(|m| m.mounting == MeterMounting::ThreePoint));
    let mut meters = order.into_iter();
    let mut spd_placed = plan.surge.is_empty();
    let mut switched: Vec<String> = Vec::new();
    for (ei, r, places, aar) in meter_slots {
        for j in 0..places {
            let Some(m) = meters.next() else { break };
            let x = r.min.x + 12.0 + 118.0 * j as f32;
            // Centred on the busbar of the connection room.
            let on_bar = |prj: &Project, t: &str| r.max.y - 85.0 - panel::device_size(prj, t).map_or(90.0, |d| d.h) / 2.0;
            if !m.main_breaker_part.is_empty() {
                let t = tag(&m.function, "Q1");
                let id = panel::place_device(prj, ei, &t, p(x, on_bar(prj, &t)));
                id.inspect(|id| set_class(prj, ei, *id, CONNECTION_ROOM));
            }
            if places == 1 && !spd_placed && !m.transformer {
                let t = tag("GRID", "F1");
                let id = panel::place_device(prj, ei, &t, p(x + 118.0, on_bar(prj, &t)));
                id.inspect(|id| set_class(prj, ei, *id, CONNECTION_ROOM));
                spd_placed = true;
            }
            // The main switch after the meter on the rail of the connection room above it.
            let t = tag(&m.function, "Q2");
            if let (false, Some(rid), Some(size)) = (m.main_switch.is_empty(), aar, panel::device_size(prj, &t)) {
                let e = &prj.layout.enclosures[ei];
                if let Some((x, y)) = e.item(rid).and_then(|rail| panel::modules::next_place(e, rail, size.w).map(|x| (x, rail.center().y))) {
                    panel::place_device(prj, ei, &t, p(x, y - size.h / 2.0));
                    switched.push(t);
                }
            }
        }
    }
    // The devices of the distributions along the rails, each meter on a rail of its own.
    let mut at = 0;
    let mut list: Vec<Vec<String>> = Vec::new();
    if !spd_placed {
        list.push(vec![tag("GRID", "F1")]);
    }
    for m in &plan.meters {
        // A main switch without a rail in its connection room at the head of its
        // distribution.
        let mut tags: Vec<String> = (!m.main_switch.is_empty()).then(|| tag(&m.function, "Q2")).filter(|t| !switched.contains(t)).into_iter().collect();
        for (r, _) in m.rcds.iter().enumerate() {
            tags.push(tag(&m.function, &format!("F{}", r + 1)));
            tags.extend(m.circuits.iter().enumerate().filter(|(_, c)| c.rcd == Some(r)).map(|(i, _)| tag(&m.function, &format!("F{}", 11 + i))));
        }
        tags.extend(m.circuits.iter().enumerate().filter(|(_, c)| c.rcd.is_none()).map(|(i, _)| tag(&m.function, &format!("F{}", 11 + i))));
        list.push(tags);
    }
    for tags in list {
        for t in tags {
            let Some(size) = panel::device_size(prj, &t) else { continue };
            while at < rails.len() {
                let (ei, rid) = rails[at];
                let e = &prj.layout.enclosures[ei];
                let Some(rail) = e.item(rid) else { at += 1; continue };
                if let Some(x) = panel::modules::next_place(e, rail, size.w) {
                    let y = rail.center().y - size.h / 2.0;
                    panel::place_device(prj, ei, &t, p(x, y));
                    break;
                }
                at += 1;
            }
        }
        at += 1;
    }
}
