use openecraft_core::conndef::{self, Index};
use openecraft_core::model::*;
use openecraft_core::netlist::{connections, Netlist};
use openecraft_core::sample::{demo_project, EXAMPLES};
use openecraft_core::wirenum;

/// The demo and every example project, with an adopted point on the label wire of each
/// numbered connection, applied.
fn with_points() -> Vec<(&'static str, Project)> {
    let mut v: Vec<(&str, Project)> = vec![("demo", demo_project())];
    v.extend(EXAMPLES.iter().map(|e| (e.key, (e.build)())));
    for (_, prj) in &mut v {
        let open = Netlist::build(prj, false);
        let mut placed = Vec::new();
        for unit in wirenum::units(prj, &open).iter().filter(|u| !u.pins.is_empty()) {
            let Some(&(pi, _)) = unit.wires.first() else { continue };
            let Some(w) = wirenum::label_wire(&prj.pages[pi], pi, unit) else { continue };
            placed.push((pi, conndef::adopt(prj, &open, pi, w.point_at(0.5))));
        }
        for (pi, mut cd) in placed {
            cd.id = prj.new_id();
            prj.pages[pi].conn_defs.push(cd);
        }
        conndef::apply_all(prj);
    }
    v
}

/// Decision 8 of plan 2.20: once the points are applied, reading them gives what the
/// wires give.
#[test]
fn reading_the_points_equals_reading_the_wires_in_every_sample() {
    let mut placed = 0;
    for (key, prj) in with_points() {
        let mut bare = prj.clone();
        bare.pages.iter_mut().for_each(|pg| pg.conn_defs.clear());
        let (nl, open) = (Netlist::build(&prj, true), Netlist::build(&prj, false));
        placed += prj.pages.iter().map(|pg| pg.conn_defs.len()).sum::<usize>();
        assert_eq!(connections(&prj, &nl, &open), connections(&bare, &nl, &open), "{key}: connections");
        let index = Index::all(&prj);
        for unit in wirenum::units(&prj, &open) {
            let number = wirenum::number_of(&bare, &unit);
            assert_eq!(wirenum::number_of(&prj, &unit), number, "{key}: number of {:?}", unit.wires);
            let given = conndef::values_of(&conndef::definition_points_of(&index, &unit.wires)).number;
            assert!(given.text.is_empty() || given.text == number, "{key}: point {given:?} on {number}");
        }
    }
    assert!(placed > 100, "{placed} points");
}
