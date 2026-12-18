use super::*;
use crate::project::device_groups_in;
use crate::shipped;
use openecraft_core::forms::{Aggregate, ReportColumn, ReportSort, ViewInput, ViewLevel};
use openecraft_core::sample;
use openecraft_core::structure::{Aspect, FURTHER_DESIGNATIONS};

fn view(name: &str) -> ViewDef {
    shipped().into_iter().find(|v| v.name == name).unwrap()
}

/// A view of the devices by `levels`.
fn by(levels: &[LevelKey]) -> ViewDef {
    ViewDef { name: "test".into(), root: ReportRoot::Device, levels: levels.iter().map(|l| ViewLevel { by: l.clone() }).collect(), ..Default::default() }
}

fn format(f: &str) -> LevelKey {
    LevelKey::Format(f.into())
}

/// A project with devices that have no symbols, and its index.
fn project(tags: &[&str]) -> (Project, Index) {
    let mut prj = Project::default();
    let mut idx = Index::default();
    for tag in tags {
        prj.devices.entry(tag.to_string()).or_default();
        idx.devices.insert(tag.to_string(), Default::default());
    }
    (prj, idx)
}

fn designate(prj: &mut Project, tag: &str, further: &str) {
    prj.devices.entry(tag.to_string()).or_default().values.insert(FURTHER_DESIGNATIONS.into(), further.into());
}

fn whole(prj: &Project, idx: &Index, def: &ViewDef) -> (ViewRows, TreeNode) {
    let rows = rows(prj, idx, def).unwrap();
    let root = tree(prj, def, &rows, &ViewParams::default()).unwrap();
    (rows, root)
}

fn tag(row: &Row) -> &str {
    match &row.object {
        Object::Device(tag) => tag,
        other => panic!("{other:?}"),
    }
}

/// The groups as lines: a group as its key, a row as its title, indented by depth.
fn lines(prj: &Project, def: &ViewDef, rows: &ViewRows, node: &TreeNode) -> Vec<String> {
    let mut out: Vec<String> = node.rows.iter().map(|&i| row_title(prj, def, &rows.rows[i], node.structured)).collect();
    for c in &node.children {
        out.push(c.key.clone());
        out.extend(lines(prj, def, rows, c).into_iter().map(|l| format!("  {l}")));
    }
    out
}

/// The lines of the tree with `text` typed into the input `text`.
fn typed(prj: &Project, idx: &Index, def: &ViewDef, text: &str) -> Vec<String> {
    let rows = rows(prj, idx, def).unwrap();
    let root = tree(prj, def, &rows, &ViewParams { inputs: BTreeMap::from([("text".to_string(), text.to_string())]), area: None }).unwrap();
    lines(prj, def, &rows, &root)
}

/// The demo, the examples and a project whose devices have further designations.
fn samples() -> Vec<(String, Project)> {
    let mut out = vec![("demo".to_string(), sample::demo_project())];
    out.extend(sample::EXAMPLES.iter().map(|e| (e.key.to_string(), (e.build)())));
    let mut further = sample::demo_project();
    let tags: Vec<String> = Index::build(&further).sorted_tags().into_iter().take(4).cloned().collect();
    for (tag, d) in tags.iter().zip(["=B2-K5\n=A1.P2", "=B2\nbad one", "+CAB7\n=B2-K5", "-K9"]) {
        designate(&mut further, tag, d);
    }
    out.push(("further".into(), further));
    out
}

/// The tree the navigator of the editor draws, as [`lines`].
fn navigator_lines(nodes: &[Node<&String>]) -> Vec<String> {
    let mut out = Vec::new();
    for n in nodes {
        out.push(format!("1:{}", n.structure));
        out.extend(n.items.iter().map(|t| format!("  {}", device_title(t, true))));
        out.extend(navigator_lines(&n.children).into_iter().map(|l| format!("  {l}")));
    }
    out
}

fn assert_titles(nodes: &[Node<&String>], tree: &[TreeNode], name: &str) {
    assert_eq!(nodes.len(), tree.len(), "{name}");
    for (n, t) in nodes.iter().zip(tree) {
        let title = if n.structure.is_empty() { tr("(no structure)") } else { &n.title };
        assert_eq!(title, t.title, "{name}");
        assert_titles(&n.children, &t.children, name);
    }
}

#[test]
fn devices_by_structure_equals_the_navigator_on_every_sample() {
    let def = view("devices_by_structure");
    let mut structured = 0;
    for (name, prj) in samples() {
        let idx = Index::build(&prj);
        let groups = device_groups_in(&prj, idx.sorted_tags());
        let (rows, root) = whole(&prj, &idx, &def);
        assert_eq!(rows.error, None, "{name}");
        assert_eq!(root.count, groups.iter().map(|g| g.1.len()).sum::<usize>(), "{name}");
        if groups.iter().any(|g| !g.0.is_empty()) {
            structured += 1;
            let expected = structure_tree(&prj, groups);
            assert_eq!(lines(&prj, &def, &rows, &root), navigator_lines(&expected), "{name}");
            assert_titles(&expected, &root.children, &name);
        } else {
            let tags: Vec<String> = groups.iter().flat_map(|g| &g.1).map(|t| t.to_string()).collect();
            assert_eq!(lines(&prj, &def, &rows, &root), tags, "{name}");
        }
    }
    assert!(structured >= 2, "{structured}");
}

#[test]
fn devices_by_type_equals_the_type_groups_on_every_sample() {
    let def = view("devices_by_type");
    for (name, prj) in samples() {
        let idx = Index::build(&prj);
        let (rows, root) = whole(&prj, &idx, &def);
        assert!(root.rows.is_empty(), "{name}");
        let titles = |c: &TreeNode| c.rows.iter().map(|&i| row_title(&prj, &def, &rows.rows[i], c.structured)).collect::<Vec<_>>();
        let found: Vec<(String, Vec<String>)> = root.children.iter().map(|c| (c.title.clone(), titles(c))).collect();
        let expected: Vec<(String, Vec<String>)> = structure::type_groups(&prj, idx.sorted_tags())
            .into_iter()
            .map(|(ty, tags)| (if ty.is_empty() { tr("(no part)").to_string() } else { ty }, tags.into_iter().cloned().collect()))
            .collect();
        assert_eq!(found, expected, "{name}");
    }
}

#[test]
fn a_device_is_listed_under_its_further_designations_after_the_groups_own() {
    let (mut prj, idx) = project(&["=A1-K1", "=B2-K9", "-K2"]);
    // Its own structure, a structure named twice and what is no designation add nothing.
    designate(&mut prj, "=A1-K1", "=B2-K5\n=A1\n=B2-K6\nbad");
    let def = view("devices_by_structure");
    let (rows, root) = whole(&prj, &idx, &def);
    assert_eq!(lines(&prj, &def, &rows, &root), ["1:", "  -K2", "1:=A1", "  -K1", "1:=B2", "  -K9", "  -K1"]);
    assert_eq!(root.count, 4, "once per place");
    assert_eq!(root.children[0].title, tr("(no structure)"));
}

#[test]
fn a_project_without_structure_gives_a_flat_list_with_full_tags() {
    let (prj, idx) = project(&["-K10", "-K2"]);
    let def = view("devices_by_structure");
    let (rows, root) = whole(&prj, &idx, &def);
    assert_eq!(lines(&prj, &def, &rows, &root), ["-K2", "-K10"]);
    assert!(!root.structured && root.children.is_empty() && root.count == 2);
    // The level is left out, the next one is not.
    let def = by(&[LevelKey::Structure, LevelKey::Type]);
    let (rows, root) = whole(&prj, &idx, &def);
    assert_eq!(lines(&prj, &def, &rows, &root), ["2:", "  -K2", "  -K10"]);
    assert_eq!(root.children[0].title, tr("(no part)"));
}

#[test]
fn a_moved_identifier_moves_its_group() {
    let (mut prj, idx) = project(&["=A-K1", "=B-K2"]);
    prj.structures.define(Aspect::Function, "A", "");
    prj.structures.define(Aspect::Function, "B", "Pumps");
    let def = view("devices_by_structure");
    let keys = |prj: &Project| whole(prj, &idx, &def).1.children.into_iter().map(|c| c.key).collect::<Vec<_>>();
    assert_eq!(keys(&prj), ["1:=A", "1:=B"]);
    prj.structures.move_segment(Aspect::Function, "B", Some("A")).unwrap();
    assert_eq!(keys(&prj), ["1:=B", "1:=A"]);
    assert_eq!(whole(&prj, &idx, &def).1.children[0].title, "=B  Pumps");
}

#[test]
fn a_level_below_a_structure_level_groups_the_rows_of_each_node_under_paths_of_their_own() {
    let (prj, idx) = project(&["=A1-K1", "=A1-F1", "=A1.P2-K1", "=A1.P2+C1-K3"]);
    let def = by(&[LevelKey::Structure, format("left(device.tag, 3)")]);
    let (rows, root) = whole(&prj, &idx, &def);
    assert_eq!(
        lines(&prj, &def, &rows, &root),
        ["1:=A1", "  2:=A1", "    -F1", "    -K1", "  1:=A1.P2", "    2:=A1", "      -K1", "    1:=A1.P2+C1", "      2:=A1", "        -K3"]
    );
    let path = ["1:=A1", "1:=A1.P2", "2:=A1"].map(String::from);
    let node = root.at(&path).unwrap();
    assert_eq!(node.rows.iter().map(|&i| tag(&rows.rows[i])).collect::<Vec<_>>(), ["=A1.P2-K1"]);
    assert_eq!((root.at(&path[..2]).unwrap().count, root.at(&path[..1]).unwrap().count, root.count), (2, 4, 4));
    assert!(root.at(&["2:=A1".to_string()]).is_none());
    assert_eq!(root.at(&[]), Some(&root));
}

#[test]
fn an_input_matches_tags_and_further_designations_without_case() {
    let (mut prj, idx) = project(&["-K1", "-F2", "-M3"]);
    designate(&mut prj, "-F2", "-Kx7");
    let def = view("devices_by_type");
    assert_eq!(typed(&prj, &idx, &def, "k"), ["1:", "  -F2", "  -K1"]);
    assert_eq!(typed(&prj, &idx, &def, "KX"), ["1:", "  -F2"]);
    assert_eq!(typed(&prj, &idx, &def, "").len(), 4);
    assert!(typed(&prj, &idx, &def, "nothing").is_empty());
    let rows = rows(&prj, &idx, &def).unwrap();
    let unknown = ViewParams { inputs: BTreeMap::from([("other".to_string(), String::new())]), area: None };
    assert_eq!(tree(&prj, &def, &rows, &unknown).unwrap_err(), tr_fmt!("The view {} has no input named {}", "devices_by_type", "other"));
}

#[test]
fn a_work_area_limits_the_devices() {
    let (prj, idx) = project(&["=A1-K1", "=A1.P2-K2", "=B1-K3", "-K4"]);
    let area = WorkArea { name: "A1".into(), filter: Dt::parse_structure("=A1") };
    let def = view("devices_by_structure");
    let all = rows(&prj, &idx, &def).unwrap();
    let root = tree(&prj, &def, &all, &ViewParams { area: Some(&area), ..Default::default() }).unwrap();
    assert_eq!(lines(&prj, &def, &all, &root), ["1:=A1", "  -K1", "  1:=A1.P2", "    -K2"]);
}

#[test]
fn inputs_and_work_area_run_no_format() {
    let prj = sample::demo_project();
    let idx = Index::build(&prj);
    let mut def = by(&[LevelKey::Structure, LevelKey::Type, format("left(device.tag, 2)")]);
    def.filter = "device.tag".into();
    def.sorts = vec![ReportSort { format: "device.tag".into(), descending: true }];
    def.inputs = vec![ViewInput { name: "text".into(), label: "".into(), of: vec!["device.tag".into(), "device.parts".into()] }];
    let evaluated = || EVALUATED.with(|n| n.get());
    let before = evaluated();
    let all = rows(&prj, &idx, &def).unwrap();
    // The filter, the level, the sort and both texts of the input, once per device.
    assert_eq!((evaluated() - before, all.rows.len()), (5 * idx.devices.len(), idx.devices.len()));
    assert_eq!(all.error, None);
    let before = evaluated();
    let area = WorkArea::default();
    for text in ["", "k", "K1"] {
        let params = ViewParams { inputs: BTreeMap::from([("text".to_string(), text.to_string())]), area: Some(&area) };
        assert!(tree(&prj, &def, &all, &params).unwrap().count > 0, "{text}");
    }
    assert_eq!(evaluated(), before);
}

#[test]
fn a_failing_format_is_shown_as_its_key_and_reported() {
    let (prj, idx) = project(&["-K1", "-K2"]);
    let bad = "device.no_such_property";
    let mut def = by(&[format(bad)]);
    def.leaf = bad.into();
    def.columns = vec![ReportColumn { format: "device.tag".into(), ..Default::default() }, ReportColumn { format: bad.into(), ..Default::default() }, ReportColumn::default()];
    def.inputs = vec![ViewInput { name: "text".into(), label: "".into(), of: vec![bad.into()] }];
    let (rows, root) = whole(&prj, &idx, &def);
    assert!(rows.error.as_ref().is_some_and(|e| e.contains("no_such_property")), "{:?}", rows.error);
    assert_eq!((root.children.len(), root.children[0].title.as_str(), root.children[0].count), (1, ERROR_TEXT, 2));
    assert_eq!(row_title(&prj, &def, &rows.rows[0], false), ERROR_TEXT);
    assert_eq!(cells(&prj, &def, &rows.rows[0]), ["-K1", ERROR_TEXT, ""]);
    // As a search text it is empty, as a filter it drops the rows.
    assert!(typed(&prj, &idx, &def, "err").is_empty());
    let filtered = ViewDef { filter: bad.into(), ..by(&[]) };
    let (rows, _) = whole(&prj, &idx, &filtered);
    assert!(rows.rows.is_empty() && rows.error.is_some());
}

#[test]
fn sorts_order_the_rows_of_a_group() {
    let (prj, idx) = project(&["=A1-K1", "=A1-K2", "=A1-K10", "=B1-K3"]);
    let mut def = view("devices_by_structure");
    def.sorts = vec![ReportSort { format: "device.tag".into(), descending: true }];
    let (rows, root) = whole(&prj, &idx, &def);
    assert_eq!(lines(&prj, &def, &rows, &root), ["1:=A1", "  -K10", "  -K2", "  -K1", "1:=B1", "  -K3"]);
    // Rows equal in all sorts keep the order of the tags.
    def.sorts = vec![ReportSort { format: "left(device.tag, 3)".into(), descending: true }];
    let (rows, _) = whole(&prj, &idx, &def);
    assert_eq!(rows.rows.iter().map(tag).collect::<Vec<_>>(), ["=B1-K3", "=A1-K1", "=A1-K2", "=A1-K10"]);
}

#[test]
fn the_target_of_a_row_is_the_first_place_of_its_device() {
    use openecraft_core::index::{DeviceEntry, Loc};
    let (prj, mut idx) = project(&["-K1"]);
    let (rows, _) = whole(&prj, &idx, &view("devices_by_structure"));
    let row = &rows.rows[0];
    assert_eq!(target(&idx, row), None);
    let at = |page: usize, sym_id: u64| vec![Loc { page, sym_id, pos: openecraft_core::geom::p(0.0, 0.0) }];
    let mut entry = DeviceEntry { boxes: at(5, 50), ..Default::default() };
    let mut check = |entry: &DeviceEntry, place: (usize, u64)| {
        idx.devices.insert("-K1".into(), entry.clone());
        assert_eq!(target(&idx, row), Some(place));
    };
    check(&entry, (5, 50));
    entry.overviews = at(4, 40);
    check(&entry, (4, 40));
    entry.others = at(3, 30);
    check(&entry, (3, 30));
    entry.auxs = at(2, 20);
    check(&entry, (2, 20));
    entry.mains = at(1, 10);
    check(&entry, (1, 10));
}

#[test]
fn check_refuses_what_a_view_cannot_hold() {
    for def in shipped() {
        assert_eq!(check(&def), Ok(()), "{}", def.name);
    }
    let input = |name: &str, of: &[&str]| ViewInput { name: name.into(), label: "".into(), of: of.iter().map(|f| f.to_string()).collect() };
    let column = |c: ReportColumn| ViewDef { columns: vec![c], ..by(&[]) };
    let needed = tr("A level, a sort and an input of a view need a format");
    let names = tr("The inputs of a view need names of their own");
    let columns = tr("A column of a view has only a header, a format and a width");
    for (def, message) in [
        (ViewDef { root: ReportRoot::Page, ..by(&[]) }, tr("A view cannot list this kind of object yet")),
        (by(&[format(" ")]), needed),
        (ViewDef { sorts: vec![ReportSort::default()], ..by(&[]) }, needed),
        (ViewDef { inputs: vec![input("a", &[""])], ..by(&[]) }, needed),
        (ViewDef { inputs: vec![input("a", &[])], ..by(&[]) }, needed),
        (ViewDef { inputs: vec![input("", &["device.tag"])], ..by(&[]) }, names),
        (ViewDef { inputs: vec![input("a", &["device.tag"]), input("a", &["device.tag"])], ..by(&[]) }, names),
        (column(ReportColumn { aggregate: Some(Aggregate::Count), ..Default::default() }), columns),
        (column(ReportColumn { optional: true, ..Default::default() }), columns),
        (column(ReportColumn { tags: true, ..Default::default() }), columns),
        (column(ReportColumn { device_links: true, ..Default::default() }), columns),
    ] {
        assert_eq!(check(&def).unwrap_err(), message);
    }
    // A format that does not parse is refused with its place, wherever it is.
    let broken = "left(";
    let message = describe(broken, &block_format::parse(broken).unwrap_err());
    let (prj, idx) = project(&["-K1"]);
    for def in [
        by(&[format(broken)]),
        ViewDef { filter: broken.into(), ..by(&[]) },
        ViewDef { leaf: broken.into(), ..by(&[]) },
        ViewDef { sorts: vec![ReportSort { format: broken.into(), descending: false }], ..by(&[]) },
        ViewDef { inputs: vec![input("a", &[broken])], ..by(&[]) },
        column(ReportColumn { format: broken.into(), ..Default::default() }),
    ] {
        assert_eq!(check(&def).unwrap_err(), message);
        assert_eq!(rows(&prj, &idx, &def).unwrap_err(), message);
    }
}
