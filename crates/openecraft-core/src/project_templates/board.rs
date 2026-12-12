//! The bundled distribution board template: a small board of IEC 61439-3 built into
//! its enclosure, with the supply, an incoming fuse, three outgoing circuits on
//! terminals and the ratings of the assembly, so that the short-circuit, cooling and
//! assembly checks and reports have something to show.

use crate::geom::p;
use crate::model::panel::{AssemblyRatings, ItemKind, Separation};
use crate::model::*;
use crate::panel;
use crate::sample::{number_wires, Pg};
use openecraft_i18n::{tr, tr_const};

/// The enclosure of the board.
const ENCLOSURE: &str = "+DB1";

/// An outgoing circuit: its protective device, the cross-section behind it and its load
/// in the field.
struct Feeder {
    tag: &'static str,
    part: &'static str,
    poles: u8,
    text: &'static str,
    cross_section: &'static str,
    load: &'static str,
    load_tag: &'static str,
    load_text: &'static str,
}

const FEEDERS: [Feeder; 3] = [
    Feeder { tag: "-Q2", part: "GEN.MCB-3P-C16", poles: 3, text: tr_const!("Fan"), cross_section: "2.5 mm²", load: "motor3", load_tag: "+FLD-M1", load_text: tr_const!("Fan\n5.5 kW") },
    Feeder { tag: "-F3", part: "GEN.MCB-1P-B10", poles: 1, text: tr_const!("Socket outlets workshop"), cross_section: "1.5 mm²", load: "socket", load_tag: "+FLD-X2", load_text: tr_const!("Socket outlets workshop") },
    Feeder { tag: "-F4", part: "GEN.MCB-1P-C6", poles: 1, text: tr_const!("Socket outlets office"), cross_section: "1.5 mm²", load: "socket", load_tag: "+FLD-X3", load_text: tr_const!("Socket outlets office") },
];
/// The incoming fuse.
const INCOMING: (&str, &str) = ("-F1", "GEN.FUSE-3P-10X38-32A");
/// The conductors of the supply and the busbar.
const MAINS: &str = "6 mm²";

/// The wires drawn on the page since `from` get the cross-section `cs`.
fn cross_section(g: &mut Pg, from: usize, cs: &str) {
    for w in g.prj.pages[g.page].wires.iter_mut().skip(from) {
        w.cross_section = cs.into();
    }
}

fn wires(g: &Pg) -> usize {
    g.prj.pages[g.page].wires.len()
}

/// The supply on page `supply`, the outgoing circuits with their loads on page
/// `outgoing`, the parts, the enclosure with the devices and the ratings.
pub(super) fn build(prj: &mut Project, supply: usize, outgoing: usize) {
    prj.electrical.supply.voltage = 400.0;
    prj.electrical.supply.frequency = 50.0;
    prj.electrical.supply.ik_max = 6.0;
    for d in prj.potentials.iter_mut().filter(|d| ["L1", "L2", "L3"].contains(&d.name.as_str())) {
        d.cross_section = MAINS.into();
    }
    // The supply: L1, L2, L3, N, PE to the incoming fuse, the busbar to the next page.
    let mut g = Pg { prj: &mut *prj, page: supply };
    for (x, key) in [(60.0, "pot_l1"), (68.0, "pot_l2"), (76.0, "pot_l3"), (84.0, "pot_n"), (92.0, "pot_pe")] {
        g.sym(key, x, 20.0, 0, "", "", "");
    }
    g.sym("fuse3", 60.0, 60.0, 0, INCOMING.0, "", tr("Incoming"));
    for (x, name) in [(60.0, "L1"), (68.0, "L2"), (76.0, "L3")] {
        g.w(x, 24.0, x, 56.0);
        let from = wires(&g);
        g.w(x, 64.0, x, 100.0);
        cross_section(&mut g, from, MAINS);
        // Their texts along the conductors: beside them they run into the next point.
        g.sym("intr", x, 100.0, 0, "", &format!("DB-{name}"), "").along();
    }
    for (x, name) in [(84.0, "N"), (92.0, "PE")] {
        g.w(x, 24.0, x, 100.0);
        g.sym("intr", x, 100.0, 0, "", &format!("DB-{name}"), "").along();
    }
    g.text(110.0, 30.0, tr("3/N/PE AC 400 V 50 Hz, TN-S"), 2.5);

    // The busbar: each conductor to its last tap.
    let mut g = Pg { prj: &mut *prj, page: outgoing };
    for (i, (name, end)) in [("L1", 60.0), ("L2", 140.0), ("L3", 220.0), ("N", 228.0), ("PE", 236.0)].into_iter().enumerate() {
        let y = 24.0 + 8.0 * i as f32;
        g.sym("intr", 20.0, y, 1, "", &format!("DB-{name}"), "");
        let from = wires(&g);
        g.w(20.0, y, end, y);
        if i < 3 {
            cross_section(&mut g, from, MAINS);
        }
    }
    let mut terminal = 0;
    for (k, f) in FEEDERS.iter().enumerate() {
        let (poles, cs) = (f.poles, f.cross_section);
        let x = 60.0 + 80.0 * k as f32;
        let phases: Vec<f32> = (0..poles).map(|i| x + 8.0 * f32::from(i)).collect();
        g.sym(if poles == 3 { "cb3" } else { "cb1" }, x, 80.0, 0, f.tag, "", tr(f.text));
        // The single-phase circuits on L2 and L3.
        for (i, &px) in phases.iter().enumerate() {
            let rail = if poles == 3 { 24.0 + 8.0 * i as f32 } else { 24.0 + 8.0 * k as f32 };
            let from = wires(&g);
            g.w(px, rail, px, 76.0);
            cross_section(&mut g, from, MAINS);
            let from = wires(&g);
            g.w(px, 84.0, px, 116.0);
            cross_section(&mut g, from, cs);
        }
        let mut ends = phases.clone();
        for &px in &phases {
            terminal += 1;
            g.sym("term", px, 120.0, 0, "-X1", &terminal.to_string(), "");
        }
        let mut side = x + 8.0 * f32::from(poles);
        if poles == 1 {
            terminal += 1;
            g.w(side, 48.0, side, 116.0).sym("term", side, 120.0, 0, "-X1", &terminal.to_string(), "");
            ends.push(side);
            side += 8.0;
        }
        g.w(side, 56.0, side, 116.0).sym("term_pe", side, 120.0, 0, "-X1", &format!("PE{}", k + 1), "");
        ends.push(side);
        for (i, &px) in ends.iter().enumerate() {
            let from = wires(&g);
            g.w(px, 124.0, px, 168.0);
            if i < phases.len() {
                cross_section(&mut g, from, cs);
            }
        }
        g.sym(f.load, x, 172.0, 0, f.load_tag, "", tr(f.load_text));
    }
    let mut parts: Vec<(&str, Vec<(&str, u32)>)> = FEEDERS.iter().map(|f| (f.tag, vec![(f.part, 1)])).collect();
    parts.push((INCOMING.0, vec![(INCOMING.1, 1)]));
    parts.push(("-X1", vec![("GEN.TB-2.5", 5), ("GEN.TB-N-2.5", 2), ("GEN.TB-PE-2.5", 3)]));
    let db = crate::parts::PartsDb::default();
    for (tag, list) in parts {
        for (part, _) in &list {
            crate::parts::ensure_in_project(prj, &db, part);
        }
        let parts = list.into_iter().map(|(number, count)| PartRef { number: number.into(), count, total: false }).collect();
        prj.devices.insert(format!("{ENCLOSURE}{tag}"), DeviceData { parts, ..Default::default() });
    }
    number_wires(prj);
    layout(prj, &db);
}

/// The enclosure: the devices on two mounting rails between cable ducts, the ratings
/// of the board.
fn layout(prj: &mut Project, db: &crate::parts::PartsDb) {
    for part in [panel::ENCLOSURE_PART, panel::RAIL_PART, panel::DUCT_PART] {
        crate::parts::ensure_in_project(prj, db, part);
    }
    let mut e = panel::new_enclosure(prj, panel::ENCLOSURE_PART, ENCLOSURE);
    e.ratings = AssemblyRatings { current: 32.0, icc: 10.0, icc_protection: 32.0, ip: "IP41".into(), ..Default::default() };
    e.separation = Some(Separation::Form1);
    let id = e.id;
    prj.layout.enclosures.push(e);
    let ei = prj.layout.enclosures.len() - 1;
    let ducts = [((0.0, 20.0), (550.0, 20.0)), ((0.0, 730.0), (550.0, 730.0)), ((20.0, 40.0), (20.0, 710.0)), ((530.0, 40.0), (530.0, 710.0)), ((40.0, 270.0), (510.0, 270.0)), ((40.0, 500.0), (510.0, 500.0))];
    for (a, b) in ducts {
        let item = panel::new_profile(prj, ItemKind::Duct, panel::DUCT_PART, p(a.0, a.1), p(b.0, b.1));
        prj.layout.enclosures[ei].items.push(item);
    }
    for y in [145.0, 385.0, 615.0] {
        let item = panel::new_profile(prj, ItemKind::Rail, panel::RAIL_PART, p(60.0, y), p(490.0, y));
        prj.layout.enclosures[ei].items.push(item);
    }
    let mut x = 70.0;
    for tag in [INCOMING.0, FEEDERS[0].tag, FEEDERS[1].tag, FEEDERS[2].tag] {
        let tag = format!("{ENCLOSURE}{tag}");
        let (w, h) = panel::device_size(prj, &tag).map_or((18.0, 90.0), |d| (d.w, d.h));
        panel::place_device(prj, ei, &tag, p(x, 145.0 - h / 2.0));
        x += w + 10.0;
    }
    panel::place_device(prj, ei, &format!("{ENCLOSURE}-X1"), p(70.0, 385.0 - 25.0));
    let page = prj.pages.len();
    let pid = prj.new_id();
    prj.pages.push(Page::new(pid, &(page + 1).to_string(), &format!("{} {ENCLOSURE}", tr("Mounting layout")), PageKind::Mounting(id)));
}
