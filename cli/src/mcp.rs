//! Model Context Protocol server of the command line: JSON-RPC 2.0, one message per
//! line on stdin / stdout (`openecraft_assistant::mcp`, shared with the editor). Offers
//! the core tools of [`crate::tools`] for schematics and reaches the others through
//! `find_tools`, `describe_tool` and `call_tool` (all of them with
//! `OPENECRAFT_MCP_TOOLS=*`); the session (open project, undo history, parts server)
//! lives as long as the connection. Texts for the agent are English like the rest of
//! the protocol. With `--attach` it passes the messages on to the running editor.

use crate::session::Session;
use crate::tools;
use openecraft_api::Effect;
use openecraft_assistant::host::{Host, Offer, ToolInfo, INSTRUCTIONS};
use openecraft_assistant::mcp;
use serde_json::{Map, Value};
use std::io::{BufRead, Write};
use std::path::{Component, Path, PathBuf};

#[cfg(test)]
pub use mcp::PROTOCOL_VERSION;
#[cfg(test)]
pub use openecraft_assistant::host::{CORE, META};

/// Names of the tools to offer, from `OPENECRAFT_MCP_TOOLS` (comma separated; `parts_*`
/// for all tools starting with `parts_`, `core` for [`CORE`], `*` for all). Without it
/// the core tools: the list of all of them is too long for the context of an agent.
pub fn tools_from_env() -> Vec<String> {
    let names: Vec<String> = std::env::var("OPENECRAFT_MCP_TOOLS").unwrap_or_default().split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
    if names.is_empty() { vec!["core".into()] } else { names }
}

/// Folder the files of the MCP tools must be in, from `OPENECRAFT_MCP_ROOT` (`*`:
/// anywhere); default the working folder. An agent misled by text it reads cannot
/// read or overwrite files elsewhere (other projects, settings, plugin folders).
pub fn root_from_env() -> Option<PathBuf> {
    match std::env::var("OPENECRAFT_MCP_ROOT").unwrap_or_default().trim() {
        "*" => None,
        "" => std::env::current_dir().ok(),
        dir => Some(PathBuf::from(dir)),
    }
}

/// Parameters of the tools that name files or folders.
const PATH_PARAMS: [&str; 13] = ["path", "output", "folder", "database", "target", "template", "macros", "logo", "base", "ours", "theirs", "board", "workspaces"];

/// Parameters of one tool that name a file unless they hold its content (JSON, starting with `{`), where the
/// same name is no file in other tools (the check scheme of `check`, the report scheme of `report`).
const TOOL_PATH_PARAMS: [(&str, &str); 2] = [("check", "scheme"), ("run_script", "script")];

/// Parameters of the tools that name several files, separated by `;`.
const PATH_LIST_PARAMS: [&str; 1] = ["files"];

/// Parameters that are ids of the vault, a format, the content of a file or a git revision, not files
/// (tool, parameter).
const NOT_PATHS: [(&str, &str); 5] = [("vault_browse", "folder"), ("vault_upload", "folder"), ("convert_project", "format"), ("create_symbol_from_image", "data"), ("resolve_client_clash", "theirs")];

/// A path as people write it: without the `\\?\` prefix of a canonical Windows path.
fn shown(path: &Path) -> String {
    openecraft_core::fsys::display_path(path)
}

/// The values of the file and folder parameters of a call of the tool `tool`, each
/// with its parameter name.
fn path_values<'a>(tool: &str, args: &'a Map<String, Value>) -> Vec<(&'a str, &'a str)> {
    let named = args.iter().filter(|(name, _)| !NOT_PATHS.contains(&(tool, name.as_str())));
    named
        .filter_map(|(name, value)| Some((name.as_str(), value.as_str()?)))
        .flat_map(|(name, value)| {
            let list = PATH_LIST_PARAMS.contains(&name);
            let own = TOOL_PATH_PARAMS.contains(&(tool, name)) && !value.trim_start().starts_with('{');
            let values: Vec<&str> = if list { value.split(';').collect() } else if PATH_PARAMS.contains(&name) || own { vec![value] } else { Vec::new() };
            values.into_iter().map(move |v| (name, v.trim()))
        })
        // Built-in templates are names, not files.
        .filter(|(name, path)| !path.is_empty() && (*name != "template" || path.contains(['/', '\\']) || [".oec", ".oecp", ".oecz"].iter().any(|e| path.to_lowercase().ends_with(e))))
        .collect()
}

/// Relative file and folder parameters of a call are relative to `root`, not to the
/// folder the client started the server in (Claude Desktop and others choose it).
fn anchor(root: &Path, tool: &str, args: &mut Map<String, Value>) {
    let relative: Vec<(String, String)> = path_values(tool, args).into_iter().filter(|(_, p)| Path::new(p).is_relative()).map(|(n, p)| (n.to_string(), p.to_string())).collect();
    for (name, path) in relative {
        let Some(Value::String(value)) = args.get_mut(&name) else { continue };
        let full = root.join(&path).display().to_string();
        *value = if PATH_LIST_PARAMS.contains(&name.as_str()) {
            value.split(';').map(|v| if v.trim() == path { full.clone() } else { v.trim().to_string() }).collect::<Vec<_>>().join("; ")
        } else {
            full
        };
    }
}

/// The absolute path without `.` and `..`, its existing part with symbolic links
/// resolved.
pub(crate) fn resolve(path: &Path) -> PathBuf {
    let full = if path.is_absolute() { path.to_path_buf() } else { std::env::current_dir().unwrap_or_default().join(path) };
    let mut out = PathBuf::new();
    for c in full.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            c => out.push(c),
        }
    }
    let mut missing = Vec::new();
    let mut existing = out.as_path();
    while !existing.exists() {
        let (Some(name), Some(parent)) = (existing.file_name(), existing.parent()) else { break };
        missing.push(name.to_owned());
        existing = parent;
    }
    let mut resolved = existing.canonicalize().unwrap_or_else(|_| existing.to_path_buf());
    resolved.extend(missing.iter().rev());
    resolved
}

/// The file and folder parameters of a call of the tool `tool` lie in `root`.
fn confine(root: &Path, tool: &str, args: &Map<String, Value>) -> Result<(), String> {
    let root = resolve(root);
    for (_, path) in path_values(tool, args) {
        if !resolve(Path::new(path)).starts_with(&root) {
            return Err(openecraft_api::coded(openecraft_api::ErrorKind::Refused, format!("{} is outside {}, the folder this MCP server may use (OPENECRAFT_MCP_ROOT)", shown(Path::new(path)), shown(&root))));
        }
    }
    Ok(())
}

/// Relative file and folder parameters of a call of `tool` in `root` ([`anchor`]), files outside it refused
/// ([`confine`]): for the steps of `batch` and `run_script`, which name their files as they would alone.
pub(crate) fn confine_call(root: &Path, tool: &str, args: &mut Map<String, Value>) -> Result<(), String> {
    anchor(root, tool, args);
    confine(root, tool, args)
}

/// The tools of the session for the protocol: relative files are in the root folder,
/// files outside it are refused.
struct Cli<'a>(&'a mut Session);

impl Cli<'_> {
    fn run(&mut self, name: &str, args: &Map<String, Value>) -> Result<Value, String> {
        let tool = tools::lookup(self.0, name).ok_or_else(|| openecraft_api::coded(openecraft_api::ErrorKind::NotFound, format!("unknown tool: {name}")))?;
        let mut args = args.clone();
        if let Some(root) = self.0.mcp_root.clone() {
            anchor(&root, name, &mut args);
            confine(&root, name, &args)?;
            // The commands of a batch name their files as they would alone.
            if name == openecraft_api::output::BATCH.name {
                for step in args.get_mut("steps").and_then(Value::as_array_mut).into_iter().flatten() {
                    let command = step.get("command").and_then(Value::as_str).unwrap_or_default().to_string();
                    if let Some(step_args) = step.get_mut("args").and_then(Value::as_object_mut) {
                        confine_call(&root, &command, step_args)?;
                    }
                }
            }
        }
        tools::call(self.0, tool, &args)
    }
}

impl Host for Cli<'_> {
    fn tools(&self) -> Vec<ToolInfo> {
        let info = |e: &tools::Entry| ToolInfo { name: e.name().into(), help: e.help().into(), params: e.params().to_vec(), effect: e.effect(), open_world: e.open_world(self.0) };
        tools::entries(self.0).iter().map(info).collect()
    }

    fn effect(&self, name: &str, _: &Map<String, Value>) -> Option<Effect> {
        tools::lookup(self.0, name).map(|e| e.effect())
    }

    fn call(&mut self, name: &str, args: &Map<String, Value>) -> Result<Value, String> {
        let result = self.run(name, args);
        if let Err(e) = &result {
            crate::log_file::failed(name, e);
        }
        result
    }

    fn instructions(&self) -> String {
        let mut instructions = INSTRUCTIONS.to_string();
        if let Some(root) = &self.0.mcp_root {
            instructions += &format!(" Files: relative paths are in {}; paths outside this folder are refused.", shown(&resolve(root)));
        }
        instructions
    }

    fn prompts(&self) -> Value {
        openecraft_api::output::prompts_json(&self.0.plugins)
    }

    fn prompt(&self, name: &str, args: &Map<String, Value>) -> Result<String, String> {
        openecraft_api::output::prompt_text(&self.0.plugins, self.0.project()?, name, args)
    }
}

/// What the loop of the server hears: a message, the end of the input, or a request of
/// another program to the project folder this server hosts.
enum Heard {
    Line(Result<String, String>),
    End,
    Wake,
}

/// The longest wait of the loop for a message while nothing is due.
const WAIT: std::time::Duration = std::time::Duration::from_secs(1);

/// Answers the messages of `input` on `output` until the input ends. The input is read on a
/// thread of its own, so that between the messages, while the agent thinks, the server hosts
/// the project folder it opened for the other programs on this computer: it answers their
/// requests and folds its journal into the files when it is time (`Session::between_calls`).
/// A request that arrives during a tool call is answered after it. At the end the folder
/// gets what it lacks and another program may take it over.
pub fn serve(session: &mut Session, input: impl BufRead + Send + 'static, mut output: impl Write) -> Result<(), String> {
    session.origin = openecraft_core::engine::Origin::Mcp;
    session.hosts = true;
    let (tx, heard) = std::sync::mpsc::channel();
    let waker = tx.clone();
    session.set_wake(std::sync::Arc::new(move || _ = waker.send(Heard::Wake)));
    std::thread::Builder::new()
        .name("mcp-input".into())
        .spawn(move || {
            for line in input.lines() {
                if tx.send(Heard::Line(line.map_err(|e| e.to_string()))).is_err() {
                    return;
                }
            }
            _ = tx.send(Heard::End);
        })
        .map_err(|e| e.to_string())?;
    let result = answer_messages(session, &heard, &mut output);
    session.close_folder();
    result
}

fn answer_messages(session: &mut Session, heard: &std::sync::mpsc::Receiver<Heard>, output: &mut impl Write) -> Result<(), String> {
    loop {
        let wait = session.fold_due_in().map_or(WAIT, |due| due.min(WAIT));
        match heard.recv_timeout(wait) {
            Ok(Heard::Line(line)) => {
                let line = line?;
                if !line.trim().is_empty() {
                    let reply = match serde_json::from_str::<Value>(&line) {
                        Ok(msg) => handle(session, &msg),
                        Err(e) => Some(mcp::error(Value::Null, -32700, &format!("parse error: {e}"))),
                    };
                    if let Some(reply) = reply {
                        writeln!(output, "{reply}").and_then(|_| output.flush()).map_err(|e| e.to_string())?;
                    }
                }
            }
            Ok(Heard::End) | Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return Ok(()),
            Ok(Heard::Wake) | Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
        }
        for note in session.between_calls() {
            eprintln!("{note}");
        }
    }
}

/// Answer to one message; `None` for notifications and responses.
pub fn handle(session: &mut Session, msg: &Value) -> Option<Value> {
    let offer = Offer::new(session.mcp_tools.clone());
    log::trace!("{}", mcp::method(msg).unwrap_or("response"));
    mcp::handle(&mut Cli(session), &offer, msg)
}

/// The address and token of the editor to attach to: the options, otherwise
/// `OPENECRAFT_EDITOR_URL` and `OPENECRAFT_EDITOR_TOKEN`.
pub fn editor_from(url: Option<&str>, token: Option<&str>) -> Result<(String, String), String> {
    let env = |key: &str| std::env::var(key).ok().filter(|v| !v.trim().is_empty());
    let url = url.map(str::to_string).or_else(|| env("OPENECRAFT_EDITOR_URL"));
    let token = token.map(str::to_string).or_else(|| env("OPENECRAFT_EDITOR_TOKEN"));
    match (url, token) {
        (Some(url), Some(token)) => Ok((url.trim().to_string(), token.trim().to_string())),
        _ => Err(openecraft_i18n::tr("mcp --attach needs the address and the token of the editor (AI assistant settings): --attach <url> --token <token> or OPENECRAFT_EDITOR_URL and OPENECRAFT_EDITOR_TOKEN").to_string()),
    }
}

/// Passes the messages of stdin to the MCP server of the running editor and its
/// answers to stdout: for agents that start their servers as programs.
pub fn attach(url: &str, token: &str, input: impl BufRead, mut output: impl Write, send: impl Fn(openecraft_client::ehttp::Request) -> Result<openecraft_client::ehttp::Response, String>) -> Result<(), String> {
    for line in input.lines() {
        let line = line.map_err(|e| e.to_string())?;
        if line.trim().is_empty() {
            continue;
        }
        let id = serde_json::from_str::<Value>(&line).ok().and_then(|v| v.get("id").cloned());
        let mut request = openecraft_client::ehttp::Request::post(url, line.into_bytes());
        request.headers.insert("Content-Type", "application/json");
        request.headers.insert("Accept", "application/json, text/event-stream");
        request.headers.insert("Authorization", format!("Bearer {token}"));
        request.timeout = None;
        let reply = match send(request) {
            Ok(r) if r.status == 200 => Some(String::from_utf8_lossy(&r.bytes).trim().to_string()),
            Ok(r) if r.status == 202 => None,
            Ok(r) => id.map(|id| mcp::error(id, -32000, &format!("the editor answered {} {}", r.status, r.status_text)).to_string()),
            Err(e) => id.map(|id| mcp::error(id, -32000, &format!("the editor cannot be reached: {e}")).to_string()),
        };
        if let Some(reply) = reply.filter(|r| !r.is_empty()) {
            writeln!(output, "{reply}").and_then(|_| output.flush()).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
