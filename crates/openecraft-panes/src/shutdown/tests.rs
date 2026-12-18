use super::*;
use openecraft_core::model::Project;
use openecraft_ui::io::Store;
use std::sync::mpsc;

fn setup(name: &str) -> (Autosave, Session, Store, egui::Context) {
    let dir = std::env::temp_dir().join(format!("openecraft-shutdown-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let store = Store::at(dir.display().to_string());
    let ctx = egui::Context::default();
    let mut autosave = Autosave::start(store.clone(), &ctx, &PartsDb::default());
    let mut project = Project::default();
    project.info.name = "recovery".into();
    let mut session = Session::new(project, None);
    autosave.poll(&mut session, &mut PartsDb::default());
    (autosave, session, store, ctx)
}

fn wait(shutdown: &mut Shutdown) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !shutdown.poll() && shutdown.error.is_none() {
        assert!(std::time::Instant::now() < deadline, "closing worker did not finish");
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert!(shutdown.error.is_none(), "{:?}", shutdown.error);
}

#[test]
fn closing_waits_off_thread_and_restores_the_final_snapshot() {
    let (mut autosave, mut session, store, ctx) = setup("ordered");
    let (release, blocked) = mpsc::channel();
    let old = store.clone();
    autosave.set_pending_for_test(std::thread::spawn(move || {
        blocked.recv().unwrap();
        old.store("project", openecraft_core::archive::pack(&Project::default()).into_bytes());
    }));
    session.prj.test_edit().info.name = "final edits".into();
    let mut parts = PartsDb::default();
    parts.parts.push(openecraft_parts::Part { number: "final part".into(), ..Default::default() });
    let mut macros = MacroLibrary::default();
    macros.macros.push(openecraft_core::macros::Macro { name: "final macro".into(), ..Default::default() });
    let mut closing = Shutdown::start(&mut autosave, &session, &[], &parts, &macros, &ctx);
    assert!(!closing.poll(), "the UI can poll while the old write is blocked");
    assert_eq!(closing.step(), 0);
    release.send(()).unwrap();
    wait(&mut closing);
    let mut next = Autosave::start(store, &ctx, &PartsDb::default());
    let mut restored = Session::new(Project::default(), None);
    let mut restored_parts = PartsDb::default();
    assert!(next.poll(&mut restored, &mut restored_parts));
    assert_eq!(restored.prj.info.name, "final edits");
    assert_eq!(restored_parts, parts);
    let prepared = closing.prepared.as_ref().unwrap();
    assert_eq!(prepared.get_string("project_packed"), Some(String::new()));
    assert_eq!(MacroLibrary::from_json(&prepared.get_string("macros").unwrap()).unwrap(), macros);
}

#[test]
fn failed_store_keeps_the_recovery_fallback_and_macros() {
    let (mut autosave, session, _, ctx) = setup("fallback");
    autosave.use_store_for_test(Store::at("\0invalid-store"));
    let mut closing = Shutdown::start(&mut autosave, &session, &[], &PartsDb::default(), &MacroLibrary::default(), &ctx);
    wait(&mut closing);
    let mut final_storage = Prepared::default();
    closing.prepared.as_ref().unwrap().apply(&mut final_storage);
    let recovered = openecraft_core::archive::unpack(&final_storage.get_string("project_packed").unwrap()).unwrap();
    assert_eq!(recovered.info.name, "recovery");
    assert!(PartsDb::from_json(&final_storage.get_string("parts_db").unwrap()).is_some());
    assert!(MacroLibrary::from_json(&final_storage.get_string("macros").unwrap()).is_ok());
}

#[test]
fn the_close_waits_for_the_last_cache_write_a_moment_only_and_stops_it() {
    let (mut autosave, session, _, ctx) = setup("cache");
    // The share of the folder stopped answering: the write ends only when asked to stop.
    let (stopped, asked) = mpsc::channel();
    let cache: CacheWrite = Box::new(move |stop| {
        while !stop() {
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        stopped.send(()).unwrap();
    });
    let started = std::time::Instant::now();
    let mut closing = Shutdown::start_with(&mut autosave, &session, &PartsDb::default(), &MacroLibrary::default(), &ctx, vec![(std::path::PathBuf::new(), cache)], Box::new(|| false), std::time::Duration::from_millis(50));
    wait(&mut closing);
    assert!(started.elapsed() < std::time::Duration::from_secs(5), "the close waited for the cache");
    asked.recv_timeout(std::time::Duration::from_secs(5)).expect("the write is asked to stop");
    // A write that ends in time is waited for.
    let (mut autosave, session, _, ctx) = setup("cache-done");
    let (wrote, written) = mpsc::channel();
    let cache: CacheWrite = Box::new(move |_| wrote.send(()).unwrap());
    let mut closing = Shutdown::start_with(&mut autosave, &session, &PartsDb::default(), &MacroLibrary::default(), &ctx, vec![(std::path::PathBuf::new(), cache)], Box::new(|| false), std::time::Duration::from_secs(30));
    wait(&mut closing);
    assert!(written.try_recv().is_ok(), "the close ends after the write");
}

/// A session of a new project folder `tag` whose last commit is not in its open cache yet.
fn committed_folder(tag: &str) -> (std::path::PathBuf, Session) {
    use openecraft_core::store::{cache, layout, ProjectFolderStore, ProjectStore as _};
    let dir = std::env::temp_dir().join(format!("openecraft-shutdown-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let manifest = dir.join("plant").join("Plant.oecproj");
    ProjectFolderStore::create(&manifest, &openecraft_core::sample::demo_project()).unwrap();
    let session = layout::with_open_cache(cache::Context::new(b"the closing user", "closing build"), || {
        let loaded = ProjectFolderStore::open(&manifest).unwrap().load().unwrap();
        let mut session = Session::new(Project::default(), None);
        session.replace(loaded.project, Some(manifest.display().to_string()), None);
        session.cache_writer = Some(cache::Writer::held());
        for edit in [" (first)", " (second)"] {
            let page = session.page;
            session.prj.test_edit().pages[page].name.push_str(edit);
            session.commit(true);
            session.fold_now();
        }
        assert!(session.closing_cache_write().is_some(), "the second commit is due");
        session
    });
    (dir, session)
}

#[test]
fn the_close_writes_the_open_caches_of_every_project_window() {
    let (mut autosave, _, _, ctx) = setup("caches");
    let (main_dir, main) = committed_folder("cache-main");
    let (other_dir, other) = committed_folder("cache-other");
    // The writes are made for the user of the test, as the commits were.
    let context = openecraft_core::store::cache::Context::new(b"the closing user", "closing build");
    // The caches the opens wrote are gone: the close writes them anew.
    let file = context.file();
    for dir in [&main_dir, &other_dir] {
        std::fs::remove_dir_all(dir.join("plant").join(openecraft_core::store::cache::DIR)).unwrap();
    }
    let mut closing = openecraft_core::store::layout::with_open_cache(context, || Shutdown::start(&mut autosave, &main, &[&other], &PartsDb::default(), &MacroLibrary::default(), &ctx));
    wait(&mut closing);
    assert_eq!(closing.cache_folders, [main_dir.join("plant"), other_dir.join("plant")]);
    for dir in [&main_dir, &other_dir] {
        assert!(dir.join("plant").join(&file).is_file(), "the cache of {} is written", dir.display());
    }
    let _ = std::fs::remove_dir_all(&main_dir);
    let _ = std::fs::remove_dir_all(&other_dir);
}

#[test]
fn the_close_waits_a_moment_for_the_cache_writes_handed_over_before() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    // A write handed to the writer of the process by a commit or an open is still running:
    // it is over at the third look.
    let (mut autosave, session, _, ctx) = setup("handed");
    let looks = Arc::new(AtomicUsize::new(0));
    let counted = looks.clone();
    let busy: Handed = Box::new(move || counted.fetch_add(1, Ordering::Relaxed) < 2);
    let mut closing = Shutdown::start_with(&mut autosave, &session, &PartsDb::default(), &MacroLibrary::default(), &ctx, Vec::new(), busy, std::time::Duration::from_secs(30));
    wait(&mut closing);
    assert_eq!(looks.load(Ordering::Relaxed), 3, "the close ends after the writes handed over");
    // One that never ends holds the close up a moment only.
    let (mut autosave, session, _, ctx) = setup("handed-stuck");
    let started = std::time::Instant::now();
    let mut closing = Shutdown::start_with(&mut autosave, &session, &PartsDb::default(), &MacroLibrary::default(), &ctx, Vec::new(), Box::new(|| true), std::time::Duration::from_millis(50));
    wait(&mut closing);
    assert!(started.elapsed() < std::time::Duration::from_secs(5), "the close waited for the writer");
}
