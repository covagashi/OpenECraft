use super::*;
use openecraft_base::fsys::{FileSystem, MemoryFs};

#[test]
fn short_names_and_mime_types() {
    assert_eq!(short_name("C:\\models\\part.obj"), "part.obj");
    assert_eq!(short_name("/home/x/front.svg"), "front.svg");
    assert_eq!(short_name("plain.csv"), "plain.csv");
    assert_eq!(mime_type("csv"), "text/csv");
    assert_eq!(mime_type("json"), "application/json");
    assert_eq!(mime_type("igs"), "model/iges");
    assert_eq!(mime_type("x_t"), "model/vnd.parasolid.transmit.text");
    assert_eq!(mime_type("jt"), "application/octet-stream");
    assert_eq!(mime_type("sc"), "application/octet-stream");
}

#[test]
fn random_tokens_differ() {
    let (a, b) = (random_token(), random_token());
    assert_eq!(a.len(), 64);
    assert_ne!(a, b);
}

#[test]
fn loaded_text_is_lossy() {
    let l = Loaded { purpose: (), name: "a".into(), bytes: vec![b'o', b'k', 0xff], folder: None, handle: None };
    assert!(l.text().starts_with("ok"));
}

#[test]
fn a_file_opened_by_path_is_polled() {
    let path = std::env::temp_dir().join(format!("openecraft-ui-open-{}.oec", std::process::id())).display().to_string();
    write_file(&path, b"{}").unwrap();
    let io = FileIo::<()>::default();
    io.open_path(&path, ()).unwrap();
    assert!(io.open_path(&format!("{path}.missing"), ()).is_err());
    let loaded = io.poll().unwrap();
    assert_eq!((loaded.name.as_str(), loaded.bytes.as_slice()), (path.as_str(), b"{}".as_slice()));
    assert!(io.poll().is_none());
    std::fs::remove_file(&path).unwrap();
}

#[test]
fn files_are_found_read_and_written_by_path() {
    let dir = std::env::temp_dir().join(format!("openecraft-ui-files-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    let a = dir.join("a.oec").display().to_string();
    let b = dir.join("sub").join("b.oec").display().to_string();
    write_file(&a, b"1").unwrap();
    write_file(&b, b"2").unwrap();
    write_file(&dir.join("c.txt").display().to_string(), b"3").unwrap();
    let found = files_in(&dir.display().to_string(), |p| p.ends_with(".oec"));
    assert_eq!(found, vec![a.clone(), b]);
    assert_eq!(read_file(&a).unwrap(), b"1");
    assert!(read_file(&dir.join("none").display().to_string()).is_err());
    assert!(has_file_system());
    assert_eq!(mime_type("oecz"), "application/octet-stream");
}

#[test]
fn the_store_keeps_values_by_key() {
    let dir = std::env::temp_dir().join(format!("openecraft-ui-store-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let store = Store::at(dir.display().to_string());
    let ctx = egui::Context::default();
    assert!(!store.works());
    store.store("project", b"one".to_vec());
    store.store("project", b"two".to_vec());
    store.store("parts/db", vec![0, 255]);
    assert!(store.works());
    store.load(&ctx, "project");
    store.load(&ctx, "parts/db");
    store.load(&ctx, "none");
    assert_eq!(store.poll(), Some(("project".into(), Some(b"two".to_vec()))));
    assert_eq!(store.poll(), Some(("parts/db".into(), Some(vec![0, 255]))));
    assert_eq!(store.poll(), Some(("none".into(), None)));
    assert_eq!(store.poll(), None);
    // Another store of the same place sees the values (next start of the app).
    let again = Store::at(dir.display().to_string());
    again.load(&ctx, "project");
    assert_eq!(again.poll().and_then(|(_, v)| v), Some(b"two".to_vec()));
    assert!(data_dir("OpenECraft").ends_with(std::path::Path::new("OpenECraft").join("data")));
}

#[test]
fn a_value_stored_after_another_is_written_only_when_that_one_was() {
    let dir = std::env::temp_dir().join(format!("openecraft-ui-store-after-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let store = Store::at(dir.display().to_string());
    let ctx = egui::Context::default();
    store.store("where", b"old".to_vec());
    // The project cannot be written (the quota): the mark that names it newer is not either.
    std::fs::create_dir_all(dir.join("project").join("blocked")).unwrap();
    store.store("project", b"new".to_vec());
    store.store_after("where", b"new".to_vec(), "project");
    store.load(&ctx, "where");
    assert_eq!(store.poll(), Some(("where".into(), Some(b"old".to_vec()))));
    std::fs::remove_dir_all(dir.join("project")).unwrap();
    store.store("project", b"new".to_vec());
    store.store_after("where", b"new".to_vec(), "project");
    store.load(&ctx, "where");
    assert_eq!(store.poll(), Some(("where".into(), Some(b"new".to_vec()))));
}

#[test]
fn the_print_script_goes_before_the_end_of_the_body() {
    let html = with_print_script("<html><body><p>x</p></body></html>");
    assert!(html.contains("window.print()"));
    assert!(html.find("window.print()").unwrap() < html.find("</body>").unwrap());
    assert!(with_print_script("<p>x</p>").ends_with("</script>"));
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn printing_opens_the_document_with_the_system_opener() {
    let (program, args) = open_command("a&b.html");
    assert_eq!(args.last().map(String::as_str), Some("a&b.html"));
    if cfg!(target_os = "windows") {
        assert_eq!((program, args.len(), args[0].as_str()), ("rundll32", 2, "url.dll,FileProtocolHandler"));
    } else if cfg!(target_os = "macos") {
        assert_eq!((program, args.len()), ("open", 1));
    } else {
        assert_eq!((program, args.len()), ("xdg-open", 1));
    }
}

#[test]
fn the_platform_names_the_version_of_the_system() {
    let os_release = "NAME=\"Ubuntu\"\nVERSION_ID=\"24.04\"\nPRETTY_NAME=\"Ubuntu 24.04.1 LTS\"\nID=ubuntu\n";
    assert_eq!(os_release_name(os_release).as_deref(), Some("Ubuntu 24.04.1 LTS"));
    assert_eq!(os_release_name("PRETTY_NAME=Arch Linux\n").as_deref(), Some("Arch Linux"));
    assert_eq!(os_release_name("PRETTY_NAME=\"\"\nNAME=x\n"), None);
    let plist = "<dict>\n\t<key>ProductName</key>\n\t<string>macOS</string>\n\t<key>ProductVersion</key>\n\t<string>15.1.1</string>\n</dict>";
    assert_eq!(plist_product_version(plist).as_deref(), Some("15.1.1"));
    assert_eq!(plist_product_version("<dict></dict>"), None);
    #[cfg(target_os = "windows")]
    {
        let version = os_version().expect("the kernel knows its version");
        let build: u32 = version.rsplit('.').next().and_then(|b| b.parse().ok()).expect("a build number");
        assert!(version.starts_with("10.0.") && build >= 10240, "{version}");
        assert!(platform().contains(&version), "{}", platform());
    }
}

#[test]
fn the_desktop_has_no_servers_of_a_site() {
    // Only a hosted web page has config.js; the desktop keeps its own defaults.
    assert_eq!(site_server("partsServer"), None);
    assert_eq!(site_server("projectServer"), None);
}

#[test]
fn a_folder_write_is_refused_for_files_another_program_changed() {
    let guard = |path: &str, was: Option<&[u8]>| Guard { path: path.into(), was: was.map(<[u8]>::to_vec) };
    let write = Write::Folder {
        writes: vec![("p/a.json".into(), b"mine".to_vec()), ("p/new.json".into(), b"new".to_vec())],
        removes: vec!["p/gone.json".into()],
        guards: vec![guard("p/.oecp-save", None), guard("p/a.json", Some(b"old")), guard("p/new.json", None), guard("p/gone.json", Some(b"old"))],
    };
    let disk = |files: &[(&str, Option<&[u8]>)]| files.iter().map(|(path, content)| (path.to_string(), content.map(<[u8]>::to_vec))).collect::<Vec<_>>();
    // As read, or already as written (also by another program), or removed.
    assert!(changed_files(&write, &disk(&[("p/.oecp-save", None), ("p/a.json", Some(b"old")), ("p/new.json", None), ("p/gone.json", Some(b"old"))])).is_empty());
    assert!(changed_files(&write, &disk(&[("p/.oecp-save", None), ("p/a.json", Some(b"mine")), ("p/new.json", Some(b"new")), ("p/gone.json", None)])).is_empty());
    // Changed, added and journal left by others.
    let changed = changed_files(&write, &disk(&[("p/.oecp-save", Some(b"{}")), ("p/a.json", Some(b"theirs")), ("p/new.json", Some(b"theirs")), ("p/gone.json", Some(b"theirs"))]));
    assert_eq!(changed, ["p/.oecp-save", "p/a.json", "p/new.json", "p/gone.json"]);
    // A file that is not there now was removed by another program.
    assert_eq!(changed_files(&write, &disk(&[])), ["p/a.json"]);
    assert!(changed_files(&Write::File(Vec::new()), &[]).is_empty());
}

#[test]
fn a_web_page_starts_with_the_servers_of_its_operator_unless_the_user_chose_others() {
    let default = "http://127.0.0.1:8091";
    let site = || Some("/projects".to_string());
    assert_eq!(site_or_stored(site(), None, default).as_deref(), Some("/projects"));
    assert_eq!(site_or_stored(site(), Some(default.into()), default).as_deref(), Some("/projects"), "a default saved before the operator set one");
    assert_eq!(site_or_stored(site(), Some("https://other.example".into()), default).as_deref(), Some("https://other.example"), "the user's choice");
    assert_eq!(site_or_stored(None, Some(default.into()), default).as_deref(), Some(default), "without a site setting nothing changes");
    assert_eq!(site_or_stored(None, None, default), None);
}

fn job(id: u64) -> Job {
    Job { id, kind: "check".into(), lang: "en".into(), input: String::new() }
}

#[test]
fn a_job_sent_while_the_worker_runs_waits_and_a_newer_one_takes_its_place() {
    let mut jobs = Jobs::default();
    jobs.submit(job(1), false);
    assert_eq!(jobs.next().map(|(j, stop)| (j.id, stop)), Some((1, false)), "a free worker runs it at once");
    jobs.submit(job(2), false);
    assert!(jobs.next().is_none() && jobs.waiting(), "it waits while the worker runs job 1");
    jobs.submit(job(3), false);
    assert!(jobs.knows(1) && !jobs.knows(2) && jobs.knows(3), "the newer job took the place of the one that waited");
    jobs.answer(1, Ok("old".into()));
    assert_eq!(jobs.next().map(|(j, stop)| (j.id, stop)), Some((3, false)), "the worker is free: no new worker");
    assert!(jobs.next().is_none() && !jobs.waiting());
    jobs.answer(7, Ok("of a worker stopped since".into()));
    assert!(!jobs.knows(7));
    jobs.answer(3, Err("failed".into()));
    assert!(jobs.knows(1) && jobs.knows(3));
    jobs.clear();
    assert!(!jobs.knows(3));
    jobs.submit(job(4), false);
    assert!(jobs.next().is_some_and(|(j, stop)| j.id == 4 && !stop), "cancelled: the next job runs at once");
}

#[test]
fn edits_quicker_than_a_check_never_stop_it_and_every_check_ends() {
    let mut jobs = Jobs::default();
    jobs.submit(job(1), false);
    jobs.next();
    // A check takes three edits; each edit sends a newer job.
    let mut answered = Vec::new();
    for id in 2..20 {
        jobs.submit(job(id), false);
        assert!(jobs.next().is_none(), "the job running is never stopped for a newer one");
        if id % 3 == 0 {
            let running = jobs.running.unwrap();
            jobs.answer(running, Ok(String::new()));
            answered.push(running);
            assert_eq!(jobs.next().map(|(j, stop)| (j.id, stop)), Some((id, false)), "the newest waiting runs next");
        }
    }
    assert!(answered.len() > 4, "checks end while the edits go on: {answered:?}");
}

#[test]
fn a_job_of_another_project_stops_the_one_running() {
    let mut jobs = Jobs::default();
    jobs.submit(job(1), false);
    jobs.next();
    jobs.submit(job(2), true);
    assert_eq!(jobs.next().map(|(j, stop)| (j.id, stop)), Some((2, true)), "the worker is stopped at once");
    jobs.answer(1, Ok("of the stopped worker".into()));
    assert!(!jobs.knows(1));
    jobs.submit(job(3), false);
    assert!(jobs.next().is_none(), "then jobs wait again");
}

#[test]
fn a_dialog_starts_in_a_default_folder_only_when_it_is_there() {
    let dir = std::env::temp_dir().display().to_string();
    assert_eq!(existing_folder(Some(&format!(" {dir} "))), Some(dir.as_str()));
    assert_eq!(existing_folder(Some("")), None);
    assert_eq!(existing_folder(Some(&format!("{dir}/openecraft-no-such-folder-{}", std::process::id()))), None);
    assert_eq!(existing_folder(None), None);
}

/// The worker of the private file system as `opfs.js` answers, on a disk in memory.
fn worker(state: &Arc<Mutex<Opfs>>, disk: &dyn FileSystem, data: &[u8]) {
    let batch = mirror::Batch::decode(data).unwrap();
    for change in &batch.changes {
        mirror::apply(disk, change).unwrap();
    }
    state.lock().unwrap().answers.push(mirror::Answer::Done { mirror: batch.mirror, last: batch.last() });
}

#[test]
fn the_glue_hands_batches_to_the_worker_and_its_answers_to_the_mirror() {
    let state = Arc::new(Mutex::new(Opfs::default()));
    let mirror = MirrorFs::new(1);
    let disk = MemoryFs::new();
    assert!(state.lock().unwrap().batch(&mirror).is_none(), "nothing to send");
    mirror.create_dir_all(Path::new("/p")).unwrap();
    mirror.write(Path::new("/p/a"), b"a").unwrap();
    mirror.flush(Path::new("/p/a")).unwrap();
    let data = state.lock().unwrap().batch(&mirror).unwrap();
    worker(&state, &disk, &data);
    assert!(state.lock().unwrap().deliver(&mirror).is_empty(), "no load answered");
    assert_eq!(mirror.confirmed(), 3);
    assert_eq!(disk.read(Path::new("/p/a")).unwrap(), b"a");
    // A second mirror loads what the worker made.
    let fresh = MirrorFs::new(2);
    let snapshot = mirror::encode_snapshot(fresh.id(), &mirror::snapshot(&disk, Path::new("/p")).unwrap()).unwrap();
    state.lock().unwrap().answers.push(mirror::Answer::Loaded { mirror: fresh.id(), path: "/p".into(), as_of: 0, snapshot });
    let loads = state.lock().unwrap().deliver(&fresh);
    assert_eq!(loads.len(), 1);
    assert_eq!(loads[0].0, Path::new("/p"));
    assert!(loads[0].1.is_ok());
    assert_eq!(fresh.read(Path::new("/p/a")).unwrap(), b"a");
}

#[test]
fn a_stopped_worker_fails_the_mirror_so_that_nothing_is_lost_silently() {
    let state = Arc::new(Mutex::new(Opfs::default()));
    let mirror = MirrorFs::new(1);
    mirror.create_dir_all(Path::new("/p")).unwrap();
    let handed = state.lock().unwrap().batch(&mirror).unwrap();
    state.lock().unwrap().stopped = Some("the worker stopped".into());
    state.lock().unwrap().deliver(&mirror);
    assert_eq!(mirror.failure().as_deref(), Some("the worker stopped"), "the change handed out is not made");
    assert!(mirror.write(Path::new("/p/a"), b"a").is_err());
    assert!(!handed.is_empty());

    let later = MirrorFs::new(2);
    later.create_dir_all(Path::new("/q")).unwrap();
    assert!(state.lock().unwrap().batch(&later).is_none(), "nothing is sent to a stopped worker");
    assert_eq!(later.failure().as_deref(), Some("the worker stopped"));
}

/// The worker answers a load as of the last change handed out before it, which the page
/// sends along: after a load gave the mirror a new id, a second load is still taken.
#[test]
fn a_mirror_loads_again_after_a_load() {
    let state = Arc::new(Mutex::new(Opfs::default()));
    let mirror = MirrorFs::new(1);
    let disk = MemoryFs::new();
    mirror.create_dir_all(Path::new("/p")).unwrap();
    let data = state.lock().unwrap().batch(&mirror).unwrap();
    worker(&state, &disk, &data);
    state.lock().unwrap().deliver(&mirror);
    for folder in ["/p", "/p", "/q"] {
        disk.create_dir_all(Path::new(folder)).unwrap();
        let request = state.lock().unwrap().load(&mirror, Path::new(folder)).unwrap();
        assert_eq!((request.mirror, request.path.as_str(), request.handed), (mirror.id(), folder, 1));
        let snapshot = mirror::encode_snapshot(request.mirror, &mirror::snapshot(&disk, Path::new(folder)).unwrap()).unwrap();
        state.lock().unwrap().answers.push(mirror::Answer::Loaded { mirror: request.mirror, path: folder.into(), as_of: request.handed, snapshot });
        let loads = state.lock().unwrap().deliver(&mirror);
        assert!(loads[0].1.is_ok(), "{folder}: {:?}", loads[0].1);
    }
}

/// The page has the worker of the private file system beside it (trunk copies it), and
/// the worker reads the fields the glue sends.
#[test]
fn the_page_ships_the_worker_of_the_private_file_system() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../openecraft");
    let read = |path: &str| std::fs::read_to_string(dir.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
    assert!(read("index.html").contains("rel=\"copy-file\" href=\"opfs.js\""));
    let worker = read("opfs.js");
    assert!(worker.contains("load(message.mirror, message.load, message.handed, message.timed === true)"));
    assert!(worker.contains("else if (message.end) self.close();"), "the glue ends the worker with a message");
    assert!(std::fs::read_to_string(dir.join("../installer/docker/check-editor-web.sh")).unwrap().contains("worker.js opfs.js"));
}

/// A batch refused because the worker stopped fails the mirror at the first change not
/// confirmed, not at its own first: a barrier handed out before is not passed.
#[test]
fn a_batch_for_a_stopped_worker_fails_at_the_first_change_not_confirmed() {
    let state = Arc::new(Mutex::new(Opfs::default()));
    let mirror = MirrorFs::new(1);
    mirror.create_dir_all(Path::new("/p")).unwrap();
    mirror.write(Path::new("/p/a"), b"a").unwrap();
    mirror.flush(Path::new("/p/a")).unwrap();
    let handed = mirror.handed();
    assert!(state.lock().unwrap().batch(&mirror).is_some());
    assert_eq!(mirror.handed(), 3);
    assert_eq!(handed, 0);
    state.lock().unwrap().stopped = Some("the worker stopped".into());
    mirror.write(Path::new("/p/b"), b"b").unwrap();
    assert!(state.lock().unwrap().batch(&mirror).is_none());
    state.lock().unwrap().deliver(&mirror);
    assert_eq!(mirror.failure().as_deref(), Some("the worker stopped"));
    assert_eq!(mirror.confirmed(), 0, "the barrier sent before is not confirmed");
}

/// The answer of a lock given back meanwhile says nothing of the folder: it is not held
/// until the worker answered every lock and unlock.
#[test]
fn a_lock_counts_only_once_every_answer_arrived() {
    let mut state = Opfs::default();
    assert_eq!(state.held("/p"), None, "never asked for");
    state.ask("/p".into());
    state.ask("/p".into());
    state.locked("/p".into(), true);
    assert_eq!(state.held("/p"), None, "locked and given back: the answer of the lock comes late");
    state.ask("/p".into());
    state.locked("/p".into(), false);
    assert_eq!(state.held("/p"), None, "the second lock is not answered");
    state.locked("/p".into(), false);
    assert_eq!(state.held("/p"), Some(false), "another tab has it");
    // Locked twice and unlocked once, the worker still holds it.
    for _ in 0..3 {
        state.ask("/q".into());
    }
    for _ in 0..3 {
        state.locked("/q".into(), true);
    }
    assert_eq!(state.held("/q"), Some(true));
}

/// After the worker stopped a load is refused and fails the mirror: changes handed out
/// may never have reached it, and a snapshot without them would drop them unnoticed.
#[test]
fn a_load_after_the_worker_stopped_is_refused() {
    let state = Arc::new(Mutex::new(Opfs::default()));
    let mirror = MirrorFs::new(1);
    mirror.create_dir_all(Path::new("/p")).unwrap();
    assert!(state.lock().unwrap().batch(&mirror).is_some());
    state.lock().unwrap().stopped = Some("the worker stopped".into());
    assert!(state.lock().unwrap().load(&mirror, Path::new("/p")).is_err());
    assert_eq!(mirror.failure().as_deref(), Some("the worker stopped"));
    assert_eq!(mirror.confirmed(), 0);
}

#[test]
fn the_worker_of_the_private_file_system_is_asked_for_by_the_build() {
    // A cache in between keeps no worker of another build for a page with a build ID.
    assert_eq!(opfs_script(Some("4f2a9c1")), "opfs.js?build=4f2a9c1");
    assert_eq!(opfs_script(Some(" v1.2 +local/x ")), "opfs.js?build=v1.2%20%2Blocal%2Fx");
    assert_eq!(opfs_script(Some(" ")), "opfs.js");
    assert_eq!(opfs_script(None), "opfs.js");
}
