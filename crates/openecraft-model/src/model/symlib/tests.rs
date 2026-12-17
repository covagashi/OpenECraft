use super::*;

fn sym(key: &str, name: &str, library: &str) -> UserSymbol {
    UserSymbol { key: key.into(), name: name.into(), library: library.into(), ..Default::default() }
}

fn names(list: &SymbolList, library: &str) -> Vec<String> {
    list.library_order(library).into_iter().map(|i| list[i].name.clone()).collect()
}

#[test]
fn a_moved_symbol_keeps_its_place_in_its_library_and_the_others_keep_their_keys() {
    let mut list = SymbolList::default();
    list.extend([sym("user:c", "C", "L"), sym("user:x", "X", "Other"), sym("user:a", "A", "L"), sym("user:b", "B10", "L"), sym("user:b2", "B9", "L")]);
    assert_eq!(names(&list, "L"), ["A", "B9", "B10", "C"], "by name until moved");
    list.move_symbol("user:c", Some("user:a")).unwrap();
    assert_eq!(names(&list, "L"), ["C", "A", "B9", "B10"]);
    assert!(list[1].sort_key.is_empty(), "another library stays");
    let keys: Vec<String> = list.iter().map(|s| s.sort_key.clone()).collect();
    list.move_symbol("user:a", None).unwrap();
    assert_eq!(names(&list, "L"), ["C", "B9", "B10", "A"]);
    let changed = list.iter().zip(&keys).filter(|(s, k)| s.sort_key != **k).count();
    assert_eq!(changed, 1, "only the moved symbol got a new key");
    // A symbol added since comes after the keyed ones.
    list.push(sym("user:aa", "AA", "L"));
    assert_eq!(names(&list, "L"), ["C", "B9", "B10", "A", "AA"]);
    let json = serde_json::to_value(&list[1]).unwrap();
    assert!(json.get("sort_key").is_none(), "no key, nothing written");
}

#[test]
fn a_move_names_symbols_of_the_project_and_of_one_library() {
    let mut list = SymbolList::default();
    list.extend([sym("user:a", "A", "L"), sym("user:x", "X", "Other")]);
    assert!(list.move_symbol("user:none", None).unwrap_err().contains("user:none"));
    assert!(list.move_symbol("user:a", Some("user:x")).unwrap_err().contains("user:x"));
    assert!(list.iter().all(|s| s.sort_key.is_empty()), "a refused move changes nothing");
}

#[test]
fn a_step_among_the_shown_symbols_passes_only_the_shown_one() {
    let mut list = SymbolList::default();
    list.extend(["A1", "B", "A2", "C", "D"].map(|n| sym(&format!("user:{n}"), n, "L")));
    for key in ["user:A1", "user:B", "user:A2", "user:C", "user:D"] {
        list.move_symbol(key, None).unwrap();
    }
    // A search shows A1 and A2 only: down goes right after A2, not to the end.
    let shown = ["user:A1", "user:A2"];
    let (key, before) = list.move_step("user:A1", &shown, false).unwrap();
    assert_eq!(before.as_deref(), Some("user:C"));
    list.move_symbol(&key, before.as_deref()).unwrap();
    assert_eq!(names(&list, "L"), ["B", "A2", "A1", "C", "D"]);
    let shown = ["user:A2", "user:A1"];
    assert_eq!(list.move_step("user:A1", &shown, true), Some(("user:A1".into(), Some("user:A2".into()))));
    assert_eq!(list.move_step("user:A1", &shown, false), None);
    assert_eq!(list.move_step("user:A2", &shown, true), None);
    // Below the last symbol of the library: the end.
    assert_eq!(list.move_step("user:C", &["user:C", "user:D"], false), Some(("user:C".into(), None)));
}
