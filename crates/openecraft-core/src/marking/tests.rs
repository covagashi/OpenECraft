use super::*;
use crate::analysis::Analysis;
use crate::sample::demo_project;

/// The demo with numbered wires, its markers and its analysis.
fn demo() -> (Project, Analysis) {
    let mut prj = demo_project();
    let an = Analysis::build(&prj);
    crate::wirenum::renumber(&mut prj, &an.open, &an.netlist, true);
    let an = Analysis::build(&prj);
    (prj, an)
}

fn of(markers: &[Marker], category: Category) -> Vec<&Marker> {
    markers.iter().filter(|m| m.category == category).collect()
}

#[test]
fn devices_get_markers_door_devices_legend_plates() {
    let (prj, an) = demo();
    let markers = markers(&prj, &an.index, &an.connections);
    let devices = of(&markers, Category::Device);
    let strips = crate::strips::strip_tags(&prj);
    assert_eq!(devices.len(), Index::build(&prj).devices.len() - strips.len());
    let k1 = devices.iter().find(|m| m.group == "-K1").unwrap();
    assert_eq!((k1.text.as_str(), k1.material.as_str(), k1.enclosure.as_str()), ("-K1", "GEN.MARK-DEV", "+CAB1"));
    let s1 = devices.iter().find(|m| m.group == "-S1").unwrap();
    assert_eq!(s1.material, "GEN.MARK-LEG", "door device");
    let m1 = devices.iter().find(|m| m.group == "-M1").unwrap();
    assert_eq!(m1.enclosure, "", "field device");
}

#[test]
fn terminal_markers_in_rail_order() {
    let (mut prj, _) = demo();
    prj.strips.entry("-X1".into()).or_default().spares = 1;
    let markers = markers(&prj, &Index::build(&prj), &[]);
    let texts: Vec<&str> = of(&markers, Category::Terminal).iter().map(|m| m.text.as_str()).collect();
    assert_eq!(texts, ["-X1", "1", "2", "3", "PE", "4"]);
}

#[test]
fn wire_markers_by_number_or_destination() {
    let (mut prj, an) = demo();
    let wires: Vec<&Connection> = an.connections.iter().filter(|c| c.cable.is_empty()).collect();
    assert!(!wires.is_empty() && wires.iter().all(|c| !c.number.is_empty()));
    let markers = markers(&prj, &an.index, &an.connections);
    let numbers = of(&markers, Category::Wire);
    assert_eq!(numbers.len(), wires.len(), "one entry per connection");
    assert!(numbers.iter().all(|m| m.count == 2 && m.material == "GEN.MARK-WIRE"));
    // Cable cores are marked by their cable.
    assert!(an.connections.iter().any(|c| !c.cable.is_empty()));
    let cables = of(&markers, Category::Cable);
    assert!(cables.iter().any(|m| m.text == "-W1" && m.count == 2));

    prj.marking.wire_text = WireText::Destination;
    let destination = super::markers(&prj, &an.index, &an.connections);
    let ends = of(&destination, Category::Wire);
    assert_eq!(ends.len(), 2 * wires.len());
    let c = wires[0];
    let (from, to) = (pin_designation(&prj, c.a), pin_designation(&prj, c.b));
    assert_eq!((ends[0].text.as_str(), ends[1].text.as_str()), (to.as_str(), from.as_str()), "each end shows the other one");
}

#[test]
fn csv_grouped_by_material() {
    let m = |category, material: &str, text: &str| Marker { category, material: material.into(), text: text.into(), count: 1, enclosure: "+CAB1".into(), group: "g".into() };
    let markers = [m(Category::Device, "DEV", "-K1"), m(Category::Wire, "WIRE", "1;2"), m(Category::Device, "DEV", "-K2")];
    let csv = csv(&markers);
    assert!(csv.starts_with("\u{feff}Material;Category;Text;Count;Enclosure;Group\n"));
    let rows: Vec<&str> = csv.lines().skip(1).collect();
    assert_eq!(rows, ["DEV;device;-K1;1;+CAB1;g", "DEV;device;-K2;1;+CAB1;g", "WIRE;wire;\"1;2\";1;+CAB1;g"]);
    assert_eq!(material(&markers), [("DEV".to_string(), 2), ("WIRE".to_string(), 1)]);
}

#[test]
fn settings_are_stored_only_when_changed() {
    let mut prj = demo_project();
    assert!(!prj.to_json().contains("\"marking\""));
    prj.marking.wire_text = WireText::Destination;
    prj.marking.wire_material = "OWN.WIRE".into();
    let back = Project::from_json(&prj.to_json()).unwrap();
    assert_eq!(back.marking, prj.marking);
}

#[test]
fn standard_scheme_keeps_the_csv_layout() {
    let (prj, an) = demo();
    let markers = markers(&prj, &an.index, &an.connections);
    let csv = csv(&markers);
    assert!(csv.starts_with("\u{feff}Material;Category;Text;Count;Enclosure;Group\n"));
    assert_eq!(text(&markers, &scheme(&prj.marking, None).unwrap()), csv);
}

#[test]
fn schemes_choose_columns_rows_and_markers() {
    let (prj, an) = demo();
    let markers = markers(&prj, &an.index, &an.connections);
    let labels: u32 = markers.iter().filter(|m| m.category == Category::Wire).map(|m| m.count).sum();
    let s = Scheme { name: "Wires".into(), columns: vec![Column::Number, Column::Text], separator: "\t".into(), header: false, bom: false, one_row_per_label: true, categories: vec![Category::Wire] };
    let rows = rows(&markers, &s);
    assert_eq!(rows.len() as u32, labels, "one row per printed label");
    assert_eq!(rows[0][0], "1");
    assert_eq!(rows.last().unwrap()[0], labels.to_string());
    let out = text(&markers, &s);
    assert!(!out.starts_with('\u{feff}'));
    assert!(out.lines().all(|l| l.split('\t').count() == 2));
}

#[test]
fn project_schemes_replace_builtin_ones_of_the_same_name() {
    let mut settings = Settings::default();
    let n = schemes(&settings).len();
    settings.schemes.push(Scheme { name: "Brady".into(), columns: vec![Column::Text], ..Scheme::default() });
    settings.schemes.push(Scheme { name: "Own".into(), ..Scheme::default() });
    let all = schemes(&settings);
    assert_eq!(all.len(), n + 1);
    assert_eq!(all.iter().find(|s| s.name == "Brady").unwrap().columns, vec![Column::Text]);
    assert!(scheme(&settings, Some("Missing")).is_none());
    settings.scheme = "Own".into();
    assert_eq!(scheme(&settings, None).unwrap().name, "Own");
    assert!(is_builtin("Partex") && !is_builtin("Own"));
}

#[test]
fn cells_with_the_separator_are_quoted() {
    let m = vec![Marker { category: Category::Wire, material: "A,B".into(), text: "x".into(), count: 1, enclosure: String::new(), group: String::new() }];
    let s = Scheme { columns: vec![Column::Material, Column::Text], separator: ",".into(), header: false, bom: false, ..Scheme::default() };
    assert_eq!(text(&m, &s), "\"A,B\",x\n");
    let xlsx = xlsx(&m, &s);
    assert_eq!(crate::xlsx::first_sheet_csv(&xlsx).unwrap().lines().next().unwrap(), "A,B;x");
}

#[test]
fn columns_and_categories_parse_their_codes() {
    assert!(Column::ALL.iter().all(|c| Column::parse(c.code()) == Some(*c)));
    assert_eq!(Column::parse("text"), Some(Column::Text));
    assert!(Category::ALL.iter().all(|c| Category::parse(c.code()) == Some(*c)));
    assert_eq!(Category::parse("plug"), None);
}

#[test]
fn a_moved_marking_column_changes_the_export_order() {
    let (prj, an) = demo();
    let markers = markers(&prj, &an.index, &an.connections);
    let mut s = Scheme { name: "Own".into(), columns: vec![Column::Material, Column::Text, Column::Count], ..Scheme::default() };
    move_column(&mut s, Column::Count, Some(Column::Material)).unwrap();
    assert_eq!(s.columns, vec![Column::Count, Column::Material, Column::Text]);
    assert!(text(&markers, &s).trim_start_matches('\u{feff}').starts_with("Count;Material;Text\n"));
    move_column(&mut s, Column::Count, None).unwrap();
    assert_eq!(s.columns, vec![Column::Material, Column::Text, Column::Count]);
}

#[test]
fn move_column_refuses_a_column_not_in_the_scheme() {
    let mut s = Scheme { name: "Own".into(), columns: vec![Column::Material, Column::Text], ..Scheme::default() };
    assert!(move_column(&mut s, Column::Group, None).is_err());
    assert!(move_column(&mut s, Column::Text, Some(Column::Group)).is_err());
    assert_eq!(s.columns, vec![Column::Material, Column::Text]);
}

#[test]
fn the_index_of_the_analysis_gives_the_markers_of_a_fresh_index() {
    for prj in std::iter::once(demo().0).chain(crate::sample::EXAMPLES.iter().map(|e| (e.build)())) {
        let an = Analysis::build(&prj);
        assert_eq!(markers(&prj, &an.index, &an.connections), markers(&prj, &Index::build(&prj), &an.connections));
    }
}
