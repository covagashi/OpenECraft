use super::*;
use openecraft_core::checks::*;

#[test]
fn a_removed_function_part_is_reported_at_its_symbol() {
    let mut prj = Project::default();
    let mut s = openecraft_core::model::SymbolInst { id: 900, sym: "coil".into(), tag: "-K1".into(), ..Default::default() };
    s.values.insert("function.part_number".into(), "OLD.PART".into());
    prj.pages[0].symbols.push(s);
    let issues = check_function_parts(&prj);
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].severity, Severity::Error);
    assert!(issues[0].message().contains("OLD.PART"));
    prj.devices.entry("-K1".into()).or_default().parts.push(openecraft_core::model::PartRef { number: "OLD.PART".into(), count: 1, total:false });
    assert!(check_function_parts(&prj).is_empty());
}
use openecraft_core::sample::demo_project;

#[test]
fn part_numbers_that_differ_only_in_case_are_reported_once_per_group() {
    let part = |number: &str| openecraft_core::model::Part { number: number.into(), ..Default::default() };
    let mut prj = demo_project();
    let check = builtin().into_iter().find(|c| c.name == "part_number_case").expect("registered");
    let run = |prj: &Project| (check.run)(prj, &openecraft_core::analysis::Analysis::build(prj)).unwrap();
    assert!(run(&prj).is_empty());
    prj.parts.extend(["SIE.3RT2015", "Sie.3rt2015", "PX.A-1", "PX.A-2", "SIE.3RT2015", "px.a-1", "Ü.1", "ü.1", "STRASSE-1", "Straße-1"].map(part));
    let issues = run(&prj);
    let messages: Vec<String> = issues.iter().map(|i| i.message()).collect();
    assert_eq!(issues.len(), 4, "{messages:?}");
    assert!(issues.iter().all(|i| i.severity == Severity::Warning && i.target.is_none()));
    assert!(messages[0].contains("SIE.3RT2015, Sie.3rt2015") && !messages[0].contains("SIE.3RT2015, Sie.3rt2015, SIE"), "{}", messages[0]);
    assert!(messages[1].contains("PX.A-1, px.a-1") && !messages[1].contains("A-2"), "{}", messages[1]);
    assert!(messages[2].contains("Ü.1, ü.1"), "{}", messages[2]);
    assert!(messages[3].contains("STRASSE-1, Straße-1"), "{}", messages[3]);
    prj.parts.retain(|p| !["Sie.3rt2015", "px.a-1", "ü.1", "Straße-1"].contains(&p.number.as_str()));
    assert!(run(&prj).is_empty());
}

#[test]
fn the_expensive_formats_check_fires_above_its_limit_only() {
    use openecraft_core::block_format::EXPENSIVE_STEPS;
    use openecraft_core::properties::{define, FormatDef, Group, ObjectClass, PropDef};
    let block = |key: &str, items: usize| PropDef {
        key: key.into(),
        name: key.into(),
        class: ObjectClass::Device,
        group: Group::User,
        override_levels: vec!["library".into()],
        format: FormatDef { text: format!("join(\",\", {})", vec!["1"; items].join(", ")), ..Default::default() },
        ..Default::default()
    };
    let mut prj = Project::default();
    define(&mut prj, block("user.cheap", 100)).unwrap();
    assert!(check_expensive_formats(&prj.property_db).is_empty());
    define(&mut prj, block("user.dear", EXPENSIVE_STEPS as usize)).unwrap();
    let issues = check_expensive_formats(&prj.property_db);
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].severity, Severity::Warning);
    assert!(issues[0].message().contains("user.dear"), "{}", issues[0].message());
    // It is a registered check of the built-in list.
    let check = builtin().into_iter().find(|c| c.name == "expensive_formats").expect("registered");
    let an = openecraft_core::analysis::Analysis::build(&prj);
    assert_eq!((check.run)(&prj, &an).unwrap().len(), 1);
    // A format of a quarter of the limit is not flagged.
    let mut prj = Project::default();
    define(&mut prj, block("user.cheap", EXPENSIVE_STEPS as usize / 4)).unwrap();
    assert!(check_expensive_formats(&prj.property_db).is_empty());
}

#[test]
fn built_in_checks_have_unique_snake_case_names() {
    let checks = builtin();
    let mut names = std::collections::HashSet::new();
    for c in &checks {
        assert!(c.name.chars().all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_'), "{}", c.name);
        assert!(names.insert(c.name.clone()), "duplicate check {}", c.name);
        assert!(!c.title.is_empty());
    }
    assert!(checks.len() > 20);
}

#[test]
fn build_leaves_the_issues_to_the_checks() {
    let prj = demo_project();
    assert!(Analysis::build(&prj).issues.is_empty());
    let an = crate::checked_analysis(&prj);
    assert_eq!(an.issues.len(), run_builtin(&prj, &an).len());
    assert!(an.issues.windows(2).all(|w| w[0].severity <= w[1].severity), "sorted by severity");
}

#[test]
fn check_schemes_are_exchanged_without_the_accepted_messages() {
    let mut a = openecraft_core::sample::demo_project();
    a.check_settings.disabled.push("cables".into());
    a.check_settings.levels.insert("devices.abc123".into(), openecraft_core::model::checks::Level::Info);
    a.check_settings.accepted.push(openecraft_core::model::checks::Accepted { id: "x".into(), message: "m".into(), ..Default::default() });
    let json = scheme_json(&a);
    assert!(!json.contains("accepted"));
    let mut b = openecraft_core::sample::demo_project();
    b.check_settings.accepted.push(openecraft_core::model::checks::Accepted { id: "y".into(), ..Default::default() });
    apply_scheme(&mut b, &json).unwrap();
    assert_eq!(b.check_settings.disabled_checks(), vec!["cables".to_string()]);
    assert_eq!(b.check_settings.message_levels().len(), 1);
    assert_eq!(b.check_settings.accepted.len(), 1, "own acceptances stay");
    assert!(apply_scheme(&mut b, "[1, 2]").is_err());
}

/// Regression: a project file or any other JSON object was taken as an empty scheme
/// and switched every check on again.
#[test]
fn other_json_objects_are_no_check_scheme() {
    let mut prj = openecraft_core::sample::demo_project();
    prj.check_settings.disabled.push("cables".into());
    let project_file = serde_json::to_string(&openecraft_core::sample::demo_project()).unwrap();
    for json in [project_file.as_str(), r#"{"name": "x"}"#, "5"] {
        let err = apply_scheme(&mut prj, json).unwrap_err();
        assert!(err.contains("Not a check scheme"), "{err}");
    }
    assert_eq!(prj.check_settings.disabled_checks(), vec!["cables".to_string()], "unchanged");
    apply_scheme(&mut prj, "{}").unwrap();
    assert!(prj.check_settings.disabled_checks().is_empty(), "an empty scheme switches every check on");
}

#[test]
fn a_wire_ending_in_empty_space_is_reported() {
    let mut prj = demo_project();
    let open = |prj: &Project| {
        let an = crate::checked_analysis(prj);
        run_builtin(prj, &an).iter().filter(|i| i.message().starts_with("Wire ends open")).count()
    };
    assert_eq!(open(&prj), 0);
    let pi = prj.pages.iter().position(|p| p.kind == PageKind::Schematic && !p.wires.is_empty()).unwrap();
    let id = prj.new_id();
    prj.pages[pi].wires.push(Wire { id, a: openecraft_core::geom::p(300.0, 200.0), b: openecraft_core::geom::p(320.0, 200.0), ..Default::default() });
    assert_eq!(open(&prj), 2, "both ends of a lone wire");
    let an = crate::checked_analysis(&prj);
    let issue = run_builtin(&prj, &an).into_iter().find(|i| i.message().starts_with("Wire ends open")).unwrap();
    assert_eq!(issue.severity, Severity::Warning);
    assert_eq!(issue.target, Some((pi, id)));
}

#[test]
fn poles_drawn_one_by_one_are_one_device() {
    let mut prj = demo_project();
    let twice = |prj: &Project| {
        let idx = openecraft_core::index::Index::build(prj);
        let nl = openecraft_core::netlist::Netlist::build(prj, true);
        check(prj, &idx, &nl).iter().filter(|i| i.message().starts_with("=") || i.message().contains("main function placed")).map(|i| i.message()).collect::<Vec<_>>()
    };
    assert!(twice(&prj).is_empty());
    // A second breaker -F1: its part has one breaker function.
    let pi = prj.pages.iter().position(|p| p.symbols.iter().any(|s| s.tag == "-F1")).unwrap();
    let mut second = prj.pages[pi].symbols.iter().find(|s| s.tag == "-F1").unwrap().clone();
    second.id = prj.new_id();
    second.pos = openecraft_core::geom::p(360.0, 200.0);
    prj.pages[pi].symbols.push(second);
    assert_eq!(twice(&prj), ["-F1: main function placed 2 times"]);
    // Two breakers in the parts of -F1: two poles of one device.
    prj.devices.get_mut("-F1").unwrap().parts[0].count = 2;
    assert!(twice(&prj).is_empty());
    // Not when the second is of another kind.
    prj.pages[pi].symbols.last_mut().unwrap().sym = "fuse".into();
    assert_eq!(twice(&prj), ["-F1: main function placed 2 times"]);
}

#[test]
fn a_duct_too_small_for_its_wires_is_an_error() {
    let mut prj = Project::default();
    let mut e = openecraft_core::panel::Enclosure { name: "+A".into(), ..Default::default() };
    e.items.push(openecraft_core::panel::PanelItem { id: 7, kind: openecraft_core::panel::ItemKind::Duct, x: 0.0, y: 0.0, w: 400.0, h: 40.0, d: 60.0, ..Default::default() });
    prj.layout.enclosures.push(e);
    let fill = |diameters: Vec<f32>| openecraft_core::panel::DuctFill { enclosure: 0, duct: 7, capacity: 2400.0, percent: 10.0, from: 0.0, to: 100.0, wires: diameters.len(), total_wires: diameters.len(), diameters };
    // Two 28.7 mm wires on top of each other need 57.6 mm, the duct is 55.5 deep inside.
    let issues = check_duct_fill(&prj, &[fill(vec![28.7, 28.7])]);
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].severity, Severity::Error);
    assert!(issues[0].message().starts_with("+A: cable duct at ") && issues[0].message().contains("its 2 wires cannot be routed"), "{}", issues[0].message());
    assert!(check_duct_fill(&prj, &[fill(vec![28.7])]).is_empty());
}

#[test]
fn wires_a_clamp_does_not_take_are_reported() {
    let mut prj = demo_project();
    let an = crate::checked_analysis(&prj);
    assert!(builtin().iter().any(|c| c.name == "clamp_wires"));
    assert!(check_clamp_wires(&prj, &an.connections).is_empty(), "the catalog parts give no limits");
    // A device end of a connection whose device has a part.
    let end = an
        .connections
        .iter()
        .flat_map(|c| [c.a, c.b])
        .find(|e| {
            let s = &prj.pages[e.page].symbols[e.sym];
            let named = s.pins.get(e.pin).is_some_and(|p| !p.is_empty());
            named && prj.symbol(&s.sym).is_some_and(|d| d.func.has_tag() && d.func != Func::Terminal) && !openecraft_core::parts::device_parts(&prj, None, &s.tag).is_empty()
        })
        .unwrap();
    let s = prj.pages[end.page].symbols[end.sym].clone();
    let pin = s.pins[end.pin].clone();
    let mut part = openecraft_core::parts::device_parts(&prj, None, &s.tag)[0].clone();
    part.connection_points = vec![openecraft_parts::ConnectionPoint { pin: pin.clone(), min_cross_section: 0.5, max_cross_section: 2.5, max_wires: 1, ..Default::default() }];
    prj.parts.retain(|p| p.number != part.number);
    prj.parts.push(part);
    // Three wires at the point: one fits, one too thick, one too thin.
    let far = an.connections.iter().flat_map(|c| [c.a, c.b]).find(|e| clamp_at(&prj, *e).is_none()).unwrap();
    let wire = |cs: &str| openecraft_core::netlist::Connection { a: end, b: far, cross_section: cs.into(), ..an.connections[0].clone() };
    let issues: Vec<String> = check_clamp_wires(&prj, &[wire("1.5"), wire("4 mm²"), wire("0,25")]).iter().map(|i| i.message()).collect();
    let at = format!("{}:{pin}", s.tag);
    assert_eq!(
        issues,
        [
            format!("{at}: 3 wires end there, the connection point takes 1"),
            format!("{at}: a wire of 4 mm² is thicker than the connection point takes (at most 2.5 mm²)"),
            format!("{at}: a wire of 0.25 mm² is thinner than the connection point takes (at least 0.5 mm²)"),
        ]
    );
    assert!(check_clamp_wires(&prj, &[wire("1.5")]).is_empty());
}

#[test]
fn wire_ends_without_a_fitting_ferrule_are_reported() {
    let mut prj = openecraft_core::sample::demo_project();
    let an = crate::checked_analysis(&prj);
    assert!(!an.wiring.is_empty());
    assert!(check_ferrule_sizes(&prj, &an.ends, &an.wiring).is_empty());
    // AWG and in-between sizes take the next larger ferrule: nothing to report.
    let mut wiring = an.wiring.clone();
    wiring[0].cross_section = "14 AWG".into();
    wiring[1].cross_section = "2.08 mm²".into();
    assert!(check_ferrule_sizes(&prj, &an.ends, &wiring).is_empty());
    // Larger than the largest ferrule: both ends of the wire.
    wiring[0].cross_section = "185 mm²".into();
    let issues = check_ferrule_sizes(&prj, &an.ends, &wiring);
    assert_eq!(issues.len(), 2, "{issues:?}");
    assert!(issues[0].message().contains("185 mm²") && issues[0].message().contains(&wiring[0].from), "{}", issues[0].message());
    // Without ferrules there is nothing missing.
    prj.layout.ferrules = false;
    assert!(check_ferrule_sizes(&prj, &an.ends, &wiring).is_empty());
}

/// -X1:1 drawn on levels 1, 2 and 3 of one block (levels on the symbols).
fn stacked_terminals() -> Project {
    let mut prj = demo_project();
    let first = openecraft_core::strips::terminals(&prj, "-X1")[0].clone();
    for (dx, level) in [(200.0, 2), (240.0, 3)] {
        let mut sym = prj.pages[first.page].symbols[first.sym].clone();
        sym.id = prj.new_id();
        sym.pos.x += dx;
        sym.level = Some(level);
        prj.pages[first.page].symbols.push(sym);
    }
    prj
}

#[test]
fn the_levels_of_one_block_are_no_designation_used_twice() {
    let prj = stacked_terminals();
    let an = crate::checked_analysis(&prj);
    // Only the copies' own connection points are open (they have no wires).
    let messages: Vec<String> = an.issues.iter().filter(|i| i.severity != Severity::Info).map(|i| i.message()).filter(|m| !m.starts_with("Open connection point -X1:1@")).collect();
    let plain: Vec<String> = crate::checked_analysis(&demo_project()).issues.iter().filter(|i| i.severity != Severity::Info).map(|i| i.message()).collect();
    assert_eq!(messages, plain, "a stacked block adds no warning");
    // The same key twice is reported.
    let mut twice = stacked_terminals();
    let top = openecraft_core::strips::terminals(&twice, "-X1").into_iter().find(|t| t.key == "1@3").unwrap();
    let mut copy = twice.pages[top.page].symbols[top.sym].clone();
    copy.id = twice.new_id();
    copy.pos.x += 40.0;
    twice.pages[top.page].symbols.push(copy);
    let an = crate::checked_analysis(&twice);
    assert!(an.issues.iter().any(|i| i.message().contains("designation '1@3' used more than once")));
}

#[test]
fn the_clamps_of_two_levels_are_apart() {
    let mut prj = stacked_terminals();
    let mut part = openecraft_core::strips::terminal_part(&prj, "-X1", false).unwrap().clone();
    part.connection_points = vec![openecraft_parts::ConnectionPoint { pin: "1".into(), min_cross_section: 0.5, max_cross_section: 2.5, max_wires: 1, ..Default::default() }];
    prj.parts.retain(|p| p.number != part.number);
    prj.parts.push(part);
    let an = crate::checked_analysis(&prj);
    let ends: Vec<PinRef> = openecraft_core::strips::terminals(&prj, "-X1").into_iter().filter(|t| t.label == "1").take(2).map(|t| PinRef { page: t.page, sym: t.sym, pin: 0 }).collect();
    let far = an.connections.iter().flat_map(|c| [c.a, c.b]).find(|e| clamp_at(&prj, *e).is_none()).unwrap();
    let wire = |a| openecraft_core::netlist::Connection { a, b: far, cross_section: "1.5".into(), ..an.connections[0].clone() };
    // One wire at level 1 and one at level 2: each clamp takes one.
    assert!(check_clamp_wires(&prj, &[wire(ends[0]), wire(ends[1])]).is_empty());
    assert_eq!(clamp_at(&prj, ends[1]).unwrap().0, "-X1:1@2 (1)");
}

/// The clamps of a terminal go by the place of their connection points: a terminal with
/// two clamps a side (term_4) has pins 0 and 1 at the top (side 1) and 2 and 3 at the
/// bottom (side 2), named 1.1, 1.2, 2.1, 2.2; a plain terminal has sides 1 and 2.
#[test]
fn terminal_clamps_go_by_the_place_of_their_pins() {
    let prj = openecraft_core::sample::demo_project();
    let four = prj.symbol("term_4").unwrap();
    assert_eq!((0..4).map(|p| terminal_side(&four, p)).collect::<Vec<_>>(), [1, 1, 2, 2]);
    assert_eq!((0..4).map(|p| clamp_name(&four, p)).collect::<Vec<_>>(), ["1.1", "1.2", "2.1", "2.2"]);
    let two = prj.symbol("term").unwrap();
    assert_eq!((0..2).map(|p| clamp_name(&two, p)).collect::<Vec<_>>(), ["1", "2"]);
}

/// A device with an accessory whose number holds a placeholder the template does not define: it fits none of the
/// device's parts.
fn with_a_loose_accessory(prj: &mut Project) {
    let number = "ZZ.ACC-{size}";
    prj.parts.push(openecraft_core::parts::Part { number: number.into(), accessory: true, ..Default::default() });
    prj.devices.entry("-ZZ-F1".into()).or_default().parts.push(openecraft_core::model::PartRef { number: number.into(), count: 1, total: false });
}

/// The template defines the placeholder of [`with_a_loose_accessory`]: the accessory is not reported.
fn with_the_placeholder_defined(prj: &mut Project) {
    prj.template.parameters.push(openecraft_core::model::project_template::TemplateParameter { name: "size".into(), ..Default::default() });
}

/// The pins of the plug `-X11`, as (page, symbol).
fn pins_of_x11(prj: &Project) -> Vec<(usize, usize)> {
    prj.pages.iter().enumerate().flat_map(|(pi, p)| p.symbols.iter().enumerate().filter(|(_, s)| s.tag == "-X11").map(move |(si, _)| (pi, si))).collect()
}

fn with_a_pin_placed_twice(prj: &mut Project) {
    let (pi, si) = pins_of_x11(prj)[0];
    let mut pin = prj.pages[pi].symbols[si].clone();
    pin.id = prj.new_id();
    prj.pages[pi].symbols.push(pin);
}

fn with_a_pin_the_part_lacks(prj: &mut Project) {
    let (pi, si) = pins_of_x11(prj)[1];
    prj.pages[pi].symbols[si].label = "99".into();
}

/// The first busbar system with the bars 30 mm apart instead of 60: the devices on it do not fit.
fn with_busbars_apart(prj: &mut Project) {
    let bar = prj.layout.enclosures.iter_mut().flat_map(|e| e.items.iter_mut()).find(|i| i.kind == openecraft_core::panel::ItemKind::Busbar).unwrap();
    (bar.y, bar.h) = (bar.y + 30.0, 90.0);
}

fn with_separated_cabinets(prj: &mut Project) {
    prj.layout.enclosures.iter_mut().for_each(|e| e.separation = Some(openecraft_core::model::panel::Separation::Form4b));
}

/// Four partitions in the cabinets: their temperature rise cannot be calculated.
fn with_partitioned_cabinets(prj: &mut Project) {
    prj.layout.enclosures.iter_mut().for_each(|e| e.climate.partitions = 4);
}

fn with_a_supply_that_is_too_small(prj: &mut Project) {
    prj.electrical.supply.rated_current = 0.1;
}

fn with_a_potential_defined_twice(prj: &mut Project) {
    let def = openecraft_core::model::potentials::PotentialDef { name: "ZZ".into(), ..Default::default() };
    prj.potentials.extend([def.clone(), def]);
}

/// Examples with what none has for the checks of the busbars, the separation, the temperature rise, the plugs, the
/// connectors and the accessories.
fn with_what_the_checks_of_the_layout_and_the_plugs_find() -> Vec<(String, Project)> {
    let mut cabinets = openecraft_core::sample::example("building_services").unwrap();
    [with_busbars_apart, with_separated_cabinets, with_partitioned_cabinets].iter().for_each(|edit| edit(&mut cabinets));
    let mut plugs = openecraft_core::sample::example("connector_handling").unwrap();
    [with_a_pin_placed_twice, with_a_pin_the_part_lacks, with_a_loose_accessory].iter().for_each(|edit| edit(&mut plugs));
    vec![("building services with busbars apart and separated, partitioned cabinets".into(), cabinets), ("connector handling with a pin twice, a pin the part lacks and a loose accessory".into(), plugs)]
}

#[test]
fn the_checks_of_the_layout_the_plugs_and_the_loads_are_kept_by_an_unrelated_edit_and_run_again_after_an_edit_of_what_they_read() {
    use openecraft_core::sample::{demo_project, example};
    // Each check with a project that has none of its issues and the edits of what it reads that make them, one after the
    // other.
    let cases: Vec<(&str, Project, Vec<Edit>)> = vec![
        ("accessories", demo_project(), vec![with_a_loose_accessory, with_the_placeholder_defined]),
        ("busbars", example("building_services").unwrap(), vec![with_busbars_apart]),
        ("potentials", demo_project(), vec![with_a_potential_defined_twice]),
        ("plugs", example("connector_handling").unwrap(), vec![with_a_pin_placed_twice]),
        ("connectors", example("connector_handling").unwrap(), vec![with_a_pin_the_part_lacks]),
        ("temperature_rise", example("building_services").unwrap(), vec![with_partitioned_cabinets]),
        ("separation", example("building_services").unwrap(), vec![with_separated_cabinets]),
        ("loads", example("star_delta_starter").unwrap(), vec![with_a_supply_that_is_too_small]),
    ];
    let all = builtin();
    for (name, mut prj, edits) in cases {
        let check = all.iter().find(|c| c.name == name).unwrap();
        assert!(matches!(&check.reads, openecraft_core::ext::Reads::Declared(d) if !d.areas.is_empty()), "{name} declares its areas");
        let mut cache = openecraft_core::analysis::QueryDb::default();
        let first = ask(&mut cache, check, &prj);
        let ran = cache.checks_mut().recomputed();
        // The project info, the revisions, the report blocks and the counter of ids are not read.
        prj.info.name.push('x');
        prj.revisions.push(Default::default());
        prj.report_blocks.push(Default::default());
        prj.next_id += 10;
        assert_eq!(ask(&mut cache, check, &prj), first, "{name}");
        assert_eq!(cache.checks_mut().recomputed(), ran, "{name}: nothing it reads changed");
        let (mut before, mut ran) = (first, ran);
        for edit in edits {
            edit(&mut prj);
            let found = ask(&mut cache, check, &prj);
            assert_ne!(found, before, "{name}: the edit changes its issues");
            assert_eq!(cache.checks_mut().recomputed(), ran + 1, "{name}: computed again");
            (before, ran) = (found, ran + 1);
        }
    }
}

/// The functions of the checks that declare their areas, on the whole project (as they ran when they read
/// everything).
fn on_the_whole_project(name: &str, prj: &Project, an: &Analysis) -> Vec<Issue> {
    match name {
        "devices" => check(prj, &an.index, &an.netlist),
        "accessories" => check_accessories(prj, &an.index),
        "busbars" => openecraft_core::panel::busbars::problems(prj, &an.netlist),
        "potentials" => check_potentials(prj, &an.netlist, &an.open),
        "plugs" => openecraft_core::plugs::problems(prj).into_iter().map(|(message, target)| Issue::plain(Severity::Warning, message, target)).collect(),
        "connectors" => openecraft_core::pinout::problems(prj),
        "temperature_rise" => openecraft_core::climate::rise::problems(prj),
        "separation" => openecraft_core::panel::separation::problems(prj, &an.netlist),
        "loads" => openecraft_core::loads::problems(prj, &an.netlist),
        "single_line" => openecraft_core::singleline::problems(prj, &an.index, &an.netlist).into_iter().map(|(severity, message, target)| Issue::plain(severity, message, target)).collect(),
        "twin_ferrules" => check_twin_ferrules(prj, &an.ends),
        "open_wire_ends" => check_open_wire_ends(prj),
        "orphan_definition_point" => openecraft_core::conndef::orphans(prj),
        "conflicting_definition_points" => [openecraft_core::conndef::conflicts(prj, &an.open), openecraft_core::conndef::drawn_plans(prj, &an.connections)].concat(),
        "fluid_and_process" => check_fluid_and_process(prj, &an.index, &an.open),
        "structure" => {
            let mut v: Vec<Issue> = openecraft_core::structure::problems(prj).into_iter().map(|message| Issue::plain(Severity::Warning, message, None)).collect();
            v.extend(openecraft_core::structure_boxes::problems(prj));
            v
        }
        "wires" => check_wires(prj, &an.netlist, &an.open),
        "terminal_strips_and_plc" => check_strips_and_plc(prj, &an.netlist),
        "letter_codes" => openecraft_core::letter_codes::problems(prj),
        "plc_hardware" => openecraft_core::plc_hw::problems(prj),
        "page_numbers" => check_page_numbers(prj),
        "interruption_directions" => check_interruption_directions(prj, &an.index),
        "readability" => check_readability(prj, &an.index, &an.netlist, &an.open),
        _ => unreachable!("{name}"),
    }
}

/// The demo with what no example has: twin ferrules chosen at a terminal with two wires, wires and cables too thin
/// and too long, an identifier of the structure management that is not defined, a PCT loop without an instrument, a
/// wire that ends open in the middle of a page whose frame is of the project, two notes on each other, a cable defined twice, a jumper on a
/// terminal that is not placed, a device of a letter-code class that does not exist and a PLC station on a bus system
/// that does not exist (so the PLC cards on the pages are not assigned to a station), a page with the name of
/// another and interruption points running from page to page, the first of them set to incoming.
fn odd_demo() -> Project {
    let mut odd = demo_project();
    let an = Analysis::build(&odd);
    let at = an.ends.points().find(|p| an.ends.wires_at(p).len() == 2).expect("a point with two wires").to_string();
    odd.layout.ferrules = true;
    let to = an.ends.wires_at(&at)[0].0.clone();
    openecraft_core::production::set_termination(&mut odd, &at, &to, Some(openecraft_core::production::Termination::TwinFerrule));
    odd.pages.iter_mut().flat_map(|p| p.wires.iter_mut()).for_each(|w| w.cross_section = "0.5 mm²".into());
    odd.cables.iter_mut().for_each(|c| (c.cross_section, c.length) = ("0.5 mm²".into(), 5000.0));
    odd.structures.define(openecraft_core::model::structure::Aspect::Function, "ZZ", "Defined");
    let mut unknown_class = openecraft_core::model::DeviceData::default();
    unknown_class.values.insert(openecraft_core::letter_codes::DEVICE_CLASS.into(), "no_such_class".into());
    odd.devices.insert("=UNDEFINED-K99".into(), unknown_class);
    odd.pct_loops.push(openecraft_core::model::process::PctLoop { name: "999".into(), ..Default::default() });
    let page = odd.pages.iter().position(|p| p.kind == PageKind::Schematic).expect("a schematic");
    let id = odd.new_id();
    let open = openecraft_core::model::Wire { id, a: openecraft_core::geom::P { x: 200.0, y: 271.0 }, b: openecraft_core::geom::P { x: 208.0, y: 271.0 }, ..Default::default() };
    odd.pages[page].wires.push(open);
    // A definition point on no wire.
    let point = odd.new_id();
    odd.pages[page].conn_defs.push(openecraft_core::model::ConnDef { id: point, pos: openecraft_core::geom::P { x: 2.0, y: 2.0 }, ..Default::default() });
    // Two points on one wire that contradict each other.
    for (x, color) in [(202.0, "BU"), (206.0, "RD")] {
        let point = odd.new_id();
        odd.pages[page].conn_defs.push(openecraft_core::model::ConnDef { id: point, pos: openecraft_core::geom::P { x, y: 271.0 }, line: id, t: (x - 200.0) / 8.0, color: color.into(), ..Default::default() });
    }
    let mut frame = openecraft_core::frame::of_page(&odd, page);
    (frame.name, frame.columns) = ("Odd".into(), 4);
    openecraft_core::frame::set(&mut odd, frame).expect("the frame of the project");
    odd.pages[page].frame = "Odd".into();
    let twice = odd.cables[0].clone();
    odd.cables.push(twice);
    let strip = openecraft_core::strips::strip_tags(&odd).into_iter().next().expect("a terminal strip");
    odd.strips.entry(strip).or_default().jumpers.insert("999".into(), 1);
    odd.plc.stations.push(openecraft_core::model::plc_hw::Station { name: "ZZ-PLC".into(), network: "NO-SUCH-BUS".into(), ..Default::default() });
    let last = odd.pages.len() - 1;
    odd.pages[last].name = odd.pages[0].name.clone();
    odd.xref.interruptions = InterruptionMode::Chain;
    let first = odd.pages.iter_mut().flat_map(|p| p.symbols.iter_mut()).find(|s| s.sym == "intr" && s.label == "24V").expect("an interruption point 24V");
    first.values.insert(openecraft_core::references::DIRECTION_PROPERTY.into(), "Incoming".into());
    for dx in [0.0, 4.0] {
        let id = odd.new_id();
        odd.pages[page].texts.push(openecraft_core::model::TextItem { id, pos: openecraft_core::geom::P { x: 150.0 + dx, y: 240.0 }, text: "Overlapping note".into(), ..Default::default() });
    }
    odd
}

/// The examples, the projects of [`with_what_the_checks_of_the_layout_and_the_plugs_find`] (bars apart, separated and
/// partitioned cabinets, a pin placed twice, a pin the part lacks and a loose accessory), the demo, a small benchmark
/// project and the demo with what no example has.
fn projects() -> Vec<(String, Project)> {
    let mut all: Vec<(String, Project)> = openecraft_core::sample::EXAMPLES.iter().map(|e| (e.key.to_string(), (e.build)())).collect();
    all.extend(with_what_the_checks_of_the_layout_and_the_plugs_find());
    all.push(("demo".into(), demo_project()));
    all.push(("benchmark".into(), openecraft_core::sample::bench_project(30, 1)));
    all.push(("demo with what no example has".into(), odd_demo()));
    all
}

#[test]
fn the_checks_that_declare_their_areas_find_what_they_found_on_the_whole_project() {
    let declared: Vec<Check> = builtin().into_iter().filter(|c| matches!(&c.reads, openecraft_core::ext::Reads::Declared(d) if !d.areas.is_empty())).collect();
    let names: Vec<&str> = declared.iter().map(|c| c.name.as_str()).collect();
    for name in ["twin_ferrules", "structure", "devices", "single_line", "fluid_and_process", "open_wire_ends", "wires", "terminal_strips_and_plc", "letter_codes", "plc_hardware", "accessories", "busbars", "potentials", "plugs", "connectors", "temperature_rise", "separation", "loads", "page_numbers", "interruption_directions", "readability", "orphan_definition_point", "conflicting_definition_points"] {
        assert!(names.contains(&name), "{name} declares its areas");
    }
    let mut found: BTreeMap<String, usize> = BTreeMap::new();
    for (key, prj) in projects() {
        let an = Analysis::build(&prj);
        let mut queries = openecraft_core::ext::CheckQueries::default();
        for c in &declared {
            let whole = on_the_whole_project(&c.name, &prj, &an);
            assert_eq!((c.run)(&prj, &an).unwrap(), whole, "{} on {key}", c.name);
            assert_eq!(queries.issues(c, &prj, &an).unwrap(), whole, "{} on {key}, as a query", c.name);
            *found.entry(c.name.clone()).or_default() += whole.len();
        }
        assert!(queries.undeclared().is_empty(), "{key}: {:?}", queries.undeclared());
    }
    // Equal because both found nothing would prove nothing.
    for c in &declared {
        assert!(found[&c.name] > 0, "{} finds something in one of the projects", c.name);
    }
}

/// An edit of a project.
type Edit = fn(&mut Project);

/// The issues of `check` in `prj` analysed with `cache`, through the queries of the cache, with no undeclared read.
fn ask(cache: &mut openecraft_core::analysis::QueryDb, check: &Check, prj: &Project) -> Vec<Issue> {
    let an = cache.analyse(prj);
    let found = cache.checks_mut().issues(check, prj, &an).unwrap();
    assert!(cache.checks_mut().undeclared().is_empty(), "{:?}", cache.checks_mut().undeclared());
    assert_eq!(found, on_the_whole_project(&check.name, prj, &an), "{}: as on the whole project", check.name);
    found
}

#[test]
fn the_wiring_checks_are_kept_by_an_unrelated_edit_and_run_again_after_an_edit_of_what_they_read() {
    // Each check with an edit of an area it reads that changes its issues.
    let edits: [(&str, Edit); 3] = [
        ("wires", |prj| {
            let twice = prj.cables[0].clone();
            prj.cables.push(twice);
        }),
        ("terminal_strips_and_plc", |prj| {
            let strip = openecraft_core::strips::strip_tags(prj).into_iter().next().expect("a terminal strip");
            prj.strips.entry(strip).or_default().jumpers.insert("999".into(), 1);
        }),
        ("letter_codes", |prj| {
            let tag = prj.pages.iter().flat_map(|p| &p.symbols).find(|s| !s.tag.is_empty()).expect("a device").tag.clone();
            prj.devices.entry(tag).or_default().values.insert(openecraft_core::letter_codes::DEVICE_CLASS.into(), "no_such_class".into());
        }),
    ];
    for (name, edit) in edits {
        let check = builtin().into_iter().find(|c| c.name == name).unwrap();
        let mut prj = demo_project();
        let mut cache = openecraft_core::analysis::QueryDb::default();
        let first = ask(&mut cache, &check, &prj);
        let ran = cache.checks_mut().recomputed();
        // The project info, the revisions, the report blocks and the counter of ids are not read.
        prj.info.name.push('x');
        prj.revisions.push(Default::default());
        prj.report_blocks.push(Default::default());
        prj.next_id += 10;
        assert_eq!(ask(&mut cache, &check, &prj), first, "{name}");
        assert_eq!(cache.checks_mut().recomputed(), ran, "{name}: nothing it reads changed");
        edit(&mut prj);
        assert_ne!(ask(&mut cache, &check, &prj), first, "{name}: the edit changes its issues");
        assert_eq!(cache.checks_mut().recomputed(), ran + 1, "{name}");
    }
}

/// A wire taken away changes the pages and the netlist at once (no edit changes the netlist alone): the checks
/// run again and find what they find on the whole project (`ask`).
#[test]
fn the_wiring_checks_run_again_after_a_wire_is_taken_away_and_find_what_the_whole_project_has() {
    let mut prj = demo_project();
    let checks: Vec<Check> = builtin().into_iter().filter(|c| ["wires", "terminal_strips_and_plc", "letter_codes"].contains(&c.name.as_str())).collect();
    assert_eq!(checks.len(), 3);
    let mut cache = openecraft_core::analysis::QueryDb::default();
    for c in &checks {
        ask(&mut cache, c, &prj);
    }
    let ran = cache.checks_mut().recomputed();
    let page = prj.pages.iter().position(|p| p.wires.len() > 1).expect("a page with wires");
    prj.pages[page].wires.pop();
    for c in &checks {
        ask(&mut cache, c, &prj);
    }
    assert_eq!(cache.checks_mut().recomputed(), ran + checks.len());
}

#[test]
fn the_plc_hardware_check_is_kept_by_an_unrelated_edit_and_runs_again_after_an_edit_of_the_plc() {
    let check = builtin().into_iter().find(|c| c.name == "plc_hardware").unwrap();
    let mut prj = demo_project();
    let mut cache = openecraft_core::analysis::QueryDb::default();
    let first = ask(&mut cache, &check, &prj);
    let ran = cache.checks_mut().recomputed();
    // The project info, the revisions, the report blocks and the counter of ids are not read.
    prj.info.name.push('x');
    prj.revisions.push(Default::default());
    prj.report_blocks.push(Default::default());
    prj.next_id += 10;
    assert_eq!(ask(&mut cache, &check, &prj), first);
    assert_eq!(cache.checks_mut().recomputed(), ran, "nothing it reads changed");
    // Two stations of one name.
    let station = openecraft_core::model::plc_hw::Station { name: "ZZ-PLC".into(), ..Default::default() };
    prj.plc.stations.extend([station.clone(), station]);
    assert_ne!(ask(&mut cache, &check, &prj), first, "the edit changes its issues");
    assert_eq!(cache.checks_mut().recomputed(), ran + 1);
}

#[test]
fn the_plc_hardware_check_follows_a_plc_card_placed_on_a_page() {
    // With a station, a PLC card on a page that is assigned to none is reported: the pages are read.
    let check = builtin().into_iter().find(|c| c.name == "plc_hardware").unwrap();
    let mut prj = demo_project();
    prj.plc.stations.push(openecraft_core::model::plc_hw::Station { name: "ZZ-PLC".into(), ..Default::default() });
    prj.plc_cards.values_mut().for_each(|c| c.station = "ZZ-PLC".into());
    let mut cache = openecraft_core::analysis::QueryDb::default();
    let first = ask(&mut cache, &check, &prj);
    let ran = cache.checks_mut().recomputed();
    let cards = openecraft_core::plc::cards(&prj);
    let (page, at) = prj.pages.iter().enumerate().find_map(|(pi, p)| p.symbols.iter().position(|s| cards.contains(&s.tag)).map(|si| (pi, si))).expect("a PLC card on a page");
    let mut card = prj.pages[page].symbols[at].clone();
    (card.id, card.tag) = (prj.next_id + 1000, "=ZZ-A99".into());
    prj.pages[page].symbols.push(card);
    let found = ask(&mut cache, &check, &prj);
    assert_ne!(found, first);
    assert!(found.iter().any(|i| i.message().contains("=ZZ-A99")), "{found:?}");
    assert_eq!(cache.checks_mut().recomputed(), ran + 1);
}

#[test]
fn a_makers_enclosure_model_of_another_size_is_reported() {
    // A maker's enclosure of 400 × 500 × 200 mm whose 3D model is 600 mm high.
    let mut prj = Project::default();
    let mut part = openecraft_core::parts::Part { number: "MAKER.BOX".into(), width: 400.0, height: 500.0, depth: 200.0, ..Default::default() };
    part.tech_data = "Enclosure system: compact".into();
    let mut mesh = openecraft_core::parts::Mesh3d::default();
    for tri in openecraft_core::parts::vec3::box_triangles([0.0; 3], [400.0, 600.0, 200.0]) {
        let base = mesh.vertices.len() as u32;
        mesh.vertices.extend(tri);
        mesh.triangles.push([base, base + 1, base + 2]);
    }
    part.model_3d = Some(mesh.into());
    prj.parts.push(part);
    let e = panel::new_enclosure(&mut prj, "MAKER.BOX", "+BOX");
    prj.layout.enclosures.push(e);
    let issues = check_enclosure_models(&prj);
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].severity, Severity::Warning);
    assert_eq!(issues[0].message(), "+BOX: the 3D model of MAKER.BOX is 400 x 600 x 200 mm, the enclosure 400 x 500 x 200 mm: it is not used, the 3D view shows plain walls");
    prj.layout.enclosures[0].height = 600.0;
    assert!(check_enclosure_models(&prj).is_empty());
    assert!(builtin().iter().any(|c| c.name == "enclosure_models"));
}

#[test]
fn the_declared_fluid_and_process_check_gives_the_issues_of_the_full_project() {
    use openecraft_core::analysis::QueryDb;
    let check = builtin().into_iter().find(|c| c.name == "fluid_and_process").unwrap();
    let mut projects = vec![demo_project(), openecraft_core::sample::bench_project(30, 1)];
    projects.extend(openecraft_core::sample::EXAMPLES.iter().map(|e| (e.build)()));
    let mut found = 0;
    for mut prj in projects {
        // A loop without an instrument and a link to a fluid device that is not drawn: issues in every project.
        prj.pct_loops.push(openecraft_core::model::process::PctLoop { name: "999".into(), ..Default::default() });
        prj.fluid.links.insert("-QM999".into(), vec!["-MB999".into()]);
        let mut cache = QueryDb::default();
        let an = cache.analyse(&prj);
        let full = check_fluid_and_process(&prj, &an.index, &an.open);
        assert_eq!(cache.checks_mut().issues(&check, &prj, &an).unwrap(), full, "{}", prj.info.name);
        assert!(cache.checks_mut().undeclared().is_empty(), "{:?}", cache.checks_mut().undeclared());
        found += full.len();
    }
    assert!(found > 0);
}

#[test]
fn a_foreign_key_of_a_deleted_object_is_reported() {
    let mut prj = Project::default();
    let page = prj.pages[0].id;
    prj.foreign_keys.put("eplan", "P1", Some(page));
    assert!(foreign_keys_without_object(&prj).is_empty());
    prj.foreign_keys.put("eplan", "P9", Some(999_999));
    let keys = foreign_keys_without_object(&prj);
    assert_eq!(keys, [("eplan".to_string(), "P9".to_string(), 999_999)]);
    let issues = check_foreign_keys(&keys);
    assert_eq!(issues.len(), 1);
    assert!(issues[0].message().contains("P9"));
}

#[test]
fn a_page_name_used_twice_is_reported_once_by_its_full_name() {
    use openecraft_core::model::structure::PageNumbers;
    let check = builtin().into_iter().find(|c| c.name == "page_numbers").expect("registered");
    let run = |prj: &Project| (check.run)(prj, &Analysis::build(prj)).unwrap();
    let mut prj = demo_project();
    assert!(run(&prj).is_empty());
    prj.pages[2].name = prj.pages[1].name.clone();
    let issues = run(&prj);
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert_eq!((issues[0].severity, issues[0].target), (Severity::Warning, Some((2, 0))));
    assert!(issues[0].message().contains(&prj.pages[1].name), "{}", issues[0].message());
    // Pages of different designations may share a number, whichever way the numbers count: cross references show
    // the designation where it differs.
    for numbers in [PageNumbers::PerSection, PageNumbers::PerDesignation] {
        prj.structures.page_numbers = numbers;
        prj.pages[2].designation.insert("document".into(), "EFS".into());
        prj.pages[1].designation.insert("document".into(), "EMA".into());
        assert!(run(&prj).is_empty(), "{numbers:?}");
        prj.pages[1].designation.insert("document".into(), "EFS".into());
        let issues = run(&prj);
        assert_eq!(issues.len(), 1, "{numbers:?}: {issues:?}");
        assert!(issues[0].message().contains("&EFS/"), "{}", issues[0].message());
    }
    // The verification leaves it to the check: one finding, and a project with it still passes.
    let found = openecraft_core::verify::verify_data(&prj);
    assert!(found.findings.iter().all(|f| !f.message.contains("used more than once")), "{:?}", found.findings);
    assert!(found.passed(), "{:?}", found.findings);
}

/// Pages `1`, `2`, … each with interruption points `24V` set to the directions given (`true` outgoing), from page to
/// page.
fn chain(pages: &[&[bool]]) -> Project {
    let mut prj = Project::default();
    prj.xref.interruptions = InterruptionMode::Chain;
    prj.pages.truncate(1);
    for (i, dirs) in pages.iter().enumerate() {
        if i > 0 {
            let id = prj.new_id();
            prj.pages.push(Page::new(id, "1", "", openecraft_core::model::PageKind::Schematic));
        }
        prj.pages[i].name = (i + 1).to_string();
        for (j, out) in dirs.iter().enumerate() {
            let id = prj.new_id();
            let mut s = SymbolInst { id, sym: "intr".into(), label: "24V".into(), pos: openecraft_core::geom::P { x: 40.0 + 40.0 * j as f32, y: 40.0 }, ..Default::default() };
            s.values.insert(openecraft_core::references::DIRECTION_PROPERTY.into(), if *out { "Outgoing" } else { "Incoming" }.into());
            prj.pages[i].symbols.push(s);
        }
    }
    prj
}

#[test]
fn interruption_points_against_their_direction_are_reported_from_page_to_page_only() {
    let check = builtin().into_iter().find(|c| c.name == "interruption_directions").expect("registered");
    let run = |prj: &Project| -> Vec<String> { (check.run)(prj, &Analysis::build(prj)).unwrap().iter().map(|i| i.message()).collect() };
    assert!(run(&chain(&[&[true], &[false, true], &[false]])).is_empty());
    let found = run(&chain(&[&[false], &[false]]));
    assert_eq!(found, ["Interruption point '24V' is set to incoming, but no earlier page has a point of its name"]);
    let found = run(&chain(&[&[true], &[true, true], &[false]]));
    assert_eq!(found, ["Interruption point '24V' goes on at page 2, where no point of its name comes in"]);
    let found = run(&chain(&[&[true], &[false, false], &[false]]));
    assert_eq!(found, ["Interruption point '24V' comes from page 2, where no point of its name goes out"]);
    let found = run(&chain(&[&[true], &[true]]));
    assert_eq!(found, ["Interruption point '24V' is set to outgoing, but no later page has a point of its name"]);
    // The first page goes on and the last comes in whatever their arrows, also as the page a point refers to: a first
    // point drawn incoming (its arrow to the left) without a direction set is no conflict for the next page.
    let mut drawn = chain(&[&[true], &[false, true], &[false]]);
    let first = &mut drawn.pages[0].symbols[0];
    first.values.clear();
    first.rot = 1;
    let at = openecraft_core::index::Loc { page: 0, sym_id: first.id, pos: first.pos };
    assert!(!openecraft_core::index::outgoing(&drawn, &at), "drawn incoming");
    assert!(run(&drawn).is_empty());
    // The directions count only from page to page; on one page the points refer to each other.
    let mut all = chain(&[&[false], &[false]]);
    all.xref.interruptions = InterruptionMode::All;
    assert!(run(&all).is_empty());
    assert!(run(&chain(&[&[false, false]])).is_empty());
    // The issues point at the interruption point.
    let prj = chain(&[&[false], &[false]]);
    let issues = (check.run)(&prj, &Analysis::build(&prj)).unwrap();
    assert!(!issues.is_empty() && issues.iter().all(|i| i.severity == Severity::Warning && i.target.is_some_and(|(p, id)| prj.pages[p].symbols.iter().any(|s| s.id == id))), "{issues:?}");
}

/// Roadmap F15.7, class 022: a placed symbol whose name resolves to no symbol is an error of the check `devices`.
#[test]
fn a_symbol_that_resolves_to_no_symbol_is_an_error() {
    let check = builtin().into_iter().find(|c| c.name == "devices").expect("registered");
    let unknown = |prj: &Project| -> Vec<Issue> { (check.run)(prj, &Analysis::build(prj)).unwrap().into_iter().filter(|i| i.message().starts_with("Unknown symbol")).collect() };
    let mut prj = demo_project();
    assert!(unknown(&prj).is_empty());
    let id = prj.new_id();
    prj.pages[1].symbols.push(SymbolInst { id, sym: "no_such_symbol".into(), ..Default::default() });
    let found = unknown(&prj);
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].severity, found[0].target), (Severity::Error, Some((1, id))));
}

#[test]
fn the_examples_and_the_demo_are_readable() {
    let mut all: Vec<(String, Project)> = openecraft_core::sample::EXAMPLES.iter().map(|e| (e.key.to_string(), (e.build)())).collect();
    all.push(("demo".into(), demo_project()));
    let mut problems = Vec::new();
    for (key, prj) in all {
        let an = Analysis::build(&prj);
        for i in check_readability(&prj, &an.index, &an.netlist, &an.open) {
            problems.push(format!("{key} page {}: {}", i.target.map_or(0, |t| t.0 + 1), i.message()));
        }
    }
    assert!(problems.is_empty(), "{} findings:\n{}", problems.len(), problems.join("\n"));
}

#[test]
fn readability_finds_on_the_parts_it_declares_what_it_finds_on_the_whole_project() {
    // The examples with the texts of their interruption points in their automatic places
    // beside them, not along the conductor: names and cross references run into the next point.
    let check = builtin().into_iter().find(|c| c.name == "readability").unwrap();
    let mut found = 0;
    for e in openecraft_core::sample::EXAMPLES.iter().take(14) {
        let mut prj = (e.build)();
        prj.pages.iter_mut().flat_map(|p| p.symbols.iter_mut()).filter(|s| s.sym == "intr").for_each(|s| (s.text_along, s.label_place, s.xref_place) = (false, None, None));
        let an = Analysis::build(&prj);
        let whole = check_readability(&prj, &an.index, &an.netlist, &an.open);
        assert_eq!((check.run)(&prj, &an).unwrap(), whole, "{}", e.key);
        found += whole.len();
    }
    assert!(found > 0);
}

#[test]
fn readability_warns_once_per_item_and_message_on_each_page() {
    // Three notes in a row, each on the ones before: the third runs into two texts of the
    // same name and is warned once. The same row on a second page is warned there too.
    let mut prj = Project::default();
    for dx in [0.0, 2.0, 4.0] {
        let id = prj.new_id();
        prj.pages[0].texts.push(openecraft_core::model::TextItem { id, pos: openecraft_core::geom::P { x: 150.0 + dx, y: 240.0 }, text: "Note".into(), ..Default::default() });
    }
    let page = prj.pages[0].clone();
    prj.pages.push(page);
    let an = Analysis::build(&prj);
    let issues = check_readability(&prj, &an.index, &an.netlist, &an.open);
    let ids: Vec<u64> = prj.pages[0].texts.iter().map(|t| t.id).collect();
    let targets: Vec<Option<(usize, u64)>> = issues.iter().map(|i| i.target).collect();
    assert_eq!(targets, [Some((0, ids[1])), Some((0, ids[2])), Some((1, ids[1])), Some((1, ids[2]))], "{issues:?}");
    assert!(issues.iter().all(|i| i.message() == "A text of \"Note\" overlaps a text of \"Note\""), "{issues:?}");
}

/// A check with an entry per page finds on each page what its whole run finds there (roadmap
/// F15.3): two texts on each other on a page of the demo.
#[test]
fn the_entries_per_page_find_what_the_whole_checks_find_on_each_page() {
    let mut prj = demo_project();
    let page = prj.pages.iter().position(|pg| pg.kind == PageKind::Schematic).unwrap();
    for (dx, text) in [(0.0, "First note"), (4.0, "Second note")] {
        let id = prj.new_id();
        prj.pages[page].texts.push(TextItem { id, pos: openecraft_core::geom::P { x: 150.0 + dx, y: 240.0 }, text: text.into(), ..Default::default() });
    }
    let an = openecraft_core::analysis::Analysis::build(&prj);
    let paged: Vec<Check> = builtin().into_iter().filter(|c| c.pages.is_some()).collect();
    assert!(paged.iter().any(|c| c.name == "readability"));
    for c in paged {
        assert_eq!(c.scope, openecraft_core::ext::Scope::Local, "{}", c.name);
        let whole: Vec<Issue> = (c.run)(&prj, &an).unwrap().into_iter().filter(|i| i.target.is_some()).collect();
        let one = c.pages.as_ref().unwrap();
        let by_page: Vec<Issue> = (0..prj.pages.len()).flat_map(|p| one(&prj, &an, &[p]).unwrap()).collect();
        assert_eq!(by_page, whole, "{}", c.name);
        let all: Vec<usize> = (0..prj.pages.len()).collect();
        assert_eq!(one(&prj, &an, &all).unwrap(), whole, "{} on all pages at once", c.name);
        assert!(!whole.is_empty() || c.name != "readability");
    }
}
