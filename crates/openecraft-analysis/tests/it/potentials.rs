use openecraft_core::potentials::*;
use openecraft_core::geom::p;
use openecraft_core::issue::Severity;

use openecraft_core::model::*;

fn sym(prj: &mut Project, key: &str, x: f32, y: f32, tag: &str, label: &str) {
    let def = prj.symbol(key).unwrap();
    let id = prj.new_id();
    prj.pages[0].symbols.push(SymbolInst {
        id,
        sym: key.into(),
        pos: p(x, y),
        tag: tag.into(),
        label: label.into(),
        pins: def.pins.iter().map(|x| x.label.to_string()).collect(),
        ..Default::default()
    });
}

fn wire(prj: &mut Project, x1: f32, y1: f32, x2: f32, y2: f32) -> u64 {
    let id = prj.new_id();
    prj.pages[0].wires.push(Wire { id, a: p(x1, y1), b: p(x2, y2), ..Default::default() });
    id
}

fn wire_mut(prj: &mut Project, id: u64) -> &mut Wire {
    prj.pages[0].wires.iter_mut().find(|w| w.id == id).unwrap()
}

/// `name` potential at (100, 100) with a wire down to a terminal -X1:1 and a wire
/// from the terminal on to (100, 140); returns (wire to the terminal, wire behind it).
fn feed(prj: &mut Project, key: &str, name: &str) -> (u64, u64) {
    sym(prj, key, 100.0, 96.0, "", name);
    let w1 = wire(prj, 100.0, 100.0, 100.0, 116.0);
    sym(prj, "term", 100.0, 120.0, "-X1", "1");
    let w2 = wire(prj, 100.0, 124.0, 100.0, 140.0);
    (w1, w2)
}

fn messages(prj: &Project) -> Vec<(Severity, String)> {
    openecraft_analysis::checked_analysis(prj).issues.into_iter().map(|i| (i.severity, i.message())).collect()
}

#[test]
fn check_reports_differences_and_missing_definitions() {
    let mut prj = Project::new_default();
    let (w1, _) = feed(&mut prj, "pot_l1", "L1");
    wire_mut(&mut prj, w1).color = "BN".into();
    wire_mut(&mut prj, w1).cross_section = "2,5 mm²".into();
    sym(&mut prj, "pot", 200.0, 96.0, "", "P7");
    prj.potentials.push(PotentialDef { name: "N".into(), ..Default::default() });
    let m = messages(&prj);
    assert!(m.iter().any(|(s, m)| *s == Severity::Warning && m.contains("wire colour BN differs")));
    assert!(!m.iter().any(|(_, m)| m.contains("cross-section 2,5 mm² differs")));
    assert!(m.iter().any(|(s, m)| *s == Severity::Info && m.contains("Potential P7 has no definition")));
    assert!(m.iter().any(|(s, m)| *s == Severity::Error && m.contains("Potential N defined 2 times")));
    // Projects without definitions are not asked for them.
    let mut prj = Project::default();
    sym(&mut prj, "pot", 200.0, 96.0, "", "P7");
    assert!(!messages(&prj).iter().any(|(_, m)| m.contains("no definition")));
}

#[test]
fn check_reports_a_differing_value_on_every_branch_of_a_potential() {
    // Issue #825: the second feed of L1 has a colour of its own; the first one's matches.
    let mut prj = Project::new_default();
    sym(&mut prj, "pot_l1", 100.0, 96.0, "", "L1");
    let w1 = wire(&mut prj, 100.0, 100.0, 100.0, 140.0);
    sym(&mut prj, "pot_l1", 200.0, 96.0, "", "L1");
    let w2 = wire(&mut prj, 200.0, 100.0, 200.0, 140.0);
    wire_mut(&mut prj, w1).color = "BK".into();
    wire_mut(&mut prj, w2).color = "RD".into();
    let m = messages(&prj);
    assert!(m.iter().any(|(s, m)| *s == Severity::Warning && m.contains("wire colour RD differs")), "{m:?}");
    assert!(!m.iter().any(|(_, m)| m.contains("wire colour BK differs")));
}

#[test]
fn check_takes_values_behind_a_breaker_as_the_branch_s_own() {
    // Issue #822: a branch after its circuit breaker may have a smaller cross-section and
    // another colour than L1 before it.
    let mut prj = Project::new_default();
    sym(&mut prj, "pot_l1", 100.0, 96.0, "", "L1");
    wire(&mut prj, 100.0, 100.0, 100.0, 116.0);
    sym(&mut prj, "cb1", 100.0, 120.0, "-F3", "");
    let behind = wire(&mut prj, 100.0, 124.0, 100.0, 140.0);
    wire_mut(&mut prj, behind).cross_section = "1.5 mm²".into();
    wire_mut(&mut prj, behind).color = "BN".into();
    let m = messages(&prj);
    assert!(!m.iter().any(|(_, m)| m.contains("differs from the potential definition")), "{m:?}");
    // Green-yellow is still reserved for protective conductors there.
    wire_mut(&mut prj, behind).color = "GNYE".into();
    assert!(messages(&prj).iter().any(|(_, m)| m.contains("reserved for protective conductors (L1)")));
}

#[test]
fn check_reserves_green_yellow_for_protective_conductors() {
    let mut prj = Project::new_default();
    let (w1, _) = feed(&mut prj, "pot_pe", "PE");
    wire_mut(&mut prj, w1).color = "BK".into();
    assert!(messages(&prj).iter().any(|(s, m)| *s == Severity::Error && m.contains("Protective conductor PE")));
    let mut prj = Project::new_default();
    let (w1, _) = feed(&mut prj, "pot_n", "N");
    wire_mut(&mut prj, w1).color = "gn/ye".into();
    assert!(messages(&prj).iter().any(|(s, m)| *s == Severity::Error && m.contains("reserved for protective")));
    // PE without definition (old project) is recognised by its name.
    let mut prj = Project::default();
    let (w1, _) = feed(&mut prj, "pot_pe", "PE");
    wire_mut(&mut prj, w1).color = "BK".into();
    assert!(messages(&prj).iter().any(|(_, m)| m.contains("Protective conductor PE")));
}

#[test]
fn check_takes_each_run_with_its_own_connection_class() {
    // Two branches of N, the second one of a class coloured green-yellow: the check sees
    // that branch apart, though the first branch's class comes first in the net.
    let mut prj = Project::new_default();
    for (name, color) in [("Neutral", "BU"), ("Earthy", "GNYE")] {
        prj.connection_classes.push(ConnectionClass { name: name.into(), color: color.into(), ..Default::default() });
    }
    sym(&mut prj, "pot_n", 100.0, 96.0, "", "N");
    let w1 = wire(&mut prj, 100.0, 100.0, 100.0, 140.0);
    sym(&mut prj, "pot_n", 200.0, 96.0, "", "N");
    let w2 = wire(&mut prj, 200.0, 100.0, 200.0, 140.0);
    wire_mut(&mut prj, w1).class = "Neutral".into();
    wire_mut(&mut prj, w2).class = "Earthy".into();
    let m = messages(&prj);
    assert!(m.iter().any(|(s, m)| *s == Severity::Error && m.contains("reserved for protective conductors (N)")), "{m:?}");
}

#[test]
fn check_names_wires_of_an_unknown_connection_class() {
    let mut prj = Project::new_default();
    let (w1, _) = feed(&mut prj, "pot_n", "N");
    assert!(!messages(&prj).iter().any(|(_, m)| m.contains("unknown connection class")));
    wire_mut(&mut prj, w1).class = "Gone".into();
    assert!(messages(&prj).iter().any(|(s, m)| *s == Severity::Warning && m == "Wire refers to unknown connection class Gone"));
}
