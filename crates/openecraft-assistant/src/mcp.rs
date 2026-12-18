//! The Model Context Protocol for the tools of a [`Host`]: JSON-RPC 2.0, stateless
//! since protocol `2026-07-28` (`server/discover`, version and client capabilities in
//! the `_meta` of every request), with the handshake of the earlier revisions
//! (`initialize`, then `tools/list`, `tools/call`, `prompts/list`, `prompts/get`)
//! kept for clients that still speak them. The command line serves it on stdin /
//! stdout for a project file, the editor over HTTP for the open project
//! ([`crate::endpoint`]). Texts for the agent are English.

use crate::host::{self, Host, Offer};
use serde_json::{json, Map, Value};

/// The newest protocol revision: stateless, no `initialize` handshake.
pub const PROTOCOL_VERSION: &str = "2026-07-28";
/// The revisions with an `initialize` handshake, newest first.
pub const LEGACY_VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
/// Every revision this server speaks.
pub const SUPPORTED_VERSIONS: [&str; 5] = [PROTOCOL_VERSION, "2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

const META_VERSION: &str = "io.modelcontextprotocol/protocolVersion";
const META_CAPABILITIES: &str = "io.modelcontextprotocol/clientCapabilities";
const META_SERVER_INFO: &str = "io.modelcontextprotocol/serverInfo";
/// Tools or prompts of one `tools/list` / `prompts/list` page.
const PAGE: usize = 100;
/// How long a client may cache a list or the discovery answer. The offer depends
/// on the caller, so the scope is private.
const CACHE_TTL_MS: u64 = 60_000;

pub fn error(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

pub fn error_with(id: Value, code: i64, message: &str, data: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message, "data": data } })
}

/// The method of a message.
pub fn method(msg: &Value) -> Option<&str> {
    msg.get("method").and_then(Value::as_str)
}

/// The tool a `tools/call` message runs and with what (`call_tool` runs the one it
/// names), for hosts that ask their user first.
pub fn called(msg: &Value) -> Option<(String, Map<String, Value>)> {
    if method(msg) != Some("tools/call") || !msg.get("id").is_some_and(valid_id) {
        return None;
    }
    let params = msg.get("params")?;
    let name = params.get("name").and_then(Value::as_str)?;
    let args = params.get("arguments").and_then(Value::as_object).cloned().unwrap_or_default();
    host::target(name, &args).ok()
}

/// A request id: a string or an integer, never null.
fn valid_id(id: &Value) -> bool {
    id.is_string() || id.as_i64().is_some() || id.as_u64().is_some()
}

/// The protocol revision a request names in its `_meta`, if it names one.
fn meta_version(params: &Map<String, Value>) -> Option<&str> {
    params.get("_meta")?.get(META_VERSION)?.as_str()
}

/// Answer to one message; `None` for notifications and responses.
pub fn handle(host: &mut dyn Host, offer: &Offer, msg: &Value) -> Option<Value> {
    let Some(msg) = msg.as_object() else {
        return Some(error(Value::Null, -32600, "invalid request: one JSON-RPC message object per request"));
    };
    let id = msg.get("id").cloned();
    let reply_id = id.clone().filter(valid_id).unwrap_or(Value::Null);
    if msg.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return Some(error(reply_id, -32600, "invalid request: \"jsonrpc\" must be \"2.0\""));
    }
    let Some(method) = msg.get("method").and_then(Value::as_str) else {
        // The server sends no requests, so responses of the client need no answer.
        let response = msg.contains_key("result") || msg.contains_key("error");
        return (!response).then(|| error(reply_id, -32600, "invalid request: \"method\" must be a string"));
    };
    // No id: a notification, which never gets an answer and runs no tool.
    let id = id?;
    if !valid_id(&id) {
        return Some(error(Value::Null, -32600, "invalid request: \"id\" must be a string or an integer"));
    }
    let params = match msg.get("params") {
        None => Map::new(),
        Some(Value::Object(params)) => params.clone(),
        Some(_) => return Some(error(id, -32602, "invalid params: \"params\" must be an object")),
    };
    if params.get("_meta").is_some_and(|meta| !meta.is_object()) {
        return Some(error(id, -32602, "invalid params: \"_meta\" must be an object"));
    }
    // A request of the stateless revision names its version in `_meta`; a client of
    // an earlier revision handshakes with `initialize` instead. A version named
    // there is a string of the stateless revision or the request is refused: it
    // never silently falls back to a handshake revision.
    let named = params.get("_meta").and_then(|meta| meta.get(META_VERSION));
    if named.is_some_and(|v| !v.is_string()) {
        return Some(error(id, -32602, "invalid params: io.modelcontextprotocol/protocolVersion must be a string"));
    }
    let modern = method == "server/discover" || meta_version(&params).is_some();
    if modern {
        match meta_version(&params) {
            Some(PROTOCOL_VERSION) => {}
            asked => {
                return Some(error_with(
                    id,
                    -32022,
                    &format!("unsupported protocol version: {}", asked.unwrap_or("none named")),
                    json!({ "supported": [PROTOCOL_VERSION], "requested": asked }),
                ));
            }
        }
        let capabilities = params.get("_meta").and_then(|meta| meta.get(META_CAPABILITIES));
        if !capabilities.is_some_and(Value::is_object) {
            return Some(error(id, -32602, "invalid params: _meta must carry io.modelcontextprotocol/clientCapabilities"));
        }
    }
    let result = match method {
        "server/discover" => Ok(discover(&*host, offer)),
        // The handshake belongs to the earlier revisions only.
        "initialize" if !modern => Ok(initialize(&*host, offer, &params)),
        // `ping` was removed in the stateless revision; the handshake revisions keep it.
        "ping" if !modern => Ok(json!({})),
        "tools/list" => list(&params, host::listed(&*host, offer).iter().map(|t| t.describe()).collect(), "tools"),
        "tools/call" => call(host, offer, &params, false),
        "prompts/list" => list(&params, host.prompts().as_array().cloned().unwrap_or_default(), "prompts"),
        "prompts/get" => prompt(&*host, &params),
        _ => Err((-32601, format!("method not found: {method}"))),
    };
    Some(match result {
        Ok(mut result) => {
            if modern {
                finish(&mut result, matches!(method, "server/discover" | "tools/list" | "prompts/list"));
            }
            json!({ "jsonrpc": "2.0", "id": id, "result": result })
        }
        Err((code, message)) => error(id, code, &message),
    })
}

/// The fields every result of the stateless revision carries, and the cache hints
/// of the list and discovery results.
fn finish(result: &mut Value, cacheable: bool) {
    let Some(result) = result.as_object_mut() else {
        return;
    };
    result.insert("resultType".into(), json!("complete"));
    let meta = result.entry("_meta").or_insert_with(|| json!({}));
    if let Some(meta) = meta.as_object_mut() {
        meta.insert(META_SERVER_INFO.into(), server_info());
    }
    if cacheable {
        result.insert("ttlMs".into(), json!(CACHE_TTL_MS));
        result.insert("cacheScope".into(), json!("private"));
    }
}

fn server_info() -> Value {
    json!({ "name": "openecraft", "title": "OpenECraft", "version": env!("CARGO_PKG_VERSION") })
}

fn capabilities() -> Value {
    json!({ "tools": { "listChanged": false }, "prompts": { "listChanged": false } })
}

fn instructions(host: &dyn Host, offer: &Offer) -> String {
    let mut instructions = host.instructions();
    if offer.restricted {
        instructions += " Only the tools this server offers can be found, described and called, also through find_tools, describe_tool and call_tool.";
    } else if !offer.all() {
        let all = host.tools().len();
        instructions += &format!(" The list offers the tools for schematics; find_tools, describe_tool and call_tool reach all {all} tools.");
    }
    instructions
}

/// `server/discover` of the stateless revision: versions, capabilities, identity.
fn discover(host: &dyn Host, offer: &Offer) -> Value {
    json!({
        "supportedVersions": [PROTOCOL_VERSION],
        "capabilities": capabilities(),
        "instructions": instructions(host, offer),
    })
}

fn initialize(host: &dyn Host, offer: &Offer, params: &Map<String, Value>) -> Value {
    let asked = params.get("protocolVersion").and_then(Value::as_str).unwrap_or_default();
    let version = LEGACY_VERSIONS.into_iter().find(|v| *v == asked).unwrap_or(LEGACY_VERSIONS[0]);
    json!({
        "protocolVersion": version,
        "capabilities": capabilities(),
        "serverInfo": server_info(),
        "instructions": instructions(host, offer),
    })
}

/// One page of a list, in the order given; the cursor is the offset of the next page.
fn list(params: &Map<String, Value>, items: Vec<Value>, key: &str) -> Result<Value, (i64, String)> {
    let offset = match params.get("cursor") {
        None | Some(Value::Null) => 0,
        Some(Value::String(cursor)) => cursor
            .parse::<usize>()
            .map_err(|_| (-32602, format!("invalid cursor: {}", cursor.chars().take(64).collect::<String>())))?,
        Some(_) => return Err((-32602, "invalid params: \"cursor\" must be a string".into())),
    };
    if offset > items.len() {
        return Err((-32602, format!("invalid cursor: {offset}")));
    }
    let total = items.len();
    let page: Vec<Value> = items.into_iter().skip(offset).take(PAGE).collect();
    let mut result = json!({ key: page });
    if offset + PAGE < total {
        result["nextCursor"] = json!((offset + PAGE).to_string());
    }
    Ok(result)
}

/// The result of a tool: its value as structured content, and the same as compact
/// JSON text for clients that only read text. A value that is no object is wrapped
/// as `{"result": …}`, as the `outputSchema` of every tool says.
fn value_result(mut value: Value) -> Value {
    host::tidy(&mut value);
    let text = match &value {
        Value::String(text) => text.clone(),
        _ => serde_json::to_string(&value).unwrap_or_default(),
    };
    let structured = if value.is_object() { value } else { json!({ "result": value }) };
    json!({ "content": [{ "type": "text", "text": text }], "structuredContent": structured, "isError": false })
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

fn arguments(params: &Map<String, Value>) -> Result<Map<String, Value>, (i64, String)> {
    match params.get("arguments") {
        None | Some(Value::Null) => Ok(Map::new()),
        Some(Value::Object(map)) => Ok(map.clone()),
        Some(_) => Err((-32602, "invalid params: \"arguments\" must be an object".into())),
    }
}

/// A call of a tool. `call_tool` runs the tool it names, within the same offer:
/// a restricted offer is a boundary no meta tool crosses.
fn call(host: &mut dyn Host, offer: &Offer, params: &Map<String, Value>, via_meta: bool) -> Result<Value, (i64, String)> {
    openecraft_core::error_kind::clear();
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .filter(|n| !n.trim().is_empty())
        .ok_or((-32602, "invalid params: missing tool name".to_string()))?;
    let args = arguments(params)?;
    if host::is_meta(offer, name) {
        if name == "call_tool" {
            let (inner, inner_args) = host::target(name, &args).map_err(|e| (-32602, e))?;
            if host::is_meta(offer, &inner) {
                return Ok(error_result(openecraft_api::ErrorKind::Refused, "call_tool cannot call a meta tool; call the tool itself"));
            }
            let inner_params: Map<String, Value> = [("name".into(), json!(inner)), ("arguments".into(), Value::Object(inner_args))]
                .into_iter()
                .collect();
            // call_tool answers with the result of the tool it called.
            return Ok(call(host, offer, &inner_params, true).unwrap_or_else(|(_, message)| failed(message)));
        }
        return Ok(match host::meta(&*host, offer, name, &args) {
            Some(Ok(value)) => value_result(value),
            Some(Err(e)) => failed(e),
            None => error_result(openecraft_api::ErrorKind::NotFound, &format!("unknown tool: {name}")),
        });
    }
    // A restricted offer (`OPENECRAFT_MCP_TOOLS`) is a hard boundary even for
    // tools of another server; an unrestricted listing still explains those first.
    if !offer.reaches(name) {
        return Err((
            -32602,
            openecraft_api::coded(
                openecraft_api::ErrorKind::Refused,
                format!("{name} is not among the tools this MCP server offers (OPENECRAFT_MCP_TOOLS)"),
            ),
        ));
    }
    if !host.tools().iter().any(|t| t.name == name) {
        // A tool of another server is a result that says where it is, not a protocol error.
        if host::elsewhere(host.elsewhere(), name).is_some() {
            return Ok(failed(host::missing(&*host, name)));
        }
        return Err((-32602, openecraft_api::coded(openecraft_api::ErrorKind::NotFound, format!("unknown tool: {name}"))));
    }
    // Directly, only the listed tools; through `call_tool`, every tool the offer reaches.
    if !via_meta && !offer.offers(name) {
        return Err((-32602, openecraft_api::coded(openecraft_api::ErrorKind::NotFound, format!("unknown tool: {name}"))));
    }
    // Tool errors are results the agent can react to, not protocol errors.
    Ok(match host.call(name, &args) {
        Ok(value) => value_result(value),
        Err(e) => failed(e),
    })
}

fn prompt(host: &dyn Host, params: &Map<String, Value>) -> Result<Value, (i64, String)> {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .filter(|n| !n.trim().is_empty())
        .ok_or((-32602, "invalid params: missing prompt name".to_string()))?;
    let args = arguments(params)?;
    let text = host.prompt(name, &args).map_err(|e| (-32602, e))?;
    let mut result = json!({ "messages": [{ "role": "user", "content": { "type": "text", "text": text } }] });
    if let Some(description) = host
        .prompts()
        .as_array()
        .and_then(|l| l.iter().find(|p| p["name"] == name))
        .and_then(|p| p.get("description"))
        .filter(|d| d.is_string())
    {
        result["description"] = description.clone();
    }
    Ok(result)
}

#[cfg(test)]
mod tests;
