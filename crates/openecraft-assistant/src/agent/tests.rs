use super::*;
use crate::host::{project_effect, ProjectHost};
use crate::provider::Kind;
use openecraft_api::Plugins;
use openecraft_core::sample::demo_project;
use serde_json::json;

/// An answer of the Messages API as it streams in: text, then tool calls.
fn answer(text: &str, calls: &[(&str, &str, Value)]) -> String {
    let mut events = vec![json!({ "type": "message_start", "message": {} })];
    let mut index = 0;
    if !text.is_empty() {
        events.push(json!({ "type": "content_block_start", "index": index, "content_block": { "type": "text", "text": "" } }));
        events.push(json!({ "type": "content_block_delta", "index": index, "delta": { "type": "text_delta", "text": text } }));
        events.push(json!({ "type": "content_block_stop", "index": index }));
        index += 1;
    }
    for (id, name, input) in calls {
        events.push(json!({ "type": "content_block_start", "index": index, "content_block": { "type": "tool_use", "id": id, "name": name, "input": {} } }));
        events.push(json!({ "type": "content_block_delta", "index": index, "delta": { "type": "input_json_delta", "partial_json": input.to_string() } }));
        events.push(json!({ "type": "content_block_stop", "index": index }));
        index += 1;
    }
    let stop = if calls.is_empty() { "end_turn" } else { "tool_use" };
    events.push(json!({ "type": "message_delta", "delta": { "stop_reason": stop } }));
    events.push(json!({ "type": "message_stop" }));
    events.iter().map(|e| format!("event: {}\ndata: {e}\n\n", e["type"].as_str().unwrap())).collect()
}

fn round(agent: &mut Agent, provider: &Provider, host: &mut dyn Host, offer: &Offer, stream: &str) {
    let tools = agent.tools(host, offer);
    let request = agent.request(provider, "key", "sys", &tools).expect("a request is due");
    assert_eq!(request.url, "https://api.anthropic.com/v1/messages");
    for piece in stream.as_bytes().chunks(7) {
        agent.feed(piece);
    }
    agent.end();
}

#[test]
fn reads_run_at_once_and_changes_wait_for_the_user() {
    let plugins = Plugins::new(Vec::<String>::new());
    let mut prj = demo_project();
    let pages = prj.pages.len();
    let provider = Provider::new(Kind::Anthropic, "a");
    let offer = Offer::core();
    let mut approvals = Approvals::default();
    let mut agent = Agent::new(Mode::Agent);
    {
        let mut host = ProjectHost::new(&plugins, &mut prj);
        agent.ask(Some("Page 1 is shown".into()), "Add a page after checking".into());
        round(&mut agent, &provider, &mut host, &offer, &answer("Checking.", &[("t1", "check", json!({})), ("t2", "add_page", json!({ "name": "9" }))]));
        assert!(!agent.advance(&mut host, &offer, &approvals) || agent.waiting().is_some());
        let waiting = agent.waiting().unwrap().clone();
        assert_eq!((waiting.tool.as_str(), waiting.effect), ("add_page", Effect::Change));
        assert!(agent.result("t1").is_some_and(|(text, error)| !error && text.contains("issues")));
        assert!(agent.busy());
        assert!(agent.decide(Allow::Always, &mut host, &offer, &mut approvals));
        assert!(approvals.always.contains("add_page"));
        agent.advance(&mut host, &offer, &approvals);
        assert!(host.changed);
        round(&mut agent, &provider, &mut host, &offer, &answer("Added page 9.", &[]));
        assert!(!agent.busy());
    }
    assert_eq!(prj.pages.len(), pages + 1);
    assert_eq!(agent.messages.len(), 4);
    assert_eq!(agent.messages[3].text(), "Added page 9.");
    assert!(matches!(&agent.messages[0].blocks[0], Block::Context { text } if text == "Page 1 is shown"));
}

#[test]
fn ask_mode_offers_and_runs_only_what_reads() {
    let plugins = Plugins::new(Vec::<String>::new());
    let mut prj = demo_project();
    let pages = prj.pages.len();
    let provider = Provider::new(Kind::Anthropic, "a");
    let offer = Offer::core();
    let approvals = Approvals { everything: true, ..Default::default() };
    let mut agent = Agent::new(Mode::Ask);
    let mut host = ProjectHost::new(&plugins, &mut prj);
    let tools = agent.tools(&host, &offer);
    assert!(tools.iter().all(|t| t.effect == Effect::Read || t.name == "call_tool"));
    assert!(tools.iter().any(|t| t.name == "list_pages"));
    agent.ask(None, "Add a page".into());
    let call = json!({ "name": "add_page", "arguments": {} });
    round(&mut agent, &provider, &mut host, &offer, &answer("", &[("t1", "call_tool", call), ("t2", "find_tools", json!({ "query": "terminal" }))]));
    agent.advance(&mut host, &offer, &approvals);
    assert!(agent.waiting().is_none());
    assert!(agent.result("t1").unwrap().1, "refused in Ask mode");
    assert!(!agent.result("t2").unwrap().1);
    assert!(!host.changed);
    assert_eq!(prj.pages.len(), pages);
}

#[test]
fn skipped_and_stopped_calls_get_results() {
    let plugins = Plugins::new(Vec::<String>::new());
    let mut prj = demo_project();
    let provider = Provider::new(Kind::Anthropic, "a");
    let offer = Offer::core();
    let mut approvals = Approvals::default();
    let mut agent = Agent::new(Mode::Agent);
    let mut host = ProjectHost::new(&plugins, &mut prj);
    agent.ask(None, "Two pages".into());
    round(&mut agent, &provider, &mut host, &offer, &answer("", &[("t1", "add_page", json!({})), ("t2", "add_page", json!({})), ("t3", "fly", json!({}))]));
    agent.advance(&mut host, &offer, &approvals);
    agent.decide(Allow::Skip, &mut host, &offer, &mut approvals);
    assert!(agent.result("t1").unwrap().0.contains("did not allow"));
    agent.advance(&mut host, &offer, &approvals);
    assert_eq!(agent.waiting().map(|c| c.id.as_str()), Some("t2"));
    agent.stop();
    assert!(!agent.busy());
    assert!(agent.result("t2").unwrap().0.contains("Stopped"));
    assert!(agent.result("t3").unwrap().0.contains("Stopped"), "calls not run yet get a result too");
    // The next request goes on after the results.
    agent.ask(None, "Go on".into());
    assert_eq!(agent.messages.last().unwrap().role, Role::User);
    assert!(agent.messages.last().unwrap().is_request());
    agent.truncate(0);
    assert!(agent.messages.is_empty());
}

#[test]
fn errors_and_refusals_end_the_request() {
    let provider = Provider::new(Kind::Anthropic, "a");
    let mut agent = Agent::new(Mode::Agent);
    agent.ask(None, "Hi".into());
    agent.request(&provider, "k", "sys", &[]).unwrap();
    agent.feed(b"event: error\ndata: {\"type\":\"error\",\"error\":{\"message\":\"Overloaded\"}}\n\n");
    assert!(!agent.busy());
    assert!(agent.notice.as_deref().unwrap().contains("Overloaded"));
    agent.ask(None, "Again".into());
    agent.request(&provider, "k", "sys", &[]).unwrap();
    agent.feed(b"event: message_delta\ndata: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"refusal\"}}\n\n");
    agent.end();
    assert!(agent.notice.as_deref().unwrap().contains("declined"));
    assert_eq!(agent.messages.len(), 1, "the declined answer is not kept");
    assert!(system("Tools.", Mode::Ask, "German").contains("Ask mode"));
}

#[test]
fn the_rounds_of_a_request_are_limited() {
    let provider = Provider::new(Kind::Anthropic, "a");
    let mut agent = Agent::new(Mode::Agent);
    agent.ask(None, "Loop".into());
    for _ in 0..MAX_ROUNDS {
        assert!(agent.request(&provider, "k", "", &[]).is_some());
        agent.fail("x".into());
        agent.due = true;
    }
    assert!(agent.request(&provider, "k", "", &[]).is_none());
    assert!(agent.notice.as_deref().unwrap().contains("Stopped after"));
}

#[test]
fn a_program_turn_fills_the_chat_and_keeps_its_session() {
    let mut agent = Agent::new(Mode::Agent);
    agent.ask(Some("Page 2 is shown".into()), "List the pages".into());
    let (input, session) = agent.program_request(Kind::ClaudeCode, "Rules.").unwrap();
    assert_eq!(session, None);
    assert!(input.starts_with("Rules.") && input.contains("Page 2 is shown") && input.ends_with("List the pages"));
    assert!(agent.busy() && agent.program_request(Kind::ClaudeCode, "Rules.").is_none());
    agent.program_line(r#"{"type":"system","subtype":"init","session_id":"s1"}"#);
    agent.program_line(r#"{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Look"}}}"#);
    assert_eq!(agent.partial().unwrap().0, "Look");
    agent.program_line(r#"{"type":"assistant","message":{"content":[{"type":"text","text":"Looking."}]}}"#);
    agent.program_line(r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"t1","name":"mcp__openecraft__list_pages","input":{}}]}}"#);
    assert_eq!(agent.result("t1"), None);
    agent.program_line(r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"t1","content":"3 pages"}]}}"#);
    agent.program_line(r#"{"type":"assistant","message":{"content":[{"type":"text","text":"Three."}]}}"#);
    agent.program_line(r#"{"type":"result","subtype":"success","is_error":false,"session_id":"s1"}"#);
    agent.program_end(None);
    assert!(!agent.busy() && agent.notice.is_none());
    assert_eq!(agent.result("t1"), Some(("3 pages", false)));
    assert_eq!(agent.messages.len(), 2);
    assert_eq!(agent.messages[1].text(), "Looking.\n\nThree.");
    assert_eq!(agent.session, Some(Session { kind: Kind::ClaudeCode, id: "s1".into() }));
    // The tools the program ran are not sent to the model of a service.
    let body = anthropic::body(&Request { model: "m", system: "s", tools: &[], messages: &agent.messages });
    assert!(!body.to_string().contains("list_pages"));

    agent.ask(None, "And now?".into());
    let (input, session) = agent.program_request(Kind::ClaudeCode, "Rules.").unwrap();
    assert_eq!(session.as_deref(), Some("s1"));
    assert!(!input.contains("Earlier in this chat"));
    agent.program_end(Some("crashed".into()));
    assert_eq!(agent.notice.as_deref(), Some("crashed"));
    assert_eq!(agent.session, None, "a failed session is not resumed");

    // Another program starts a new session with the chat so far.
    agent.ask(None, "Once more".into());
    let (input, session) = agent.program_request(Kind::Codex, "Rules.").unwrap();
    assert_eq!(session, None);
    assert!(input.contains("Earlier in this chat:\nUser: List the pages\n\nAssistant: Looking.\n\nThree."));
    agent.stop();
    assert!(!agent.busy());
}

#[test]
fn the_last_error_of_a_chat_is_the_notice_or_the_last_failed_tool() {
    let mut agent = Agent::new(Mode::Agent);
    assert_eq!(agent.last_error(), None);
    agent.ask(None, "Place a breaker".into());
    agent.program_request(Kind::Codex, "Rules.").unwrap();
    agent.program_line(r#"{"type":"item.completed","item":{"id":"i1","type":"mcp_tool_call","tool":"list_pages","status":"completed","result":{"content":[{"type":"text","text":"1 page"}]}}}"#);
    agent.program_line(r#"{"type":"item.completed","item":{"id":"i2","type":"mcp_tool_call","tool":"place_symbol","status":"failed","error":{"message":"MCP tool call requires approval, but approval policy is never"}}}"#);
    agent.program_line(r#"{"type":"item.completed","item":{"id":"i3","type":"mcp_tool_call","tool":"list_pages","status":"completed","result":{"content":[{"type":"text","text":"1 page"}]}}}"#);
    agent.program_line(r#"{"type":"turn.completed"}"#);
    agent.program_end(None);
    assert_eq!(agent.last_error(), Some("MCP tool call requires approval, but approval policy is never"));
    agent.fail("The service cannot be reached".into());
    assert_eq!(agent.last_error(), Some("The service cannot be reached"));
}

#[test]
fn allowing_a_batch_allows_its_commands_not_the_next_batch() {
    let plugins = Plugins::new(Vec::<String>::new());
    let mut prj = demo_project();
    let page = prj.pages.iter().find(|p| p.kind == openecraft_core::model::PageKind::Schematic).unwrap().name.clone();
    let provider = Provider::new(Kind::Anthropic, "a");
    let offer = Offer::core();
    let mut approvals = Approvals::default();
    let mut agent = Agent::new(Mode::Agent);
    let mut host = ProjectHost::new(&plugins, &mut prj);
    let set = json!({ "steps": [{ "command": "set_page", "args": { "page": page, "description": "Power" } }, { "command": "list_pages" }] });
    agent.ask(None, "Describe the page".into());
    round(&mut agent, &provider, &mut host, &offer, &answer("", &[("t1", "batch", set.clone())]));
    agent.advance(&mut host, &offer, &approvals);
    let waiting = agent.waiting().unwrap().clone();
    assert_eq!((waiting.effect, waiting.needs.clone()), (Effect::Change, vec!["set_page".to_string()]), "a command that reads needs no approval");
    assert!(agent.decide(Allow::Chat, &mut host, &offer, &mut approvals));
    assert!(agent.allowed("set_page") && !agent.allowed("batch"));
    agent.advance(&mut host, &offer, &approvals);
    round(&mut agent, &provider, &mut host, &offer, &answer("", &[("t2", "batch", set), ("t3", "batch", json!({ "steps": [{ "command": "delete_items", "args": { "page": page, "ids": [1] } }] }))]));
    agent.advance(&mut host, &offer, &approvals);
    assert!(agent.result("t2").is_some_and(|(_, error)| !error), "a batch of allowed commands runs");
    let waiting = agent.waiting().expect("a batch with another command waits");
    assert_eq!((waiting.id.as_str(), waiting.needs.clone()), ("t3", vec!["delete_items".to_string()]));
    // A batch of commands that only read reads.
    assert_eq!(project_effect(&plugins, "batch", &json!({ "steps": [{ "command": "list_pages" }] }).as_object().unwrap().clone()), Some(Effect::Read));
}
