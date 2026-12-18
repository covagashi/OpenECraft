use super::*;
use openecraft_core::sample::demo_project;
use std::path::Path;

fn args(v: Value) -> Map<String, Value> {
    v.as_object().unwrap().clone()
}

#[test]
fn the_offer_lists_core_tools_and_the_meta_tools() {
    let plugins = Plugins::new(Vec::<String>::new());
    let mut prj = demo_project();
    let host = ProjectHost::new(&plugins, &mut prj);
    let listed = listed(&host, &Offer::core());
    let names: Vec<&str> = listed.iter().map(|t| t.name.as_str()).collect();
    assert!(names.contains(&"place_symbol") && names.contains(&"check") && names.contains(&"call_tool"));
    assert!(!names.contains(&"routing_rules"), "not a core tool");
    assert!(listed.len() < host.tools().len());
    let all = super::listed(&host, &Offer::new(vec!["*".into()]));
    assert_eq!(all.len(), host.tools().len(), "all tools need no meta tools");
    assert!(Offer::new(vec!["parts_*".into()]).offers("parts_get"));
    assert!(!Offer::new(vec!["parts_*".into()]).offers("check"));
}

#[test]
fn meta_tools_find_describe_and_name_their_target() {
    let plugins = Plugins::new(Vec::<String>::new());
    let mut prj = demo_project();
    let host = ProjectHost::new(&plugins, &mut prj);
    let offer = Offer::core();
    let found = meta(&host, &offer, "find_tools", &args(json!({ "query": "routing rules" }))).unwrap().unwrap();
    assert!(found["tools"].as_array().unwrap().iter().any(|t| t["name"] == "routing_rules" && t["offered"] == false));
    let described = meta(&host, &offer, "describe_tool", &args(json!({ "name": "place_symbol" }))).unwrap().unwrap();
    assert_eq!(described["inputSchema"]["type"], "object");
    assert_eq!(described["annotations"]["readOnlyHint"], false);
    assert!(meta(&host, &offer, "describe_tool", &args(json!({ "name": "fly" }))).unwrap().is_err());
    assert!(meta(&host, &offer, "place_symbol", &Map::new()).is_none());
    let (tool, inner) = target("call_tool", &args(json!({ "name": "list_pages", "arguments": { "work_area": "x" } }))).unwrap();
    assert_eq!((tool.as_str(), inner["work_area"].as_str()), ("list_pages", Some("x")));
    assert!(target("call_tool", &args(json!({ "name": "list_pages", "arguments": [] }))).is_err());
    assert!(is_meta(&offer, "call_tool") && !is_meta(&Offer::new(vec!["*".into()]), "call_tool"));
}

#[test]
fn the_project_host_runs_commands_and_results() {
    let plugins = Plugins::new(Vec::<String>::new());
    let mut prj = demo_project();
    let pages = prj.pages.len();
    let mut host = ProjectHost::new(&plugins, &mut prj);
    let listed = host.call("list_pages", &Map::new()).unwrap();
    assert_eq!(listed.as_array().map(Vec::len), Some(pages));
    assert!(!host.changed);
    assert!(host.call("check", &Map::new()).unwrap()["issues"].is_array());
    assert_eq!(host.effect("report", &args(json!({ "kind": "device_list" }))), Some(Effect::Read));
    assert_eq!(host.effect("place_symbol", &Map::new()), Some(Effect::Change));
    host.call("add_page", &Map::new()).unwrap();
    assert!(host.changed);
    assert!(host.call("fly", &Map::new()).is_err());
    assert!(host.call("export", &args(json!({ "format": "dxf", "path": "a.dxf" }))).is_err(), "the host writes no files");
    assert!(host.prompts().as_array().unwrap().len() >= 4);
    assert!(host.prompt("review_project", &Map::new()).unwrap().contains("check"));
    assert_eq!(prj.pages.len(), pages + 1);
}

#[test]
fn the_editor_host_tells_and_shows_what_the_user_looks_at() {
    let plugins = Plugins::new(Vec::<String>::new());
    let mut prj = demo_project();
    let p = prj.pages.iter().position(|p| !p.symbols.is_empty()).unwrap();
    let id = prj.pages[p].symbols[0].id;
    let tag = prj.pages[p].symbols[0].tag.clone();
    let other = (p + 1) % prj.pages.len();
    let second = openecraft_core::structure::page_full_name(&prj.pages[other]);
    let mut host = EditorHost::new(&plugins, &mut prj, p, vec![id, 999_999]);
    let names: Vec<String> = listed(&host, &editor_offer()).into_iter().map(|t| t.name).collect();
    assert!(names.contains(&"get_selection".to_string()) && names.contains(&"place_symbol".to_string()));
    assert!(!names.contains(&"open_project".to_string()), "the editor opens projects itself");
    let shown = host.call("get_selection", &Map::new()).unwrap();
    assert_eq!(shown["selected"][0]["tag"], json!(tag));
    assert_eq!(shown["selected"][1], json!({ "id": 999_999 }));
    assert_eq!(host.effect("show_items", &Map::new()), Some(Effect::Read));
    host.call("show_items", &args(json!({ "page": second, "ids": [] }))).unwrap();
    assert_eq!(host.show, Some((other, Vec::new())));
    assert!(host.call("show_items", &args(json!({ "page": "nope" }))).is_err());
    assert!(host.instructions().contains("get_selection"));
}

#[test]
fn a_project_of_its_own_keeps_nothing_of_a_failing_change() {
    let mut prj = demo_project();
    let before = prj.clone();
    let failed = Workspace::change(&mut prj, "add_page", &mut |p| {
        p.pages.clear();
        Err("refused".into())
    });
    assert_eq!(failed, Err("refused".to_string()));
    assert_eq!(prj, before);
}

/// A project in a folder of a memory file system, with the notes of the syncs it was given.
struct Folder {
    prj: Project,
    fs: Fs,
    dir: PathBuf,
    notes: Vec<Synced>,
}

impl Workspace for Folder {
    fn project(&self) -> &Project {
        &self.prj
    }

    fn read(&mut self, f: &mut dyn FnMut(&mut Project) -> Result<Value, String>) -> Result<Value, String> {
        f(&mut self.prj.clone())
    }

    fn run_command(&mut self, plugins: &Plugins, command: &Command, args: &Map<String, Value>) -> Result<Value, String> {
        plugins.run(command, &mut self.prj, args)
    }

    fn run_batch(&mut self, plugins: &Plugins, batch: &Batch) -> Result<Vec<Value>, String> {
        Workspace::run_batch(&mut self.prj, plugins, batch)
    }

    fn change(&mut self, name: &str, f: &mut dyn FnMut(&mut Project) -> Result<Value, String>) -> Result<Value, String> {
        self.prj.change(name, f)
    }

    fn folder(&self) -> Option<(Fs, PathBuf)> {
        Some((self.fs.clone(), self.dir.clone()))
    }

    fn note_sync(&mut self, notes: Vec<Synced>) {
        self.notes = notes;
    }
}

#[test]
fn the_editor_host_offers_the_library_tools_with_a_folder_and_answers_as_the_shared_functions() {
    use openecraft_core::model::symlib::UserSymbol;
    use openecraft_core::store::layout::ProjectFolderStore;
    use openecraft_core::store::{library_sync, ProjectStore};
    let plugins = Plugins::new(Vec::<String>::new());
    // Without a folder: not offered.
    let mut prj = demo_project();
    let host = EditorHost::new(&plugins, &mut prj, 0, Vec::new());
    let names: Vec<String> = listed(&host, &editor_offer()).into_iter().map(|t| t.name).collect();
    assert!(!names.contains(&"library_history".to_string()) && !names.contains(&"sync_library".to_string()));

    let memory = openecraft_core::fsys::MemoryFs::shared();
    let fs: Fs = memory.clone();
    let (plant, company) = (PathBuf::from("/mem/host/plant/Plant.oecproj"), PathBuf::from("/mem/host/company/Company.oecproj"));
    let mut base = demo_project();
    base.symbols.push(UserSymbol { key: "user:x".into(), name: "X".into(), ..Default::default() });
    ProjectFolderStore::create_in(&fs, &plant, &base).unwrap();
    let mut other = base.clone();
    other.symbols.push(UserSymbol { key: "user:new".into(), name: "New".into(), ..Default::default() });
    ProjectFolderStore::create_in(&fs, &company, &other).unwrap();
    let prj = ProjectFolderStore::open_in(&fs, &plant).unwrap().load().unwrap().project;
    let dir = plant.parent().unwrap().to_path_buf();
    let mut work = Folder { prj: prj.clone(), fs: fs.clone(), dir: dir.clone(), notes: Vec::new() };
    let mut host = EditorHost::new(&plugins, &mut work, 0, Vec::new());
    let names: Vec<String> = listed(&host, &editor_offer()).into_iter().map(|t| t.name).collect();
    assert!(names.contains(&"library_history".to_string()) && names.contains(&"sync_library".to_string()), "{names:?}");
    assert_eq!(host.effect("sync_library", &args(json!({ "source": "x" }))), Some(Effect::Change));
    assert_eq!(host.effect("sync_library", &args(json!({ "source": "x", "dry_run": true }))), Some(Effect::Read));

    // The answers are those of the shared functions the command line calls.
    let history = host.call("library_history", &args(json!({ "kind": "symbol" }))).unwrap();
    let expected = openecraft_core::store::history::answer(Some(&openecraft_core::store::history::library(&*fs, &dir)), &prj, Some("symbol"), None).unwrap();
    assert_eq!(history, expected);
    let source = company.parent().unwrap().display().to_string();
    let dry = host.call("sync_library", &args(json!({ "source": source, "dry_run": true }))).unwrap();
    assert_eq!(dry, library_sync::sync(&*fs, &prj, Some(&dir), Path::new(&source), true, &[]).unwrap().answer);
    assert!(!host.project.changed);
    let done = host.call("sync_library", &args(json!({ "source": source }))).unwrap();
    assert_eq!(done["taken"], 1, "{done}");
    assert!(host.project.changed);
    assert!(work.prj.symbols.iter().any(|s| s.key == "user:new"));
    assert_eq!(work.notes.len(), 1, "the notes for the save are left before the take");
}

#[test]
fn the_editor_host_opens_pages_selects_and_previews() {
    let plugins = Plugins::new(Vec::<String>::new());
    let mut prj = demo_project();
    let index = openecraft_core::index::Index::build(&prj);
    let (tag, main) = index.devices.iter().find_map(|(tag, d)| d.mains.first().map(|m| (tag.clone(), *m))).unwrap();
    let functions: Vec<u64> = prj.pages[main.page].symbols.iter().filter(|s| s.tag == tag).map(|s| s.id).collect();
    let name = openecraft_core::structure::page_full_name(&prj.pages[1]);
    let pages = prj.pages.len();
    let mut host = EditorHost::new(&plugins, &mut prj, 0, Vec::new());
    for tool in ["open_page", "set_selection", "preview"] {
        assert_eq!(host.effect(tool, &Map::new()), Some(Effect::Read), "{tool}");
        assert!(editor_offer().offers(tool), "{tool}");
    }
    host.call("open_page", &args(json!({ "page": name }))).unwrap();
    assert_eq!((host.page, host.show.clone()), (1, Some((1, Vec::new()))));
    host.call("open_page", &args(json!({ "position": pages }))).unwrap();
    assert_eq!(host.page, pages - 1);
    let past = host.call("open_page", &args(json!({ "position": 0 }))).unwrap_err();
    assert_eq!(openecraft_api::kind_of(&past), openecraft_api::ErrorKind::OutOfRange);
    assert!(host.call("open_page", &args(json!({ "page": name, "position": 1 }))).is_err(), "one of them");
    assert!(host.call("open_page", &Map::new()).is_err());
    let unknown = host.call("open_page", &args(json!({ "device": "-NOPE9" }))).unwrap_err();
    assert_eq!(openecraft_api::kind_of(&unknown), openecraft_api::ErrorKind::NotFound);
    let opened = host.call("open_page", &args(json!({ "device": tag }))).unwrap();
    assert_eq!(host.page, main.page, "the page of its main function");
    assert_eq!(opened["selected"], json!([]));
    let selected = host.call("set_selection", &args(json!({ "tag": tag }))).unwrap();
    assert_eq!(host.selection, functions);
    assert_eq!(host.show, Some((main.page, functions.clone())));
    assert_eq!(selected["selected"][0]["tag"], json!(tag));
    let missing = host.call("set_selection", &args(json!({ "ids": [999_999] }))).unwrap_err();
    assert_eq!(openecraft_api::kind_of(&missing), openecraft_api::ErrorKind::NotFound);
    assert!(host.call("set_selection", &args(json!({ "tag": tag, "ids": [] }))).is_err(), "ids or tag");
    // The preview of the open page draws its selection: centred on it.
    let centred = host.call("preview", &args(json!({ "centre_view": true }))).unwrap();
    assert!(centred.as_str().unwrap().starts_with("<svg") && !centred.as_str().unwrap().contains("viewBox=\"0 0 420 297\""));
    host.call("set_selection", &Map::new()).unwrap();
    assert!(host.selection.is_empty(), "neither ids nor tag clears the selection");
    let whole = host.call("preview", &args(json!({ "centre_view": true }))).unwrap();
    assert!(whole.as_str().unwrap().contains("viewBox=\"0 0 420 297\""), "nothing selected: the whole page");
    host.call("set_selection", &args(json!({ "tag": tag, "ids": null }))).unwrap();
    assert_eq!(host.selection, functions, "a null is left out");
    assert!(host.instructions().contains("open_page"));
}

/// A project the user is in the middle of editing in the editor.
struct Editing(Project);

impl Workspace for Editing {
    fn project(&self) -> &Project {
        &self.0
    }

    fn read(&mut self, f: &mut dyn FnMut(&mut Project) -> Result<Value, String>) -> Result<Value, String> {
        Workspace::read(&mut self.0, f)
    }

    fn run_command(&mut self, plugins: &Plugins, command: &Command, args: &Map<String, Value>) -> Result<Value, String> {
        Workspace::run_command(&mut self.0, plugins, command, args)
    }

    fn run_batch(&mut self, plugins: &Plugins, batch: &Batch) -> Result<Vec<Value>, String> {
        Workspace::run_batch(&mut self.0, plugins, batch)
    }

    fn change(&mut self, name: &str, f: &mut dyn FnMut(&mut Project) -> Result<Value, String>) -> Result<Value, String> {
        Workspace::change(&mut self.0, name, f)
    }

    fn editing(&self) -> bool {
        true
    }
}

/// While the user drags or types in the editor, no agent opens a page or selects items (the
/// editor would cancel the edit for it); reading goes on.
#[test]
fn the_editor_host_shows_nothing_while_the_user_is_editing() {
    let plugins = Plugins::new(Vec::<String>::new());
    let mut work = Editing(demo_project());
    let name = openecraft_core::structure::page_full_name(&work.0.pages[1]);
    let mut host = EditorHost::new(&plugins, &mut work, 0, Vec::new());
    for (tool, a) in [("open_page", json!({ "page": name })), ("show_items", json!({ "page": name })), ("set_selection", json!({}))] {
        assert!(host.call(tool, &args(a)).unwrap_err().contains("editing"), "{tool}");
    }
    assert_eq!((host.page, host.show.clone()), (0, None));
    assert!(host.call("preview", &Map::new()).unwrap().as_str().unwrap().starts_with("<svg"), "reading goes on");
}

/// The preview of the page open in the editor goes by its place, not its name: a page
/// named like another (or like it but for a trailing space) is still the one drawn.
#[test]
fn the_editor_preview_draws_the_open_page_even_when_others_share_its_name() {
    use openecraft_core::model::TextItem;
    let plugins = Plugins::new(Vec::<String>::new());
    let mut prj = demo_project();
    prj.pages.truncate(1);
    for name in ["1 ", "1", "2", "2"] {
        let id = prj.new_id();
        let text = prj.new_id();
        let mut page = prj.pages[0].clone();
        (page.id, page.name) = (id, name.into());
        page.symbols.clear();
        page.wires.clear();
        page.texts = vec![TextItem { id: text, text: format!("marker {}", prj.pages.len()), ..Default::default() }];
        prj.pages.push(page);
    }
    let marker = |prj: &openecraft_core::model::Project, i: usize| prj.pages[i].texts[0].id;
    for open in [1, 2, 3, 4] {
        let selected = marker(&prj, open);
        let mut host = EditorHost::new(&plugins, &mut prj, open, vec![selected]);
        for given in [json!({}), json!({ "page": null, "ids": null })] {
            let svg = host.call("preview", &args(given.clone())).unwrap();
            let svg = svg.as_str().unwrap();
            assert!(svg.contains(&format!(">marker {open}<")), "page {open} with {given}");
            assert!((1..=4).filter(|i| *i != open).all(|i| !svg.contains(&format!(">marker {i}<"))), "only page {open}");
        }
    }
}

/// The editor reads no check scheme file: it offers the scheme as JSON and refuses a file name.
#[test]
fn the_check_scheme_is_json_in_the_editor() {
    let args = |v: Value| v.as_object().unwrap().clone();
    assert!(names_file("check", &args(serde_json::json!({ "scheme": "strict.json" }))));
    assert!(!names_file("check", &args(serde_json::json!({ "scheme": "{\"disabled\": []}" }))));
    assert!(!names_file("check", &args(serde_json::json!({ "pages": "1" }))));
    let check = output::find("check").unwrap();
    let scheme = host_params("check", check.params).into_iter().find(|p| p.name == "scheme").unwrap();
    assert!(scheme.help.contains("headless server"));
}
