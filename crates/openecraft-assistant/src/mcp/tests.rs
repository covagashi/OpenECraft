use super::*;
use crate::host::ProjectHost;
use openecraft_api::Plugins;
use openecraft_core::sample::demo_project;

fn request(id: u64, method: &str, params: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })
}

#[test]
fn the_tools_and_prompts_of_a_host_are_served() {
    let plugins = Plugins::new(Vec::<String>::new());
    let mut prj = demo_project();
    let mut host = ProjectHost::new(&plugins, &mut prj);
    let offer = Offer::core();
    let init = handle(&mut host, &offer, &request(1, "initialize", json!({ "protocolVersion": "2025-03-26" }))).unwrap();
    assert_eq!(init["result"]["protocolVersion"], "2025-03-26");
    assert!(init["result"]["capabilities"]["prompts"].is_object());
    assert!(init["result"]["instructions"].as_str().unwrap().contains("call_tool"));
    let tools = handle(&mut host, &offer, &request(2, "tools/list", json!({}))).unwrap();
    assert!(tools["result"]["tools"].as_array().unwrap().iter().any(|t| t["name"] == "find_tools"));
    let pages = handle(&mut host, &offer, &request(3, "tools/call", json!({ "name": "list_pages" }))).unwrap();
    assert_eq!(pages["result"]["isError"], false);
    let hidden = handle(&mut host, &offer, &request(4, "tools/call", json!({ "name": "routing_rules", "arguments": {} }))).unwrap();
    assert_eq!(hidden["error"]["code"], -32602, "not offered");
    let reached = handle(&mut host, &offer, &request(5, "tools/call", json!({ "name": "call_tool", "arguments": { "name": "routing_rules" } }))).unwrap();
    assert_eq!(reached["result"]["isError"], false, "{reached}");
    let prompts = handle(&mut host, &offer, &request(6, "prompts/list", json!({}))).unwrap();
    assert!(prompts["result"]["prompts"].as_array().unwrap().iter().any(|p| p["name"] == "draw_circuit"));
    let got = handle(
        &mut host,
        &offer,
        &request(7, "prompts/get", json!({ "name": "draw_circuit", "arguments": { "description": "a lamp" } })),
    )
    .unwrap();
    assert!(got["result"]["messages"][0]["content"]["text"].as_str().unwrap().contains("a lamp"));
    assert!(handle(&mut host, &offer, &request(8, "prompts/get", json!({ "name": "fly" }))).unwrap()["error"].is_object());
    assert!(handle(&mut host, &offer, &json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })).is_none());
    assert_eq!(handle(&mut host, &offer, &request(9, "resources/list", json!({}))).unwrap()["error"]["code"], -32601);
}

#[test]
fn the_called_tool_is_named_for_approvals() {
    let msg = request(1, "tools/call", json!({ "name": "call_tool", "arguments": { "name": "add_page", "arguments": { "name": "3" } } }));
    let (tool, args) = called(&msg).unwrap();
    assert_eq!((tool.as_str(), args["name"].as_str()), ("add_page", Some("3")));
    assert!(called(&request(2, "tools/list", json!({}))).is_none());
}

#[test]
fn a_failing_tool_names_the_kind_of_its_error() {
    let plugins = Plugins::new(Vec::<String>::new());
    let mut prj = demo_project();
    let mut host = ProjectHost::new(&plugins, &mut prj);
    let offer = Offer::core();
    let call = |host: &mut ProjectHost, name: &str, arguments: Value| {
        handle(
            host,
            &offer,
            &request(1, "tools/call", json!({ "name": "call_tool", "arguments": { "name": name, "arguments": arguments } })),
        )
        .unwrap()["result"]
            .clone()
    };
    let r = call(&mut host, "rename_device", json!({ "tag": "-NOPE", "new_tag": "-K99" }));
    assert_eq!(r["isError"], true);
    assert_eq!(r["structuredContent"]["code"], "not_found", "{r}");
    assert_eq!(r["structuredContent"]["message"], r["content"][0]["text"]);
    let r = call(&mut host, "no_such_tool", json!({}));
    assert_eq!(r["structuredContent"]["code"], "not_found", "{r}");
    let r = handle(
        &mut host,
        &offer,
        &request(2, "tools/call", json!({ "name": "describe_tool", "arguments": { "name": "no_such_tool" } })),
    )
    .unwrap()["result"]
        .clone();
    assert_eq!(r["structuredContent"]["code"], "not_found", "{r}");
    let r = call(&mut host, "set_page", json!({ "nonsense": 1 }));
    assert_eq!(r["structuredContent"]["code"], "not_found", "an unknown parameter: {r}");
    let r = call(&mut host, "set_page", json!({}));
    assert_eq!(r["structuredContent"]["code"], "not_found", "a missing parameter: {r}");
    // A batch gives the kind of the step that failed.
    let r = call(
        &mut host,
        "batch",
        json!({ "steps": [{ "command": "list_pages" }, { "command": "rename_device", "args": { "tag": "-NOPE", "new_tag": "-K99" } }] }),
    );
    assert_eq!((r["isError"].as_bool(), r["structuredContent"]["code"].as_str()), (Some(true), Some("not_found")), "{r}");
    let ok = call(&mut host, "list_pages", json!({}));
    assert!(ok["structuredContent"].is_object(), "{ok}");
    assert!(!ok["content"][0]["text"].as_str().unwrap().contains("\n  "), "compact JSON: {ok}");
}

fn modern(id: u64, method: &str, mut params: Value) -> Value {
    params["_meta"] = json!({
        "io.modelcontextprotocol/protocolVersion": PROTOCOL_VERSION,
        "io.modelcontextprotocol/clientCapabilities": {},
        "io.modelcontextprotocol/clientInfo": { "name": "test", "version": "1" },
    });
    request(id, method, params)
}

#[test]
fn the_stateless_revision_is_discovered_and_served() {
    let plugins = Plugins::new(Vec::<String>::new());
    let mut prj = demo_project();
    let mut host = ProjectHost::new(&plugins, &mut prj);
    let offer = Offer::core();
    let found = handle(&mut host, &offer, &modern(1, "server/discover", json!({}))).unwrap();
    assert_eq!(found["result"]["supportedVersions"], json!([PROTOCOL_VERSION]), "{found}");
    assert_eq!(found["result"]["resultType"], "complete");
    assert_eq!(found["result"]["cacheScope"], "private");
    assert!(found["result"]["ttlMs"].as_u64().is_some());
    assert_eq!(found["result"]["_meta"]["io.modelcontextprotocol/serverInfo"]["name"], "openecraft");
    let tools = handle(&mut host, &offer, &modern(2, "tools/list", json!({}))).unwrap();
    assert_eq!(tools["result"]["resultType"], "complete");
    assert!(tools["result"]["tools"][0]["annotations"]["idempotentHint"].is_boolean(), "{tools}");
    assert!(tools["result"]["tools"][0]["outputSchema"].is_object());
    let call = handle(&mut host, &offer, &modern(3, "tools/call", json!({ "name": "list_pages" }))).unwrap();
    assert_eq!(call["result"]["isError"], false, "{call}");
    // An unsupported version and a missing capability are refused, with what is supported.
    let mut bad = modern(4, "ping", json!({}));
    bad["params"]["_meta"]["io.modelcontextprotocol/protocolVersion"] = json!("2099-01-01");
    let refused = handle(&mut host, &offer, &bad).unwrap();
    assert_eq!(refused["error"]["code"], -32022, "{refused}");
    assert_eq!(refused["error"]["data"]["requested"], "2099-01-01");
    let mut bare = modern(5, "ping", json!({}));
    bare["params"]["_meta"]
        .as_object_mut()
        .unwrap()
        .remove("io.modelcontextprotocol/clientCapabilities");
    assert_eq!(handle(&mut host, &offer, &bare).unwrap()["error"]["code"], -32602);
    // The handshake revisions still negotiate, newest first.
    for asked in LEGACY_VERSIONS {
        let init = handle(&mut host, &offer, &request(6, "initialize", json!({ "protocolVersion": asked }))).unwrap();
        assert_eq!(init["result"]["protocolVersion"], asked);
    }
    // No hybrid eras: discover without a named version, a version that is no
    // string, a handshake version in the envelope and `initialize` in the
    // stateless envelope are all refused, never served as the other era.
    let mut bare = modern(7, "server/discover", json!({}));
    bare["params"]["_meta"].as_object_mut().unwrap().remove("io.modelcontextprotocol/protocolVersion");
    let refused = handle(&mut host, &offer, &bare).unwrap();
    assert_eq!(refused["error"]["code"], -32022, "{refused}");
    assert_eq!(refused["error"]["data"]["supported"], json!([PROTOCOL_VERSION]));
    let mut numeric = modern(8, "tools/list", json!({}));
    numeric["params"]["_meta"]["io.modelcontextprotocol/protocolVersion"] = json!(20260728);
    assert_eq!(handle(&mut host, &offer, &numeric).unwrap()["error"]["code"], -32602);
    let mut legacy = modern(9, "tools/list", json!({}));
    legacy["params"]["_meta"]["io.modelcontextprotocol/protocolVersion"] = json!("2025-11-25");
    let refused = handle(&mut host, &offer, &legacy).unwrap();
    assert_eq!(refused["error"]["data"]["supported"], json!([PROTOCOL_VERSION]), "{refused}");
    assert_eq!(handle(&mut host, &offer, &modern(10, "initialize", json!({}))).unwrap()["error"]["code"], -32601);
}

#[test]
fn a_restricted_offer_is_a_boundary_for_the_meta_tools() {
    let plugins = Plugins::new(Vec::<String>::new());
    let mut prj = demo_project();
    let mut host = ProjectHost::new(&plugins, &mut prj);
    let offer = Offer::new(vec!["list_pages".into()]);
    let call = |host: &mut ProjectHost, name: &str, arguments: Value| handle(host, &offer, &request(1, "tools/call", json!({ "name": name, "arguments": arguments }))).unwrap();
    assert_eq!(call(&mut host, "list_pages", json!({}))["result"]["isError"], false);
    assert_eq!(call(&mut host, "routing_rules", json!({}))["error"]["code"], -32602);
    let through = call(&mut host, "call_tool", json!({ "name": "routing_rules" }));
    assert_eq!(through["result"]["isError"], true, "call_tool must not cross the offer: {through}");
    assert_eq!(through["result"]["structuredContent"]["code"], "refused");
    let described = call(&mut host, "describe_tool", json!({ "name": "routing_rules" }));
    assert_eq!(described["result"]["structuredContent"]["code"], "refused", "{described}");
    let found = call(&mut host, "find_tools", json!({}));
    let names = found["result"]["structuredContent"]["tools"].as_array().unwrap();
    assert_eq!(names, &[json!("list_pages")], "{found}");
    let found = call(&mut host, "find_tools", json!({ "query": "routing" }));
    assert_eq!(found["result"]["structuredContent"]["total"], 0, "{found}");
    // A restricted offer also refuses headless-only tools rather than explaining them.
    let headless = call(&mut host, "vault_open", json!({}));
    assert_eq!(headless["error"]["code"], -32602, "{headless}");
    // An unrestricted listing still explains why a tool of another server is not here.
    struct EditorLike<'a>(ProjectHost<'a>);
    impl Host for EditorLike<'_> {
        fn tools(&self) -> Vec<host::ToolInfo> { self.0.tools() }
        fn elsewhere(&self) -> &'static [(&'static str, &'static str)] { host::HEADLESS_ONLY }
        fn effect(&self, name: &str, args: &Map<String, Value>) -> Option<openecraft_api::Effect> { self.0.effect(name, args) }
        fn call(&mut self, name: &str, args: &Map<String, Value>) -> Result<Value, String> { self.0.call(name, args) }
    }
    let mut editor = EditorLike(ProjectHost::new(&plugins, &mut prj));
    let listing = Offer::core();
    let explained = handle(&mut editor, &listing, &request(1, "tools/call", json!({ "name": "vault_open" }))).unwrap();
    assert_eq!(explained["result"]["isError"], true, "{explained}");
    assert!(explained["result"]["content"][0]["text"].as_str().unwrap().contains("headless MCP server"), "{explained}");
}

#[test]
fn malformed_messages_and_cursors_are_refused() {
    let plugins = Plugins::new(Vec::<String>::new());
    let mut prj = demo_project();
    let mut host = ProjectHost::new(&plugins, &mut prj);
    let offer = Offer::core();
    for (msg, code) in [
        (json!({ "id": 1, "method": "ping" }), -32600),
        (json!({ "jsonrpc": "1.0", "id": 1, "method": "ping" }), -32600),
        (json!({ "jsonrpc": "2.0", "id": null, "method": "ping" }), -32600),
        (json!({ "jsonrpc": "2.0", "id": 1.5, "method": "ping" }), -32600),
        (json!({ "jsonrpc": "2.0", "id": 1, "method": 3 }), -32600),
        (request(1, "ping", json!([])), -32602),
        (request(1, "tools/list", json!({ "cursor": "soon" })), -32602),
        (request(1, "tools/list", json!({ "cursor": "99999" })), -32602),
        (request(1, "tools/call", json!({ "arguments": {} })), -32602),
        (request(1, "tools/call", json!({ "name": "list_pages", "arguments": [] })), -32602),
        (json!([request(1, "ping", json!({}))]), -32600),
    ] {
        assert_eq!(handle(&mut host, &offer, &msg).unwrap()["error"]["code"], code, "{msg}");
    }
    // A notification runs nothing and answers nothing.
    assert!(handle(&mut host, &offer, &json!({ "jsonrpc": "2.0", "method": "tools/call", "params": { "name": "list_pages" } })).is_none());
}

#[test]
fn lists_page_with_a_cursor() {
    let plugins = Plugins::new(Vec::<String>::new());
    let mut prj = demo_project();
    let mut host = ProjectHost::new(&plugins, &mut prj);
    let offer = Offer::listing(vec!["*".into()]);
    let first = handle(&mut host, &offer, &request(1, "tools/list", json!({}))).unwrap();
    let cursor = first["result"]["nextCursor"].as_str().expect("more tools than one page").to_string();
    let second = handle(&mut host, &offer, &request(2, "tools/list", json!({ "cursor": cursor }))).unwrap();
    let names = |r: &Value| {
        r["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap().to_string())
            .collect::<Vec<_>>()
    };
    assert!(names(&first).iter().all(|n| !names(&second).contains(n)), "pages do not overlap");
}
