use super::*;
use crate::sample::demo_project;

#[test]
fn matching_case_and_whole_words() {
    let q = Query::new("pump");
    assert!(q.matches("Pump 1") && q.matches("Waterpump"));
    let case = Query { case_sensitive: true, ..Query::new("pump") };
    assert!(!case.matches("Pump 1"));
    let word = Query { whole_word: true, ..Query::new("pump") };
    assert!(word.matches("Pump 1") && !word.matches("Waterpump") && !word.matches("pump_2"));
    assert_eq!(q.replace("Pump and pump", "Fan"), Some("Fan and Fan".to_string()));
    assert_eq!(q.replace("motor", "Fan"), None);
    assert!(!Query::new("").matches("anything"));
    assert_eq!(Query::new("ä").replace("Bär bär", "a"), Some("Bar bar".to_string()));
}

#[test]
fn finds_devices_texts_and_terminals() {
    let prj = demo_project();
    let hits = find(&prj, &Query::new("-K1"));
    assert!(hits.iter().any(|h| h.kind == Kind::Device && h.text == "-K1"));
    assert_eq!(hits.iter().filter(|h| h.kind == Kind::Device && h.text == "-K1").count(), 1, "one hit per device");
    let terminals = find(&prj, &Query { kinds: vec![Kind::Terminal], ..Query::new("-X1:") });
    assert_eq!(terminals.len(), 4);
    assert!(terminals.iter().all(|h| h.page.is_some() && h.item != 0));
    let parts = find(&prj, &Query { kinds: vec![Kind::Part], ..Query::new("GEN.") });
    assert!(!parts.is_empty());
    assert_eq!(Kind::from_code("wire_number"), Some(Kind::WireNumber));
    assert!(Kind::Text.replaceable() && !Kind::Device.replaceable());
}

#[test]
fn replace_changes_texts_but_not_released_pages() {
    let mut prj = demo_project();
    let page = prj.pages.iter().position(|p| p.symbols.iter().any(|s| !s.function_text.is_empty())).unwrap();
    let original = prj.pages[page].symbols.iter().find(|s| !s.function_text.is_empty()).unwrap().function_text.clone();
    let word = original.split_whitespace().next().unwrap().to_string();
    let q = Query { kinds: vec![Kind::FunctionText], ..Query::new(&word) };
    prj.pages.iter_mut().for_each(|p| p.locked = true);
    assert_eq!(replace(&mut prj, &q, "X"), 0, "released pages stay");
    prj.pages.iter_mut().for_each(|p| p.locked = false);
    assert!(replace(&mut prj, &q, "XYZ") > 0);
    assert!(find(&prj, &Query::new("XYZ")).iter().any(|h| h.kind == Kind::FunctionText));
}

#[test]
fn matches_ignoring_case_keep_their_place_when_lower_case_changes_lengths() {
    // ẞ is one byte longer than ß, İ one byte shorter than its lower case form: the
    // lengths even out, the positions do not.
    let q = Query::new("ab");
    assert_eq!(q.replace("\u{1E9E}ab\u{130}", "x"), Some("\u{1E9E}x\u{130}".to_string()));
    assert_eq!(Query::new("straße").replace("STRAẞE 1", "Weg"), Some("Weg 1".to_string()));
    // A match that ends inside the lower case form of one character is none.
    assert_eq!(Query::new("i").replace("\u{130}", "x"), None);
    let word = Query { whole_word: true, ..Query::new("ab") };
    assert!(word.matches("\u{1E9E} AB \u{130}") && !word.matches("\u{1E9E}AB"));
}

#[test]
fn terminals_on_a_level_of_their_symbol_are_found_by_their_key() {
    let mut prj = demo_project();
    let t = crate::strips::terminals(&prj, "-X1")[0].clone();
    let mut upper = prj.pages[t.page].symbols[t.sym].clone();
    upper.id = prj.new_id();
    upper.level = Some(2);
    prj.pages[t.page].symbols.push(upper);
    let hits = find(&prj, &Query { kinds: vec![Kind::Terminal], ..Query::new("-X1:1@2") });
    assert_eq!(hits.iter().map(|h| h.text.as_str()).collect::<Vec<_>>(), ["-X1:1@2"]);
}

fn with_power() -> Project {
    use crate::properties::{self, DataType, Group, Object, ObjectClass, PropDef};
    let mut prj = demo_project();
    let def = PropDef {
        key: "user.drive_power".into(),
        name: "Drive power".into(),
        class: ObjectClass::Device,
        group: Group::Drive,
        ty: DataType::Quantity,
        unit_group: "power".into(),
        unit: "kW".into(),
        ..Default::default()
    };
    properties::define(&mut prj, def).unwrap();
    properties::set(&mut prj, &Object::Device("-K1".into()), "user.drive_power", "5,5 kW").unwrap();
    properties::set(&mut prj, &Object::Device("-Q1".into()), "user.drive_power", "1800 W").unwrap();
    prj
}

fn tags(prj: &Project, q: &Query) -> Vec<String> {
    find(prj, q).into_iter().map(|h| h.text.split(':').next().unwrap_or_default().trim_start_matches("Device ").to_string()).collect()
}

#[test]
fn text_search_reads_the_values_of_defined_properties() {
    let prj = with_power();
    let hits = find(&prj, &Query { kinds: vec![Kind::Property], ..Query::new("5.5") });
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].kind, Kind::Property);
    assert!(hits[0].text.contains("-K1") && hits[0].text.contains("Drive power") && hits[0].text.contains("5.5 kW"), "{}", hits[0].text);
    assert!(hits[0].page.is_some() && hits[0].item != 0);
    // Without a kind it is part of the whole search; a value is no text to replace.
    assert!(find(&prj, &Query::new("5.5 kW")).iter().any(|h| h.kind == Kind::Property));
    assert!(!Kind::Property.replaceable());
}

#[test]
fn a_named_property_is_compared_in_any_unit() {
    let prj = with_power();
    let q = |property: &str, compare: &str| Query { kinds: vec![Kind::Property], property: property.into(), compare: compare.into(), ..Default::default() };
    assert_eq!(tags(&prj, &q("user.drive_power", "> 2 kW")), ["-K1"]);
    assert_eq!(tags(&prj, &q("drive_power", "< 2000 W")), ["-Q1"]);
    assert_eq!(tags(&prj, &q("Drive power", ">= 1.8 kW")).len(), 2);
    // A built-in property by its name, a bare number in its own unit.
    assert!(check(&prj, &q("device.rated_power", "> 0")).is_ok());
    // Text of the named property only.
    assert_eq!(tags(&prj, &Query { property: "user.drive_power".into(), ..Query::new("1.8") }), ["-Q1"]);
}

#[test]
fn an_unknown_property_or_a_comparison_without_one_is_refused() {
    let prj = with_power();
    let bad = |property: &str, compare: &str| check(&prj, &Query { property: property.into(), compare: compare.into(), ..Query::new("x") });
    assert!(bad("no_such", "> 1 kW").unwrap_err().contains("no_such"));
    assert!(bad("", "> 1 kW").is_err());
    assert!(bad("user.drive_power", "> ").is_err());
    assert!(bad("user.drive_power", "> 1 kW").is_ok());
    // A refused property finds nothing.
    assert!(find(&prj, &Query { kinds: vec![Kind::Property], property: "no_such".into(), ..Query::new("x") }).is_empty());
}

#[test]
fn finds_the_wire_number_of_a_definition_point() {
    use crate::geom::p;
    use crate::model::{ConnDef, Project, Wire};
    let mut prj = Project::default();
    prj.pages[0].wires.push(Wire { id: 10, a: p(40., 40.), b: p(80., 40.), ..Default::default() });
    prj.pages[0].conn_defs.push(ConnDef { id: 11, line: 10, t: 0.5, pos: p(60., 40.), number: "W7".into(), ..Default::default() });
    let hits = find(&prj, &Query { kinds: vec![Kind::WireNumber], ..Query::new("W7") });
    assert_eq!(hits.iter().map(|h| (h.item, h.text.as_str())).collect::<Vec<_>>(), [(10, "W7")]);
}
