use openecraft_core::ops;
use openecraft_core::symbols::DEVICE_POINT;
use openecraft_analysis::{builtin_analysis, checks};
use openecraft_core::device_boxes::*;
use openecraft_core::geom::p;
use openecraft_core::model::*;
use openecraft_core::netlist::pin_designation;
use openecraft_core::index::Index;
use openecraft_core::netlist::Netlist;
use std::collections::BTreeSet;

/// A box -A1 from (40, 40) to (80, 64) with the points 1 and 2 on its top edge and
/// L on its bottom edge.
fn setup() -> (Project, u64, [u64; 3]) {
    let mut prj = Project::default();
    let b = add_box(&mut prj, 0, p(40.0, 40.0), p(80.0, 64.0), "", "Power supply").unwrap();
    let p1 = place_point(&mut prj, 0, p(48.0, 40.0), 0, "", "").unwrap();
    let p2 = place_point(&mut prj, 0, p(56.0, 40.0), 0, "", "").unwrap();
    let l = place_point(&mut prj, 0, p(48.0, 64.0), 2, "", "L").unwrap();
    (prj, b, [p1, p2, l])
}

fn sym(prj: &Project, id: u64) -> &SymbolInst {
    prj.pages.iter().flat_map(|pg| pg.symbols.iter()).find(|s| s.id == id).unwrap()
}

/// The device of `setup` and an empty second page.
fn with_second_page() -> Project {
    let (mut prj, _, _) = setup();
    let id = prj.new_id();
    let mut pg = Page::default();
    pg.id = id;
    prj.pages.push(pg);
    prj
}

fn continuing(prj: &mut Project, role: DeviceBoxRole) -> u64 {
    let b = add_box(prj, 1, p(40.0, 40.0), p(80.0, 64.0), "-A1", "").unwrap();
    set_role(prj, 1, b, role).unwrap();
    b
}

fn messages(prj: &Project) -> Vec<String> {
    checks::check(prj, &Index::build(prj), &Netlist::build(prj, true)).iter().map(|i| i.message().to_string()).collect()
}

#[test]
fn repeated_designations_of_a_device_are_reported() {
    let (mut prj, _, _) = setup();
    let issues = |prj: &Project| {
        let an = builtin_analysis(prj);
        checks::check(prj, &an.index, &an.netlist).iter().map(|i| i.message()).collect::<Vec<_>>()
    };
    assert!(!issues(&prj).iter().any(|m| m.contains("more than once")), "{:?}", issues(&prj));
    place_point(&mut prj, 0, p(64.0, 64.0), 2, "", "L").unwrap();
    assert!(issues(&prj).iter().any(|m| m == "-A1: designation 'L' used more than once"), "{:?}", issues(&prj));
}

#[test]
fn an_extension_adds_connection_points_without_a_second_device() {
    let mut prj = with_second_page();
    continuing(&mut prj, DeviceBoxRole::Extension);
    let x = place_point(&mut prj, 1, p(48.0, 40.0), 0, "", "").unwrap();
    assert_eq!((sym(&prj, x).tag.as_str(), sym(&prj, x).pins[0].as_str()), ("-A1", "3"));
    assert_eq!(device_pins(&prj, "-A1"), ["1", "2", "L", "3"]);
    let found = messages(&prj);
    assert!(!found.iter().any(|m| m.contains("main function placed") || m.contains("more than once")), "{found:?}");
    place_point(&mut prj, 1, p(56.0, 40.0), 0, "", "L").unwrap();
    assert!(messages(&prj).iter().any(|m| m == "-A1: designation 'L' used more than once"));
}

#[test]
fn a_view_connects_the_points_it_shows_and_lists_them_once() {
    for explicit in [false, true] {
        let mut prj = with_second_page();
        if explicit {
            prj.pages[1].values.insert("page.explicit_wire_junctions".into(), "true".into());
        }
        let v = continuing(&mut prj, DeviceBoxRole::View);
        show_pins(&mut prj, 1, v, &["L".to_string()]).unwrap();
        let point = points_of(&prj, &prj.pages[1], v)[0];
        let far = sym(&prj, point).pos + p(40.0, -20.0);
        let other = place_point(&mut prj, 1, far, 2, "-A9", "1").unwrap();
        let def = prj.symbol(DEVICE_POINT).unwrap();
        let end = |s: &SymbolInst| def.pin_world(0, s.pos, s.rot, s.mirror);
        let (a, b) = (end(sym(&prj, point)), end(sym(&prj, other)));
        let id = prj.new_id();
        prj.pages[1].wires.push(Wire { id, a, b, ..Default::default() });
        let (bridged, open) = (Netlist::build(&prj, true), Netlist::build(&prj, false));
        let net = &bridged.nets[bridged.pin_net[&(point, 0)]];
        let mut pins: Vec<String> = net.pins.iter().map(|&q| pin_designation(&prj, q)).collect();
        pins.sort();
        assert_eq!(pins, ["-A1:L", "-A9:1"]);
        assert_eq!(net.view_pins.len(), 1);
        let source = prj.pages[0].symbols.iter().find(|s| s.pins.first().is_some_and(|d| d == "L")).unwrap().id;
        assert!(!bridged.unconnected.iter().any(|u| u.1 == source), "wired through the view");
        let connections = openecraft_core::netlist::connections(&prj, &bridged, &open);
        let pairs: Vec<[String; 2]> = connections.iter().map(|c| [pin_designation(&prj, c.a), pin_designation(&prj, c.b)]).collect();
        assert_eq!(pairs, [["-A1:L", "-A9:1"]], "explicit: {explicit}");
        assert_eq!(device_pins(&prj, "-A1"), ["1", "2", "L"], "a view adds nothing");
        assert!(!messages(&prj).iter().any(|m| m.contains("-A1:") && (m.contains("main function placed") || m.contains("more than once"))));
    }
}

#[test]
fn views_only_show_points_the_device_has() {
    let mut prj = with_second_page();
    let v = continuing(&mut prj, DeviceBoxRole::View);
    assert!(show_pins(&mut prj, 1, v, &["X9".to_string()]).is_err());
    let unknown = place_point(&mut prj, 1, p(48.0, 40.0), 0, "", "X9").unwrap();
    assert!(messages(&prj).iter().any(|m| m == "-A1: device box shows connection point 'X9' that the device does not have"));
    ops::delete(&mut prj.pages[1], &BTreeSet::from([unknown]));
    // Without a designation the next point not shown yet is taken, on the top edge.
    let first = place_point(&mut prj, 1, p(48.0, 40.0), 0, "", "").unwrap();
    assert_eq!(sym(&prj, first).pins[0], "1");
    let second = place_point(&mut prj, 1, p(56.0, 40.0), 0, "", "").unwrap();
    assert_eq!(sym(&prj, second).pins[0], "2");
    show_pins(&mut prj, 1, v, &["L".to_string(), "2".to_string()]).unwrap();
    let shown = shown_pins(&prj, &prj.pages[1], v);
    assert!(shown.contains(&"L".to_string()) && shown.contains(&"2".to_string()) && !shown.contains(&"1".to_string()), "{shown:?}");
}

#[test]
fn a_continuing_box_without_its_device_is_reported() {
    let mut prj = Project::default();
    let b = add_box(&mut prj, 0, p(40.0, 40.0), p(80.0, 64.0), "-A5", "").unwrap();
    set_role(&mut prj, 0, b, DeviceBoxRole::Extension).unwrap();
    assert!(messages(&prj).iter().any(|m| m == "-A5: device box extends or shows a device that is not placed"));
}

