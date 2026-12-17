use super::*;
use crate::builtin::step_testing::{setup, step};
use crate::builtin::testing::*;

#[test]
fn the_single_line_commands_make_typed_steps_that_undo() {
    let mut s = new_session();
    let id = s.project().unwrap().pages.iter().map(|pg| pg.id).max().unwrap() + 1000;
    s.project_mut().unwrap().pages.push(openecraft_core::model::Page::new(id, "SL", "", openecraft_core::model::PageKind::Overview));
    run(&mut s, "place_symbol", json!({ "page": "SL", "symbol": "sl_cb", "x": 40, "y": 40, "tag": "-Q1" })).unwrap();
    run(&mut s, "place_symbol", json!({ "page": "SL", "symbol": "sl_motor", "x": 40, "y": 64, "tag": "-M1" })).unwrap();
    run(&mut s, "add_wire", json!({ "page": "SL", "points": [[40, 48], [40, 56]] })).unwrap();
    let (p, _) = setup();
    let prj = step(&p, s.project().unwrap(), "single_line_to_schematic", json!({ "page": "SL" }), true, &[]);
    // Function text of a single-line symbol is copied to the schematic.
    let mut texted = prj.clone();
    let sl = texted.pages.iter().position(|pg| pg.name == "SL").unwrap();
    texted.pages[sl].symbols[0].function_text = "Main switch".into();
    let synced = step(&p, &texted, "sync_single_line", json!({}), true, &[]);
    assert_ne!(synced, texted);
}

#[test]
fn a_schematic_becomes_a_single_line_diagram_as_a_typed_step() {
    let s = demo_session();
    let (p, _) = setup();
    let first = s.project().unwrap().pages[0].name.clone();
    step(&p, s.project().unwrap(), "schematic_to_single_line", json!({ "page": first }), true, &[]);
}
