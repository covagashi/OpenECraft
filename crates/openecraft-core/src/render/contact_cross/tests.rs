use super::*;

#[derive(Default)]
struct Rec {
    lines: Vec<(P, P)>,
    texts: Vec<(P, String, Ink)>,
    links: Vec<(P, P, usize)>,
}

impl Draw for Rec {
    fn line(&mut self, a: P, b: P, _: f32, _: Ink, _: bool) {
        self.lines.push((a, b));
    }
    fn poly(&mut self, _: &[P], _: bool, _: f32, _: Ink, _: bool) {}
    fn circle(&mut self, _: P, _: f32, _: f32, _: Ink, _: bool) {}
    fn text(&mut self, pos: P, text: &str, _: f32, _: Anchor, _: VAnchor, ink: Ink) {
        self.texts.push((pos, text.into(), ink));
    }
    fn link(&mut self, min: P, max: P, page: usize) {
        self.links.push((min, max, page));
    }
}

/// Coil -K1 at (200, 100) with main contacts, a normally open, a normally closed and a
/// changeover contact, each in a column of its own.
fn contactor(form: ContactImageForm) -> Project {
    let mut prj = Project::default();
    prj.xref.contact_image_form = form;
    let sym = |id: u64, key: &str, pos: P, pins: &[&str]| SymbolInst { id, sym: key.into(), pos, tag: "-K1".into(), pins: pins.iter().map(|s| s.to_string()).collect(), ..Default::default() };
    prj.pages[0].symbols.push(sym(1, "coil", p(200.0, 100.0), &["A1", "A2"]));
    prj.pages[0].symbols.push(sym(2, "main3", p(40.0, 60.0), &["1", "3", "5", "2", "4", "6"]));
    prj.pages[0].symbols.push(sym(3, "no", p(80.0, 60.0), &["13", "14"]));
    prj.pages[0].symbols.push(sym(4, "nc", p(120.0, 60.0), &["21", "22"]));
    prj.pages[0].symbols.push(sym(5, "co", p(160.0, 60.0), &["31", "32", "34"]));
    prj
}

fn image(prj: &Project) -> ContactImage {
    let an = crate::analysis::Analysis::build(prj);
    let s = &prj.pages[0].symbols[0];
    contact_image(prj, &an.index, 0, &prj.symbol(&s.sym).unwrap(), s).unwrap()
}

fn drawn(prj: &Project) -> Rec {
    let an = crate::analysis::Analysis::build(prj);
    let mut d = Rec::default();
    draw_page(&mut d, prj, &an.index, &an, 0, &Opts::default());
    d
}

/// The texts drawn inside the area of the contact image.
fn in_image<'a>(d: &'a Rec, image: &ContactImage) -> Vec<&'a (P, String, Ink)> {
    let area = image.bounds();
    d.texts.iter().filter(|t| area.contains(t.0)).collect()
}

#[test]
fn a_cross_lists_the_references_below_the_contacts_without_connection_points() {
    let prj = contactor(ContactImageForm::Cross);
    let image = image(&prj);
    assert_eq!(image.form, ContactImageForm::Cross);
    let reference = |pin: &str| image.rows.iter().find(|r| r.left == pin || r.left.starts_with(&format!("{pin} "))).and_then(|r| r.reference.clone()).unwrap().0;
    let (main, no, nc, co) = (reference("1"), reference("13"), reference("21"), reference("31"));
    assert_eq!([&main, &no, &nc, &co].iter().collect::<BTreeSet<_>>().len(), 4, "{main} {no} {nc} {co}");

    let d = drawn(&prj);
    let texts = in_image(&d, &image);
    assert!(texts.iter().all(|t| t.2 == Ink::CrossRef), "only cross references: {texts:?}");
    assert!(!texts.iter().any(|t| ["13", "14", "21", "22", "1 3 5"].contains(&t.1.as_str())), "{texts:?}");
    let at = |r: &str| texts.iter().filter(|t| t.1 == r).map(|t| t.0).collect::<Vec<_>>();
    // Main contacts left, normally open in the middle, normally closed right of the origin.
    let (m, o, c) = (at(&main), at(&no), at(&nc));
    assert_eq!((m.len(), o.len(), c.len()), (1, 1, 1));
    assert!(m[0].x < o[0].x && o[0].x < image.origin.x && c[0].x > image.origin.x, "{m:?} {o:?} {c:?} {:?}", image.origin);
    assert!(o[0].y > image.origin.y);
    // The changeover contact is in both columns, below the first row.
    let co = at(&co);
    assert_eq!(co.len(), 2);
    assert!(co.iter().any(|q| q.x == o[0].x && q.y > o[0].y) && co.iter().any(|q| q.x == c[0].x && q.y > c[0].y), "{co:?}");
    // Every reference leads to its page.
    assert_eq!(d.links.iter().filter(|l| image.bounds().contains((l.0 + l.1) * 0.5)).count(), 5);
}

#[test]
fn the_mirror_stays_the_default() {
    let prj = contactor(ContactImageForm::Mirror);
    assert_eq!(Project::default().xref.contact_image_form, ContactImageForm::Mirror);
    let image = image(&prj);
    let d = drawn(&prj);
    assert!(in_image(&d, &image).iter().any(|t| t.1 == "13"));
}

#[test]
fn a_cross_stays_clear_of_the_conductors_of_its_symbol() {
    let mut prj = contactor(ContactImageForm::Cross);
    let def = prj.symbol("coil").unwrap();
    let coil = &prj.pages[0].symbols[0];
    let (right, below) = (pins_right(&def, coil), coil.bounds(&def).max.y);
    let area = image(&prj).bounds();
    assert!(area.min.x > right && area.min.y > below, "{area:?} {right} {below}");

    // At the bottom of the page: in the column of the symbol, above the frame's area end.
    prj.xref.contact_image_place = ContactImagePlace::PageBottom;
    let bottom = crate::frame::of_page(&prj, 0).area().max.y;
    let low = image(&prj);
    assert_eq!(low.origin.x, coil.bounds(&def).center().x);
    assert!(low.bounds().max.y <= bottom && low.bounds().max.y > bottom - 3.0, "{:?} {bottom}", low.bounds());

    // Placed by hand, the crossing point is where it was put.
    prj.pages[0].symbols[0].contact_image_offset = Some(p(-30.0, 20.0));
    assert_eq!(image(&prj).origin, p(170.0, 120.0));
}

#[test]
fn reserve_contacts_have_no_place_in_the_cross_and_two_columns_suffice_without_main_contacts() {
    let row = |kind, reference: Option<&str>| ContactRow { kind, symbol: None, left: "13".into(), right: "14".into(), reference: reference.map(|r| (r.to_string(), 0, 0)) };
    let rows = [row(ContactKind::No, Some("/1.2")), row(ContactKind::NcOnDelay, Some("/1.3")), row(ContactKind::No, None), row(ContactKind::MainNo, None)];
    let cross = Cross::of(&rows, SMALL_SIZE);
    assert_eq!(cross.columns.iter().map(|c| (c.kind, c.rows.len())).collect::<Vec<_>>(), [(ContactKind::No, 1), (ContactKind::Nc, 1)]);
    let b = cross.bounds(p(0.0, 0.0));
    assert_eq!((b.min.x, b.max.x, b.max.y), (-MIN_COLUMN, MIN_COLUMN, CONTACT_ROW));

    // Long references widen the columns, a larger text spaces the rows.
    let long = [row(ContactKind::Nc, Some("=PLANT+CABINET/12.3"))];
    let wide = Cross::of(&long, SMALL_SIZE * 2.0);
    assert!(wide.width > text_width("=PLANT+CABINET/12.3", SMALL_SIZE * 2.0));
    assert_eq!(wide.pitch, CONTACT_ROW * 2.0);
}

#[test]
fn the_form_is_kept_in_the_project_file_only_when_it_is_not_the_default() {
    let mut prj = Project::default();
    assert!(!serde_json::to_string(&prj.xref).unwrap().contains("contact_image_form"));
    prj.xref.contact_image_form = ContactImageForm::Cross;
    let text = serde_json::to_string(&prj.xref).unwrap();
    assert!(text.contains("\"contact_image_form\":\"cross\""), "{text}");
    assert_eq!(serde_json::from_str::<CrossRefs>(&text).unwrap().contact_image_form, ContactImageForm::Cross);
    assert_eq!(ContactImageForm::from_code("cross"), Some(ContactImageForm::Cross));
    assert_eq!(ContactImageForm::from_code("table"), None);
}
