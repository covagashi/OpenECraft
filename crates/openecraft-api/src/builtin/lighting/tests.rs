use super::*;
use crate::builtin::testing::*;
use openecraft_core::analysis::Analysis;
use openecraft_core::issue::Severity;

const IES: &str = "IESNA:LM-63-2002\n[LUMINAIRE] Test downlight\nTILT=NONE\n1 1000 1 3 1 1 2 0.1 0.1 0\n1 1 10\n0 45 90\n0\n300 200 0\n";

/// A new project with the room +R1 (4 × 3 m, 2.8 m high) and a generic ceiling light in
/// its middle; gives the light's item.
fn lit_room() -> (Session, u64) {
    let mut s = new_session();
    run(&mut s, "add_room", json!({ "name": "+R1", "width": 4000, "depth": 3000, "height": 2800 })).unwrap();
    let item = place(&mut s, "+R1", "GEN.LAMP-CEILING-LED", [2000.0, 1500.0]);
    (s, item)
}

/// Puts part `part` at point `at` of the floor plan of a room.
fn place(s: &mut Session, room: &str, part: &str, at: [f32; 2]) -> u64 {
    let prj = s.project_mut().unwrap();
    let ri = room_index(prj, room).unwrap();
    let q = panel::site_poses(prj)[ri].apply([at[0], 0.0, at[1]]);
    openecraft_core::installation::place(prj, ri, part, [q[0], q[2]]).unwrap()
}

fn lighting_issues(s: &Session) -> Vec<(Severity, String)> {
    let prj = s.project().unwrap();
    s.plugins.check(prj, &Analysis::build(prj)).into_iter().filter(|i| i.check == "lighting").map(|i| (i.severity, i.message())).collect()
}

#[test]
fn the_rooms_are_listed_with_their_inputs_and_luminaires() {
    let (mut s, item) = lit_room();
    let list = run(&mut s, "list_lighting", json!({})).unwrap();
    let r = &list[0];
    assert_eq!((r["room"].as_str(), r["area"].as_f64(), r["height"].as_f64()), (Some("+R1"), Some(12.0), Some(2800.0)));
    assert_eq!((r["use"].as_str(), &r["use_name"], &r["required"], &r["ugr_limit"]), (Some(""), &Value::Null, &Value::Null, &Value::Null));
    assert_eq!((r["plane"].as_f64(), r["wall_zone"].as_f64(), r["grid"].as_f64()), (Some(750.0), Some(500.0), Some(0.0)));
    let close = |v: &Value, want: f64| (v.as_f64().unwrap() - want).abs() < 1e-6;
    assert!(close(&r["reflectances"]["ceiling"], 0.7) && close(&r["reflectances"]["walls"], 0.5) && close(&r["reflectances"]["floor"], 0.2) && close(&r["maintenance"], 0.8), "{r}");
    let l = &r["luminaires"][0];
    assert_eq!((l["item"].as_u64(), l["part"].as_str(), l["light"].as_str()), (Some(item), Some("GEN.LAMP-CEILING-LED"), Some("file")));
    assert_eq!((l["height"].as_f64(), l["suspension"].as_f64(), l["turn"].as_f64(), l["power"].as_f64()), (Some(2720.0), Some(0.0), Some(0.0), Some(18.0)));
    assert!((l["x"].as_f64().unwrap() - 2000.0).abs() < 0.5 && (l["z"].as_f64().unwrap() - 1500.0).abs() < 0.5, "{l}");
    assert!((l["flux"].as_f64().unwrap() - 2000.0).abs() < 20.0 && r["flux"] == l["flux"] && r["power"].as_f64() == Some(18.0), "{r}");
    // One room by its name; a cabinet is no room.
    run(&mut s, "add_room", json!({ "name": "+R2" })).unwrap();
    assert_eq!(run(&mut s, "list_lighting", json!({})).unwrap().as_array().unwrap().len(), 2);
    let one = run(&mut s, "list_lighting", json!({ "room": "+R2" })).unwrap();
    assert_eq!((one.as_array().unwrap().len(), one[0]["room"].as_str(), one[0]["luminaires"].as_array().unwrap().len()), (1, Some("+R2"), 0));
    assert!(run(&mut s, "list_lighting", json!({ "room": "+NONE" })).is_err());
}

#[test]
fn the_uses_are_listed_with_what_they_ask_for() {
    let mut s = new_session();
    let uses = run(&mut s, "list_lighting_uses", json!({})).unwrap();
    let uses = uses.as_array().unwrap();
    assert_eq!(uses.len(), lighting::USES.len());
    let office = uses.iter().find(|u| u["use"] == "office").unwrap();
    assert_eq!((office["required"].as_f64(), office["ugr_limit"].as_f64()), (Some(500.0), Some(19.0)));
    assert!((office["uniformity"].as_f64().unwrap() - 0.6).abs() < 1e-6 && !office["name"].as_str().unwrap().is_empty());
    assert_eq!(uses.iter().find(|u| u["use"] == "living").unwrap()["ugr_limit"], Value::Null);
}

#[test]
fn a_room_gets_its_use_and_values_and_bad_ones_are_refused() {
    let (mut s, _) = lit_room();
    let r = run(&mut s, "set_room_lighting", json!({ "room": "+R1", "use": "Office", "walls": 0.3, "plane": 850 })).unwrap();
    assert_eq!((r["use"].as_str(), r["required"].as_f64(), r["ugr_limit"].as_f64(), r["plane"].as_f64()), (Some("office"), Some(500.0), Some(19.0), Some(850.0)));
    assert!((r["reflectances"]["walls"].as_f64().unwrap() - 0.3).abs() < 1e-6 && (r["uniformity"].as_f64().unwrap() - 0.6).abs() < 1e-6);
    // A typed illuminance goes before the use; other values stay.
    let r = run(&mut s, "set_room_lighting", json!({ "room": "+R1", "required": 300 })).unwrap();
    assert_eq!((r["use"].as_str(), r["required"].as_f64(), r["plane"].as_f64()), (Some("office"), Some(300.0), Some(850.0)));
    for bad in [
        json!({ "room": "+R1", "use": "ballroom" }),
        json!({ "room": "+R1", "walls": 1.5 }),
        json!({ "room": "+R1", "required": -5 }),
        json!({ "room": "+R1", "maintenance": 0 }),
        json!({ "room": "+R1", "plane": 2800 }),
        json!({ "room": "+R1", "grid": 1e60 }),
        json!({ "room": "+NONE", "use": "office" }),
    ] {
        assert!(run(&mut s, "set_room_lighting", bad.clone()).is_err(), "{bad}");
    }
    assert_eq!(s.project().unwrap().layout.enclosures.iter().find(|e| e.name == "+R1").unwrap().lighting, RoomLighting { usage: "office".into(), required: 300.0, walls: 0.3, plane: 850.0, ..Default::default() });
    // Back to the defaults, with a new value at once; an empty use is none.
    let r = run(&mut s, "set_room_lighting", json!({ "room": "+R1", "reset": true, "floor": 0.1 })).unwrap();
    assert_eq!((r["use"].as_str(), &r["required"], r["plane"].as_f64()), (Some(""), &Value::Null, Some(750.0)));
    run(&mut s, "set_room_lighting", json!({ "room": "+R1", "use": "corridor" })).unwrap();
    let r = run(&mut s, "set_room_lighting", json!({ "room": "+R1", "use": "" })).unwrap();
    assert_eq!((r["use"].as_str(), &r["required"]), (Some(""), &Value::Null));
}

#[test]
fn a_luminaire_hangs_below_the_ceiling_and_turns() {
    let (mut s, item) = lit_room();
    let r = run(&mut s, "set_luminaire", json!({ "item": item, "suspension": 500, "turn": 90 })).unwrap();
    let l = &r["luminaires"][0];
    assert_eq!((l["height"].as_f64(), l["suspension"].as_f64(), l["turn"].as_f64()), (Some(2220.0), Some(500.0), Some(90.0)));
    assert!((l["x"].as_f64().unwrap() - 2000.0).abs() < 0.5 && (l["z"].as_f64().unwrap() - 1500.0).abs() < 0.5, "{l}");
    for bad in [json!({ "item": item, "suspension": 5000 }), json!({ "item": item, "suspension": -1 }), json!({ "item": item, "turn": 30 }), json!({ "item": 999_999, "turn": 90 })] {
        assert!(run(&mut s, "set_luminaire", bad.clone()).is_err(), "{bad}");
    }
    // A socket outlet is no luminaire.
    let socket = place(&mut s, "+R1", "GEN.SOCKET-F-2X-UP", [1000.0, 20.0]);
    assert!(run(&mut s, "set_luminaire", json!({ "item": socket, "turn": 90 })).unwrap_err().contains("No luminaire"));
    let l = &run(&mut s, "list_lighting", json!({ "room": "+R1" })).unwrap()[0]["luminaires"][0];
    assert_eq!((l["suspension"].as_f64(), l["turn"].as_f64()), (Some(500.0), Some(90.0)));
}

#[test]
fn a_part_takes_the_light_distribution_of_a_file() {
    let (mut s, _) = lit_room();
    let r = run(&mut s, "set_part_photometry", json!({ "part": "GEN.LAMP-CEILING-LED", "name": "downlight.ies", "content": IES })).unwrap();
    assert_eq!((r["part"].as_str(), r["light"].as_str(), r["photometry"]["name"].as_str(), r["photometry"]["peak"].as_f64()), (Some("GEN.LAMP-CEILING-LED"), Some("file"), Some("Test downlight"), Some(300.0)));
    assert_eq!((r["photometry"]["planes"].as_u64(), r["photometry"]["angles"].as_u64()), (Some(1), Some(3)));
    // The luminaires with the part shine with it.
    let l = &run(&mut s, "list_lighting", json!({})).unwrap()[0]["luminaires"][0];
    assert_eq!((l["flux"].as_f64(), l["power"].as_f64(), l["light"].as_str()), (r["flux"].as_f64(), Some(10.0), Some("file")));
    assert!(l["flux"].as_f64().unwrap() < 1900.0);
    for bad in [
        json!({ "part": "GEN.LAMP-CEILING-LED", "name": "downlight.txt", "content": IES }),
        json!({ "part": "GEN.LAMP-CEILING-LED", "name": "downlight.ldt", "content": IES }),
        json!({ "part": "GEN.LAMP-CEILING-LED", "name": "downlight.ies" }),
        json!({ "part": "NO.SUCH-PART", "name": "downlight.ies", "content": IES }),
    ] {
        assert!(run(&mut s, "set_part_photometry", bad.clone()).is_err(), "{bad}");
    }
    assert_eq!(run(&mut s, "list_lighting", json!({})).unwrap()[0]["luminaires"][0]["light"], "file");
    // Taken away, the part is left with its luminous flux.
    let r = run(&mut s, "set_part_photometry", json!({ "part": "GEN.LAMP-CEILING-LED", "remove": true })).unwrap();
    assert_eq!((r["light"].as_str(), r["flux"].as_f64(), &r["photometry"]), (Some("flux"), Some(2000.0), &Value::Null));
    // A part of the generic catalog that the project did not hold gets its copy there.
    let r = run(&mut s, "set_part_photometry", json!({ "part": "GEN.LAMP-WALL-LED", "name": "WALL.IES", "content": IES })).unwrap();
    assert_eq!(r["photometry"]["name"], "Test downlight");
    assert!(s.project().unwrap().parts.iter().any(|p| p.number == "GEN.LAMP-WALL-LED" && p.photometry.is_some()));
}

#[test]
fn the_check_reports_the_inputs_of_rooms_set_up_for_the_calculation() {
    let (mut s, _) = lit_room();
    assert_eq!(lighting_issues(&s), []);
    run(&mut s, "set_room_lighting", json!({ "room": "+R1", "use": "office" })).unwrap();
    assert_eq!(lighting_issues(&s), [], "the generic lamp has a light distribution");
    run(&mut s, "set_part_photometry", json!({ "part": "GEN.LAMP-CEILING-LED", "remove": true })).unwrap();
    let found = openecraft_i18n::with_lang(openecraft_i18n::Lang::En, || lighting_issues(&s));
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].0, Severity::Info);
    assert!(found[0].1.starts_with("Room +R1: GEN.LAMP-CEILING-LED has no light distribution"), "{}", found[0].1);
    // The check declares what it reads: it is no check that reads everything.
    let check = s.plugins.checks().find(|c| c.name == "lighting").unwrap();
    assert!(matches!(check.reads, openecraft_core::ext::Reads::Declared(_)));
}

#[test]
fn the_light_of_a_room_is_calculated() {
    let mut s = new_session();
    assert_eq!(run(&mut s, "calculate_lighting", json!({})).unwrap(), json!([]));
    let (mut s, _) = lit_room();
    let out = run(&mut s, "calculate_lighting", json!({})).unwrap();
    let r = &out[0];
    assert_eq!((r["room"].as_str(), r["luminaires"].as_u64(), r["without_light"].as_u64(), r["estimated"].as_bool()), (Some("+R1"), Some(1), Some(0), Some(false)));
    assert_eq!((r["area"].as_f64(), r["flux"].as_f64(), r["power"].as_f64(), r["power_density"].as_f64()), (Some(12.0), Some(2000.0), Some(18.0), Some(1.5)));
    let value = |r: &Value, key: &str| r[key].as_f64().unwrap();
    let (average, least, most) = (value(r, "average"), value(r, "minimum"), value(r, "maximum"));
    // 2000 lm in 12 m², of which 8 of 10 are maintained: 133 lx at the very best.
    assert!(least > 20.0 && least < average && average < most && average < 133.0, "{r}");
    assert!((value(r, "uniformity") - least / average).abs() < 0.01 && value(r, "reflected") > 5.0 && value(r, "reflected") < least);
    // The luminaire shines down: the floor gets the most, the ceiling reflected light only.
    assert!(value(r, "floor") > value(r, "walls") && value(r, "walls") > value(r, "ceiling") && value(r, "ceiling") > 5.0, "{r}");
    // No use yet: nothing to reach.
    assert!(r["required"].is_null() && r["reached"].is_null() && r.get("values").is_none());
    assert_eq!(r["grid"], json!({ "x": 714.3, "z": 700.0, "step_x": 428.6, "step_z": 400.0, "columns": 7, "rows": 5, "points": 35 }));
    // The points row by row; the brightest lies under the luminaire in the middle.
    let out = run(&mut s, "calculate_lighting", json!({ "room": "+R1", "points": true })).unwrap();
    let rows = out[0]["values"].as_array().unwrap();
    assert_eq!((rows.len(), rows[0].as_array().unwrap().len()), (5, 7));
    assert_eq!(rows[2][3].as_f64(), Some(most));
    assert_eq!(rows[0][0].as_f64(), Some(least));
    assert_eq!(rows[0][0], rows[4][6]);
    // Held against what the room asks for.
    run(&mut s, "set_room_lighting", json!({ "room": "+R1", "required": least, "uniformity": 0.2 })).unwrap();
    let r = &run(&mut s, "calculate_lighting", json!({ "room": "+R1" })).unwrap()[0];
    assert_eq!((r["required"].as_f64(), r["reached"].as_bool()), (Some(least), Some(true)));
    run(&mut s, "set_room_lighting", json!({ "room": "+R1", "use": "office", "required": 0, "uniformity": 0 })).unwrap();
    let r = &run(&mut s, "calculate_lighting", json!({ "room": "+R1" })).unwrap()[0];
    assert_eq!((r["required"].as_f64(), r["reached"].as_bool()), (Some(500.0), Some(false)));
    assert!((value(r, "required_uniformity") - 0.6).abs() < 1e-6);
    // An inner wall is no part of the working plane: null at its points.
    run(&mut s, "set_room_lighting", json!({ "room": "+R1", "grid": 250 })).unwrap();
    let prj = s.project_mut().unwrap();
    let ri = room_index(prj, "+R1").unwrap();
    panel::add_inner_wall(prj, ri, [1000.0, 0.0], [1000.0, 3000.0], 300.0).unwrap();
    let r = &run(&mut s, "calculate_lighting", json!({ "room": "+R1", "points": true })).unwrap()[0];
    let row = r["values"][0].as_array().unwrap();
    assert!(row.iter().any(Value::is_null) && row.iter().any(Value::is_number), "{r}");
    assert!(r["grid"]["points"].as_u64().unwrap() < 12 * 8);
    // It reads only: nothing to undo, and an unknown room is refused.
    assert!(run(&mut s, "calculate_lighting", json!({ "room": "+NONE" })).is_err());
}

#[test]
fn a_luminaire_is_moved_on_the_floor_plan() {
    let (mut s, item) = lit_room();
    let out = run(&mut s, "set_luminaire", json!({ "item": item, "x": 1000, "z": 800, "turn": 90 })).unwrap();
    let l = &out["luminaires"][0];
    assert_eq!((l["x"].as_f64(), l["z"].as_f64(), l["turn"].as_f64()), (Some(1000.0), Some(800.0), Some(90.0)));
    // A command that fails changes nothing, not the turn it was given either.
    let before = s.project().unwrap().clone();
    openecraft_i18n::with_lang(openecraft_i18n::Lang::En, || {
        assert_eq!(run(&mut s, "set_luminaire", json!({ "item": item, "x": 3000, "turn": 180 })).unwrap_err(), "Give x and z together");
    });
    assert!(*s.project().unwrap() == before);
}

#[test]
fn a_field_of_luminaires_is_estimated_and_arranged() {
    const LAMP: &str = "GEN.LAMP-CEILING-LED";
    let (mut s, item) = lit_room();
    let ask = |keep: bool| json!({ "room": "+R1", "part": LAMP, "keep": keep });
    // A room that asks for nothing needs the illuminance said.
    assert!(run(&mut s, "estimate_luminaires", ask(false)).unwrap_err().contains("no use and no required illuminance"));
    let said = run(&mut s, "estimate_luminaires", json!({ "room": "+R1", "part": LAMP, "required": 100 })).unwrap();
    assert_eq!((said["required"].as_f64(), &said["required_uniformity"], said["reached"].as_bool()), (Some(100.0), &Value::Null, Some(true)));
    run(&mut s, "set_room_lighting", json!({ "room": "+R1", "use": "office" })).unwrap();
    let est = run(&mut s, "estimate_luminaires", ask(false)).unwrap();
    let n = est["luminaires"].as_u64().unwrap();
    assert!(n > said["luminaires"].as_u64().unwrap());
    assert_eq!((est["room"].as_str(), est["part"].as_str(), est["kept"].as_u64(), est["estimated"].as_bool()), (Some("+R1"), Some(LAMP), Some(0), Some(false)));
    assert_eq!((est["required"].as_f64(), est["required_uniformity"].as_f64(), est["reached"].as_bool(), est["flux"].as_f64()), (Some(500.0), Some(0.6), Some(true), Some(2000.0)));
    assert!(est["average"].as_f64().unwrap() >= 500.0 && est["minimum"].as_f64().unwrap() > 0.0 && est["uniformity"].as_f64().unwrap() >= 0.6, "{est}");
    assert_eq!((est["columns"].as_u64().unwrap() * est["rows"].as_u64().unwrap(), est["places"].as_array().unwrap().len() as u64), (n, n));
    // Rounded to a tenth of a millimetre.
    assert!((est["spacing_x"].as_f64().unwrap() * est["columns"].as_f64().unwrap() - 4000.0).abs() < 0.5 && (est["spacing_z"].as_f64().unwrap() * est["rows"].as_f64().unwrap() - 3000.0).abs() < 0.5, "{est}");
    assert_eq!(est["power"].as_f64(), Some(18.0 * n as f64));
    assert!(est["utilisation"].as_f64().unwrap() > 0.3 && est["power_density"].as_f64().unwrap() > 0.0, "{est}");
    // The estimate changed nothing.
    let lights = |s: &mut Session| run(s, "list_lighting", json!({ "room": "+R1" })).unwrap()[0]["luminaires"].as_array().unwrap().clone();
    assert_eq!(lights(&mut s).len(), 1);
    // Arranged, the field takes the place of the luminaire on the ceiling and the room reaches its values.
    let done = run(&mut s, "arrange_luminaires", ask(false)).unwrap();
    let items = done["items"].as_array().unwrap();
    assert_eq!((done["luminaires"].as_u64(), items.len() as u64, done["places"] == est["places"]), (Some(n), n, true));
    let now = lights(&mut s);
    assert_eq!(now.len() as u64, n);
    assert!(now.iter().all(|l| l["item"].as_u64() != Some(item) && items.contains(&l["item"])));
    let c = &run(&mut s, "calculate_lighting", json!({ "room": "+R1" })).unwrap()[0];
    assert_eq!((c["reached"].as_bool(), &c["average"], &c["uniformity"]), (Some(true), &done["average"], &done["uniformity"]));
    // With the field kept, a brighter room gets a second one beside it.
    let more = run(&mut s, "arrange_luminaires", json!({ "room": "+R1", "part": LAMP, "required": 800, "keep": true })).unwrap();
    assert_eq!(more["kept"].as_u64(), Some(n));
    assert_eq!(lights(&mut s).len() as u64, n + more["luminaires"].as_u64().unwrap());
    // What is no luminaire for the ceiling, no part or no room is refused.
    for bad in [json!({ "room": "+R1", "part": "GEN.LAMP-WALL-LED" }), json!({ "room": "+R1", "part": "NO.SUCH" }), json!({ "room": "+NONE", "part": LAMP }), json!({ "room": "+R1", "part": LAMP, "required": -5 })] {
        assert!(run(&mut s, "arrange_luminaires", bad.clone()).is_err() && run(&mut s, "estimate_luminaires", bad.clone()).is_err(), "{bad}");
    }
}

#[test]
fn the_report_lists_the_rooms_and_declares_what_it_reads() {
    use openecraft_i18n::{with_lang, Lang};
    let (mut s, _) = lit_room();
    run(&mut s, "set_room_lighting", json!({ "room": "+R1", "use": "office" })).unwrap();
    let report = s.plugins.report("lighting").unwrap();
    assert!(report.reads.is_some(), "declared, not wrapped");
    let prj = s.project().unwrap();
    let mut an = Analysis::build(prj);
    an.set_reports(s.plugins.reports().cloned());
    let (direct, query) = with_lang(Lang::En, || ((report.run)(prj, &an).unwrap(), an.report(prj, openecraft_core::model::ReportKind::Lighting).unwrap()));
    assert_eq!(*query, direct, "the query gives what the function gives");
    assert_eq!(direct.rows.len(), 2);
    assert_eq!((direct.rows[0][0].as_str(), direct.rows[0][1].as_str(), direct.rows[0][2].as_str(), direct.rows[0][11].as_str()), ("+R1", "Office", "500 lx, uniformity 0.6, UGR at most 19", "Not reached"));
    // An office asks for daylight too: this one has no window.
    let day = &direct.rows[1];
    assert_eq!((day[0].as_str(), day[1].as_str(), day[2].as_str(), day[3].as_str(), day[5].as_str(), day[11].as_str()), ("+R1", "Daylight factor", "2.0 % on half of the working plane", "0.0 %", "Median 0.0 %", "No light"));
    // The export of the sheets is offered with it.
    let e = s.plugins.exporter("lighting_report").unwrap();
    let svg = with_lang(Lang::En, || (e.run)(prj, &an, &Args(json!({ "room": "+R1" }).as_object().unwrap())).map(|x| x.text().unwrap())).unwrap();
    assert!(svg.starts_with("<svg") && svg.contains("Lighting of +R1") && svg.contains("The required values are not reached"));
    // With a field of luminaires the room reaches what it asks for.
    run(&mut s, "arrange_luminaires", json!({ "room": "+R1", "part": "GEN.LAMP-CEILING-LED" })).unwrap();
    let prj = s.project().unwrap();
    let table = with_lang(Lang::En, || (s.plugins.report("lighting").unwrap().run)(prj, &Analysis::build(prj)).unwrap());
    // The field reaches the illuminance; the verdict also holds the glare against its limit.
    let c = lighting::calculate(prj, 0).unwrap();
    assert!(c.meets(&lighting::target(&prj.layout.enclosures[0].lighting).unwrap()));
    assert_eq!(table.rows[0][11], if c.meets_glare() == Some(false) { "Not reached" } else { "Reached" });
    assert_eq!(table.rows[0][6], glare::written(c.glare.as_ref().unwrap().ugr().unwrap()));
    assert!(table.rows[0][7].parse::<usize>().unwrap() > 4);
}

#[test]
fn furniture_and_task_areas_are_added_changed_calculated_and_deleted() {
    let (mut s, _) = lit_room();
    run(&mut s, "set_room_lighting", json!({ "room": "+R1", "use": "corridor" })).unwrap();
    let before = run(&mut s, "calculate_lighting", json!({ "room": "+R1" })).unwrap();
    assert!(before[0].get("task_areas").is_none());

    // A desk of the size of its kind, and a shelf with sizes of its own on the wall.
    let added = run(&mut s, "add_furniture", json!({ "room": "+R1", "kind": "desk", "x": 2000, "z": 600, "name": "Desk A" })).unwrap();
    let desk = added["id"].as_u64().unwrap();
    let f = &added["room"]["furniture"][0];
    assert_eq!((f["id"].as_u64(), f["name"].as_str(), f["x"].as_f64(), f["z"].as_f64(), f["width"].as_f64(), f["depth"].as_f64(), f["height"].as_f64(), f["lift"].as_f64()), (Some(desk), Some("Desk A"), Some(2000.0), Some(600.0), Some(1600.0), Some(800.0), Some(750.0), Some(0.0)));
    let shelf = run(&mut s, "add_furniture", json!({ "room": "+R1", "kind": "shelf", "x": 2000, "z": 200, "width": 1800, "depth": 300, "height": 100, "lift": 1500, "reflectance": 0.3 })).unwrap()["id"].as_u64().unwrap();
    assert_ne!(desk, shelf);
    // What is refused leaves nothing behind.
    for bad in [json!({ "room": "+R1", "kind": "throne" }), json!({ "room": "+R1", "kind": "desk", "x": 9000, "z": 600 }), json!({ "room": "+R1", "kind": "desk", "x": 100 }), json!({ "room": "+R1", "kind": "shelf", "height": 5000 }), json!({ "room": "+R9", "kind": "desk" })] {
        assert!(run(&mut s, "add_furniture", bad.clone()).is_err(), "{bad}");
    }
    assert_eq!(run(&mut s, "list_lighting", json!({})).unwrap()[0]["furniture"].as_array().unwrap().len(), 2);

    // A task area on the desk asks for what an office asks for.
    let added = run(&mut s, "add_task_area", json!({ "room": "+R1", "on": desk, "use": "office" })).unwrap();
    let task = added["id"].as_u64().unwrap();
    let t = &added["room"]["task_areas"][0];
    assert_eq!((t["id"].as_u64(), t["name"].as_str(), t["x"].as_f64(), t["height"].as_f64(), t["use"].as_str(), t["required"].as_f64()), (Some(task), Some("Desk A"), Some(2000.0), Some(750.0), Some("office"), Some(500.0)));
    assert!((t["uniformity"].as_f64().unwrap() - 0.6).abs() < 1e-6);
    assert!(run(&mut s, "add_task_area", json!({ "room": "+R1", "on": 999_999 })).is_err());
    assert!(run(&mut s, "add_task_area", json!({ "room": "+R1", "use": "ballroom" })).is_err());
    assert_eq!(run(&mut s, "list_lighting", json!({})).unwrap()[0]["task_areas"].as_array().unwrap().len(), 1);

    // The calculation gives its values; one ceiling light is not enough for an office desk.
    let c = run(&mut s, "calculate_lighting", json!({ "room": "+R1" })).unwrap();
    let r = &c[0]["task_areas"][0];
    assert_eq!((r["id"].as_u64(), r["name"].as_str(), r["required"].as_f64(), r["required_around"].as_f64(), r["reached"].as_bool(), r["points"].as_u64()), (Some(task), Some("Desk A"), Some(500.0), Some(300.0), Some(false), Some(18)));
    let lit = r["average"].as_f64().unwrap();
    assert!(lit > 0.0 && r["minimum"].as_f64().unwrap() <= lit && r["around"].as_f64().unwrap() > 0.0 && r["around_uniformity"].as_f64().unwrap() > 0.0, "{r}");
    // The shelf moved between the luminaire and the desk takes light from it.
    run(&mut s, "set_furniture", json!({ "id": shelf, "x": 2000, "z": 1000, "width": 2000, "depth": 1200, "lift": 1600 })).unwrap();
    let shaded = run(&mut s, "calculate_lighting", json!({ "room": "+R1" })).unwrap()[0]["task_areas"][0]["average"].as_f64().unwrap();
    assert!(shaded < 0.7 * lit, "{shaded} of {lit}");
    assert!(run(&mut s, "set_furniture", json!({ "id": shelf, "lift": 2790 })).is_err() && run(&mut s, "set_furniture", json!({ "id": task, "lift": 0 })).is_err());

    // A task area with values of its own, moved off the desk.
    let set = run(&mut s, "set_task_area", json!({ "id": task, "x": 3000, "z": 2200, "angle": 450, "required": 200, "uniformity": 0.4, "height": 800, "name": "Bench" })).unwrap();
    let t = &set["task_areas"][0];
    assert_eq!((t["name"].as_str(), t["x"].as_f64(), t["z"].as_f64(), t["angle"].as_f64(), t["height"].as_f64(), t["required"].as_f64()), (Some("Bench"), Some(3000.0), Some(2200.0), Some(90.0), Some(800.0), Some(200.0)));
    assert!(run(&mut s, "set_task_area", json!({ "id": task, "height": 2800 })).is_err() && run(&mut s, "set_task_area", json!({ "id": desk, "height": 700 })).is_err());
    assert_eq!(run(&mut s, "list_lighting", json!({})).unwrap()[0]["task_areas"][0]["name"].as_str(), Some("Bench"));

    // Each is deleted by its own command.
    assert!(run(&mut s, "delete_furniture", json!({ "id": task })).is_err() && run(&mut s, "delete_task_area", json!({ "id": desk })).is_err());
    run(&mut s, "delete_task_area", json!({ "id": task })).unwrap();
    let left = run(&mut s, "delete_furniture", json!({ "id": desk })).unwrap();
    assert_eq!((left["furniture"].as_array().unwrap().len(), left["task_areas"].as_array().unwrap().len()), (1, 0));
    assert!(run(&mut s, "delete_furniture", json!({ "id": desk })).is_err());
    // A room made smaller leaves furniture outside it: the check says so.
    assert!(lighting_issues(&s).iter().all(|(_, m)| !m.contains("furniture")));
    s.project_mut().unwrap().layout.enclosures[0].obstructions[0].x = 9000.0;
    assert!(lighting_issues(&s).iter().any(|(sev, m)| *sev == Severity::Warning && m.contains("furniture") && m.contains("outside")), "{:?}", lighting_issues(&s));
}

#[test]
fn observers_are_added_changed_rated_and_deleted() {
    let (mut s, _) = lit_room();
    let set = run(&mut s, "set_room_lighting", json!({ "room": "+R1", "use": "office" })).unwrap();
    assert_eq!((set["ugr_limit"].as_f64(), set["observers"].as_array().map(Vec::len)), (Some(19.0), Some(0)));
    // Without observers the room is rated at assumed seats.
    let c = run(&mut s, "calculate_lighting", json!({ "room": "+R1" })).unwrap();
    let g = &c[0]["glare"];
    assert_eq!((g["assumed_seats"].as_bool(), g["limit"].as_f64(), &g["not_rated"], &g["reason"]), (Some(true), Some(19.0), &Value::Null, &Value::Null), "{g}");
    assert!(g["seats"].as_u64().unwrap() >= 4 && g["observers"].as_array().unwrap().is_empty(), "{g}");
    let assumed = g["ugr"].as_f64().unwrap();
    assert_eq!((g["worst"]["ugr"].as_f64(), g["reached"].as_bool(), &g["worst"]["id"]), (Some(assumed), Some(assumed <= 19.0), &Value::Null), "{g}");

    // An observer who looks at the luminaire from the left wall.
    let added = run(&mut s, "add_observer", json!({ "room": "+R1", "x": 500, "z": 1500, "name": "Reception" })).unwrap();
    let id = added["id"].as_u64().unwrap();
    let o = &added["room"]["observers"][0];
    assert_eq!((o["id"].as_u64(), o["name"].as_str(), o["x"].as_f64(), o["z"].as_f64(), o["eye"].as_f64(), o["angle"].as_f64()), (Some(id), Some("Reception"), Some(500.0), Some(1500.0), Some(1200.0), Some(0.0)));
    // What is refused leaves nothing behind.
    for bad in [json!({ "room": "+R1", "x": 9000, "z": 1500 }), json!({ "room": "+R1", "x": 500 }), json!({ "room": "+R1", "eye": 100 }), json!({ "room": "+R1", "eye": 2800 }), json!({ "room": "+R9" })] {
        assert!(run(&mut s, "add_observer", bad.clone()).is_err(), "{bad}");
    }
    assert_eq!(run(&mut s, "list_lighting", json!({})).unwrap()[0]["observers"].as_array().unwrap().len(), 1);
    let c = run(&mut s, "calculate_lighting", json!({ "room": "+R1" })).unwrap();
    let g = &c[0]["glare"];
    let seat = &g["observers"][0];
    assert_eq!((g["assumed_seats"].as_bool(), g["seats"].as_u64(), g["observers"].as_array().map(Vec::len)), (Some(false), Some(1), Some(1)), "{g}");
    assert_eq!((seat["id"].as_u64(), seat["name"].as_str(), seat["x"].as_f64(), seat["z"].as_f64(), seat["eye"].as_f64(), seat["angle"].as_f64()), (Some(id), Some("Reception"), Some(500.0), Some(1500.0), Some(1200.0), Some(0.0)), "{seat}");
    let facing = seat["ugr"].as_f64().unwrap();
    assert!(facing >= 10.0 && seat["background"].as_f64().unwrap() > 0.0 && g["ugr"].as_f64() == Some(facing) && g["worst"]["id"].as_u64() == Some(id), "{g}");

    // Turned to the wall the observer sees no luminaire: nothing glares. Standing, without a name.
    let set = run(&mut s, "set_observer", json!({ "id": id, "angle": 540, "eye": 1700, "name": "" })).unwrap();
    let o = &set["observers"][0];
    assert_eq!((o["name"].as_str(), o["eye"].as_f64(), o["angle"].as_f64()), (Some("Observer 1"), Some(1700.0), Some(180.0)));
    let c = run(&mut s, "calculate_lighting", json!({ "room": "+R1" })).unwrap();
    assert_eq!((c[0]["glare"]["ugr"].as_f64(), c[0]["glare"]["reached"].as_bool()), (Some(0.0), Some(true)), "{}", c[0]["glare"]);
    assert!(run(&mut s, "set_observer", json!({ "id": id, "eye": 2900 })).is_err() && run(&mut s, "set_observer", json!({ "id": id + 1000, "eye": 1200 })).is_err());
    assert!(run(&mut s, "set_observer", json!({ "id": id, "x": -500, "z": 1500 })).is_err());

    // A limit of the room itself, and what is no limit.
    let set = run(&mut s, "set_room_lighting", json!({ "room": "+R1", "ugr_limit": 16 })).unwrap();
    assert_eq!(set["ugr_limit"].as_f64(), Some(16.0));
    assert!(run(&mut s, "set_room_lighting", json!({ "room": "+R1", "ugr_limit": 5 })).is_err() && run(&mut s, "set_room_lighting", json!({ "room": "+R1", "ugr_limit": 41 })).is_err());
    assert_eq!(run(&mut s, "set_room_lighting", json!({ "room": "+R1", "ugr_limit": 0 })).unwrap()["ugr_limit"].as_f64(), Some(19.0));

    // An observer left outside a room made smaller: the check says so.
    assert!(lighting_issues(&s).iter().all(|(_, m)| !m.contains("observer")));
    s.project_mut().unwrap().layout.enclosures[0].observers[0].x = 9000.0;
    assert!(lighting_issues(&s).iter().any(|(sev, m)| *sev == Severity::Warning && m.contains("the observer Observer 1 stands outside")), "{:?}", lighting_issues(&s));
    // Deleted, the room is rated at assumed seats again.
    let left = run(&mut s, "delete_observer", json!({ "id": id })).unwrap();
    assert!(left["observers"].as_array().unwrap().is_empty() && run(&mut s, "delete_observer", json!({ "id": id })).is_err());
    let c = run(&mut s, "calculate_lighting", json!({ "room": "+R1" })).unwrap();
    assert_eq!((c[0]["glare"]["assumed_seats"].as_bool(), c[0]["glare"]["ugr"].as_f64()), (Some(true), Some(assumed)));
}

/// A new project with the building +B1, on its level the room +R1 (6 × 4 m) and two
/// generic ceiling lights along its middle; gives the lights' items.
fn floor_room() -> (Session, [u64; 2]) {
    let mut s = new_session();
    let prj = s.project_mut().unwrap();
    let b = panel::buildings::add_building(prj, "+B1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    let ri = panel::buildings::add_room(prj, "+R1", Some(level)).unwrap();
    (prj.layout.enclosures[ri].width, prj.layout.enclosures[ri].depth) = (6000.0, 4000.0);
    let items = [1500.0, 4500.0].map(|x| place(&mut s, "+R1", "GEN.LAMP-CEILING-LED", [x, 2000.0]));
    (s, items)
}

fn emergency_issues(s: &Session) -> Vec<String> {
    let prj = s.project().unwrap();
    s.plugins.check(prj, &Analysis::build(prj)).into_iter().filter(|i| i.check == "emergency_lighting").map(|i| i.message()).collect()
}

#[test]
fn escape_routes_are_added_changed_and_deleted() {
    let (mut s, _) = floor_room();
    let in_building = |s: &Session, q: [f32; 2]| {
        let prj = s.project().unwrap();
        emergency::in_building(prj, room_index(prj, "+R1").unwrap(), q).unwrap()
    };
    let points = |v: &Value| -> Vec<[f32; 2]> { v["points"].as_array().unwrap().iter().map(|q| [q[0].as_f64().unwrap() as f32, q[1].as_f64().unwrap() as f32]).collect() };
    let close = |a: &[[f32; 2]], b: &[[f32; 2]]| a.len() == b.len() && a.iter().zip(b).all(|(p, q)| (p[0] - q[0]).abs() < 0.1 && (p[1] - q[1]).abs() < 0.1);
    // Without points: through the middle of a room without a door, along its longer side.
    let r = run(&mut s, "add_escape_route", json!({ "room": "+R1" })).unwrap();
    let id = r["id"].as_u64().unwrap();
    assert_eq!((r["name"].as_str(), r["building"].as_str(), r["width"].as_f64(), r["length"].as_f64()), (Some("Escape route 1"), Some("+B1"), Some(1000.0), Some(3.0)));
    assert!(close(&points(&r), &[in_building(&s, [1500.0, 2000.0]), in_building(&s, [4500.0, 2000.0])]), "{r}");
    // With points of the floor plan of the room, a name and a width.
    let north = run(&mut s, "add_escape_route", json!({ "room": "+R1", "name": " North ", "width": 1200, "points": [[1000, 1000], [5000, 1000], [5000, 3000]] })).unwrap();
    assert_eq!((north["name"].as_str(), north["width"].as_f64(), north["length"].as_f64()), (Some("North"), Some(1200.0), Some(6.0)));
    assert!(close(&points(&north), &[[1000.0, 1000.0], [5000.0, 1000.0], [5000.0, 3000.0]].map(|q| in_building(&s, q))), "{north}");
    // What cannot be a route is refused and leaves nothing behind.
    assert!(run(&mut s, "add_escape_route", json!({ "room": "+R1", "points": [[1000, 1000]] })).is_err());
    assert!(run(&mut s, "add_escape_route", json!({ "room": "+R1", "width": 5000 })).is_err());
    assert!(run(&mut s, "add_escape_route", json!({ "room": "+NONE" })).is_err());
    run(&mut s, "add_room", json!({ "name": "+R2" })).unwrap();
    assert_eq!(run(&mut s, "add_escape_route", json!({ "room": "+R2" })).unwrap_err(), "Room +R2 stands on no level of a building: an escape route belongs to a level");
    let routes = |s: &mut Session| run(s, "calculate_emergency_lighting", json!({})).unwrap()["escape_routes"].as_array().unwrap().clone();
    assert_eq!(routes(&mut s).len(), 2);

    // One point is moved, one added after another, one taken out: in the floor plan of the building.
    let moved = run(&mut s, "set_escape_route", json!({ "id": id, "point": 2, "x": 5000, "z": 2500 })).unwrap();
    assert!(close(&points(&moved), &[points(&r)[0], [5000.0, 2500.0]]), "{moved}");
    let more = run(&mut s, "set_escape_route", json!({ "id": id, "insert": 1, "x": 3000, "z": 2200, "name": "Main", "width": 1500 })).unwrap();
    assert_eq!((more["name"].as_str(), more["width"].as_f64()), (Some("Main"), Some(1500.0)));
    assert!(close(&points(&more), &[points(&r)[0], [3000.0, 2200.0], [5000.0, 2500.0]]), "{more}");
    let less = run(&mut s, "set_escape_route", json!({ "id": id, "remove": 2 })).unwrap();
    assert!(close(&points(&less), &points(&moved)), "{less}");
    let all = run(&mut s, "set_escape_route", json!({ "id": id, "points": [[500, 500], [2500, 500]] })).unwrap();
    assert_eq!((points(&all), all["length"].as_f64()), (vec![[500.0, 500.0], [2500.0, 500.0]], Some(2.0)));
    for bad in [
        json!({ "id": id, "x": 100 }),
        json!({ "id": id, "point": 1 }),
        json!({ "id": id, "x": 100, "z": 100 }),
        json!({ "id": id, "point": 5, "x": 0, "z": 0 }),
        json!({ "id": id, "point": 1, "insert": 1, "x": 0, "z": 0 }),
        json!({ "id": id, "remove": 1 }),
        json!({ "id": id, "width": 100 }),
        json!({ "id": id + 999 }),
    ] {
        assert!(run(&mut s, "set_escape_route", bad.clone()).is_err(), "{bad}");
    }
    let now = routes(&mut s);
    assert_eq!((now[0]["name"].as_str(), points(&now[0]), now[0]["width"].as_f64()), (Some("Main"), vec![[500.0, 500.0], [2500.0, 500.0]], Some(1500.0)));

    assert_eq!(run(&mut s, "delete_escape_route", json!({ "id": id })).unwrap()["deleted"].as_u64(), Some(id));
    assert!(run(&mut s, "delete_escape_route", json!({ "id": id })).is_err());
    assert_eq!(routes(&mut s).iter().map(|r| r["name"].as_str().unwrap().to_string()).collect::<Vec<_>>(), ["North"]);
}

#[test]
fn the_emergency_lighting_is_calculated_and_checked() {
    let (mut s, items) = floor_room();
    // Nothing is asked of it yet: only what it would ask for.
    let none = run(&mut s, "calculate_emergency_lighting", json!({})).unwrap();
    assert!(none["escape_routes"].as_array().unwrap().is_empty() && none["rooms"].as_array().unwrap().is_empty());
    let asked: Vec<(&str, f64)> = none["required"].as_array().unwrap().iter().map(|r| (r["place"].as_str().unwrap(), r["minimum"].as_f64().unwrap())).collect();
    assert_eq!(asked, [("escape_route", 1.0), ("open_area", 0.5), ("high_risk", 15.0)]);
    assert_eq!((none["required"][0]["ratio"].as_f64(), &none["required"][0]["uniformity"], none["required"][2]["uniformity"].as_f64()), (Some(40.0), &Value::Null, Some(0.1)));
    assert!(emergency_issues(&s).is_empty());

    // A route and an open area without a luminaire that shines in emergency operation.
    run(&mut s, "add_escape_route", json!({ "room": "+R1", "points": [[1000, 2000], [5000, 2000]] })).unwrap();
    let room = run(&mut s, "set_room_lighting", json!({ "room": "+R1", "open_area": true })).unwrap();
    assert_eq!(room["open_area"], true);
    let dark = run(&mut s, "calculate_emergency_lighting", json!({})).unwrap();
    let (route, area) = (&dark["escape_routes"][0], &dark["rooms"][0]);
    assert_eq!((route["minimum"].as_f64(), route["reached"].as_bool(), &route["ratio"], route["rooms"][0].as_str()), (Some(0.0), Some(false), &Value::Null, Some("+R1")));
    let places = |route: &Value| route["places"].as_array().unwrap().iter().map(|p| (p["kind"].as_str().unwrap().to_string(), p["luminaire"].as_bool().unwrap())).collect::<Vec<_>>();
    assert_eq!(places(route), [("exit".to_string(), false)]);
    assert_eq!((area["room"].as_str(), area["open_area"].as_bool(), area["luminaires"].as_u64(), area["reached"].as_bool()), (Some("+R1"), Some(true), Some(0), Some(false)));
    let issues = emergency_issues(&s);
    assert!(issues.iter().any(|m| m.starts_with("Escape route Escape route 1: 0.00 lx at the darkest point of its centre line")), "{issues:?}");
    assert!(issues.iter().any(|m| m.contains("no emergency luminaire within 2 m of its exit")) && issues.iter().any(|m| m.starts_with("Room +R1: 0.00 lx at the darkest point of the open area")), "{issues:?}");
    assert!(lighting_issues(&s).iter().all(|(_, m)| !issues.contains(m)), "a check of its own");

    // An emergency unit in each luminaire: both shine with 400 lm.
    for item in items {
        let r = run(&mut s, "set_luminaire", json!({ "item": item, "emergency": 400 })).unwrap();
        let l = r["luminaires"].as_array().unwrap().iter().find(|l| l["item"] == item).unwrap();
        assert_eq!((l["emergency"].as_f64(), l["emergency_luminaire"].as_bool()), (Some(400.0), Some(false)), "{l}");
    }
    assert!(run(&mut s, "set_luminaire", json!({ "item": items[0], "emergency": 99_999 })).is_err());
    let lit = run(&mut s, "calculate_emergency_lighting", json!({})).unwrap();
    let (route, area) = (&lit["escape_routes"][0], &lit["rooms"][0]);
    assert!(route["minimum"].as_f64().unwrap() >= 1.0 && route["band_minimum"].as_f64().unwrap() >= 0.5 && route["maximum"].as_f64() >= route["minimum"].as_f64(), "{route}");
    assert!(route["reached"] == true && route["ratio"].as_f64().is_some_and(|r| (1.0..=40.0).contains(&r)) && route["darkest"].as_array().is_some_and(|q| q.len() == 2), "{route}");
    assert_eq!(places(route), [("exit".to_string(), true)]);
    assert_eq!((area["luminaires"].as_u64(), area["flux"].as_f64(), area["reached"].as_bool()), (Some(2), Some(800.0), Some(true)));
    assert!(area["minimum"].as_f64().unwrap() >= 0.5 && area["high_risk_task_areas"].as_array().unwrap().is_empty(), "{area}");
    assert!(emergency_issues(&s).is_empty(), "{:?}", emergency_issues(&s));
    // The usual lighting knows nothing of it.
    let usual = run(&mut s, "calculate_lighting", json!({ "room": "+R1" })).unwrap();
    assert!(usual[0]["average"].as_f64().unwrap() > 50.0, "{usual}");

    // A high-risk task area asks for more than two units give.
    let added = run(&mut s, "add_task_area", json!({ "room": "+R1", "x": 3000, "z": 2000, "name": "Saw", "high_risk": true })).unwrap();
    let task = added["id"].as_u64().unwrap();
    assert_eq!(added["room"]["task_areas"][0]["high_risk"], true);
    let risky = run(&mut s, "calculate_emergency_lighting", json!({})).unwrap();
    let t = &risky["rooms"][0]["high_risk_task_areas"][0];
    assert_eq!((t["id"].as_u64(), t["name"].as_str(), t["required"].as_f64(), t["required_uniformity"].as_f64()), (Some(task), Some("Saw"), Some(15.0), Some(0.1)), "{t}");
    assert_eq!(t["reached"].as_bool(), Some(t["average"].as_f64().unwrap() >= 15.0), "{t}");
    // It is one no longer: nothing is asked of it in emergency operation.
    let usual = run(&mut s, "set_task_area", json!({ "id": task, "high_risk": false })).unwrap();
    assert_eq!(usual["task_areas"][0]["high_risk"], false);
    assert!(run(&mut s, "calculate_emergency_lighting", json!({})).unwrap()["rooms"][0]["high_risk_task_areas"].as_array().unwrap().is_empty());
    // Without its unit a luminaire is dark again, and the room an open area no longer.
    let r = run(&mut s, "set_luminaire", json!({ "item": items[0], "emergency": 0 })).unwrap();
    let l = r["luminaires"].as_array().unwrap().iter().find(|l| l["item"] == items[0]).unwrap();
    assert!(l.get("emergency").is_none(), "{l}");
    assert_eq!(run(&mut s, "set_room_lighting", json!({ "room": "+R1", "open_area": false })).unwrap()["open_area"], false);
    assert!(run(&mut s, "calculate_emergency_lighting", json!({})).unwrap()["rooms"].as_array().unwrap().is_empty());
}

fn daylight_issues(s: &Session) -> Vec<String> {
    let prj = s.project().unwrap();
    s.plugins.check(prj, &Analysis::build(prj)).into_iter().filter(|i| i.check == "daylight").map(|i| i.message()).collect()
}

#[test]
fn the_daylight_factor_is_calculated_and_checked() {
    let (mut s, _) = floor_room();
    // No window: no daylight, and nothing is asked for.
    let dark = run(&mut s, "calculate_daylight", json!({ "room": "+R1" })).unwrap();
    let d = &dark[0];
    assert_eq!((d["room"].as_str(), d["sky"].as_str(), d["unit"].as_str(), d["maximum"].as_f64()), (Some("+R1"), Some("overcast"), Some("%"), Some(0.0)));
    assert!(d["required"].is_null() && d["reached"].is_null() && d["share"].is_null() && d["windows"].as_array().unwrap().is_empty(), "{d}");
    assert!(daylight_issues(&s).is_empty());
    // An office asks for 2 %; without a window the report says so, no warning does.
    let office = run(&mut s, "set_room_lighting", json!({ "room": "+R1", "use": "office" })).unwrap();
    assert_eq!((office["daylight_factor"].as_f64(), office["glass_dirt"].as_f64().map(|v| (v * 100.0).round())), (Some(2.0), Some(90.0)));
    let d = &run(&mut s, "calculate_daylight", json!({})).unwrap()[0];
    assert_eq!((d["required"].as_f64(), d["reached"].as_bool(), d["share"].as_f64()), (Some(2.0), Some(false), Some(0.0)));
    assert!(daylight_issues(&s).is_empty());
    // A daylight factor of its own that no window gives: a warning.
    run(&mut s, "set_room_lighting", json!({ "room": "+R1", "daylight_factor": 3 })).unwrap();
    let said = daylight_issues(&s);
    assert!(said.len() == 1 && said[0].contains("+R1") && said[0].contains("3.0 %") && said[0].contains("no window to the sky"), "{said:?}");
    // A wide window: the room has daylight, more of it near the window.
    let window = run(&mut s, "add_wall_opening", json!({ "room": "+R1", "kind": "window", "wall": "wall1", "width": 4000, "height": 1500 })).unwrap()["id"].as_u64().unwrap();
    let listed = run(&mut s, "list_lighting", json!({ "room": "+R1" })).unwrap();
    let w = &listed[0]["windows"][0];
    assert_eq!((w["id"].as_u64(), w["wall"].as_u64(), w["roof"].as_bool(), w["width"].as_f64(), w["height"].as_f64(), w["sky"].as_bool()), (Some(window), Some(1), Some(false), Some(4000.0), Some(1500.0), Some(true)));
    assert!((w["transmittance"].as_f64().unwrap() - 0.7).abs() < 1e-6 && (w["frame"].as_f64().unwrap() - 0.3).abs() < 1e-6, "{w}");
    let lit = run(&mut s, "calculate_daylight", json!({ "room": "+R1", "points": true })).unwrap();
    let d = &lit[0];
    let (average, median, least, most) = (d["average"].as_f64().unwrap(), d["median"].as_f64().unwrap(), d["minimum"].as_f64().unwrap(), d["maximum"].as_f64().unwrap());
    assert!(least > 0.0 && least < median && median < most && average > 1.0 && most < 30.0 && d["reflected"].as_f64().unwrap() > 0.0, "{d}");
    let values = d["values"].as_array().unwrap();
    assert_eq!(values.len() as u64, d["grid"]["points"].as_u64().unwrap());
    assert!(values.iter().all(|v| v["daylight_factor"].as_f64().is_some_and(|f| f >= least - 0.01 && f <= most + 0.01) && v["x"].is_number() && v["z"].is_number()));
    let share = d["share"].as_f64().unwrap();
    assert_eq!(d["reached"].as_bool(), Some(share >= 0.5), "{d}");
    assert_eq!(daylight_issues(&s).is_empty(), share >= 0.5);
    // Clearer glass and a slimmer frame let more in; reset takes the usual values again.
    let glazed = run(&mut s, "set_glazing", json!({ "id": window, "transmittance": 0.8, "frame": 0.1 })).unwrap();
    assert_eq!((glazed["room"].as_str(), glazed["window"]["id"].as_u64()), (Some("+R1"), Some(window)));
    assert!((glazed["window"]["transmittance"].as_f64().unwrap() - 0.8).abs() < 1e-6 && (glazed["window"]["frame"].as_f64().unwrap() - 0.1).abs() < 1e-6, "{glazed}");
    let clearer = run(&mut s, "calculate_daylight", json!({ "room": "+R1" })).unwrap()[0]["average"].as_f64().unwrap();
    assert!((clearer / average - 0.8 * 0.9 / (0.7 * 0.7)).abs() < 0.01, "{clearer} after {average}");
    let reset = run(&mut s, "set_glazing", json!({ "id": window, "reset": true })).unwrap();
    assert!((reset["window"]["transmittance"].as_f64().unwrap() - 0.7).abs() < 1e-6, "{reset}");
    // Dirtier glass, less light; what makes no sense is refused.
    run(&mut s, "set_room_lighting", json!({ "room": "+R1", "glass_dirt": 0.45 })).unwrap();
    let dirty = run(&mut s, "calculate_daylight", json!({ "room": "+R1" })).unwrap()[0]["average"].as_f64().unwrap();
    assert!((dirty / average - 0.5).abs() < 0.01, "{dirty} after {average}");
    for bad in [json!({ "id": window, "transmittance": 0 }), json!({ "id": window, "transmittance": 1.5 }), json!({ "id": window, "frame": 1 }), json!({ "id": 999_999, "frame": 0.2 }), json!({})] {
        assert!(run(&mut s, "set_glazing", bad.clone()).is_err(), "{bad}");
    }
    for bad in [json!({ "room": "+R1", "daylight_factor": 101 }), json!({ "room": "+R1", "glass_dirt": 0 }), json!({ "room": "+R1", "glass_dirt": 1.2 })] {
        assert!(run(&mut s, "set_room_lighting", bad.clone()).is_err(), "{bad}");
    }
    assert!(run(&mut s, "calculate_daylight", json!({ "room": "+NONE" })).is_err());
    // The uses say what they ask of the daylight.
    let uses = run(&mut s, "list_lighting_uses", json!({})).unwrap();
    let asked = |key: &str| uses.as_array().unwrap().iter().find(|u| u["use"] == key).unwrap()["daylight_factor"].as_f64();
    assert_eq!((asked("office"), asked("living"), asked("corridor")), (Some(2.0), Some(1.5), None));
}

#[test]
fn a_roof_window_takes_glass_of_its_own() {
    let (mut s, _) = floor_room();
    run(&mut s, "add_roof", json!({ "building": "+B1", "shape": "flat" })).unwrap();
    let prj = s.project_mut().unwrap();
    prj.layout.buildings[0].roofs[0].eaves = prj.layout.enclosures[0].height;
    let roof = prj.layout.buildings[0].roofs[0].name.clone();
    let added = run(&mut s, "add_roof_window", json!({ "building": "+B1", "roof": roof, "x": 3000, "z": 2000 })).unwrap();
    let listed = run(&mut s, "list_lighting", json!({ "room": "+R1" })).unwrap();
    let w = &listed[0]["windows"][0];
    assert!(w["roof"].as_bool() == Some(true) && w["wall"].is_null() && w["sky"].as_bool() == Some(true), "{w} of {added}");
    let id = w["id"].as_u64().unwrap();
    let before = run(&mut s, "calculate_daylight", json!({ "room": "+R1" })).unwrap()[0]["average"].as_f64().unwrap();
    let glazed = run(&mut s, "set_glazing", json!({ "id": id, "transmittance": 0.35 })).unwrap();
    assert!((glazed["window"]["transmittance"].as_f64().unwrap() - 0.35).abs() < 1e-6, "{glazed}");
    let after = run(&mut s, "calculate_daylight", json!({ "room": "+R1" })).unwrap()[0]["average"].as_f64().unwrap();
    assert!(before > 0.1 && (after / before - 0.5).abs() < 0.01, "{after} after {before}");
}

#[test]
fn the_daylight_of_the_plot_sets_the_target_and_adds_to_the_luminaires() {
    let (mut s, _) = floor_room();
    run(&mut s, "set_room_lighting", json!({ "room": "+R1", "use": "office" })).unwrap();
    run(&mut s, "add_wall_opening", json!({ "room": "+R1", "kind": "window", "wall": "wall1", "width": 4000, "height": 1500 })).unwrap();
    // Nothing is known of the place: the office asks for the 2 % of its use.
    let plot = run(&mut s, "set_daylight", json!({})).unwrap();
    assert_eq!((plot["outside"].as_f64(), plot["median"].as_f64(), plot["daylight_factor"].as_f64(), plot["level"].as_f64()), (Some(10_000.0), None, None, Some(300.0)));
    let d = run(&mut s, "calculate_daylight", json!({ "room": "+R1" })).unwrap()[0].clone();
    assert_eq!((d["required"].as_f64(), d["required_by"].as_str(), d["median_outside"].as_f64(), d["shaded"].as_bool()), (Some(2.0), Some("use"), None, Some(false)), "{d}");
    // Half of the daylight hours reach 12 000 lx: 300 lx are 2.5 % of them.
    let plot = run(&mut s, "set_daylight", json!({ "median": 12000 })).unwrap();
    assert_eq!((plot["outside"].as_f64(), plot["median"].as_f64(), plot["daylight_factor"].as_f64()), (Some(10_000.0), Some(12_000.0), Some(2.5)));
    let asked = run(&mut s, "calculate_daylight", json!({ "room": "+R1" })).unwrap()[0].clone();
    assert_eq!((asked["required"].as_f64(), asked["required_by"].as_str(), asked["median_outside"].as_f64(), asked["average"].as_f64()), (Some(2.5), Some("place"), Some(12_000.0), d["average"].as_f64()), "{asked}");
    assert_eq!(run(&mut s, "list_lighting", json!({ "room": "+R1" })).unwrap()[0]["daylight_factor"].as_f64(), Some(2.5));
    // A daylight factor typed for the room stays.
    run(&mut s, "set_room_lighting", json!({ "room": "+R1", "daylight_factor": 1 })).unwrap();
    let typed = run(&mut s, "calculate_daylight", json!({ "room": "+R1" })).unwrap()[0].clone();
    assert_eq!((typed["required"].as_f64(), typed["required_by"].as_str()), (Some(1.0), Some("room")));
    run(&mut s, "set_room_lighting", json!({ "room": "+R1", "daylight_factor": 0 })).unwrap();

    // The outer walls are 300 mm thick and the openings as deep; thinner walls show more sky.
    let listed = run(&mut s, "list_lighting", json!({ "room": "+R1" })).unwrap();
    assert_eq!((listed[0]["wall_thickness"].as_f64(), listed[0]["windows"][0]["depth"].as_f64()), (Some(300.0), Some(300.0)));
    let thin = run(&mut s, "set_room_lighting", json!({ "room": "+R1", "wall_thickness": 0 })).unwrap();
    assert_eq!((thin["wall_thickness"].as_f64(), thin["windows"][0]["depth"].as_f64()), (Some(0.0), Some(0.0)));
    let free = run(&mut s, "calculate_daylight", json!({ "room": "+R1" })).unwrap()[0]["average"].as_f64().unwrap();
    let deep = d["average"].as_f64().unwrap();
    assert!(deep < 0.97 * free && deep > 0.6 * free, "{deep} of {free} %");
    assert_eq!(run(&mut s, "set_room_lighting", json!({ "room": "+R1", "wall_thickness": 300 })).unwrap()["wall_thickness"].as_f64(), Some(300.0));
    for bad in [json!({ "room": "+R1", "wall_thickness": 2500 }), json!({ "room": "+R1", "wall_thickness": -1 })] {
        assert!(run(&mut s, "set_room_lighting", bad.clone()).is_err(), "{bad}");
    }
    for bad in [json!({ "outside": 0 }), json!({ "outside": -10 }), json!({ "median": -5 })] {
        assert!(run(&mut s, "set_daylight", bad.clone()).is_err(), "{bad}");
    }

    // Both lights: the luminaires and, at the light outside of the plot, the daylight.
    let night = run(&mut s, "calculate_lighting", json!({ "room": "+R1" })).unwrap()[0]["average"].as_f64().unwrap();
    let both = run(&mut s, "calculate_with_daylight", json!({ "room": "+R1", "points": true })).unwrap()[0].clone();
    assert_eq!((both["room"].as_str(), both["sky"].as_str(), both["unit"].as_str(), both["outside"].as_f64()), (Some("+R1"), Some("overcast"), Some("lx"), Some(10_000.0)), "{both}");
    let (average, by_day) = (both["average"].as_f64().unwrap(), both["daylight"].as_f64().unwrap());
    assert!((both["luminaires"].as_f64().unwrap() - night).abs() < 0.06 && (by_day - 100.0 * deep).abs() < 0.6 && (average - night - by_day).abs() < 0.2, "{both} after {night} lx and {deep} %");
    assert!((both["daylight_factor"].as_f64().unwrap() - deep).abs() < 0.006 && both["minimum"].as_f64() <= both["median"].as_f64() && both["median"].as_f64() <= both["maximum"].as_f64());
    let values = both["values"].as_array().unwrap();
    assert!(values.len() as u64 == both["points"].as_u64().unwrap() && values.iter().all(|v| v["lux"].as_f64().is_some_and(|l| l > 0.0) && v["x"].is_number() && v["z"].is_number()));
    // At another light outside: typed for once, or that of the plot.
    let dim = run(&mut s, "calculate_with_daylight", json!({ "outside": 2000 })).unwrap()[0].clone();
    assert!((dim["daylight"].as_f64().unwrap() - 20.0 * deep).abs() < 0.2 && dim["outside"].as_f64() == Some(2000.0) && dim.get("values").is_none(), "{dim}");
    assert_eq!(run(&mut s, "set_daylight", json!({ "outside": 2000 })).unwrap()["outside"].as_f64(), Some(2000.0));
    assert_eq!(run(&mut s, "calculate_with_daylight", json!({ "room": "+R1" })).unwrap()[0]["average"], dim["average"]);
    assert!(run(&mut s, "calculate_with_daylight", json!({ "room": "+NONE" })).is_err() && run(&mut s, "calculate_with_daylight", json!({ "outside": -1 })).is_err());
    // The daylight of the plot is part of the project.
    let day = s.project().unwrap().layout.daylight;
    assert_eq!((day.outside, day.median), (2000.0, 12_000.0));
}

#[test]
fn the_sun_stands_where_place_date_and_time_put_it() {
    let (mut s, _) = floor_room();
    run(&mut s, "add_wall_opening", json!({ "room": "+R1", "kind": "window", "wall": "wall1", "width": 4000, "height": 1500 })).unwrap();
    // The plot has no place: the sun is told for a typed one only.
    assert!(run(&mut s, "sun_position", json!({})).is_err() && run(&mut s, "calculate_daylight_at_moment", json!({})).is_err());
    let berlin = json!({ "latitude": 52.5, "longitude": 13.4, "month": 6, "day": 21, "time": 12 });
    let at = run(&mut s, "sun_position", berlin.clone()).unwrap();
    let of = |v: &Value, key: &str| v[key].as_f64().unwrap();
    assert!((of(&at, "altitude") - 60.9).abs() < 0.3 && of(&at, "azimuth") > 170.0 && of(&at, "azimuth") < 180.0, "{at}");
    assert_eq!((of(&at, "zone"), at["day_of_year"].as_u64(), at["sky"].as_str()), (1.0, Some(172), Some("clear")));
    assert!(of(&at, "sunrise") > 3.5 && of(&at, "sunrise") < 3.9 && of(&at, "sunset") > 20.4 && of(&at, "sunset") < 20.7, "{at}");
    assert!(of(&at, "direct_normal") > 90_000.0 && (of(&at, "diffuse_horizontal") - 15_290.0).abs() < 60.0, "{at}");
    // On summer time the same sun stands there an hour later on the clocks.
    let mut summer = berlin.clone();
    (summer["zone"], summer["time"]) = (json!(2), json!(13));
    let later = run(&mut s, "sun_position", summer).unwrap();
    assert!((of(&later, "altitude") - of(&at, "altitude")).abs() < 0.05 && (of(&later, "sunrise") - of(&at, "sunrise") - 1.0).abs() < 1e-9, "{later}");
    // Under clouds no sun shines; at night nothing does.
    let mut grey = berlin.clone();
    grey["sky"] = json!("overcast");
    let cloudy = run(&mut s, "sun_position", grey).unwrap();
    assert!(of(&cloudy, "direct_normal") == 0.0 && (of(&cloudy, "diffuse_horizontal") - 18_650.0).abs() < 80.0, "{cloudy}");
    let mut night = berlin.clone();
    night["time"] = json!(1);
    let dark = run(&mut s, "sun_position", night).unwrap();
    assert!(of(&dark, "altitude") < 0.0 && of(&dark, "direct_normal") == 0.0 && of(&dark, "diffuse_horizontal") == 0.0, "{dark}");
    for bad in [json!({ "latitude": 52.5 }), json!({ "latitude": 52.5, "longitude": 13.4, "month": 6 }), json!({ "latitude": 52.5, "longitude": 13.4, "month": 2, "day": 30 }), json!({ "latitude": 52.5, "longitude": 13.4, "sky": "rain" }), json!({ "latitude": 95, "longitude": 13.4 })] {
        assert!(run(&mut s, "sun_position", bad.clone()).is_err(), "{bad}");
    }

    // The plot gets its place and a moment of its own.
    run(&mut s, "set_reference_point", json!({ "latitude": 52.5, "longitude": 13.4 })).unwrap();
    assert!(daylight_issues(&s).is_empty());
    let plot = run(&mut s, "set_daylight", json!({ "month": 6, "day": 21, "time": 12, "sky": "partly_cloudy" })).unwrap();
    let m = &plot["moment"];
    assert_eq!((m["month"].as_u64(), m["day"].as_u64(), m["time"].as_f64(), m["zone"].as_f64(), m["sky"].as_str()), (Some(6), Some(21), Some(12.0), None, Some("partly_cloudy")), "{plot}");
    assert!((of(&m["sun"], "altitude") - of(&at, "altitude")).abs() < 1e-9 && of(&m["sun"], "direct_normal") < of(&at, "direct_normal") && plot["outside"].as_f64() == Some(10_000.0), "{plot}");
    assert_eq!(run(&mut s, "sun_position", json!({})).unwrap(), m["sun"]);
    let zoned = run(&mut s, "set_daylight", json!({ "zone": 2 })).unwrap();
    assert_eq!((zoned["moment"]["zone"].as_f64(), zoned["moment"]["sun"]["zone"].as_f64(), zoned["moment"]["month"].as_u64()), (Some(2.0), Some(2.0), Some(6)));
    let back = run(&mut s, "set_daylight", json!({ "zone_of_longitude": true })).unwrap();
    assert_eq!(back, plot);
    for bad in [json!({ "month": 6 }), json!({ "time": 25 }), json!({ "sky": "rain" }), json!({ "zone": 20 }), json!({ "month": 2, "day": 30 })] {
        assert!(run(&mut s, "set_daylight", bad.clone()).is_err(), "{bad}");
    }
    assert_eq!(run(&mut s, "set_daylight", json!({})).unwrap(), plot);

    // The room at that moment, in lux.
    let rooms = run(&mut s, "calculate_daylight_at_moment", json!({ "room": "+R1", "points": true })).unwrap();
    let r = &rooms[0];
    assert_eq!((r["room"].as_str(), r["sky"].as_str(), r["unit"].as_str(), r["sun_up"].as_bool(), r["windows"].as_u64()), (Some("+R1"), Some("partly_cloudy"), Some("lx"), Some(true), Some(1)), "{r}");
    assert!(of(r, "average") > 200.0 && of(r, "maximum") >= of(r, "average") && of(r, "minimum") > 0.0 && of(r, "direct_normal") > 10_000.0, "{r}");
    assert!(r["hours_of_sun"].as_f64().is_some() && r["sunlit_patches"].as_u64().is_some());
    assert_eq!(r["values"].as_array().unwrap().len() as u64, r["points"].as_u64().unwrap());
    // A clear sky with its sun gives the window's side more than a cloudy one, or the same sky less sun.
    assert!(run(&mut s, "calculate_daylight_at_moment", json!({})).unwrap().as_array().unwrap().len() == 1 && run(&mut s, "calculate_daylight_at_moment", json!({ "room": "+NONE" })).is_err());

    // A moment without a place: the check says so, and nothing is calculated.
    run(&mut s, "set_reference_point", json!({ "remove": true })).unwrap();
    let found = daylight_issues(&s);
    assert!(found.len() == 1 && found[0].contains("latitude and longitude"), "{found:?}");
    assert!(run(&mut s, "calculate_daylight_at_moment", json!({})).is_err());
    let usual = run(&mut s, "set_daylight", json!({ "month": 3, "day": 21, "time": 12, "sky": "clear" })).unwrap();
    assert!(usual["moment"]["sun"].is_null() && daylight_issues(&s).is_empty(), "{usual}");
}

#[test]
fn a_window_takes_a_blind_for_the_daylight_at_a_moment() {
    let (mut s, _) = floor_room();
    run(&mut s, "add_wall_opening", json!({ "room": "+R1", "kind": "window", "wall": "wall1", "width": 4000, "height": 1500 })).unwrap();
    run(&mut s, "set_reference_point", json!({ "latitude": 52.5, "longitude": 13.4 })).unwrap();
    run(&mut s, "set_daylight", json!({ "month": 6, "day": 21, "time": 12, "sky": "clear" })).unwrap();
    let listed = run(&mut s, "list_lighting", json!({ "room": "+R1" })).unwrap();
    let window = listed[0]["windows"][0]["id"].as_u64().unwrap();
    assert!(listed[0]["windows"][0]["blind"].is_null());
    let at_moment = |s: &mut Session| run(s, "calculate_daylight_at_moment", json!({ "room": "+R1" })).unwrap()[0].clone();
    let of = |v: &Value, key: &str| v[key].as_f64().unwrap();
    let bare = at_moment(&mut s);
    let factor = run(&mut s, "calculate_daylight", json!({ "room": "+R1" })).unwrap();
    assert!(of(&bare, "average") > 100.0 && bare["blinds"].as_u64() == Some(0), "{bare}");
    // A common blind, all the way down; the answer is the window with it.
    let set = run(&mut s, "set_blind", json!({ "id": window, "preset": "screen" })).unwrap();
    let b = &set["window"]["blind"];
    assert_eq!((set["room"].as_str(), set["window"]["id"].as_u64(), b["kind"].as_str(), b["lowered"].as_f64()), (Some("+R1"), Some(window), Some("fabric"), Some(1.0)), "{set}");
    assert!((of(b, "transmittance") - 0.1).abs() < 1e-6 && (of(b, "openness") - 0.05).abs() < 1e-6 && b["width"].is_null(), "{set}");
    assert_eq!(run(&mut s, "list_lighting", json!({ "room": "+R1" })).unwrap()[0]["windows"][0]["blind"], *b);
    let screened = at_moment(&mut s);
    assert!(of(&screened, "average") < 0.2 * of(&bare, "average") && of(&screened, "average") > 0.0 && screened["blinds"].as_u64() == Some(1), "{screened} after {bare}");
    // The glare from the window at the assumed seats: the blind lowers it.
    let (g, behind) = (&bare["glare"], &screened["glare"]);
    assert!(g["assumed_seats"].as_bool() == Some(true) && g["seats"].as_u64() > Some(0) && g["worst"]["class"] == g["class"] && g["worst"]["eye_illuminance"].as_f64() > Some(0.0), "{g}");
    assert!(of(behind, "dgp") < of(g, "dgp") && ["imperceptible", "perceptible", "disturbing", "intolerable"].contains(&g["class"].as_str().unwrap()), "{behind} after {g}");
    // The daylight factor is that of the window without it.
    let with = run(&mut s, "calculate_daylight", json!({ "room": "+R1" })).unwrap();
    assert_eq!((&with[0]["average"], &with[0]["minimum"], &with[0]["maximum"]), (&factor[0]["average"], &factor[0]["minimum"], &factor[0]["maximum"]));
    assert_eq!(with[0]["windows"][0]["blind"], *b);
    // Slats with values of their own, by the room; half lowered more comes in.
    let slats = run(&mut s, "set_blind", json!({ "room": "+R1", "kind": "slats", "width": 50, "spacing": 42, "angle": 30, "reflectance": 0.6, "lowered": 0.5 })).unwrap();
    let b = &slats[0]["window"]["blind"];
    assert_eq!((slats.as_array().map(Vec::len), b["kind"].as_str(), b["lowered"].as_f64(), b["width"].as_f64(), b["spacing"].as_f64(), b["angle"].as_f64()), (Some(1), Some("slats"), Some(0.5), Some(50.0), Some(42.0), Some(30.0)), "{slats}");
    assert!((of(b, "reflectance") - 0.6).abs() < 1e-6 && b["transmittance"].is_null());
    let half = at_moment(&mut s);
    assert!(of(&half, "average") > of(&screened, "average") && of(&half, "average") < of(&bare, "average"), "{half}");
    // A blackout blind takes all of it; pulled up it is as without.
    run(&mut s, "set_blind", json!({ "id": window, "preset": "blackout", "lowered": 1 })).unwrap();
    let black = at_moment(&mut s);
    assert_eq!((of(&black, "maximum"), of(&black["glare"], "dgp")), (0.0, 0.0));
    run(&mut s, "set_blind", json!({ "id": window, "lowered": 0 })).unwrap();
    let up = at_moment(&mut s);
    assert_eq!((of(&up, "average"), up["blinds"].as_u64()), (of(&bare, "average"), Some(0)));
    // What cannot be is refused and changes nothing.
    let kept = run(&mut s, "list_lighting", json!({ "room": "+R1" })).unwrap();
    for bad in [
        json!({}),
        json!({ "id": window, "room": "+R1" }),
        json!({ "id": 999_999 }),
        json!({ "room": "+NONE" }),
        json!({ "id": window, "preset": "curtain" }),
        json!({ "id": window, "kind": "glass" }),
        json!({ "id": window, "lowered": 1.5 }),
        json!({ "id": window, "transmittance": 0.1, "openness": 0.4 }),
        json!({ "id": window, "kind": "slats", "width": 0 }),
        json!({ "id": window, "angle": 120 }),
        json!({ "id": window, "reflectance": 1 }),
    ] {
        assert!(run(&mut s, "set_blind", bad.clone()).is_err(), "{bad}");
    }
    assert_eq!(run(&mut s, "list_lighting", json!({ "room": "+R1" })).unwrap(), kept);
    // Taken away, by the room; a room without a window to the sky has none to give.
    let none = run(&mut s, "set_blind", json!({ "room": "+R1", "remove": true })).unwrap();
    assert!(none[0]["window"]["blind"].is_null() && s.project().unwrap().layout.enclosures.iter().all(|e| e.blinds.is_empty()), "{none}");
}

/// The text of a weather file of a place at 52.5° north, 13.4° east: every day alike,
/// with sun and sky around noon.
fn weather_file() -> String {
    let mut text = String::from("LOCATION,Berlin,BE,DEU,Test,103840,52.50,13.40,1.0,34.0\nDESIGN CONDITIONS,0\nTYPICAL/EXTREME PERIODS,0\nGROUND TEMPERATURES,0\nHOLIDAYS/DAYLIGHT SAVINGS,No,0,0,0\nCOMMENTS 1,\nCOMMENTS 2,\nDATA PERIODS,1,1,Data,Sunday, 1/ 1,12/31\n");
    for (month, days) in sun::DAYS.into_iter().enumerate() {
        for day in 1..=days {
            for hour in 1..=24 {
                let (direct, diffuse) = if (10..=15).contains(&hour) { (500, 150) } else { (0, 0) };
                text += &format!("2001,{},{day},{hour},0,?9,8.0,4.0,75,101000,0,0,300,0,{direct},{diffuse},0,0,0,0,180,2.0,5,5,20.0,77777,9,999999999,150,0.1,0,88,0.2,0.0,1.0\n", month + 1);
            }
        }
    }
    text
}

#[test]
fn the_plot_takes_a_year_of_weather_and_the_rooms_their_daylight_over_it() {
    let (mut s, _) = floor_room();
    run(&mut s, "add_wall_opening", json!({ "room": "+R1", "kind": "window", "wall": "wall1", "width": 4000, "height": 1500 })).unwrap();
    run(&mut s, "set_room_lighting", json!({ "room": "+R1", "use": "office" })).unwrap();
    let of = |v: &Value, key: &str| v[key].as_f64().unwrap();
    // Without a year of weather there is no year of a room.
    assert!(run(&mut s, "set_daylight", json!({})).unwrap()["weather"].is_null());
    assert!(run(&mut s, "calculate_daylight_year", json!({ "room": "+R1" })).is_err());
    assert!(run(&mut s, "set_weather", json!({})).is_err());
    // A year without a file needs a place: typed, or that of the plot.
    assert!(run(&mut s, "set_weather", json!({ "synthetic": true })).is_err());
    assert!(run(&mut s, "set_weather", json!({ "synthetic": true, "latitude": 48 })).is_err());
    let made = run(&mut s, "set_weather", json!({ "synthetic": true, "latitude": 48, "longitude": 11 })).unwrap();
    let w = &made["weather"];
    assert_eq!((w["synthetic"].as_bool(), w["file"].is_null(), w["latitude"].as_f64(), w["zone"].as_f64()), (Some(true), true, Some(48.0), Some(1.0)), "{made}");
    assert!(of(w, "hours_of_sunshine") > 1000.0 && of(w, "global_horizontal") > 800.0 && of(&made, "median") == of(w, "median") && of(w, "median") > 5000.0, "{made}");
    run(&mut s, "set_reference_point", json!({ "latitude": 52.5, "longitude": 13.4 })).unwrap();
    assert_eq!(run(&mut s, "set_weather", json!({ "synthetic": true })).unwrap()["weather"]["latitude"].as_f64(), Some(52.5));
    // A weather file: its place, its hours; one that is none is refused and changes nothing.
    assert!(run(&mut s, "set_weather", json!({ "content": "no,weather\n1,2\n" })).is_err());
    let read = run(&mut s, "set_weather", json!({ "content": weather_file(), "file": "Berlin.epw" })).unwrap();
    let w = &read["weather"];
    assert_eq!((w["place"].as_str(), w["file"].as_str(), w["synthetic"].as_bool(), w["hours_of_sunshine"].as_u64()), (Some("Berlin, DEU"), Some("Berlin.epw"), Some(false), Some(365 * 6)), "{read}");
    assert!((of(w, "latitude") - 52.5).abs() < 1e-6 && of(w, "global_horizontal") > 300.0);
    assert_eq!(s.project().unwrap().layout.weather.as_ref().map(|w| w.hours.name.as_str()), Some("Berlin.epw"));
    // The year of the room: an office from 8 to 18 o'clock on five days.
    let listed = run(&mut s, "list_lighting", json!({ "room": "+R1" })).unwrap();
    assert_eq!((listed[0]["blinds_fixed"].as_bool(), listed[0]["hours_of_use"]["from"].as_u64(), listed[0]["hours_of_use"]["hours"].as_u64()), (Some(false), Some(8), Some(2610)));
    let year = run(&mut s, "calculate_daylight_year", json!({ "room": "+R1", "points": true })).unwrap()[0].clone();
    assert_eq!((year["room"].as_str(), year["required"].as_f64(), year["hours_of_use"]["hours"].as_u64(), year["blinds"].is_null()), (Some("+R1"), Some(500.0), Some(2610), true), "{year}");
    // Light in six of the ten hours of use: the autonomy cannot be above that.
    assert!(of(&year, "daylight_autonomy") > 5.0 && of(&year, "daylight_autonomy") <= 60.0 && of(&year, "too_dark") >= 40.0, "{year}");
    assert!((of(&year, "too_dark") + of(&year, "useful") + of(&year, "too_bright") - 100.0).abs() < 0.2 && of(&year, "most_hours_of_sun") >= of(&year, "hours_of_sun"), "{year}");
    let values = year["values"].as_array().unwrap();
    assert_eq!((values.len() as u64, year["months"].as_array().map(Vec::len)), (year["points"].as_u64().unwrap(), Some(12)));
    assert!(values.iter().all(|v| (0.0..=100.0).contains(&of(v, "autonomy")) && of(v, "hours_of_sun") <= 365.0 * 6.0));
    let glare = &year["glare"];
    assert!(glare["assumed_seats"].as_bool() == Some(true) && glare["seats"].as_u64() > Some(0) && (0.0..=100.0).contains(&of(glare, "hours_with_glare")), "{glare}");
    // Blinds that stay down all year: darker, and lowered in every hour of use.
    let window = listed[0]["windows"][0]["id"].as_u64().unwrap();
    run(&mut s, "set_blind", json!({ "id": window, "preset": "blackout", "lowered": 1 })).unwrap();
    let set = run(&mut s, "set_room_lighting", json!({ "room": "+R1", "blinds_fixed": true })).unwrap();
    assert_eq!(set["blinds_fixed"].as_bool(), Some(true));
    let dark = run(&mut s, "calculate_daylight_year", json!({})).unwrap();
    let of_room = dark.as_array().unwrap().iter().find(|r| r["room"] == "+R1").unwrap();
    assert_eq!((of(of_room, "daylight_autonomy"), of_room["blinds"]["rule"].as_str(), of_room["blinds"]["hours_lowered"].as_u64(), of_room["values"].is_null()), (0.0, Some("fixed"), Some(2610), true), "{dark}");
    assert_eq!(of(&of_room["glare"], "hours_with_glare"), 0.0, "{dark}");
    assert_eq!(of(of_room, "hours_of_sun"), of(&year, "hours_of_sun"));
    // The year goes away again; what the plot took from it stays.
    let gone = run(&mut s, "set_weather", json!({ "remove": true })).unwrap();
    assert!(gone["weather"].is_null() && of(&gone, "median") > 0.0 && s.project().unwrap().layout.weather.is_none());
}
