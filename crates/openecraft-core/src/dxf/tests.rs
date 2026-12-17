use super::*;
use crate::sample::demo_project;

/// (group code, value) pairs of a DXF file.
fn pairs(dxf: &str) -> Vec<(i32, &str)> {
    let lines: Vec<&str> = dxf.lines().collect();
    assert_eq!(lines.len() % 2, 0, "odd number of lines");
    lines.chunks(2).map(|c| (c[0].trim().parse().expect("group code"), c[1])).collect()
}

#[test]
fn page_as_dxf() {
    let prj = demo_project();
    let dxf = pages_dxf_with(&prj, &Analysis::build(&prj), &[1], true);
    let p = pairs(&dxf);
    assert_eq!(p.last(), Some(&(0, "EOF")));
    let count = |kind: &str| p.iter().filter(|x| **x == (0, kind)).count();
    assert_eq!(count("SECTION"), 4);
    assert_eq!(count("ENDSEC"), 4);
    assert!(count("LINE") > 50);
    assert!(count("TEXT") > 20);
    assert!(count("CIRCLE") > 0);
    assert_eq!(count("POLYLINE") + count("INSERT"), count("SEQEND"));
    // Every entity is on one of our layers (blocks are on layer 0).
    let layers: Vec<&str> = p.windows(2).filter(|w| w[0].0 == 0 && !["BLOCK", "ENDBLK"].contains(&w[0].1) && w[1].0 == 8).map(|w| w[1].1).collect();
    assert!(layers.iter().all(|l| LAYERS.iter().any(|(n, _)| n == l)), "{layers:?}");
    assert!(layers.contains(&"OEC_WIRES") && layers.contains(&"OEC_XREF"));
    // Every text in the text style of the table.
    assert!(p.windows(2).any(|w| w[0] == (0, "STYLE") && w[1] == (2, TEXT_STYLE)));
    assert_eq!(count("TEXT") + count("ATTRIB") + count("ATTDEF"), p.iter().filter(|x| **x == (7, TEXT_STYLE)).count());
    // Device tags are texts; y is flipped (page top = PAGE_H).
    assert!(p.contains(&(1, "-Q1")));
    let frame_top = p.windows(2).any(|w| w[0] == (20, "287.000") || w[1] == (20, "287.000"));
    assert!(frame_top);
}

#[test]
fn pages_side_by_side_and_unicode() {
    let prj = demo_project();
    let dxf = pages_dxf_with(&prj, &Analysis::build(&prj), &[1, 2], true);
    let max_x = pairs(&dxf).iter().filter(|(c, _)| *c == 10).filter_map(|(_, v)| v.parse::<f32>().ok()).fold(0.0, f32::max);
    assert!(max_x > 420.0 + 20.0, "{max_x}");
    assert_eq!(dxf_text("1.5 mm²"), "1.5 mm\\U+00B2");
}

#[test]
fn characters_beyond_the_basic_plane() {
    assert_eq!(dxf_text("Ω \u{1F600}"), "\\U+03A9 ?");
}

#[test]
fn a_symbol_alone_as_a_drawing() {
    let def = crate::symbols::builtin("no").unwrap();
    let symbol = crate::model::SymbolInst { sym: "no".into(), pos: crate::geom::p(10.0, 10.0), ..Default::default() };
    let dxf = drawing_dxf(30.0, |d| crate::render::draw_symbol(d, def, &symbol, Ink::Line));
    assert!(dxf.starts_with("0\nSECTION\n2\nHEADER\n") && dxf.ends_with("0\nENDSEC\n0\nEOF\n"));
    let p = pairs(&dxf);
    assert!(p.contains(&(0, "LINE")) && p.contains(&(8, "OEC_LINES")));
    assert!(!p.iter().any(|(c, v)| *c == 2 && v.starts_with("USER_")));
}

/// A block reference: block name and attributes (tag, value, flags).
type Reference<'a> = (&'a str, Vec<(&'a str, &'a str, &'a str)>);

/// The block references of a DXF drawing.
fn inserts<'a>(p: &[(i32, &'a str)]) -> Vec<Reference<'a>> {
    let mut out = Vec::new();
    let mut k = 0;
    while k < p.len() {
        if p[k] == (0, "INSERT") {
            let name = p[k + 1..].iter().find(|(c, _)| *c == 2).unwrap().1;
            let mut attribs = Vec::new();
            k += 1;
            while p[k] != (0, "SEQEND") {
                if p[k] == (0, "ATTRIB") {
                    let end = p[k + 1..].iter().position(|(c, _)| *c == 0).unwrap() + k + 1;
                    let get = |code: i32| p[k..end].iter().find(|(c, _)| *c == code).map_or("", |x| x.1);
                    attribs.push((get(2), get(1), get(70)));
                }
                k += 1;
            }
            out.push((name, attribs));
        }
        k += 1;
    }
    out
}

/// The block definitions of a DXF drawing: name and the tags of their attribute definitions.
fn block_defs<'a>(p: &[(i32, &'a str)]) -> Vec<(&'a str, Vec<&'a str>)> {
    let mut out = Vec::new();
    for (k, x) in p.iter().enumerate() {
        if *x == (0, "BLOCK") {
            let name = p[k + 1..].iter().find(|(c, _)| *c == 2).unwrap().1;
            let end = p[k..].iter().position(|x| *x == (0, "ENDBLK")).unwrap() + k;
            let tags = (k..end).filter(|&i| p[i] == (0, "ATTDEF")).map(|i| p[i + 1..end].iter().find(|(c, _)| *c == 2).unwrap().1).collect();
            out.push((name, tags));
        }
    }
    out
}

#[test]
fn symbols_as_blocks_with_attributes() {
    let prj = demo_project();
    let page = prj.pages.iter().position(|p| p.symbols.iter().any(|s| s.tag == "-K1")).unwrap();
    let dxf = pages_dxf_with(&prj, &crate::analysis::Analysis::build(&prj), &[page], true);
    let p = pairs(&dxf);
    let refs = inserts(&p);
    let defs = block_defs(&p);
    // A block reference per symbol, with its full device tag and symbol hidden.
    let symbols: Vec<_> = prj.pages[page].symbols.iter().filter(|s| prj.symbol(&s.sym).is_some()).collect();
    assert_eq!(refs.len(), symbols.len());
    let mut tags: Vec<&str> = refs.iter().map(|(_, a)| a.iter().find(|x| x.0 == TAG_ATTRIBUTE).unwrap().1).collect();
    let mut expected: Vec<&str> = symbols.iter().map(|s| s.tag.as_str()).collect();
    tags.sort();
    expected.sort();
    assert_eq!(tags, expected);
    assert!(refs.iter().all(|(_, a)| a.iter().any(|x| x.0 == SYMBOL_ATTRIBUTE && x.2 == "1")));
    // The tag, the function text and the connection points are visible attributes.
    let k1 = refs.iter().find(|(_, a)| a.contains(&(TAG_ATTRIBUTE, "-K1", "1"))).unwrap();
    assert!(k1.1.iter().any(|x| x.0 == "TAG" && x.1.ends_with("K1") && x.2 == "0"), "{k1:?}");
    assert!(refs.iter().any(|(_, a)| a.iter().any(|x| x.0 == "PIN_1" && !x.1.is_empty())));
    assert!(refs.iter().any(|(_, a)| a.iter().any(|x| x.0 == "FUNCTION_TEXT")));
    // Every block is defined once, before it is used, with the attributes its references carry.
    assert!(p.iter().position(|x| *x == (2, "BLOCKS")) < p.iter().position(|x| *x == (2, "ENTITIES")));
    assert!(defs.len() < refs.len(), "equal symbols share a block");
    for (name, attribs) in &refs {
        assert!(name.starts_with("OEC_") && name.len() <= 31, "{name}");
        let tags = &defs.iter().find(|d| d.0 == *name).unwrap().1;
        assert_eq!(&attribs.iter().map(|x| x.0).collect::<Vec<_>>(), tags);
    }
    let mut names: Vec<&str> = defs.iter().map(|d| d.0).collect();
    names.dedup();
    assert_eq!(names.len(), defs.len());
}

#[test]
fn equal_symbols_share_a_block() {
    use crate::model::*;
    let mut prj = Project::default();
    for (id, x, rot, tag) in [(90, 40.0, 0, "-S1"), (91, 140.0, 0, "-S2"), (92, 240.0, 1, "-S3")] {
        prj.pages[0].symbols.push(SymbolInst { id, sym: "no".into(), pos: crate::geom::p(x, 100.0), rot, tag: tag.into(), ..Default::default() });
    }
    let dxf = pages_dxf_with(&prj, &crate::analysis::Analysis::build(&prj), &[0], true);
    let p = pairs(&dxf);
    let refs = inserts(&p);
    assert_eq!(refs.len(), 3);
    // The tags differ, the graphics not: one block; turned, another one.
    assert_eq!(refs[0].0, refs[1].0);
    assert_ne!(refs[0].0, refs[2].0);
    assert_eq!(block_defs(&p).len(), 2);
    assert_eq!(refs.iter().map(|(_, a)| a.iter().find(|x| x.0 == "TAG").unwrap().1).collect::<Vec<_>>(), ["-S1", "-S2", "-S3"]);
    // The names follow from the content: the same in every export.
    assert_eq!(dxf, pages_dxf_with(&prj, &crate::analysis::Analysis::build(&prj), &[0], true));
    // Inserted at the symbol: the block holds the graphics relative to it.
    let at = p.iter().position(|x| *x == (0, "INSERT")).unwrap();
    assert!(p[at..at + 8].contains(&(10, "40.000")) && p[at..at + 8].contains(&(20, "197.000")), "{:?}", &p[at..at + 8]);
}

#[test]
fn exploded_symbols_keep_their_texts() {
    let prj = demo_project();
    let an = Analysis::build(&prj);
    let page = prj.pages.iter().position(|p| p.symbols.iter().any(|s| s.tag == "-K1")).unwrap();
    let exploded = pages_dxf_with(&prj, &an, &[page], false);
    let blocks = pages_dxf_with(&prj, &an, &[page], true);
    let (e, b) = (pairs(&exploded), pairs(&blocks));
    assert!(!e.contains(&(0, "INSERT")) && !e.contains(&(2, "BLOCKS")) && !e.contains(&(0, "ATTRIB")));
    // The texts of the exploded drawing are the texts and the visible attributes of the
    // other, the texts of a block once per reference.
    let texts = |p: &[(i32, &str)], from: usize, to: usize| -> Vec<String> {
        (from..to).filter(|&k| p[k] == (0, "TEXT") || p[k] == (0, "ATTRIB")).filter_map(|k| {
            let end = p[k + 1..].iter().position(|(c, _)| *c == 0).unwrap() + k + 1;
            (!p[k..end].contains(&(70, "1"))).then(|| p[k..end].iter().find(|(c, _)| *c == 1).unwrap().1.to_string())
        }).collect()
    };
    let start = b.iter().position(|x| *x == (2, "ENTITIES")).unwrap();
    let mut shown = texts(&b, start, b.len());
    for (name, _) in inserts(&b) {
        let def = b.iter().enumerate().position(|(i, x)| *x == (2, name) && b[..i].iter().rev().find(|(c, _)| *c == 0) == Some(&(0, "BLOCK"))).unwrap();
        let end = b[def..].iter().position(|x| *x == (0, "ENDBLK")).unwrap() + def;
        shown.extend(texts(&b, def, end));
    }
    let mut exploded_texts = texts(&e, 0, e.len());
    exploded_texts.sort();
    shown.sort();
    assert_eq!(exploded_texts, shown);
}

/// #577 review: colliding DXF names were numbered in the order of the layer list, so a
/// move swapped them, and a returned DXF put the items on the other layer.
#[test]
fn moving_a_layer_keeps_the_dxf_names_of_layers_that_collide() {
    let mut prj = Project::default();
    for name in ["Notes_1", "Notes 1"] {
        prj.layers.push(crate::graphics::Layer::new(name));
    }
    let before = exported_layers(&prj);
    assert_eq!((before["user_notes_1"].as_str(), before["user_notes_1_2"].as_str()), ("Notes 1", "Notes_1"), "byte order");
    crate::graphics::move_layer(&mut prj, "Notes 1", Some("Notes_1")).unwrap();
    assert_eq!(exported_layers(&prj), before);
}

/// A page of the demo with the plan of a 10 m wall (layer WALLS) as reference drawing.
fn page_on_plan() -> (crate::model::Project, usize, u64) {
    let mut prj = demo_project();
    let page = 1;
    let plan = ["0", "SECTION", "2", "ENTITIES", "0", "LINE", "8", "WALLS", "10", "0", "20", "0", "11", "10000", "21", "0", "0", "ENDSEC", "0", "EOF", ""].join("\n");
    let (id, _) = crate::ref_drawing::add(&mut prj, crate::ref_drawing::Owner::Page(page), "plan.dxf", &plan).unwrap();
    (prj, page, id)
}

#[test]
fn a_page_in_the_coordinates_of_its_reference_drawing() {
    let (mut prj, page, id) = page_on_plan();
    let r = prj.pages[page].graphics().ref_drawings()[0].clone();
    let line = crate::model::Shape { id: prj.new_id(), kind: crate::model::ShapeKind::Line, a: r.place(P { x: 2000.0, y: 1000.0 }), b: r.place(P { x: 4000.0, y: 1000.0 }), ..Default::default() };
    prj.pages[page].graphics_mut().shapes_mut().push(line);
    let an = Analysis::build(&prj);
    let dxf = page_dxf_in_reference(&prj, &an, page, id, false, true).unwrap();
    let p = pairs(&dxf);
    // Its ends (as a LINE or the vertices of a POLYLINE).
    let at = |x: f32, y: f32| p.windows(2).any(|w| [10, 11].contains(&w[0].0) && w[1].0 == w[0].0 + 10 && w[0].1.parse::<f32>().is_ok_and(|v| (v - x).abs() < 1.0) && w[1].1.parse::<f32>().is_ok_and(|v| (v - y).abs() < 1.0));
    assert!(at(2000.0, 1000.0) && at(4000.0, 1000.0), "the line lies where it lies in the plan");
    let layers: Vec<&str> = p.windows(2).filter(|w| w[0].0 == 0 && w[1].0 == 8).map(|w| w[1].1).collect();
    assert!(!layers.contains(&"OEC_FRAME"), "no plot frame");
    assert!(!layers.iter().any(|l| l.contains("WALLS")), "without the reference drawing");
    let with = pairs_owned(&page_dxf_in_reference(&prj, &an, page, id, true, true).unwrap());
    assert!(with.iter().any(|(c, v)| *c == 8 && v == "USER_PLAN_WALLS"), "the reference drawing on a layer of its own");
    assert!(with.iter().any(|(c, v)| *c == 11 && v.parse::<f32>().is_ok_and(|x| (x - 10000.0).abs() < 0.5)), "in its own coordinates");
    assert!(page_dxf_in_reference(&prj, &an, 0, id, false, true).is_err(), "not a reference drawing of that page");
}

fn pairs_owned(dxf: &str) -> Vec<(i32, String)> {
    pairs(dxf).into_iter().map(|(c, v)| (c, v.to_string())).collect()
}

#[test]
fn a_filled_sector_is_a_fan_of_solids() {
    let mut prj = crate::model::Project::default();
    let id = prj.new_id();
    let sector = crate::model::Shape { id, kind: crate::model::ShapeKind::Arc, a: P { x: 100.0, y: 100.0 }, b: P { x: 140.0, y: 100.0 }, sweep: 90.0, pie: true, fill: true, ..Default::default() };
    prj.pages[0].graphics_mut().shapes_mut().push(sector);
    let count = |prj: &crate::model::Project| {
        let dxf = pages_dxf_with(prj, &Analysis::build(prj), &[0], false);
        pairs(&dxf).iter().filter(|x| **x == (0, "SOLID")).count()
    };
    let filled = count(&prj);
    prj.pages[0].graphics_mut().shapes_mut()[0].fill = false;
    // One triangle from the centre per piece of the arc (90° in 5° steps).
    assert_eq!(filled - count(&prj), 18);
}

#[test]
fn a_spline_is_a_polyline_along_its_curve_in_dxf() {
    let mut prj = crate::model::Project::default();
    let id = prj.new_id();
    let pts = vec![P { x: 20.0, y: 20.0 }, P { x: 40.0, y: 30.0 }, P { x: 60.0, y: 20.0 }];
    prj.pages[0].graphics_mut().shapes_mut().push(crate::model::Shape { id, kind: crate::model::ShapeKind::Polyline, pts, spline: true, ..Default::default() });
    let vertices = |prj: &crate::model::Project| {
        let dxf = pages_dxf_with(prj, &Analysis::build(prj), &[0], false);
        pairs(&dxf).iter().filter(|x| **x == (0, "VERTEX")).count()
    };
    let curve = vertices(&prj);
    prj.pages[0].graphics_mut().shapes_mut()[0].spline = false;
    let corners = vertices(&prj);
    // R12 has no SPLINE: the curve is the line through many points along it.
    assert!(curve >= corners + 2 * 8 - 1, "{curve} {corners}");
}
