use super::*;

#[test]
fn between_sorts_between_its_neighbours() {
    for (a, b) in [("1", "2"), ("1", "3"), ("V", "W"), ("V", "V1"), ("0V", "1"), ("az", "b"), ("Vz", "W"), ("zzz", "zzzV"), ("A", "z")] {
        let k = between(a, b);
        assert!(a < k.as_str() && k.as_str() < b, "{a} < {k} < {b}");
        assert!(!k.ends_with('0'), "{k}");
    }
}

#[test]
fn between_at_the_start_and_the_end() {
    assert_eq!(between("", ""), "V");
    let first = between("", "1");
    assert!(!first.is_empty() && first.as_str() < "1", "{first}");
    let last = between("z", "");
    assert!(last.as_str() > "z", "{last}");
    let mut key = String::from("V");
    for _ in 0..100 {
        let next = between(&key, "");
        assert!(next > key);
        key = next;
    }
}

#[test]
fn a_key_never_ends_in_the_lowest_digit() {
    let mut keys = vec![String::new()];
    for _ in 0..200 {
        let k = between("", keys.last().unwrap());
        assert!(!k.ends_with('0'), "{k}");
        keys.push(k);
    }
    assert!(spread(500).iter().all(|k| !k.is_empty() && !k.ends_with('0')));
}

#[test]
fn a_thousand_inserts_at_one_place_stay_ordered() {
    // Always right after the same key, and always right before it.
    let (low, high) = ("A".to_string(), "B".to_string());
    let mut next = high.clone();
    let mut prev = low.clone();
    for _ in 0..1000 {
        let k = between(&low, &next);
        assert!(low < k && k < next, "{low} < {k} < {next}");
        next = k;
        let k = between(&prev, &high);
        assert!(prev < k && k < high, "{prev} < {k} < {high}");
        prev = k;
    }
    assert!(next.len() < 250 && prev.len() < 250, "{} {}", next.len(), prev.len());
}

#[test]
fn spread_is_ordered_and_short() {
    assert!(spread(0).is_empty());
    for n in [1, 2, 10, 61, 62, 1000, 100_000] {
        let keys = spread(n);
        assert_eq!(keys.len(), n);
        assert!(keys.windows(2).all(|w| w[0] < w[1]), "{n}");
        assert!(keys.iter().all(|k| k.len() <= 3), "{n}: {:?}", keys.last());
    }
    assert_eq!(spread(1), ["V"]);
}

#[test]
fn only_keys_of_the_digits_without_a_trailing_zero_are_valid() {
    assert!(valid("V") && valid("0V") && valid("az9"));
    for bad in ["", "0", "10", "-", "a~", "Ä"] {
        assert!(!valid(bad), "{bad:?}");
    }
    assert!(spread(100).iter().all(|k| valid(k)));
}

#[test]
fn a_move_keys_the_list_once_then_changes_only_the_moved_key() {
    let mut keys = vec![String::new(); 4];
    place(&mut keys, 3, Some(0));
    assert!(keys.iter().all(|k| valid(k)));
    assert!(keys[3] < keys[0] && keys[0] < keys[1] && keys[1] < keys[2], "{keys:?}");
    // In the order shown now, the first goes to the end.
    keys.sort();
    let before = keys.clone();
    place(&mut keys, 0, None);
    assert_eq!(keys[1..], before[1..], "only the moved key changed");
    assert!(keys[0] > keys[3]);
    // An item added since gets a key after the others; a foreign key is keyed anew.
    let mut keys = vec!["V".to_string(), "k".into(), String::new()];
    place(&mut keys, 1, Some(0));
    assert_eq!(keys[0], "V");
    assert!(keys[1] < keys[0] && keys[0] < keys[2], "{keys:?}");
    let mut keys = vec!["?".to_string(), "V".into()];
    place(&mut keys, 0, None);
    assert!(keys[1] < keys[0] && keys.iter().all(|k| valid(k)), "{keys:?}");
    // Before itself: nothing.
    let mut keys = vec![String::new(); 2];
    place(&mut keys, 1, Some(1));
    assert!(keys.iter().all(String::is_empty));
}
