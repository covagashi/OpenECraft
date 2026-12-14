use super::*;

fn table() -> ByDevice<u32> {
    [("-K2", 2), ("-K1", 1), ("=A1-Q1", 3)].into_iter().map(|(t, v)| (t.to_string(), v)).collect()
}

#[test]
fn rows_come_in_the_order_of_their_tags() {
    let t = table();
    assert_eq!(t.keys().cloned().collect::<Vec<_>>(), ["-K1", "-K2", "=A1-Q1"]);
    assert_eq!(t.values().copied().collect::<Vec<_>>(), [1, 2, 3]);
    assert_eq!(t.iter().next_back().map(|(k, v)| (k.as_str(), *v)), Some(("=A1-Q1", 3)));
}

#[test]
fn mutable_walks_follow_the_order_of_tags_too() {
    let mut t = table();
    let mut seen = Vec::new();
    for (tag, row) in t.iter_mut() {
        seen.push(tag.clone());
        *row += 10;
    }
    assert_eq!(seen, ["-K1", "-K2", "=A1-Q1"]);
    assert_eq!(t.values().copied().collect::<Vec<_>>(), [11, 12, 13]);
}

#[test]
fn a_rename_keeps_the_id_and_the_row() {
    let mut t = table();
    t.set_id("-K1", 7);
    assert!(t.rename("-K1", "-K9"));
    assert_eq!((t.get("-K9"), t.id_of("-K9"), t.get("-K1")), (Some(&1), Some(7), None));
    assert!(!t.rename("-K2", "-K9"), "the target tag is in use");
    assert!(!t.rename("-K5", "-K6"), "no row to move");
    assert_eq!(t.keys().cloned().collect::<Vec<_>>(), ["-K2", "-K9", "=A1-Q1"]);
}

#[test]
fn ids_take_no_part_in_equality() {
    let (mut a, b) = (table(), table());
    a.set_id("-K1", 41);
    a.set_id("-K2", 42);
    assert_eq!(a, b);
    a.insert("-K3".into(), 4);
    assert_ne!(a, b);
}

#[test]
fn a_taken_id_moves_the_row_that_had_it_aside() {
    let mut t = table();
    t.set_id("-K1", 5);
    t.set_id("-K2", 5);
    assert_eq!((t.id_of("-K2"), t.get("-K1"), t.get("-K2")), (Some(5), Some(&1), Some(&2)));
    assert!(is_pending(t.id_of("-K1").unwrap()));
}

#[test]
fn entries_work_as_those_of_a_map() {
    let mut t = table();
    *t.entry("-K1".into()).or_default() += 5;
    *t.entry("-K7".into()).or_insert(70) += 1;
    match t.entry("-K2".into()) {
        Entry::Occupied(e) => assert_eq!(e.remove(), 2),
        Entry::Vacant(_) => panic!("a row"),
    }
    assert_eq!((t.get("-K1"), t.get("-K7"), t.get("-K2")), (Some(&6), Some(&71), None));
}

#[test]
fn it_is_written_as_a_map_by_tag() {
    let t = table();
    let json = serde_json::to_string(&t).unwrap();
    assert_eq!(json, r#"{"-K1":1,"-K2":2,"=A1-Q1":3}"#);
    assert_eq!(serde_json::from_str::<ByDevice<u32>>(&json).unwrap(), t);
}

#[test]
fn retain_and_extend() {
    let mut t = table();
    t.retain(|tag, _| tag.starts_with('-'));
    t.extend([("-K0".to_string(), 0)]);
    assert_eq!(t.values().copied().collect::<Vec<_>>(), [0, 1, 2]);
    assert_eq!(t.clone().into_iter().count(), 3);
}

#[test]
fn forgotten_ids_are_those_reading_the_table_gives() {
    let mut t = table();
    t.set_id("-K2", 42);
    t.forget_ids();
    let read: ByDevice<u32> = serde_json::from_str(&serde_json::to_string(&t).unwrap()).unwrap();
    let ids = |t: &ByDevice<u32>| t.keys().map(|tag| t.id_of(tag)).collect::<Vec<_>>();
    assert_eq!(ids(&t), ids(&read));
    assert!(ids(&t).iter().all(|id| id.is_some_and(is_pending)));
    assert_eq!((t.get("-K2"), t.len()), (Some(&2), 3));
}
