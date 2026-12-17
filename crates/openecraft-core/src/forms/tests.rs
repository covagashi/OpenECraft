use super::*;
use crate::model::ReportKind;
use crate::sample::demo_project;

#[test]
fn placeholders_name_the_document_kind() {
    let mut prj = demo_project();
    prj.structures.define_code("document", "EFS", "Circuit diagrams", None);
    let pg = &mut prj.pages[1];
    pg.function = "F1".into();
    pg.designation.insert("document".into(), "EFS".into());
    let name = pg.name.clone();
    assert_eq!(fill("{page.document} – {page.document.description}", &prj, 1), "EFS – Circuit diagrams");
    assert_eq!(fill("{page.designation} {page} {page.structure}", &prj, 1), format!("=F1&EFS =F1&EFS/{name} =F1"));
    assert_eq!(fill("{page.document}{page.document.description}", &prj, 0), "");
    assert_eq!(fill("{page.document.other}", &prj, 1), "{page.document.other}");
    assert!(PLACEHOLDERS.iter().any(|(p, _)| *p == "{page.document}"));
}

#[test]
fn placeholders_are_filled() {
    let mut prj = demo_project();
    prj.info.properties.insert("Customer".into(), "ACME".into());
    let n = prj.pages.len();
    assert_eq!(fill("{project} – {sheet}/{sheets}", &prj, 1), format!("Demo conveyor – 2/{n}"));
    assert_eq!(fill("Customer: {prop:Customer}", &prj, 0), "Customer: ACME");
    assert_eq!(fill("{prop:Missing}", &prj, 0), "");
    // Unknown placeholders and escaped braces stay readable.
    assert_eq!(fill("{nothing} {{x}} {", &prj, 0), "{nothing} {x} {");
    assert_eq!(fill("{page.type}", &prj, 0), "Cover");
    assert_eq!(fill("ä {company} ö", &prj, 0), "ä OpenECraft ö");
}

#[test]
fn every_offered_placeholder_is_known() {
    let prj = demo_project();
    for (ph, _) in PLACEHOLDERS {
        let name = ph.trim_start_matches('{').trim_end_matches('}');
        if name.starts_with('{') || name.trim().is_empty() {
            continue;
        }
        let name = if name.starts_with("prop:") { "prop:Name" } else { name };
        assert!(placeholder(&prj, 0, name).is_some(), "{ph}");
    }
}

#[test]
fn title_block_choice() {
    let mut prj = demo_project();
    assert_eq!(title_block(&prj, 1).name, STANDARD);
    let mut own = find(&prj, COMPACT).into_owned();
    own.name = "Company".into();
    prj.forms.title_blocks.push(own);
    prj.forms.default_title_block = "Company".into();
    assert_eq!(title_block(&prj, 1).name, "Company");
    prj.pages[1].title_block = NONE.into();
    assert_eq!(title_block(&prj, 1).name, NONE);
    assert!(title_block(&prj, 1).items.is_empty());
    // Unknown names fall back to the standard title block.
    prj.pages[1].title_block = "Deleted".into();
    assert_eq!(title_block(&prj, 1).name, STANDARD);
    assert_eq!(names(&prj), vec!["Company", STANDARD, COMPACT, NONE]);
}

#[test]
fn title_blocks_are_drawn_with_page_values() {
    let mut prj = demo_project();
    let svg = crate::svg::page_svg_with(&prj, &crate::analysis::Analysis::build(&prj), 1);
    assert!(svg.contains("Demo conveyor"));
    assert!(svg.contains(&format!("2 / {}", prj.pages.len())));
    // A custom title block with a project property.
    prj.info.properties.insert("Order".into(), "4711-XY".into());
    let item = FormItem::text(p(10.0, 10.0), "Order {prop:Order}", 3.0, Anchor::Left);
    prj.forms.title_blocks.push(Form { name: "Mine".into(), items: vec![item] });
    prj.pages[1].title_block = "Mine".into();
    let svg = crate::svg::page_svg_with(&prj, &crate::analysis::Analysis::build(&prj), 1);
    assert!(svg.contains("Order 4711-XY"));
    assert!(!svg.contains("Demo conveyor"), "standard title block is not drawn");
}

#[test]
fn long_values_shrink_to_their_width() {
    struct Sizes(Vec<f32>);
    impl Draw for Sizes {
        fn line(&mut self, _: P, _: P, _: f32, _: Ink, _: bool) {}
        fn poly(&mut self, _: &[P], _: bool, _: f32, _: Ink, _: bool) {}
        fn circle(&mut self, _: P, _: f32, _: f32, _: Ink, _: bool) {}
        fn text(&mut self, _: P, _: &str, size: f32, _: Anchor, _: VAnchor, _: Ink) {
            self.0.push(size);
        }
    }
    let mut prj = demo_project();
    prj.info.name = "A very long project name".into();
    let item = FormItem::Text { pos: p(0.0, 0.0), text: "{project}".into(), size: 4.0, anchor: Anchor::Left, label: false, max_width: 20.0, width_factor: 1.0, bold: false, italic: false, angle: 0.0, color: None, show: Show::default() };
    let mut d = Sizes(Vec::new());
    draw(&mut d, &Form { name: "x".into(), items: vec![item] }, &prj, 0);
    assert!(d.0[0] < 4.0);
    assert!(text_width(&prj.info.name, d.0[0], false) <= 20.01);
}

#[test]
fn report_columns_follow_the_form() {
    let headers = three();
    assert_eq!(report_columns(None, &headers), vec![0, 1, 2]);
    let f = ReportForm { columns: vec!["Part".into(), "Unknown".into(), "Tag".into()], ..Default::default() };
    assert_eq!(report_columns(Some(&f), &headers), vec![2, 0]);
    let f = ReportForm { columns: vec!["Unknown".into()], ..Default::default() };
    assert_eq!(report_columns(Some(&f), &headers), vec![0, 1, 2]);
}

#[test]
fn merging_title_blocks_replaces_by_name() {
    let mut prj = Project::default();
    let before = prj.forms.title_blocks.len();
    let mut own = builtin().remove(0);
    own.name = "Company".into();
    let mut lib = FormLibrary { title_blocks: vec![own.clone()], ..Default::default() };
    assert_eq!(merge(&mut prj, FormLibrary::from_json(&serde_json::to_string(&lib).unwrap()).unwrap()), Merged { title_blocks: 1, ..Default::default() });
    own.items.clear();
    lib.title_blocks = vec![own];
    merge(&mut prj, lib);
    assert_eq!(prj.forms.title_blocks.len(), before + 1);
    assert!(prj.forms.title_blocks.iter().find(|f| f.name == "Company").unwrap().items.is_empty());
    assert!(FormLibrary::from_json("42").is_err());
}

#[test]
fn merging_report_schemes_replaces_by_report_and_name() {
    let mut prj = Project::default();
    let scheme = |kind: ReportKind, title: &str| ReportScheme { name: "Workshop".into(), kind: kind.into(), form: ReportForm { title: title.into(), ..Default::default() } };
    let lib = FormLibrary { schemes: vec![scheme(ReportKind::DeviceList, "a"), scheme(ReportKind::TerminalDiagram, "b")], ..Default::default() };
    let json = serde_json::to_string(&lib).unwrap();
    assert_eq!(merge(&mut prj, FormLibrary::from_json(&json).unwrap()), Merged { schemes: 2, ..Default::default() });
    merge(&mut prj, FormLibrary { schemes: vec![scheme(ReportKind::DeviceList, "c")], ..Default::default() });
    assert_eq!(prj.forms.schemes.len(), 2);
    assert_eq!(report_form(&prj, ReportKind::DeviceList, "Workshop").unwrap().title, "c");
    // Old title block files without schemes still load.
    assert!(FormLibrary::from_json(r#"{"title_blocks":[]}"#).unwrap().schemes.is_empty());
}

#[test]
fn property_database_values_fill_placeholders() {
    use crate::properties::{set, Object};
    let mut prj = demo_project();
    set(&mut prj, &Object::Project, "project.customer", "ACME").unwrap();
    set(&mut prj, &Object::Project, "project.mains_voltage", "400").unwrap();
    let page = Object::Page(prj.pages[1].id);
    set(&mut prj, &page, "page.drawing_number", "D-17").unwrap();
    assert_eq!(fill("{prop:project.customer} {prop:project.mains_voltage}", &prj, 1), "ACME 400 V");
    assert_eq!(fill("{prop:page.drawing_number}", &prj, 1), "D-17");
    assert_eq!(fill("{prop:page.drawing_number}", &prj, 0), "");
    assert_eq!(fill("{prop:project.pages}", &prj, 0), prj.pages.len().to_string());
    // Short names of the registry find them too; a free property of the same name wins.
    assert_eq!(fill("{prop:customer} {prop:drawing_number}", &prj, 1), "ACME D-17");
    prj.info.properties.insert("customer".into(), "free".into());
    assert_eq!(fill("{prop:customer}", &prj, 1), "free");
}

#[test]
fn row_placeholders_take_the_cells_by_key_or_title() {
    let keys = vec!["Tag".to_string(), "Part".to_string()];
    let headers = vec!["Kennz.".to_string(), "Artikel".to_string()];
    let row = vec!["-K1".to_string(), "{odd}".to_string()];
    assert_eq!(fill_row("{Tag}: {Artikel}", &keys, &headers, &row), "-K1: {{odd}}");
    assert_eq!(fill_row("{project} {Missing} {{x}}", &keys, &headers, &row), "{project} {Missing} {{x}}");
    assert_eq!(fill_row("open {", &keys, &headers, &row), "open {");
}

#[test]
fn the_starting_layout_has_a_placeholder_per_column() {
    let layout = starting_layout(&["Tag", "Part"], &["Kennz."], &[1.0, 3.0], 200.0);
    let texts: Vec<&str> = layout.row.iter().filter_map(|i| match i { FormItem::Text { text, .. } => Some(text.as_str()), _ => None }).collect();
    assert_eq!(texts, ["{Tag}", "{Part}"]);
    let labels: Vec<&str> = layout.header.iter().filter_map(|i| match i { FormItem::Text { text, label: true, .. } => Some(text.as_str()), _ => None }).collect();
    assert_eq!(labels, ["Kennz.", "Part"], "titles in the current language, keys where none is given");
    assert_eq!(layout.step, p(0.0, 6.0));
    let json = serde_json::to_string(&ReportForm { layout: Some(layout.clone()), ..Default::default() }).unwrap();
    assert_eq!(serde_json::from_str::<ReportForm>(&json).unwrap().layout, Some(layout));
    assert!(!serde_json::to_string(&ReportForm::default()).unwrap().contains("layout"));
}

/// A PNG header of `w` × `h` pixels (enough for the pixel size and the exports).
fn png(w: u32, h: u32) -> Vec<u8> {
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    png.extend_from_slice(&w.to_be_bytes());
    png.extend_from_slice(&h.to_be_bytes());
    png
}

/// Records the images and styled texts drawn.
#[derive(Default)]
struct Record {
    images: Vec<crate::model::ImageItem>,
    styled: Vec<(String, crate::text::TextStyle)>,
}

impl Draw for Record {
    fn line(&mut self, _: P, _: P, _: f32, _: Ink, _: bool) {}
    fn poly(&mut self, _: &[P], _: bool, _: f32, _: Ink, _: bool) {}
    fn circle(&mut self, _: P, _: f32, _: f32, _: Ink, _: bool) {}
    fn text(&mut self, _: P, _: &str, _: f32, _: Anchor, _: VAnchor, _: Ink) {}
    fn styled_text(&mut self, _: P, text: &str, style: &crate::text::TextStyle, _: Ink) {
        self.styled.push((text.to_string(), *style));
    }
    fn image(&mut self, img: &crate::model::ImageItem) {
        self.images.push(img.clone());
    }
}

#[test]
fn images_keep_their_aspect_ratio_and_fall_back_to_the_project_logo() {
    let mut prj = demo_project();
    let company = picture("company.png", &png(200, 100)).unwrap();
    assert_eq!(company.px, [200, 100]);
    assert!(picture("logo.gif", b"GIF89a").is_none());
    let items = vec![
        FormItem::image(p(0.0, 0.0), p(40.0, 40.0), Some(company.clone())),
        FormItem::image(p(50.0, 0.0), p(70.0, 10.0), None),
    ];
    let form = Form { name: "Logos".into(), items };
    let mut d = Record::default();
    draw_at(&mut d, &form, &prj, 1, p(100.0, 100.0), 1.0);
    // Without a project logo the second image shows nothing.
    assert_eq!(d.images.len(), 1);
    assert_eq!((d.images[0].a, d.images[0].b), (p(100.0, 110.0), p(140.0, 130.0)), "fitted and centred");
    assert_eq!(d.images[0].id, picture_id(&company));
    assert!(picture_id(&company) >= 1 << 63, "apart from the ids of page images");

    let customer = picture("customer.png", &png(100, 100)).unwrap();
    prj.info.logo = Some(customer.clone());
    let mut d = Record::default();
    draw_at(&mut d, &form, &prj, 1, p(0.0, 0.0), 1.0);
    assert_eq!(d.images.len(), 2);
    assert_eq!((d.images[1].a, d.images[1].b, d.images[1].file.name.as_str()), (p(55.0, 0.0), p(65.0, 10.0), "customer.png"));
    assert_ne!(d.images[0].id, d.images[1].id);
}

#[test]
fn title_block_logos_are_exported_and_loaded_as_textures() {
    let mut prj = demo_project();
    let company = picture("company.png", &png(300, 100)).unwrap();
    let logo = picture("customer.png", &png(80, 80)).unwrap();
    let mut form = find(&prj, STANDARD).into_owned();
    form.name = "With logos".into();
    form.items.push(FormItem::image(p(2.0, 2.0), p(78.0, 14.0), Some(company.clone())));
    form.items.push(FormItem::image(p(2.0, 16.0), p(20.0, 28.0), None));
    form.items.push(FormItem::image(p(22.0, 16.0), p(40.0, 28.0), None));
    prj.forms.title_blocks.push(form);
    prj.forms.default_title_block = "With logos".into();
    assert_eq!(page_pictures(&prj, 1), vec![company.clone()]);
    prj.info.logo = Some(logo.clone());
    // The project logo once, although two elements show it.
    assert_eq!(page_pictures(&prj, 1), vec![company.clone(), logo.clone()]);
    let svg = crate::svg::page_svg_with(&prj, &crate::analysis::Analysis::build(&prj), 1);
    assert_eq!(svg.matches("data:image/png;base64,").count(), 3);
    assert!(svg.contains(&*company.file.data));
    // The cover page shows the project logo too.
    assert_eq!(prj.pages[0].kind, PageKind::Cover);
    let logos = |page| crate::svg::page_svg_with(&prj, &crate::analysis::Analysis::build(&prj), page).matches(&*logo.file.data).count();
    assert_eq!(logos(0), logos(1) + 1);

    // Saved and loaded with the project.
    let back: Project = serde_json::from_str(&serde_json::to_string(&prj).unwrap()).unwrap();
    assert_eq!(back.forms.title_blocks, prj.forms.title_blocks);
    assert_eq!(back.info.logo, Some(logo));
}

#[test]
fn texts_are_drawn_bold_italic_and_rotated() {
    let prj = demo_project();
    let plain = FormItem::text(p(0.0, 0.0), "{project}", 3.0, Anchor::Left);
    let styled = FormItem::Text { pos: p(10.0, 20.0), text: "A\nB".into(), size: 3.0, anchor: Anchor::Left, label: false, max_width: 0.0, width_factor: 1.0, bold: true, italic: true, angle: 90.0, color: None, show: Show::default() };
    let mut d = Record::default();
    draw_at(&mut d, &Form { name: "x".into(), items: vec![plain.clone(), styled.clone()] }, &prj, 0, p(0.0, 0.0), 2.0);
    // The plain text is not styled; both lines of the styled one are, scaled with the form.
    assert_eq!(d.styled.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>(), vec!["A", "B"]);
    let s = &d.styled[0].1;
    assert_eq!((s.bold, s.italic, s.angle, s.size), (true, true, 90.0, 6.0));
    // Old files without the new fields load; plain texts do not write them.
    let json = serde_json::to_string(&plain).unwrap();
    assert!(!json.contains("bold") && !json.contains("angle"), "{json}");
    let old = r#"{"type":"Text","pos":{"x":1.0,"y":2.0},"text":"T","size":2.0,"anchor":"Left"}"#;
    assert!(matches!(serde_json::from_str::<FormItem>(old).unwrap(), FormItem::Text { bold: false, angle: 0.0, .. }));
    let back: FormItem = serde_json::from_str(&serde_json::to_string(&styled).unwrap()).unwrap();
    assert_eq!(back, styled);
}

#[test]
fn neighbour_pages_and_revision_tables() {
    use crate::revision::{Revision, State};
    let mut prj = demo_project();
    let full = |i: usize| crate::structure::page_full_name(&prj.pages[i]);
    assert_eq!(fill("{page.previous}|{page.next}", &prj, 0), format!("|{}", full(1)));
    assert_eq!(fill("{page.previous}", &prj, 1), full(0));
    let last = prj.pages.len() - 1;
    assert_eq!(fill("{page.next}", &prj, last), "");

    let rev = |name: &str, state| Revision { name: name.into(), date: format!("2026-0{}", name.len()), author: format!("by {name}"), description: format!("about {name}"), state, ..Default::default() };
    prj.revisions = vec![rev("A", State::Released), rev("BB", State::Released), rev("C", State::Draft)];
    assert_eq!(fill("{rev.1.name} {rev.1.date} {rev.1.author} {rev.1.description}", &prj, 0), "BB 2026-02 by BB about BB");
    assert_eq!(fill("{rev.2.name}|{rev.3.name}", &prj, 0), "A|", "drafts are left out; missing revisions are empty");
    assert_eq!(fill("{rev.1.name}", &prj, 0), fill("{rev.name}", &prj, 0));
    assert_eq!(fill("{rev.0.name} {rev.x.name} {rev.1.colour}", &prj, 0), "{rev.0.name} {rev.x.name} {rev.1.colour}");
}

#[test]
fn image_elements_are_picked_and_moved() {
    let mut it = FormItem::image(p(10.0, 10.0), p(30.0, 20.0), None);
    assert_eq!(it.distance(p(20.0, 15.0)), 0.0);
    assert_eq!(it.distance(p(33.0, 24.0)), 5.0);
    it.translate(p(1.0, 2.0));
    assert!(matches!(it, FormItem::Image { a, b, .. } if a == p(11.0, 12.0) && b == p(31.0, 22.0)));
    assert_eq!(items_bounds(&[it]), Some((p(11.0, 12.0), p(31.0, 22.0))));
}

/// Records lines (dashed or not) and filled rectangles with their inks.
#[derive(Default)]
struct Strokes {
    lines: Vec<(Ink, bool)>,
    fills: Vec<(P, P, Ink)>,
    texts: Vec<(String, Ink)>,
}

impl Draw for Strokes {
    fn line(&mut self, _: P, _: P, _: f32, ink: Ink, dashed: bool) {
        self.lines.push((ink, dashed));
    }
    fn poly(&mut self, pts: &[P], _: bool, _: f32, ink: Ink, fill: bool) {
        if fill {
            self.fills.push((pts[0], pts[2], ink));
        } else {
            self.lines.push((ink, false));
        }
    }
    fn circle(&mut self, _: P, _: f32, _: f32, _: Ink, _: bool) {}
    fn text(&mut self, _: P, text: &str, _: f32, _: Anchor, _: VAnchor, ink: Ink) {
        self.texts.push((text.into(), ink));
    }
    fn styled_text(&mut self, _: P, text: &str, _: &crate::text::TextStyle, ink: Ink) {
        self.texts.push((text.into(), ink));
    }
}

#[test]
fn elements_are_shown_by_their_conditions() {
    use crate::revision::{Revision, State};
    let mut prj = demo_project();
    prj.revisions = vec![Revision { name: "A".into(), state: State::Released, ..Default::default() }];
    let mut row2 = FormItem::text(p(0.0, 0.0), "Row 2: {rev.2.name}", 2.0, Anchor::Left);
    row2.show_mut().filled = "{rev.2.name}".into();
    let mut cover_only = FormItem::text(p(0.0, 5.0), "Cover", 2.0, Anchor::Left);
    cover_only.show_mut().page_types = vec!["cover".into()];
    let always = FormItem::text(p(0.0, 10.0), "Always", 2.0, Anchor::Left);
    let form = Form { name: "x".into(), items: vec![row2, cover_only, always] };
    let texts = |prj: &Project, page: usize| {
        let mut d = Strokes::default();
        draw_at(&mut d, &form, prj, page, p(0.0, 0.0), 1.0);
        d.texts.into_iter().map(|t| t.0).collect::<Vec<_>>()
    };
    assert_eq!(prj.pages[0].kind, PageKind::Cover);
    assert_eq!(texts(&prj, 0), vec!["Cover", "Always"]);
    assert_eq!(texts(&prj, 1), vec!["Always"]);
    prj.revisions.push(Revision { name: "B".into(), state: State::Released, ..Default::default() });
    assert_eq!(texts(&prj, 1), vec!["Row 2: A", "Always"]);
    // The editor (no page type) draws everything.
    let mut d = Strokes::default();
    draw_items(&mut d, &form.items, p(0.0, 0.0), 1.0, &Context { logo: None, page_type: None, value: &|t| t.to_string() });
    assert_eq!(d.texts.len(), 3);
    // Saved with the element; elements without a condition do not write it.
    let json = serde_json::to_string(&form).unwrap();
    assert_eq!(json.matches("\"show\"").count(), 2, "{json}");
    assert_eq!(serde_json::from_str::<Form>(&json).unwrap(), form);
}

#[test]
fn elements_have_own_colours_and_dashes() {
    let prj = demo_project();
    let red = Some([200, 0, 0]);
    let items = vec![
        FormItem::Line { a: p(0.0, 0.0), b: p(10.0, 0.0), width: 0.5, color: red, dashed: true, show: Show::default() },
        FormItem::Rect { a: p(0.0, 0.0), b: p(10.0, 5.0), width: 0.25, fill: true, color: red, dashed: true, show: Show::default() },
        FormItem::line(p(0.0, 0.0), p(10.0, 0.0), 0.5),
    ];
    let mut text = FormItem::text(p(0.0, 0.0), "T", 2.0, Anchor::Left);
    if let FormItem::Text { color, .. } = &mut text {
        *color = red;
    }
    let items: Vec<FormItem> = items.into_iter().chain([text]).collect();
    let mut d = Strokes::default();
    draw_at(&mut d, &Form { name: "x".into(), items }, &prj, 1, p(0.0, 0.0), 1.0);
    // The dashed line, the four dashed sides of the rectangle and the plain line.
    assert_eq!(d.lines.iter().filter(|l| **l == (Ink::Color([200, 0, 0]), true)).count(), 5);
    assert_eq!(d.lines.last(), Some(&(Ink::Frame, false)));
    assert_eq!(d.fills, vec![(p(0.0, 0.0), p(10.0, 5.0), Ink::Color([200, 0, 0]))]);
    assert_eq!(d.texts, vec![("T".to_string(), Ink::Color([200, 0, 0]))]);
}

#[test]
fn qr_codes_are_drawn_from_the_filled_text() {
    let prj = demo_project();
    let mut d = Strokes::default();
    let items = vec![FormItem::qr(p(10.0, 10.0), 21.0, "{project}"), FormItem::qr(p(50.0, 10.0), 21.0, "{prop:Missing}")];
    draw_at(&mut d, &Form { name: "x".into(), items: items.clone() }, &prj, 1, p(0.0, 0.0), 1.0);
    let qr = crate::qr::Qr::encode(&prj.info.name).unwrap();
    // One rectangle per run of dark modules, all inside the code's square; nothing
    // for an empty text.
    let runs: usize = (0..qr.size).map(|y| (0..qr.size).filter(|&x| qr.dark(x, y) && (x == 0 || !qr.dark(x - 1, y))).count()).sum();
    assert_eq!(d.fills.len(), runs);
    let m = 21.0 / qr.size as f32;
    assert!(d.fills.iter().all(|(a, b, ink)| *ink == Ink::Text && a.x >= 10.0 && b.x <= 31.01 && a.y >= 10.0 && b.y <= 31.01));
    assert!(d.fills.iter().any(|(a, b, _)| *a == p(10.0, 10.0) && (b.y - 10.0 - m).abs() < 1e-4), "finder pattern in the corner");
    assert_eq!(items[0].kind_name(), "QR code");
    assert_eq!(items_bounds(&items[..1]), Some((p(10.0, 10.0), p(31.0, 31.0))));
    assert_eq!(items[0].distance(p(20.0, 20.0)), 0.0);
}

#[test]
fn title_blocks_by_page_type_and_plot_frame() {
    let mut prj = demo_project();
    let page = 1;
    assert_eq!(prj.pages[page].kind, PageKind::Schematic);
    prj.forms.default_title_block = COMPACT.into();
    assert_eq!(title_block_name(&prj, page), COMPACT);
    let mut frame = crate::frame::of_page(&prj, page);
    frame.name = "Mine".into();
    frame.title_block = NONE.into();
    crate::frame::set(&mut prj, frame).unwrap();
    prj.pages[page].frame = "Mine".into();
    assert_eq!(title_block_name(&prj, page), NONE, "the frame's before the project default");
    prj.forms.page_type_title_blocks.insert("schematic".into(), STANDARD.into());
    assert_eq!(title_block_name(&prj, page), STANDARD, "the page type's before the frame's");
    prj.pages[page].title_block = COMPACT.into();
    assert_eq!(title_block_name(&prj, page), COMPACT, "the page's own first");
    assert_eq!(page_type(prj.pages[0].kind), "cover");
    assert!(PAGE_TYPES.iter().all(|(k, _)| PAGE_TYPES.iter().filter(|(x, _)| x == k).count() == 1));
}

#[test]
fn renaming_and_deleting_a_title_block_follow_every_place_that_chooses_it() {
    let mut prj = demo_project();
    prj.forms.title_blocks.push(Form { name: " Mine ".into(), items: Vec::new() });
    let mut frame = crate::frame::of_page(&prj, 1);
    frame.name = "Frame".into();
    frame.title_block = " Mine ".into();
    crate::frame::set(&mut prj, frame).unwrap();
    prj.page_templates.push(crate::page_templates::PageTemplate { name: "T".into(), title_block: " Mine ".into(), ..Default::default() });
    prj.forms.page_type_title_blocks.insert("schematic".into(), " Mine ".into());
    prj.forms.default_title_block = " Mine ".into();
    prj.pages[1].title_block = " Mine ".into();
    // A frame and a page template a standard holds.
    let lib = prj.standards.libraries.entry("iec".into()).or_default();
    lib.plot_frame.push(crate::model::frame::PlotFrame { name: "Iec".into(), title_block: " Mine ".into(), ..Default::default() });
    lib.page_template.push(crate::page_templates::PageTemplate { name: "Iec".into(), title_block: " Mine ".into(), ..Default::default() });
    // A page parked in a model option that is switched off.
    let mut parked = prj.pages[2].clone();
    parked.title_block = " Mine ".into();
    let item = crate::model::options::Item::Page(Box::new(parked));
    prj.model_options.options.push(crate::model::options::ModelOption { parked: vec![crate::model::options::Parked { page: 0, index: 0, item, order: Vec::new() }], ..Default::default() });
    let before = prj.clone();
    assert_eq!(rename_title_block(&mut prj, " Mine ", "  "), Err(tr("A title block needs a name").into()));
    assert_eq!(rename_title_block(&mut prj, " Mine ", COMPACT), Err(tr_fmt!("{} exists already", COMPACT)));
    assert_eq!(rename_title_block(&mut prj, "Other", "New"), Err(tr_fmt!("No title block of the project named {}", "Other")));
    assert_eq!(prj, before);
    // A name stored untrimmed by an older version is found as it is; the new one is trimmed.
    assert_eq!(rename_title_block(&mut prj, " Mine ", " Ours "), Ok(()));
    assert_eq!(prj.forms.title_blocks.last().unwrap().name, "Ours");
    let chosen = |prj: &Project| {
        let crate::model::options::Item::Page(parked) = &prj.model_options.options.last().unwrap().parked[0].item else { panic!("a parked page") };
        let lib = &prj.standards.libraries["iec"];
        [&prj.pages[1].title_block, &parked.title_block, &prj.page_templates.last().unwrap().title_block, &prj.forms.frames.last().unwrap().title_block, &prj.forms.default_title_block, &lib.plot_frame[0].title_block, &lib.page_template[0].title_block].map(String::clone)
    };
    assert_eq!(chosen(&prj), ["Ours"; 7].map(String::from));
    assert_eq!(prj.forms.page_type_title_blocks["schematic"], "Ours");
    assert!(!delete_title_block(&mut prj, " Mine "));
    assert!(delete_title_block(&mut prj, "Ours"));
    assert!(prj.forms.title_blocks.iter().all(|f| f.name != "Ours"));
    assert_eq!(chosen(&prj), [""; 7].map(String::from));
    assert!(!prj.forms.page_type_title_blocks.contains_key("schematic"), "the page type takes the default");
}

#[test]
fn approvals_and_the_state_of_the_workflow_are_placeholders() {
    use crate::revision::{self, Revision, State};
    let mut prj = demo_project();
    assert_eq!(fill("{rev.status}", &prj, 0), "draft");
    prj.workflow.approvers = vec!["Ann".into(), "Bob".into()];
    prj.revisions.push(Revision { name: "A".into(), state: State::Draft, ..Default::default() });
    revision::submit(&mut prj, 0).unwrap();
    assert_eq!(fill("{rev.status}", &prj, 0), "in review");
    revision::decide(&mut prj, 0, "Ann", "2026-11-01", true, "").unwrap();
    revision::decide(&mut prj, 0, "Bob", "2026-11-03", true, "").unwrap();
    assert_eq!(fill("{rev.status}", &prj, 0), "approved");
    revision::release(&mut prj, 0, false).unwrap();
    assert_eq!(fill("{rev.status}|{rev.approved_by}|{rev.approved_date}", &prj, 0), "released|Ann, Bob|2026-11-03");
    assert_eq!(fill("{rev.1.approved_by}|{rev.2.approved_by}", &prj, 0), "Ann, Bob|");
}

#[test]
fn the_stamp_follows_the_revision_workflow() {
    use crate::revision::{self, Revision, State};
    let mut prj = demo_project();
    assert!(prj.forms.stamp.is_off());
    assert_eq!(stamp_text(&prj), None);
    let s = &mut prj.forms.stamp;
    (s.draft, s.review, s.approved, s.released) = ("DRAFT {rev.status}".into(), "FOR APPROVAL".into(), "APPROVED".into(), String::new());
    assert_eq!(stamp_text(&prj), Some("DRAFT {rev.status}"), "nothing released yet");
    let mut d = Strokes::default();
    draw_stamp(&mut d, &prj, 1);
    assert_eq!(d.texts, vec![("DRAFT draft".to_string(), Ink::Color(prj.forms.stamp.color))]);
    prj.workflow.approvers = vec!["Ann".into()];
    prj.revisions.push(Revision { name: "A".into(), state: State::Draft, ..Default::default() });
    revision::submit(&mut prj, 0).unwrap();
    assert_eq!(stamp_text(&prj), Some("FOR APPROVAL"));
    revision::decide(&mut prj, 0, "Ann", "2026-11-01", false, "no").unwrap();
    assert_eq!(stamp_text(&prj), Some("FOR APPROVAL"), "rejected");
    revision::decide(&mut prj, 0, "Ann", "2026-11-02", true, "").unwrap();
    assert_eq!(stamp_text(&prj), Some("APPROVED"));
    revision::release(&mut prj, 0, false).unwrap();
    assert_eq!(stamp_text(&prj), None, "released without a text");
    prj.forms.stamp.released = "AS BUILT".into();
    // On every page, also in the exports; saved with the project.
    assert!(crate::svg::page_svg_with(&prj, &crate::analysis::Analysis::build(&prj), 3).contains("AS BUILT"));
    let back: Project = serde_json::from_str(&serde_json::to_string(&prj).unwrap()).unwrap();
    assert_eq!(back.forms.stamp, prj.forms.stamp);
}

#[test]
fn form_libraries_carry_report_definitions() {
    let def = |name: &str, title: &str| ReportDef { name: name.into(), title: title.into(), ..Default::default() };
    let mut prj = Project::default();
    prj.forms.title_blocks.clear();
    prj.forms.report_defs = vec![def("a", "New"), def("b", "New")];
    let lib = FormLibrary::of(&prj);
    assert!(!lib.is_empty());
    let mut other = Project::default();
    other.forms.report_defs = vec![def("own", "Own"), def("a", "Old")];
    let n = merge(&mut other, FormLibrary::from_json(&serde_json::to_string(&lib).unwrap()).unwrap());
    assert_eq!(n.report_defs, 2);
    assert_eq!(other.forms.report_defs, [def("own", "Own"), def("a", "New"), def("b", "New")]);
}

#[test]
fn form_libraries_carry_plot_frames() {
    let mut prj = demo_project();
    let mut frame = crate::frame::find(&prj, crate::frame::DEFAULT);
    frame.name = "Company A3".into();
    crate::frame::set(&mut prj, frame).unwrap();
    let lib = FormLibrary::of(&prj);
    assert!(!lib.is_empty() && FormLibrary::default().is_empty());
    let text = serde_json::to_string(&lib).unwrap();
    let mut other = demo_project();
    let n = merge(&mut other, FormLibrary::from_json(&text).unwrap());
    assert_eq!((n.frames, n.shadowed.len()), (1, 0));
    assert!(other.forms.frames.iter().any(|f| f.name == "Company A3"));
    // A frame a standard of the project shadows is left out and named; the title blocks,
    // schemes and other frames are taken all the same.
    let mut shadowed = demo_project();
    let mut iec = crate::frame::find(&prj, crate::frame::DEFAULT);
    iec.name = "Company A3".into();
    shadowed.standards.libraries.entry("iec".into()).or_default().plot_frame.push(iec);
    shadowed.standards.order = vec!["iec".into()];
    let mut lib = FormLibrary::from_json(&text).unwrap();
    let mut other_frame = lib.frames[0].clone();
    other_frame.name = "Company A2".into();
    lib.frames.push(other_frame);
    lib.title_blocks.push(Form { name: "Mine".into(), items: Vec::new() });
    let blocks = lib.title_blocks.len();
    let n = merge(&mut shadowed, lib);
    assert_eq!((n.title_blocks, n.frames, n.shadowed), (blocks, 1, vec!["Company A3".to_string()]));
    assert!(shadowed.forms.title_blocks.iter().any(|f| f.name == "Mine"));
    assert!(shadowed.forms.frames.iter().any(|f| f.name == "Company A2") && shadowed.forms.frames.iter().all(|f| f.name != "Company A3"));
    // Files without frames still load.
    assert!(FormLibrary::from_json(r#"{"title_blocks": []}"#).unwrap().frames.is_empty());
}

#[test]
fn the_cover_logo_goes_where_the_project_puts_it() {
    let mut prj = demo_project();
    assert_eq!(prj.pages[0].kind, PageKind::Cover);
    prj.info.logo = Some(picture("customer.png", &png(80, 80)).unwrap());
    let frame = crate::frame::of_page(&prj, 0);
    let area = frame.area();
    let images = |prj: &Project| {
        let mut d = Record::default();
        crate::render::draw_page(&mut d, prj, &crate::index::Index::build(prj), &crate::analysis::Analysis::build(prj), 0, &Default::default());
        d.images.into_iter().filter(|i| i.file.name == "customer.png").map(|i| (i.a, i.b)).collect::<Vec<_>>()
    };
    // Above the project name: centred, as high as the area allows.
    let auto = crate::render::cover_logo_place(&prj, &frame);
    assert!((auto.x + auto.width / 2.0 - area.width() / 2.0).abs() < 0.01);
    let (a, b) = images(&prj)[0];
    assert!(((a.x + b.x) / 2.0 - area.center().x).abs() < 0.01 && (b.y - a.y - auto.height).abs() < 0.01);
    // Its own place: the square logo fitted into 50 x 20 mm at (10, 30).
    prj.info.cover_logo = Some(crate::model::CoverLogo { x: 10.0, y: 30.0, width: 50.0, height: 20.0 });
    assert_eq!(images(&prj), vec![(area.min + p(25.0, 30.0), area.min + p(45.0, 50.0))]);
    let back: Project = serde_json::from_str(&serde_json::to_string(&prj).unwrap()).unwrap();
    assert_eq!(back.info.cover_logo, prj.info.cover_logo);
}

#[test]
fn the_project_description_keeps_its_lines() {
    let mut prj = demo_project();
    prj.info.description = "Plant room\nMain switchboard\n-Q1".into();
    prj.pages[0].description = "Feeders\nPumps".into();
    // Like the page description and the property of the project.
    assert_eq!(fill("{project.description}", &prj, 0), "Plant room\nMain switchboard\n-Q1");
    assert_eq!(fill("{page.description}", &prj, 0), "Feeders\nPumps");
    assert_eq!(fill("{project.description}", &prj, 0), fill("{prop:project.description}", &prj, 0));
    // A cell sized for one line keeps the joined form.
    assert_eq!(fill("{project.description.line}", &prj, 0), "Plant room Main switchboard -Q1");
    assert!(PLACEHOLDERS.iter().any(|(p, _)| *p == "{project.description.line}"));
    // A title block draws its lines below each other.
    let mut d = Record::default();
    let mut item = FormItem::text(p(10.0, 5.0), "{project.description}", 2.0, Anchor::Left);
    if let FormItem::Text { bold, .. } = &mut item {
        *bold = true;
    }
    draw_at(&mut d, &Form { name: "x".into(), items: vec![item] }, &prj, 0, p(0.0, 0.0), 1.0);
    assert_eq!(d.styled.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>(), ["Plant room", "Main switchboard", "-Q1"]);
}

#[test]
fn narrow_lettering_and_widths_of_the_drawn_font() {
    let prj = demo_project();
    let text = |s: &str, max_width: f32, width_factor: f32| {
        let mut t = FormItem::text(p(0.0, 0.0), s, 1.5, Anchor::Left);
        if let FormItem::Text { max_width: m, width_factor: f, .. } = &mut t {
            (*m, *f) = (max_width, width_factor);
        }
        t
    };
    // Capitals are measured as wide as the exports draw them (Helvetica): 15.7 mm,
    // not 13 letters × 0.62 × 1.5 = 12.1 mm, so a limit of 13.5 mm shrinks the text.
    assert!((text_width("DRAWING SCALE", 1.5, false) - 15.73).abs() < 0.01, "{}", text_width("DRAWING SCALE", 1.5, false));
    let mut d = Record::default();
    draw_at(&mut d, &Form { name: "x".into(), items: vec![text("DRAWING SCALE", 13.5, 1.0)] }, &prj, 0, p(0.0, 0.0), 1.0);
    assert!(d.styled.is_empty());
    struct Sizes(Vec<f32>);
    impl Draw for Sizes {
        fn line(&mut self, _: P, _: P, _: f32, _: Ink, _: bool) {}
        fn poly(&mut self, _: &[P], _: bool, _: f32, _: Ink, _: bool) {}
        fn circle(&mut self, _: P, _: f32, _: f32, _: Ink, _: bool) {}
        fn text(&mut self, _: P, _: &str, size: f32, _: Anchor, _: VAnchor, _: Ink) {
            self.0.push(size);
        }
    }
    let mut sizes = Sizes(Vec::new());
    draw_at(&mut sizes, &Form { name: "x".into(), items: vec![text("DRAWING SCALE", 13.5, 1.0)] }, &prj, 0, p(0.0, 0.0), 1.0);
    assert!(sizes.0[0] < 1.5 && text_width("DRAWING SCALE", sizes.0[0], false) <= 13.51, "{:?}", sizes.0);
    // Bold texts are measured in Helvetica-Bold: 16.0 mm, so a limit of 15.8 mm that
    // the regular letters fit shrinks them.
    assert!((text_width("DRAWING SCALE", 1.5, true) - 16.04).abs() < 0.01, "{}", text_width("DRAWING SCALE", 1.5, true));
    let mut bold = text("DRAWING SCALE", 15.8, 1.0);
    if let FormItem::Text { bold: b, .. } = &mut bold {
        *b = true;
    }
    let mut drawn = Record::default();
    draw_at(&mut drawn, &Form { name: "x".into(), items: vec![text("DRAWING SCALE", 15.8, 1.0), bold.clone()] }, &prj, 0, p(0.0, 0.0), 1.0);
    let s = &drawn.styled[0].1;
    assert!(s.bold && s.size < 1.5 && text_width("DRAWING SCALE", s.size, true) <= 15.81, "{s:?}");
    assert!(items_bounds(&[bold]).unwrap().1.x > 15.9);
    // Narrow lettering is drawn with its width factor and fits without shrinking.
    let narrow = text("DRAWING SCALE", 13.5, 0.8);
    draw_at(&mut d, &Form { name: "x".into(), items: vec![narrow.clone()] }, &prj, 0, p(0.0, 0.0), 2.0);
    let s = &d.styled[0].1;
    assert_eq!((s.width, s.size), (0.8, 3.0));
    // Saved only when it is not 1; old files load with 1.
    assert!(serde_json::to_string(&narrow).unwrap().contains("\"width_factor\":0.8"));
    assert!(!serde_json::to_string(&text("A", 0.0, 1.0)).unwrap().contains("width_factor"));
    let old = r#"{"type":"Text","pos":{"x":1.0,"y":2.0},"text":"T","size":2.0,"anchor":"Left"}"#;
    assert!(matches!(serde_json::from_str::<FormItem>(old).unwrap(), FormItem::Text { width_factor: 1.0, .. }));
    // A factor a text cannot have is drawn as 1.
    let mut d = Record::default();
    draw_at(&mut d, &Form { name: "x".into(), items: vec![text("A", 0.0, 0.0)] }, &prj, 0, p(0.0, 0.0), 1.0);
    assert!(d.styled.is_empty());
}

fn three() -> Table {
    Table::new(["Tag", "Name", "Part"])
}

#[test]
fn moving_a_report_column_keeps_the_hidden_ones_hidden() {
    let mut f = ReportForm { columns: vec!["Tag".into(), "Part".into()], ..Default::default() };
    move_report_column(&mut f, &three(), "Part", Some("Tag")).unwrap();
    assert_eq!(f.columns, vec!["Part", "Tag"]);
    assert_eq!(report_columns(Some(&f), &three()), vec![2, 0]);
    // A hidden column is no shown one to move or to move before.
    assert!(move_report_column(&mut f, &three(), "Name", None).is_err());
    assert!(move_report_column(&mut f, &three(), "Tag", Some("Name")).is_err());
}

#[test]
fn moving_when_all_columns_are_shown_stores_an_explicit_order() {
    let mut f = ReportForm::default();
    move_report_column(&mut f, &three(), "Part", Some("Tag")).unwrap();
    assert_eq!(f.columns, vec!["Part", "Tag", "Name"]);
}

#[test]
fn moving_back_to_header_order_clears_the_columns() {
    let mut f = ReportForm { columns: vec!["Name".into(), "Tag".into(), "Part".into()], ..Default::default() };
    move_report_column(&mut f, &three(), "Name", Some("Part")).unwrap();
    assert!(f.columns.is_empty());
    // A part of the columns in header order stays a list: it hides the others.
    let mut f = ReportForm { columns: vec!["Part".into(), "Tag".into()], ..Default::default() };
    move_report_column(&mut f, &three(), "Part", None).unwrap();
    assert_eq!(f.columns, vec!["Tag", "Part"]);
}

#[test]
fn a_moved_report_column_survives_save_and_reload() {
    let mut prj = Project::default();
    let mut form = ReportForm::default();
    move_report_column(&mut form, &three(), "Name", Some("Tag")).unwrap();
    prj.forms.schemes.push(ReportScheme { name: "Workshop".into(), kind: ReportKind::DeviceList.into(), form });
    let back = Project::from_json(&prj.to_json()).unwrap();
    assert_eq!(report_columns(Some(&back.forms.schemes[0].form), &three()), vec![1, 0, 2]);
}

#[test]
fn move_before_an_unknown_column_is_refused() {
    let mut f = ReportForm::default();
    let e = move_report_column(&mut f, &three(), "Tag", Some("Colour")).unwrap_err();
    assert!(e.contains("Colour"), "{e}");
    assert!(move_report_column(&mut f, &three(), "Colour", None).is_err());
    assert!(f.columns.is_empty());
}

#[test]
fn renaming_and_deleting_a_scheme_follow_its_blocks_and_report_pages_parked_ones_too() {
    use crate::model::options::{Item, ModelOption, Parked};
    use crate::model::report_blocks::{ReportBlock, ReportPart};
    let kind = ReportId::from(ReportKind::DeviceList);
    let mut prj = demo_project();
    for name in ["S1", "S2"] {
        prj.forms.schemes.push(ReportScheme { name: name.into(), kind, form: ReportForm::default() });
    }
    prj.report_blocks.push(ReportBlock { name: "B".into(), kind, scheme: "S1".into(), ..Default::default() });
    let mut page = prj.pages[2].clone();
    (page.kind, page.report) = (PageKind::Report(kind), Some(ReportPart { scheme: "S1".into(), ..Default::default() }));
    prj.pages.push(page.clone());
    prj.model_options.options.push(ModelOption { parked: vec![Parked { page: 0, index: 0, item: Item::Page(Box::new(page)), order: Vec::new() }], ..Default::default() });
    let chosen = |prj: &Project| {
        let Item::Page(parked) = &prj.model_options.options.last().unwrap().parked[0].item else { panic!("a parked page") };
        [&prj.report_blocks.last().unwrap().scheme, &prj.pages.last().unwrap().report.as_ref().unwrap().scheme, &parked.report.as_ref().unwrap().scheme].map(String::clone)
    };
    assert!(rename_scheme(&mut prj, kind, "S1", "Workshop"));
    assert_eq!(chosen(&prj), ["Workshop"; 3].map(String::from));
    assert!(!delete_scheme(&mut prj, ReportKind::TerminalDiagram, "Workshop"), "a scheme of another report");
    assert!(delete_scheme(&mut prj, kind, "Workshop"));
    assert_eq!(chosen(&prj), [""; 3].map(String::from));
    // A name a deleted scheme left behind is not taken over by a rename through it.
    assert!(rename_scheme(&mut prj, kind, "S2", "Workshop"));
    assert_eq!(chosen(&prj), [""; 3].map(String::from));
}

#[test]
fn the_default_title_block_is_one_of_the_project_and_the_standard_one_is_kept_as_none() {
    let mut prj = Project::new_default();
    let other = names(&prj).into_iter().find(|n| n != STANDARD).unwrap();
    set_default_title_block(&mut prj, &other).unwrap();
    assert_eq!(prj.forms.default_title_block, other);
    set_default_title_block(&mut prj, STANDARD).unwrap();
    assert!(prj.forms.default_title_block.is_empty());
    let before = prj.clone();
    assert!(set_default_title_block(&mut prj, "Nothing").unwrap_err().contains("Nothing"));
    assert_eq!(prj, before);
}

/// A report with the part data a form named as a column (`on_demand`), as the bill of materials makes it.
fn with_identifier() -> Table {
    let mut t = Table::new(["Tag", "Name", "Identifying letter"]);
    t.on_demand = vec![2];
    t
}

#[test]
fn part_data_is_named_by_its_key_its_field_or_its_title_in_any_language() {
    for name in ["part.identifier", "identifier", "Identifier", " identifier ", "Identifying letter"] {
        assert_eq!(part_column(name).map(|d| d.key.as_str()), Some("part.identifier"), "{name}");
    }
    assert_eq!(part_column("order_number").map(|d| d.key.as_str()), Some("part.order_number"));
    assert_eq!(part_column("supplier").map(|d| d.key.as_str()), Some("part.supplier"));
    assert_eq!(part_column("Bestellnummer").map(|d| d.key.as_str()), Some("part.order_number"));
    assert_eq!(part_column("weight").map(|d| d.key.as_str()), Some("part.weight"));
    // Data the bill of materials shows in its own columns is no further one; other names no part data.
    for name in ["part.number", "manufacturer", "description", "Artikelnummer", "", "part.colour"] {
        assert!(part_column(name).is_none(), "{name}");
    }
    let t = with_identifier();
    assert_eq!(find_column(&t.headers, "identifier"), Some(2));
    assert_eq!(find_column(&t.headers, "part.identifier"), Some(2));
    assert_eq!(find_column(&t.headers, "Name"), Some(1));
    assert_eq!(find_column(&t.headers, "supplier"), None);
}

#[test]
fn a_column_on_demand_is_shown_only_by_a_form_that_names_it() {
    let t = with_identifier();
    assert_eq!(report_columns(None, &t), vec![0, 1]);
    assert_eq!(report_columns(Some(&ReportForm::default()), &t), vec![0, 1]);
    let f = ReportForm { columns: vec!["Tag".into(), "identifier".into()], ..Default::default() };
    assert_eq!(report_columns(Some(&f), &t), vec![0, 2]);
    // The list naming it stays when all columns are shown in their order.
    assert_eq!(column_list(&t, &[0, 1, 2]), vec!["Tag", "Name", "Identifying letter"]);
    assert!(column_list(&t, &[0, 1]).is_empty());
    let mut f = ReportForm { columns: vec!["Name".into(), "Tag".into(), "identifier".into()], ..Default::default() };
    move_report_column(&mut f, &t, "Name", Some("identifier")).unwrap();
    assert_eq!(f.columns, vec!["Tag", "Name", "Identifying letter"]);
}

#[test]
fn unknown_columns_are_the_names_of_a_form_no_column_has() {
    let t = with_identifier();
    let f = ReportForm {
        columns: vec!["Tag".into(), "identifier".into(), "Artikelnummer".into()],
        sort: vec![SortKey { column: "Lieferant".into(), descending: false }],
        totals: vec!["Tag".into()],
        ..Default::default()
    };
    assert_eq!(unknown_columns(&f, &t), vec!["Artikelnummer", "Lieferant"]);
    assert!(unknown_columns(&ReportForm::default(), &t).is_empty());
}

#[test]
fn only_the_bill_of_materials_offers_part_data() {
    let t = Table::new(["Pos", "Part number", "Identifying letter"]);
    let offered: Vec<&str> = offered_columns(ReportKind::BillOfMaterials.into(), &t).iter().map(|d| d.key.as_str()).collect();
    assert!(offered.contains(&"part.order_number") && offered.contains(&"part.supplier"), "{offered:?}");
    assert!(!offered.contains(&"part.identifier"), "shown already");
    assert!(offered_columns(ReportKind::DeviceList.into(), &t).is_empty());
}
