#![allow(unused_imports)]
use openecraft_core::netlist::queries::*;
// uses of the parents
use openecraft_core::netlist::*;
use openecraft_core::netlist::paths::LocalRoutes;
use openecraft_core::netlist::queries::NetQueries;
use openecraft_core::netlist::landing::landings;
use openecraft_core::geom::P;
use openecraft_core::device_boxes;
use openecraft_core::model::{Page, PageKind, Project, SymbolInst};
use openecraft_core::symbols::{Func, SymbolDef};
use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::sync::Arc;
// uses of the module
use openecraft_core::netlist::*;
use openecraft_core::changes::ChangeSet;
use openecraft_query::{Db, Durability, Error, Query};
use openecraft_core::geom::p;

/// What the queries give for `prj`.
fn queried(q: &mut NetQueries, prj: &Project) -> (Netlist, Netlist, Vec<Connection>) {
    q.sync(prj);
    let (nl, open) = q.netlists(prj);
    let conns = Vec::clone(&q.connections(prj, &nl, &open));
    (nl, open, conns)
}

/// What the build without queries gives.
fn legacy(prj: &Project) -> (Netlist, Netlist, Vec<Connection>) {
    let (nl, open) = (Netlist::build(prj, true), Netlist::build(prj, false));
    let conns = connections(prj, &nl, &open);
    (nl, open, conns)
}

fn assert_same(prj: &Project, q: &mut NetQueries, what: &str) {
    let (a, b) = (queried(q, prj), legacy(prj));
    assert!(a.0 == b.0, "{what}: bridged netlist");
    assert!(a.1 == b.1, "{what}: open netlist");
    assert!(a.2 == b.2, "{what}: connections");
}

fn schematic(prj: &Project) -> usize {
    prj.pages.iter().position(|p| p.kind == PageKind::Schematic && p.symbols.iter().any(|s| prj.symbol(&s.sym).is_some_and(|d| !d.pins.is_empty()))).unwrap()
}

/// An interruption point with a name of its own: nothing connects to it.
fn lonely(prj: &mut Project, page: usize) -> usize {
    let def = openecraft_core::symbols::builtin("intr").unwrap();
    let id = prj.new_id();
    prj.pages[page].symbols.push(openecraft_core::model::SymbolInst {
        id,
        sym: "intr".into(),
        pos: p(500.0, 300.0),
        label: "LONELY".into(),
        pins: def.pins.iter().map(|x| x.label.to_string()).collect(),
        ..Default::default()
    });
    prj.pages[page].symbols.len() - 1
}

#[test]
fn the_queries_give_what_the_legacy_build_gives() {
    let mut q = NetQueries::default();
    assert_same(&openecraft_core::sample::demo_project(), &mut q, "demo");
    for e in openecraft_core::sample::EXAMPLES {
        let prj = (e.build)();
        assert_same(&prj, &mut NetQueries::default(), e.key);
        // Nothing changed: nothing runs again.
        let mut q = NetQueries::default();
        queried(&mut q, &prj);
        let ran: Vec<usize> = ["page_scan", "netlist", "page_connections", "connections"].iter().map(|n| q.recomputed(n)).collect();
        queried(&mut q, &prj);
        assert_eq!(ran, ["page_scan", "netlist", "page_connections", "connections"].map(|n| q.recomputed(n)), "{}", e.key);
        assert_eq!(q.scanned(), 0);
    }
}

#[test]
fn moving_a_symbol_that_connects_to_nothing_scans_the_page_but_not_the_connections() {
    let mut prj = openecraft_core::sample::demo_project();
    let page = schematic(&prj);
    let at = lonely(&mut prj, page);
    let mut q = NetQueries::default();
    assert_same(&prj, &mut q, "before");
    let (scans, nets, conns) = (q.recomputed("page_scan"), q.recomputed("netlist"), q.recomputed("connections"));

    prj.pages[page].symbols[at].pos = p(520.0, 320.0);
    assert_same(&prj, &mut q, "moved");
    assert_eq!(q.recomputed("page_scan") - scans, 2, "the page is scanned again, for both netlists");
    assert_eq!(q.scanned(), 2);
    assert_eq!(q.recomputed("netlist") - nets, 2, "the netlists are joined again and found equal");
    assert_eq!(q.recomputed("connections"), conns, "the connections are not computed again");
}

#[test]
fn moving_a_symbol_that_connects_computes_the_connections_again() {
    let mut prj = openecraft_core::sample::demo_project();
    let page = schematic(&prj);
    let (nl, ..) = legacy(&prj);
    let wired = prj.pages[page].symbols.iter().position(|s| prj.symbol(&s.sym).is_some_and(|d| (0..d.pins.len()).any(|i| nl.pin_net.get(&(s.id, i)).is_some_and(|&n| nl.nets[n].pins.len() > 1)))).unwrap();
    let mut q = NetQueries::default();
    assert_same(&prj, &mut q, "before");
    let conns = q.recomputed("connections");
    prj.pages[page].symbols[wired].pos = prj.pages[page].symbols[wired].pos + p(0.0, 7.0);
    assert_same(&prj, &mut q, "moved");
    assert_eq!(q.recomputed("connections"), conns + 1);
}

#[test]
fn symbols_sharing_an_id_on_two_pages_are_told_apart() {
    let mut prj = openecraft_core::sample::demo_project();
    let page = schematic(&prj);
    let (nl, ..) = legacy(&prj);
    let wired = prj.pages[page].symbols.iter().position(|s| prj.symbol(&s.sym).is_some_and(|d| (0..d.pins.len()).any(|i| nl.pin_net.get(&(s.id, i)).is_some_and(|&n| nl.nets[n].pins.len() > 1)))).unwrap();
    let later = (page + 1..prj.pages.len()).find(|&i| prj.pages[i].kind == PageKind::Schematic).expect("a later schematic page");
    let at = lonely(&mut prj, later);
    prj.pages[later].symbols[at].id = prj.pages[page].symbols[wired].id;
    let mut q = NetQueries::default();
    assert_same(&prj, &mut q, "before");
    let conns = q.recomputed("connections");
    prj.pages[page].symbols[wired].pos = prj.pages[page].symbols[wired].pos + p(0.0, 7.0);
    assert_same(&prj, &mut q, "moved");
    assert_eq!(q.recomputed("connections"), conns + 1);
}

#[test]
fn a_copy_of_the_queries_keeps_the_scans() {
    let prj = openecraft_core::sample::demo_project();
    let mut q = NetQueries::default();
    queried(&mut q, &prj);
    let mut copy = q.clone();
    let scans = copy.recomputed("page_scan");
    assert_same(&prj, &mut copy, "copy");
    assert_eq!(copy.recomputed("page_scan"), scans);
}

#[test]
fn every_symbol_moved_alone_gives_what_the_legacy_build_gives() {
    let mut prj = openecraft_core::sample::demo_project();
    let mut q = NetQueries::default();
    assert_same(&prj, &mut q, "demo");
    for page in 0..prj.pages.len().min(6) {
        for s in 0..prj.pages[page].symbols.len() {
            let before = prj.pages[page].symbols[s].pos;
            prj.pages[page].symbols[s].pos = before + p(10.0, 0.0);
            assert_same(&prj, &mut q, "moved");
            prj.pages[page].symbols[s].pos = before;
        }
    }
    assert_same(&prj, &mut q, "restored");
}

#[test]
fn a_change_of_the_rest_of_the_project_leaves_the_scans_alone() {
    let mut prj = openecraft_core::sample::demo_project();
    let mut q = NetQueries::default();
    assert_same(&prj, &mut q, "before");
    prj.wire_defaults.color.push_str("BU");
    assert_same(&prj, &mut q, "after");
    assert_eq!(q.scanned(), 0);
    assert!(q.recomputed("connections") >= 2);
}

#[test]
fn removed_and_reordered_pages_and_repeated_ids_follow() {
    let mut prj = openecraft_core::sample::demo_project();
    let mut q = NetQueries::default();
    assert_same(&prj, &mut q, "before");
    let gone = prj.pages.iter().position(|p| p.kind == PageKind::Schematic).unwrap();
    let copy = prj.pages[gone].clone();
    prj.pages.swap(0, gone);
    assert_same(&prj, &mut q, "reordered");
    // A page of the same id twice (an old file) is two pages.
    prj.pages.push(copy);
    assert_same(&prj, &mut q, "repeated id");
    prj.pages.remove(gone);
    assert_same(&prj, &mut q, "removed");
}

#[test]
fn a_changed_symbol_library_scans_every_page_again() {
    let mut prj = openecraft_core::sample::demo_project();
    let mut q = NetQueries::default();
    assert_same(&prj, &mut q, "before");
    prj.symbols.push(openecraft_core::symlib::UserSymbol { key: "user:extra".into(), ..Default::default() });
    assert_same(&prj, &mut q, "library");
    assert_eq!(q.scanned(), 2 * prj.pages.iter().filter(|p| p.kind == PageKind::Schematic).count());
}

#[test]
fn a_project_without_its_pages_is_the_project_with_none() {
    let prj = openecraft_core::sample::demo_project();
    let mut bare = prj.clone();
    bare.pages.clear();
    assert!(prj.without_pages() == bare);
}

/// `cargo test -p openecraft-core --release bench_edit -- --ignored --nocapture`
#[test]
#[ignore = "timing, run by hand"]
fn bench_edit_against_the_legacy_build() {
    use std::time::Instant;
    let mut prj = openecraft_core::sample::bench_project(200, 1);
    let page = schematic(&prj);
    let at = lonely(&mut prj, page);
    let mut q = NetQueries::default();
    let t = Instant::now();
    queried(&mut q, &prj);
    println!("queries, cold: {:?}", t.elapsed());
    let t = Instant::now();
    legacy(&prj);
    println!("legacy, cold: {:?}", t.elapsed());
    prj.pages[page].symbols[at].pos = p(520.0, 320.0);
    let t = Instant::now();
    queried(&mut q, &prj);
    println!("queries, unconnected move: {:?}", t.elapsed());
    let wired = prj.pages[page].symbols.iter().position(|s| s.id != prj.pages[page].symbols[at].id).unwrap();
    prj.pages[page].symbols[wired].pos = prj.pages[page].symbols[wired].pos + p(0.0, 7.0);
    let t = Instant::now();
    queried(&mut q, &prj);
    println!("queries, other move: {:?}", t.elapsed());
    let t = Instant::now();
    legacy(&prj);
    println!("legacy, any edit (no warm scans): {:?}", t.elapsed());
}

/// What a database that saw only `prj` holds.
fn fresh_entries(prj: &Project) -> (usize, usize) {
    let mut q = NetQueries::default();
    queried(&mut q, prj);
    q.entries()
}

#[test]
fn removed_pages_take_their_inputs_and_results_along() {
    let mut prj = openecraft_core::sample::bench_project(40, 1);
    let mut q = NetQueries::default();
    assert_same(&prj, &mut q, "before");
    let before = q.entries();
    prj.pages.drain(5..25);
    assert_same(&prj, &mut q, "removed");
    assert!(q.entries().0 < before.0 && q.entries().1 < before.1);
    assert_eq!(q.entries(), fresh_entries(&prj));
}

#[test]
fn a_page_that_comes_back_under_its_key_is_scanned_from_its_new_content() {
    let mut prj = openecraft_core::sample::demo_project();
    let mut q = NetQueries::default();
    assert_same(&prj, &mut q, "before");
    let at = schematic(&prj);
    let page = prj.pages.remove(at);
    assert_same(&prj, &mut q, "removed");
    // Another page's content under the removed page's id.
    let other = prj.pages.iter().rposition(|p| p.kind == PageKind::Schematic && p.symbols.len() != page.symbols.len()).unwrap();
    let mut back = prj.pages[other].clone();
    back.id = page.id;
    prj.pages.insert(at, back);
    assert_same(&prj, &mut q, "back with other content");
    assert_eq!(q.scanned(), 2);
    assert_eq!(q.entries(), fresh_entries(&prj));
}

#[test]
fn a_project_replaced_by_a_smaller_one_keeps_nothing_of_the_old_pages() {
    let mut q = NetQueries::default();
    assert_same(&openecraft_core::sample::bench_project(40, 1), &mut q, "large");
    let small = openecraft_core::sample::bench_project(8, 2);
    assert_same(&small, &mut q, "small");
    assert_eq!(q.entries(), fresh_entries(&small));
}

/// Entries of the netlist and index databases before and after 500 of 2000 pages are
/// removed: `cargo test -p openecraft-analysis --release --test it bench_evict -- --ignored --nocapture`
#[test]
#[ignore = "large project, run by hand in release"]
fn bench_evict_removed_pages() {
    let mut prj = openecraft_core::sample::bench_project(2000, 1);
    let mut q = NetQueries::default();
    let mut idx = openecraft_core::index::query::IndexDb::default();
    queried(&mut q, &prj);
    idx.build(&prj);
    println!("2000 pages: netlist (inputs, results) {:?}, index {:?}", q.entries(), idx.entries());
    prj.pages.drain(1000..1500);
    let t = std::time::Instant::now();
    q.sync(&prj);
    println!("netlist sync (the eviction) after removing 500: {:?}", t.elapsed());
    let t = std::time::Instant::now();
    queried(&mut q, &prj);
    println!("netlist queries after removing 500: {:?}", t.elapsed());
    let t = std::time::Instant::now();
    fresh_entries(&prj);
    println!("netlist queries of a fresh database of 1500 pages: {:?}", t.elapsed());
    let t = std::time::Instant::now();
    idx.build(&prj);
    println!("index build after removing 500: {:?}", t.elapsed());
    println!("1500 pages: netlist {:?}, index {:?}", q.entries(), idx.entries());
    assert_eq!(q.entries(), fresh_entries(&prj));
}

fn keys(prj: &Project) -> Vec<ConnectionKey> {
    let mut keys: Vec<ConnectionKey> = legacy(prj).2.iter().map(|c| c.key).collect();
    keys.sort();
    keys
}

/// A connection of one wire on one page between two connection points of devices.
fn single(prj: &Project) -> Connection {
    legacy(prj).2.into_iter().find(|c| c.cable.is_empty() && c.a.page == c.b.page && c.wires.len() == 1).expect("a single wire in the demo")
}

#[test]
fn a_connection_keeps_its_key_through_edits_that_leave_its_ends_alone() {
    let prj = openecraft_core::sample::demo_project();
    let before = keys(&prj);
    let c = single(&prj);
    assert_eq!(c.key, connection_key(&prj, c.b, c.a), "the key does not depend on the order of the ends");
    assert_eq!(openecraft_core::analysis::Analysis::build(&prj).connection(&c.key), Some(&c));

    let mut edited = prj.clone();
    edited.info.description = "unrelated".into();
    assert_eq!(keys(&edited), before, "an unrelated edit");

    let mut reordered = prj.clone();
    reordered.pages.reverse();
    let moved = legacy(&reordered).2.into_iter().find(|x| x.key == c.key).expect("the connection after a page reorder");
    assert_eq!(moved.wires.iter().map(|w| w.1).collect::<Vec<_>>(), c.wires.iter().map(|w| w.1).collect::<Vec<_>>());

    let reloaded = Project::read_json(&prj.to_json()).unwrap();
    assert_eq!(keys(&reloaded), before, "a save and reload");

    let mut exchanged = prj.clone();
    let (from, to) = (pin_designation(&prj, c.a), pin_designation(&prj, c.b));
    ends::exchange(&mut exchanged, &from, &to).unwrap();
    let swapped = legacy(&exchanged).2.into_iter().find(|x| x.key == c.key).expect("the connection after exchanging its ends");
    assert_eq!((swapped.a, swapped.b), (c.b, c.a), "the ends are exchanged, the key stays");
}

/// The world place of pin `pin` of the symbol `sym` on the first page.
fn pin_at(prj: &Project, sym: usize, pin: usize) -> P {
    let s = &prj.pages[0].symbols[sym];
    prj.symbol(&s.sym).unwrap().pin_world(pin, s.pos, s.rot, s.mirror)
}

/// Two coils (10, 11) and a wire (20) from the second connection point of the one to the first of the other.
fn two_coils() -> Project {
    let mut prj = Project::default();
    for (id, tag, x) in [(10, "-K1", 40.0), (11, "-K2", 120.0)] {
        let def = openecraft_core::symbols::builtin("coil").unwrap();
        let pins = def.pins.iter().map(|x| x.label.to_string()).collect();
        prj.pages[0].symbols.push(SymbolInst { id, sym: "coil".into(), pos: p(x, 100.0), tag: tag.into(), pins, ..Default::default() });
    }
    let (from, to) = (pin_at(&prj, 0, 1), pin_at(&prj, 1, 0));
    prj.pages[0].wires.push(openecraft_core::model::Wire { id: 20, a: from, b: to, ..Default::default() });
    prj
}

#[test]
fn a_key_follows_the_connection_points_through_the_queries() {
    use openecraft_core::model::Wire;
    let prj = two_coils();
    let mut q = NetQueries::default();
    let mut of = |prj: &Project, what: &str| -> Vec<String> {
        assert_same(prj, &mut q, what);
        legacy(prj).2.iter().map(|c| c.key.to_string()).collect()
    };
    assert_eq!(of(&prj, "as drawn"), ["10:1-11:0"]);

    let mut renamed = prj.clone();
    renamed.pages[0].symbols[0].tag = "-K9".into();
    assert_eq!(of(&renamed, "a renamed device"), ["10:1-11:0"]);

    let mut moved = prj.clone();
    moved.pages[0].symbols[0].pos = p(60.0, 140.0);
    let (from, to) = (pin_at(&moved, 0, 1), pin_at(&moved, 1, 0));
    let corner = p(90.0, 60.0);
    moved.pages[0].wires = vec![Wire { id: 20, a: from, b: corner, ..Default::default() }, Wire { id: 21, a: corner, b: to, ..Default::default() }];
    assert_eq!(of(&moved, "a moved device, its wire around a corner"), ["10:1-11:0"]);

    // The copy of a page has symbols, and so connections, of its own.
    let mut copied = prj.clone();
    copied.next_id = 100;
    openecraft_core::transfer::duplicate_pages(&mut copied, &[0], None).unwrap();
    let keys = of(&copied, "a copy of the page");
    assert_eq!(keys.len(), 2);
    assert!(keys.contains(&"10:1-11:0".to_string()) && keys[0] != keys[1], "{keys:?}");

    // The points of a net without drawn routes are chained in their order on the page: a device between two others
    // ends their connection.
    let mut three = prj.clone();
    three.pages[0].symbols.push(SymbolInst { id: 12, tag: "-K3".into(), pos: p(80.0, 100.0), ..prj.pages[0].symbols[0].clone() });
    let (a, b) = (pin_at(&three, 2, 0), pin_at(&three, 1, 0));
    three.pages[0].wires.push(Wire { id: 22, a, b, ..Default::default() });
    assert_eq!(of(&three, "a third device in the net"), ["10:1-12:0", "11:0-12:0"]);

    assert_eq!(of(&prj, "the edits taken back"), ["10:1-11:0"]);
}

#[test]
fn reconnecting_an_end_gives_another_key() {
    let mut prj = two_coils();
    let before = legacy(&prj).2;
    assert_eq!(before.len(), 1);
    assert_eq!(before[0].key, ConnectionKey::new((10, 1), (11, 0)));
    prj.pages[0].wires[0].b = pin_at(&prj, 1, 1);
    let after = legacy(&prj).2;
    assert_eq!(after.len(), 1);
    assert_eq!(after[0].key, ConnectionKey::new((10, 1), (11, 1)), "the far end moved to the other connection point");
}

#[test]
fn a_flag_of_a_page_type_reaches_the_incremental_netlist_without_a_page_edit() {
    use openecraft_core::changes::ChangeSet;
    use openecraft_core::engine::Patch;
    use openecraft_core::model::page_types::PageType;
    let mut prj = openecraft_core::sample::demo_project();
    let i = prj.pages.iter().position(|pg| pg.kind == PageKind::Schematic && !pg.symbols.is_empty()).unwrap();
    prj.page_types.push(PageType { key: "draft".into(), base: "schematic".into(), analysed: true, ..Default::default() });
    prj.pages[i].type_key = "draft".into();
    let mut q = NetQueries::default();
    let before = queried(&mut q, &prj).0;
    let on_page = |nl: &Netlist| nl.nets.iter().filter(|n| n.pins.iter().any(|p| p.page == i)).count();
    assert!(on_page(&before) > 0);
    let mut off = prj.clone();
    off.page_types[0].analysed = false;
    let changes = ChangeSet::of_patch(&Patch::between(&prj, &off).unwrap());
    q.sync_changed(&off, Some(&changes));
    let (nl, _) = q.netlists(&off);
    assert_eq!(on_page(&nl), 0, "the page left the netlist");
    assert_eq!(nl.nets.len(), Netlist::build(&off, false).nets.len());
    // Back again, as an undo does.
    let changes = ChangeSet::of_patch(&Patch::between(&off, &prj).unwrap());
    q.sync_changed(&prj, Some(&changes));
    assert_eq!(on_page(&q.netlists(&prj).0), on_page(&before));
}
