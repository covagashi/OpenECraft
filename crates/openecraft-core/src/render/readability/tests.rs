use super::*;

fn text(id: u64, pos: P, s: &str) -> TextItem {
    TextItem { id, pos, text: s.into(), size: 3.0, valign: VAnchor::Middle, ..Default::default() }
}

fn wire(id: u64, a: P, b: P) -> Wire {
    Wire { id, a, b, ..Default::default() }
}

fn coil(id: u64, tag: &str, pos: P) -> SymbolInst {
    SymbolInst { id, sym: "coil".into(), tag: tag.into(), pos, ..Default::default() }
}

fn found(prj: &Project) -> Vec<Finding> {
    let an = crate::analysis::Analysis::build(prj);
    findings(&drawn(prj, &an.index, &an.netlist, &an.open, 0))
}

fn clashes(prj: &Project) -> Vec<(Clash, u64, u64)> {
    found(prj).iter().map(|f| (f.clash, f.item.0, f.other.0)).collect()
}

#[test]
fn texts_of_two_items_that_overlap_are_found_once_and_apart_they_are_not() {
    let mut prj = Project::default();
    prj.pages[0].texts = vec![text(1, p(50., 50.), "Feed 24 V"), text(2, p(55., 51.), "Feed 24 V DC")];
    let f = found(&prj);
    assert_eq!(f.len(), 1, "one finding for the pair, not one per text: {f:?}");
    assert_eq!((f[0].clash, f[0].item.0, f[0].other.0), (Clash::Text, 2, 1), "the text drawn later is the one found");
    assert!(f[0].other_text.is_some());
    // Below each other with a line of space they are read.
    prj.pages[0].texts[1].pos = p(55., 55.);
    assert!(clashes(&prj).is_empty());
    // Touching letters are still read: the box ends at the capitals, without descenders.
    prj.pages[0].texts[1].pos = p(50., 53.0);
    assert!(clashes(&prj).is_empty(), "{:?}", found(&prj));
}

#[test]
fn a_text_on_a_wire_is_found_and_one_beside_it_is_not() {
    let mut prj = Project::default();
    prj.pages[0].wires = vec![wire(1, p(20., 60.), p(120., 60.))];
    prj.pages[0].texts = vec![text(2, p(50., 60.), "Spare")];
    assert_eq!(clashes(&prj), [(Clash::Line, 2, 1)]);
    prj.pages[0].texts[0].pos = p(50., 56.);
    assert!(clashes(&prj).is_empty());
    // A vertical text crossing the wire.
    prj.pages[0].texts[0] = TextItem { angle: 90., ..text(2, p(50., 64.), "Spare") };
    assert_eq!(clashes(&prj), [(Clash::Line, 2, 1)]);
    // Turned along the wire, above it.
    prj.pages[0].texts[0] = TextItem { angle: 90., ..text(2, p(60., 30.), "Spare") };
    assert!(clashes(&prj).is_empty());
}

#[test]
fn a_text_on_the_graphics_of_a_symbol_is_found_with_the_symbol() {
    let mut prj = Project::default();
    prj.pages[0].symbols = vec![coil(1, "-K1", p(100., 100.))];
    let def = prj.symbol("coil").unwrap();
    let mid = prj.pages[0].symbols[0].bounds(&def).center();
    prj.pages[0].texts = vec![TextItem { align: Anchor::Center, ..text(2, mid, "ACROSS THE COIL") }];
    assert!(clashes(&prj).contains(&(Clash::Symbol, 2, 1)), "{:?}", clashes(&prj));
    // Beside the coil.
    prj.pages[0].texts[0].pos = mid + p(0., 30.);
    assert!(clashes(&prj).is_empty());
}

#[test]
fn the_texts_of_one_item_never_count_against_it() {
    // A symbol's texts belong to it, its lines too.
    let mut prj = Project::default();
    prj.pages[0].symbols = vec![coil(1, "-K1", p(100., 100.))];
    let an = crate::analysis::Analysis::build(&prj);
    let d = drawn(&prj, &an.index, &an.netlist, &an.open, 0);
    assert!(d.texts.iter().any(|t| (t.owner, t.symbol, t.text.as_str()) == (1, true, "-K1")), "{:?}", d.texts);
    assert!(!d.lines.is_empty() && d.lines.iter().all(|l| (l.owner, l.symbol) == (1, true)));
    // A text on a line and on a text of its own item, then of another one.
    let label = d.texts.iter().find(|t| t.text == "-K1").unwrap().clone();
    let c = label.corners();
    let mut d = Drawn { texts: vec![label.clone(), DrawnText { at: label.at + p(0.5, 0.), ..label.clone() }], lines: vec![DrawnLine { owner: 1, symbol: true, a: c[0], b: c[2] }] };
    assert!(findings(&d).is_empty());
    d.texts[1].owner = 7;
    d.lines[0].owner = 8;
    let f: Vec<(Clash, u64, u64)> = findings(&d).iter().map(|f| (f.clash, f.item.0, f.other.0)).collect();
    assert_eq!(f, [(Clash::Text, 7, 1), (Clash::Symbol, 1, 8), (Clash::Symbol, 7, 8)]);
    // An item that is no symbol is another item than a symbol of the same id (ids of old files).
    d.texts[1].owner = 1;
    d.texts[1].symbol = false;
    d.lines.clear();
    let f: Vec<((u64, bool), (u64, bool))> = findings(&d).iter().map(|f| (f.item, f.other)).collect();
    assert_eq!(f, [((1, false), (1, true))]);
    // A free text in a frame of its own, on lines that nearly touch.
    let mut prj = Project::default();
    prj.pages[0].texts = vec![TextItem { frame: true, ..text(1, p(50., 50.), "First line\nSecond line\nThird line") }];
    assert!(clashes(&prj).is_empty());
}

#[test]
fn the_box_of_a_text_is_as_wide_as_the_pdf_export_draws_it() {
    let mut prj = Project::default();
    prj.pages[0].texts = vec![text(1, p(50., 50.), "WWWW"), text(2, p(50., 60.), "iiii")];
    let an = crate::analysis::Analysis::build(&prj);
    let d = drawn(&prj, &an.index, &an.netlist, &an.open, 0);
    let width = |i: usize| d.texts[i].local.width();
    assert!((width(0) - text::drawn_width("WWWW", 3.0, false)).abs() < 1e-4);
    assert!(width(0) > 3.0 * width(1), "{} {}", width(0), width(1));
    // Anchored in the middle: from the baseline up to the capitals.
    assert!((d.texts[0].local.height() - 3.0 * CAP).abs() < 1e-4);
}

#[test]
fn the_drawing_of_a_page_is_not_read() {
    // Shapes are graphics, which no check reads (plan 3.25): a page on disk loads no drawing for
    // the check, and a text on a drawn line is not found.
    let mut prj = Project::default();
    prj.pages[0].texts = vec![text(2, p(50., 60.), "Spare")];
    prj.pages[0].graphics_mut().shapes_mut().push(Shape { id: 1, kind: ShapeKind::Line, a: p(20., 60.), b: p(120., 60.), ..Default::default() });
    let an = crate::analysis::Analysis::build(&prj);
    let d = drawn(&prj, &an.index, &an.netlist, &an.open, 0);
    assert!(d.lines.iter().all(|l| l.owner != 1), "{:?}", d.lines);
    assert!(clashes(&prj).is_empty());
}
