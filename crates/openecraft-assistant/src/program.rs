//! The agent programs of subscriptions on this computer: Claude Code (Claude Pro and
//! Max), Codex (ChatGPT Plus and Pro) and Gemini CLI (Google accounts). The user signs
//! in to the program once; it runs each request with its own model and loop and uses
//! the open project through an MCP endpoint of the editor ([`crate::endpoint`]), whose
//! changes wait for the user like those of the assistant. The editor never sees the
//! account. It starts the program ([`Run`]) as [`launch`] says, writes the request to
//! its input and reads what it reports as JSON lines ([`events`]) into the chat
//! ([`crate::agent::Agent::program_line`]). Not in the browser: it starts no programs.

use crate::endpoint::{Wake, ANSWER_TIMEOUT};
use crate::provider::Kind;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Name of the MCP server of the editor for the program.
pub const SERVER: &str = "openecraft";

/// Environment variables with the address and the token of the endpoint.
pub const URL_VAR: &str = "OPENECRAFT_EDITOR_URL";
pub const TOKEN_VAR: &str = "OPENECRAFT_EDITOR_TOKEN";

/// What the model is told before the instructions of the mode.
pub const INSTRUCTIONS: &str = "You are the AI assistant of the OpenECraft editor (electrical CAE). Work on the project open in the editor \
only through the tools of the MCP server \"openecraft\"; do not read or write files and do not run commands.";

/// Characters of the earlier chat a new session of a program gets, at most.
const EARLIER: usize = 20_000;

/// The conversation of a program a chat goes on with.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Session {
    pub kind: Kind,
    pub id: String,
}

/// A file the program reads, written into its working folder before it starts.
#[derive(Clone, Debug, PartialEq)]
pub struct File {
    /// Path relative to the working folder.
    pub path: String,
    pub content: String,
    /// Removed once the program ended (it holds the token).
    pub temporary: bool,
}

/// How to start a program for one request.
#[derive(Clone, Debug, PartialEq)]
pub struct Launch {
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub files: Vec<File>,
    /// The request, written to the input of the program.
    pub input: String,
}

/// What a request of a program needs.
pub struct Setup<'a> {
    /// Address and token of the MCP endpoint.
    pub url: &'a str,
    pub token: &'a str,
    /// Empty: the model the program is set to.
    pub model: &'a str,
    pub session: Option<&'a str>,
    /// Tells apart the files of editors running at the same time.
    pub tag: &'a str,
    pub prompt: &'a str,
}

/// How to run the program of `kind` for a request; `None` for a service.
pub fn launch(kind: Kind, s: &Setup) -> Option<Launch> {
    let args = |list: &[&str]| list.iter().map(|a| a.to_string()).collect::<Vec<_>>();
    let mut files = Vec::new();
    let a = match kind {
        Kind::ClaudeCode => {
            let config = format!("openecraft-mcp-{}.json", s.tag);
            let mcp = json!({ "mcpServers": { SERVER: { "type": "http", "url": s.url, "headers": { "Authorization": format!("Bearer {}", s.token) } } } });
            files.push(File { path: config.clone(), content: mcp.to_string(), temporary: true });
            // No tools of its own: the project is reached through the editor, whose
            // tools need no permission of the program (the editor asks the user).
            let mut a = args(&["-p", "--output-format", "stream-json", "--verbose", "--include-partial-messages", "--strict-mcp-config", "--tools", ""]);
            a.extend(["--mcp-config".into(), config, "--allowedTools".into(), format!("mcp__{SERVER}")]);
            if !s.model.trim().is_empty() {
                a.extend(["--model".into(), s.model.trim().into()]);
            }
            if let Some(id) = s.session {
                a.extend(["--resume".into(), id.into()]);
            }
            a
        }
        Kind::Codex => {
            // Values that are no TOML are taken as text: no quotes on the command line.
            let mut a = args(&["exec", "--json", "--skip-git-repo-check", "--sandbox", "read-only", "-c", "approval_policy=never"]);
            a.extend(["-c".into(), format!("mcp_servers.{SERVER}.url={}", s.url), "-c".into(), format!("mcp_servers.{SERVER}.bearer_token_env_var={TOKEN_VAR}")]);
            // The editor asks the user about a change; Codex would refuse it itself
            // (approval_policy=never) and give up while the user decides. Older
            // versions ignore keys they do not know.
            a.extend(["-c".into(), format!("mcp_servers.{SERVER}.default_tools_approval_mode=approve")]);
            a.extend(["-c".into(), format!("mcp_servers.{SERVER}.tool_timeout_sec={}", ANSWER_TIMEOUT.as_secs())]);
            if !s.model.trim().is_empty() {
                a.extend(["--model".into(), s.model.trim().into()]);
            }
            if let Some(id) = s.session {
                a.extend(["resume".into(), id.into()]);
            }
            // The request comes from the input.
            a.push("-".into());
            a
        }
        Kind::GeminiCli => {
            // The settings of the working folder name the endpoint; the program fills in
            // the variables.
            let server = json!({ "httpUrl": format!("${URL_VAR}"), "headers": { "Authorization": format!("Bearer ${TOKEN_VAR}") }, "trust": true });
            files.push(File { path: ".gemini/settings.json".into(), content: json!({ "mcpServers": { SERVER: server } }).to_string(), temporary: false });
            let mut a = args(&["--output-format", "stream-json", "--allowed-mcp-server-names", SERVER]);
            if !s.model.trim().is_empty() {
                a.extend(["--model".into(), s.model.trim().into()]);
            }
            if let Some(id) = s.session {
                a.extend(["--resume".into(), id.into()]);
            }
            a
        }
        _ => return None,
    };
    let mut env = vec![(URL_VAR.to_string(), s.url.to_string()), (TOKEN_VAR.to_string(), s.token.to_string())];
    if kind == Kind::ClaudeCode {
        // The tools of the editor are there before the first request to the model.
        env.push(("MCP_CONNECTION_NONBLOCKING".into(), "false".into()));
    }
    Some(Launch { args: a, env, files, input: s.prompt.to_string() })
}

/// What a program reports, read from one line of its output.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// The conversation the next request goes on with.
    Session(String),
    /// A piece of the text being written.
    Delta(String),
    /// The program starts calling a tool.
    Calling(String),
    /// A complete text of the answer.
    Text(String),
    Tool { id: String, name: String, input: Value },
    Result { id: String, content: String, is_error: bool },
    /// The request is done.
    Done,
    Failed(String),
}

/// The events of one line of the output of the program of `kind`; lines that are no
/// JSON (or not known) give none.
pub fn events(kind: Kind, line: &str) -> Vec<Event> {
    let Ok(v) = serde_json::from_str::<Value>(line.trim()) else { return Vec::new() };
    match kind {
        Kind::ClaudeCode => claude(&v),
        Kind::Codex => codex(&v),
        Kind::GeminiCli => gemini(&v),
        _ => Vec::new(),
    }
}

fn str_of<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or_default()
}

/// Text of a result: a string, or the texts of a list of content blocks.
fn text_of(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Array(list) => list.iter().filter_map(|b| b.get("text").and_then(Value::as_str)).collect::<Vec<_>>().join("\n"),
        Value::Null => String::new(),
        v => v.to_string(),
    }
}

/// The name of a tool of the editor without the prefix of its server.
pub fn tool_name(name: &str) -> String {
    let name = name.strip_prefix("mcp__").unwrap_or(name);
    let prefix = format!("{SERVER}__");
    name.strip_prefix(prefix.as_str()).unwrap_or(name).to_string()
}

/// `claude -p --output-format stream-json --verbose --include-partial-messages`.
fn claude(v: &Value) -> Vec<Event> {
    let mut out = Vec::new();
    match str_of(v, "type") {
        "system" if str_of(v, "subtype") == "init" => out.push(Event::Session(str_of(v, "session_id").into())),
        "stream_event" => {
            let e = &v["event"];
            match str_of(e, "type") {
                "content_block_delta" if e["delta"]["type"] == "text_delta" => out.push(Event::Delta(str_of(&e["delta"], "text").into())),
                "content_block_start" if e["content_block"]["type"] == "tool_use" => out.push(Event::Calling(tool_name(str_of(&e["content_block"], "name")))),
                _ => {}
            }
        }
        "assistant" => {
            for b in v["message"]["content"].as_array().into_iter().flatten() {
                match str_of(b, "type") {
                    "text" => out.push(Event::Text(str_of(b, "text").into())),
                    "tool_use" => out.push(Event::Tool { id: str_of(b, "id").into(), name: tool_name(str_of(b, "name")), input: b["input"].clone() }),
                    _ => {}
                }
            }
        }
        "user" => {
            for b in v["message"]["content"].as_array().into_iter().flatten().filter(|b| b["type"] == "tool_result") {
                out.push(Event::Result { id: str_of(b, "tool_use_id").into(), content: text_of(&b["content"]), is_error: b["is_error"] == true });
            }
        }
        "result" => {
            if !str_of(v, "session_id").is_empty() {
                out.push(Event::Session(str_of(v, "session_id").into()));
            }
            if v["is_error"] == true {
                let errors = text_of(&v["errors"]);
                let why = [str_of(v, "result"), errors.as_str(), str_of(v, "subtype")].into_iter().find(|t| !t.is_empty()).unwrap_or_default().to_string();
                out.push(Event::Failed(why));
            } else {
                out.push(Event::Done);
            }
        }
        _ => {}
    }
    out
}

/// `codex exec --json`.
fn codex(v: &Value) -> Vec<Event> {
    let item = &v["item"];
    match (str_of(v, "type"), str_of(item, "type")) {
        ("thread.started", _) => vec![Event::Session(str_of(v, "thread_id").into())],
        ("item.started", "mcp_tool_call") => vec![Event::Calling(tool_name(str_of(item, "tool")))],
        ("item.started", "command_execution") => vec![Event::Calling("shell".into())],
        ("item.completed", "agent_message") => vec![Event::Text(str_of(item, "text").into())],
        ("item.completed", "mcp_tool_call") => {
            let id = str_of(item, "id").to_string();
            let input = item.get("arguments").cloned().unwrap_or_else(|| json!({}));
            let failed = str_of(item, "status") == "failed" || item.get("error").is_some_and(|e| !e.is_null());
            let content = if failed { str_of(&item["error"], "message").to_string() } else { text_of(&item["result"]["content"]) };
            vec![Event::Tool { id: id.clone(), name: tool_name(str_of(item, "tool")), input }, Event::Result { id, content, is_error: failed }]
        }
        ("item.completed", "command_execution") => {
            let id = str_of(item, "id").to_string();
            let failed = item["exit_code"].as_i64().is_some_and(|c| c != 0) || str_of(item, "status") == "failed";
            vec![
                Event::Tool { id: id.clone(), name: "shell".into(), input: json!({ "command": item["command"] }) },
                Event::Result { id, content: str_of(item, "aggregated_output").into(), is_error: failed },
            ]
        }
        ("turn.completed", _) => vec![Event::Done],
        ("turn.failed", _) => vec![Event::Failed(str_of(&v["error"], "message").into())],
        ("error", _) => vec![Event::Failed(str_of(v, "message").into())],
        _ => Vec::new(),
    }
}

/// `gemini --output-format stream-json`.
fn gemini(v: &Value) -> Vec<Event> {
    match str_of(v, "type") {
        "init" => vec![Event::Session(str_of(v, "session_id").into())],
        "message" if str_of(v, "role") == "assistant" => {
            let text = str_of(v, "content").to_string();
            vec![if v["delta"] == true { Event::Delta(text) } else { Event::Text(text) }]
        }
        "tool_use" => {
            let name = tool_name(str_of(v, "tool_name"));
            vec![Event::Calling(name.clone()), Event::Tool { id: str_of(v, "tool_id").into(), name, input: v.get("parameters").cloned().unwrap_or_else(|| json!({})) }]
        }
        "tool_result" => {
            let failed = str_of(v, "status") != "success";
            let content = if failed { str_of(&v["error"], "message").to_string() } else { text_of(&v["output"]) };
            vec![Event::Result { id: str_of(v, "tool_id").into(), content, is_error: failed }]
        }
        "error" if str_of(v, "severity") != "warning" => vec![Event::Failed(str_of(v, "message").into())],
        "result" if str_of(v, "status") == "success" => vec![Event::Done],
        "result" => vec![Event::Failed(str_of(&v["error"], "message").into())],
        _ => Vec::new(),
    }
}

/// The text for the input of a program: the instructions, the earlier chat for a new
/// session, what the editor adds and the request.
pub fn prompt(instructions: &str, earlier: &[(bool, String)], context: &str, request: &str) -> String {
    let mut parts = vec![instructions.trim().to_string()];
    if !earlier.is_empty() {
        let lines: Vec<String> = earlier.iter().map(|(user, text)| format!("{}: {}", if *user { "User" } else { "Assistant" }, text.trim())).collect();
        let text = lines.join("\n\n");
        // The end of a long chat matters most.
        let skip = text.chars().count().saturating_sub(EARLIER);
        parts.push(format!("Earlier in this chat:\n{}", text.chars().skip(skip).collect::<String>()));
    }
    if !context.trim().is_empty() {
        parts.push(format!("From the editor:\n{}", context.trim()));
    }
    parts.push(format!("Request:\n{}", request.trim()));
    parts.join("\n\n")
}

/// The working folder of the programs: the same for every request, as the programs
/// keep their sessions per folder.
pub fn folder() -> PathBuf {
    std::env::temp_dir().join("openecraft-agent")
}

/// Folders where the programs are installed besides the search path (an app started
/// from the desktop may have a short one).
fn usual_places() -> Vec<PathBuf> {
    let var = |k: &str| std::env::var_os(k).map(PathBuf::from);
    let mut dirs = Vec::new();
    if let Some(home) = var("HOME").or_else(|| var("USERPROFILE")) {
        for d in [".local/bin", ".claude/local", ".npm-global/bin", ".bun/bin", ".volta/bin"] {
            dirs.push(home.join(d));
        }
    }
    if let Some(appdata) = var("APPDATA") {
        dirs.push(appdata.join("npm"));
    }
    if let Some(local) = var("LOCALAPPDATA") {
        dirs.push(local.join("Microsoft").join("WinGet").join("Links"));
    }
    dirs.extend(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from));
    dirs
}

fn search_path() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    dirs.extend(usual_places());
    dirs
}

/// The file of program `name` in the first of `dirs` that has it (on Windows also
/// `.exe`, `.cmd` and `.bat`).
pub fn find_in(name: &str, dirs: &[PathBuf]) -> Option<PathBuf> {
    let names: Vec<String> = if cfg!(windows) { ["exe", "cmd", "bat"].iter().map(|e| format!("{name}.{e}")).collect() } else { vec![name.to_string()] };
    dirs.iter().flat_map(|d| names.iter().map(move |n| d.join(n))).find(|p| p.is_file())
}

/// The program to run: the path given, or `name` found on the search path.
pub fn find(given: &str, name: &str) -> Result<PathBuf, String> {
    let given = given.trim();
    if !given.is_empty() {
        let path = PathBuf::from(given);
        return if path.is_file() { Ok(path) } else { Err(openecraft_i18n::tr_fmt!("{} does not exist", given)) };
    }
    find_in(name, &search_path()).ok_or_else(|| openecraft_i18n::tr_fmt!("{} is not installed or not on the search path", name))
}

fn command(program: &Path) -> Command {
    let mut c = Command::new(program);
    // Programs started by node need it on the search path too.
    let mut dirs: Vec<PathBuf> = program.parent().map(Path::to_path_buf).into_iter().collect();
    dirs.extend(search_path());
    if let Ok(path) = std::env::join_paths(dirs) {
        c.env("PATH", path);
    }
    c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // No console window for the program.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    c
}

/// The version the program reports (it is installed and starts).
pub fn version(program: &Path) -> Result<String, String> {
    let out = command(program).arg("--version").stdin(Stdio::null()).output().map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(if out.stdout.is_empty() { &out.stderr } else { &out.stdout }).to_string();
    let line = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or_default().to_string();
    if out.status.success() {
        Ok(line)
    } else {
        Err(line)
    }
}

/// What a running program delivers.
#[derive(Clone, Debug, PartialEq)]
pub enum Output {
    Line(String),
    /// It ended; the end of what it wrote to its error output when it failed.
    Exit { ok: bool, errors: String },
}

/// A program running one request.
pub struct Run {
    child: Arc<Mutex<Child>>,
    output: Receiver<Output>,
    temporary: Vec<PathBuf>,
}

impl Run {
    /// Starts `program` in `folder` as `launch` says; `wake` is called for every output.
    pub fn start(program: &Path, launch: &Launch, folder: &Path, wake: Wake) -> Result<Run, String> {
        let mut temporary = Vec::new();
        for f in &launch.files {
            let path = folder.join(&f.path);
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            }
            std::fs::write(&path, &f.content).map_err(|e| e.to_string())?;
            if f.temporary {
                temporary.push(path);
            }
        }
        std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
        let mut c = command(program);
        c.args(&launch.args).current_dir(folder);
        for (k, v) in &launch.env {
            c.env(k, v);
        }
        let mut child = c.spawn().map_err(|e| openecraft_i18n::tr_fmt!("Cannot start {}: {}", program.display(), openecraft_i18n::io_error(&e)))?;
        let (stdin, input) = (child.stdin.take(), launch.input.clone());
        std::thread::spawn(move || {
            if let Some(mut s) = stdin {
                let _ = s.write_all(input.as_bytes());
            }
        });
        let errors = Arc::new(Mutex::new(String::new()));
        if let Some(mut pipe) = child.stderr.take() {
            let errors = errors.clone();
            std::thread::spawn(move || {
                let mut buf = Vec::new();
                let _ = pipe.read_to_end(&mut buf);
                *errors.lock().unwrap() = String::from_utf8_lossy(&buf).to_string();
            });
        }
        let stdout = child.stdout.take();
        let child = Arc::new(Mutex::new(child));
        let (tx, output) = channel();
        let running = child.clone();
        std::thread::spawn(move || {
            if let Some(out) = stdout {
                for line in BufReader::new(out).lines() {
                    let Ok(line) = line else { break };
                    if tx.send(Output::Line(line)).is_err() {
                        return;
                    }
                    wake();
                }
            }
            let status = loop {
                match running.lock().unwrap().try_wait() {
                    Ok(Some(status)) => break status.success(),
                    Ok(None) => {}
                    Err(_) => break false,
                }
                std::thread::sleep(Duration::from_millis(50));
            };
            // The error output closes with the program.
            std::thread::sleep(Duration::from_millis(50));
            let text = errors.lock().unwrap().clone();
            let tail: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
            let errors = tail[tail.len().saturating_sub(5)..].join("\n");
            let _ = tx.send(Output::Exit { ok: status, errors });
            wake();
        });
        Ok(Run { child, output, temporary })
    }

    /// What the program delivered since the last call.
    pub fn poll(&self) -> Vec<Output> {
        self.output.try_iter().collect()
    }
}

impl Drop for Run {
    /// Stops the program if it still runs.
    fn drop(&mut self) {
        let _ = self.child.lock().unwrap().kill();
        for f in &self.temporary {
            let _ = std::fs::remove_file(f);
        }
    }
}

#[cfg(test)]
mod tests;
