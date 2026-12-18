use super::*;
// uses of the module
use super::super::App;
use openecraft_core::sample::demo_project;
use serde_json::json;

fn args(v: Value) -> Map<String, Value> {
    v.as_object().unwrap().clone()
}

fn project(session: &Session) -> Project {
    Project::clone(&session.prj)
}

/// Calls the tool `name` of the editor's assistant on `session`; whether it changed the project as the host tells.
fn call(session: &mut Session, plugins: &Plugins, name: &str, a: Value) -> (Result<Value, String>, bool) {
    let page = session.page;
    let mut work = Tools(session, false);
    let mut host = EditorHost::new(plugins, &mut work, page, Vec::new());
    let result = host.call(name, &args(a));
    (result, host.project.changed)
}

/// The writes, the revision and the undo steps of `session`.
fn marks(session: &Session) -> (u64, u64, usize) {
    (session.prj.writes(), session.history.rev, session.history.undo_steps())
}

#[test]
fn a_tool_that_reads_writes_nothing() {
    let plugins = Plugins::new(Vec::<String>::new());
    let mut session = Session::new(demo_project(), None);
    let (before, marked) = (project(&session), marks(&session));
    for (name, a) in [("list_pages", json!({})), ("get_page", json!({ "page": "1" })), ("get_selection", json!({})), ("check", json!({})), ("list_reports", json!({}))] {
        let (result, changed) = call(&mut session, &plugins, name, a);
        assert!(result.is_ok(), "{name}: {result:?}");
        assert!(!changed, "{name}");
    }
    assert_eq!(marks(&session), marked);
    assert_eq!(project(&session), before);
}

/// Calls a tool that changes the project: one undo step named after it that undo and redo take back and bring again.
fn one_named_step(session: &mut Session, plugins: &Plugins, name: &str, a: Value) {
    let before = project(session);
    let (rev, steps) = (session.history.rev, session.history.undo_steps());
    let (result, changed) = call(session, plugins, name, a);
    assert!(result.is_ok() && changed, "{name}: {result:?}");
    let after = project(session);
    assert_ne!(after, before, "{name} changed the project");
    assert_eq!((session.history.rev, session.history.undo_steps()), (rev + 1, steps + 1), "{name} is one undo step");
    let txn = &session.history.log().entries().last().unwrap().txn;
    assert_eq!((txn.command.as_str(), txn.origin), (name, openecraft_core::engine::Origin::Mcp), "made by an agent");
    assert!(!session.commit(true), "nothing is left to compare");
    session.undo();
    assert_eq!(project(session), before);
    session.redo();
    assert_eq!(project(session), after);
}

#[test]
fn a_tool_that_changes_the_project_is_one_named_undo_step() {
    let plugins = Plugins::new(Vec::<String>::new());
    let mut session = Session::new(demo_project(), None);
    // A command of the plugins and a tool of the host that is none.
    one_named_step(&mut session, &plugins, "set_page", json!({ "page": "1", "description": "Changed by the assistant" }));
    one_named_step(&mut session, &plugins, "add_page", json!({ "description": "Added by the assistant" }));
    assert_eq!(session.prj.pages.last().unwrap().description, "Added by the assistant");
}

#[test]
fn a_tool_that_fails_changes_nothing() {
    let plugins = Plugins::new(Vec::<String>::new());
    let mut session = Session::new(demo_project(), None);
    let (before, marked) = (project(&session), marks(&session));
    for (name, a) in [
        // A command whose parameters fit but whose page is not there.
        ("set_page", json!({ "page": "no such page", "description": "x" })),
        // A tool that is no command and changes the project (it writes a file, which the editor's host does not).
        ("export", json!({ "format": "dxf", "path": "a.dxf" })),
        ("add_page", json!({ "after": "no such page" })),
        ("no_such_tool", json!({})),
    ] {
        let (result, changed) = call(&mut session, &plugins, name, a);
        assert!(result.is_err(), "{name}: {result:?}");
        assert!(!changed, "{name}");
    }
    assert_eq!(marks(&session), marked);
    assert_eq!(project(&session), before);
}

/// A message of an agent through the editor's MCP server; the result of the tool and whether the host changed the
/// project and moved in its history.
fn mcp_call(session: &mut Session, plugins: &Plugins, name: &str, a: Value) -> (Value, bool, bool) {
    let page = session.page;
    let mut work = Tools(session, false);
    let mut host = EditorHost::new(plugins, &mut work, page, Vec::new());
    let msg = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": a } });
    let reply = mcp::handle(&mut host, &editor_offer(), &msg).unwrap();
    (reply["result"].clone(), host.project.changed, host.project.undone)
}

fn text(result: &Value) -> &str {
    result["content"][0]["text"].as_str().unwrap()
}

#[test]
fn the_tools_of_the_headless_server_work_on_the_open_project() {
    let plugins = Plugins::new(Vec::<String>::new());
    let mut session = Session::new(demo_project(), None);
    for name in ["undo", "redo", "assign_part", "set_project_info", "add_title_block_image"] {
        assert_eq!(editor_effect(&plugins, name, &Map::new()), Some(Effect::Change), "{name} waits for the user");
    }
    assert_eq!(editor_effect(&plugins, "project_info", &Map::new()), Some(Effect::Read));
    assert_eq!(editor_effect(&plugins, "table_get", &args(json!({ "table": "devices" }))), Some(Effect::Read));
    let listed = mcp::handle(&mut EditorHost::new(&plugins, &mut Tools(&mut session, false), 0, Vec::new()), &editor_offer(), &json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" })).unwrap();
    let names: Vec<&str> = listed["result"]["tools"].as_array().unwrap().iter().filter_map(|t| t["name"].as_str()).collect();
    for name in ["undo", "redo", "assign_part", "table_get", "project_info", "set_project_info"] {
        assert!(names.contains(&name), "{name} is offered");
    }

    let tag = session.prj.all_tags().into_iter().find(|t| t.starts_with("-K")).unwrap();
    let number = openecraft_core::parts::catalog()[0].number.clone();
    one_named_step(&mut session, &plugins, "assign_part", json!({ "tag": tag, "number": number, "count": 3, "replace": true }));
    assert!(session.prj.devices[&tag].parts.iter().any(|r| r.number == number));
    let (result, changed) = call(&mut session, &plugins, "assign_part", json!({ "tag": tag, "number": "zzz" }));
    assert!(result.unwrap_err().contains("Unknown part") && !changed);

    one_named_step(&mut session, &plugins, "set_project_info", json!({ "company": "ACME", "properties": { "plant": "Hall A" } }));
    assert_eq!((session.prj.info.company.as_str(), session.prj.info.properties.get("plant").map(String::as_str)), ("ACME", Some("Hall A")));
    let (result, changed) = call(&mut session, &plugins, "set_project_info", json!({ "logo": "C:/logo.png" }));
    assert!(result.unwrap_err().contains("no files here") && !changed, "the editor reads no files for agents");
    // Only an empty logo is none: a blank one is a file name, refused as such.
    let (result, changed) = call(&mut session, &plugins, "set_project_info", json!({ "logo": " " }));
    assert!(result.unwrap_err().contains("no files here") && !changed);
    assert_eq!(editor_effect(&plugins, "set_project_info", &args(json!({ "logo": "a.png" }))), Some(Effect::Read), "refused at once, nothing to allow");
    let (result, changed) = call(&mut session, &plugins, "assign_part", json!({ "tag": tag, "number": number, "count": 1_u64 << 40 }));
    assert!(result.unwrap_err().contains("too large") && !changed, "a quantity beyond u32 does not wrap");

    let block = session.prj.forms.title_blocks.first().map(|f| f.name.clone());
    let block = match block {
        Some(b) => b,
        None => {
            call(&mut session, &plugins, "set_title_block", json!({ "name": "Company", "based_on": "Standard" })).0.unwrap();
            "Company".to_string()
        }
    };
    one_named_step(&mut session, &plugins, "add_title_block_image", json!({ "title_block": block, "x": 2.0, "y": 2.0, "width": 70.0, "height": 12.0 }));
    let (result, _) = call(&mut session, &plugins, "add_title_block_image", json!({ "title_block": block, "path": "a.png", "x": 2.0, "y": 2.0, "width": 70.0, "height": 12.0 }));
    assert!(result.unwrap_err().contains("no files here"));

    let (before, marked) = (project(&session), marks(&session));
    let (info, changed) = call(&mut session, &plugins, "project_info", json!({}));
    let info = info.unwrap();
    assert!(!changed);
    assert_eq!((info["company"].as_str(), info["pages"].as_u64(), info["can_undo"].as_bool()), (Some("ACME"), Some(session.prj.pages.len() as u64), Some(true)));
    assert!(info["errors"].is_u64() && info["unsaved"].is_boolean());
    let (rows, changed) = call(&mut session, &plugins, "table_get", json!({ "table": "devices" }));
    let rows = rows.unwrap();
    assert!(!changed && rows["rows"].as_array().unwrap().iter().any(|r| r["key"] == json!(tag)), "{rows}");
    let (result, changed) = call(&mut session, &plugins, "table_get", json!({ "table": "devices", "path": "devices.csv" }));
    assert!(result.unwrap_err().contains("no files here") && !changed, "the editor writes no files");
    assert_eq!(editor_effect(&plugins, "table_get", &args(json!({ "table": "devices", "path": "devices.csv" }))), Some(Effect::Read), "refused before the user is asked");
    assert_eq!((project(&session), marks(&session)), (before, marked));
}

#[test]
fn undo_and_redo_of_an_agent_move_in_the_history_of_the_editor() {
    let plugins = Plugins::new(Vec::<String>::new());
    let mut session = Session::new(demo_project(), None);
    let before = project(&session);
    let (result, changed, _) = mcp_call(&mut session, &plugins, "set_page", json!({ "page": "1", "description": "Changed by an agent" }));
    assert!(changed && result["isError"] == false, "{result}");
    session.commit(true);
    let after = project(&session);
    let steps = session.history.undo_steps();

    let (result, changed, undone) = mcp_call(&mut session, &plugins, "undo", json!({}));
    assert!(changed && undone && result["isError"] == false, "{result}");
    let answer: Value = serde_json::from_str(text(&result)).unwrap();
    assert_eq!((answer["undone"].as_bool(), answer["can_redo"].as_bool()), (Some(true), Some(true)));
    assert!(!session.commit(true), "an undo is no step of its own");
    assert_eq!((project(&session), session.history.undo_steps()), (before.clone(), steps - 1));

    let (result, _, undone) = mcp_call(&mut session, &plugins, "redo", json!({}));
    assert!(undone && result["isError"] == false, "{result}");
    assert!(!session.commit(true));
    assert_eq!((project(&session), session.history.undo_steps()), (after, steps));

    // The editor's own undo takes back the step of the agent too.
    session.undo();
    assert_eq!(project(&session), before);
}

#[test]
fn an_agent_never_undoes_over_an_open_edit_or_a_step_of_the_user() {
    let plugins = Plugins::new(Vec::<String>::new());
    let mut session = Session::new(demo_project(), None);
    let (result, ..) = mcp_call(&mut session, &plugins, "set_page", json!({ "page": "1", "description": "Changed by an agent" }));
    assert!(result["isError"] == false, "{result}");
    session.commit(true);

    // An edit of the user still open (a drag, a field typed in) survives the agent's undo.
    super::super::open_copy(&mut session, |prj| {
        prj.info.company = "Typed by the user".into();
        Ok(())
    })
    .unwrap();
    let steps = session.history.undo_steps();
    let (result, changed, undone) = mcp_call(&mut session, &plugins, "undo", json!({}));
    assert!(result["isError"] == true && text(&result).contains("editing") && !changed && !undone, "{result}");
    assert!(session.has_open_ops() && session.prj.info.company == "Typed by the user");
    assert_eq!(session.history.undo_steps(), steps);
    // So is one the editor reports busy (the gesture has not reached the session yet).
    let page = session.page;
    let mut work = Tools(&mut session, true);
    let refused = EditorHost::new(&plugins, &mut work, page, Vec::new()).call("redo", &Map::new());
    assert!(refused.unwrap_err().contains("editing"));

    // Once committed the edit is a step of the user, on top of the agent's: the agent leaves it.
    session.commit(true);
    let steps = session.history.undo_steps();
    let (result, changed, _) = mcp_call(&mut session, &plugins, "undo", json!({}));
    assert!(result["isError"] == true && text(&result).contains("made by the user") && !changed, "{result}");
    assert_eq!((session.history.undo_steps(), session.prj.info.company.as_str()), (steps, "Typed by the user"));
    // The user takes it back: the agent's step is next, and the agent may take that back.
    session.undo();
    let (result, _, undone) = mcp_call(&mut session, &plugins, "undo", json!({}));
    assert!(result["isError"] == false && undone, "{result}");
    // Redo brings the agent's step again, not the user's above it.
    let (result, ..) = mcp_call(&mut session, &plugins, "redo", json!({}));
    assert!(result["isError"] == false, "{result}");
    let (result, ..) = mcp_call(&mut session, &plugins, "redo", json!({}));
    assert!(result["isError"] == true && text(&result).contains("made by the user"), "{result}");
}

#[test]
fn a_tool_of_the_headless_server_only_says_why_it_is_not_here() {
    let plugins = Plugins::new(Vec::<String>::new());
    let mut session = Session::new(demo_project(), None);
    let (before, marked) = (project(&session), marks(&session));
    for name in ["save_project", "open_project", "parts_search", "vault_open"] {
        let (described, _, _) = mcp_call(&mut session, &plugins, "describe_tool", json!({ "name": name }));
        assert!(described["isError"] == true && text(&described).contains("headless MCP server"), "{name}: {described}");
        let (called, changed, _) = mcp_call(&mut session, &plugins, name, json!({}));
        assert!(called["isError"] == true && text(&called).contains("headless MCP server") && !changed, "{name}: {called}");
    }
    let (found, _, _) = mcp_call(&mut session, &plugins, "find_tools", json!({ "query": "save project" }));
    let found: Value = serde_json::from_str(text(&found)).unwrap();
    assert!(found["headless_only"].as_array().unwrap().iter().any(|t| t["name"] == "save_project" && t["why"].as_str().unwrap().contains("File menu")), "{found}");
    let (unknown, _, _) = mcp_call(&mut session, &plugins, "describe_tool", json!({ "name": "fly" }));
    assert_eq!(text(&unknown), "unknown tool: fly");
    assert_eq!((project(&session), marks(&session)), (before, marked));
}

#[test]
fn typing_to_the_assistant_does_not_keep_its_undo_waiting() {
    let plugins = Plugins::new(Vec::<String>::new());
    let mut app = App::new(&eframe::CreationContext::_new_kittest(egui::Context::default()));
    app.session = Session::new(demo_project(), None);
    let ctx = egui::Context::default();
    // Enter sent the request: the chat field keeps the focus while the assistant works.
    ctx.memory_mut(|m| m.request_focus(chat_input()));
    let busy = app.input_busy(&ctx);
    assert!(!busy, "typing to the assistant is no edit of the project");
    let (result, ..) = mcp_call(&mut app.session, &plugins, "set_page", json!({ "page": "1", "description": "Changed by the assistant" }));
    assert!(result["isError"] == false, "{result}");
    app.session.commit(true);
    let page = app.session.page;
    let mut work = Tools(&mut app.session, busy);
    let undone = EditorHost::new(&plugins, &mut work, page, Vec::new()).call("undo", &Map::new()).unwrap();
    assert_eq!(undone["undone"], json!(true));
    // A field of the project typed in is an edit.
    ctx.memory_mut(|m| m.request_focus(egui::Id::unique("a property field")));
    assert!(app.input_busy(&ctx));
}

/// The editor on the demo project with a symbol at a coordinate that is no number.
fn app_with_nan() -> App {
    let mut prj = demo_project();
    let page = prj.pages.iter().position(|p| !p.symbols.is_empty()).unwrap();
    prj.pages[page].symbols[0].pos.x = f32::NAN;
    let mut app = App::new(&eframe::CreationContext::_new_kittest(egui::Context::default()));
    app.session = Session::new(prj, None);
    app.closed = false;
    app
}

#[test]
fn a_change_and_a_restore_on_a_page_with_a_nan_lose_nothing() {
    let mut app = app_with_nan();
    let pages = app.session.prj.pages.len();
    app.assistant.checkpoints.push((0, project(&app.session)));
    app.assistant.agent.messages.push(openecraft_assistant::chat::Message::user("Add a page"));
    let steps = app.session.history.undo_steps();
    let (result, changed) = call(&mut app.session, &app.plugins, "add_page", json!({}));
    match result {
        Ok(_) => assert!(changed && app.session.prj.pages.len() == pages + 1 && app.session.history.undo_steps() == steps + 1),
        Err(_) => assert!(!changed && app.session.prj.pages.len() == pages && app.session.history.undo_steps() == steps),
    }
    app.restore_checkpoint(0);
    if app.assistant.agent.notice.is_none() {
        assert_eq!(app.session.prj.pages.len(), pages);
        assert!(app.assistant.agent.messages.is_empty() && app.assistant.checkpoints.is_empty(), "restored: the chat goes back too");
    } else {
        assert_eq!((app.assistant.agent.messages.len(), app.assistant.checkpoints.len()), (1, 1), "not restored: the chat stays");
    }
}

#[test]
fn the_tools_reach_the_project_folder_and_the_writer_of_the_session() {
    use openecraft_core::store::history::Synced;
    let mut session = Session::new(demo_project(), None);
    assert!(Tools(&mut session, false).folder().is_none(), "no folder: no library tools");
    let dir = std::env::temp_dir().join(format!("oec-assistant-folder-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    openecraft_core::store::ProjectFolder::create(&dir.join("plant"), &demo_project()).unwrap();
    let manifest = std::fs::read_dir(dir.join("plant")).unwrap().flatten().map(|e| e.path()).find(|p| openecraft_core::store::layout::is_manifest(p)).unwrap();
    let mut session = Session::new(demo_project(), Some(manifest.display().to_string()));
    let mut work = Tools(&mut session, false);
    assert_eq!(work.folder().map(|(_, d)| d), Some(dir.join("plant")));
    work.note_sync(vec![Synced { kind: "symbol".into(), id: "i".into(), hash: None, prev: Vec::new(), copied: Vec::new() }]);
    assert_eq!(session.writer.synced().len(), 1);
    let plugins = Plugins::new(Vec::<String>::new());
    let mut work = Tools(&mut session, false);
    let host = EditorHost::new(&plugins, &mut work, 0, Vec::new());
    assert!(host.tools().iter().any(|t| t.name == "sync_library"));
    _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_agent_opens_a_page_selects_a_device_and_gets_the_preview_with_each_option() {
    let plugins = Plugins::new(Vec::<String>::new());
    let mut prj = demo_project();
    let index = openecraft_core::index::Index::build(&prj);
    let (tag, main) = index.devices.iter().find_map(|(tag, d)| d.mains.first().filter(|_| !d.auxs.is_empty()).map(|m| (tag.clone(), m.page))).unwrap();
    // A note the print leaves out.
    prj.layers.push(openecraft_core::model::graphics::Layer { print: false, ..openecraft_core::model::graphics::Layer::new("Notes") });
    let note = prj.new_id();
    prj.pages[main].texts.push(openecraft_core::model::TextItem { id: note, pos: openecraft_core::geom::p(40., 40.), text: "hidden note".into(), layer: "Notes".into(), ..Default::default() });
    let mut session = Session::new(prj, None);
    let marked = marks(&session);
    let mut work = Tools(&mut session, false);
    let mut host = EditorHost::new(&plugins, &mut work, 0, Vec::new());
    let mut call = |name: &str, a: Value| {
        let msg = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": a } });
        let reply = mcp::handle(&mut host, &editor_offer(), &msg).unwrap();
        assert_eq!(reply["result"]["isError"], json!(false), "{name}: {reply}");
        reply["result"]["content"][0]["text"].as_str().unwrap().to_string()
    };
    call("open_page", json!({ "device": tag }));
    let selected: Value = serde_json::from_str(&call("set_selection", json!({ "tag": tag }))).unwrap();
    assert_eq!(selected["selected"][0]["tag"], json!(tag));
    let plain = call("preview", json!({}));
    assert!(plain.starts_with("<svg") && plain.contains("viewBox=\"0 0 420 297\"") && plain.contains("#1a3d8f") && !plain.contains("hidden note"));
    let black = call("preview", json!({ "black_white": true }));
    assert!(black != plain && !black.contains("#1a3d8f"), "black and white");
    let centred = call("preview", json!({ "centre_view": true }));
    assert!(!centred.contains("viewBox=\"0 0 420 297\""), "centred on the device");
    assert!(call("preview", json!({ "invisible_objects": true })).contains("hidden note"), "invisible objects");
    let no_refs = call("preview", json!({ "cross_references": false }));
    assert!(no_refs != plain && !no_refs.contains("#1a3d8f"), "without cross references");
    assert_eq!(host.show.as_ref().map(|s| s.0), Some(main), "the editor shows the page and the device");
    drop(host);
    assert_eq!(marks(&session), marked, "steering and previews change nothing");
}

/// A change after a call that opened a page in the same frame keeps that page, where it is
/// now, and the items still on it; a page gone falls back to the page of the panes.
#[test]
fn a_change_keeps_the_page_an_agent_opened_in_the_same_frame() {
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    let mut prj = demo_project();
    let (opened, id) = (prj.pages[2].id, *openecraft_core::ops::all_ids(&prj.pages[2]).first().unwrap());
    // The change deleted the page before the one opened.
    prj.pages.remove(1);
    app.session = Session::new(prj, None);
    app.closed = false;
    app.goto_page(0, 0);
    let changed = Changed { project: true, undone: false };
    let mut view = (2, vec![id, 999_999]);
    app.follow_view(&mut view, Some(opened), changed, None);
    assert_eq!(view, (1, vec![id]), "the page opened, one place up");
    app.follow_view(&mut view, Some(opened), Changed { project: false, undone: false }, None);
    assert_eq!(view, (1, vec![id]), "nothing changed");
    app.follow_view(&mut view, Some(u64::MAX), changed, None);
    assert_eq!(view, app.agent_view(), "the page is gone");
}

/// A frozen page pane keeps its page: the page an agent opened goes to another page pane,
/// and the agent's next calls work on that one, not on the frozen page.
#[test]
fn an_agent_works_in_the_page_pane_its_page_opened_in_when_the_page_is_frozen() {
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    app.session = Session::new(demo_project(), None);
    app.closed = false;
    app.goto_page(0, 0);
    app.run(&ctx, crate::commands::Cmd::FreezePage);
    let id = *openecraft_core::ops::all_ids(&app.session.prj.pages[2]).first().unwrap();
    app.assistant_changed(&ctx, Changed { project: false, undone: false }, Some((2, vec![id])));
    app.run_deferred(&ctx);
    assert_eq!(app.session.page, 0, "the frozen page stays");
    assert_eq!(app.agent_view(), (2, vec![id]), "the page pane the page opened in");
    app.run(&ctx, crate::commands::Cmd::FreezePage);
    assert_eq!(app.agent_view().0, 0, "unfrozen: the page pane worked in");
    // Items and pages no longer there are left out.
    app.editor.selection.insert(999_999);
    assert!(!app.agent_view().1.contains(&999_999));
    app.session.page = app.session.prj.pages.len() + 3;
    assert_eq!(app.agent_view().0, app.session.prj.pages.len() - 1);
}

/// An edit reaches the project folder with its fold, seconds later: the tools on the folder fold it
/// first, and say so instead of answering from the old history when it cannot be folded.
#[test]
fn the_library_tools_read_the_history_with_the_edit_just_made() {
    use openecraft_core::model::{symlib::UserSymbol, SymbolInst};
    use openecraft_core::store::{layout, ProjectFolder};
    let plugins = Plugins::new(Vec::<String>::new());
    let dir = std::env::temp_dir().join(format!("oec-assistant-unfolded-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    ProjectFolder::create(&dir.join("plant"), &Project::default()).unwrap();
    let manifest = std::fs::read_dir(dir.join("plant")).unwrap().flatten().map(|e| e.path()).find(|p| layout::is_manifest(p)).unwrap();
    let mut session = Session::new(Project::default(), None);
    session.replace(ProjectFolder::open(&manifest).unwrap().load().unwrap().project, Some(manifest.display().to_string()), None);
    // The time stands still: no fold comes due by itself.
    session.set_clock(|| 1_796_306_709_120);
    let item = json!({ "kind": "symbol", "key": "user:x" });
    let has_revision = |answer: &Value| answer["revisions"].as_array().unwrap().iter().any(|r| r["hash"] == answer["hash"]);

    super::super::edit_copy(&mut session, "add_symbol", |prj| {
        prj.symbols.push(UserSymbol { key: "user:x".into(), name: "X".into(), ..Default::default() });
        Ok(())
    })
    .unwrap();
    assert!(session.fold_due_in().is_some(), "the edit waits for its fold");
    assert_eq!(editor_effect(&plugins, "library_history", &args(item.clone())), Some(Effect::Read));
    let steps = session.history.undo_steps();
    let (answer, changed) = call(&mut session, &plugins, "library_history", item.clone());
    let answer = answer.unwrap();
    assert!(has_revision(&answer), "{answer}");
    assert!(!changed && !session.dirty() && session.history.undo_steps() == steps, "a read: no step of its own");

    // The next edits need the newest file format, which the user has not agreed to: the fold is held.
    super::super::edit_copy(&mut session, "rename_symbol", |prj| {
        prj.symbols.iter_mut().find(|s| s.key == "user:x").unwrap().name = "X 2".into();
        Ok(())
    })
    .unwrap();
    super::super::edit_copy(&mut session, "place_symbol", |prj| {
        prj.pages[0].symbols.extend([false, true].map(|auxiliary| SymbolInst { id: 900_001 + u64::from(auxiliary), sym: "coil".into(), tag: "-K1".into(), auxiliary, ..Default::default() }));
        Ok(())
    })
    .unwrap();
    let source = dir.join("plant").display().to_string();
    for (name, a) in [("library_history", item.clone()), ("sync_library", json!({ "source": source, "dry_run": true })), ("sync_library", json!({ "source": source }))] {
        let (result, changed) = call(&mut session, &plugins, name, a);
        assert!(result.unwrap_err().contains("out of date") && !changed, "{name}");
    }
    assert!(session.take_raise(), "the editor asks the user");
    // Without what needs the format the folder is written again.
    session.undo();
    let (answer, _) = call(&mut session, &plugins, "library_history", item);
    let answer = answer.unwrap();
    assert!(has_revision(&answer), "{answer}");
    drop(session);
    _ = std::fs::remove_dir_all(&dir);
}
