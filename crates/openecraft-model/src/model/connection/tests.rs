use super::*;

#[test]
fn the_key_is_the_sorted_pair() {
    let key = ConnectionKey::new((34, 1), (12, 0));
    assert_eq!(key, ConnectionKey::new((12, 0), (34, 1)));
    assert_eq!(key.ends(), [(12, 0), (34, 1)]);
    assert_eq!(key.to_string(), "12:0-34:1");
    assert_ne!(key, ConnectionKey::new((12, 1), (34, 1)));
}

#[test]
fn the_text_form_reads_back_in_any_order() {
    let key = ConnectionKey::new((12, 0), (34, 1));
    assert_eq!(key.to_string().parse::<ConnectionKey>(), Ok(key));
    assert_eq!(" 34:1 - 12:0 ".parse::<ConnectionKey>(), Ok(key));
    for bad in ["", "12:0", "12-34", "12:0-34", "a:0-34:1", "12:0-34:x", "-1:0-34:1", "12:0-12:0"] {
        assert!(bad.parse::<ConnectionKey>().is_err(), "{bad}");
    }
}

#[test]
fn serde_writes_the_text_form() {
    let key = ConnectionKey::new((34, 1), (12, 0));
    let json = serde_json::to_string(&key).unwrap();
    assert_eq!(json, "\"12:0-34:1\"");
    assert_eq!(serde_json::from_str::<ConnectionKey>(&json).unwrap(), key);
    assert!(serde_json::from_str::<ConnectionKey>("\"12\"").is_err());
}

/// Two connections on one page: wires 10 (short) + 11 (long), and wire 12.
fn two_connections() -> Project {
    use crate::geom::p;
    let mut prj = Project::default();
    let pg = &mut prj.pages[0];
    pg.wires.push(Wire { id: 10, a: p(0.0, 0.0), b: p(10.0, 0.0), ..Default::default() });
    pg.wires.push(Wire { id: 11, a: p(10.0, 0.0), b: p(10.0, 40.0), ..Default::default() });
    pg.wires.push(Wire { id: 12, a: p(50.0, 0.0), b: p(90.0, 0.0), ..Default::default() });
    prj.fix_next_id();
    prj
}

const A: &[(usize, u64)] = &[(0, 10), (0, 11)];

fn number(prj: &Project, wires: &[(usize, u64)]) -> String {
    values_of(&definition_points_of(&Index::all(prj), wires)).number.text
}

#[test]
fn a_number_goes_onto_a_point_placed_for_it() {
    let mut prj = two_connections();
    assert_eq!(set_numbers(&mut prj, &[(A, "1"), (&[(0, 12)], "2")], false), 2);
    let pg = &prj.pages[0];
    assert_eq!(pg.conn_defs.len(), 2);
    let c = &pg.conn_defs[0];
    assert_eq!((c.line, c.t, c.hidden, c.fixed, c.pos), (11, 0.5, true, false, crate::geom::p(10.0, 20.0)), "in the middle of the longest wire");
    assert!(!c.fixes_number());
    assert_eq!((number(&prj, A), number(&prj, &[(0, 12)])), ("1".to_string(), "2".to_string()));
    // Again: the point takes the new number, no second one comes.
    assert_eq!(set_number(&mut prj, A, "7", true), 1);
    assert_eq!(prj.pages[0].conn_defs.len(), 2);
    assert!(prj.pages[0].conn_defs[0].fixes_number());
    assert_eq!(set_number(&mut prj, A, "7", true), 0, "nothing to change");
    // No number: the point goes.
    assert_eq!(set_number(&mut prj, A, "", false), 1);
    assert_eq!(prj.pages[0].conn_defs.iter().map(|c| c.line).collect::<Vec<_>>(), [12]);
    assert_eq!(number(&prj, A), "");
}

#[test]
fn a_point_placed_by_hand_takes_the_number_and_wins() {
    let mut prj = two_connections();
    // Two points placed for numbers (as the load of an older file leaves them) and a later point by hand.
    for (id, line, n) in [(1, 10, "3"), (2, 11, "4")] {
        let w = prj.pages[0].wires.iter().find(|w| w.id == line).unwrap().clone();
        prj.pages[0].conn_defs.push(ConnDef { id, pos: w.point_at(0.5), line, t: 0.5, hidden: true, number: n.into(), ..Default::default() });
    }
    assert_eq!(number(&prj, A), "3", "the lowest ID of those placed for a number");
    let w = prj.pages[0].wires[1].clone();
    prj.pages[0].conn_defs.push(ConnDef { id: 9, pos: w.point_at(0.25), line: 11, t: 0.25, number: "W7".into(), ..Default::default() });
    assert_eq!(number(&prj, A), "W7", "placed by hand first");
    let left = |prj: &Project| prj.pages[0].conn_defs.iter().map(|c| (c.id, c.number.clone(), c.fixes_number())).collect::<Vec<_>>();
    let before = prj.clone();
    set_number(&mut prj, A, "W8", true);
    assert_eq!(left(&prj), [(9, "W8".to_string(), true)], "the points placed for a number go");
    // An automatic number does not stay on the point placed by hand: the next numbering changes it.
    let mut prj = before;
    set_number(&mut prj, A, "8", false);
    assert_eq!(left(&prj), [(1, "8".to_string(), false), (9, String::new(), false)]);
}

#[test]
fn points_placed_for_a_number_collapse_into_one() {
    let mut prj = two_connections();
    for (id, line) in [(1, 10), (2, 11)] {
        let w = prj.pages[0].wires.iter().find(|w| w.id == line).unwrap().clone();
        prj.pages[0].conn_defs.push(ConnDef { id, pos: w.point_at(0.5), line, t: 0.5, hidden: true, number: "5".into(), ..Default::default() });
    }
    set_number(&mut prj, A, "6", false);
    assert_eq!(prj.pages[0].conn_defs.iter().map(|c| (c.id, c.number.as_str())).collect::<Vec<_>>(), [(1, "6")]);
}

#[test]
fn a_pre_planned_point_names_its_ends_and_keeps_them_through_a_save() {
    assert_eq!("12:3".parse::<PinKey>(), Ok(PinKey(12, 3)));
    assert!("12".parse::<PinKey>().is_err());
    let cd = ConnDef { id: 1, from: Some(PinKey(12, 0)), to: Some(PinKey(7, 1)), number: "W1".into(), ..Default::default() };
    let json = serde_json::to_value(&cd).unwrap();
    assert_eq!((json["from"].as_str(), json["to"].as_str()), (Some("12:0"), Some("7:1")));
    let back: ConnDef = serde_json::from_value(json).unwrap();
    assert_eq!(back.planned(), Some((PinKey(12, 0), PinKey(7, 1))));
    // On a line it is an ordinary point, and binding leaves a planned one alone.
    assert_eq!(ConnDef { line: 5, ..back.clone() }.planned(), None);
    let mut planned = back;
    planned.bind(&[Wire { id: 9, a: P::default(), b: crate::geom::p(10.0, 0.0), ..Default::default() }]);
    assert_eq!(planned.line, 0);
}

#[test]
fn the_check_of_contradicting_points_stays_switched_off_under_its_new_name() {
    let mut prj = Project::default();
    prj.check_settings.disabled = vec!["connection_definitions".into()];
    prj.check_settings.levels.insert("connection_definitions.0a1b2c".into(), crate::model::checks::Level::Error);
    prj.check_settings.levels.insert("orphan_definition_point.0a1b2c".into(), crate::model::checks::Level::Error);
    prj.check_settings.accepted.push(crate::model::checks::Accepted { id: "connection_definitions.0a1b2c:00000001:7".into(), ..Default::default() });
    prj.normalize();
    let cs = &prj.check_settings;
    assert_eq!(cs.disabled_checks(), ["conflicting_definition_points"]);
    assert_eq!(cs.message_levels().keys().map(String::as_str).collect::<Vec<_>>(), ["conflicting_definition_points.0a1b2c", "orphan_definition_point.0a1b2c"], "levels and accepted messages go with it");
    assert_eq!(cs.accepted[0].id, "conflicting_definition_points.0a1b2c:00000001:7");
}

/// Regression: a point with ends and a line is an ordinary one and keeps up with its wire.
#[test]
fn a_point_with_ends_on_a_line_is_bound_like_any_other() {
    let wires = [Wire { id: 9, a: P::default(), b: crate::geom::p(10.0, 0.0), ..Default::default() }];
    let ends = ConnDef { from: Some(PinKey(1, 0)), to: Some(PinKey(2, 0)), pos: crate::geom::p(5.0, 0.0), ..Default::default() };
    let mut points = vec![ConnDef { id: 1, line: 9, ..ends.clone() }, ConnDef { id: 2, ..ends }];
    crate::model::bind_points(&mut points, &wires);
    assert_eq!(points.iter().map(|c| (c.line, c.t)).collect::<Vec<_>>(), [(9, 0.5), (0, 0.0)]);
}
