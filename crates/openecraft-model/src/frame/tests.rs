use super::*;

#[test]
fn the_default_frame_keeps_the_a3_geometry() {
    let f = PlotFrame::default();
    assert_eq!(f.size(), (420.0, 297.0));
    let (b, a) = (f.border(), f.area());
    assert_eq!((b.min, b.max), (p(10.0, 10.0), p(410.0, 287.0)));
    assert_eq!((a.min, a.max), (p(15.0, 15.0), p(410.0, 255.0)));
    assert_eq!(f.title_scale(), 1.0);
    assert_eq!(f.column_of(p(16.0, 50.0)), "1");
    assert_eq!(f.column_of(p(409.0, 50.0)), "10");
    assert_eq!(f.row_of(p(100.0, 16.0)), "A");
    assert_eq!(f.row_of(p(100.0, 254.0)), "F");
    // Outside the area the first / last column counts.
    assert_eq!(f.column_of(p(0.0, 0.0)), "1");
}

#[test]
fn formats_orientation_and_labels() {
    let a4 = find(&Project::default(), "A4 portrait");
    assert_eq!(a4.size(), (210.0, 297.0));
    // The title block shrinks to the narrower border.
    assert!((a4.title_scale() - 190.0 / 400.0).abs() < 1e-4);
    assert!((a4.title_origin().y - (287.0 - 32.0 * a4.title_scale())).abs() < 1e-4);
    let custom = PlotFrame { paper: Paper::Custom, custom: [600.0, 250.0], column_labels: Labels::Letters, row_labels: Labels::Numbers, ..Default::default() };
    assert_eq!(custom.size(), (600.0, 250.0));
    assert_eq!(custom.column_of(p(590.0, 50.0)), "J");
    assert_eq!(custom.row_of(p(50.0, 16.0)), "1");
    assert_eq!(Labels::Letters.label(27), "AB");
    let no_strips = PlotFrame { strips: false, ..Default::default() };
    assert_eq!(no_strips.area().min, p(10.0, 10.0));
    assert_eq!(Paper::from_name("letter"), Some(Paper::Letter));
    assert_eq!(Paper::from_name("custom"), Some(Paper::Custom));
    assert!(a4.summary().contains("210 x 297"));
}

#[test]
fn a_frame_can_have_a_lower_title_block() {
    let f = PlotFrame { title_height: 16.0, ..Default::default() };
    assert_eq!(f.title_height(), 16.0);
    assert_eq!(f.title_origin(), p(10.0, 271.0));
    // The drawing area reaches down to the lower title block.
    assert_eq!(f.area().max, p(410.0, 271.0));
    assert_eq!(PlotFrame::default().title_height(), TITLE_H);
    // On a narrower border the title block shrinks with its own height.
    let a4 = PlotFrame { paper: Paper::A4, landscape: false, title_height: 16.0, ..Default::default() };
    assert!((a4.title_origin().y - (287.0 - 16.0 * a4.title_scale())).abs() < 1e-4);
    // The standard height is not written to the project file.
    let json = serde_json::to_string(&PlotFrame::default()).unwrap();
    assert!(!json.contains("title_height"));
    let back: PlotFrame = serde_json::from_str(&serde_json::to_string(&f).unwrap()).unwrap();
    assert_eq!(back.title_height, 16.0);
}

#[test]
fn pages_use_their_frame_or_the_project_default() {
    let mut prj = Project::default();
    assert_eq!(of_page(&prj, 0).size(), (420.0, 297.0));
    prj.forms.default_frame = "A4 landscape".into();
    assert_eq!(of_page(&prj, 0).size(), (297.0, 210.0));
    set(&mut prj, PlotFrame { name: "Wide".into(), paper: Paper::Custom, custom: [800.0, 297.0], columns: 20, ..Default::default() }).unwrap();
    prj.pages[0].frame = "Wide".into();
    assert_eq!(of_page(&prj, 0).columns, 20);
    assert_eq!(names(&prj)[0], "Wide");
    assert!(names(&prj).contains(&"A0 landscape".to_string()));
    // Unknown names fall back to the default frame.
    prj.pages[0].frame = "Gone".into();
    assert_eq!(of_page(&prj, 0).size(), (420.0, 297.0));
    prj.pages[0].name = "3".into();
    prj.pages[0].frame = String::new();
    prj.forms.default_frame = String::new();
    assert_eq!(reference(&prj, 0, p(60.0, 50.0)), "/3.2");
}

#[test]
fn strips_on_all_sides_and_margins_of_their_own() {
    // A 400 x 280 mm border on A3: 10 mm left and right, 8.5 mm top and bottom.
    let f = PlotFrame { margin_y: Some(8.5), right_strip: true, bottom_strip: true, ..Default::default() };
    let (b, a) = (f.border(), f.area());
    assert_eq!((b.min, b.max), (p(10.0, 8.5), p(410.0, 288.5)));
    assert_eq!(f.title_origin(), p(10.0, 256.5));
    assert_eq!((a.min, a.max), (p(15.0, 13.5), p(405.0, 251.5)));
    // Columns and rows divide the area between the strips.
    assert_eq!(f.column_width(), 39.0);
    assert_eq!(f.column_of(p(16.0, 50.0)), "1");
    assert_eq!(f.column_of(p(404.0, 50.0)), "10");
    assert_eq!(f.row_of(p(100.0, 14.0)), "A");
    assert_eq!(f.row_of(p(100.0, 251.0)), "F");
    // Without strips nothing is kept free for them.
    let none = PlotFrame { strips: false, ..f.clone() };
    assert_eq!((none.area().min, none.area().max), (p(10.0, 8.5), p(410.0, 256.5)));
    // Old files keep one margin and the strips on the top and left; the new fields
    // are written only when they are used.
    let old: PlotFrame = serde_json::from_str(r#"{"name":"Old","margin":12.0}"#).unwrap();
    assert_eq!((old.border().min, old.right_strip, old.bottom_strip), (p(12.0, 12.0), false, false));
    let json = serde_json::to_string(&PlotFrame::default()).unwrap();
    assert!(!json.contains("margin_y") && !json.contains("right_strip") && !json.contains("bottom_strip"), "{json}");
    let back: PlotFrame = serde_json::from_str(&serde_json::to_string(&f).unwrap()).unwrap();
    assert_eq!(back, f);
}

#[test]
fn top_and_bottom_follow_the_margin_again_when_set_back_to_it() {
    let mut f = PlotFrame::default();
    f.set_margin_y(Some(10.5));
    assert_eq!(f.margin_y, Some(10.5));
    f.set_margin_y(Some(10.0));
    assert_eq!(f.margin_y, None);
    f.margin = 12.0;
    assert_eq!(f.border().min, p(12.0, 12.0));
    f.set_margin_y(Some(8.5));
    f.set_margin_y(None);
    assert_eq!(f.margin_y, None);
}

#[test]
fn cross_references_follow_the_strips() {
    let mut prj = Project::default();
    prj.pages[0].name = "3".into();
    prj.xref.row = true;
    set(&mut prj, PlotFrame { name: "Company".into(), margin_y: Some(8.5), right_strip: true, bottom_strip: true, ..Default::default() }).unwrap();
    prj.forms.default_frame = "Company".into();
    // Column 2 starts at 15 + 39 mm, row B at 13.5 + 39.67 mm.
    assert_eq!(reference(&prj, 0, p(55.0, 54.0)), format!("/3{}2{}B", prj.xref.separator, prj.xref.separator));
    assert_eq!(reference(&prj, 0, p(53.5, 52.0)), format!("/3{}1{}A", prj.xref.separator, prj.xref.separator));
    // In the right strip the last column still counts.
    assert_eq!(reference(&prj, 0, p(407.0, 250.0)), format!("/3{}10{}F", prj.xref.separator, prj.xref.separator));
    // Empty row_separator joins column and row directly (`/3.2B`); a custom one sits between them.
    prj.xref.row_separator = Some(String::new());
    assert_eq!(reference(&prj, 0, p(55.0, 54.0)), "/3.2B");
    assert_eq!(reference(&prj, 0, p(407.0, 250.0)), "/3.10F");
    prj.xref.row_separator = Some("-".into());
    assert_eq!(reference(&prj, 0, p(55.0, 54.0)), "/3.2-B");
    // Default CrossRefs omits row_separator so older readers see nothing new.
    assert!(!serde_json::to_string(&crate::model::CrossRefs::default()).unwrap().contains("row_separator"));
}

#[test]
fn frames_with_a_measure_that_is_not_a_number_are_the_same() {
    let f = PlotFrame { margin: f32::NAN, margin_y: Some(f32::NAN), ..Default::default() };
    assert!(f != f.clone() && f.same(&f.clone()));
    assert!(!f.same(&PlotFrame { columns: 3, ..f.clone() }));
    assert!(!f.same(&PlotFrame { margin: 5.0, ..f.clone() }));
    assert!(!f.same(&PlotFrame { margin_y: None, ..f.clone() }));
    assert!(PlotFrame::default().same(&PlotFrame::default()));
}

#[test]
fn a_frame_only_a_standard_has_is_listed_and_a_shadowed_one_cannot_be_edited() {
    let mut prj = Project::default();
    prj.standards.libraries.insert("acme".into(), serde_json::from_value(serde_json::json!({ "plot_frame": [{ "name": "Client A3" }, { "name": "A3", "title_block": "acme" }] })).unwrap());
    prj.forms.frames.push(serde_json::from_value(serde_json::json!({ "name": "A3", "title_block": "general" })).unwrap());
    prj.standards.order = vec!["acme".into()];
    let names = names(&prj);
    assert!(names.contains(&"Client A3".to_string()) && names.iter().filter(|n| *n == "A3").count() == 1, "{names:?}");
    // General's A3 is shadowed by ACME's: an edit is refused instead of changing a frame no page draws.
    let edited = PlotFrame { title_block: "edited".into(), ..find(&prj, "A3") };
    assert!(set(&mut prj, edited).unwrap_err().contains("acme"));
    assert_eq!(prj.forms.frames[0].title_block, "general");
    assert_eq!(find(&prj, "A3").title_block, "acme");
}

/// Pages 1 and 2 of `=A1`, page 3 of `=A2`, a cover between them; the default frame numbers
/// its columns after `numbering`.
fn numbered(numbering: ColumnNumbering) -> Project {
    use crate::model::{Page, PageKind};
    let mut prj = Project::default();
    prj.pages.clear();
    for (i, (name, function, kind)) in [("1", "A1", PageKind::Schematic), ("c", "A1", PageKind::Cover), ("2", "A1", PageKind::Schematic), ("3", "A2", PageKind::Schematic)].into_iter().enumerate() {
        let mut page = Page::new(i as u64 + 1, name, "", kind);
        page.function = function.into();
        prj.pages.push(page);
    }
    set(&mut prj, PlotFrame { name: "Paths".into(), column_numbering: numbering, ..Default::default() }).unwrap();
    prj.forms.default_frame = "Paths".into();
    prj
}

#[test]
fn columns_count_on_over_the_project_or_a_structure_level() {
    let first = p(16.0, 50.0);
    let page = numbered(ColumnNumbering::Page);
    assert_eq!((0..4).map(|i| column_of(&page, i, first)).collect::<Vec<_>>(), ["1", "1", "1", "1"]);
    // Over the project: the cover has no strips and adds no columns.
    let project = numbered(ColumnNumbering::Project);
    assert_eq!((0..4).map(|i| column_of(&project, i, first)).collect::<Vec<_>>(), ["1", "11", "11", "21"]);
    assert_eq!(column_range(&project, 3), ("21".to_string(), "30".to_string()));
    // Over the function: `=A2` starts again.
    let function = numbered(ColumnNumbering::Structure(Aspect::Function));
    assert_eq!((0..4).map(|i| column_of(&function, i, first)).collect::<Vec<_>>(), ["1", "11", "11", "1"]);
    assert_eq!(reference(&function, 2, p(409.0, 50.0)), format!("/2{}20", function.xref.separator));
    // A different location below the same function is a group of its own.
    let mut location = numbered(ColumnNumbering::Structure(Aspect::Location));
    location.pages[2].location = "CAB1".into();
    assert_eq!(column_of(&location, 2, first), "1");
    assert_eq!(column_of(&location, 3, first), "1");
    // Pages with other frames add their own columns.
    let mut mixed = numbered(ColumnNumbering::Project);
    mixed.pages[0].frame = "A4 landscape".into();
    assert_eq!(column_of(&mixed, 2, first), "9");
}

#[test]
fn the_numbering_has_keys_and_a_frame_without_one_numbers_per_page() {
    let old: PlotFrame = serde_json::from_str(r#"{"name":"Old","columns":8,"column_labels":"Numbers"}"#).unwrap();
    assert_eq!(old.column_numbering, ColumnNumbering::Page);
    assert!(!serde_json::to_string(&old).unwrap().contains("column_numbering"));
    for n in ColumnNumbering::all() {
        assert_eq!(ColumnNumbering::from_key(n.key()), Some(n));
        let stored: PlotFrame = serde_json::from_str(&serde_json::to_string(&PlotFrame { column_numbering: n, ..Default::default() }).unwrap()).unwrap();
        assert_eq!(stored.column_numbering, n);
    }
    assert_eq!(ColumnNumbering::from_key("="), Some(ColumnNumbering::Structure(Aspect::Function)));
    assert_eq!(ColumnNumbering::from_key("sheet"), None);
}

#[test]
fn the_offsets_of_all_pages_at_once_match_the_offset_of_each() {
    let numberings = [ColumnNumbering::Page, ColumnNumbering::Project, ColumnNumbering::Structure(Aspect::Function), ColumnNumbering::Structure(Aspect::Location)];
    for numbering in numberings {
        let mut prj = numbered(numbering);
        prj.pages[2].location = "CAB1".into();
        prj.pages[0].frame = "A4 landscape".into();
        let each: Vec<usize> = (0..prj.pages.len()).map(|i| column_offset(&prj, i, of_page(&prj, i).column_numbering)).collect();
        assert_eq!(column_offsets(&prj), each, "{numbering:?}");
    }
}

#[test]
fn many_columns_named_at_once_take_the_offsets_computed_once() {
    let first = p(16.0, 50.0);
    let prj = numbered(ColumnNumbering::Structure(Aspect::Function));
    let each: Vec<String> = (0..4).map(|i| column_of(&prj, i, first)).collect();
    let scoped = with_column_offsets(&prj, || {
        // Not computed until a column needs them, then kept and seen by other threads.
        assert!(scoped_offsets(&prj).unwrap().get().is_none());
        let here: Vec<String> = (0..4).map(|i| column_of(&prj, i, first)).collect();
        assert!(scoped_offsets(&prj).unwrap().get().is_some());
        let there = std::thread::scope(|s| s.spawn(|| (0..4).map(|i| column_of(&prj, i, first)).collect::<Vec<_>>()).join().unwrap());
        assert_eq!(here, there);
        // Another numbering than the page's own is still counted.
        assert_eq!(column_offset(&prj, 3, ColumnNumbering::Project), 20);
        here
    });
    assert_eq!(scoped, each);
    assert!(scoped_offsets(&prj).is_none());
    // A project numbering per page never computes them.
    let page = numbered(ColumnNumbering::Page);
    with_column_offsets(&page, || {
        assert_eq!(column_of(&page, 3, first), "1");
        assert!(scoped_offsets(&page).unwrap().get().is_none());
    });
}
