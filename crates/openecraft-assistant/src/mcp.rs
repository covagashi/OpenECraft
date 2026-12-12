//! The Model Context Protocol for the tools of a [`Host`]: JSON-RPC 2.0 with
//! `initialize`, `tools/list`, `tools/call`, `prompts/list` and `prompts/get`. The
//! command line serves it on stdin / stdout for a project file, the editor over HTTP
//! for the open project ([`crate::endpoint`]). Texts for the agent are English.

use crate::host::{self, Host, Offer};
use serde_json::{json, Map, Value};

pub const PROTOCOL_VERSION: &str = "2025-06-18";
const SUPPORTED: [&str; 3] = [PROTOCOL_VERSION, "2025-03-26", "2024-11-05"];

pub fn error(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

/// The method and arguments of a message.
pub fn method(msg: &Value) -> Option<&str> {
    msg.get("method").and_then(Value::as_str)
}

/// The tool a `tools/call` message runs and with what (`call_tool` runs the one it
/// names), for hosts that ask their user first.
pub fn called(msg: &Value) -> Option<(String, Map<String, Value>)> {
    if method(msg) != Some("tools/call") {
        return None;
    }
    let params = msg.get("params")?;
    let name = params.get("name").and_then(Value::as_str)?;
    let args = params.get("arguments").and_then(Value::as_object).cloned().unwrap_or_default();
    host::target(name, &args).ok()
}

/// Answer to one message; `None` for notifications and responses.
pub fn handle(host: &mut dyn Host, offer: &Offer, msg: &Value) -> Option<Value> {
    let id = msg.get("id").cloned();
    let Some(method) = method(msg) else {
        // The server sends no requests, so responses of the client need no answer.
        let response = msg.get("result").is_some() || msg.get("error").is_some();
        return (!response).then(|| error(id.unwrap_or(Value::Null), -32600, "invalid request"));
    };
    let id = id?;
    let params = msg.get("params").cloned().unwrap_or_else(|| json!({}));
    let result = match method {
        "initialize" => Ok(initialize(&*host, offer, &params)),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": host::listed(&*host, offer).iter().map(|t| t.describe()).collect::<Vec<_>>() })),
        "tools/call" => call(host, offer, &params, false),
        "prompts/list" => Ok(json!({ "prompts": host.prompts() })),
        "prompts/get" => prompt(&*host, &params),
        _ => Err((-32601, format!("method not found: {method}"))),
    };
    Some(match result {
        Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
        Err((code, message)) => error(id, code, &message),
    })
}

fn initialize(host: &dyn Host, offer: &Offer, params: &Value) -> Value {
    let asked = params.get("protocolVersion").and_then(Value::as_str).unwrap_or_default();
    let version = SUPPORTED.into_iter().find(|v| *v == asked).unwrap_or(PROTOCOL_VERSION);
    let mut instructions = host.instructions();
    if !offer.all() {
        let all = host.tools().len();
        instructions += &format!(" The list offers the tools for schematics; find_tools, describe_tool and call_tool reach all {all} tools.");
    }
    json!({
        "protocolVersion": version,
        "capabilities": { "tools": { "listChanged": false }, "prompts": { "listChanged": false } },
        "serverInfo": { "name": "openecraft", "title": "OpenECraft", "version": env!("CARGO_PKG_VERSION") },
        "instructions": instructions,
    })
}

fn text_result(text: String, is_error: bool) -> Value {
    json!({ "content": [{ "type": "text", "text": text }], "isError": is_error })
}

/// The result of a tool that failed: the text, and the kind of the error as `code` of the structured content
/// (`not_found`, `locked`, …; `failed` for any other error, see `openecraft_api::ErrorKind`).
pub fn error_result(kind: openecraft_api::ErrorKind, text: &str) -> Value {
    json!({ "content": [{ "type": "text", "text": text }], "structuredContent": { "code": kind.code(), "message": text }, "isError": true })
}

/// [`error_result`] of the kind the error `text` was named with.
fn failed(text: String) -> Value {
    error_result(openecraft_api::kind_of(&text), &text)
}

/// A call of a tool; `any`: also of one not offered (`call_tool`).
fn call(host: &mut dyn Host, offer: &Offer, params: &Value, any: bool) -> Result<Value, (i64, String)> {
    openecraft_core::error_kind::clear();
    let name = params.get("name").and_then(Value::as_str).ok_or((-32602, "missing tool name".to_string()))?;
    let args = match params.get("arguments") {
        None | Some(Value::Null) => Map::new(),
        Some(Value::Object(map)) => map.clone(),
        Some(_) => return Err((-32602, "arguments must be an object".into())),
    };
    if !any && host::is_meta(offer, name) {
        if name == "call_tool" {
            // call_tool answers with the result of the tool it called.
            let inner = json!({ "name": args.get("name").and_then(Value::as_str).unwrap_or_default().trim(), "arguments": args.get("arguments").cloned().unwrap_or(Value::Null) });
            return Ok(call(host, offer, &inner, true).unwrap_or_else(|(_, message)| failed(message)));
        }
        return Ok(match host::meta(&*host, offer, name, &args) {
            Some(Ok(value)) => text_result(serde_json::to_string_pretty(&value).unwrap_or_default(), false),
            Some(Err(e)) => failed(e),
            None => error_result(openecraft_api::ErrorKind::NotFound, &format!("unknown tool: {name}")),
        });
    }
    if !(any || offer.offers(name)) || !host.tools().iter().any(|t| t.name == name) {
        // A tool of another server is a result that says where it is, not a protocol error.
        if host::elsewhere(host.elsewhere(), name).is_some() {
            return Ok(failed(host::missing(&*host, name)));
        }
        return Err((-32602, openecraft_api::coded(openecraft_api::ErrorKind::NotFound, format!("unknown tool: {name}"))));
    }
    // Tool errors are results the agent can react to, not protocol errors.
    Ok(match host.call(name, &args) {
        Ok(Value::String(text)) => text_result(text, false),
        Ok(mut value) => {
            host::tidy(&mut value);
            text_result(serde_json::to_string_pretty(&value).unwrap_or_default(), false)
        }
        Err(e) => failed(e),
    })
}

fn prompt(host: &dyn Host, params: &Value) -> Result<Value, (i64, String)> {
    let name = params.get("name").and_then(Value::as_str).ok_or((-32602, "missing prompt name".to_string()))?;
    let args = params.get("arguments").and_then(Value::as_object).cloned().unwrap_or_default();
    let text = host.prompt(name, &args).map_err(|e| (-32602, e))?;
    let description = host.prompts().as_array().and_then(|l| l.iter().find(|p| p["name"] == name).map(|p| p["description"].clone())).unwrap_or(Value::Null);
    Ok(json!({ "description": description, "messages": [{ "role": "user", "content": { "type": "text", "text": text } }] }))
}

#[cfg(test)]
mod tests;
