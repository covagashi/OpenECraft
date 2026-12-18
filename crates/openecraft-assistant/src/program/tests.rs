use super::*;
use crate::agent::{Agent, Mode};
use crate::chat::Block;
use crate::endpoint::Endpoint;
use crate::host::{Offer, ProjectHost};
use openecraft_api::Plugins;
use openecraft_core::sample::demo_project;

fn setup<'a>(session: Option<&'a str>, model: &'a str) -> Setup<'a> {
    Setup { url: "http://127.0.0.1:5000/mcp", token: "s3cret", model, session, tag: "7", prompt: "Hi" }
}

#[test]
fn claude_code_gets_the_endpoint_in_a_file_and_only_its_tools() {
    let l = launch(Kind::ClaudeCode, &setup(Some("s1"), "opus")).unwrap();
    assert_eq!(l.input, "Hi");
    let file = &l.files[0];
    assert!(file.temporary && file.path.contains('7'));
    let mcp: Value = serde_json::from_str(&file.content).unwrap();
    assert_eq!(mcp["mcpServers"]["openecraft"]["url"], "http://127.0.0.1:5000/mcp");
    assert_eq!(mcp["mcpServers"]["openecraft"]["headers"]["Authorization"], "Bearer s3cret");
    let at = |flag: &str| l.args.iter().position(|a| a == flag).map(|i| l.args[i + 1].as_str());
    assert_eq!(at("--mcp-config"), Some(file.path.as_str()));
    assert_eq!(at("--tools"), Some(""));
    assert_eq!(at("--allowedTools"), Some("mcp__openecraft"));
    assert_eq!(at("--model"), Some("opus"));
    assert_eq!(at("--resume"), Some("s1"));
    assert!(!l.args.iter().any(|a| a.contains("s3cret")), "the token stays off the command line");
    assert!(l.env.contains(&("MCP_CONNECTION_NONBLOCKING".to_string(), "false".to_string())), "the tools are there before the first request");
    let fresh = launch(Kind::ClaudeCode, &setup(None, " ")).unwrap();
    assert!(!fresh.args.iter().any(|a| a == "--resume" || a == "--model"));
}

#[test]
fn codex_reads_the_token_from_the_environment_and_the_request_from_its_input() {
    let l = launch(Kind::Codex, &setup(Some("t9"), "")).unwrap();
    assert_eq!(&l.args[..2], ["exec", "--json"]);
    assert!(l.args.contains(&"mcp_servers.openecraft.url=http://127.0.0.1:5000/mcp".to_string()));
    assert!(l.args.contains(&format!("mcp_servers.openecraft.bearer_token_env_var={TOKEN_VAR}")));
    assert_eq!(&l.args[l.args.len() - 3..], ["resume", "t9", "-"]);
    assert!(l.env.contains(&(TOKEN_VAR.to_string(), "s3cret".to_string())));
    assert!(l.files.is_empty() && !l.args.iter().any(|a| a.contains("s3cret")));
}

#[test]
fn codex_leaves_the_approval_of_changes_to_the_editor() {
    // Issue #1050: with approval_policy=never Codex refused every tool that changes the
    // project before the editor could ask the user.
    let l = launch(Kind::Codex, &setup(None, "")).unwrap();
    let configs: Vec<&str> = l.args.iter().enumerate().filter(|(i, _)| *i > 0 && l.args[i - 1] == "-c").map(|(_, a)| a.as_str()).collect();
    assert!(configs.contains(&"approval_policy=never"));
    assert!(configs.contains(&"mcp_servers.openecraft.default_tools_approval_mode=approve"));
    // Codex waits as long as the editor does for the user to decide.
    assert!(configs.contains(&format!("mcp_servers.openecraft.tool_timeout_sec={}", crate::endpoint::ANSWER_TIMEOUT.as_secs()).as_str()));
    assert_eq!(&l.args[l.args.iter().position(|a| a == "--sandbox").unwrap() + 1], "read-only");
}

#[test]
fn gemini_cli_finds_the_endpoint_in_the_settings_of_its_folder() {
    let l = launch(Kind::GeminiCli, &setup(None, "")).unwrap();
    let file = &l.files[0];
    assert_eq!(file.path, ".gemini/settings.json");
    assert!(!file.temporary && !file.content.contains("s3cret") && file.content.contains("$OPENECRAFT_EDITOR_URL"));
    assert!(l.env.contains(&(URL_VAR.to_string(), "http://127.0.0.1:5000/mcp".to_string())));
    assert!(launch(Kind::Anthropic, &setup(None, "")).is_none());
}

#[test]
fn claude_code_reports_text_tools_and_its_session() {
    let lines = [
        r#"{"type":"system","subtype":"init","session_id":"abc","tools":[]}"#,
        r#"{"type":"stream_event","event":{"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"Hey"}}}"#,
        r#"{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"thinking_delta","thinking":"hm"}}}"#,
        r#"{"type":"stream_event","event":{"type":"content_block_start","index":2,"content_block":{"type":"tool_use","id":"t1","name":"mcp__openecraft__list_pages","input":{}}}}"#,
        r#"{"type":"assistant","message":{"content":[{"type":"thinking","thinking":"x"},{"type":"text","text":"Hey there"}]}}"#,
        r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"t1","name":"mcp__openecraft__list_pages","input":{"a":1}}]}}"#,
        r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"t1","content":[{"type":"text","text":"3 pages"}]}]}}"#,
        r#"{"type":"result","subtype":"success","is_error":false,"result":"Hey there","session_id":"abc"}"#,
        "not json",
    ];
    let got: Vec<Event> = lines.iter().flat_map(|l| events(Kind::ClaudeCode, l)).collect();
    assert_eq!(
        got,
        vec![
            Event::Session("abc".into()),
            Event::Delta("Hey".into()),
            Event::Calling("list_pages".into()),
            Event::Text("Hey there".into()),
            Event::Tool { id: "t1".into(), name: "list_pages".into(), input: json!({ "a": 1 }) },
            Event::Result { id: "t1".into(), content: "3 pages".into(), is_error: false },
            Event::Session("abc".into()),
            Event::Done,
        ]
    );
    let failed = events(Kind::ClaudeCode, r#"{"type":"result","subtype":"success","is_error":true,"result":"Not logged in · Please run /login"}"#);
    assert_eq!(failed, vec![Event::Failed("Not logged in · Please run /login".into())]);
}

#[test]
fn codex_reports_items_of_a_thread() {
    let lines = [
        r#"{"type":"thread.started","thread_id":"th1"}"#,
        r#"{"type":"turn.started"}"#,
        r#"{"type":"item.started","item":{"id":"item_1","type":"mcp_tool_call","server":"openecraft","tool":"check","status":"in_progress"}}"#,
        r#"{"type":"item.completed","item":{"id":"item_1","type":"mcp_tool_call","server":"openecraft","tool":"check","arguments":{},"result":{"content":[{"type":"text","text":"no issues"}]},"status":"completed"}}"#,
        r#"{"type":"item.completed","item":{"id":"item_2","type":"agent_message","text":"All good."}}"#,
        r#"{"type":"turn.completed","usage":{"input_tokens":5}}"#,
    ];
    let got: Vec<Event> = lines.iter().flat_map(|l| events(Kind::Codex, l)).collect();
    assert_eq!(
        got,
        vec![
            Event::Session("th1".into()),
            Event::Calling("check".into()),
            Event::Tool { id: "item_1".into(), name: "check".into(), input: json!({}) },
            Event::Result { id: "item_1".into(), content: "no issues".into(), is_error: false },
            Event::Text("All good.".into()),
            Event::Done,
        ]
    );
    let failed = events(Kind::Codex, r#"{"type":"item.completed","item":{"id":"i","type":"mcp_tool_call","tool":"x","status":"failed","error":{"message":"refused"}}}"#);
    assert_eq!(failed[1], Event::Result { id: "i".into(), content: "refused".into(), is_error: true });
    assert_eq!(events(Kind::Codex, r#"{"type":"turn.failed","error":{"message":"limit"}}"#), vec![Event::Failed("limit".into())]);
}

#[test]
fn gemini_cli_reports_deltas_and_tools() {
    let lines = [
        r#"{"type":"init","session_id":"g1","model":"gemini"}"#,
        r#"{"type":"message","role":"user","content":"Hi"}"#,
        r#"{"type":"message","role":"assistant","content":"Look","delta":true}"#,
        r#"{"type":"tool_use","tool_name":"list_pages","tool_id":"x1","parameters":{}}"#,
        r#"{"type":"tool_result","tool_id":"x1","status":"success","output":"3 pages"}"#,
        r#"{"type":"error","severity":"warning","message":"slow"}"#,
        r#"{"type":"result","status":"success","stats":{}}"#,
    ];
    let got: Vec<Event> = lines.iter().flat_map(|l| events(Kind::GeminiCli, l)).collect();
    assert_eq!(
        got,
        vec![
            Event::Session("g1".into()),
            Event::Delta("Look".into()),
            Event::Calling("list_pages".into()),
            Event::Tool { id: "x1".into(), name: "list_pages".into(), input: json!({}) },
            Event::Result { id: "x1".into(), content: "3 pages".into(), is_error: false },
            Event::Done,
        ]
    );
}

#[test]
fn the_prompt_has_the_end_of_the_earlier_chat() {
    let p = prompt("Rules.", &[(true, "First".into()), (false, "Answer".into())], "Page 1", "Next");
    assert_eq!(p, "Rules.\n\nEarlier in this chat:\nUser: First\n\nAssistant: Answer\n\nFrom the editor:\nPage 1\n\nRequest:\nNext");
    let long = prompt("R", &[(true, "x".repeat(EARLIER * 2))], "", "Go");
    assert!(long.len() < EARLIER + 100 && long.ends_with("Request:\nGo"));
    assert_eq!(tool_name("mcp__openecraft__check"), "check");
    assert_eq!(tool_name("openecraft__check"), "check");
    assert_eq!(tool_name("check"), "check");
}

#[test]
fn programs_are_found_in_the_folders_given() {
    let dir = std::env::temp_dir().join(format!("openecraft-find-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join(if cfg!(windows) { "fakeagent.cmd" } else { "fakeagent" });
    std::fs::write(&file, "").unwrap();
    assert_eq!(find_in("fakeagent", &[PathBuf::from("/nowhere"), dir.clone()]), Some(file.clone()));
    assert_eq!(find_in("otheragent", std::slice::from_ref(&dir)), None);
    assert_eq!(find(file.to_str().unwrap(), "ignored").unwrap(), file);
    assert!(find("/nowhere/agent", "agent").is_err());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Runs the agent program named by `OPENECRAFT_TEST_PROGRAM` (`claude`, `codex` or
/// `gemini`, installed and signed in) on the demo project through an endpoint; skipped
/// without it, as it uses the subscription of the account.
#[test]
fn a_signed_in_program_uses_the_tools_of_the_endpoint() {
    let Ok(name) = std::env::var("OPENECRAFT_TEST_PROGRAM") else { return };
    let kind = Kind::ALL.into_iter().find(|k| k.program() == Some(name.as_str())).expect("claude, codex or gemini");
    let plugins = Plugins::new(Vec::<String>::new());
    let mut prj = demo_project();
    let endpoint = Endpoint::start(0, "test-token".into(), Arc::new(|| {})).unwrap();
    let model = std::env::var("OPENECRAFT_TEST_MODEL").unwrap_or_default();
    let mut agent = Agent::new(Mode::Ask);
    agent.ask(None, "How many pages does the project have? Use the tool list_pages and answer with the number only.".into());
    let (input, session) = agent.program_request(kind, INSTRUCTIONS).unwrap();
    let url = endpoint.url();
    let l = launch(kind, &Setup { url: &url, token: "test-token", model: &model, session: session.as_deref(), tag: "test", prompt: &input }).unwrap();
    let program = find("", &name).unwrap();
    let run = Run::start(&program, &l, &folder(), Arc::new(|| {})).unwrap();
    let offer = Offer::core();
    let deadline = std::time::Instant::now() + Duration::from_secs(300);
    let mut calls = 0;
    'run: while std::time::Instant::now() < deadline {
        for inc in endpoint.poll() {
            calls += usize::from(crate::mcp::method(&inc.message) == Some("tools/call"));
            let mut host = ProjectHost::new(&plugins, &mut prj);
            let reply = crate::mcp::handle(&mut host, &offer, &inc.message);
            inc.answer(reply);
        }
        for out in run.poll() {
            match out {
                Output::Line(line) => agent.program_line(&line),
                Output::Exit { ok, errors } => {
                    agent.program_end((!ok).then_some(errors));
                    break 'run;
                }
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!agent.busy(), "the program ended");
    assert_eq!(agent.notice, None);
    assert!(calls > 0, "the program called a tool of the editor");
    let answer = agent.messages.last().unwrap();
    assert!(answer.blocks.iter().any(|b| matches!(b, Block::Ran { name, result: Some(_), .. } if name == "list_pages")));
    assert!(answer.text().contains(&prj.pages.len().to_string()), "{}", answer.text());
    assert!(agent.session.as_ref().is_some_and(|s| s.kind == kind));
}
