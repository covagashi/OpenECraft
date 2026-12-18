use super::*;
use crate::sample::demo_project;

/// The demo as reading its files gives it: normalised.
fn normalised() -> Project {
    let mut prj = demo_project();
    prj.normalize();
    prj
}

#[test]
fn an_index_is_fed_by_its_files() {
    let (page, drawing, data, library) = ("pages/17.json", "pages/17.graphics.json", "data/cables.json", "library/symbol/a.json");
    assert!(Feeds::Pages.fed_by(page) && Feeds::Pages.fed_by(drawing) && Feeds::Pages.fed_by(data) && !Feeds::Pages.fed_by(library));
    assert!(!Feeds::Rest.fed_by(page) && Feeds::Rest.fed_by(data) && Feeds::Rest.fed_by("project.json") && Feeds::Rest.fed_by(library));
    assert!([page, drawing, data, library].iter().all(|rel| Feeds::All.fed_by(rel)));
}

#[test]
fn indexes_are_named_and_versioned_once() {
    let parts: BTreeSet<String> = INDEXES.iter().map(Index::part).collect();
    assert_eq!(parts.len(), INDEXES.len(), "names are unique");
    assert!(parts.iter().all(|part| part.starts_with(PREFIX)));
    assert_eq!(NORMALISED.part(), "index/normalised/1");
}

#[test]
fn a_changed_file_drops_the_indexes_it_feeds_and_unknown_ones() {
    let current = NORMALISED.part();
    let parts: Vec<(&str, &[u8])> = vec![(current.as_str(), b"a"), ("index/normalised/0", b"b"), ("index/unknown/1", b"c")];
    assert_eq!(kept(parts.clone(), &BTreeSet::new()), vec![(current.as_str(), b"a".as_slice())], "only an index of this build at its version");
    assert_eq!(kept(parts, &BTreeSet::from(["pages/3.json".to_string()])), Vec::<(&str, &[u8])>::new(), "every file feeds the normalised one");
}

#[test]
fn a_normalised_project_has_the_index_and_takes_it() {
    let prj = normalised();
    let built = build(&prj);
    assert_eq!(built.len(), 1);
    let bytes = find(&built.iter().map(|(n, b)| (n.as_str(), b.as_slice())).collect::<Vec<_>>(), &NORMALISED).unwrap();
    let mut decoded = prj.clone();
    decoded.next_id = 1;
    assert!(Normalised::take(bytes, &mut decoded));
    assert_eq!(decoded.next_id, prj.next_id, "the counter of ids from the index");
    assert!(decoded == prj);
    // Sections that are not those of the index.
    let mut other = prj.clone();
    other.pages.pop();
    assert!(!Normalised::take(bytes, &mut other));
    assert!(!Normalised::take(b"not an index", &mut prj.clone()));
}

#[test]
fn a_project_normalising_changes_has_no_index() {
    let mut prj = normalised();
    let sym = prj.pages.iter_mut().flat_map(|pg| pg.symbols.iter_mut()).find(|s| !s.pins.is_empty()).unwrap();
    sym.pins.clear();
    assert!(NORMALISED.build(&prj).is_none(), "normalising gives the pins back");
}

/// The index `bytes` read.
fn index(bytes: Option<Vec<u8>>) -> Normalised {
    serde_json::from_slice(&bytes.expect("an index")).unwrap()
}

#[test]
fn the_counter_is_that_of_the_project_as_its_sections_give_it() {
    let prj = normalised();
    let mut low = prj.clone();
    low.next_id = 1;
    assert_eq!(index(NORMALISED.build(&low)).next_id, prj.next_id, "normalising raises the counter");
    // A working copy's counter is not in the sections: they are read for client 0.
    let mut copy = prj.clone();
    copy.use_client(3);
    let id = copy.new_id();
    copy.pages.push(crate::model::Page::new(id, "9", "Added", crate::model::PageKind::Schematic));
    let mut read = copy.clone();
    read.client = 0;
    read.next_id = Project::default().next_id;
    read.normalize();
    assert_eq!(index(NORMALISED.build(&copy)), Normalised::of(&read));
}

#[test]
fn a_taken_index_binds_the_devices_as_normalising_does() {
    let mut prj = normalised();
    let built = NORMALISED.build(&prj).expect("an index");
    // The sections do not hold the references to devices and cables.
    let mut decoded = prj.clone();
    decoded.unbind_devices();
    assert!(decoded.bound_ids().iter().all(|id| *id == 0));
    // Nor the ids of the rows of the device tables: reading them keeps them under pending ids.
    assert!(!decoded.device_tables_agree(), "the demo has rows in its device tables");
    assert!(Normalised::take(&built, &mut decoded));
    assert_eq!(decoded.refs_agree(), (true, true, true, true));
    assert_eq!(decoded.bound_ids(), prj.bound_ids());
    assert!(prj.bound_ids().iter().any(|id| *id != 0), "the demo has bound devices");
    assert!(decoded.device_tables_agree(), "the rows are kept under the ids of their devices");
}

/// Indexes a test adds ([`with_indexes`]): one of the pages, one of the rest.
static ADDED: [Index; 2] = [
    Index { name: "of_pages", version: 1, feeds: Feeds::Pages, build: |prj| Some(prj.pages.len().to_string().into_bytes()) },
    Index { name: "of_rest", version: 1, feeds: Feeds::Rest, build: |prj| Some(prj.info.name.clone().into_bytes()) },
];

#[test]
fn a_changed_file_keeps_the_indexes_it_does_not_feed() {
    with_indexes(&ADDED, || {
        let (pages, rest) = (ADDED[0].part(), ADDED[1].part());
        let parts: Vec<(&str, &[u8])> = vec![(pages.as_str(), b"a"), (rest.as_str(), b"b")];
        let kept_after = |rel: &str| kept(parts.clone(), &BTreeSet::from([rel.to_string()])).into_iter().map(|(part, _)| part).collect::<Vec<_>>();
        assert_eq!(kept_after("pages/3.json"), [rest.as_str()]);
        assert_eq!(kept_after("library/symbol/a.json"), [pages.as_str()]);
        assert_eq!(kept_after("data/structures.json"), Vec::<&str>::new(), "the pages name the rows of the structure by id");
        assert_eq!(build(&normalised()).len(), 3);
    });
    assert_eq!(build(&normalised()).len(), 1, "only within");
}

#[test]
fn the_rows_and_files_the_pages_name_feed_the_indexes_of_the_pages() {
    // A page in its file names the rows of the structure by id and its embedded files by name.
    assert!(Feeds::Pages.fed_by("data/structures.json") && Feeds::Pages.fed_by("documents/0a1b.pdf"));
    assert!(!Feeds::Pages.fed_by("library/symbol/a.json"));
}

#[test]
fn the_index_of_the_folder_feeds_the_indexes_of_the_pages() {
    // It holds the order of the pages and which of them it lists.
    assert!(Feeds::Pages.fed_by("project.json") && Feeds::Rest.fed_by("project.json"));
    assert!(!Feeds::Pages.fed_by("library/project.json"));
}
