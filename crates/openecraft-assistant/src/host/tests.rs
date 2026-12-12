use super::*;
use openecraft_core::sample::demo_project;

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
