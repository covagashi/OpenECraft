use super::*;
use crate::lighting::tests::{lamp, place, room};
use crate::model::panel::SitePlace;
use crate::panel::{Face, Opening};

const CEILING: &str = "GEN.LAMP-CEILING-LED";

fn lines(text: &str) -> Vec<&str> {
    text.lines().collect()
}

/// The lines of the section `name` of a file.
fn part<'a>(text: &'a str, name: &str) -> Vec<&'a str> {
    let all = lines(text);
    let from = all.iter().position(|l| *l == format!("[{name}]")).unwrap_or_else(|| panic!("no section {name} in\n{text}"));
    all[from + 1..].iter().copied().take_while(|l| !l.starts_with('[')).collect()
}

#[test]
fn numbers_are_short_and_never_minus_zero() {
    assert_eq!([num(0.0), num(-0.0), num(-0.0004), num(2.5), num(10.0), num(1.23456), num(-3.1)], ["0", "0", "0", "2.5", "10", "1.235", "-3.1"]);
    assert_eq!([m(2800.0), m(750.0), m(0.0)], ["2.8", "0.75", "0"]);
    assert_eq!(value(" Open-plan\n office  "), "Open-plan office");
    assert_eq!([section("GEN.LAMP-CEILING-LED"), section("A B/C[1]"), section(" ")], ["GEN.LAMP-CEILING-LED", "A_B_C_1_", "LUMINAIRE"]);
}

#[test]
fn a_room_is_written_with_its_corners_openings_and_luminaires() {
    let (mut prj, ri) = room();
    prj.info.name = "Hand-over".into();
    prj.info.date = "2026-12-10".into();
    prj.info.creator = "OpenECraft".into();
    prj.layout.enclosures[ri].lighting.plane = 800.0;
    place(&mut prj, ri, CEILING, [1000.0, 1500.0]);
    place(&mut prj, ri, CEILING, [3000.0, 1500.0]);
    // A door in the rear wall, a window in the wall to the right.
    panel::add_opening(&mut prj, ri, Opening::Door, Face::Wall(0), Some(500.0), Some((1000.0, 2000.0)), None).unwrap();
    panel::add_opening(&mut prj, ri, Opening::Window, Face::Wall(1), Some(1000.0), Some((1200.0, 1300.0)), Some(900.0)).unwrap();
    let text = file(&prj, &[ri], &|_| "Office".to_string());

    assert_eq!(part(&text, "VERSION"), ["STFF=1.0.5", "Progname=OpenECraft", concat!("Progvers=", env!("CARGO_PKG_VERSION"))]);
    assert_eq!(part(&text, "PROJECT"), ["Name=Hand-over", "Date=2026-12-10", "Operator=OpenECraft", "NrRooms=1", "Room1=ROOM.R1"]);
    let r = part(&text, "ROOM.R1");
    assert_eq!(r[..5], ["Name=+R1", "Description=Office", "Height=2.8", "WorkingPlane=0.8", "NrPoints=4"]);
    // The room of 4 m by 3 m: its rear wall is at the top of the plan (y 0), its front
    // 3 m below; the corners go round counter-clockwise.
    let points: Vec<&str> = r.iter().copied().filter(|l| l.starts_with("Point")).collect();
    assert_eq!(points.len(), 4);
    let at = |l: &str| -> [f64; 2] { let v: Vec<f64> = l.split('=').nth(1).unwrap().split(' ').map(|n| n.parse().unwrap()).collect(); [v[0], v[1]] };
    let pts: Vec<[f64; 2]> = points.iter().map(|l| at(l)).collect();
    let area: f64 = (0..4).map(|i| pts[i][0] * pts[(i + 1) % 4][1] - pts[(i + 1) % 4][0] * pts[i][1]).sum::<f64>() / 2.0;
    assert!((area - 12.0).abs() < 1e-6, "{area}");
    assert!(pts.iter().all(|q| (q[0] == 0.0 || q[0] == 4.0) && (q[1] == 0.0 || q[1] == -3.0)), "{pts:?}");
    assert!(r.contains(&"R_Ceiling=0.7"));
    // The luminaires: their kind, their place on the plan and their height above the floor.
    let l = lighting_of(&prj, ri);
    assert!(r.contains(&"Lum1=GEN.LAMP-CEILING-LED") && r.contains(&"Lum2=GEN.LAMP-CEILING-LED") && r.contains(&"NrLums=2") && r.contains(&"NrStruct=0"));
    assert!(r.contains(&format!("Lum1.Pos=1 -1.5 {}", m(l)).as_str()) && r.contains(&format!("Lum2.Pos=3 -1.5 {}", m(l)).as_str()), "{r:?}");
    assert!(r.contains(&"Lum1.Rot=0 0 0"));
    // The door stands on the floor in the rear wall, the window has its sill.
    assert!(r.contains(&"NrFurns=2"));
    let furn = |k: usize| -> Vec<&str> { r.iter().copied().filter(|l| l.starts_with(&format!("Furn{k}"))).collect() };
    let door = furn(1);
    assert_eq!((door[0], door[1], door[4]), ("Furn1=door", "Furn1.Ref=ROOM.R1.F1", "Furn1.Size=1 2 0"));
    let pos = |l: &str| -> Vec<f64> { l.split('=').nth(1).unwrap().split(' ').map(|n| n.parse().unwrap()).collect() };
    let q = pos(door[3]);
    assert!(q[1] == 0.0 && q[2] == 0.0 && (0.0..=4.0).contains(&q[0]), "{q:?}");
    let window = furn(2);
    assert_eq!((window[0], window[4]), ("Furn2=win", "Furn2.Size=1.2 1.3 0"));
    let q = pos(window[3]);
    assert!((q[0] == 4.0 || q[0] == 0.0) && q[1] < 0.0 && q[1] > -3.0 && q[2] == 0.9, "{q:?}");
    // The two walls stand across each other: their openings are turned a quarter apart.
    let rot = |l: &str| pos(l)[2];
    assert_eq!(((rot(door[2]) - rot(window[2])).abs() / 90.0).round() as i32 % 2, 1, "{} {}", door[2], window[2]);

    // The kind of the luminaires once, after the rooms.
    assert_eq!(text.matches("[GEN.LAMP-CEILING-LED]").count(), 1);
    let k = part(&text, "GEN.LAMP-CEILING-LED");
    assert_eq!(k, ["Manufacturer=Generic", "Name=Ceiling light LED 18 W", "OrderNr=LAMP-CEILING-LED", "Box=0.3 0.3 0.08", "Shape=0", "Load=18", "Flux=2000", "NrLamps=1", "MountingType=1"]);
    assert!(text.is_ascii() && text.ends_with('\n'));
}

/// The height the luminaires of room `ri` hang at, mm.
fn lighting_of(prj: &Project, ri: usize) -> f32 {
    luminaires(prj, ri)[0].height
}

#[test]
fn rooms_keep_their_places_on_the_site_and_kinds_are_told_apart() {
    let (mut prj, first) = room();
    let second = {
        let mut e = panel::new_room(&mut prj, "+R2", 2000.0, 2000.0, 2500.0);
        e.site = Some(SitePlace { x: 5000.0, z: 1000.0, angle: 0.0 });
        prj.layout.enclosures.push(e);
        prj.layout.enclosures.len() - 1
    };
    // A cabinet is no room and is left out.
    let cabinet = {
        let e = panel::new_enclosure(&mut prj, "", "+CAB");
        prj.layout.enclosures.push(e);
        prj.layout.enclosures.len() - 1
    };
    lamp(&mut prj, "X PANEL/1", |p| {
        p.manufacturer = "Lumen AG".into();
        p.order_number = "4711".into();
    });
    // Without an order number the type number stands in for it.
    lamp(&mut prj, "X_PANEL_1", |p| {
        p.order_number.clear();
        p.type_number = "T-1".into();
    });
    place(&mut prj, first, CEILING, [2000.0, 1500.0]);
    place(&mut prj, second, "X PANEL/1", [1000.0, 1000.0]);
    place(&mut prj, second, "X_PANEL_1", [500.0, 500.0]);
    let text = file(&prj, &[first, cabinet, second], &|ri| if ri == second { "Store".to_string() } else { String::new() });

    assert!(part(&text, "PROJECT").ends_with(&["NrRooms=2", "Room1=ROOM.R1", "Room2=ROOM.R2"]));
    let r = part(&text, "ROOM.R2");
    assert_eq!(r[..4], ["Name=+R2", "Description=Store", "Height=2.5", "WorkingPlane=0.75"]);
    // 5 m to the right and 1 m to the front of the first room.
    let xs: Vec<&str> = r.iter().copied().filter(|l| l.starts_with("Point")).collect();
    assert!(xs.iter().all(|l| l.contains("=5 ") || l.contains("=7 ")) && xs.iter().all(|l| l.ends_with(" -1") || l.ends_with(" -3")), "{xs:?}");
    assert!(r.iter().any(|l| l.starts_with("Lum1.Pos=6 -2 ")), "{r:?}");
    // Two parts whose numbers give the same section name get sections of their own.
    assert!(r.contains(&"Lum1=X_PANEL_1") && r.contains(&"Lum2=X_PANEL_1_2"), "{r:?}");
    assert_eq!(part(&text, "X_PANEL_1")[..3], ["Manufacturer=Lumen AG", "Name=Ceiling light LED 18 W", "OrderNr=4711"]);
    assert_eq!(part(&text, "X_PANEL_1_2")[2], "OrderNr=T-1");
    assert_eq!(text.matches("[ROOM.").count(), 2);
    // Sections in the order: version, project, rooms, kinds.
    let heads: Vec<&str> = lines(&text).into_iter().filter(|l| l.starts_with('[')).collect();
    assert_eq!(heads, ["[VERSION]", "[PROJECT]", "[ROOM.R1]", "[ROOM.R2]", "[GEN.LAMP-CEILING-LED]", "[X_PANEL_1]", "[X_PANEL_1_2]"]);
    // A room by its name, all rooms without one; a name no room has is an error.
    assert!(of(&prj, Some(" +R2 "), &|_| String::new()).unwrap().contains("NrRooms=1\nRoom1=ROOM.R1\n[ROOM.R1]\nName=+R2\n"));
    assert!(of(&prj, None, &|_| String::new()).unwrap().contains("NrRooms=2\n") && of(&prj, Some(""), &|_| String::new()).unwrap().contains("NrRooms=2\n"));
    assert!(of(&prj, Some("+R9"), &|_| String::new()).unwrap_err().contains("+R9"));
    // Nothing to hand over is a file without rooms.
    assert!(file(&prj, &[cabinet], &|_| String::new()).contains("NrRooms=0\n"));
}

#[test]
fn a_turned_room_turns_its_plan_and_its_luminaires() {
    let (mut prj, ri) = room();
    place(&mut prj, ri, CEILING, [1000.0, 500.0]);
    let straight = file(&prj, &[ri], &|_| String::new());
    prj.layout.enclosures[ri].site = Some(SitePlace { x: 0.0, z: 0.0, angle: 90.0 });
    let turned = file(&prj, &[ri], &|_| String::new());
    let rot = |text: &str| -> f64 { part(text, "ROOM.R1").iter().find(|l| l.starts_with("Lum1.Rot=")).unwrap().rsplit(' ').next().unwrap().parse().unwrap() };
    let pos = |text: &str| -> Vec<f64> { part(text, "ROOM.R1").iter().find(|l| l.starts_with("Lum1.Pos=")).unwrap().split('=').nth(1).unwrap().split(' ').map(|n| n.parse().unwrap()).collect() };
    assert_eq!(rot(&straight), 0.0);
    assert!(((rot(&turned) - rot(&straight)).rem_euclid(180.0) - 90.0).abs() < 1e-6, "{}", rot(&turned));
    // The luminaire keeps its distance from the corner of the room.
    let (a, b) = (pos(&straight), pos(&turned));
    assert!((a[0].hypot(a[1]) - b[0].hypot(b[1])).abs() < 1e-3 && a[2] == b[2] && a[..2] != b[..2], "{a:?} {b:?}");
}
