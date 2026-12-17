use super::*;
use crate::epr::chunk;
use crate::epr::tests::{chunk as build, record, text, Rec};
use crate::model::panel::{Enclosure, PanelItem};

fn symbol(id: u64, name: &str, variants: &str) -> Vec<u8> {
    let records = record(5, &[(-20, -20), (20, 20)], &[]);
    let names: Vec<u8> = variants.chars().map(|c| c as u8).collect();
    let mut parts = vec![build("GRS", &records, &[])];
    if !names.is_empty() {
        parts.push(build("SEI", &names, &[]));
    }
    build("SYM", &Rec::new(116).text(0, name).text(40, "-E%C").id(80, id).0, &[build("GRD", &[0; 8], &parts)])
}

fn placed(id: u64, symbol: u64, at: (i32, i32), variant: i32, tag: &str, function: &str) -> Vec<u8> {
    let rec = Rec::new(160).i32(64, at.0).i32(68, at.1).put(76, &1.0f32.to_le_bytes()).i32(88, variant).id(96, id).id(104, symbol);
    build("VSY", &rec.0, &[text("TIT", tag), text("FKT", function)])
}

fn drawn(kind: u8, pts: &[(i32, i32)]) -> Vec<u8> {
    build("ZCN", &record(kind, pts, &[]), &[])
}

fn rect(a: (i32, i32), b: (i32, i32)) -> Vec<u8> {
    drawn(3, &[a, (b.0, a.1), b, (a.0, b.1)])
}

fn label(a: (i32, i32), b: (i32, i32), words: &str) -> Vec<u8> {
    build("ZCN", &Rec::new(80).i32(0, a.0).i32(4, a.1).i32(8, b.0).i32(12, b.1).i32(16, 14).u8(60, 11).0, &[text("STL", words)])
}

fn sheet(id: u64, name: &str, children: &[Vec<u8>]) -> Vec<u8> {
    build("BLT", &Rec::new(140).text(0, name).id(72, id).u8(88, 3).u8(93, id as u8).i32(96, 1900).i32(100, -1).0, children)
}

const SOCKET: u64 = 1;
const LIGHT: u64 = 2;
const MOTION: u64 = 3;

/// A house of two levels at 1 : 50: a bath of 4 × 4 m and a hall of 3 × 4 m with a
/// door between them on the ground floor, one room above, and a circuit sheet.
fn house() -> File {
    let ground = [
        rect((200, 200), (1000, 1000)),
        label((500, 500), (700, 560), "Bad\r\n"),
        rect((1000, 200), (1600, 1000)),
        label((1200, 500), (1400, 560), "Flur\r\n"),
        // Hinged at (100 / 78), closed up to (100 / 60), open into the hall.
        drawn(2, &[(1000, 600), (1099, 600), (1180, 681), (1180, 780)]),
        label((1700, 1100), (2100, 1150), "Grundriss M 1:50\r\n"),
        placed(11, SOCKET, (230, 400), 0, "-XD1", ""),
        placed(12, SOCKET, (230, 800), 0, "-XD1", ""),
        placed(13, LIGHT, (600, 600), 0, "-E1", "Licht Bad"),
        placed(14, LIGHT, (1300, 230), 1, "-E2", ""),
        placed(15, MOTION, (1570, 600), 0, "-B1", ""),
        // In no room and near none.
        placed(16, SOCKET, (2500, 600), 0, "-XD9", ""),
    ];
    let upper = [rect((200, 200), (1600, 1000)), label((800, 500), (1000, 560), "Schlafen\r\n"), placed(21, SOCKET, (900, 230), 0, "-XD2", "")];
    let wire: Vec<Vec<u8>> = [(500, 500), (500, 900)].iter().map(|q| build("VBP", &Rec::new(8).i32(0, q.0).i32(4, q.1).0, &[])).collect();
    let circuits = [rect((200, 200), (1000, 1000)), label((500, 300), (700, 360), "Zähler\r\n"), placed(31, LIGHT, (500, 500), 0, "-E7", ""), build("VBG", &Rec::new(60).i32(52, 1).0, &wire)];
    let sheets = [sheet(1, "Installationsplan EG", &ground), sheet(2, "Installationsplan OG", &upper), sheet(3, "Stromkreise", &circuits)];
    let plant = build("ANL", &Rec::new(204).text(0, "Anlage 1").id(136, 1).i32(152, 2100).i32(156, 2970).i32(176, 8).0, &sheets);
    let symbols = [symbol(SOCKET, "Steckdose", ""), symbol(LIGHT, "Lampensymbole", "Deckenleuchte\0Wandleuchte\0"), symbol(MOTION, "Bewegungsmelder", "")];
    let bytes = [b"EP16".to_vec(), build("PRJ", &Rec::new(152).text(0, "Haus").0, &[symbols.to_vec(), vec![plant]].concat())].concat();
    File::read(&chunk::read(&bytes).unwrap())
}

fn room<'a>(prj: &'a Project, name: &str) -> &'a Enclosure {
    prj.layout.enclosures.iter().find(|e| e.name == name).unwrap_or_else(|| panic!("no room {name}"))
}

#[test]
fn floor_plans_become_levels_with_rooms_doors_and_devices() {
    let got = convert_with(&house(), Options { rooms: true, ..Default::default() });
    let prj = &got.project;
    let building = &prj.layout.buildings[0];
    assert_eq!((prj.layout.buildings.len(), building.description.as_str()), (1, "Anlage 1"));
    // The sheets without the word they share, one above the other.
    let levels: Vec<(&str, f32)> = building.levels.iter().map(|l| (l.name.as_str(), l.elevation)).collect();
    assert_eq!(levels, [("EG", 0.0), ("OG", 3000.0)]);

    // Paper millimetres times 50, the rooms beside each other where they are drawn.
    let (bath, hall, bedroom) = (room(prj, "+BAD"), room(prj, "+FLUR"), room(prj, "+SCHLAFEN"));
    assert_eq!((bath.width, bath.depth, bath.level, bath.site), (4000.0, 4000.0, building.levels[0].id, Some(SitePlace { x: 0.0, z: 0.0, angle: 0.0 })));
    assert_eq!((hall.width, hall.depth, hall.site), (3000.0, 4000.0, Some(SitePlace { x: 4000.0, z: 0.0, angle: 0.0 })));
    assert_eq!((bedroom.width, bedroom.level), (7000.0, building.levels[1].id));
    assert_eq!(prj.structures.entry(Aspect::Location, "BAD").map(|e| e.description.as_str()), Some("Bad"));

    // The door is one of the hall it opens into: 900 mm wide, hinged at the left.
    let door = hall.items.iter().find(|i| i.opening == Opening::Door).unwrap();
    assert_eq!((door.w, door.x, door.swing), (900.0, 1100.0, Swing::LeftIn));
    assert!(matches!(door.face, Face::Wall(_)) && !bath.items.iter().any(|i| i.opening == Opening::Door));

    // The devices hang in their rooms; a tag drawn twice names the first of them.
    let sockets: Vec<&PanelItem> = bath.items.iter().filter(|i| i.part == "GEN.SOCKET-F-UP").collect();
    assert_eq!(sockets.iter().map(|i| (i.kind, i.tag.as_str())).collect::<Vec<_>>(), [(ItemKind::Device, "-XD1"), (ItemKind::Accessory, "")]);
    assert!(sockets.iter().all(|i| matches!(i.face, Face::Wall(_))));
    let light = bath.items.iter().find(|i| i.tag == "-E1").unwrap();
    assert_eq!((light.part.as_str(), light.face, prj.devices["-E1"].description.as_str()), ("GEN.LAMP-CEILING-LED", Face::Roof, "Licht Bad"));
    assert_eq!(prj.devices["-E1"].parts[0].number, "GEN.LAMP-CEILING-LED");
    let on_wall = hall.items.iter().find(|i| i.tag == "-E2").unwrap();
    assert!(on_wall.part == "GEN.LAMP-WALL-LED" && matches!(on_wall.face, Face::Wall(_)));
    // A symbol without a part of its kind stands there as a device connection box.
    assert_eq!(hall.items.iter().find(|i| i.tag == "-B1").unwrap().part, CONNECTION_BOX);
    assert!(got.left_out.iter().any(|l| l.contains("Bewegungsmelder")), "{:?}", got.left_out);
    assert!(got.left_out.iter().any(|l| l.contains("beside their rooms")));
    assert!(got.left_out.iter().any(|l| l.starts_with("1 rooms, doors and devices")), "{:?}", got.left_out);
    assert!(prj.layout.find_device("-XD9").is_none() && prj.layout.find_device("-XD2").is_some());

    // The sheets are the installation plans of their levels, drawn from the rooms.
    assert_eq!(prj.pages[0].kind, PageKind::InstallationPlan(building.levels[0].id));
    assert_eq!(prj.pages[1].kind, PageKind::InstallationPlan(building.levels[1].id));
    assert!(prj.pages[0].scale == 50.0 && prj.pages[0].symbols.is_empty() && prj.pages[0].graphics().shapes().is_empty());
    // A sheet with wires is a circuit, whatever it draws.
    assert!(prj.pages[2].kind == PageKind::Schematic && prj.pages[2].symbols.len() == 1 && !prj.pages[2].graphics().shapes().is_empty());
}

#[test]
fn floor_plans_stay_drawings_without_the_option_and_take_a_scale() {
    let plain = convert(&house()).project;
    assert!(plain.layout.buildings.is_empty() && plain.layout.enclosures.is_empty());
    assert!(plain.pages[0].kind == PageKind::Schematic && plain.pages[0].symbols.len() == 6 && !plain.pages[0].graphics().shapes().is_empty());

    // 1 : 100 makes the rooms twice as large; the page keeps the scale it is told.
    let large = convert_with(&house(), Options { rooms: true, plan_scale: 100.0, ..Default::default() }).project;
    assert_eq!(room(&large, "+BAD").width, 8000.0);
    assert_eq!(large.pages[0].scale, 100.0);
    let small = convert_with(&house(), Options { rooms: true, plan_scale: 10.0, ..Default::default() }).project;
    assert_eq!(room(&small, "+BAD").width, 800.0);

    let scale = |words: &str| named_scale(&Sheet { drawings: vec![file::Drawing { record: file::Record { kind: kind::TEXT, ..Default::default() }, text: words.into(), cells: Vec::new() }], ..Default::default() });
    assert_eq!((scale("Maßstab 1 : 100"), scale("M 1:50"), scale("Blatt 11:50"), scale("1:2"), scale("ohne")), (Some(100.0), Some(50.0), None, None, None));
    // What a file holds is known before it is imported: the device far from any room is not in one.
    let seen = floor_plans(&house());
    assert_eq!(seen, [Seen { sheet: "1 Installationsplan EG".into(), rooms: 2, doors: 1, devices: 5 }, Seen { sheet: "2 Installationsplan OG".into(), rooms: 1, doors: 0, devices: 1 }]);
    assert_eq!((part_for("Steckdose", "CEE"), part_for("Schaltersymbole Bus", "Dimmer"), part_for("Motorsymbole", "")), (("GEN.SOCKET-CEE-16-5P", true), ("GEN.DIM-LED-UP", true), (CONNECTION_BOX, false)));
}
