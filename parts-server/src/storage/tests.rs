use super::*;
use openecraft_parts::api::HISTORY_KEEP;
use openecraft_parts::portal::{Lifecycle, Role, SubmissionKind, User};

pub(crate) fn temp_file(name: &str) -> std::path::PathBuf {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    std::env::temp_dir().join(format!("openecraft-test-{}-{nanos}", std::process::id())).join(name)
}

fn part(number: &str) -> Part {
    Part { number: number.into(), description: format!("Test {number}"), ..Default::default() }
}

/// The same store rules on both backends.
fn stores() -> Vec<Store> {
    vec![
        Store::with_backend(Box::new(JsonBackend::in_memory()), default_catalog()).unwrap(),
        Store::with_backend(Box::new(SqliteBackend::in_memory().unwrap()), default_catalog()).unwrap(),
    ]
}

#[test]
fn new_stores_are_seeded() {
    for store in stores() {
        assert_eq!(store.revision, 1);
        assert_eq!(store.count().unwrap(), default_catalog().len());
        assert!(store.list(&PartQuery::default()).unwrap().1.iter().all(|p| p.revision == 1 && p.modified > 0));
    }
}

#[test]
fn changes_get_revisions_and_history() {
    for mut store in stores() {
        let stored = store.put_parts("alice", vec![part("TEST.1")]).unwrap();
        assert_eq!((stored[0].0.revision, stored[0].1), (2, true));
        assert_eq!(store.revision, 2);
        // Unchanged parts are not stored again.
        let same = store.put_parts("bob", vec![part("TEST.1")]).unwrap();
        assert_eq!((same[0].0.revision, same[0].1), (2, false));
        assert_eq!(store.revision, 2);
        let changed = Part { description: "changed".into(), ..part("TEST.1") };
        store.put_parts("bob", vec![changed]).unwrap();
        assert!(store.delete("carol", "TEST.1").unwrap());
        assert!(!store.delete("carol", "TEST.1").unwrap());
        assert_eq!(store.revision, 4);

        let history = store.history("TEST.1").unwrap();
        let summary: Vec<(u64, &str, ChangeKind)> = history.iter().map(|h| (h.revision, h.user.as_str(), h.change)).collect();
        assert_eq!(summary, [(4, "carol", ChangeKind::Deleted), (3, "bob", ChangeKind::Changed), (2, "alice", ChangeKind::Created)]);
        assert_eq!(store.history_part("TEST.1", 2).unwrap().unwrap().description, "Test TEST.1");
        assert_eq!(store.history_part("TEST.1", 4).unwrap().unwrap().description, "changed");
        assert!(store.history_part("TEST.1", 9).unwrap().is_none());
    }
}

#[test]
fn history_is_limited() {
    for mut store in stores() {
        for i in 0..HISTORY_KEEP + 5 {
            store.put_parts("u", vec![Part { note: i.to_string(), ..part("TEST.1") }]).unwrap();
        }
        let history = store.history("TEST.1").unwrap();
        assert_eq!(history.len(), HISTORY_KEEP);
        assert_eq!(history[0].revision, store.revision);
    }
}

#[test]
fn import_with_duplicates_is_one_revision() {
    for mut store in stores() {
        let parts = vec![part("A"), part("B"), Part { note: "second".into(), ..part("A") }];
        let out = store.put_parts("u", parts).unwrap();
        assert_eq!(out.len(), 3);
        assert_eq!(store.revision, 2);
        assert_eq!(store.get("A").unwrap().unwrap().note, "second");
        assert_eq!(store.count().unwrap(), default_catalog().len() + 2);
    }
}

#[test]
fn search_uses_the_shared_query() {
    for mut store in stores() {
        let p = Part { manufacturer: "ACME".into(), voltage: "24 V".into(), catalog: "acme_2026".into(), ..part("ACME.1") };
        store.put_parts("u", vec![p, Part { lifecycle: Lifecycle::Discontinued, ..part("ACME.2") }]).unwrap();
        let q = PartQuery { q: Some("acme_2026".into()), ..Default::default() };
        let r = store.search(&q).unwrap();
        assert_eq!(r.total, 1);
        assert_eq!(r.facet("Voltage").unwrap().values[0].value, "24 V");
        let q = PartQuery { numbers: vec!["ACME.2".into(), "GEN.CT-9A-24DC".into()], brief: true, ..Default::default() };
        let r = store.search(&q).unwrap();
        assert_eq!(r.total, 2);
        assert!(r.parts.iter().all(|p| p.model_3d.is_none()));
        // Words with LIKE wildcards are looked up literally.
        assert_eq!(store.list(&PartQuery { q: Some("%".into()), ..Default::default() }).unwrap().0, 0);
        assert_eq!(store.list(&PartQuery { q: Some("acme_".into()), ..Default::default() }).unwrap().0, 1);
    }
}

#[test]
fn models_are_kept_with_the_part() {
    for mut store in stores() {
        let full = default_catalog().into_iter().find(|p| p.model_3d.is_some() || p.model_2d.is_some()).expect("catalog part with a model");
        let got = store.get(&full.number).unwrap().unwrap();
        assert_eq!(content(&got), content(&full));
        let listed = store.list(&PartQuery { numbers: vec![full.number.clone()], ..Default::default() }).unwrap().1;
        assert_eq!(content(&listed[0]), content(&full));
        store.put_parts("u", vec![Part { model_3d: None, model_2d: None, ..full.clone() }]).unwrap();
        assert!(store.get(&full.number).unwrap().unwrap().model_3d.is_none());
    }
}

#[test]
fn dashboard_reads_the_parts_one_at_a_time() {
    for mut store in stores() {
        // One change, stored out of number order: the latest changes list it by number.
        store.put_parts("u", vec![part("TEST.9"), part("TEST.10"), Part { manufacturer: "ACME".into(), ..part("TEST.1") }]).unwrap();
        let all = store.list(&PartQuery::default()).unwrap().1;
        assert!(all.iter().any(|p| p.model_2d.as_ref().is_some_and(|m| !m.prims.is_empty())));
        let now = 1_794_268_800;
        let d = store.dashboard(now).unwrap();
        assert_eq!(d, openecraft_parts::dashboard::dashboard(&all, now));
        assert!(d.coverage.model_2d > 0);
        assert_eq!(d.recent.iter().take(3).map(|p| p.number.as_str()).collect::<Vec<_>>(), ["TEST.1", "TEST.9", "TEST.10"]);
    }
}

#[test]
fn eplan_variants_round_trip_without_other_models() {
    for mut store in stores() {
        let mut full = part("BEC.EK1100");
        full.eplan_variants.push(serde_json::json!({"symbol":{"key":"user:ema:EK1100:1:0","coordinate":3.713_567_972_183_227_5_f64}}).into());
        store.put_parts("u",vec![full.clone()]).unwrap();
        assert_eq!(store.get(&full.number).unwrap().unwrap().eplan_variants,full.eplan_variants);
        assert!(brief(&full).eplan_variants.is_empty());
    }
}

#[test]
fn models_are_read_at_once_and_one_unreadable_model_is_left_out() {
    let full = default_catalog().into_iter().find(|p| p.model_3d.is_some()).unwrap();
    let mut with_variants = full.clone();
    with_variants.eplan_variants.push(serde_json::json!({ "symbol": "S" }).into());
    let (data, models) = split_models(&with_variants);
    let text = serde_json::to_string(&models).unwrap();
    assert_eq!(content(&join_models(data.clone(), Some(&text))), content(&with_variants));
    // As earlier versions wrote them: every key, null for a missing model.
    let old = serde_json::json!({ "model_2d": full.model_2d, "model_3d": full.model_3d, "connection_points": full.connection_points, "eplan_variants": [{ "symbol": "S" }] });
    assert_eq!(content(&join_models(data.clone(), Some(&old.to_string()))), content(&with_variants));
    let broken = serde_json::json!({ "model_3d": "not a mesh", "eplan_variants": [{ "symbol": "S" }] });
    let got = join_models(data, Some(&broken.to_string()));
    assert!(got.model_3d.is_none());
    assert_eq!(got.eplan_variants, with_variants.eplan_variants);
}

#[test]
fn catalogs_count_their_parts() {
    for mut store in stores() {
        let c = Catalog { id: "acme".into(), name: "ACME".into(), manufacturer: "ACME".into(), version: "1".into(), ..Default::default() };
        let stored = store.put_catalog(c).unwrap();
        assert!(stored.modified > 0);
        store.put_parts("u", vec![Part { catalog: "ACME".into(), ..part("A") }, Part { catalog: "acme".into(), ..part("B") }]).unwrap();
        assert_eq!(store.catalog("Acme").unwrap().unwrap().parts, 2);
        let rev = store.revision;
        store.delete_catalog("ACME").unwrap();
        assert!(store.catalogs().unwrap().is_empty());
        assert_eq!(store.revision, rev + 1);
    }
}

#[test]
fn accounts_sessions_and_favorites() {
    for mut store in stores() {
        let mut account = Account { user: User { name: "ann".into(), role: Role::Editor, manufacturer: String::new(), ..Default::default() }, ..Default::default() };
        let token = account.start_session();
        let rev = store.revision;
        store.put_account(account).unwrap();
        assert_eq!(store.revision, rev, "accounts do not change the parts revision");
        assert_eq!(store.session(&token).unwrap().user.name, "ann");
        assert!(store.account("ANN").is_some());
        store.set_favorites("ann", vec!["A".into(), "B".into()]).unwrap();
        assert_eq!(store.favorites("ann").unwrap(), ["A", "B"]);
        assert!(store.favorites("bob").unwrap().is_empty());
        store.delete_account("ann").unwrap();
        assert!(store.session(&token).is_none());
        assert!(store.favorites("ann").unwrap().is_empty());
    }
}

#[test]
fn attachments_store_files() {
    for mut store in stores() {
        store.put_parts("u", vec![part("A")]).unwrap();
        let p = store.attach("u", "A", "sheet.pdf", None, b"%PDF-1".to_vec()).unwrap().unwrap();
        assert_eq!(p.attachments.len(), 1);
        let a = p.attachments[0].clone();
        assert_eq!((a.name.as_str(), a.kind, a.size), ("sheet.pdf", AttachmentKind::Datasheet, 6));
        assert_eq!(store.file(&a.id).unwrap().unwrap().data, b"%PDF-1");
        // Same name: replaced.
        let p = store.attach("u", "A", "sheet.pdf", Some(AttachmentKind::Manual), b"%PDF-2".to_vec()).unwrap().unwrap();
        assert_eq!(p.attachments.len(), 1);
        assert_eq!(p.attachments[0].kind, AttachmentKind::Manual);
        assert!(store.attach("u", "NOPE", "x.pdf", None, vec![1]).unwrap().is_none());
        let p = store.detach("u", "A", &p.attachments[0].id).unwrap().unwrap();
        assert!(p.attachments.is_empty());
        assert!(store.detach("u", "A", "unknown").unwrap().is_none());
        // Files of older versions stay available.
        assert!(store.file(&a.id).unwrap().is_some());
        assert!(store.file("unknown").unwrap().is_none());
        assert_eq!(store.history("A").unwrap().len(), 4);
    }
}

#[test]
fn files_are_removed_when_nothing_refers_to_them() {
    for mut store in stores() {
        store.put_parts("u", vec![part("A"), part("B")]).unwrap();
        let a = store.attach("u", "A", "a.pdf", None, b"only A".to_vec()).unwrap().unwrap().attachments[0].clone();
        // Same content with two parts: one file.
        let shared = store.attach("u", "A", "s.pdf", None, b"shared".to_vec()).unwrap().unwrap().attachments[1].id.clone();
        store.attach("u", "B", "s.pdf", None, b"shared".to_vec()).unwrap();
        store.detach("u", "A", &a.id).unwrap();
        // Older versions of A in the history still need the file.
        assert!(store.file(&a.id).unwrap().is_some());
        for i in 0..HISTORY_KEEP {
            let mut p = store.get("A").unwrap().unwrap();
            p.note = i.to_string();
            store.put_parts("u", vec![p]).unwrap();
        }
        assert!(store.file(&a.id).unwrap().is_none(), "no version of A uses the file any more");
        // B still uses the shared file after A drops it.
        let mut p = store.get("A").unwrap().unwrap();
        p.attachments.clear();
        store.put_parts("u", vec![p]).unwrap();
        assert!(store.file(&shared).unwrap().is_some());
        assert_eq!(store.collect_garbage().unwrap(), 0);
    }
}

/// A backend that counts the searches for unused files.
struct Counting(JsonBackend, std::sync::Arc<std::sync::atomic::AtomicUsize>);

impl Backend for Counting {
    fn kind(&self) -> &'static str {
        self.0.kind()
    }
    fn revision(&self) -> u64 {
        self.0.revision()
    }
    fn count(&self) -> io::Result<usize> {
        self.0.count()
    }
    fn candidates(&self, words: &[String], numbers: &[String], brief: bool) -> io::Result<Vec<Part>> {
        self.0.candidates(words, numbers, brief)
    }
    fn part(&self, number: &str) -> io::Result<Option<Part>> {
        self.0.part(number)
    }
    fn catalog_counts(&self) -> io::Result<HashMap<String, usize>> {
        self.0.catalog_counts()
    }
    fn catalogs(&self) -> io::Result<Vec<Catalog>> {
        self.0.catalogs()
    }
    fn accounts(&self) -> io::Result<Vec<Account>> {
        self.0.accounts()
    }
    fn history(&self, number: &str) -> io::Result<Vec<Snapshot>> {
        self.0.history(number)
    }
    fn favorites(&self, user: &str) -> io::Result<Vec<String>> {
        self.0.favorites(user)
    }
    fn library(&self, name: &str) -> io::Result<Option<String>> {
        self.0.library(name)
    }
    fn submissions(&self) -> io::Result<Vec<Submission>> {
        self.0.submissions()
    }
    fn file(&self, id: &str) -> io::Result<Option<StoredFile>> {
        self.0.file(id)
    }
    fn file_ids(&self) -> io::Result<Vec<String>> {
        self.0.file_ids()
    }
    fn unused_files(&self, ids: &[String]) -> io::Result<Vec<String>> {
        self.1.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.0.unused_files(ids)
    }
    fn commit(&mut self, change: Change) -> io::Result<()> {
        self.0.commit(change)
    }
    fn trim_history(&mut self, limit: HistoryLimit) -> io::Result<Trimmed> {
        self.0.trim_history(limit)
    }
}

#[test]
fn files_the_new_version_keeps_are_not_searched_for() {
    let searches = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let mut store = Store::with_backend(Box::new(Counting(JsonBackend::in_memory(), searches.clone())), Vec::new()).unwrap();
    let count = || searches.load(std::sync::atomic::Ordering::Relaxed);
    store.put_parts("u", vec![part("A")]).unwrap();
    let a = store.attach("u", "A", "a.pdf", None, b"a".to_vec()).unwrap().unwrap();
    store.attach("u", "A", "b.ema", None, b"b".to_vec()).unwrap();
    // Imported again with its files: nothing is searched for.
    let mut again = store.get("A").unwrap().unwrap();
    again.description = "Changed".into();
    store.put_parts("u", vec![again]).unwrap();
    assert_eq!(count(), 0);
    // A file the part drops is still searched for (its history keeps it).
    store.detach("u", "A", &a.attachments[0].id).unwrap();
    assert_eq!(count(), 1);
    assert!(store.file(&a.attachments[0].id).unwrap().is_some());
}

#[test]
fn garbage_collection_removes_left_over_files() {
    for mut store in stores() {
        store.put_parts("u", vec![part("A")]).unwrap();
        let used = store.attach("u", "A", "a.pdf", None, b"used".to_vec()).unwrap().unwrap().attachments[0].id.clone();
        let orphan = StoredFile { id: sha256_hex(b"orphan"), name: "o.pdf".into(), data: b"orphan".to_vec() };
        store.backend.commit(Change { revision: store.revision, files: vec![orphan.clone()], ..Default::default() }).unwrap();
        assert!(store.file(&orphan.id).unwrap().is_some());
        assert_eq!(store.collect_garbage().unwrap(), 1);
        assert!(store.file(&orphan.id).unwrap().is_none());
        assert!(store.file(&used).unwrap().is_some());
    }
}

#[test]
fn migrate_copies_everything() {
    let mut store = Store::with_backend(Box::new(JsonBackend::in_memory()), vec![part("A")]).unwrap();
    store.put_catalog(Catalog { id: "c".into(), ..Default::default() }).unwrap();
    store.attach("u", "A", "a.pdf", None, b"data".to_vec()).unwrap();
    let mut account = Account { user: User { name: "ann".into(), ..Default::default() }, ..Default::default() };
    let token = account.start_session();
    store.put_account(account).unwrap();
    store.set_favorites("ann", vec!["A".into()]).unwrap();
    store.put_submission(Submission { id: "s".into(), user: "ann".into(), ..Default::default() }).unwrap();
    let from = store.into_backend();
    let mut to = SqliteBackend::in_memory().unwrap();
    assert_eq!(migrate(from.as_ref(), &mut to).unwrap(), 1);
    let copy = Store::with_backend(Box::new(to), Vec::new()).unwrap();
    assert_eq!(copy.revision, from.revision());
    assert_eq!(copy.get("A").unwrap(), from.part("A").unwrap());
    assert_eq!(copy.history("A").unwrap().len(), 1);
    assert_eq!(copy.catalogs().unwrap().len(), 1);
    assert!(copy.session(&token).is_some());
    assert_eq!(copy.favorites("ann").unwrap(), ["A"]);
    assert_eq!(copy.submissions().unwrap().len(), 1);
    let id = &copy.get("A").unwrap().unwrap().attachments[0].id;
    assert_eq!(copy.file(id).unwrap().unwrap().data, b"data");
}

#[test]
fn storage_kind_from_the_file_name() {
    let p = std::path::Path::new;
    assert_eq!(StorageKind::resolve(None, p("db/parts-db.json")), StorageKind::Json);
    assert_eq!(StorageKind::resolve(None, p("parts.JSON")), StorageKind::Json);
    assert_eq!(StorageKind::resolve(None, p("parts-db.sqlite")), StorageKind::Sqlite);
    assert_eq!(StorageKind::resolve(Some(StorageKind::Json), p("parts.db")), StorageKind::Json);
}

fn bundle(version: &str, parts: Vec<Part>) -> Bundle {
    let catalog = Catalog { id: "acme".into(), name: "ACME".into(), manufacturer: "ACME".into(), version: version.into(), ..Default::default() };
    Bundle { parts: parts.into_iter().map(|p| Part { catalog: "acme".into(), ..p }).collect(), catalog, part_links: Vec::new(), logo: None }
}

#[test]
fn catalogs_keep_their_logos() {
    for mut store in stores() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg"/>"#;
        let with_logo = Bundle { logo: Some(svg), ..bundle("1", vec![part("ACME.1")]) };
        store.install(with_logo.clone()).unwrap();
        let logo = store.catalog("acme").unwrap().unwrap().logo.unwrap();
        assert_eq!((logo.name.as_str(), logo.size), ("acme.svg", svg.len() as u64));
        assert_eq!(store.file(&logo.id).unwrap().unwrap().data, svg.as_bytes());
        // Saving the catalog keeps the logo, the clean-up of files too.
        let c = store.put_catalog(Catalog { description: "changed".into(), logo: None, ..store.catalog("acme").unwrap().unwrap() }).unwrap();
        assert_eq!(c.logo.as_ref(), Some(&logo));
        assert_eq!(store.collect_garbage().unwrap(), 0);
        assert!(store.file(&logo.id).unwrap().is_some());

        // An own logo stays when the bundle is installed again; a removed one comes back.
        let png = b"\x89PNG own".to_vec();
        let own = store.set_logo("ACME", Some(("own.png", png.clone()))).unwrap().unwrap().logo.unwrap();
        assert!(store.file(&logo.id).unwrap().is_none(), "the old file is removed");
        store.install(Bundle { catalog: Catalog { version: "2".into(), ..with_logo.catalog.clone() }, ..with_logo.clone() }).unwrap();
        assert_eq!(store.catalog("acme").unwrap().unwrap().logo, Some(own.clone()));
        assert!(store.set_logo("acme", None).unwrap().unwrap().logo.is_none());
        assert!(store.file(&own.id).unwrap().is_none());
        store.install(with_logo).unwrap();
        assert_eq!(store.catalog("acme").unwrap().unwrap().logo.unwrap().id, logo.id);
        assert!(store.set_logo("nope", None).unwrap().is_none());

        // Migrations and backups take the logo along.
        let mut target = SqliteBackend::in_memory().unwrap();
        migrate(store.backend.as_ref(), &mut target).unwrap();
        assert_eq!(target.file(&logo.id).unwrap().unwrap().data, svg.as_bytes());
        // Deleting the catalog deletes its logo.
        store.delete("x", "ACME.1").unwrap();
        store.delete_catalog("acme").unwrap();
        assert!(store.file(&logo.id).unwrap().is_none());
    }
}

#[test]
fn bundled_catalogs_install_and_update() {
    for mut store in stores() {
        let first = bundle("1", vec![part("ACME.1"), part("ACME.2"), part("ACME.3")]);
        assert_eq!(store.install(first.clone()).unwrap(), Installed { added: 3, ..Default::default() });
        assert_eq!(store.catalog("acme").unwrap().unwrap().parts, 3);
        assert_eq!(store.history("ACME.1").unwrap()[0].user, bundled::INSTALLER);
        // Installing again changes nothing.
        let rev = store.revision;
        assert_eq!(store.install(first).unwrap(), Installed::default());
        assert_eq!(store.revision, rev);

        // A user changes one part and deletes another; a part of the example catalog
        // has the number of a bundled part.
        store.put_parts("alice", vec![Part { note: "own".into(), ..store.get("ACME.1").unwrap().unwrap() }]).unwrap();
        store.delete("alice", "ACME.2").unwrap();
        let newer = |p: Part| Part { description: "new".into(), ..p };
        let next = bundle("2", vec![newer(part("ACME.1")), newer(part("ACME.2")), newer(part("ACME.3")), part("ACME.4"), newer(part("GEN.CT-9A-24DC"))]);
        let result = store.install(next).unwrap();
        assert_eq!((result.added, result.updated), (1, 1));
        assert_eq!(result.kept, ["ACME.1", "ACME.2", "GEN.CT-9A-24DC"]);
        assert_eq!(store.get("ACME.1").unwrap().unwrap().note, "own");
        assert!(store.get("ACME.2").unwrap().is_none());
        assert_eq!(store.get("ACME.3").unwrap().unwrap().description, "new");
        assert_ne!(store.get("GEN.CT-9A-24DC").unwrap().unwrap().description, "new");
        assert_eq!(store.catalog("acme").unwrap().unwrap().version, "2");
    }
}

#[test]
fn new_databases_get_the_bundled_catalogs() {
    let path = temp_file("bundled.sqlite");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let store = Store::open(StorageKind::Sqlite, &path).unwrap();
    let bundles = bundled::all().unwrap();
    let count = default_catalog().len() + bundles.iter().map(|b| b.parts.len()).sum::<usize>();
    assert_eq!(store.count().unwrap(), count);
    assert!(bundles.iter().all(|b| store.catalog(&b.catalog.id).unwrap().is_some_and(|c| c.parts == b.parts.len())));
    assert!(bundles.iter().all(|b| store.catalog(&b.catalog.id).unwrap().is_some_and(|c| c.logo.is_some())), "with their logos");
    let rev = store.revision;
    drop(store);
    // Opening it again installs nothing.
    assert_eq!(Store::open(StorageKind::Sqlite, &path).unwrap().revision, rev);
    std::fs::remove_dir_all(path.parent().unwrap()).ok();
}

#[test]
fn libraries_are_stored_by_name() {
    for mut store in stores() {
        let revision = store.revision;
        assert_eq!(store.library("forms").unwrap(), None);
        store.put_library("forms", r#"{"title_blocks":[{"name":"Company"}]}"#.into()).unwrap();
        store.put_library("forms", r#"{"title_blocks":[{"name":"Company 2"}]}"#.into()).unwrap();
        let v: serde_json::Value = serde_json::from_str(&store.library("forms").unwrap().unwrap()).unwrap();
        assert_eq!(v["title_blocks"][0]["name"], "Company 2");
        assert_eq!(store.library("other").unwrap(), None);
        assert_eq!(store.revision, revision, "libraries do not change the parts revision");
    }
    // The JSON file keeps them.
    let path = temp_file("libraries.json");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut store = Store::open(StorageKind::Json, &path).unwrap();
    store.put_library("forms", r#"{"frames":[]}"#.into()).unwrap();
    drop(store);
    let store = Store::open(StorageKind::Json, &path).unwrap();
    assert_eq!(store.library("forms").unwrap().as_deref(), Some(r#"{"frames":[]}"#));
}

#[test]
fn submissions_round_trip() {
    for mut store in stores() {
        let revision = store.revision;
        assert!(store.submissions().unwrap().is_empty());
        let new = Submission {
            id: "s1".into(),
            kind: SubmissionKind::NewPart,
            part: part("TEST.NEW"),
            licence_confirmed: true,
            user: "ann".into(),
            time: 100,
            ..Default::default()
        };
        let removal = Submission { id: "s2".into(), kind: SubmissionKind::Removal, number: "TEST.OLD".into(), reason: "licence".into(), user: "bob".into(), time: 101, ..Default::default() };
        store.put_submission(new.clone()).unwrap();
        store.put_submission(removal.clone()).unwrap();
        // Replacing by id keeps one entry.
        store.put_submission(Submission { id: "s2".into(), reason: "another reason".into(), ..removal }).unwrap();
        assert_eq!(store.submissions().unwrap(), [new.clone(), Submission { id: "s2".into(), kind: SubmissionKind::Removal, number: "TEST.OLD".into(), reason: "another reason".into(), user: "bob".into(), time: 101, ..Default::default() }]);
        assert_eq!(store.revision, revision, "submissions do not change the parts revision");
        assert!(store.delete_submission("s1").unwrap());
        assert!(!store.delete_submission("s1").unwrap());
        let after = store.submissions().unwrap();
        assert_eq!(after.len(), 1);
        assert_eq!(after[0].id, "s2");
    }
    // The JSON file keeps them.
    let path = temp_file("submissions.json");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut store = Store::open(StorageKind::Json, &path).unwrap();
    store.put_submission(Submission { id: "s".into(), user: "ann".into(), ..Default::default() }).unwrap();
    drop(store);
    let store = Store::open(StorageKind::Json, &path).unwrap();
    assert_eq!(store.submissions().unwrap().len(), 1);
    std::fs::remove_dir_all(path.parent().unwrap()).ok();
}

#[test]
fn history_limits_by_number_and_age() {
    let limit = HistoryLimit::new(HistoryRetention { keep: 0, max_age_days: Some(2) }, 10 * 86_400);
    assert_eq!(limit, HistoryLimit { keep: 1, before: Some(8 * 86_400) }, "at least one entry is kept");
    let limit = HistoryLimit { keep: 3, before: Some(100) };
    assert!(!limit.removes(0, 0), "the newest entry stays, however old");
    assert!(limit.removes(1, 99) && !limit.removes(1, 100));
    assert!(limit.removes(3, 500) && !limit.removes(2, 500));
    assert!(HistoryLimit::default().is_none() && !HistoryLimit::default().removes(1_000_000, 0));
}

#[test]
fn a_part_removed_on_request_keeps_only_who_when_and_why() {
    for mut store in stores() {
        store.put_parts("alice", vec![part("TEST.1"), part("TEST.2")]).unwrap();
        let file = store.attach("alice", "TEST.1", "a.pdf", None, b"pdf".to_vec()).unwrap().unwrap().attachments[0].id.clone();
        assert!(store.remove("root", "TEST.1", "licence expired").unwrap());
        assert!(!store.remove("root", "TEST.1", "again").unwrap(), "it is gone already");
        assert!(store.get("TEST.1").unwrap().is_none());
        assert!(store.removed("TEST.1").unwrap() && !store.removed("TEST.2").unwrap());
        let history = store.history("TEST.1").unwrap();
        assert_eq!(history.len(), 1);
        assert_eq!((history[0].user.as_str(), history[0].change, history[0].reason.as_str()), ("root", ChangeKind::Removed, "licence expired"));
        assert!(history[0].time > 0);
        assert!(store.history_part("TEST.1", history[0].revision).unwrap().is_none());
        assert!(store.file(&file).unwrap().is_none(), "no version needs its file");
        assert_eq!(store.history("TEST.2").unwrap().len(), 1);
        // Added again it has a history of its own; a plain deletion keeps the older versions.
        store.put_parts("bob", vec![part("TEST.1")]).unwrap();
        assert!(!store.removed("TEST.1").unwrap());
        store.delete("bob", "TEST.1").unwrap();
        assert!(!store.removed("TEST.1").unwrap());
        assert!(store.history_part("TEST.1", store.revision).unwrap().is_some());
    }
}

#[test]
fn history_keeps_the_configured_number() {
    for mut store in stores() {
        store.set_retention(HistoryRetention { keep: 3, max_age_days: None });
        for i in 0..6 {
            store.put_parts("u", vec![Part { note: i.to_string(), ..part("TEST.1") }]).unwrap();
        }
        store.put_parts("u", vec![part("TEST.2")]).unwrap();
        let history = store.history("TEST.1").unwrap();
        assert_eq!(history.iter().map(|h| h.revision).collect::<Vec<_>>(), [7, 6, 5]);
        assert_eq!(store.history("TEST.2").unwrap().len(), 1);
    }
}

#[test]
fn trimming_applies_a_lower_limit_to_all_parts() {
    for mut store in stores() {
        for i in 0..5 {
            store.put_parts("u", vec![Part { note: i.to_string(), ..part("A") }, Part { note: i.to_string(), ..part("B") }]).unwrap();
        }
        store.put_parts("u", vec![part("C")]).unwrap();
        assert_eq!(store.trim_history(HistoryRetention { keep: 2, max_age_days: None }).unwrap(), (6, 0));
        assert_eq!(store.history("A").unwrap().len(), 2);
        assert_eq!(store.history("B").unwrap()[0].revision, 6);
        assert_eq!(store.history("C").unwrap().len(), 1);
        // Nothing left to remove; an age of 0 days keeps the newest entry of each part.
        assert_eq!(store.trim_history(HistoryRetention { keep: 2, max_age_days: None }).unwrap(), (0, 0));
        let now = HistoryRetention { keep: 20, max_age_days: Some(0) };
        assert_eq!(HistoryLimit::new(now, 1000).before, Some(1000));
    }
}

#[test]
fn trimming_by_age_keeps_the_newest_entry() {
    for store in stores() {
        let mut backend = store.into_backend();
        let snapshot = |number: &str, time: u64, file: &str| {
            let attachments = vec![Attachment { id: file.into(), ..Default::default() }];
            Snapshot { number: number.into(), entry: HistoryEntry { revision: time, time, ..Default::default() }, part: Some(Part { attachments, ..part(number) }) }
        };
        let history = vec![snapshot("A", 100, "f1"), snapshot("B", 100, "f2"), snapshot("A", 200, "f3"), snapshot("A", 300, "f4")];
        backend.commit(Change { revision: 2, history, ..Default::default() }).unwrap();
        let trimmed = backend.trim_history(HistoryLimit { keep: usize::MAX, before: Some(250) }).unwrap();
        let mut files = trimmed.files.clone();
        files.sort();
        assert_eq!((trimmed.entries, files), (2, vec!["f1".to_string(), "f3".to_string()]));
        assert_eq!(backend.history("A").unwrap().iter().map(|s| s.entry.time).collect::<Vec<_>>(), [300]);
        assert_eq!(backend.history("B").unwrap().len(), 1, "the only entry of B stays");
    }
}

#[test]
fn trimming_removes_the_files_only_old_versions_used() {
    for mut store in stores() {
        store.put_parts("u", vec![part("A")]).unwrap();
        let id = store.attach("u", "A", "a.pdf", None, b"old".to_vec()).unwrap().unwrap().attachments[0].id.clone();
        store.detach("u", "A", &id).unwrap();
        assert!(store.file(&id).unwrap().is_some());
        assert_eq!(store.trim_history(HistoryRetention { keep: 1, max_age_days: None }).unwrap(), (2, 1));
        assert!(store.file(&id).unwrap().is_none());
        assert_eq!(store.history("A").unwrap().len(), 1);
    }
}

/// Searches and lists over the in-memory index give what the whole parts give.
#[test]
fn the_search_index_answers_like_the_whole_parts() {
    let parts = || {
        vec![
            Part { manufacturer: "Acme".into(), description: "Relay 24 V".into(), group: "Relays".into(), voltage: "24 V".into(), tech_data: "Poles: 2\nWidth: 6 mm".into(), price: 3.0, ..part("B-10") },
            Part { manufacturer: "Beta".into(), description: "Contactor".into(), group: "Contactors".into(), voltage: "230 V".into(), tech_data: "Poles: 3".into(), price: 1.0, ..part("B-9") },
            Part { manufacturer: "acme".into(), description: "relay 230 V".into(), group: "Relays".into(), voltage: "230 V".into(), lifecycle: Lifecycle::PhaseOut, ..part("A-1") },
            Part { manufacturer: "Gamma".into(), description: "Fuse".into(), note: "only in the note: relay".into(), ..part("C-1") },
        ]
    };
    let queries = |revision: u64| {
        vec![
            PartQuery::default(),
            PartQuery { q: Some("relay".into()), ..Default::default() },
            PartQuery { q: Some("ACME relay".into()), brief: true, ..Default::default() },
            PartQuery { manufacturer: Some("ACME".into()), sort: openecraft_parts::portal::Sort::Description, descending: true, ..Default::default() },
            PartQuery { attributes: vec![("voltage".into(), "230 v".into())], ..Default::default() },
            PartQuery { attributes: vec![("Poles".into(), "2".into())], group: Some("relays".into()), ..Default::default() },
            PartQuery { lifecycle: Some(Lifecycle::PhaseOut), ..Default::default() },
            PartQuery { sort: openecraft_parts::portal::Sort::Price, offset: Some(1), limit: Some(2), brief: true, ..Default::default() },
            // A limit lists from the index (pages read in batches, with their models
            // unless brief); without one a list scans the database.
            PartQuery { q: Some("relay".into()), limit: Some(50), ..Default::default() },
            PartQuery { manufacturer: Some("ACME".into()), offset: Some(1), limit: Some(1), ..Default::default() },
            PartQuery { changed_since: Some(revision.saturating_sub(1)), ..Default::default() },
            PartQuery { numbers: vec!["B-9".into(), "nope".into()], ..Default::default() },
        ]
    };
    // Kept in memory (the default) and built for each request (`search_index = false`).
    for (mut store, keep) in stores().into_iter().map(|s| (s, true)).chain(stores().into_iter().map(|s| (s, false))) {
        store.set_search_index(keep);
        let check = |store: &Store| {
            let all = store.all_parts().unwrap();
            for q in queries(store.revision) {
                assert_eq!(store.search(&q).unwrap(), q.search(&all, store.revision), "{q:?}");
                assert_eq!(store.list(&q).unwrap(), q.apply(&all), "{q:?}");
            }
        };
        store.warm_up().unwrap();
        store.put_parts("u", parts()).unwrap();
        check(&store);
        store.put_parts("u", vec![Part { manufacturer: "Delta".into(), description: "Relay socket".into(), ..part("B-9") }]).unwrap();
        assert!(store.delete("u", "A-1").unwrap());
        check(&store);
        assert_eq!(store.search(&PartQuery { manufacturer: Some("delta".into()), ..Default::default() }).unwrap().total, 1);
    }
}

/// Accessories found in the search index are those found among the whole parts, and
/// stay current when a part's lists change.
#[test]
fn accessories_from_the_index_match_the_whole_parts() {
    for (mut store, keep) in stores().into_iter().map(|s| (s, true)).chain(stores().into_iter().map(|s| (s, false))) {
        store.set_search_index(keep);
        store
            .put_parts(
                "test",
                vec![
                    Part { accessories: vec!["ACC-2".into(), "ACC-1".into()], ..part("MAIN") },
                    part("ACC-1"),
                    part("ACC-2"),
                    Part { fits: vec!["MAIN".into(), "OTHER".into()], ..part("ACC-3") },
                    Part { accessories: vec!["ACC-3".into()], ..part("OTHER") },
                ],
            )
            .unwrap();
        let check = |store: &Store| {
            let all = store.all().unwrap();
            for number in ["MAIN", "ACC-1", "ACC-3", "OTHER", "B-1"] {
                let Some(p) = store.get(number).unwrap() else { continue };
                assert_eq!(store.accessories(&p).unwrap(), Accessories::of(&all, &p), "{number}");
            }
        };
        check(&store);
        assert_eq!(
            store.accessories(&store.get("MAIN").unwrap().unwrap()).unwrap().accessories.iter().map(|p| p.number.as_str()).collect::<Vec<_>>(),
            ["ACC-2", "ACC-1", "ACC-3"]
        );
        store.put_parts("test", vec![Part { fits: vec![], ..part("ACC-3") }]).unwrap();
        check(&store);
        assert_eq!(store.accessories(&store.get("MAIN").unwrap().unwrap()).unwrap().accessories.len(), 2, "the index followed the change");
    }
}

/// Parts with and without models, files, datasheets and dimensions.
pub(crate) fn dashboard_parts() -> Vec<Part> {
    use openecraft_parts::portal::{Attachment, AttachmentKind};
    use openecraft_parts::{Mesh3d, Model2d};
    let line = openecraft_parts::Prim2d::Line { a: [0.0, 0.0], b: [1.0, 1.0] };
    let front = Some(Model2d { width: 10.0, height: 20.0, prims: vec![line] }.into());
    let mesh = Some(Mesh3d { vertices: vec![[0.0; 3]; 3], triangles: vec![[0, 1, 2]], colors: vec![] }.into());
    let file = |kind, size| Attachment { id: format!("{size}"), name: "f".into(), kind, size };
    vec![
        Part { model_2d: front.clone(), manufacturer: "Acme".into(), width: 6.0, height: 45.0, price: 2.0, ..part("D-1") },
        Part { model_3d: mesh.clone(), attachments: vec![file(AttachmentKind::Datasheet, 100)], ..part("D-2") },
        Part { model_2d: front, model_3d: mesh, datasheet: "https://example.com/d3.pdf".into(), ..part("D-3") },
        Part { model_2d: Some(Model2d::default().into()), attachments: vec![file(AttachmentKind::Image, 50), file(AttachmentKind::Other, 7)], ..part("D-4") },
        // A datasheet only as a link.
        Part { links: vec![openecraft_parts::PartLink { kind: openecraft_parts::LinkKind::Datasheet, url: "https://example.com/d5.pdf".into(), title: String::new() }], ..part("D-5") },
    ]
}

/// The dashboard counted in the search index equals the dashboard of the whole parts,
/// also after parts change or are deleted.
#[test]
fn the_dashboard_from_the_index_matches_the_whole_parts() {
    for mut store in stores() {
        let figures = |store: &Store| {
            let d = store.dashboard(now()).unwrap();
            (d.coverage.model_2d, d.coverage.model_3d, d.coverage.datasheet, d.files, d.coverage.links)
        };
        let (m2, m3, ds, files, links) = figures(&store);
        store.put_parts("test", dashboard_parts()).unwrap();
        let check = |store: &Store| {
            let whole = openecraft_parts::dashboard::dashboard(&store.all().unwrap(), now());
            assert_eq!(store.dashboard(now()).unwrap(), whole);
        };
        check(&store);
        assert_eq!(figures(&store), (m2 + 2, m3 + 2, ds + 3, files + 3, links + 1), "an empty front view is no model, a datasheet link is a datasheet");
        store.put_parts("test", vec![Part { model_3d: None, ..store.get("D-3").unwrap().unwrap() }]).unwrap();
        store.delete("test", "D-2").unwrap();
        check(&store);
        assert_eq!(figures(&store).1, m3, "the index followed the changes");
    }
}

/// The yes/no filters (3D model, datasheet, …) give in lists and in searches over a
/// few numbers (favorites) what they give over the whole parts; lists with a limit
/// take them from the search index.
#[test]
fn the_yes_filters_work_in_lists_and_on_favorites() {
    use openecraft_parts::portal::{HAS_2D, HAS_3D, HAS_DATASHEET, HAS_MACRO, YES};
    let numbers: Vec<String> = ["D-1", "D-2", "D-3", "D-5"].map(String::from).to_vec();
    for keep in [true, false] {
        for mut store in stores() {
            store.set_search_index(keep);
            let mut parts = dashboard_parts();
            parts.push(Part { eplan_macro: r"$(MD_MACROS)\Acme\D-6.ema".into(), ..part("D-6") });
            store.put_parts("test", parts).unwrap();
            let all = store.all().unwrap();
            let with_macro = PartQuery { attributes: vec![(HAS_MACRO.into(), YES.into())], limit: Some(10), ..Default::default() };
            let queries = [
                PartQuery { attributes: vec![(HAS_3D.into(), YES.into())], ..Default::default() },
                PartQuery { attributes: vec![(HAS_DATASHEET.into(), YES.into())], brief: true, ..Default::default() },
                PartQuery { attributes: vec![(HAS_3D.into(), YES.into())], numbers: numbers.clone(), brief: true, ..Default::default() },
                PartQuery { numbers: numbers.clone(), brief: true, ..Default::default() },
                PartQuery { attributes: vec![(HAS_2D.into(), YES.into())], limit: Some(10), brief: true, ..Default::default() },
                with_macro.clone(),
            ];
            for q in queries {
                assert_eq!(store.list(&q).unwrap(), q.apply(&all), "{q:?}");
                assert_eq!(store.search(&q).unwrap(), q.search(&all, store.revision), "{q:?}");
            }
            assert!(store.list(&with_macro).unwrap().1.iter().any(|p| p.number == "D-6"), "the macro is noted in the index");
            let favorites = PartQuery { numbers: numbers.clone(), brief: true, ..Default::default() };
            let r = store.search(&favorites).unwrap();
            assert!(r.attributes.iter().any(|f| f.name == HAS_3D), "the 3D model facet among favorites");
        }
    }
}

#[test]
fn light_distributions_are_stored_with_the_models() {
    let full = Part { photometry: Some(Photometry::beam(600.0, 4.0).into()), ..part("LAMP.1") };
    let (data, models) = split_models(&full);
    assert!(data.photometry.is_none());
    let text = serde_json::to_string(&models).unwrap();
    assert_eq!(content(&join_models(data.clone(), Some(&text))), content(&full));
    // Models stored before parts had a light distribution, and one this version cannot read.
    assert!(join_models(data.clone(), Some(r#"{"model_2d":null,"model_3d":null}"#)).photometry.is_none());
    assert!(join_models(data, Some(r#"{"photometry":"dark"}"#)).photometry.is_none());
    // A part without one stores no key for it.
    let plain = Part { connection_points: full.connection_points.clone(), eplan_variants: vec![serde_json::json!({ "symbol": "S" }).into()], ..part("PLAIN.1") };
    assert!(!serde_json::to_string(&split_models(&plain).1).unwrap().contains("photometry"));
    for mut store in stores() {
        store.put_parts("u", vec![full.clone()]).unwrap();
        assert_eq!(store.get("LAMP.1").unwrap().unwrap().photometry, full.photometry);
        let brief = PartQuery { numbers: vec!["LAMP.1".into()], brief: true, ..Default::default() };
        assert!(store.search(&brief).unwrap().parts[0].photometry.is_none());
    }
}
