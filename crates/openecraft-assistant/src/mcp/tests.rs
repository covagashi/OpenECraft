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
    let got = handle(&mut host, &offer, &request(7, "prompts/get", json!({ "name": "draw_circuit", "arguments": { "description": "a lamp" } }))).unwrap();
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
    let call = |host: &mut ProjectHost, name: &str, arguments: Value| handle(host, &offer, &request(1, "tools/call", json!({ "name": "call_tool", "arguments": { "name": name, "arguments": arguments } }))).unwrap()["result"].clone();
    let r = call(&mut host, "rename_device", json!({ "tag": "-NOPE", "new_tag": "-K99" }));
    assert_eq!(r["isError"], true);
    assert_eq!(r["structuredContent"]["code"], "not_found", "{r}");
    assert_eq!(r["structuredContent"]["message"], r["content"][0]["text"]);
    let r = call(&mut host, "no_such_tool", json!({}));
    assert_eq!(r["structuredContent"]["code"], "not_found", "{r}");
    let r = handle(&mut host, &offer, &request(2, "tools/call", json!({ "name": "describe_tool", "arguments": { "name": "no_such_tool" } }))).unwrap()["result"].clone();
    assert_eq!(r["structuredContent"]["code"], "not_found", "{r}");
    let r = call(&mut host, "set_page", json!({ "nonsense": 1 }));
    assert_eq!(r["structuredContent"]["code"], "not_found", "an unknown parameter: {r}");
    let r = call(&mut host, "set_page", json!({}));
    assert_eq!(r["structuredContent"]["code"], "failed", "{r}");
    // A batch gives the kind of the step that failed.
    let r = call(&mut host, "batch", json!({ "steps": [{ "command": "list_pages" }, { "command": "rename_device", "args": { "tag": "-NOPE", "new_tag": "-K99" } }] }));
    assert_eq!((r["isError"].as_bool(), r["structuredContent"]["code"].as_str()), (Some(true), Some("not_found")), "{r}");
    let ok = call(&mut host, "list_pages", json!({}));
    assert!(ok.get("structuredContent").is_none(), "{ok}");
}
