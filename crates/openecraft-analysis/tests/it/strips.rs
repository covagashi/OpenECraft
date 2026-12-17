use openecraft_core::strips::*;
use openecraft_core::sample::demo_project;

use openecraft_core::model::*;
use openecraft_core::netlist::{pin_designation, Netlist};

fn jumper(prj: &mut Project, number: u32, labels: &[&str]) {
    let data = prj.strips.entry("-X1".into()).or_default();
    for l in labels {
        data.jumpers.insert(l.to_string(), number);
    }
}

/// The demo strip with terminal 2 on level 2 of terminal 1's block, 3 on level 1 of the
/// next block, and the terminal part declared as a double-level terminal.
fn two_levels(levels: u8) -> Project {
    let mut prj = demo_project();
    prj.strips.entry("-X1".into()).or_default().levels.insert("2".into(), 2);
    let p = prj.parts.iter_mut().find(|p| p.number == "GEN.TB-2.5").unwrap();
    p.tech_data.push_str(&format!("\nLevels: {levels}"));
    prj
}

/// -X1:1 three times: levels 1, 2 and 3 of one block, the levels set on the symbols.
fn stacked() -> Project {
    let mut prj = demo_project();
    let first = terminals(&prj, "-X1")[0].clone();
    for (dx, level) in [(200.0, 2), (240.0, 3)] {
        let id = prj.new_id();
        let mut sym = prj.pages[first.page].symbols[first.sym].clone();
        sym.id = id;
        sym.pos.x += dx;
        sym.level = Some(level);
        prj.pages[first.page].symbols.push(sym);
    }
    prj
}

/// Gives the symbol of terminal `label` of -X1 the level `level` and adds copies of it
/// on the levels `more`.
fn on_levels(prj: &mut Project, label: &str, level: Option<u8>, more: &[u8]) {
    let t = terminals(prj, "-X1").into_iter().find(|t| t.label == label).unwrap();
    prj.pages[t.page].symbols[t.sym].level = level;
    for (k, &l) in more.iter().enumerate() {
        let id = prj.new_id();
        let mut sym = prj.pages[t.page].symbols[t.sym].clone();
        sym.id = id;
        sym.pos.x += 200.0 + 40.0 * k as f32;
        sym.level = Some(l).filter(|l| *l > 1);
        prj.pages[t.page].symbols.push(sym);
    }
}

fn blocks(prj: &Project) -> Vec<Vec<String>> {
    strip_layout(prj, "-X1")
        .iter()
        .filter(|e| matches!(e.kind, ElementKind::Terminal(_)))
        .map(|e| e.designations().into_iter().map(String::from).collect())
        .collect()
}

#[test]
fn a_block_drawn_only_on_upper_levels_has_no_terminal_on_level_one() {
    let mut prj = demo_project();
    on_levels(&mut prj, "2", Some(2), &[3]);
    let layout = strip_layout(&prj, "-X1");
    let two = layout.iter().find(|e| e.kind == ElementKind::Terminal("2".into())).unwrap();
    assert!(two.bottom_free);
    assert_eq!((two.designations(), two.at_level(1)), (vec!["2@2", "2@3"], None));
    assert_eq!(two.kind.title(), "2", "the designation still names the block");
    // A plug-in jumper on level 1 across it breaks off the tooth at block 2.
    let data = prj.strips.entry("-X1".into()).or_default();
    data.jumpers.insert("1".into(), 5);
    data.jumpers.insert("3".into(), 5);
    let j = strip_jumpers(&prj, "-X1").into_iter().find(|j| j.number == 5).unwrap();
    assert_eq!((j.span.len(), j.broken.clone()), (3, vec!["2".to_string()]));
    // A terminal placed by hand for block 2 is the block, not one more terminal.
    let (ei, _) = prj.layout.find_device("-X1").unwrap();
    let mut single = prj.layout.enclosures[ei].items.iter().find(|i| i.tag == "-X1").unwrap().clone();
    let before = openecraft_analysis::checked_analysis(&prj).report(&prj, ReportKind::BillOfMaterials).unwrap().rows.clone();
    single.id = prj.new_id();
    single.terminal = "2".into();
    single.part = two.part.clone();
    prj.layout.enclosures[ei].items.push(single);
    let after = openecraft_analysis::checked_analysis(&prj).report(&prj, ReportKind::BillOfMaterials).unwrap().rows.clone();
    assert_eq!(before, after);
}

#[test]
fn a_designation_another_terminal_has_is_taken_as_before() {
    // Without levels, renaming to an existing designation works as it always did; the
    // check reports the designation used twice.
    let mut prj = demo_project();
    let two = terminals(&prj, "-X1").into_iter().find(|t| t.label == "2").unwrap();
    assert!(set_key(&mut prj, "-X1", two.id, "3").unwrap());
    let an = openecraft_analysis::checked_analysis(&prj);
    assert!(an.issues.iter().any(|i| i.message().contains("designation '3' used more than once")));
}

#[test]
fn a_designation_drawn_only_on_upper_levels_is_a_block_of_its_own() {
    // Terminal 2 is drawn on levels 2 and 3 only: it stays one block of its own instead
    // of joining the block of terminal 1 before it.
    let mut prj = demo_project();
    on_levels(&mut prj, "2", Some(2), &[3]);
    assert_eq!(blocks(&prj), [vec!["1"], vec!["2@2", "2@3"], vec!["3"], vec!["PE"]]);
    let layout = strip_layout(&prj, "-X1");
    let two = layout.iter().find(|e| e.kind == ElementKind::Terminal("2".into())).unwrap();
    assert_eq!((two.at_level(2), two.at_level(3)), (Some("2@2"), Some("2@3")));
    assert!(!level_problems(&prj, "-X1").iter().any(|p| p.contains("no terminal block is before it")));
    // The terminal diagram lists the two drawn levels, not the empty level 1.
    let an = openecraft_analysis::checked_analysis(&prj);
    let report = an.report(&prj, ReportKind::TerminalDiagram).unwrap();
    let shown: Vec<String> = report.rows.iter().filter(|r| r[0] == "-X1" && !r[1].starts_with("End ")).map(|r| r[1].clone()).collect();
    assert_eq!(shown, ["1", "2@2", "2@3", "3", "PE"]);

    // Levels of the strip (one designation per level) still join the block before.
    let mut legacy = demo_project();
    legacy.strips.entry("-X1".into()).or_default().levels.insert("3".into(), 2);
    on_levels(&mut legacy, "1", None, &[2]);
    assert_eq!(blocks(&legacy), [vec!["1", "1@2"], vec!["2", "3"], vec!["PE"]]);
}

#[test]
fn a_jumper_by_designation_on_upper_levels_only_is_not_placed() {
    // Terminal 2 is drawn on levels 2 and 3 only: a jumper on the bare designation 2
    // bridges nothing.
    let mut prj = demo_project();
    on_levels(&mut prj, "2", Some(2), &[3]);
    let data = prj.strips.entry("-X1".into()).or_default();
    data.jumpers.insert("1".into(), 5);
    data.jumpers.insert("2".into(), 5);
    let an = openecraft_analysis::checked_analysis(&prj);
    let messages: Vec<String> = an.issues.iter().map(|i| i.message()).collect();
    assert!(messages.iter().any(|m| m.contains("jumper 5 on terminal 2, which is not placed")), "{messages:?}");
}

#[test]
fn accessories_are_in_the_bill_of_materials() {
    let prj = demo_project();
    let an = openecraft_analysis::checked_analysis(&prj);
    let qty = |part: &str| an.report(&prj, ReportKind::BillOfMaterials).unwrap().rows.iter().find(|r| r[3] == part).map(|r| r[1].clone()).unwrap_or_default();
    assert_eq!((qty("GEN.EB-35").as_str(), qty("GEN.TB-END").as_str()), ("2", "2"));
    // Switched off: none, and nothing counted twice when listed by hand.
    let mut manual = prj.clone();
    manual.strips.entry("-X1".into()).or_default().manual_accessories = true;
    manual.devices.get_mut("-X1").unwrap().parts.push(openecraft_core::parts::PartRef { number: "GEN.TB-END".into(), count: 1, total:false });
    let an = openecraft_analysis::checked_analysis(&manual);
    let qty = |part: &str| an.report(&manual, ReportKind::BillOfMaterials).unwrap().rows.iter().find(|r| r[3] == part).map(|r| r[1].clone()).unwrap_or_default();
    assert_eq!((qty("GEN.EB-35").as_str(), qty("GEN.TB-END").as_str()), ("", "1"));
}

#[test]
fn an_end_bracket_in_the_strips_parts_list_replaces_the_one_of_the_tech_data() {
    let mut prj = demo_project();
    let mut own = openecraft_core::parts::catalog().iter().find(|p| p.number == "GEN.EB-35").unwrap().clone();
    own.number = "OWN.EB".into();
    own.width = 8.0;
    prj.parts.push(own);
    prj.devices.get_mut("-X1").unwrap().parts.push(openecraft_core::parts::PartRef { number: "OWN.EB".into(), count: 1, total: false });
    let layout = strip_layout(&prj, "-X1");
    let brackets: Vec<_> = layout.iter().filter(|e| e.kind == ElementKind::EndBracket).map(|e| (e.part.as_str(), e.width)).collect();
    assert_eq!(brackets, [("OWN.EB", 8.0), ("OWN.EB", 8.0)]);
    // The panel layout draws it (with its model), the bill of materials counts it once per bracket.
    let it = prj.layout.find_device("-X1").unwrap().1.clone();
    let cells = openecraft_core::panel::strip_cells(&prj, &it);
    assert_eq!((cells[0].part.as_str(), cells[cells.len() - 1].part.as_str()), ("OWN.EB", "OWN.EB"));
    let an = openecraft_analysis::checked_analysis(&prj);
    let qty = |part: &str| an.report(&prj, ReportKind::BillOfMaterials).unwrap().rows.iter().find(|r| r[3] == part).map(|r| r[1].clone()).unwrap_or_default();
    assert_eq!((qty("OWN.EB").as_str(), qty("GEN.EB-35").as_str()), ("2", ""));
    // Also without end bracket data in the terminal parts.
    for p in prj.parts.iter_mut().filter(|p| p.number.starts_with("GEN.TB-")) {
        p.tech_data.clear();
    }
    assert_eq!(strip_layout(&prj, "-X1").iter().filter(|e| e.kind == ElementKind::EndBracket && e.part == "OWN.EB").count(), 2);
}

#[test]
fn connection_lists_name_the_levels() {
    let prj = stacked();
    let an = openecraft_analysis::checked_analysis(&prj);
    let report = an.report(&prj, ReportKind::TerminalConnections).unwrap();
    let names: Vec<String> = report.rows.iter().filter(|r| r[0] == "-X1").map(|r| r[1].clone()).collect();
    for key in ["1", "1@2", "1@3"] {
        assert!(names.iter().any(|n| n == key), "{key} in {names:?}");
    }
}

#[test]
fn jumper_problems() {
    let problem = |labels: &[&str], setup: &dyn Fn(&mut Project)| {
        let mut prj = demo_project();
        setup(&mut prj);
        jumper(&mut prj, 1, labels);
        strip_jumpers(&prj, "-X1")[0].problem.clone()
    };
    let none = |_: &mut Project| {};
    // Across the end plate between the grey terminals and PE.
    assert_eq!(problem(&["3", "PE"], &none), Some(JumperProblem::Blocked));
    let manual = |prj: &mut Project| prj.strips.entry("-X1".into()).or_default().manual_accessories = true;
    assert_eq!(problem(&["3", "PE"], &manual), Some(JumperProblem::MixedParts));
    let no_jumpers = |prj: &mut Project| {
        let p = prj.parts.iter_mut().find(|p| p.number == "GEN.TB-2.5").unwrap();
        p.tech_data = p.tech_data.lines().filter(|l| !l.starts_with("Jumper")).collect::<Vec<_>>().join("\n");
    };
    assert_eq!(problem(&["1", "2"], &no_jumpers), Some(JumperProblem::NoPart));
    let short = |prj: &mut Project| {
        let p = prj.parts.iter_mut().find(|p| p.number == "GEN.TB-2.5").unwrap();
        p.tech_data = p.tech_data.replace(", GEN.JMP-2.5-3, GEN.JMP-2.5-10", "");
    };
    assert_eq!(problem(&["1", "3"], &short), Some(JumperProblem::TooShort { needed: 3, longest: 2 }));
    // Reported by the project check.
    let mut prj = demo_project();
    jumper(&mut prj, 1, &["3", "PE"]);
    let an = openecraft_analysis::checked_analysis(&prj);
    assert!(an.issues.iter().any(|i| i.message() == "-X1: jumper 1 crosses an end plate or end bracket"));
}

#[test]
fn jumpers_get_the_shortest_fitting_part() {
    let mut prj = demo_project();
    jumper(&mut prj, 1, &["1", "2"]);
    let j = &strip_jumpers(&prj, "-X1")[0];
    assert_eq!((j.part.as_str(), j.poles, j.span.len(), j.problem.clone()), ("GEN.JMP-2.5-2", 2, 2, None));
    // 1 and 3: a 3-pole jumper with the tooth at 2 broken off.
    let mut prj = demo_project();
    jumper(&mut prj, 1, &["1", "3"]);
    let j = &strip_jumpers(&prj, "-X1")[0];
    assert_eq!((j.part.as_str(), j.broken.clone()), ("GEN.JMP-2.5-3", vec!["2".to_string()]));
    // Four spares in a row: no 4-pole part, the 10-pole one is cut.
    let mut prj = demo_project();
    prj.strips.entry("-X1".into()).or_default().spares = 4;
    jumper(&mut prj, 2, &["4", "7"]);
    let j = &strip_jumpers(&prj, "-X1")[0];
    assert_eq!((j.part.as_str(), j.poles, j.span.len()), ("GEN.JMP-2.5-10", 10, 4));
    // In the bill of materials.
    let an = openecraft_analysis::checked_analysis(&prj);
    assert!(an.report(&prj, ReportKind::BillOfMaterials).unwrap().rows.iter().any(|r| r[3] == "GEN.JMP-2.5-10" && r[1] == "1"));
}

#[test]
fn multi_level_terminals_share_a_block() {
    let prj = two_levels(2);
    let layout = strip_layout(&prj, "-X1");
    let blocks: Vec<Vec<&str>> = layout.iter().filter(|e| matches!(e.kind, ElementKind::Terminal(_))).map(|e| e.designations()).collect();
    assert_eq!(blocks, [vec!["1", "2"], vec!["3"], vec!["PE"]]);
    let first = layout.iter().find(|e| e.kind == ElementKind::Terminal("1".into())).unwrap();
    assert_eq!((first.at_level(1), first.at_level(2), first.at_level(3)), (Some("1"), Some("2"), None));
    assert_eq!(level(&prj, "-X1", "2"), 2);
    assert_eq!(level(&prj, "-X1", "1"), 1);
    assert!(level_problems(&prj, "-X1").is_empty());

    // One terminal part less in the bill of materials than before.
    let single = demo_project();
    let count = |prj: &Project| strip_layout(prj, "-X1").iter().filter(|e| e.part == "GEN.TB-2.5").count();
    assert_eq!(count(&prj) + 1, count(&single));

    // The terminal diagram lists both levels of the block.
    let an = openecraft_analysis::checked_analysis(&prj);
    let rows = &an.report(&prj, ReportKind::TerminalDiagram).unwrap().rows;
    let at = |label: &str| rows.iter().find(|r| r[1] == label).map(|r| r[2].clone()).unwrap();
    assert_eq!((at("1"), at("2"), at("3")), ("1".to_string(), "2".to_string(), String::new()));

    // A single-level part cannot carry two levels.
    let wrong = two_levels(1);
    let problems = level_problems(&wrong, "-X1");
    assert_eq!(problems, ["-X1: terminal 1 uses 2 levels, its part GEN.TB-2.5 has 1"]);
    let an = openecraft_analysis::checked_analysis(&wrong);
    assert!(an.issues.iter().any(|i| i.message() == problems[0]));

    // Renumbering keeps the levels with their terminals.
    let mut prj = two_levels(2);
    let (terminal, before) = step(&prj, "-X1", 2, true).unwrap();
    move_before(&mut prj, "-X1", &terminal, before.as_deref()).unwrap();
    renumber(&mut prj, "-X1");
    assert_eq!(prj.strips["-X1"].levels.get("3"), Some(&2));
}

#[test]
fn one_designation_on_several_levels() {
    let prj = stacked();
    let list = terminals(&prj, "-X1");
    let seen: Vec<(&str, u8, &str)> = list.iter().map(|t| (t.label.as_str(), t.level, t.key.as_str())).collect();
    assert_eq!(seen, [("1", 1, "1"), ("1", 2, "1@2"), ("1", 3, "1@3"), ("2", 1, "2"), ("3", 1, "3"), ("PE", 1, "PE")]);

    // The upper levels sit on the block of the first, and each has its own row.
    let layout = strip_layout(&prj, "-X1");
    let blocks: Vec<Vec<&str>> = layout.iter().filter(|e| matches!(e.kind, ElementKind::Terminal(_))).map(|e| e.designations()).collect();
    assert_eq!(blocks, [vec!["1", "1@2", "1@3"], vec!["2"], vec!["3"], vec!["PE"]]);
    let nl = Netlist::build(&prj, true);
    let rows = rows(&prj, "-X1", &nl, &nl);
    assert_eq!(rows.iter().map(|r| r.level).collect::<Vec<_>>(), [1, 2, 3, 1, 1, 1]);

    // The terminal diagram lists every level under its own name.
    let an = openecraft_analysis::checked_analysis(&prj);
    let shown: Vec<String> = an.report(&prj, ReportKind::TerminalDiagram).unwrap().rows.iter().filter(|r| r[0] == "-X1" && !r[1].starts_with("End ")).map(|r| format!("{}/{}", r[1], r[2])).collect();
    assert_eq!(shown[..3], ["1/1", "1@2/2", "1@3/3"]);
    assert_eq!(shown.len(), 6);

    // Each level is a terminal of its own in the netlist and in the references.
    let at = |t: &Terminal| (t.page, t.sym);
    let nets: Vec<usize> = list.iter().take(3).map(|t| nl.pin_net[&(t.id, 0)]).collect();
    assert!(nets[0] != nets[1] && nets[1] != nets[2] && nets[0] != nets[2]);
    let name = |t: &Terminal| pin_designation(&prj, openecraft_core::netlist::PinRef { page: at(t).0, sym: at(t).1, pin: 0 });
    assert_eq!((name(&list[0]), name(&list[1]), name(&list[2])), ("-X1:1".to_string(), "-X1:1@2".to_string(), "-X1:1@3".to_string()));

    // Renumbering keeps the three levels under one number.
    let mut prj = stacked();
    assert_eq!(renumber(&mut prj, "-X1"), 0);
    assert_eq!(terminals(&prj, "-X1").iter().map(|t| t.label.as_str()).collect::<Vec<_>>(), ["1", "1", "1", "2", "3", "PE"]);
}

#[test]
fn rows_include_jumpers_and_spares() {
    let mut prj = demo_project();
    let data = prj.strips.entry("-X1".into()).or_default();
    data.spares = 2;
    data.jumpers.insert("1".into(), 4);
    let nl = Netlist::build(&prj, true);
    let open = Netlist::build(&prj, false);
    let rows = rows(&prj, "-X1", &nl, &open);
    assert_eq!(rows.len(), 6);
    assert_eq!(rows[0].jumper, 4);
    assert!(rows[0].internal.contains("-M1:U1"), "{}", rows[0].internal);
    assert_eq!((rows[4].label.as_str(), rows[5].label.as_str()), ("4", "5"));
    assert!(rows[5].terminal.is_none());
    // Spares are in the bill of materials (as feed-through terminals, PE apart).
    let an = openecraft_analysis::checked_analysis(&prj);
    let qty = |part: &str| an.report(&prj, ReportKind::BillOfMaterials).unwrap().rows.iter().find(|r| r[3] == part).map(|r| r[1].clone()).unwrap();
    assert_eq!((qty("GEN.TB-2.5").as_str(), qty("GEN.TB-PE-2.5").as_str()), ("5", "1"));
}

#[test]
fn terminal_diagram_shows_accessories_and_jumpers() {
    let mut prj = demo_project();
    jumper(&mut prj, 1, &["1", "3"]);
    let an = openecraft_analysis::checked_analysis(&prj);
    let rows = &an.report(&prj, ReportKind::TerminalDiagram).unwrap().rows;
    let column: Vec<&str> = rows.iter().map(|r| r[1].as_str()).collect();
    assert_eq!(column, ["End bracket", "1", "2", "3", "End plate", "PE", "End plate", "End bracket", "Plug-in jumper"]);
    let j = rows.last().unwrap();
    assert_eq!((j[4].as_str(), j[5].as_str(), j[7].as_str(), j[8].as_str()), ("GEN.JMP-2.5-3", "3 poles", "break off at 2", "terminals 1 – 3"));
}

/// A busbar touches every terminal it lies on: it cannot skip one (review R13); its part
/// (tech data `Busbar` of the terminal part) is in the bill of materials by its length.
#[test]
fn busbars_skip_no_terminal_and_are_counted_by_length() {
    let mut prj = demo_project();
    let p = prj.parts.iter_mut().find(|p| p.number == "GEN.TB-2.5").unwrap();
    p.tech_data.push_str("\nBusbar: GEN.TB-BUSBAR-10X3");
    jumper(&mut prj, 1, &["1", "3"]);
    prj.strips.get_mut("-X1").unwrap().jumper_kinds.insert(1, JumperKind::Busbar);
    let j = &strip_jumpers(&prj, "-X1")[0];
    assert_eq!(j.problem, Some(JumperProblem::Skips(vec!["2".into()])));
    let an = openecraft_analysis::checked_analysis(&prj);
    assert!(an.issues.iter().any(|i| i.message().contains("busbar 1 passes terminals 2")), "reported by the check");
    jumper(&mut prj, 1, &["1", "2", "3"]);
    let j = &strip_jumpers(&prj, "-X1")[0];
    assert_eq!((j.problem.clone(), j.part.as_str()), (None, "GEN.TB-BUSBAR-10X3"));
    assert!((j.length - 3.0 * 5.2).abs() < 0.01, "three terminals 5.2 mm wide: {}", j.length);
    let an = openecraft_analysis::checked_analysis(&prj);
    let bom = an.report(&prj, ReportKind::BillOfMaterials).unwrap();
    let row = bom.rows.iter().find(|r| r[3] == "GEN.TB-BUSBAR-10X3").expect("busbar in the bill of materials");
    assert!(row[1] == "0.02" && row[2] == "m", "metres: {row:?}");
}

/// A terminal's connection points with designations of their own are named by them
/// (`-X1:1:a`), in the netlist and in the wiring list; a termination chosen for the
/// strip still reaches them (#796).
#[test]
fn connection_point_designations_of_a_terminal_name_its_clamps() {
    let mut prj = demo_project();
    let first = terminals(&prj, "-X1")[0].clone();
    let pin = |pin| openecraft_core::netlist::PinRef { page: first.page, sym: first.sym, pin };
    assert_eq!(pin_designation(&prj, pin(0)), "-X1:1", "without designations as before");
    prj.pages[first.page].symbols[first.sym].pins = vec!["a".into(), "b".into()];
    assert_eq!((pin_designation(&prj, pin(0)), pin_designation(&prj, pin(1))), ("-X1:1:a".to_string(), "-X1:1:b".to_string()));

    let an = openecraft_core::analysis::Analysis::build(&prj);
    let ends: Vec<&str> = an.wiring.iter().flat_map(|w| [w.from.as_str(), w.to.as_str()]).filter(|e| e.starts_with("-X1:1:")).collect();
    assert!(!ends.is_empty() && ends.iter().all(|e| *e == "-X1:1:a" || *e == "-X1:1:b"), "{ends:?}");

    use openecraft_core::model::panel::Termination;
    use openecraft_core::production::{set_termination, termination_of};
    let w = an.wiring.iter().find(|w| w.from.starts_with("-X1:1:") || w.to.starts_with("-X1:1:")).unwrap();
    let (at, to) = if w.from.starts_with("-X1:1:") { (&w.from, &w.to) } else { (&w.to, &w.from) };
    set_termination(&mut prj, "-X1", "", Some(Termination::Pin));
    assert_eq!(termination_of(&prj, at, to), Some(Termination::Pin));
    // One chosen for the terminal before its points were named still holds.
    set_termination(&mut prj, "-X1:1", "", Some(Termination::Bare));
    assert_eq!(termination_of(&prj, at, to), Some(Termination::Bare));
}
