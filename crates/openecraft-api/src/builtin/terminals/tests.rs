use super::*;
use crate::builtin::testing::*;

#[test]
fn a_new_strip_takes_spare_terminals_and_is_saved() {
    let mut s = new_session();
    assert_eq!(run(&mut s, "add_strip", json!({ "strip": " -X1 " })).unwrap()["strip"], "-X1");
    assert_eq!(run(&mut s, "list_strips", json!({})).unwrap()[0]["strip"], "-X1");
    for label in ["1", "2"] {
        let added = run(&mut s, "add_spare_terminal", json!({ "strip": "-X1" })).unwrap();
        assert_eq!(added["terminal"], label);
    }
    let strip = run(&mut s, "get_strip", json!({ "strip": "-X1" })).unwrap();
    let terminals = strip["terminals"].as_array().unwrap();
    assert_eq!(terminals.len(), 2);
    assert!(terminals.iter().all(|t| t["spare"] == true));
    let (saved, _) = openecraft_core::storage::join(&openecraft_core::storage::split(s.project().unwrap()).unwrap()).unwrap();
    assert_eq!(strips::strip_tags(&saved), ["-X1"]);
    assert_eq!(saved.strips["-X1"].spares, 2);
    // An empty strip is kept too.
    run(&mut s, "add_strip", json!({ "strip": "-X2" })).unwrap();
    let (saved, _) = openecraft_core::storage::join(&openecraft_core::storage::split(s.project().unwrap()).unwrap()).unwrap();
    assert_eq!(strips::strip_tags(&saved), ["-X1", "-X2"]);
}

#[test]
fn strips_are_added_only_with_free_tags() {
    let mut s = demo_session();
    let before = serde_json::to_value(s.project().unwrap()).unwrap();
    for tag in ["", "X2", "-X 2", "-X1", "-K1"] {
        assert!(run(&mut s, "add_strip", json!({ "strip": tag })).is_err(), "{tag}");
    }
    assert!(run(&mut s, "add_spare_terminal", json!({ "strip": "-X404" })).is_err());
    assert_eq!(serde_json::to_value(s.project().unwrap()).unwrap(), before);
    assert!(run(&mut s, "set_strip", json!({ "strip": "-X1", "spares": strips::MAX_SPARES + 1 })).is_err());
}

#[test]
fn strips_levels_jumpers_and_order() {
    let mut s = demo_session();
    let list = run(&mut s, "list_strips", json!({})).unwrap();
    assert_eq!(list[0]["strip"], "-X1");
    assert_eq!(list[0]["terminals"], 4);
    assert!(run(&mut s, "get_strip", json!({ "strip": "-X9" })).is_err());

    let strip = run(&mut s, "set_terminal", json!({ "strip": "-X1", "terminal": "2", "level": 2 })).unwrap();
    let blocks: Vec<Value> = strip["rail"].as_array().unwrap().iter().filter(|e| e["kind"] == "terminal").map(|e| e["terminals"].clone()).collect();
    assert_eq!(blocks[0], json!(["1", "2"]));
    assert_eq!(strip["terminals"][1]["level"], 2);
    assert!(run(&mut s, "set_terminal", json!({ "strip": "-X1", "terminal": "77", "level": 2 })).is_err());

    run(&mut s, "set_terminal", json!({ "strip": "-X1", "terminal": "1", "jumper": 5 })).unwrap();
    let strip = run(&mut s, "set_terminal", json!({ "strip": "-X1", "terminal": "2", "jumper": 5 })).unwrap();
    assert!(strip["jumpers"][0]["problem"].as_str().unwrap().contains("different levels"));
    let strip = run(&mut s, "set_jumper_kind", json!({ "strip": "-X1", "jumper": 5, "kind": "wire" })).unwrap();
    assert_eq!(strip["jumpers"][0]["kind"], "wire");
    assert!(strip["jumpers"][0]["problem"].is_null());
    assert!(run(&mut s, "set_jumper_kind", json!({ "strip": "-X1", "jumper": 5, "kind": "glue" })).is_err());

    let strip = run(&mut s, "set_strip", json!({ "strip": "-X1", "spares": 2, "order": "3,1,2,PE" })).unwrap();
    let order: Vec<&str> = strip["terminals"].as_array().unwrap().iter().map(|t| t["terminal"].as_str().unwrap()).collect();
    assert_eq!(&order[..4], ["3", "1", "2", "PE"]);
    assert_eq!(strip["terminals"].as_array().unwrap().len(), 6);
    assert!(run(&mut s, "set_strip", json!({ "strip": "-X1", "order": "9" })).is_err());
    let strip = run(&mut s, "renumber_strip", json!({ "strip": "-X1" })).unwrap();
    assert_eq!(strip["renumbered"], 3);
}

#[test]
fn terminals_with_one_designation_get_their_level_by_symbol() {
    let mut prj = openecraft_core::sample::demo_project();
    let first = strips::terminals(&prj, "-X1")[0].clone();
    for dx in [200.0, 240.0] {
        let id = prj.new_id();
        let mut sym = prj.pages[first.page].symbols[first.sym].clone();
        sym.id = id;
        sym.pos.x += dx;
        prj.pages[first.page].symbols.push(sym);
    }
    let mut s = with_project(prj);
    let strip = run(&mut s, "get_strip", json!({ "strip": "-X1" })).unwrap();
    let ones: Vec<&Value> = strip["terminals"].as_array().unwrap().iter().filter(|t| t["terminal"] == "1").collect();
    assert_eq!(ones.len(), 3);
    let (second, third) = (ones[1]["id"].as_u64().unwrap(), ones[2]["id"].as_u64().unwrap());

    run(&mut s, "set_terminal", json!({ "strip": "-X1", "terminal": "1", "id": second, "level": 2 })).unwrap();
    let strip = run(&mut s, "set_terminal", json!({ "strip": "-X1", "terminal": "1", "id": third, "level": 3 })).unwrap();
    let seen: Vec<(u64, String)> = strip["terminals"].as_array().unwrap().iter().filter(|t| t["terminal"] == "1").map(|t| (t["level"].as_u64().unwrap(), t["key"].as_str().unwrap().to_string())).collect();
    assert_eq!(seen, [(1, "1".to_string()), (2, "1@2".to_string()), (3, "1@3".to_string())]);
    let blocks: Vec<Value> = strip["rail"].as_array().unwrap().iter().filter(|e| e["kind"] == "terminal").map(|e| e["terminals"].clone()).collect();
    assert_eq!(blocks[0], json!(["1", "1@2", "1@3"]));

    // The jumper belongs to the symbol, not to the designation.
    let strip = run(&mut s, "set_terminal", json!({ "strip": "-X1", "terminal": "1", "id": second, "jumper": 4 })).unwrap();
    let jumpers: Vec<u64> = strip["terminals"].as_array().unwrap().iter().filter(|t| t["terminal"] == "1").map(|t| t["jumper"].as_u64().unwrap()).collect();
    assert_eq!(jumpers, [0, 4, 0]);

    // The symbol must carry the designation given; back to level 1 drops the level.
    assert!(run(&mut s, "set_terminal", json!({ "strip": "-X1", "terminal": "2", "id": second, "level": 2 })).is_err());
    let prj = s.project().unwrap().clone();
    assert_eq!(prj.pages[first.page].symbols.iter().find(|x| x.id == second).unwrap().level, Some(2));
}

#[test]
fn a_placed_strip_follows_the_blocks_of_its_levels() {
    // Terminal 1 drawn three times, the placed strip as long as its six blocks.
    let mut prj = openecraft_core::sample::demo_project();
    let first = strips::terminals(&prj, "-X1")[0].clone();
    for dx in [200.0, 240.0] {
        let id = prj.new_id();
        let mut sym = prj.pages[first.page].symbols[first.sym].clone();
        sym.id = id;
        sym.pos.x += dx;
        prj.pages[first.page].symbols.push(sym);
    }
    let six = strips::strip_length(&prj, "-X1");
    let (ei, item) = prj.layout.find_device("-X1").map(|(e, it)| (e, it.id)).unwrap();
    prj.layout.enclosures[ei].items.iter_mut().find(|i| i.id == item).unwrap().w = six;
    let ones: Vec<u64> = strips::terminals(&prj, "-X1").into_iter().filter(|t| t.label == "1").map(|t| t.id).collect();
    let mut s = with_project(prj);

    // Levels 2 and 3 for the copies: four blocks, and the strip two terminals shorter.
    run(&mut s, "set_terminal", json!({ "strip": "-X1", "terminal": "1", "id": ones[1], "level": 2 })).unwrap();
    run(&mut s, "set_terminal", json!({ "strip": "-X1", "terminal": "1", "id": ones[2], "level": 3 })).unwrap();
    let four = strips::strip_length(s.project().unwrap(), "-X1");
    assert!((six - four - 2.0 * 5.2).abs() < 0.01, "{six} {four}");
    let placed = run(&mut s, "get_panel_points", json!({ "id": item })).unwrap();
    let points = placed[0]["points"].as_array().unwrap();
    let x = |t: &str| points.iter().find(|p| p["terminal"] == t && p["pin"] == "1").and_then(|p| p["pos"][0].as_f64()).unwrap();
    // Each block keeps the width of its part.
    assert!((x("2") - x("1") - 5.2).abs() < 0.01, "{} {}", x("1"), x("2"));
    let prj = s.project().unwrap();
    assert!((prj.layout.enclosures[ei].item(item).unwrap().w - four).abs() < 0.01);
}

/// The demo with terminal 1 of -X1 drawn three times; returns the session and the ids
/// of the three symbols.
fn three_ones(prepare: impl FnOnce(&mut Project)) -> (Session, Vec<u64>) {
    let mut prj = openecraft_core::sample::demo_project();
    let first = strips::terminals(&prj, "-X1")[0].clone();
    for dx in [200.0, 240.0] {
        let id = prj.new_id();
        let mut sym = prj.pages[first.page].symbols[first.sym].clone();
        sym.id = id;
        sym.pos.x += dx;
        prj.pages[first.page].symbols.push(sym);
    }
    prepare(&mut prj);
    let ids = strips::terminals(&prj, "-X1").into_iter().filter(|t| t.label == "1").map(|t| t.id).collect();
    (with_project(prj), ids)
}

#[test]
fn a_jumper_follows_its_terminal_to_another_level() {
    let (mut s, ones) = three_ones(|_| {});
    run(&mut s, "set_terminal", json!({ "strip": "-X1", "terminal": "1", "id": ones[1], "level": 2, "jumper": 4 })).unwrap();
    run(&mut s, "set_terminal", json!({ "strip": "-X1", "terminal": "1", "id": ones[1], "level": 3 })).unwrap();
    let jumpers = s.project().unwrap().strips["-X1"].jumpers.clone();
    assert_eq!(jumpers.into_iter().collect::<Vec<_>>(), [("1@3".to_string(), 4)]);
    let an = openecraft_analysis::checked_analysis(s.project().unwrap());
    assert!(!an.issues.iter().any(|i| i.message().contains("which is not placed")));

    // A level another symbol has already is refused.
    assert!(run(&mut s, "set_terminal", json!({ "strip": "-X1", "terminal": "1", "id": ones[2], "level": 3 })).is_err());

    // Terminal 1@2 drawn twice: the jumper belongs to the key and stays with the symbol
    // that keeps it; the one moved to level 3 gets none, so no jumper bridges two levels.
    let (mut s, ones) = three_ones(|prj| {
        for t in strips::terminals(prj, "-X1").into_iter().filter(|t| t.label == "1").skip(1) {
            prj.pages[t.page].symbols[t.sym].level = Some(2);
        }
        prj.strips.entry("-X1".into()).or_default().jumpers.insert("1@2".into(), 4);
    });
    run(&mut s, "set_terminal", json!({ "strip": "-X1", "terminal": "1", "id": ones[2], "level": 3 })).unwrap();
    let jumpers = s.project().unwrap().strips["-X1"].jumpers.clone();
    assert_eq!(jumpers.into_iter().collect::<Vec<_>>(), [("1@2".to_string(), 4)]);
}

#[test]
fn a_symbol_is_found_by_its_id_and_its_key() {
    let (mut s, ones) = three_ones(|_| {});
    run(&mut s, "set_terminal", json!({ "strip": "-X1", "terminal": "1", "id": ones[1], "level": 2 })).unwrap();
    let strip = run(&mut s, "set_terminal", json!({ "strip": "-X1", "terminal": "1@2", "id": ones[1], "level": 3 })).unwrap();
    let row = strip["terminals"].as_array().unwrap().iter().find(|t| t["id"] == ones[1]).unwrap().clone();
    assert_eq!(row["key"], "1@3");
}

#[test]
fn a_symbol_level_under_a_level_of_the_strip_says_so() {
    // An older project: designation 3 on level 2 by the strip. A level by id is refused
    // and says where the level comes from; without id it goes to the designation.
    let (mut s, _) = three_ones(|prj| {
        prj.strips.entry("-X1".into()).or_default().levels.insert("3".into(), 2);
    });
    let three = strips::terminals(s.project().unwrap(), "-X1").into_iter().find(|t| t.label == "3").unwrap();
    let before = s.project().unwrap().clone();
    let err = run(&mut s, "set_terminal", json!({ "strip": "-X1", "terminal": "3", "id": three.id, "level": 1 })).unwrap_err();
    assert!(err.contains("has its level from the strip"), "{err}");
    assert_eq!(s.project().unwrap(), &before);
    let strip = run(&mut s, "set_terminal", json!({ "strip": "-X1", "terminal": "3", "level": 1 })).unwrap();
    let row = strip["terminals"].as_array().unwrap().iter().find(|t| t["id"] == three.id).unwrap().clone();
    assert_eq!((row["level"].clone(), row["key"].clone()), (json!(1), json!("3")));
    // Without a level of the strip, level 1 leaves nothing on the symbol.
    let (mut s, _) = three_ones(|_| {});
    let two = strips::terminals(s.project().unwrap(), "-X1").into_iter().find(|t| t.label == "2").unwrap();
    run(&mut s, "set_terminal", json!({ "strip": "-X1", "terminal": "2", "id": two.id, "level": 2 })).unwrap();
    run(&mut s, "set_terminal", json!({ "strip": "-X1", "terminal": "2", "id": two.id, "level": 1 })).unwrap();
    let prj = s.project().unwrap();
    assert!(prj.pages.iter().flat_map(|p| &p.symbols).all(|x| x.level.is_none()));
}

#[test]
fn spare_terminals_refit_a_placed_strip() {
    // A strip placed at the length of its blocks takes the length of its blocks with the new
    // spares; one made longer by hand keeps its length.
    let mut s = demo_session();
    let (ei, id, length) = { let prj = s.project().unwrap(); let (ei, it) = prj.layout.find_device("-X1").unwrap(); (ei, it.id, strips::strip_length(prj, "-X1")) };
    s.project_mut().unwrap().layout.enclosures[ei].items.iter_mut().find(|i| i.id == id).unwrap().w = length;
    run(&mut s, "set_strip", json!({ "strip": "-X1", "spares": 3 })).unwrap();
    let prj = s.project().unwrap();
    let now = strips::strip_length(prj, "-X1");
    assert!(now > length + 0.01, "{length} -> {now}");
    assert!((prj.layout.enclosures[ei].item(id).unwrap().w - now).abs() < 0.01);
    let by_hand = now + 50.0;
    s.project_mut().unwrap().layout.enclosures[ei].items.iter_mut().find(|i| i.id == id).unwrap().w = by_hand;
    run(&mut s, "set_strip", json!({ "strip": "-X1", "spares": 1 })).unwrap();
    assert_eq!(s.project().unwrap().layout.enclosures[ei].item(id).unwrap().w, by_hand);
}

#[test]
fn a_level_given_by_key_goes_to_its_symbols() {
    let (mut s, ones) = three_ones(|_| {});
    run(&mut s, "set_terminal", json!({ "strip": "-X1", "terminal": "1", "id": ones[1], "level": 2, "jumper": 6 })).unwrap();
    let strip = run(&mut s, "set_terminal", json!({ "strip": "-X1", "terminal": "1@2", "level": 3 })).unwrap();
    let keys: Vec<&str> = strip["terminals"].as_array().unwrap().iter().filter(|t| t["terminal"] == "1").map(|t| t["key"].as_str().unwrap()).collect();
    assert_eq!(keys, ["1", "1", "1@3"]);
    let data = &s.project().unwrap().strips["-X1"];
    assert!(data.levels.is_empty(), "no level stored under a key: {:?}", data.levels);
    assert_eq!(data.jumpers.get("1@3"), Some(&6));
}

#[test]
fn a_designation_drawn_only_on_upper_levels_is_no_key() {
    // Terminal 2 only on levels 2 and 3: "2" without id names no terminal.
    let mut prj = openecraft_core::sample::demo_project();
    let two = strips::terminals(&prj, "-X1").into_iter().find(|t| t.label == "2").unwrap();
    prj.pages[two.page].symbols[two.sym].level = Some(2);
    let mut s = with_project(prj);
    let before = s.project().unwrap().clone();
    assert!(run(&mut s, "set_terminal", json!({ "strip": "-X1", "terminal": "2", "level": 3 })).is_err());
    assert!(run(&mut s, "set_terminal", json!({ "strip": "-X1", "terminal": "2", "jumper": 4 })).is_err());
    assert_eq!(s.project().unwrap(), &before);
    // A level taken by a symbol is refused by designation too.
    let mut prj = openecraft_core::sample::demo_project();
    let three = strips::terminals(&prj, "-X1").into_iter().find(|t| t.label == "3").unwrap();
    let mut b = prj.pages[three.page].symbols[three.sym].clone();
    b.id = prj.new_id();
    b.level = Some(2);
    prj.pages[three.page].symbols.push(b);
    let mut s = with_project(prj);
    assert!(run(&mut s, "set_terminal", json!({ "strip": "-X1", "terminal": "3", "level": 2 })).is_err());
}

#[test]
fn a_level_by_designation_is_set_as_the_strip_window_sets_it() {
    // -X1:1 with a copy on level 2: level 3 for "1" goes to its symbol, as in the window.
    let (mut s, ones) = three_ones(|_| {});
    run(&mut s, "set_terminal", json!({ "strip": "-X1", "terminal": "1", "id": ones[2], "level": 2 })).unwrap();
    let mut window = s.project().unwrap().clone();
    let t = strips::terminals(&window, "-X1").into_iter().find(|t| t.id == ones[0]).unwrap();
    strips::set_level(&mut window, "-X1", &t, 3).unwrap();
    // ones[0] and ones[1] share key 1: both go, the window moves the one it shows.
    run(&mut s, "set_terminal", json!({ "strip": "-X1", "terminal": "1", "level": 3 })).unwrap();
    let level_of = |prj: &Project, id: u64| strips::terminals(prj, "-X1").into_iter().find(|t| t.id == id).unwrap().level;
    assert_eq!(level_of(s.project().unwrap(), ones[0]), level_of(&window, ones[0]));
    assert_eq!(level_of(s.project().unwrap(), ones[0]), 3);
}

#[test]
fn set_properties_takes_a_terminal_number_with_a_level_as_its_key() {
    let mut s = demo_session();
    let id = strips::terminals(s.project().unwrap(), "-X1")[0].id;
    run(&mut s, "set_properties", json!({ "object": format!("function:{id}"), "values": { "terminal.number": "7@2" } })).unwrap();
    let t = strips::terminals(s.project().unwrap(), "-X1").into_iter().find(|t| t.id == id).unwrap();
    assert_eq!((t.label.as_str(), t.level), ("7", 2));
}

#[test]
fn level_one_for_a_mixed_designation_is_set_as_the_window_sets_it() {
    // p2: designation 2 on level 3 by the strip and a copy of it on level 2 by its symbol
    // (a mixed project file): level 1 without id clears the level of the strip, as the
    // terminal strip window does.
    let mut prj = openecraft_core::sample::demo_project();
    let t = strips::terminals(&prj, "-X1").into_iter().find(|t| t.label == "2").unwrap();
    let mut copy = prj.pages[t.page].symbols[t.sym].clone();
    copy.id = prj.new_id();
    copy.pos.x += 200.0;
    copy.level = Some(2);
    prj.pages[t.page].symbols.push(copy);
    prj.strips.entry("-X1".into()).or_default().levels.insert("2".into(), 3);
    let mut window = prj.clone();
    strips::set_level(&mut window, "-X1", &t, 1).unwrap();
    let mut s = with_project(prj);
    run(&mut s, "set_terminal", json!({ "strip": "-X1", "terminal": "2", "level": 1 })).unwrap();
    assert_eq!(s.project().unwrap().strips["-X1"].levels, window.strips["-X1"].levels);
    assert!(!s.project().unwrap().strips["-X1"].levels.contains_key("2"));
}

#[test]
fn a_terminal_placed_with_a_key_takes_no_jumper_left_behind() {
    // p3: a deleted terminal 4 left jumper 9; a new terminal placed as 7@2 (first numbered
    // 4) does not take it.
    let mut prj = openecraft_core::sample::demo_project();
    prj.strips.entry("-X1".into()).or_default().jumpers.insert("4".into(), 9);
    let page = prj.pages[strips::terminals(&prj, "-X1")[0].page].name.clone();
    let mut s = with_project(prj);
    let out = run(&mut s, "place_symbol", json!({ "page": page, "symbol": "term", "tag": "-X1", "label": "7@2", "x": 300.0, "y": 100.0 })).unwrap();
    assert_eq!((out["label"].clone(), out["level"].clone()), (json!("7"), json!(2)));
    let jumpers = s.project().unwrap().strips["-X1"].jumpers.clone();
    assert_eq!(jumpers.into_iter().collect::<Vec<_>>(), [("4".to_string(), 9)]);
}

#[test]
fn a_jumper_given_with_a_level_goes_to_the_new_key() {
    // probe a: 1, 2 and 1@3 (designation 1 has levels on its symbols). Level 2 and jumper 5
    // for "1" without id: the jumper is the one of 1@2.
    let (mut s, _) = three_ones(|prj| {
        let t = strips::terminals(prj, "-X1").into_iter().filter(|t| t.label == "1").nth(2).unwrap();
        prj.pages[t.page].symbols[t.sym].level = Some(3);
        let t = strips::terminals(prj, "-X1").into_iter().filter(|t| t.label == "1").nth(1).unwrap();
        prj.pages[t.page].symbols[t.sym].label = "2".into();
    });
    run(&mut s, "set_terminal", json!({ "strip": "-X1", "terminal": "1", "level": 2, "jumper": 5 })).unwrap();
    let p = s.project().unwrap();
    assert_eq!(p.strips["-X1"].jumpers.iter().map(|(k, j)| (k.as_str(), *j)).collect::<Vec<_>>(), [("1@2", 5)]);
    let an = openecraft_analysis::checked_analysis(p);
    assert!(!an.issues.iter().any(|i| i.message().contains("which is not placed")));
}

#[test]
fn a_level_that_did_not_fit_shows_as_no_level() {
    // A symbol holding 255 (a level of a project file that did not fit) answers null.
    let mut prj = openecraft_core::sample::demo_project();
    let t = strips::terminals(&prj, "-X1")[0].clone();
    prj.pages[t.page].symbols[t.sym].level = Some(255);
    let symbols = prj.symbol_table();
    assert_eq!(crate::builtin::common::symbol_json(&prj, &symbols, &prj.pages[t.page].symbols[t.sym])["level"], json!(null));
}

#[test]
fn only_terminals_answer_a_level() {
    // A level field on a symbol that is no terminal is no level.
    let mut prj = openecraft_core::sample::demo_project();
    let symbols = prj.symbol_table();
    let (pi, si) = prj.pages.iter().enumerate().find_map(|(pi, p)| p.symbols.iter().position(|s| symbols.get(&s.sym).is_some_and(|d| d.func != openecraft_core::symbols::Func::Terminal)).map(|si| (pi, si))).unwrap();
    prj.pages[pi].symbols[si].level = Some(2);
    assert_eq!(crate::builtin::common::symbol_json(&prj, &symbols, &prj.pages[pi].symbols[si])["level"], json!(null));
}

#[test]
fn the_terminal_commands_make_typed_steps_that_undo() {
    use crate::builtin::step_testing::{setup, step};
    let (p, prj) = setup();
    for name in ["list_strips", "get_strip", "set_terminal", "set_jumper_kind", "set_strip", "move_terminal", "renumber_strip", "renumber_jumpers"] {
        assert!(crate::builtin::TYPED.contains(&name) && p.command(name).unwrap().ctx.is_some(), "{name}");
    }
    let jumpered = step(&p, &prj, "set_terminal", json!({ "strip": "-X1", "terminal": "1", "jumper": 5 }), true, &[]);
    step(&p, &prj, "set_terminal", json!({ "strip": "-X1", "terminal": "2", "level": 2 }), true, &[]);
    step(&p, &jumpered, "set_jumper_kind", json!({ "strip": "-X1", "jumper": 5, "kind": "wire" }), true, &[]);
    step(&p, &prj, "set_strip", json!({ "strip": "-X1", "spares": 2, "order": "3,1,2,PE", "automatic_accessories": false }), true, &[]);
    let mut shuffled = prj.clone();
    shuffled.strips.entry("-X1".into()).or_default().order = vec!["3".into(), "1".into(), "2".into(), "PE".into()];
    step(&p, &shuffled, "renumber_strip", json!({ "strip": "-X1" }), true, &[]);
    step(&p, &prj, "move_terminal", json!({ "strip": "-X1", "terminal": "3", "before": "1" }), true, &[]);
}

#[test]
fn a_terminal_is_moved_before_another_by_a_command() {
    let mut s = demo_session();
    let order = |strip: &Value| strip["terminals"].as_array().unwrap().iter().map(|t| t["terminal"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    let strip = run(&mut s, "move_terminal", json!({ "strip": "-X1", "terminal": "3", "before": "1" })).unwrap();
    assert_eq!(order(&strip), ["3", "1", "2", "PE"]);
    // Without before: to the end; an empty before names a terminal without designation.
    let strip = run(&mut s, "move_terminal", json!({ "strip": "-X1", "terminal": "1" })).unwrap();
    assert_eq!(order(&strip), ["3", "2", "PE", "1"]);
    assert!(run(&mut s, "move_terminal", json!({ "strip": "-X1", "terminal": "2", "before": "" })).is_err());
    assert!(run(&mut s, "move_terminal", json!({ "strip": "-X1", "terminal": "9", "before": "1" })).unwrap_err().contains("No terminal 9"));
    assert!(run(&mut s, "move_terminal", json!({ "strip": "-X1", "terminal": "1", "before": "9" })).unwrap_err().contains("No terminal 9"));
    assert!(run(&mut s, "move_terminal", json!({ "strip": "-X9", "terminal": "1" })).is_err());
    // An empty order sorts the strip by designation again.
    let strip = run(&mut s, "set_strip", json!({ "strip": "-X1", "order": "" })).unwrap();
    assert_eq!(order(&strip), ["1", "2", "3", "PE"]);
}

#[test]
fn a_terminal_on_a_level_of_its_symbol_is_moved_by_its_key() {
    let mut s = demo_session();
    let id = run(&mut s, "get_strip", json!({ "strip": "-X1" })).unwrap()["terminals"][2]["id"].as_u64().unwrap();
    run(&mut s, "set_terminal", json!({ "strip": "-X1", "terminal": "3", "id": id, "level": 2 })).unwrap();
    let strip = run(&mut s, "move_terminal", json!({ "strip": "-X1", "terminal": "3@2", "before": "1" })).unwrap();
    assert_eq!(strip["terminals"][0]["key"], "3@2");
}

/// Adds a terminal with designation `label` to -X1 of the session.
fn add_terminal(s: &mut Session, label: &str) {
    let prj = s.project_mut().unwrap();
    let t = strips::terminals(prj, "-X1")[0].clone();
    let mut sym = prj.pages[t.page].symbols[t.sym].clone();
    sym.id = prj.new_id();
    sym.label = label.into();
    sym.pos.x += 300.0;
    prj.pages[t.page].symbols.push(sym);
}

/// #561 review: the buttons named an empty designation as `before`, which the command
/// took for the end, and lost designations with blanks around them.
#[test]
fn terminals_without_designation_or_with_blanks_are_moved_as_written() {
    let mut s = demo_session();
    add_terminal(&mut s, "");
    let order = |strip: &Value| strip["terminals"].as_array().unwrap().iter().map(|t| t["terminal"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    // 1 one place up, before the terminal without designation, as the strip window moves it.
    let (terminal, before) = strips::step(s.project().unwrap(), "-X1", 1, true).unwrap();
    assert_eq!((terminal.as_str(), before.as_deref()), ("1", Some("")));
    let strip = run(&mut s, "move_terminal", json!({ "strip": "-X1", "terminal": terminal, "before": before })).unwrap();
    assert_eq!(order(&strip), ["1", "", "2", "3", "PE"]);
    // A designation with blanks: as written, else without the blanks.
    add_terminal(&mut s, " 5");
    let strip = run(&mut s, "move_terminal", json!({ "strip": "-X1", "terminal": " 5", "before": "1" })).unwrap();
    assert_eq!(order(&strip)[0], " 5");
    let strip = run(&mut s, "move_terminal", json!({ "strip": "-X1", "terminal": "5" })).unwrap();
    assert_eq!(order(&strip).last().map(String::as_str), Some(" 5"));
}

#[test]
fn the_strip_reads_run_through_a_context_and_change_nothing() {
    use crate::builtin::step_testing::{attempt, refused, Chain};
    let c = Chain::new(openecraft_core::sample::demo_project());
    c.reads(CTX_COMMANDS, &[("list_strips", json!({})), ("get_strip", json!({ "strip": "-X1" }))]);
    let read = |name: &str, args| attempt(&c.plugins, &c.prj, name, args).0.unwrap();
    let list = read("list_strips", json!({}));
    assert_eq!((list[0]["strip"].as_str(), list[0]["terminals"].as_u64()), (Some("-X1"), Some(4)));
    let strip = read("get_strip", json!({ "strip": "-X1" }));
    assert_eq!((strip["strip"].as_str(), strip["terminals"].as_array().unwrap().len()), (Some("-X1"), 4));
    // A failing read changes nothing and makes no step.
    assert!(refused(&c.plugins, &c.prj, "get_strip", json!({ "strip": "-X9" })).contains("-X9"));
}
