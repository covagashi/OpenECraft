use super::*;
use crate::sample::demo_project;

/// A DXF file from `code value` pairs (one per line, separated by a blank).
fn dxf(header: &str, blocks: &str, entities: &str) -> String {
    let body = |s: &str| s.trim().lines().flat_map(|l| l.trim().splitn(2, ' ').map(str::to_string).collect::<Vec<_>>()).collect::<Vec<_>>().join("\n");
    let mut out = String::new();
    for (name, content) in [("HEADER", header), ("BLOCKS", blocks), ("ENTITIES", entities)] {
        out.push_str(&format!("0\nSECTION\n2\n{name}\n"));
        if !content.trim().is_empty() {
            out.push_str(&body(content));
            out.push('\n');
        }
        out.push_str("0\nENDSEC\n");
    }
    out.push_str("0\nEOF\n");
    out
}

fn import(text: &str, fit: bool) -> (Project, DxfImport) {
    let mut prj = Project::default();
    let r = import_page(&mut prj, text, "Old drawing", 0, DxfOptions { fit, symbols: None }).unwrap();
    (prj, r)
}

#[test]
fn entities_become_lines_and_texts() {
    let text = dxf(
        "",
        "",
        "0 LINE\n8 0\n10 0\n20 0\n11 100\n21 0
         0 LWPOLYLINE\n90 3\n70 1\n10 0\n20 10\n10 10\n20 10\n10 10\n20 20
         0 CIRCLE\n10 50\n20 50\n40 5
         0 ARC\n10 50\n20 50\n40 10\n50 0\n51 90
         0 POLYLINE\n66 1\n70 0\n0 VERTEX\n10 0\n20 30\n0 VERTEX\n10 20\n20 30\n0 SEQEND
         0 TEXT\n10 0\n20 40\n40 3.5\n1 Motor %%c 20
         0 MTEXT\n10 0\n20 60\n40 2.5\n71 1\n1 {\\fArial;Line 1}\\PLine 2
         0 HATCH\n2 SOLID",
    );
    let (prj, r) = import(&text, false);
    let page = &prj.pages[r.page];
    assert_eq!((page.kind, page.description.as_str()), (PageKind::Schematic, "Old drawing"));
    assert_eq!(r.texts, 2);
    // Line, closed triangle, circle, arc and a polyline of one segment (a line).
    assert_eq!((r.lines, r.shapes), (2, 5));
    let kinds: Vec<ShapeKind> = page.graphics().shapes().iter().map(|s| s.kind).collect();
    assert_eq!(kinds, [ShapeKind::Line, ShapeKind::Polygon, ShapeKind::Circle, ShapeKind::Arc, ShapeKind::Line]);
    assert_eq!(r.skipped, vec!["HATCH".to_string()]);
    let texts: Vec<&str> = page.texts.iter().map(|t| t.text.as_str()).collect();
    assert!(texts.contains(&"Motor Ø 20") && texts.contains(&"Line 1\nLine 2"), "{texts:?}");
    // 1:1, y flipped: the drawing's top (y = 60 + text) is at the top of the area.
    let line = page.graphics().shapes().iter().find(|s| (s.a.x - s.b.x).abs() > 99.0).unwrap();
    assert!((line.b.x - line.a.x).abs() - 100.0 < 0.01);
    let area = crate::frame::PlotFrame::default().area();
    assert!(page.graphics().shapes().iter().all(|s| crate::graphics::shape_bounds(s).min.y >= area.min.y - 0.01));
}

#[test]
fn blocks_are_placed_scaled_and_rotated() {
    let text = dxf(
        "",
        "0 BLOCK\n2 BOX\n10 5\n20 5\n0 LINE\n10 5\n20 5\n11 15\n21 5\n0 ENDBLK",
        "0 INSERT\n2 BOX\n10 100\n20 100\n41 2\n42 2\n50 90
         0 LINE\n10 0\n20 0\n11 1\n21 0",
    );
    let (prj, r) = import(&text, false);
    let page = &prj.pages[r.page];
    assert_eq!(r.lines, 2);
    // The block line (10 long, scaled 2, turned 90°) runs vertically, 20 long.
    let l = page.graphics().shapes().iter().find(|s| (s.a.y - s.b.y).abs() > 1.0).unwrap();
    assert!(((l.a.y - l.b.y).abs() - 20.0).abs() < 0.01 && (l.a.x - l.b.x).abs() < 0.01, "{l:?}");
}

#[test]
fn large_drawings_are_scaled_to_the_page_and_units_are_respected() {
    let text = dxf("", "", "0 LINE\n10 0\n20 0\n11 4000\n21 1000");
    let (prj, r) = import(&text, true);
    assert!(r.scale < 0.1);
    let area = crate::frame::PlotFrame::default().area();
    for s in prj.pages[r.page].graphics().shapes() {
        for q in [s.a, s.b] {
            assert!(area.expand(0.01).contains(q), "{q:?}");
        }
    }
    // Inches: a 1" line is 25.4 mm.
    let text = dxf("9 $INSUNITS\n70 1", "", "0 LINE\n10 0\n20 0\n11 1\n21 0");
    let (prj, r) = import(&text, false);
    let s = &prj.pages[r.page].graphics().shapes()[0];
    assert!(((s.b.x - s.a.x).abs() - 25.4).abs() < 0.01);
}

#[test]
fn source_coordinates_survive_units_fitting_and_page_translation() {
    let text = dxf("9 $INSUNITS\n70 5", "", "0 LINE\n10 -20\n20 30\n11 400\n21 100");
    for fit in [false, true] {
        let (prj, r) = import(&text, fit);
        assert_eq!(r.source_min, p(-200.0, 300.0));
        assert_eq!(r.source_max, p(4000.0, 1000.0));
        let line = &prj.pages[r.page].graphics().shapes()[0];
        let recover = |q: P| p((q.x - r.page_origin.x) / r.scale + r.source_min.x,
                              r.source_max.y - (q.y - r.page_origin.y) / r.scale);
        for (actual, expected) in [(recover(line.a), p(-200.0, 300.0)), (recover(line.b), p(4000.0, 1000.0))] {
            assert!((actual.x - expected.x).abs() < 0.001 && (actual.y - expected.y).abs() < 0.001);
        }
        assert_eq!(r.page_origin, crate::frame::PlotFrame::default().area().min);
    }
}

#[test]
fn exported_pages_come_back() {
    let demo = demo_project();
    let page = demo.pages.iter().position(|p| p.symbols.iter().any(|s| s.tag == "-K1")).unwrap();
    let text = crate::dxf::pages_dxf_with(&demo, &crate::analysis::Analysis::build(&demo), &[page], true);
    let (prj, r) = import(&text, true);
    assert!(r.lines > 50 && r.texts > 5, "{r:?}");
    assert!(prj.pages[r.page].texts.iter().any(|t| t.text.contains("-K1")));
}

#[test]
fn text_codes() {
    assert_eq!(clean_text("%%d90 \\U+00B1x"), "°90 ±x");
    assert_eq!(clean_text("{\\H2.5;\\C1;Red}\\Pnext"), "Red\nnext");
    assert_eq!(clean_text("a\\\\b"), "a\\b");
}

#[test]
fn files_that_are_no_dxf_are_refused() {
    let mut prj = Project::default();
    assert!(import_page(&mut prj, "hello", "x", 0, DxfOptions::default()).is_err());
    assert!(import_page(&mut prj, &dxf("", "", ""), "x", 0, DxfOptions::default()).unwrap_err().contains("nothing"));
    assert_eq!(prj.pages.len(), 1);
}

#[test]
fn texts_turn_with_their_block() {
    let text = dxf(
        "",
        "0 BLOCK\n2 LBL\n10 0\n20 0\n0 TEXT\n10 0\n20 0\n40 2.5\n50 10\n1 HELLO\n0 ENDBLK",
        "0 INSERT\n2 LBL\n10 100\n20 100\n41 2\n42 2\n50 90",
    );
    let (prj, r) = import(&text, false);
    let t = &prj.pages[r.page].texts[0];
    assert!((t.angle - 100.0).abs() < 0.01, "{t:?}");
    assert!((t.size - 5.0).abs() < 0.01, "{t:?}");
}

#[test]
fn blocks_in_a_mirrored_block_turn_the_other_way() {
    // IN: a line along x, turned 90° inside OUT; OUT is inserted mirrored in x.
    let blocks = "0 BLOCK\n2 IN\n10 0\n20 0\n0 LINE\n10 0\n20 0\n11 10\n21 0\n0 ENDBLK
                  0 BLOCK\n2 OUT\n10 0\n20 0\n0 INSERT\n2 IN\n10 0\n20 0\n50 90\n0 ENDBLK";
    let d = parse(&dxf("", blocks, "0 INSERT\n2 OUT\n10 0\n20 0\n41 -1\n42 1")).unwrap();
    let mut geo = Vec::new();
    entities(&d, &d.entities, Tf::ID, 0, "0", &mut geo, &mut BTreeSet::new());
    // Turned up to (0, 10); mirroring in x leaves it there.
    let Geo::Line(a, b, _) = &geo[0].1 else { panic!("{geo:?}") };
    assert!(a.x.abs() < 0.01 && a.y.abs() < 0.01 && b.x.abs() < 0.01 && (b.y - 10.0).abs() < 0.01, "{a:?} {b:?}");
}

const BLOCKS: &str = "0 BLOCK\n2 MOTOR\n10 5\n20 5\n0 CIRCLE\n10 5\n20 5\n40 5\n0 LINE\n10 5\n20 10\n11 5\n21 20\n0 ATTDEF\n10 0\n20 0\n40 2.5\n1 M1\n2 TAG\n0 ENDBLK";
const INSERTS: &str = "0 INSERT\n2 MOTOR\n66 1\n10 100\n20 100\n0 ATTRIB\n10 110\n20 100\n40 2.5\n1 -M1\n2 TAG\n0 ATTRIB\n10 110\n20 105\n40 2.5\n1 Pump drive\n2 DESC\n0 ATTRIB\n10 110\n20 95\n40 2.5\n1 5.5 kW\n2 RATING\n0 ATTRIB\n10 110\n20 90\n40 2.5\n1 red\n2 COLOR\n0 SEQEND
     0 INSERT\n2 MOTOR\n66 1\n10 200\n20 100\n50 90\n0 ATTRIB\n10 210\n20 100\n40 2.5\n1 -M2\n2 name\n0 SEQEND";

fn import_symbols(map: Option<AttMap>) -> (Project, DxfImport) {
    let mut prj = Project::default();
    let r = import_page(&mut prj, &dxf("", BLOCKS, INSERTS), "Old drawing", 0, DxfOptions { fit: false, symbols: map }).unwrap();
    (prj, r)
}

#[test]
fn blocks_become_symbols_and_attributes_tags() {
    let (prj, r) = import_symbols(Some(AttMap::default()));
    assert_eq!(r.symbols, 2);
    // One definition for both references: the block's circle and line.
    let def = prj.symbols.iter().find(|s| s.name == "MOTOR").unwrap();
    assert_eq!(prj.symbols.len(), 1);
    assert_eq!(def.prims.len(), 2);
    assert!(def.prims.iter().any(|q| matches!(q, crate::symbols::Prim::Circle { .. })));
    assert!(def.prims.iter().any(|q| matches!(q, crate::symbols::Prim::Line { .. })));
    let page = &prj.pages[r.page];
    let (m1, m2) = (&page.symbols[0], &page.symbols[1]);
    assert_eq!((m1.sym.as_str(), m1.tag.as_str(), m1.function_text.as_str()), (def.key.as_str(), "-M1", "Pump drive"));
    assert_eq!(prj.devices["-M1"].values["device.technical"], "5.5 kW");
    // Names of attributes are not case sensitive; 90 degrees counter-clockwise are 3 quarter turns clockwise.
    assert_eq!((m2.tag.as_str(), m2.rot), ("-M2", 3));
    // 100 mm to the right on the drawing are 100 mm on the page.
    assert!((m2.pos.x - m1.pos.x - 100.0).abs() < 0.01 && (m2.pos.y - m1.pos.y).abs() < 0.01);
    // The attribute without a mapping stays a text, the block's geometry is no page graphics.
    assert_eq!(page.texts.iter().map(|t| t.text.as_str()).collect::<Vec<_>>(), vec!["red"]);
    assert_eq!(r.lines, 0);
}

#[test]
fn attribute_mapping_can_be_chosen() {
    assert!(AttMap::parse("COLOR=colour").is_err());
    let (prj, r) = import_symbols(Some(AttMap::parse("COLOR=function_text,DESC=device.description,TAG=tag,RATING=part").unwrap()));
    let s = &prj.pages[r.page].symbols[0];
    assert_eq!((s.tag.as_str(), s.function_text.as_str()), ("-M1", "red"));
    assert_eq!(prj.devices["-M1"].values["device.description"], "Pump drive");
    assert_eq!(prj.devices["-M1"].parts[0].number, "5.5 kW");
    assert!(AttMap::parse("TAG").is_err());
}

#[test]
fn without_the_option_blocks_stay_graphics() {
    let (prj, r) = import_symbols(None);
    assert_eq!((r.symbols, prj.symbols.len()), (0, 0));
    assert_eq!((r.lines, r.shapes), (2, 4));
}

#[test]
fn scaled_references_stay_graphics() {
    let text = dxf("", BLOCKS, "0 INSERT\n2 MOTOR\n10 0\n20 0\n41 2\n42 2");
    let mut prj = Project::default();
    let r = import_page(&mut prj, &text, "x", 0, DxfOptions { fit: false, symbols: Some(AttMap::default()) }).unwrap();
    assert_eq!((r.symbols, prj.symbols.len()), (0, 0));
    assert!(r.lines > 0);
}

#[test]
fn import_keeps_existing_device_data_and_parts_once() {
    let ins = |x: i32| format!("0 INSERT\n2 MOTOR\n66 1\n10 {x}\n20 0\n0 ATTRIB\n1 -M1\n2 TAG\n0 ATTRIB\n1 5.5 kW\n2 RATING\n0 ATTRIB\n1 ABC-1\n2 PART\n0 SEQEND");
    let text = dxf("", BLOCKS, &format!("{}\n{}", ins(0), ins(50)));
    let mut prj = Project::default();
    prj.devices.entry("-M1".into()).or_default().values.insert("device.technical".into(), "7.5 kW".into());
    let opts = || DxfOptions { fit: false, symbols: Some(AttMap::default()) };
    import_page(&mut prj, &text, "x", 0, opts()).unwrap();
    import_page(&mut prj, &text, "x", 0, opts()).unwrap();
    let dev = &prj.devices["-M1"];
    assert_eq!(dev.values["device.technical"], "7.5 kW");
    assert_eq!(dev.parts.iter().filter(|r| r.number == "ABC-1").count(), 1);
}

/// Where a point of the drawing lies on the page.
fn on_page(r: &DxfImport, q: P) -> P {
    p(r.page_origin.x + (q.x - r.source_min.x) * r.scale, r.page_origin.y + (r.source_max.y - q.y) * r.scale)
}

fn near(a: P, b: P) -> bool {
    (a.x - b.x).abs() < 0.01 && (a.y - b.y).abs() < 0.01
}

#[test]
fn curves_stay_curves_on_the_layers_of_the_drawing() {
    let tables = "0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nLAYER\n\
        0\nLAYER\n2\nWIRES\n70\n0\n62\n5\n\
        0\nLAYER\n2\nHIDDEN\n70\n0\n62\n-7\n\
        0\nLAYER\n2\nNOPLOT\n70\n4\n62\n1\n290\n0\n\
        0\nENDTAB\n0\nENDSEC\n";
    let text = dxf(
        "",
        "",
        "0 LINE\n8 WIRES\n10 0\n20 0\n11 100\n21 0
         0 CIRCLE\n8 0\n10 50\n20 50\n40 10
         0 ARC\n8 HIDDEN\n10 120\n20 50\n40 15\n50 0\n51 90
         0 LWPOLYLINE\n8 WIRES\n90 3\n70 0\n10 0\n20 100\n42 0.5\n10 40\n20 100\n10 40\n20 140
         0 ELLIPSE\n10 200\n20 100\n11 20\n21 0\n40 0.5\n41 0\n42 6.283185307
         0 SPLINE\n71 3\n72 8\n73 4\n40 0\n40 0\n40 0\n40 0\n40 1\n40 1\n40 1\n40 1\n10 100\n20 100\n10 110\n20 120\n10 130\n20 110\n10 140\n20 130
         0 TEXT\n8 NOPLOT\n10 150\n20 100\n40 3.5\n1 Note",
    )
    .replacen("0\nSECTION\n2\nBLOCKS", &format!("{tables}0\nSECTION\n2\nBLOCKS"), 1);
    let (prj, r) = import(&text, false);
    let page = &prj.pages[r.page];
    let of = |kind: ShapeKind| page.graphics().shapes().iter().filter(|s| s.kind == kind).collect::<Vec<_>>();
    // The line, the straight segment of the polyline, the arc and the bulge, the
    // circle, the ellipse and the spline.
    assert_eq!((of(ShapeKind::Line).len(), of(ShapeKind::Arc).len(), of(ShapeKind::Polyline).len()), (2, 2, 1));
    assert_eq!((r.lines, r.shapes, r.texts), (2, 7, 1));
    let circle = of(ShapeKind::Circle)[0];
    assert!(near(circle.a, on_page(&r, p(50.0, 50.0))) && (circle.a.dist(circle.b) - 10.0).abs() < 0.01, "{circle:?}");
    let arc = of(ShapeKind::Arc).into_iter().find(|s| s.layer == "HIDDEN").unwrap();
    assert!(near(arc.a, on_page(&r, p(120.0, 50.0))) && near(arc.b, on_page(&r, p(135.0, 50.0))) && (arc.sweep - 90.0).abs() < 0.01, "{arc:?}");
    // The bulge 0.5 from (0, 100) to (40, 100): 4 atan 0.5 = 106.26°, radius 25,
    // counter-clockwise below the chord.
    let bulge = of(ShapeKind::Arc).into_iter().find(|s| s.layer == "WIRES").unwrap();
    assert!(near(bulge.b, on_page(&r, p(0.0, 100.0))) && (bulge.a.dist(bulge.b) - 25.0).abs() < 0.01 && (bulge.sweep - 106.26).abs() < 0.01, "{bulge:?}");
    assert!(near(bulge.a, on_page(&r, p(20.0, 115.0))), "{bulge:?}");
    let ellipse = of(ShapeKind::Ellipse)[0];
    assert!(near(ellipse.a, on_page(&r, p(180.0, 110.0))) && near(ellipse.b, on_page(&r, p(220.0, 90.0))) && ellipse.angle == 0.0, "{ellipse:?}");
    // The spline (a Bézier curve) runs through its ends and its middle, not along its
    // control points.
    let spline = &of(ShapeKind::Polyline)[0].pts;
    assert!(spline.len() > 10);
    assert!(near(spline[0], on_page(&r, p(100.0, 100.0))) && near(*spline.last().unwrap(), on_page(&r, p(140.0, 130.0))));
    assert!(near(spline[spline.len() / 2], on_page(&r, p(120.0, 115.0))), "{:?}", spline[spline.len() / 2]);
    // Layers with the state the drawing gives them; layer 0 is the default layer.
    assert_eq!(r.layers, ["HIDDEN", "NOPLOT", "WIRES"]);
    let layer = |name: &str| prj.layers.iter().find(|l| l.name == name).map(|l| (l.visible, l.locked, l.print));
    assert_eq!((layer("WIRES"), layer("HIDDEN"), layer("NOPLOT")), (Some((true, false, true)), Some((false, false, true)), Some((true, true, false))));
    // Their colours: blue (5), 7 (black or white) the default, red (1).
    let color = |name: &str| prj.layers.iter().find(|l| l.name == name).and_then(|l| l.color);
    assert_eq!((color("WIRES"), color("HIDDEN"), color("NOPLOT")), (Some([0, 0, 255]), None, Some([255, 0, 0])));
    assert_eq!(circle.layer, "");
    assert_eq!(page.texts[0].layer, "NOPLOT");
    // A second import uses the layers the project has.
    let mut prj2 = prj.clone();
    import_page(&mut prj2, &text, "Again", 1, DxfOptions { fit: false, symbols: None }).unwrap();
    assert_eq!(prj2.layers.len(), 3);
}

#[test]
fn curves_follow_their_block() {
    let blocks = "0 BLOCK\n2 RING\n10 0\n20 0\n0 ARC\n10 0\n20 0\n40 10\n50 0\n51 90\n0 CIRCLE\n10 0\n20 0\n40 5\n0 ENDBLK";
    let curves = |insert: &str| {
        let d = parse(&dxf("", blocks, insert)).unwrap();
        let mut geo = Vec::new();
        entities(&d, &d.entities, Tf::ID, 0, "0", &mut geo, &mut BTreeSet::new());
        geo.into_iter().map(|g| g.1).collect::<Vec<_>>()
    };
    // Scaled 2 and turned 90°: from (0, 20) to (-20, 0).
    let g = curves("0 INSERT\n2 RING\n10 0\n20 0\n41 2\n42 2\n50 90");
    let (Geo::Arc(c, r, start, sweep, _), Geo::Circle(_, cr, _)) = (&g[0], &g[1]) else { panic!("{g:?}") };
    assert!(near(*c, p(0.0, 0.0)) && (r - 20.0).abs() < 0.01 && (start - 90.0).abs() < 0.01 && (sweep - 90.0).abs() < 0.01 && (cr - 10.0).abs() < 0.01, "{g:?}");
    // Mirrored in x the arc runs from (0, 10) to (-10, 0): it starts where it ended.
    let g = curves("0 INSERT\n2 RING\n10 0\n20 0\n41 -1\n42 1");
    let Geo::Arc(_, _, start, sweep, _) = &g[0] else { panic!("{g:?}") };
    assert!((start - 90.0).abs() < 0.01 && (sweep - 90.0).abs() < 0.01, "{g:?}");
    // Scaled unequally they become polylines along the curve.
    let g = curves("0 INSERT\n2 RING\n10 0\n20 0\n41 2\n42 1");
    let (Geo::Poly(arc, false, _), Geo::Poly(circle, true, _)) = (&g[0], &g[1]) else { panic!("{g:?}") };
    assert!(near(arc[0], p(20.0, 0.0)) && near(*arc.last().unwrap(), p(0.0, 10.0)) && arc.len() > 10);
    assert!(circle.iter().any(|q| near(*q, p(10.0, 0.0))) && circle.iter().any(|q| near(*q, p(0.0, 5.0))));
}

#[test]
fn polylines_with_bulges_and_parts_of_ellipses() {
    // A slot: two straight sides and two half circles (bulge 1), closed.
    let slot = "0 LWPOLYLINE\n90 4\n70 1\n10 0\n20 0\n10 20\n20 0\n42 1\n10 20\n20 10\n10 0\n20 10\n42 1";
    let d = parse(&dxf("", "", slot)).unwrap();
    let mut geo = Vec::new();
    entities(&d, &d.entities, Tf::ID, 0, "0", &mut geo, &mut BTreeSet::new());
    let g: Vec<&Geo> = geo.iter().map(|g| &g.1).collect();
    assert_eq!(g.len(), 4, "{g:?}");
    let Geo::Arc(c, r, start, sweep, _) = g[1] else { panic!("{g:?}") };
    assert!(near(*c, p(20.0, 5.0)) && (r - 5.0).abs() < 0.01 && (start + 90.0).abs() < 0.01 && (sweep - 180.0).abs() < 0.01, "{g:?}");
    assert!(matches!(g[3], Geo::Arc(c, ..) if near(*c, p(0.0, 5.0))), "{g:?}");
    // A quarter of an ellipse stays a polyline along it.
    let quarter = "0 ELLIPSE\n10 0\n20 0\n11 20\n21 0\n40 0.5\n41 0\n42 1.5707963";
    let d = parse(&dxf("", "", quarter)).unwrap();
    let mut geo = Vec::new();
    entities(&d, &d.entities, Tf::ID, 0, "0", &mut geo, &mut BTreeSet::new());
    let Geo::Poly(pts, false, _) = &geo[0].1 else { panic!("{geo:?}") };
    assert!(near(pts[0], p(20.0, 0.0)) && near(*pts.last().unwrap(), p(0.0, 10.0)));
}

#[test]
fn elements_on_layer_0_of_a_block_take_the_layer_of_its_reference() {
    let blocks = "0 BLOCK\n2 INNER\n10 0\n20 0\n0 LINE\n8 0\n10 0\n20 0\n11 1\n21 0\n0 ENDBLK
        0 BLOCK\n2 OUTER\n10 0\n20 0\n0 LINE\n8 0\n10 0\n20 10\n11 1\n21 10\n0 LINE\n8 OWN\n10 0\n20 20\n11 1\n21 20\n0 INSERT\n8 0\n2 INNER\n10 0\n20 30\n0 ENDBLK";
    let d = parse(&dxf("", blocks, "0 INSERT\n8 SYMBOLS\n2 OUTER\n10 0\n20 0\n0 INSERT\n2 OUTER\n10 50\n20 0")).unwrap();
    let mut geo = Vec::new();
    entities(&d, &d.entities, Tf::ID, 0, "0", &mut geo, &mut BTreeSet::new());
    let layers: Vec<&str> = geo.iter().map(|g| g.0.as_str()).collect();
    // On layer 0 the reference's layer, also through a block inside on layer 0; a layer
    // of its own stays; a reference on layer 0 leaves them on 0.
    assert_eq!(layers, ["SYMBOLS", "OWN", "SYMBOLS", "0", "OWN", "0"]);
}

#[test]
fn layers_are_matched_in_any_case() {
    let mut prj = Project::default();
    prj.layers.push(crate::model::graphics::Layer { name: "Wires".into(), visible: true, locked: false, print: true, color: None, ..Default::default() });
    let r = import_page(&mut prj, &dxf("", "", "0 LINE\n8 WIRES\n10 0\n20 0\n11 100\n21 0\n0 LINE\n8 wires\n10 0\n20 10\n11 100\n21 10"), "x", 0, DxfOptions::default()).unwrap();
    assert_eq!((prj.layers.len(), r.layers.clone()), (1, vec!["Wires".to_string()]));
    assert!(prj.pages[r.page].graphics().shapes().iter().all(|s| s.layer == "Wires"));
}

#[test]
fn white_layers_keep_the_default_colour() {
    let color = |pairs: &[(i32, &str)]| layer_color(&pairs.iter().map(|(c, v)| (*c, v.to_string())).collect());
    // White would vanish on the white page, as black or white (7) does.
    assert_eq!((color(&[(62, "7")]), color(&[(62, "255")]), color(&[(62, "250"), (420, "16777215")])), (None, None, None));
    assert_eq!((color(&[(62, "251")]), color(&[(62, "254")])), (Some([80, 80, 80]), Some([190, 190, 190])));
    assert_eq!(color(&[(62, "7"), (420, "16711680")]), Some([255, 0, 0]));
}

#[test]
fn layers_of_an_own_export_come_back() {
    let mut prj = demo_project();
    let page = prj.pages.iter().position(|p| p.symbols.iter().any(|s| s.tag == "-K1")).unwrap();
    prj.layers.push(crate::model::graphics::Layer { name: "My wires".into(), visible: true, locked: false, print: true, color: None, ..Default::default() });
    let id = prj.new_id();
    prj.pages[page].graphics_mut().shapes_mut().push(Shape { id, kind: ShapeKind::Line, a: p(30.0, 30.0), b: p(80.0, 30.0), layer: "My wires".into(), ..Default::default() });
    let before = prj.layers.clone();
    let text = crate::dxf::pages_dxf_with(&prj, &crate::analysis::Analysis::build(&prj), &[page], true);
    for _ in 0..2 {
        let r = import_page(&mut prj, &text, "Again", page, DxfOptions::default()).unwrap();
        // The layers by kind of the export are the default layer, a project layer
        // comes back to itself.
        assert_eq!(prj.layers, before);
        assert_eq!(r.layers, ["My wires"]);
        let shapes = prj.pages[r.page].graphics().shapes();
        assert_eq!(shapes.iter().filter(|s| s.layer == "My wires").count(), 1);
        assert!(shapes.iter().all(|s| s.layer.is_empty() || s.layer == "My wires"));
        assert!(prj.pages[r.page].texts.iter().all(|t| t.layer.is_empty()));
    }
}

#[test]
fn symbols_as_blocks_come_back_like_exploded_ones() {
    let demo = demo_project();
    let an = crate::analysis::Analysis::build(&demo);
    let page = demo.pages.iter().position(|p| p.symbols.iter().any(|s| s.tag == "-K1")).unwrap();
    let (blocks, a) = import(&crate::dxf::pages_dxf_with(&demo, &an, &[page], true), true);
    let (exploded, b) = import(&crate::dxf::pages_dxf_with(&demo, &an, &[page], false), true);
    assert_eq!((a.lines, a.shapes, a.texts), (b.lines, b.shapes, b.texts));
    let texts = |prj: &Project, page: usize| {
        let mut t: Vec<String> = prj.pages[page].texts.iter().map(|t| format!("{} {:.1} {:.1}", t.text, t.pos.x, t.pos.y)).collect();
        t.sort();
        t
    };
    // The hidden attributes (full tag, symbol) are no texts of the page.
    assert_eq!(texts(&blocks, a.page), texts(&exploded, b.page));
}

#[test]
fn invisible_attributes_are_left_out() {
    let text = dxf(
        "",
        "0 BLOCK\n8 0\n2 B\n70 2\n10 0\n20 0\n0 LINE\n8 0\n10 0\n20 0\n11 10\n21 0\n0 ENDBLK",
        "0 INSERT\n8 0\n66 1\n2 B\n10 0\n20 0\n0 ATTRIB\n8 0\n10 0\n20 5\n40 2.5\n1 shown\n2 A\n70 0\n0 ATTRIB\n8 0\n10 0\n20 8\n40 2.5\n1 hidden\n2 H\n70 1\n0 SEQEND\n8 0",
    );
    let (prj, r) = import(&text, false);
    let texts: Vec<&str> = prj.pages[r.page].texts.iter().map(|t| t.text.as_str()).collect();
    assert_eq!(texts, ["shown"]);
    assert_eq!(r.lines, 1);
}

#[test]
fn values_that_are_no_finite_number_become_no_coordinates() {
    let text = dxf(
        "",
        "",
        "0 LINE\n8 0\n10 nan\n20 0\n11 100\n21 inf
         0 LWPOLYLINE\n90 2\n70 0\n10 NaN\n20 10\n42 -inf\n10 10\n20 1e39
         0 SPLINE\n71 1\n10 0\n20 0\n10 10\n20 nan\n40 0\n40 0\n40 nan\n40 1",
    );
    let (prj, _) = import(&text, false);
    let page = format!("{:?}", prj.pages[0]);
    assert!(!page.contains("NaN") && !page.contains("inf"), "{page}");
}
