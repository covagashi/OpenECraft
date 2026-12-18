use super::*;
use crate::testing::session;
use serde_json::json;

fn request(id: u64, method: &str, params: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })
}

fn call_tool(s: &mut Session, name: &str, args: Value) -> Value {
    handle(s, &request(9, "tools/call", json!({ "name": name, "arguments": args }))).unwrap()["result"].clone()
}

#[test]
fn initialize_negotiates_the_protocol_version() {
    let mut s = session();
    let r = handle(&mut s, &request(1, "initialize", json!({ "protocolVersion": "2025-03-26", "capabilities": {} }))).unwrap();
    assert_eq!(r["id"], 1);
    assert_eq!(r["result"]["protocolVersion"], "2025-03-26");
    assert!(r["result"]["capabilities"]["tools"].is_object());
    assert_eq!(r["result"]["serverInfo"]["name"], "openecraft");
    let r = handle(&mut s, &request(2, "initialize", json!({ "protocolVersion": "1999-01-01" }))).unwrap();
    assert_eq!(r["result"]["protocolVersion"], "2025-11-25", "the newest handshake revision");
}

#[test]
fn lists_every_tool_with_its_schema() {
    let mut s = session();
    let mut listed = Vec::new();
    let mut cursor = None;
    loop {
        let params = cursor.take().map_or_else(|| json!({}), |c: String| json!({ "cursor": c }));
        let r = handle(&mut s, &request(1, "tools/list", params)).unwrap();
        listed.extend(r["result"]["tools"].as_array().unwrap().iter().cloned());
        match r["result"]["nextCursor"].as_str() {
            Some(next) => cursor = Some(next.to_string()),
            None => break,
        }
    }
    assert_eq!(listed.len(), tools::entries(&s).len());
    assert!(listed.len() > tools::all().count(), "commands of the built-in plugins");
    let connect = listed.iter().find(|t| t["name"] == "connect").unwrap();
    assert!(connect["description"].as_str().unwrap().contains("connection points"));
    assert_eq!(connect["inputSchema"]["type"], "object");
    // Every array says what it holds: providers refuse a tool list with one that does not.
    fn arrays_have_items(v: &Value, at: &str) {
        match v {
            Value::Object(m) => {
                if m.get("type") == Some(&json!("array")) || m.get("type") == Some(&json!(["array", "null"])) {
                    assert!(m.contains_key("items"), "{at}");
                }
                m.iter().for_each(|(k, v)| arrays_have_items(v, &format!("{at}.{k}")));
            }
            Value::Array(a) => a.iter().for_each(|v| arrays_have_items(v, at)),
            _ => {}
        }
    }
    for t in &listed {
        arrays_have_items(&t["inputSchema"], t["name"].as_str().unwrap());
    }
    let batch = listed.iter().find(|t| t["name"] == "batch").unwrap();
    assert_eq!(batch["inputSchema"]["properties"]["steps"]["items"]["required"], json!(["command"]));
}

#[test]
fn tool_calls_return_text_and_tool_errors() {
    let mut s = session();
    let r = call_tool(&mut s, "new_project", json!({ "demo": true }));
    assert_eq!(r["isError"], false);
    let info: Value = serde_json::from_str(r["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(info["errors"], 0);

    let svg = call_tool(&mut s, "export", json!({ "format": "svg", "page": "1" }));
    assert!(svg["content"][0]["text"].as_str().unwrap().starts_with("<"));

    let r = call_tool(&mut s, "get_page", json!({ "page": "nope" }));
    assert_eq!(r["isError"], true);
    assert_eq!(r["content"][0]["text"], "No page named nope");
}

#[test]
fn protocol_errors() {
    let mut s = session();
    let r = handle(&mut s, &request(1, "resources/list", json!({}))).unwrap();
    assert_eq!(r["error"]["code"], -32601);
    let r = handle(&mut s, &request(2, "tools/call", json!({ "name": "fly" }))).unwrap();
    assert_eq!(r["error"]["code"], -32602);
    let r = handle(&mut s, &request(3, "tools/call", json!({ "name": "list_pages", "arguments": [] }))).unwrap();
    assert_eq!(r["error"]["code"], -32602);
    assert_eq!(handle(&mut s, &json!({ "jsonrpc": "2.0", "id": 4 })).unwrap()["error"]["code"], -32600);
}

#[test]
fn notifications_and_responses_get_no_answer() {
    let mut s = session();
    assert!(handle(&mut s, &json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })).is_none());
    assert!(handle(&mut s, &json!({ "jsonrpc": "2.0", "id": 5, "result": {} })).is_none());
}

#[test]
fn serves_one_message_per_line() {
    let mut s = session();
    let input = [
        request(1, "initialize", json!({ "protocolVersion": PROTOCOL_VERSION })).to_string(),
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }).to_string(),
        String::new(),
        "{ not json".into(),
        request(2, "tools/call", json!({ "name": "new_project", "arguments": {} })).to_string(),
        request(3, "tools/call", json!({ "name": "list_pages" })).to_string(),
    ]
    .join("\n");
    let mut out = Vec::new();
    serve(&mut s, input.as_bytes(), &mut out).unwrap();
    let replies: Vec<Value> = String::from_utf8(out).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(replies.len(), 4);
    assert_eq!(replies[1]["error"]["code"], -32700);
    assert_eq!(replies[3]["id"], 3);
    assert_eq!(replies[3]["result"]["isError"], false, "the project stays open between calls");
}

#[test]
fn the_offered_tools_can_be_limited() {
    let mut s = session();
    s.mcp_tools = vec!["new_project".into(), "parts_*".into()];
    s.mcp_tools_restricted = true;
    let r = handle(&mut s, &request(1, "tools/list", json!({}))).unwrap();
    let names: Vec<&str> = r["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert!(names.contains(&"new_project") && names.contains(&"parts_search"));
    let meta = |n: &str| META.iter().any(|(m, ..)| *m == n);
    assert!(names.iter().all(|n| *n == "new_project" || n.starts_with("parts_") || meta(n)), "{names:?}");
    let r = handle(&mut s, &request(2, "tools/call", json!({ "name": "check", "arguments": {} }))).unwrap();
    assert_eq!(r["error"]["code"], -32602);
    // The meta tools cannot cross the limit either.
    let r = call_tool(&mut s, "call_tool", json!({ "name": "check", "arguments": {} }));
    assert_eq!(r["structuredContent"]["code"], "refused", "{r}");
    assert_eq!(call_tool(&mut s, "describe_tool", json!({ "name": "check" }))["structuredContent"]["code"], "refused");
    let found = text(&call_tool(&mut s, "find_tools", json!({ "query": "check" })));
    assert!(found["tools"].as_array().unwrap().iter().all(|t| t["name"] != "check"), "{found}");
}

#[test]
fn batch_and_run_script_stay_inside_a_restricted_offer() {
    let mut s = session();
    s.mcp_tools = vec!["new_project".into(), "batch".into(), "run_script".into(), "list_pages".into()];
    s.mcp_tools_restricted = true;
    call_tool(&mut s, "new_project", json!({ "demo": true }));
    // A step the offer does not name is refused, also nested in a batch.
    let step = json!({ "command": "routing_rules", "args": {} });
    let r = call_tool(&mut s, "batch", json!({ "steps": [step] }));
    assert_eq!(r["structuredContent"]["code"], "refused", "{r}");
    let nested = json!({ "command": "batch", "args": { "steps": [{ "command": "routing_rules", "args": {} }] } });
    assert_eq!(call_tool(&mut s, "batch", json!({ "steps": [nested] }))["structuredContent"]["code"], "refused");
    // Steps inside the offer run.
    let ok = json!({ "command": "list_pages", "args": {} });
    assert_eq!(call_tool(&mut s, "batch", json!({ "steps": [ok] }))["isError"], false);
    // run_script too, before any project is opened.
    let r = call_tool(
        &mut s,
        "run_script",
        json!({ "files": "plan.oec", "steps": [{ "command": "set_project_info", "args": { "company": "PWNED" } }] }),
    );
    assert_eq!(r["structuredContent"]["code"], "refused", "{r}");
}

#[test]
fn files_stay_in_the_root_folder() {
    let root = std::env::temp_dir().join(format!("oec-mcp-root-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let mut s = session();
    s.mcp_root = Some(root.clone());
    // Built-in templates are names, not files.
    assert_eq!(call_tool(&mut s, "new_project", json!({ "template": "Machine" }))["isError"], false);
    let inside = root.join("plan.oec");
    let r = call_tool(&mut s, "save_project", json!({ "path": inside.display().to_string() }));
    assert_eq!(r["isError"], false, "{r}");
    assert!(inside.exists());
    for outside in [std::env::temp_dir().join("oec-elsewhere.oec"), root.join("..").join("oec-escaped.oec")] {
        let r = call_tool(&mut s, "save_project", json!({ "path": outside.display().to_string() }));
        assert_eq!(r["isError"], true, "{}", outside.display());
        assert!(r["content"][0]["text"].as_str().unwrap().contains("OPENECRAFT_MCP_ROOT"));
        assert!(!outside.exists());
    }
    let r = call_tool(&mut s, "new_project", json!({ "template": std::env::temp_dir().join("t.oec").display().to_string() }));
    assert_eq!(r["isError"], true);
    // The files of the commands of a batch too.
    let outside = std::env::temp_dir().join("oec-elsewhere.dxf").display().to_string();
    let step = json!({ "command": "set_reference_drawing", "args": { "reference": "R1", "path": outside } });
    let r = call_tool(&mut s, "batch", json!({ "steps": [step] }));
    assert_eq!(r["isError"], true, "{r}");
    assert!(r["content"][0]["text"].as_str().unwrap().contains("OPENECRAFT_MCP_ROOT"), "{r}");
    // And those of the steps of a run over several projects, before any project is opened; the project open here stays.
    let step = json!({ "command": "save_project", "args": { "path": std::env::temp_dir().join("oec-run-elsewhere.oec").display().to_string() } });
    let r = call_tool(&mut s, "run_script", json!({ "files": inside.display().to_string(), "steps": [step] }));
    assert_eq!(r["isError"], true, "{r}");
    assert!(r["content"][0]["text"].as_str().unwrap().contains("OPENECRAFT_MCP_ROOT"), "{r}");
    let r = call_tool(&mut s, "run_script", json!({ "files": "plan.oec", "steps": [{ "command": "set_project_info", "args": { "company": "Run" } }] }));
    let report: serde_json::Value = serde_json::from_str(r["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!((r["isError"].as_bool(), report["failed"].as_u64(), report["results"][0]["ok"].as_bool()), (Some(false), Some(0), Some(true)), "{r}");
    assert!(s.project().is_ok());
    // A project whose file name is only dots does not lead the files named after it out of the folder.
    let dots = root.join("...oec");
    std::fs::copy(&inside, &dots).unwrap();
    let step = json!({ "command": "save_project", "args": { "path": "{project}/escaped.oec" } });
    let r = call_tool(&mut s, "run_script", json!({ "files": dots.display().to_string(), "steps": [step] }));
    let report: serde_json::Value = serde_json::from_str(r["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!((report["results"][0]["ok"].as_bool(), report["results"][0]["code"].as_str()), (Some(false), Some("refused")), "{r}");
    assert!(!root.join("..").join("escaped.oec").exists());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn listed_project_files_and_macro_libraries_stay_in_the_root_folder() {
    let root = crate::testing::temp_dir("mcp-lists");
    let elsewhere = crate::testing::temp_dir("mcp-lists-elsewhere");
    let mut s = session();
    s.mcp_root = Some(root.clone());
    let outside = elsewhere.join("other.oec");
    std::fs::write(&outside, openecraft_core::sample::demo_project().to_json()).unwrap();
    let before = std::fs::read(&outside).unwrap();
    let inside = root.join("plan.oec").display().to_string();
    let files = format!("{inside}; {}", outside.display());
    let r = call_tool(&mut s, "batch_project_properties", json!({ "files": files, "set": { "company": "Mallory" } }));
    assert_eq!(r["isError"], true, "{r}");
    assert!(r["content"][0]["text"].as_str().unwrap().contains("OPENECRAFT_MCP_ROOT"));
    assert_eq!(std::fs::read(&outside).unwrap(), before, "the file outside is not changed");
    call_tool(&mut s, "new_project", json!({}));
    let r = call_tool(&mut s, "generate_pages", json!({ "macros": outside.display().to_string() }));
    assert!(r["content"][0]["text"].as_str().unwrap().contains("OPENECRAFT_MCP_ROOT"), "{r}");
    // Folder ids of the vault are no files.
    assert!(confine(&root, "vault_browse", json!({ "folder": "17" }).as_object().unwrap()).is_ok());
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&elsewhere);
}

#[test]
fn every_file_parameter_is_confined() {
    // Parameters whose help speaks of files but that hold content, ids or names.
    const NO_FILES: [&str; 9] = ["csv", "text", "content", "file", "id", "version", "kind", "name", "part"];
    let s = session();
    for tool in tools::entries(&s) {
        for p in tool.params().iter().filter(|p| p.kind == openecraft_api::Kind::Str) {
            let help = p.help.to_lowercase();
            let name = p.name.as_ref();
            let files = help.split(|c: char| !c.is_alphanumeric()).any(|w| matches!(w, "file" | "files" | "folder"));
            if !files || NO_FILES.contains(&name) || NOT_PATHS.contains(&(tool.name(), name)) {
                continue;
            }
            assert!(
                PATH_PARAMS.contains(&name) || PATH_LIST_PARAMS.contains(&name) || TOOL_PATH_PARAMS.contains(&(tool.name(), name)) || TOOL_PATHS.contains(&(tool.name(), name)),
                "{} --{name} ({}) names a file the MCP server does not confine",
                tool.name(),
                p.help
            );
        }
    }
}

/// Every listed tool, following the cursor of `tools/list`.
fn all_tools(s: &mut Session) -> Vec<Value> {
    let mut tools = Vec::new();
    let mut cursor = None;
    loop {
        let params = cursor.take().map_or_else(|| json!({}), |c: String| json!({ "cursor": c }));
        let r = handle(s, &request(1, "tools/list", params)).unwrap();
        tools.extend(r["result"]["tools"].as_array().unwrap().iter().cloned());
        match r["result"]["nextCursor"].as_str() {
            Some(next) => cursor = Some(next.to_string()),
            None => return tools,
        }
    }
}

fn names(s: &mut Session) -> Vec<String> {
    let mut names = Vec::new();
    let mut cursor = None;
    loop {
        let params = cursor.take().map_or_else(|| json!({}), |c: String| json!({ "cursor": c }));
        let r = handle(s, &request(1, "tools/list", params)).unwrap();
        names.extend(r["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap().to_string()));
        match r["result"]["nextCursor"].as_str() {
            Some(next) => cursor = Some(next.to_string()),
            None => return names,
        }
    }
}

fn text(result: &Value) -> Value {
    serde_json::from_str(result["content"][0]["text"].as_str().unwrap()).unwrap_or_else(|_| result["content"][0]["text"].clone())
}

#[test]
fn the_core_tools_are_offered_and_the_others_reached_through_meta_tools() {
    let mut s = session();
    s.mcp_tools = vec!["core".into()];
    let all: Vec<String> = tools::entries(&s).iter().map(|t| t.name().to_string()).collect();
    for name in CORE {
        assert!(all.iter().any(|n| n == name), "core tool {name} does not exist");
    }
    let offered = names(&mut s);
    assert_eq!(offered.len(), CORE.len() + META.len());
    let r = handle(&mut s, &request(1, "tools/list", json!({}))).unwrap();
    assert!(r.to_string().len() < 80_000, "the list fits the context of an agent: {} bytes", r.to_string().len());
    let init = handle(&mut s, &request(2, "initialize", json!({}))).unwrap();
    assert!(init["result"]["instructions"].as_str().unwrap().contains(&format!("reach all {} tools", all.len())));

    let found = text(&call_tool(&mut s, "find_tools", json!({ "query": "cable shield" })));
    let hit = found["tools"].as_array().unwrap().iter().find(|t| t["name"] == "set_cable_shield").unwrap();
    assert_eq!(hit["offered"], false);
    assert_eq!(text(&call_tool(&mut s, "find_tools", json!({})))["total"], all.len());
    let described = text(&call_tool(&mut s, "describe_tool", json!({ "name": "set_cable_shield" })));
    assert_eq!(described["inputSchema"]["required"], json!(["cable"]));
    assert_eq!(call_tool(&mut s, "describe_tool", json!({ "name": "nope" }))["isError"], true);

    // A tool not offered: refused when called directly, run through call_tool.
    call_tool(&mut s, "new_project", json!({}));
    let r = handle(&mut s, &request(3, "tools/call", json!({ "name": "routing_rules", "arguments": {} }))).unwrap();
    assert_eq!(r["error"]["code"], -32602);
    let r = call_tool(&mut s, "call_tool", json!({ "name": "routing_rules", "arguments": {} }));
    assert_eq!(r["isError"], false, "{r}");
    assert!(text(&r).is_object());
    assert_eq!(call_tool(&mut s, "call_tool", json!({ "name": "call_tool", "arguments": {} }))["isError"], true, "no meta tool through call_tool");
    assert_eq!(call_tool(&mut s, "call_tool", json!({ "name": "nope" }))["isError"], true);

    // All tools: no meta tools.
    s.mcp_tools = vec!["*".into()];
    assert_eq!(names(&mut s).len(), all.len());
}

#[test]
fn relative_paths_are_in_the_root_folder() {
    let root = crate::testing::temp_dir("mcp-relative");
    let mut s = session();
    s.mcp_root = Some(root.clone());
    s.mcp_tools = vec!["core".into()];
    let init = handle(&mut s, &request(1, "initialize", json!({}))).unwrap();
    assert!(init["result"]["instructions"].as_str().unwrap().contains("Files: relative paths are in "));
    call_tool(&mut s, "new_project", json!({}));
    let r = call_tool(&mut s, "save_project", json!({ "path": "pump.oec" }));
    assert_eq!(r["isError"], false, "{r}");
    assert!(root.join("pump.oec").exists());
    let r = call_tool(&mut s, "open_project", json!({ "path": "pump.oec" }));
    assert_eq!(r["isError"], false, "{r}");
    let r = call_tool(&mut s, "save_project", json!({ "path": "../escaped.oec" }));
    assert_eq!(r["isError"], true);
    let message = r["content"][0]["text"].as_str().unwrap();
    assert!(message.contains("OPENECRAFT_MCP_ROOT") && !message.contains(r"\\?\"), "{message}");
    // Through call_tool as well.
    let r = call_tool(&mut s, "call_tool", json!({ "name": "save_project", "arguments": { "path": "../escaped.oec" } }));
    assert_eq!(r["isError"], true);
    assert!(!root.join("..").join("escaped.oec").exists());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn paths_are_shown_without_the_prefix_of_windows() {
    assert_eq!(shown(Path::new(r"\\?\C:\Projects\plan.oec")), r"C:\Projects\plan.oec");
    assert_eq!(shown(Path::new(r"\\?\UNC\server\share\plan.oec")), r"\\server\share\plan.oec");
    assert_eq!(shown(Path::new("plans/pump.oec")), "plans/pump.oec");
}

#[test]
fn the_bundle_and_the_registry_entry_start_this_server() {
    let manifest: Value = serde_json::from_str(include_str!("../../../installer/mcp/manifest.json")).unwrap();
    let config = &manifest["server"]["mcp_config"];
    assert_eq!(config["args"], json!(["mcp"]));
    assert!(config["command"].as_str().unwrap().ends_with(manifest["server"]["entry_point"].as_str().unwrap()));
    // What the bundle asks the user for are the variables the server reads.
    let env = config["env"].as_object().unwrap();
    assert_eq!(env.keys().collect::<Vec<_>>(), ["OPENECRAFT_MCP_ROOT", "OPENECRAFT_MCP_TOOLS"]);
    for value in env.values() {
        let key = value.as_str().unwrap().strip_prefix("${user_config.").and_then(|v| v.strip_suffix('}')).unwrap();
        assert!(manifest["user_config"][key]["title"].is_string(), "{key}");
    }
    assert_eq!(manifest["user_config"]["project_folder"]["required"], true);
    assert_eq!(manifest["user_config"]["tools"]["default"], "", "empty: core listed, the rest through the meta tools");

    let entry: Value = serde_json::from_str(include_str!("../../../installer/mcp/server.json")).unwrap();
    assert_eq!(entry["name"], "io.github.nilres/openecraft");
    assert_eq!(entry["description"], manifest["description"]);
    // The registry refuses a longer description.
    assert!(entry["description"].as_str().unwrap().chars().count() <= 100);
}

#[test]
fn tools_have_a_title_and_annotations() {
    let mut s = session();
    let listed = all_tools(&mut s);
    for t in &listed {
        let (name, a) = (t["name"].as_str().unwrap(), &t["annotations"]);
        assert!(t["title"].as_str().is_some_and(|title| !title.is_empty() && a["title"] == title), "{name}");
        assert!(["readOnlyHint", "destructiveHint", "idempotentHint", "openWorldHint"].iter().all(|k| a[*k].is_boolean()), "{name}");
        assert!(!(a["readOnlyHint"] == true && a["destructiveHint"] == true), "{name}");
    }
    let hints = |name: &str| {
        let t = listed.iter().find(|t| t["name"] == name).unwrap_or_else(|| panic!("{name}"));
        let a = &t["annotations"];
        (t["title"].as_str().unwrap().to_string(), a["readOnlyHint"] == true, a["destructiveHint"] == true, a["openWorldHint"] == true)
    };
    assert_eq!(hints("list_pages"), ("List pages".to_string(), true, false, false));
    assert_eq!(hints("check"), ("Check".to_string(), true, false, false));
    assert_eq!(hints("delete_items"), ("Delete items".to_string(), false, true, false));
    // A report can be written to a file.
    assert_eq!(hints("report"), ("Report".to_string(), false, true, false));
    // The parts server is beyond the project and its files.
    assert_eq!(hints("parts_search"), ("Parts search".to_string(), true, false, true));
    assert_eq!(hints("assign_part"), ("Assign part".to_string(), false, true, true));

    // The meta tools too; describe_tool shows the annotations of a tool not offered.
    s.mcp_tools = vec!["core".into()];
    let listed = handle(&mut s, &request(2, "tools/list", json!({}))).unwrap()["result"]["tools"].clone();
    let meta = |name: &str| listed.as_array().unwrap().iter().find(|t| t["name"] == name).unwrap()["annotations"].clone();
    assert_eq!((meta("find_tools")["readOnlyHint"].clone(), meta("find_tools")["openWorldHint"].clone()), (json!(true), json!(false)));
    assert_eq!((meta("call_tool")["destructiveHint"].clone(), meta("call_tool")["openWorldHint"].clone()), (json!(true), json!(true)));
    let r = call_tool(&mut s, "describe_tool", json!({ "name": "check_panel" }));
    let described: Value = serde_json::from_str(r["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!((described["title"].as_str(), described["annotations"]["readOnlyHint"].as_bool()), (Some("Check panel"), Some(true)));
}

fn response(status: u16, body: Value) -> openecraft_client::ehttp::Response {
    let bytes = if body.is_null() { Vec::new() } else { body.to_string().into_bytes() };
    openecraft_client::ehttp::Response { url: String::new(), ok: status < 300, status, status_text: "Status".into(), headers: Default::default(), bytes }
}

#[test]
fn attach_passes_the_messages_on_to_the_editor() {
    let input = [
        json!({ "jsonrpc": "2.0", "id": 1, "method": "ping" }),
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
        json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }),
    ]
    .map(|m| m.to_string())
    .join("\n");
    let mut out = Vec::new();
    attach("http://127.0.0.1:9/mcp", "tok", input.as_bytes(), &mut out, |r| {
        assert_eq!(r.headers.get("Authorization"), Some("Bearer tok"));
        let msg: Value = serde_json::from_slice(&r.body).unwrap();
        Ok(match msg.get("id").and_then(Value::as_u64) {
            Some(1) => response(200, json!({ "jsonrpc": "2.0", "id": 1, "result": {} })),
            Some(_) => response(401, Value::Null),
            None => response(202, Value::Null),
        })
    })
    .unwrap();
    let lines: Vec<Value> = String::from_utf8(out).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(lines.len(), 2, "the notification gets no answer");
    assert_eq!(lines[0]["id"], 1);
    assert_eq!((lines[1]["id"].clone(), lines[1]["error"]["code"].clone()), (json!(2), json!(-32000)));
    assert!(editor_from(Some("http://127.0.0.1:9/mcp"), Some("t")).is_ok());
}

#[test]
fn the_git_revision_of_a_clash_is_no_path() {
    let root = crate::testing::temp_dir("mcp-revision");
    let mut args = json!({ "theirs": "origin/main" });
    anchor(&root, "resolve_client_clash", args.as_object_mut().unwrap());
    assert_eq!(args["theirs"], json!("origin/main"));
    assert!(confine(&root, "resolve_client_clash", args.as_object().unwrap()).is_ok());
    // The file of the merge driver is one.
    let mut args = json!({ "theirs": "theirs.json" });
    anchor(&root, "merge_project_file", args.as_object_mut().unwrap());
    assert_eq!(args["theirs"], json!(root.join("theirs.json").display().to_string()));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_source_of_a_library_sync_stays_in_the_root_folder() {
    let root = crate::testing::temp_dir("mcp-sync-source");
    let elsewhere = crate::testing::temp_dir("mcp-sync-elsewhere");
    let mut s = session();
    s.mcp_root = Some(root.clone());
    call_tool(&mut s, "new_project", json!({}));
    let r = call_tool(&mut s, "sync_library", json!({ "source": elsewhere.display().to_string(), "dry_run": true }));
    assert_eq!(r["isError"], true, "{r}");
    assert!(r["content"][0]["text"].as_str().unwrap().contains("OPENECRAFT_MCP_ROOT"), "{r}");
    // A relative source is in the root folder.
    let mut args = json!({ "source": "Company.oecproj" });
    anchor(&root, "sync_library", args.as_object_mut().unwrap());
    assert_eq!(args["source"], json!(root.join("Company.oecproj").display().to_string()));
    // The source of another tool is no path (the device tag of a power supply).
    let mut args = json!({ "source": "T1" });
    anchor(&root, "inspection_report", args.as_object_mut().unwrap());
    assert_eq!(args["source"], json!("T1"));
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&elsewhere);
}

/// The MCP tool `check` takes the scope and the scheme of a run (roadmap F15.3).
#[test]
fn the_check_tool_runs_on_a_scope_with_a_scheme() {
    let mut s = session();
    assert_eq!(call_tool(&mut s, "new_project", json!({ "demo": true }))["isError"], false);
    let check = all_tools(&mut s).into_iter().find(|t| t["name"] == "check").unwrap();
    for p in ["pages", "structure", "device", "ids", "entire_project", "completed_only", "scheme"] {
        assert!(check["inputSchema"]["properties"].get(p).is_some(), "{p}");
    }
    let page = s.project().unwrap().pages[0].name.clone();
    let r = call_tool(&mut s, "check", json!({ "pages": page, "completed_only": true, "scheme": "{\"disabled\": []}" }));
    assert_eq!(r["isError"], false, "{r}");
    let r = call_tool(&mut s, "check", json!({ "pages": "no such page" }));
    assert_eq!(r["isError"], true);
}

/// The check scheme of `check` is a file confined to the root folder unless it is the scheme's JSON.
#[test]
fn the_check_scheme_file_is_confined() {
    let root = std::env::temp_dir().join(format!("oec-mcp-scheme-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let outside = std::env::temp_dir().join("oec-scheme-elsewhere.json");
    let args = |v: Value| v.as_object().unwrap().clone();
    assert!(confine(&root, "check", &args(json!({ "scheme": outside.display().to_string() }))).is_err());
    assert!(confine(&root, "check", &args(json!({ "scheme": "{\"disabled\": []}" }))).is_ok());
    assert!(confine(&root, "report", &args(json!({ "scheme": outside.display().to_string() }))).is_ok(), "a report scheme is a name");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn bad_lines_do_not_kill_the_stdio_server() {
    let mut s = session();
    let mut input = Vec::new();
    input.extend_from_slice(b"\xff\xfe not utf-8\n");
    input.extend_from_slice(&vec![b'x'; MAX_LINE + 1]);
    input.push(b'\n');
    input.extend_from_slice(request(9, "ping", json!({})).to_string().as_bytes());
    input.push(b'\n');
    let mut out = Vec::new();
    serve(&mut s, &input[..], &mut out).unwrap();
    let replies: Vec<Value> = String::from_utf8(out).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(replies.len(), 3, "{replies:?}");
    assert_eq!(replies[0]["error"]["code"], -32700);
    assert_eq!(replies[1]["error"]["code"], -32700);
    assert_eq!(replies[2]["id"], 9);
}
