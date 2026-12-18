use super::*;
use openecraft_core::store::ProjectFolder;
use openecraft_core::sample::demo_project;

/// Empty directory for the files of one test.
fn temp_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("openecraft-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn split_projects_can_be_opened_like_project_files() {
    for purpose in [Purpose::Project, Purpose::ProjectTemplate, Purpose::Compare, Purpose::Subproject] {
        assert!(purpose.filter().1.contains(&INDEX_EXT), "{purpose:?}");
    }
    assert!(is_split("plant/plant.oecp") && is_split("PLANT.OECP"));
    assert!(!is_split("plant.oec") && !is_split("plant.oecz"));
}

#[test]
fn projects_are_read_and_written_by_the_kind_of_their_file() {
    let dir = temp_dir("io-projects");
    let io = FileIo::default();
    let prj = demo_project();

    let file = dir.join("demo.oec").display().to_string();
    assert_eq!(write_project(&io, &file, &prj, &mut None, None), Ok(0));
    let bytes = std::fs::read(&file).unwrap();
    let (back, _, archive) = read_project(&file, &bytes).unwrap();
    assert!(back == prj && !archive);

    // A split project is read from the folder of its index, whatever was loaded.
    let index = dir.join("split").join("demo.oecp").display().to_string();
    let mut tracked = None;
    assert_eq!(write_project(&io, &index, &prj, &mut tracked, None), Ok(0));
    assert!(dir.join("split").join("pages").is_dir() && tracked.is_some());
    // A file another program changed meanwhile is kept and counted.
    let page = dir.join("split").join("pages").join(format!("{}.json", prj.pages[0].id));
    let mut theirs = prj.clone();
    theirs.pages[0].description = "Theirs".into();
    std::fs::write(&page, &openecraft_core::storage::split(&theirs).unwrap()[&format!("pages/{}.json", prj.pages[0].id)]).unwrap();
    let mut ours = prj.clone();
    ours.info.name = "Ours".into();
    assert_eq!(write_project(&io, &index, &ours, &mut tracked, None), Ok(1));
    let merged = folder::open(Path::new(&index)).unwrap().0;
    assert_eq!((merged.info.name.as_str(), merged.pages[0].description.as_str()), ("Ours", "Theirs"));
    let prj = merged;
    let (back, conv, archive) = read_project(&index, &std::fs::read(&index).unwrap()).unwrap();
    assert!(back == prj && !archive && !conv.converted());
    assert!(read_project(&dir.join("none.oecp").display().to_string(), b"").is_err());

    let zip = openecraft_core::archive::archive_with(&prj, &Default::default(), Vec::new()).unwrap();
    let (back, _, archive) = read_project("demo.oecz", &zip).unwrap();
    assert!(back == prj && archive);
}

#[test]
fn the_web_page_names_itself_to_search_engines_and_link_previews() {
    let dir = &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../openecraft");
    let read = |path: &str| std::fs::read_to_string(dir.join(path)).unwrap_or_else(|e| panic!("{path}: {e}")).replace("\r\n", "\n");
    let html = read("index.html");
    let content = |tag: &str| html.split(tag).nth(1).and_then(|rest| rest.split('"').next()).unwrap_or_else(|| panic!("no {tag}")).to_string();
    // The editor is drawn on a canvas: the head is all a search engine reads of it.
    let title = html.split("<title>").nth(1).and_then(|rest| rest.split("</title>").next()).unwrap();
    assert!(title.starts_with("OpenECraft ") && title.len() > 30 && title.len() <= 70, "{title}");
    let description = content("<meta name=\"description\" content=\"");
    assert!(description.len() > 80 && description.len() < 180);
    assert_eq!(content("<meta property=\"og:title\" content=\""), title);
    assert_eq!(content("<meta property=\"og:description\" content=\""), description);
    // The tags with the public address are written by the image, between the markers.
    assert!(html.contains("    <!-- site address (installer/docker/website-site.sh) -->\n    <!-- /site address -->\n"));
    assert!(!html.contains("rel=\"canonical\"") && !html.contains("og:image\""));
    for file in ["robots.txt", "../website/social.jpg", "../website/favicon.ico"] {
        assert!(html.contains(&format!("rel=\"copy-file\" href=\"{file}\"")) && dir.join(file).exists(), "{file}");
    }
    assert_eq!(read("robots.txt"), "User-agent: *\nAllow: /\n");
    let dockerfile = read("../installer/docker/Dockerfile");
    let image = dockerfile.split("AS editor-web\n").nth(1).and_then(|rest| rest.split("\nFROM ").next()).unwrap();
    assert!(image.contains("ENV OPENECRAFT_SITE_URL= \\") && image.contains("installer/docker/website-site.sh /docker-entrypoint.d/"));
    let nginx = read("../installer/docker/editor-web.conf");
    assert!(nginx.contains("location = / {\n        rewrite ^ /index.html last;"));
    for file in ["index.html", "robots.txt", "sitemap.xml"] {
        assert!(nginx.contains(&format!("location = /{file} {{\n        alias /tmp/openecraft/{file};")), "editor-web.conf: {file}");
    }
    assert!(read("../installer/docker/check-editor-web.sh").contains("-e OPENECRAFT_SITE_URL="));
}

#[test]
fn the_worker_of_the_web_page_searches_with_the_module() {
    let dir = &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../openecraft");
    let read = |path: &str| std::fs::read_to_string(dir.join(path)).unwrap_or_else(|e| panic!("{path}: {e}")).replace("\r\n", "\n");
    // The page has the worker beside it, which starts the module of the page and has
    // it search the routing (`openecraft_ui::io::RoutingWorker` sends the jobs).
    assert!(read("index.html").contains("rel=\"copy-file\" href=\"worker.js\""));
    let worker = read("worker.js");
    assert!(worker.contains("api.default({ module_or_path: job.wasm })") && worker.contains("api.search_routing(job.project, job.lang, await built(job))"));
    let module = read("src/main.rs");
    assert!(module.contains("#[wasm_bindgen::prelude::wasm_bindgen]\npub fn search_routing(project: &str, lang: &str, prebuilt: &str)"));
    // In the worker the module only searches: without a window it starts no editor.
    assert!(module.contains("let Some(window) = web_sys::window() else { return };"));
    // The routings of the examples come with a release build of the page.
    assert!(read("Trunk.toml").contains("command_arguments = [\"run\", \"--release\", \"-p\", \"openecraft-core\", \"--example\", \"routings\"]"));
}

#[test]
fn the_worker_of_the_web_page_runs_jobs_with_the_module() {
    let dir = &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../openecraft");
    let read = |path: &str| std::fs::read_to_string(dir.join(path)).unwrap_or_else(|e| panic!("{path}: {e}")).replace("\r\n", "\n");
    // `openecraft_ui::io::JobWorker` sends a job of a kind with its language and input and
    // takes the output or the error back under the number of the job.
    let worker = read("worker.js");
    assert!(worker.contains("await language(api, job.lang);\n            postMessage({ job: job.job, output: api.run_job(job.kind, job.input) });"));
    assert!(worker.contains("postMessage({ job: job.job, error: String(error), trap: typeof error !== \"string\" });"));
    let module = read("src/main.rs");
    assert!(module.contains("#[wasm_bindgen::prelude::wasm_bindgen]\npub fn run_job(kind: &str, input: &str)"));
    assert!(module.contains("openecraft_session::worker::run(kind, input)"));
}

#[test]
fn project_folders_are_opened_and_saved_through_their_manifest() {
    for purpose in [Purpose::Project, Purpose::ProjectTemplate, Purpose::Compare, Purpose::Subproject] {
        assert!(purpose.filter().1.contains(&layout::EXT), "{purpose:?}");
    }
    let dir = temp_dir("io-oecproj");
    let io = FileIo::default();
    let prj = demo_project();
    let folder = ProjectFolder::create(&dir.join("plant"), &prj).unwrap();
    let manifest = std::fs::read_dir(dir.join("plant")).unwrap().flatten().map(|e| e.path()).find(|p| layout::is_manifest(p)).unwrap();
    let name = manifest.display().to_string();
    let o = open_project(&name, &std::fs::read(&manifest).unwrap()).unwrap();
    assert!(o.project == prj && !o.archive && !o.conversion.converted() && o.tracked.is_none() && o.changed.is_empty());
    // Saving writes the folder, never the project over the manifest.
    let mut ours = prj.clone();
    ours.info.name = "Ours".into();
    assert_eq!(write_project(&io, &name, &ours, &mut None, None), Ok(0));
    assert!(ProjectFolder::open(&manifest).is_ok() && folder.load().unwrap().project.info.name == "Ours");
}

#[test]
fn a_project_of_a_newer_format_is_not_opened() {
    use openecraft_core::model::NEWEST_FORMAT;
    let newer = NEWEST_FORMAT + 1;
    let refused = |err: Option<String>| {
        let err = err.expect("refused");
        assert!(err.contains("newer version") && err.contains(&format!("format {newer}")), "{err}");
    };
    let prj = demo_project();
    let text = prj.to_json().replacen(&format!("\"format\": {NEWEST_FORMAT},"), &format!("\"format\": {newer},"), 1);
    refused(open_project("plant.oec", text.as_bytes()).err());
    // A project folder on disk.
    let dir = temp_dir("io-newer");
    let manifest = dir.join("plant").join("plant.oecproj");
    openecraft_core::store::ProjectFolderStore::create(&manifest, &prj).unwrap();
    let index = dir.join("plant").join("project.json");
    let mut file: serde_json::Value = serde_json::from_slice(&std::fs::read(&index).unwrap()).unwrap();
    file["project"]["format"] = newer.into();
    std::fs::write(&index, serde_json::to_vec(&file).unwrap()).unwrap();
    refused(open_project(&manifest.display().to_string(), &std::fs::read(&manifest).unwrap()).err());
    // A folder picked in the browser.
    let files: Vec<(String, Vec<u8>)> = openecraft_core::storage::split(&prj).unwrap().into_iter()
        .map(|(name, content)| {
            if name != openecraft_core::storage::INDEX {
                return (format!("plant/{name}"), content);
            }
            let mut index: serde_json::Value = serde_json::from_slice(&content).unwrap();
            index["project"]["format"] = newer.into();
            ("plant/plant.oecp".into(), serde_json::to_vec(&index).unwrap())
        })
        .collect();
    refused(open_folder("plant.oecp", files).err());
}

#[test]
fn a_folder_picked_in_the_browser_opens_its_split_project() {
    let prj = openecraft_core::sample::demo_project();
    let mut files: Vec<(String, Vec<u8>)> = openecraft_core::storage::split(&prj).unwrap().into_iter()
        .map(|(name, content)| (if name == openecraft_core::storage::INDEX { "plant/plant.oecp".into() } else { format!("plant/{name}") }, content))
        .collect();
    files.push(("plant/report.pdf".into(), b"%PDF".to_vec()));
    let paths: Vec<String> = files.iter().map(|(path, _)| path.clone()).collect();
    let wanted = folder_files("plant.oecp", &paths);
    assert!(!wanted.contains(&(paths.len() - 1)), "other files are not read");
    // Unread files come without content.
    let read: Vec<(String, Vec<u8>)> = files.into_iter().enumerate().map(|(at, (path, content))| (path, if wanted.contains(&at) { content } else { Vec::new() })).collect();
    assert_eq!(open_folder("plant.oecp", read).unwrap().0.pages.len(), prj.pages.len());
    // Without a project only the index files would be read, and opening says why.
    assert!(folder_files("plant.oecp", &["docs/a.txt".into()]).is_empty());
    assert!(open_folder("plant.oecp", vec![("docs/a.txt".into(), Vec::new())]).unwrap_err().contains(".oecp"));
}

#[test]
fn a_folder_opened_in_the_browser_is_saved_back_file_by_file() {
    let prj = openecraft_core::sample::demo_project();
    let files: Vec<(String, Vec<u8>)> = openecraft_core::storage::split(&prj).unwrap().into_iter()
        .map(|(name, content)| (if name == openecraft_core::storage::INDEX { "repo/plant/plant.oecp".into() } else { format!("repo/plant/{name}") }, content))
        .collect();
    let handle = openecraft_ui::io::Handle::default();
    let (opened, _, target) = open_folder_target("plant.oecp", files, handle).unwrap();
    assert!(matches!(&target, WebTarget::Folder { dir, index, .. } if dir == "plant/" && index == "plant.oecp"));
    // Unchanged: nothing to write.
    let (write, _) = target.write(&opened, || Ok(Vec::new())).unwrap();
    assert!(matches!(&write, Write::Folder { writes, removes, .. } if writes.is_empty() && removes.is_empty()));
    let mut edited = opened.clone();
    edited.info.description = "Saved back".into();
    edited.pages.pop();
    let (write, after) = target.write(&edited, || Ok(Vec::new())).unwrap();
    let Write::Folder { writes, removes, guards } = &write else { panic!("a folder is written file by file") };
    // The index under its own name, after the files it lists.
    assert_eq!(writes.last().map(|(path, _)| path.as_str()), Some("plant/plant.oecp"));
    assert!(writes.iter().all(|(path, _)| path.starts_with("plant/")) && !removes.is_empty() && removes.iter().all(|path| path.starts_with("plant/pages/")), "{removes:?}");
    assert_eq!(after.unwrap(), openecraft_core::storage::split(&edited).unwrap());
    // Every file written or removed is checked first, and the journal of a stopped save.
    assert_eq!(guards[0], openecraft_ui::io::Guard { path: "plant/.oecp-save".into(), was: None });
    assert!(writes.iter().map(|(path, _)| path).chain(removes).all(|path| guards.iter().any(|g| &g.path == path)));
    let WebTarget::Folder { files: known, .. } = &target else { unreachable!() };
    assert!(guards.iter().skip(1).all(|g| g.was.as_ref() == known.get(g.path.trim_start_matches("plant/").replace("plant.oecp", openecraft_core::storage::INDEX).as_str())));
    // Another program changed a page the project removes, or left a stopped save.
    let disk: Vec<(String, Option<Vec<u8>>)> = guards.iter().map(|g| (g.path.clone(), g.was.clone())).collect();
    assert!(openecraft_ui::io::changed_files(&write, &disk).is_empty());
    let mut pulled = disk.clone();
    let page = removes[0].clone();
    pulled.iter_mut().find(|(path, _)| *path == page).unwrap().1 = Some(b"{}".to_vec());
    let changed = openecraft_ui::io::changed_files(&write, &pulled);
    assert_eq!(changed, std::slice::from_ref(&page));
    assert!(folder_changed("plant/", &changed).contains(page.trim_start_matches("plant/")));
    assert!(!folder_changed("plant/", &changed).contains("plant/pages"), "names below the project folder");
    assert_eq!(folder_changed("plant/", &["plant/.oecp-save".into()]), folder::save_stopped());
    // A project file is written whole, an archive as an archive.
    let file = WebTarget::File { handle, archive: false, format: 8 };
    assert!(matches!(file.write(&edited, || Ok(Vec::new())).unwrap(), (Write::File(bytes), None) if bytes == edited.to_json().into_bytes()));
    let archive = WebTarget::File { handle, archive: true, format: 8 };
    assert!(matches!(archive.write(&edited, || Ok(b"PK".to_vec())).unwrap(), (Write::File(bytes), None) if bytes == b"PK"));
}

#[test]
fn a_browser_save_beside_an_index_another_program_rewrote_is_refused() {
    let old: Files = [("pages/a.json", b"a".to_vec()), (openecraft_core::storage::INDEX, b"{\"project\":{\"format\":1}}".to_vec())].into_iter().map(|(n, c)| (n.to_string(), c)).collect();
    let mut new = old.clone();
    new.insert("pages/a.json".into(), b"b".to_vec());
    let (write, _) = folder_write("plant/", "plant.oecp", &old, new);
    // A newer version upgraded the folder: only the index changed on disk.
    let disk = vec![("plant/pages/a.json".to_string(), Some(b"a".to_vec())), ("plant/plant.oecp".to_string(), Some(b"{\"project\":{\"format\":99}}".to_vec()))];
    assert_eq!(openecraft_ui::io::changed_files(&write, &disk), ["plant/plant.oecp"]);
}

#[test]
fn a_save_over_a_project_file_of_a_newer_format_is_refused() {
    use openecraft_core::model::NEWEST_FORMAT;
    let dir = temp_dir("io-save-newer");
    let file = dir.join("plant.oec");
    let newer = demo_project().to_json().replacen(&format!("\"format\": {NEWEST_FORMAT},"), &format!("\"format\": {},", NEWEST_FORMAT + 1), 1);
    std::fs::write(&file, &newer).unwrap();
    let err = write_project(&FileIo::default(), &file.display().to_string(), &demo_project(), &mut None, None).unwrap_err();
    assert!(err.contains("newer version"), "{err}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), newer);
}

#[test]
fn embedded_files_stay_when_a_folder_is_saved_back_from_the_browser() {
    let old: Files = [("pages/a.json", b"a".to_vec()), ("files/x.pdf", b"x".to_vec())].into_iter().map(|(n, c)| (n.to_string(), c)).collect();
    let new: Files = [("pages/a.json".to_string(), b"b".to_vec())].into_iter().collect();
    let (write, after) = folder_write("", "p.oecp", &old, new);
    let Write::Folder { writes, removes, guards } = write else { unreachable!() };
    assert_eq!(writes, [("pages/a.json".to_string(), b"b".to_vec())]);
    // A page another program added may use it.
    assert!(removes.is_empty() && !guards.iter().any(|g| g.path.starts_with("files/")));
    assert!(after.contains_key("files/x.pdf"), "known as before, so that the next save leaves it too");
}

#[test]
fn a_merged_project_folder_gets_a_note_when_its_data_has_errors() {
    let prj = demo_project();
    let changed = vec!["pages/1.json".to_string()];
    assert_eq!(changed_note(&prj, &changed), None, "the demo has no data errors");
    let mut merged = prj.clone();
    let mut copy = merged.pages[0].clone();
    copy.name.push_str(" (theirs)");
    merged.pages.push(copy);
    assert_eq!(changed_note(&merged, &[]), None, "nothing changed outside");
    let note = changed_note(&merged, &changed).unwrap();
    assert!(note.starts_with("1 files") && note.contains("verify the project"), "{note}");
}

#[test]
fn files_of_an_older_layout_the_project_did_not_change_are_left_as_they_are() {
    use openecraft_core::storage::{split, INDEX};
    let prj = demo_project();
    // The files on one line, as layout 2 wrote them.
    let old: Files = split(&prj)
        .unwrap()
        .into_iter()
        .map(|(name, content)| {
            let mut value: serde_json::Value = serde_json::from_slice(&content).unwrap();
            if name == INDEX {
                value["layout"] = 2.into();
            }
            (name, format!("{value}\n").into_bytes())
        })
        .collect();
    let mut edited = prj.clone();
    edited.pages[1].description = "Ours".into();
    let new = split(&edited).unwrap();
    let (write, after) = folder_write("", "p.oecp", &old, new.clone());
    let Write::Folder { writes, guards, .. } = write else { unreachable!() };
    // The pages, the index, the grouped records and the parts are written whole (a page file
    // before layout 4 holds the graphics of the page too, a group file is read as one record
    // before layout 5, a part is looked for by another name before layout 6); the other records
    // only in their form are left: a change another program made to one of them does not refuse
    // the save.
    let whole = |name: &str| name.starts_with("pages/") || name == INDEX || openecraft_core::storage::group_kind(name).is_some() || name.starts_with("data/parts/");
    let named = |path: &str| if path == "p.oecp" { INDEX.to_string() } else { path.to_string() };
    assert!(writes.iter().any(|(path, _)| path == "p.oecp") && writes.iter().all(|(path, content)| whole(&named(path)) && new[&named(path)] == *content), "{writes:?}");
    assert!(guards.iter().all(|g| g.path == folder::JOURNAL || whole(&named(&g.path))));
    for (name, content) in &old {
        assert!(after[name] == if whole(name) { new[name].clone() } else { content.clone() }, "{name}");
    }
}

#[test]
fn a_browser_save_of_whole_page_files_writes_the_pages_and_the_index() {
    use openecraft_core::model::Shape;
    use openecraft_core::storage::{graphics, join, split, INDEX};
    let mut prj = demo_project();
    let id = prj.new_id();
    prj.pages[1].graphics_mut().shapes_mut().push(Shape { id, ..Default::default() });
    // The files of layout 3: each page whole in its page file.
    let mut old = split(&prj).unwrap();
    for drawn in old.keys().filter(|name| name.ends_with(graphics::EXT)).cloned().collect::<Vec<_>>() {
        let gfx: serde_json::Map<String, serde_json::Value> = serde_json::from_slice(&old.remove(&drawn).unwrap()).unwrap();
        let page = drawn.replace(graphics::EXT, ".json");
        let mut whole: serde_json::Map<String, serde_json::Value> = serde_json::from_slice(&old[&page]).unwrap();
        whole.extend(gfx);
        old.insert(page, serde_json::to_vec_pretty(&whole).unwrap());
    }
    let mut index: serde_json::Value = serde_json::from_slice(&old[INDEX]).unwrap();
    index["layout"] = 3.into();
    old.insert(INDEX.into(), serde_json::to_vec_pretty(&index).unwrap());
    assert!(join(&old).unwrap().0 == prj);
    // The drawing of a page deleted and nothing else: the shapes stay gone.
    let mut edited = prj.clone();
    edited.pages[1].graphics_mut().shapes_mut().clear();
    let new = split(&edited).unwrap();
    let (_, after) = folder_write("", "p.oecp", &old, new.clone());
    assert!(join(&after).unwrap().0 == edited);
    // No graphics file beside an index of layout 3.
    assert!(after[INDEX] == new[INDEX]);
}

#[test]
fn a_name_typed_without_extension_gets_the_one_of_the_filter() {
    assert_eq!(with_ext("/home/u/Plant B", "oecproj"), std::path::Path::new("/home/u/Plant B.oecproj").display().to_string());
    assert_eq!(with_ext("/home/u/Plant.oecp", "oecproj"), "/home/u/Plant.oecp");
    // A dot in a name is no extension; a project extension in any case is.
    assert_eq!(with_ext("/home/u/Line 4.2", "oecproj"), "/home/u/Line 4.2.oecproj");
    assert_eq!(with_ext("/home/u/Line 4.1 copy", "oec"), "/home/u/Line 4.1 copy.oec");
    assert_eq!(with_ext("/home/u/Plant v2.1", "oec"), "/home/u/Plant v2.1.oec");
    assert_eq!(with_ext("/home/u/PLANT.OEC", "oecproj"), "/home/u/PLANT.OEC");
}

#[test]
fn a_project_folder_read_to_compare_or_insert_keeps_no_open_cache() {
    let dir = temp_dir("io-cache");
    let manifest = dir.join("plant").join("Plant.oecproj");
    ProjectFolder::create_at(&manifest, &demo_project()).unwrap();
    let cache = dir.join("plant").join(openecraft_core::store::cache::DIR);
    let name = manifest.display().to_string();
    let ctx = openecraft_core::store::cache::Context::new(b"the user's secret", "test build");
    openecraft_core::store::layout::with_open_cache(ctx, || {
        // A comparison, a project template, a subproject: only read.
        let (back, _, archive) = read_project(&name, b"").unwrap();
        assert!(back.pages.len() == demo_project().pages.len() && !archive);
        assert!(!cache.exists(), "a folder only read keeps no open cache");
        // Opened to edit: the open writes it.
        open_project(&name, b"").unwrap();
        assert!(cache.is_dir(), "an open to edit writes the open cache");
    });
}

/// A project folder whose first page has a damaged graphics file (a bad merge), opened.
fn damaged_folder(name: &str) -> (std::path::PathBuf, Project) {
    let dir = temp_dir(name);
    let mut prj = demo_project();
    let id = prj.new_id();
    prj.pages[0].graphics_mut().shapes_mut().push(openecraft_core::model::Shape { id, ..Default::default() });
    let manifest = dir.join("plant").join("Plant.oecproj");
    ProjectFolder::create_at(&manifest, &prj).unwrap();
    std::fs::write(dir.join("plant").join(openecraft_core::storage::graphics::path(prj.pages[0].id)), b"{\"shapes\": [{\"id\": ").unwrap();
    let loaded = openecraft_core::store::ProjectFolderStore::open(&manifest).unwrap().load().unwrap().project;
    (dir, loaded)
}

/// Review of PR 9: Save as a project file of a project whose drawing cannot be read fails, never
/// an empty file reported as saved.
#[test]
fn save_as_oec_of_a_drawing_that_cannot_be_read_fails_and_writes_nothing() {
    let (dir, loaded) = damaged_folder("io-save-damaged");
    let file = dir.join("Plant.oec");
    let err = write_project(&FileIo::default(), &file.display().to_string(), &loaded, &mut None, None).unwrap_err();
    assert!(err.contains(&openecraft_core::storage::graphics::path(loaded.pages[0].id)), "{err}");
    assert!(!file.exists(), "no file written");
}

#[test]
fn a_project_folder_is_read_beside_the_window_and_a_file_at_once() {
    let dir = temp_dir("io-beside");
    let manifest = dir.join("plant").join("Plant.oecproj");
    ProjectFolder::create_at(&manifest, &demo_project()).unwrap();
    assert!(reads_beside(&manifest.display().to_string()));
    assert!(!reads_beside(&dir.join("plant.oec").display().to_string()));
    assert!(!reads_beside("drawing.dxf"));
}

#[test]
fn the_auto_backup_keeps_the_older_project_file_when_it_is_saved_over() {
    use openecraft_core::settings::{with_levels, Levels, AUTO_BACKUP};
    let dir = temp_dir("io-backup");
    let io = FileIo::default();
    let file = dir.join("plant.oec").display().to_string();
    let backup = format!("{file}.bak");
    let mut prj = demo_project();
    assert_eq!(write_project(&io, &file, &prj, &mut None, None), Ok(0));
    let first = std::fs::read(&file).unwrap();
    // Without the setting no backup is kept.
    prj.info.name = "Second".into();
    assert_eq!(write_project(&io, &file, &prj, &mut None, None), Ok(0));
    assert!(!Path::new(&backup).exists());
    let second = std::fs::read(&file).unwrap();
    assert_ne!(first, second);
    let user = Levels { user: [(AUTO_BACKUP.to_string(), "true".to_string())].into_iter().collect(), ..Levels::default() };
    with_levels(user, || {
        prj.info.name = "Third".into();
        assert_eq!(write_project(&io, &file, &prj, &mut None, None), Ok(0));
        assert_eq!(std::fs::read(&backup).unwrap(), second, "the file before the save");
        assert_ne!(std::fs::read(&file).unwrap(), second);
        // A new file has nothing to keep.
        assert_eq!(keep_backup(&dir.join("new.oec").display().to_string(), true), Ok(None));
    });
    assert_eq!(keep_backup(&file, false), Ok(None));
}

#[test]
fn the_dialogs_of_projects_templates_and_libraries_start_in_the_default_folders() {
    use openecraft_core::settings::{with_levels, Levels, LIBRARIES_FOLDER, PROJECTS_FOLDER, TEMPLATES_FOLDER};
    let projects = temp_dir("io-projects-folder").display().to_string();
    let templates = temp_dir("io-templates-folder").display().to_string();
    assert_eq!(Purpose::Project.start_folder(), None);
    let user = Levels { user: [(PROJECTS_FOLDER, projects.as_str()), (TEMPLATES_FOLDER, templates.as_str())].into_iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(), ..Levels::default() };
    with_levels(user, || {
        for purpose in [Purpose::Project, Purpose::ProjectInWindow, Purpose::Compare, Purpose::Subproject] {
            assert_eq!(purpose.start_folder().as_deref(), Some(projects.as_str()), "{purpose:?}");
        }
        assert_eq!(Purpose::ProjectTemplate.start_folder().as_deref(), Some(templates.as_str()));
        assert_eq!(Purpose::Forms.start_folder().as_deref(), Some(templates.as_str()));
        assert_eq!(Purpose::Parts.start_folder(), None, "no folder of libraries is set");
        assert_eq!(Purpose::Image.start_folder(), None, "a picture has no default folder");
        assert_eq!(projects_folder().as_deref(), Some(projects.as_str()));
    });
    assert_eq!(Purpose::Macros.default_folder(), Some(LIBRARIES_FOLDER));
}

#[test]
fn a_save_in_the_editor_names_the_editor_whatever_the_last_step_was() {
    let dir = temp_dir("io-save-writer");
    let mut prj = demo_project();
    prj.symbols.push(openecraft_core::model::symlib::UserSymbol { key: "user:x".into(), name: "X".into(), ..Default::default() });
    ProjectFolder::create(&dir.join("plant"), &prj).unwrap();
    let manifest = std::fs::read_dir(dir.join("plant")).unwrap().flatten().map(|e| e.path()).find(|p| layout::is_manifest(p)).unwrap();
    // The last step came from the assistant; the user then saves over the folder.
    let mut writer = Writer::editor();
    writer.set_origin(Origin::Mcp);
    writer.command = "rename_symbol".into();
    let mut ours = prj.clone();
    ours.symbols[prj.symbols.len() - 1].name = "X saved".into();
    assert_eq!(write_project(&FileIo::default(), &manifest.display().to_string(), &ours, &mut None, Some(&mut writer)), Ok(0));
    let mut found = Vec::new();
    for client in std::fs::read_dir(dir.join("plant/history")).unwrap().flatten() {
        for segment in std::fs::read_dir(client.path()).unwrap().flatten() {
            for text in std::fs::read_to_string(segment.path()).unwrap().lines() {
                let line: openecraft_core::store::history::Line = serde_json::from_str(text).unwrap();
                found.push((line.front_end, line.command));
            }
        }
    }
    assert_eq!(found, [("editor".to_string(), "save".to_string())]);
}
