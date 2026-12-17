use super::*;
use crate::epr::chunk;
use crate::epr::tests::{chunk as build, record, text, Rec};

#[test]
fn rotation_and_mirroring_are_converted() {
    // The old program turns first and mirrors then; here a symbol is mirrored first.
    for turns in 0..4u8 {
        for (mirror_x, mirror_y) in [(false, false), (true, false), (false, true), (true, true)] {
            let q = p(3.0, 1.0);
            let mut want = q.transform(turns, false);
            if mirror_x {
                want.x = -want.x;
            }
            if mirror_y {
                want.y = -want.y;
            }
            let (rot, mirror) = orientation(turns, mirror_x, mirror_y);
            assert!(q.transform(rot, mirror).same(want), "{turns} {mirror_x} {mirror_y}");
        }
    }
}

#[test]
fn tags_plants_and_names() {
    let sh = Sheet { location: "+W2".into(), ..Default::default() };
    let tag = |tag: &str, counter| tag_of(&Placed { tag: tag.into(), counter, ..Default::default() }, &sh);
    assert_eq!(tag("-F%C", 3), "-F3");
    assert_eq!(tag("-X2.%C+%P", 7), "-X2.7+W2");
    assert_eq!(tag("%SF%R.%C", 2), "-F.2");
    assert_eq!(tag("unbekannt", 0), "-unbekannt");
    assert_eq!(tag("  ", 0), "");
    // Without a location the sign in front of it goes too.
    assert_eq!(tag_of(&Placed { tag: "-E1+%P".into(), ..Default::default() }, &Sheet::default()), "-E1");

    let plant = |name: &str, short: &str| designation(&Plant { name: name.into(), short: short.into(), ..Default::default() });
    assert_eq!(plant("=HV1 Hauptverteilung KG", ""), "HV1");
    assert_eq!(plant("Unterverteilung OG", "UV2"), "UV2");
    assert_eq!(plant("Anlage 1", ""), "Anlage1");
    assert_eq!(plant("UV3 Garage", ""), "UV3");

    assert_eq!((letters("-F%C"), letters("%SQ%R.%C"), letters("-XD12"), letters("%C")), ("F".to_string(), "Q".to_string(), "XD".to_string(), String::new()));
    assert_eq!((slug("Leitungsschutzsch."), slug("Öffner, Taster")), ("leitungsschutzsch".to_string(), "oeffner_taster".to_string()));
    assert_eq!((cross_section(150), cross_section(1000), cross_section(0)), ("1.5 mm²".to_string(), "10 mm²".to_string(), String::new()));
    assert_eq!((class("Relais"), class("Öffner"), class("Motor")), (Class::Coil, Class::Contact(ContactKind::Nc), Class::Other));
}

#[test]
fn the_size_of_a_picture_is_read() {
    let jpeg = [0xFF, 0xD8, 0xFF, 0xE0, 0, 4, 1, 2, 0xFF, 0xC0, 0, 17, 8, 0, 30, 0, 40, 3, 1, 0x11, 0];
    assert_eq!(jpeg_size(&jpeg), Some([40, 30]));
    assert_eq!(jpeg_size(b"no picture at all"), None);
}

/// A symbol without connection points (`pins` false) or with one at its origin.
fn symbol(id: u64, name: &str, pins: bool) -> Vec<u8> {
    let mut records = record(5, &[(-20, -20), (20, 20)], &[]);
    if pins {
        records.extend(record(7, &[(0, 0), (0, 0)], &[(16, 1)]));
    }
    build("SYM", &Rec::new(116).text(0, name).text(40, "-E%C").id(80, id).0, &[build("GRD", &[0; 8], &[build("GRS", &records, &[])])])
}

fn placed(id: u64, symbol: u64, x: i32, tag: &str) -> Vec<u8> {
    let rec = Rec::new(160).i32(64, x).i32(68, 500).put(76, &1.5f32.to_le_bytes()).id(96, id).id(104, symbol);
    build("VSY", &rec.0, &[text("TIT", tag)])
}

fn project(plants: &[Vec<u8>]) -> File {
    let symbols = [symbol(1, "Leuchte", true), symbol(2, "Lampensymbole", false)];
    let bytes = [b"EP16".to_vec(), build("PRJ", &Rec::new(152).text(0, "Haus").0, &[symbols.to_vec(), plants.to_vec()].concat())].concat();
    File::read(&chunk::read(&bytes).unwrap())
}

fn sheet(kind: u8, number: u8, children: &[Vec<u8>]) -> Vec<u8> {
    build("BLT", &Rec::new(140).text(0, "Blatt").u8(88, kind).u8(93, number).i32(96, 2770).i32(100, 6).0, children)
}

#[test]
fn every_tag_has_one_main_function() {
    // The lamp in the schematic, again in the schematic, its symbol on the floor plan
    // and a symbol without a tag.
    let plan = sheet(3, 1, &[placed(11, 1, 300, "-E1"), placed(12, 1, 600, "-E1"), placed(13, 2, 900, "-E1"), placed(14, 2, 1200, ""), placed(15, 2, 1500, "-E2")]);
    let file = project(&[build("ANL", &Rec::new(204).text(0, "Anlage 1").id(136, 1).i32(176, 8).0, &[plan])]);
    let prj = convert(&file).project;
    let page = &prj.pages[0];
    // One plant without a designation: the pages have no function.
    assert_eq!((page.function.as_str(), page.symbols[0].tag.as_str()), ("", "-E1"));
    let funcs: Vec<Func> = page.symbols.iter().map(|s| prj.symbol(&s.sym).unwrap().func).collect();
    assert_eq!(funcs, [Func::Main { mirror: false }, Func::Auxiliary, Func::Overview, Func::Graphic, Func::Main { mirror: false }]);
    assert!(page.symbols[3].tag.is_empty());
    // Scaled symbols share the definition of their symbol.
    assert_eq!(page.symbols[0].sym, "user:epr_leuchte@1.5");
    assert_eq!(prj.symbols.iter().filter(|s| s.key.starts_with("user:epr_leuchte")).map(|s| s.key.as_str()).collect::<Vec<_>>(), ["user:epr_leuchte", "user:epr_leuchte_function"]);
    assert_eq!(prj.symbol(&page.symbols[0].sym).unwrap().pins.len(), 1);
    // A portrait sheet with paths of its own.
    let frame = crate::frame::of_page(&prj, 0);
    assert_eq!((frame.landscape, frame.columns), (false, 6));
}

#[test]
fn plants_are_functions_and_computed_sheets_are_report_pages() {
    let plant = |name: &str, id: u64, sheets: &[Vec<u8>]| build("ANL", &Rec::new(204).text(0, name).id(136, id).i32(176, 8).0, sheets);
    let sheets = [sheet(0, 1, &[]), sheet(1, 2, &[]), sheet(3, 3, &[]), sheet(3, 3, &[]), sheet(4, 4, &[]), sheet(2, 5, &[]), sheet(6, 6, &[])];
    let file = project(&[plant("=HV Haupt", 1, &sheets), plant("=HV Reserve", 2, &[sheet(3, 1, &[])]), plant("", 3, &[sheet(3, 1, &[])])]);
    let got = convert(&file);
    let pages: Vec<(&str, &str, PageKind)> = got.project.pages.iter().map(|pg| (pg.function.as_str(), pg.name.as_str(), pg.kind)).collect();
    assert_eq!(
        pages,
        [
            ("HV", "1", PageKind::Cover),
            ("HV", "2", PageKind::Report(ReportKind::TableOfContents.into())),
            ("HV", "3", PageKind::Schematic),
            ("HV", "3.2", PageKind::Schematic),
            ("HV", "4", PageKind::Report(ReportKind::TerminalDiagram.into())),
            ("HV", "5", PageKind::Report(ReportKind::DeviceList.into())),
            ("HV", "6", PageKind::Report(ReportKind::BillOfMaterials.into())),
            ("HV_2", "1", PageKind::Schematic),
            ("A3", "1", PageKind::Schematic),
        ]
    );
    assert!(got.left_out.is_empty(), "{:?}", got.left_out);
}

#[test]
fn terminals_with_the_same_number_are_levels() {
    let terminal = |id: u64, x: i32, number: i32| build("OBJ", &Rec::new(64).id(0, id).i32(24, x).i32(28, 500).i32(32, 2).i32(36, number).0, &[]);
    // A wire through the first terminal and one that ends on the second from the side.
    let wire = |points: &[(i32, i32)]| {
        let points: Vec<Vec<u8>> = points.iter().map(|q| build("VBP", &Rec::new(8).i32(0, q.0).i32(4, q.1).0, &[])).collect();
        build("VBG", &Rec::new(60).i32(52, 1).0, &points)
    };
    let plan = sheet(3, 1, &[wire(&[(300, 300), (300, 700)]), wire(&[(350, 500), (392, 500)]), terminal(21, 300, 1), terminal(22, 400, 1), terminal(23, 500, 2)]);
    let strip = build("KLM", &Rec::new(80).i32(52, 2).0, &[text("TIT", "-X7")]);
    let file = project(&[build("ANL", &Rec::new(204).text(0, "Anlage 1").id(136, 1).i32(176, 8).0, &[strip, plan])]);
    let got = convert(&file);
    let (prj, page) = (&got.project, &got.project.pages[0]);
    let labels: Vec<(&str, &str, u8)> = page.symbols.iter().map(|s| (s.tag.as_str(), s.label.as_str(), s.rot)).collect();
    assert_eq!(labels, [("-X7", "1", 0), ("-X7", "1.2", 1), ("-X7", "2", 0)]);
    assert_eq!(prj.strips["-X7"].levels.get("1.2"), Some(&2));
    assert!(got.left_out.iter().any(|l| l.contains("levels")));
    // The wire through the first terminal ends on both of its sides.
    let ends = |q: P| page.wires.iter().filter(|w| w.a.same(q) || w.b.same(q)).count();
    assert_eq!((ends(p(30.0, 49.2)), ends(p(30.0, 50.8)), ends(p(30.0, 50.0))), (1, 1, 0));
    // The second lies in its wire, which ends on its circle.
    assert_eq!(ends(p(39.2, 50.0)), 1);
    assert!(page.values["page.explicit_wire_junctions"] == "true");
}

#[test]
fn title_texts_dates_and_current_paths() {
    let plant = "{page.function.description}";
    assert_eq!(title_text("%Projekt", plant), "{project}");
    assert_eq!(title_text("ZNr.: %ZNR", plant), "ZNr.: {prop:page.drawing_number}");
    assert_eq!(title_text("%Seite / %Anzahl", plant), "{page.name} / {sheets}");
    assert_eq!(title_text("%Geändert %Anlage", plant), "{date} {page.function.description}");
    // The sheets before and after by their number alone, as the old program shows them.
    assert_eq!(title_text("%Prev/%Next", plant), "{prop:page.previous_local_name}/{prop:page.next_local_name}");
    // Lines kept free for a long value, an unknown placeholder and braces of the text.
    assert_eq!(title_text("%Owner\r\n\r\n", plant), "{prop:project.end_customer}\n\n");
    assert_eq!(title_text("%Unbekannt x {b}", plant), " x {{b}}");

    assert_eq!((date(46354.0), date(46354.9), date(45658.0), date(0.0)), ("2026-11-28".to_string(), "2026-11-28".to_string(), "2025-01-01".to_string(), String::new()));

    let eight = Plant { paths: 8, ..Default::default() };
    let landscape = Sheet::default();
    assert_eq!((column(&eight, &landscape, 150), column(&eight, &landscape, 2750), column(&eight, &landscape, 9000)), (1, 8, 8));
    let from_zero = Plant { paths: 8, zero_based: true, ..Default::default() };
    assert_eq!((column(&from_zero, &landscape, 150), column(&from_zero, &landscape, 2750)), (0, 7));
    // A sheet with paths of its own, upright.
    let upright = Sheet { paths: 4, portrait: true, ..Default::default() };
    assert_eq!(column(&eight, &upright, 1900), 4);
}

/// A sheet with an id, for references to it.
fn numbered(id: u64, children: &[Vec<u8>]) -> Vec<u8> {
    build("BLT", &Rec::new(140).text(0, "Blatt").id(72, id).u8(88, 3).u8(93, id as u8).i32(96, 1900).i32(100, -1).0, children)
}

/// A reference at a point to a sheet of the plant 1, and a wire to it from `from`.
fn reference(id: u64, at: (i32, i32), sheet: u64, text_of: &str, from: (i32, i32)) -> Vec<u8> {
    let object = build("OBJ", &Rec::new(64).id(0, id).u8(20, 2).i32(24, at.0).i32(28, at.1).id(32, 1).id(40, sheet).0, &[text("TIT", text_of)]);
    let points: Vec<Vec<u8>> = [from, at].iter().map(|q| build("VBP", &Rec::new(8).i32(0, q.0).i32(4, q.1).0, &[])).collect();
    [build("VBG", &Rec::new(60).u8(20, 6).id(24, id).i32(52, 1).0, &points), object].concat()
}

#[test]
fn references_join_wires_across_sheets() {
    let first = numbered(
        1,
        &[
            // Named by the texts, joined by the order, without another end, and a note.
            reference(11, (2750, 500), 2, "2.1", (1000, 500)),
            reference(13, (2750, 700), 2, "", (1000, 700)),
            reference(15, (2750, 900), 9, "", (1000, 900)),
            build("OBJ", &Rec::new(64).id(0, 17).u8(20, 2).i32(24, 500).i32(28, 1500).id(32, 1).id(40, 2).i32(56, 900).0, &[text("TIT", "siehe Blatt 2")]),
        ],
    );
    let second = numbered(2, &[reference(12, (150, 500), 1, "1.8", (1000, 500)), reference(14, (150, 700), 1, "", (1000, 700))]);
    let file = project(&[build("ANL", &Rec::new(204).text(0, "Anlage 1").id(136, 1).i32(176, 8).0, &[first, second])]);
    let got = convert(&file);
    let prj = &got.project;
    let label = |page: usize, x: f32, y: f32| prj.pages[page].symbols.iter().find(|s| s.pos.same(p(x, y))).map(|s| (prj.symbol(&s.sym).unwrap().func, s.label.clone(), s.rot)).unwrap();
    assert_eq!(label(0, 275.0, 50.0), (Func::Interruption, "1.8 / 2.1".to_string(), 0));
    assert_eq!(label(1, 15.0, 50.0).1, "1.8 / 2.1");
    // Without texts: the places of the two, as the old program writes them.
    assert_eq!((label(0, 275.0, 70.0).1, label(1, 15.0, 70.0).1), ("1.8 / 2.1 (2)".to_string(), "1.8 / 2.1 (2)".to_string()));
    assert_eq!(label(0, 275.0, 90.0).1, "1.8 ?");
    // The note points up and joins nothing.
    assert_eq!(label(0, 50.0, 150.0), (Func::Graphic, "siehe Blatt 2".to_string(), 3));
    let nl = crate::netlist::Netlist::build(prj, false);
    let across = nl.nets.iter().filter(|n| n.wires.iter().any(|w| w.0 == 0) && n.wires.iter().any(|w| w.0 == 1)).count();
    assert_eq!(across, 2);
    assert!(got.left_out.iter().any(|l| l.contains("1 pairs of references")), "{:?}", got.left_out);
    assert!(got.left_out.iter().any(|l| l.contains("Where 1 wires")), "{:?}", got.left_out);
}

#[test]
fn a_drawing_larger_than_the_page_is_scaled_down_on_request() {
    // A lamp far to the right of an A4 sheet with a wire down from it.
    let lamp = placed(11, 1, 4000, "-E1");
    let points: Vec<Vec<u8>> = [(4000, 500), (4000, 2500)].iter().map(|q| build("VBP", &Rec::new(8).i32(0, q.0).i32(4, q.1).0, &[])).collect();
    let wire = build("VBG", &Rec::new(60).u8(0, 1).id(8, 11).i32(16, 1).i32(52, 1).0, &points);
    let line = build("ZCN", &record(1, &[(200, 200), (4000, 200)], &[]), &[]);
    let file = project(&[build("ANL", &Rec::new(204).text(0, "Anlage 1").id(136, 1).i32(176, 8).0, &[numbered(1, &[lamp, wire, line])])]);

    let as_drawn = convert(&file);
    assert_eq!(as_drawn.project.pages[0].wires[0].b, p(400.0, 250.0));
    // The wire ends 68 mm below a drawing area 172 mm high; the lamp reaches about as
    // far over its 282 mm to the right.
    let (sheets, over) = oversized(&file);
    assert_eq!((sheets, over.len(), over[0].sheet.as_str()), (1, 1, "1 Blatt"));
    assert!(over[0].over >= 68.0 / 172.5 && over[0].over < 0.45, "{}", over[0].over);
    assert!(as_drawn.left_out.iter().any(|l| l.contains("1 sheets is larger")), "{:?}", as_drawn.left_out);

    let fitted = convert_with(&file, Options { fit: true, ..Default::default() });
    assert!(fitted.left_out.is_empty(), "{:?}", fitted.left_out);
    // A sheet that fits is counted, and a sheet the old program fills in is not.
    let small = build("ZCN", &record(1, &[(200, 200), (2000, 200)], &[]), &[]);
    let report = build("BLT", &Rec::new(140).text(0, "Inhalt").id(72, 3).u8(88, 1).u8(93, 3).i32(96, 1900).i32(100, -1).0, &[]);
    let plants = [
        build("ANL", &Rec::new(204).text(0, "=A1 Halle").id(136, 1).i32(176, 8).0, &[numbered(1, &[small]), report]),
        build("ANL", &Rec::new(204).text(0, "=A2 Hof").id(136, 2).i32(176, 8).0, &[numbered(2, &[build("ZCN", &record(1, &[(200, 200), (4000, 200)], &[]), &[])])]),
    ];
    let (sheets, over) = oversized(&project(&plants));
    assert_eq!((sheets, over.len(), over[0].sheet.as_str()), (2, 1, "=A2 Hof, 2 Blatt"));
    assert!((over[0].over - 108.0 / 282.0).abs() < 0.001, "{}", over[0].over);
    let (prj, page) = (&fitted.project, &fitted.project.pages[0]);
    let area = crate::frame::of_page(prj, 0).area();
    for q in page.wires.iter().flat_map(|w| [w.a, w.b]).chain(page.graphics().shapes().iter().flat_map(|s| [s.a, s.b])) {
        assert!(q.x >= area.min.x - 0.01 && q.x <= area.max.x + 0.01 && q.y >= area.min.y - 0.01 && q.y <= area.max.y + 0.01, "{q:?} {area:?}");
    }
    // The symbol is as much smaller as the sheet, and the wire still ends on it.
    let lamp = &page.symbols[0];
    let factor = (page.graphics().shapes()[0].b.x - page.graphics().shapes()[0].a.x) / 380.0;
    assert!(factor < 0.8 && lamp.sym == crate::symlib::scaled_key("user:epr_leuchte", 1.5 * factor), "{factor} {}", lamp.sym);
    assert!(prj.symbol(&lamp.sym).unwrap().pin_world(0, lamp.pos, lamp.rot, lamp.mirror).same(page.wires[0].a));
}

#[test]
fn the_title_block_of_the_file_is_the_form_of_its_pages() {
    let texts: Vec<u8> = "%Projekt\0Blatt %Seite\0%Owner\r\n\r\n\r\n\0%Prev\0%Status\0".chars().map(|c| c as u8).collect();
    let records = [
        record(1, &[(0, 0), (10000, 0)], &[]),
        record(6, &[(0, 0), (5000, 5000)], &[(16, 1), (28, 1)]),
        record(6, &[(5000, 0), (10000, 10000)], &[(16, 2), (28, 2)]),
        record(12, &[(0, 5000), (2000, 10000)], &[]),
        record(6, &[(2000, 0), (5000, 10000)], &[(28, 3)]),
        record(6, &[(2000, 5000), (5000, 10000)], &[(28, 4)]),
        // A rectangle drawn over the lower edge of the block.
        record(6, &[(6000, 8000), (9000, 11000)], &[(28, 5)]),
    ]
    .concat();
    let title = build("FUS", &Rec::new(16).i32(0, 150).0, &[build("GRS", &records, &[]), build("STR", &texts, &[])]);
    let plant = build("ANL", &Rec::new(204).text(0, "Anlage 1").text(116, "ZN-7").id(136, 1).i32(152, 2100).i32(156, 2970).i32(176, 8).0, &[numbered(1, &[]), numbered(2, &[])]);
    let prj = build("PRJ", &Rec::new(152).text(0, "Haus").put(120, &46354.0f64.to_le_bytes()).put(136, &46360.5f64.to_le_bytes()).0, &[title, plant]);
    let file = File::read(&chunk::read(&[b"EP16".to_vec(), prj].concat()).unwrap());
    let got = convert(&file).project;
    assert_eq!((got.info.date.as_str(), got.info.properties["Created"].as_str()), ("2026-12-04", "2026-11-28"));
    assert_eq!(got.pages[0].values["page.drawing_number"], "ZN-7");

    let frame = crate::frame::of_page(&got, 0);
    let form = &got.forms.title_blocks[0];
    assert_eq!((frame.title_block.as_str(), form.items.len(), got.forms.title_blocks.len()), (form.name.as_str(), 7, 1));
    // 15 mm high at the bottom of the block, as wide as the border: the form is drawn
    // 287 / 400 as large.
    let scale = 287.0 / 400.0;
    let top = 32.0 - 15.0 / scale;
    let FormItem::Line { a, b, .. } = &form.items[0] else { panic!() };
    assert!(a.same(p(0.0, top)) && b.same(p(400.0, top)), "{a:?} {b:?}");
    let FormItem::Text { pos, text, size, anchor, max_width, .. } = &form.items[1] else { panic!() };
    assert_eq!((text.as_str(), *anchor), ("{project}", Anchor::Center));
    assert!((size - 7.5 / scale * TITLE_FILL).abs() < 0.001 && (pos.x - 100.0).abs() < 0.001, "{size} {pos:?}");
    // The text fills its rectangle but for the space kept free to its sides: forms
    // measure it as wide as the exports draw it.
    assert!((max_width - (200.0 - 2.0 * TITLE_PAD / scale)).abs() < 0.001, "{max_width}");
    // Forms draw a text about the middle of its line: the middle of its rectangle.
    assert!((pos.y - (top + 3.75 / scale)).abs() < 0.001, "{pos:?}");
    let FormItem::Text { pos, text, anchor, .. } = &form.items[2] else { panic!() };
    assert_eq!((text.as_str(), *anchor), ("Blatt {page.name}", Anchor::Right));
    assert!(pos.x < 400.0 && pos.x > 398.0 && (pos.y - (top + 7.5 / scale)).abs() < 0.001, "{pos:?}");
    assert!(matches!(&form.items[3], FormItem::Image { picture: None, .. }));
    // A text that keeps lines free starts in the first of its four lines.
    let FormItem::Text { pos, text, size, anchor, .. } = &form.items[4] else { panic!() };
    assert_eq!((text.as_str(), *anchor), ("{prop:project.end_customer}", Anchor::Left));
    assert!((pos.y - (top + 15.0 / 8.0 / scale)).abs() < 0.001 && (size - 3.75 / scale * TITLE_FILL).abs() < 0.001, "{pos:?} {size}");
    // The text of a rectangle that reaches over the block stays inside the block.
    let FormItem::Text { pos, size, .. } = &form.items[6] else { panic!() };
    assert!((pos.y - (top + 13.5 / scale)).abs() < 0.001 && (size - 3.0 / scale * TITLE_FILL).abs() < 0.001, "{pos:?} {size}");
    assert!(pos.y + size * 1.25 / 2.0 <= 32.0);
    // The sheet before, by its number.
    let FormItem::Text { text, .. } = &form.items[5] else { panic!() };
    assert_eq!((crate::forms::fill(text, &got, 0), crate::forms::fill(text, &got, 1)), (String::new(), "1".to_string()));
}
