//! The loop of a request: the model answers and calls tools, the host runs them, the
//! results go back to the model until it is done. Tools that only read run at once;
//! changes run once the user allowed them (once, for the chat or always), in Ask mode
//! never. The front end sends the requests ([`Agent::request`]), feeds the streamed
//! answer ([`Agent::feed`], [`Agent::end`]) and lets the agent go on every frame
//! ([`Agent::advance`]). The agent program of a subscription runs the loop itself
//! ([`crate::program`]): the front end starts it with [`Agent::program_request`] and
//! feeds what it reports ([`Agent::program_line`], [`Agent::program_end`]).

use crate::chat::{self, Block, Message, Role, Stop, Wire};
use crate::host::{self, Host, Offer, ToolInfo};
use crate::program::{self, Event, Session};
use crate::provider::{HttpRequest, Kind, Provider, Request};
use crate::{anthropic, openai, sse};
use openecraft_api::Effect;
use openecraft_i18n::{tr, tr_fmt};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{BTreeSet, VecDeque};

/// Requests to the model for one request of the user, at most.
pub const MAX_ROUNDS: usize = 60;

/// Characters of a tool result the model gets, at most.
pub const RESULT_LIMIT: usize = 30_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// The assistant reads the project and answers; it changes nothing.
    Ask,
    /// It may change the project, with the approval of the user.
    #[default]
    Agent,
}

/// The answer of the user to a change the model asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Allow {
    Once,
    /// This tool, until the chat ends.
    Chat,
    /// This tool, from now on.
    Always,
    Skip,
}

/// Changes that run without asking, kept by the front end.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Approvals {
    /// Tools always allowed.
    pub always: BTreeSet<String>,
    /// Every change runs without asking.
    pub everything: bool,
}

/// A call of a tool as the user sees it.
#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    pub id: String,
    /// The tool that runs (`call_tool` runs the one it names).
    pub tool: String,
    pub args: Map<String, Value>,
    pub effect: Effect,
    /// What an approval of the call covers: the tool, or the commands of a batch that change the project
    /// ([`host::approval_names`]).
    pub needs: Vec<String>,
}

impl Call {
    /// Every name the call needs is allowed: by `approvals` or for this chat (`allowed`).
    pub fn allowed_by(&self, approvals: &Approvals, allowed: impl Fn(&str) -> bool) -> bool {
        approvals.everything || self.needs.iter().all(|n| approvals.always.contains(n) || allowed(n))
    }
}

enum Assembler {
    Anthropic(anthropic::Stream),
    OpenAi(openai::Stream),
}

/// A request an agent program runs.
#[derive(Default)]
struct Turn {
    kind: Option<Kind>,
    /// The text being written.
    live: String,
    calling: Option<String>,
    done: bool,
}

#[derive(Default)]
pub struct Agent {
    pub messages: Vec<Message>,
    pub mode: Mode,
    /// Tools allowed for this chat.
    allowed: BTreeSet<String>,
    stream: Option<(sse::Parser, Assembler)>,
    /// Tool calls of the last answer not run yet.
    pending: VecDeque<(String, String, Value)>,
    results: Vec<Block>,
    waiting: Option<Call>,
    /// A request to the model is due.
    due: bool,
    rounds: usize,
    /// What the user should know about the last request (an error, a cut answer).
    pub notice: Option<String>,
    /// The conversation of an agent program the chat goes on with.
    pub session: Option<Session>,
    program: Option<Turn>,
}

impl Agent {
    pub fn new(mode: Mode) -> Agent {
        Agent { mode, ..Default::default() }
    }

    /// A chat that was kept: its messages, nothing under way.
    pub fn with_messages(messages: Vec<Message>, mode: Mode) -> Agent {
        Agent { messages, mode, ..Default::default() }
    }

    /// A request of the user, with what the editor adds to it.
    pub fn ask(&mut self, context: Option<String>, text: String) {
        let mut blocks: Vec<Block> = context.filter(|c| !c.trim().is_empty()).map(|text| Block::Context { text }).into_iter().collect();
        blocks.push(Block::Text { text });
        match self.messages.last_mut() {
            // After a stop the results of the tools end the conversation.
            Some(m) if m.role == Role::User => m.blocks.extend(blocks),
            _ => self.messages.push(Message { role: Role::User, blocks }),
        }
        self.rounds = 0;
        self.notice = None;
        self.due = true;
    }

    /// Something is under way: a request, an answer or tool calls.
    pub fn busy(&self) -> bool {
        self.due || self.stream.is_some() || !self.pending.is_empty() || self.waiting.is_some() || self.program.is_some()
    }

    /// The tool is allowed for this chat.
    pub fn allowed(&self, tool: &str) -> bool {
        self.allowed.contains(tool)
    }

    /// Allows the tool for this chat (an agent program asked for it).
    pub fn allow(&mut self, tool: &str) {
        self.allowed.insert(tool.to_string());
    }

    /// The change waiting for the approval of the user.
    pub fn waiting(&self) -> Option<&Call> {
        self.waiting.as_ref()
    }

    /// The answer streams in.
    pub fn streaming(&self) -> bool {
        self.stream.is_some()
    }

    /// The text of the answer streaming in and the tools it calls.
    pub fn partial(&self) -> Option<(String, Vec<String>)> {
        if let Some(t) = self.program.as_ref().filter(|t| !t.live.is_empty() || t.calling.is_some()) {
            return Some((t.live.clone(), t.calling.iter().cloned().collect()));
        }
        self.stream.as_ref().map(|(_, a)| match a {
            Assembler::Anthropic(s) => (s.text(), s.calling()),
            Assembler::OpenAi(s) => (s.text(), s.calling()),
        })
    }

    /// The tools offered to the model: in Ask mode those that only read.
    pub fn tools(&self, host: &dyn Host, offer: &Offer) -> Vec<ToolInfo> {
        host::listed(host, offer).into_iter().filter(|t| self.mode == Mode::Agent || t.effect == Effect::Read || t.name == "call_tool").collect()
    }

    /// The next request to send, if one is due.
    pub fn request(&mut self, provider: &Provider, key: &str, system: &str, tools: &[ToolInfo]) -> Option<HttpRequest> {
        if !self.due {
            return None;
        }
        self.due = false;
        if self.rounds >= MAX_ROUNDS {
            self.notice = Some(tr_fmt!("Stopped after {} requests to the model. Send a message to go on.", MAX_ROUNDS));
            return None;
        }
        self.rounds += 1;
        let assembler = match provider.kind.wire() {
            Wire::Anthropic => Assembler::Anthropic(anthropic::Stream::default()),
            Wire::OpenAi => Assembler::OpenAi(openai::Stream::default()),
        };
        self.stream = Some((sse::Parser::default(), assembler));
        Some(provider.chat_request(key, &Request { model: &provider.model, system, tools, messages: &self.messages }))
    }

    /// A piece of the streamed answer.
    pub fn feed(&mut self, bytes: &[u8]) {
        let Some((parser, assembler)) = &mut self.stream else { return };
        let mut result = Ok(());
        for e in parser.push(bytes) {
            result = result.and_then(|_| match assembler {
                Assembler::Anthropic(s) => s.event(&e.event, &e.data),
                Assembler::OpenAi(s) => s.event(&e.data),
            });
        }
        if let Err(e) = result {
            self.fail(e);
        }
    }

    /// The answer is complete (the connection closed).
    pub fn end(&mut self) {
        let Some((mut parser, mut assembler)) = self.stream.take() else { return };
        for e in parser.finish() {
            let r = match &mut assembler {
                Assembler::Anthropic(s) => s.event(&e.event, &e.data),
                Assembler::OpenAi(s) => s.event(&e.data),
            };
            if let Err(e) = r {
                self.notice = Some(e);
                return;
            }
        }
        let reply = match assembler {
            Assembler::Anthropic(s) => s.finish(),
            Assembler::OpenAi(s) => s.finish(),
        };
        if let Stop::Refusal(why) = &reply.stop {
            // The declined answer is not part of the conversation.
            let why = if why.is_empty() { String::new() } else { format!(" {why}") };
            self.notice = Some(format!("{}{why}", tr("The model declined the request.")));
            return;
        }
        if reply.stop == Stop::Length {
            self.notice = Some(tr("The answer reached its length limit.").to_string());
        }
        if reply.blocks.is_empty() {
            if self.notice.is_none() {
                self.notice = Some(tr("The model gave no answer.").to_string());
            }
            return;
        }
        let message = Message { role: Role::Assistant, blocks: reply.blocks };
        self.pending = message.tool_uses().map(|(id, name, input)| (id.to_string(), name.to_string(), input.clone())).collect();
        self.messages.push(message);
    }

    /// The request failed: the answer so far is dropped.
    pub fn fail(&mut self, message: String) {
        self.stream = None;
        self.program = None;
        self.due = false;
        self.notice = Some(message);
    }

    /// The last error of the chat for a bug report: the notice of the last request, or
    /// else the last tool that failed.
    pub fn last_error(&self) -> Option<&str> {
        if let Some(n) = self.notice.as_deref().filter(|n| !n.trim().is_empty()) {
            return Some(n);
        }
        let blocks = self.messages.iter().flat_map(|m| &m.blocks).chain(&self.results);
        blocks.rev().find_map(|b| match b {
            Block::ToolResult { content, is_error: true, .. } => Some(content.as_str()),
            Block::Ran { result: Some(content), is_error: true, .. } => Some(content.as_str()),
            _ => None,
        })
    }

    /// Runs the tool calls of the last answer until one needs the approval of the user;
    /// once all have their results a request is due. Returns whether a tool ran.
    pub fn advance(&mut self, host: &mut dyn Host, offer: &Offer, approvals: &Approvals) -> bool {
        let mut ran = false;
        while self.waiting.is_none() {
            let Some((id, name, input)) = self.pending.pop_front() else { break };
            let call = match self.prepare(host, offer, &id, &name, &input) {
                Ok(call) => call,
                Err(e) => {
                    self.results.push(Block::ToolResult { id, content: e, is_error: true });
                    continue;
                }
            };
            if call.effect == Effect::Read {
                self.run(host, offer, call);
                ran = true;
            } else if self.mode == Mode::Ask {
                let e = "This tool changes the project, which the assistant may not do in Ask mode; the user can switch to Agent mode.".to_string();
                self.results.push(Block::ToolResult { id, content: e, is_error: true });
            } else if call.allowed_by(approvals, |n| self.allowed.contains(n)) {
                self.run(host, offer, call);
                ran = true;
            } else {
                self.waiting = Some(call);
            }
        }
        if self.waiting.is_none() && self.pending.is_empty() && !self.results.is_empty() {
            let results = std::mem::take(&mut self.results);
            self.messages.push(Message { role: Role::User, blocks: results });
            self.due = true;
        }
        ran
    }

    /// The tool a call runs and what it does.
    fn prepare(&self, host: &dyn Host, offer: &Offer, id: &str, name: &str, input: &Value) -> Result<Call, String> {
        let Value::Object(args) = input else {
            return Err(format!("The arguments are not a JSON object: {input}"));
        };
        if host::is_meta(offer, name) && name != "call_tool" {
            return Ok(Call { id: id.into(), tool: name.into(), args: args.clone(), effect: Effect::Read, needs: Vec::new() });
        }
        let (tool, args) = host::target(name, args)?;
        let effect = host.effect(&tool, &args).ok_or_else(|| format!("unknown tool: {tool}"))?;
        let needs = host::approval_names(&tool, &args, |n, a| host.effect(n, a));
        Ok(Call { id: id.into(), tool, args, effect, needs })
    }

    fn run(&mut self, host: &mut dyn Host, offer: &Offer, call: Call) {
        let result = match host::meta(&*host, offer, &call.tool, &call.args) {
            Some(r) if host::is_meta(offer, &call.tool) => r,
            _ => host.call(&call.tool, &call.args),
        };
        let (content, is_error) = match result {
            Ok(v) => (chat::result_text(&v, RESULT_LIMIT), false),
            Err(e) => (chat::cut(e, RESULT_LIMIT), true),
        };
        self.results.push(Block::ToolResult { id: call.id, content, is_error });
    }

    /// The answer of the user to the change waiting for it.
    pub fn decide(&mut self, allow: Allow, host: &mut dyn Host, offer: &Offer, approvals: &mut Approvals) -> bool {
        let Some(call) = self.waiting.take() else { return false };
        match allow {
            Allow::Skip => {
                let content = "The user did not allow this call.".to_string();
                self.results.push(Block::ToolResult { id: call.id, content, is_error: true });
                return false;
            }
            Allow::Chat => self.allowed.extend(call.needs.iter().cloned()),
            Allow::Always => approvals.always.extend(call.needs.iter().cloned()),
            Allow::Once => {}
        }
        self.run(host, offer, call);
        true
    }

    /// Stops the request: the calls not run get results that say so.
    pub fn stop(&mut self) {
        self.stream = None;
        self.program = None;
        self.due = false;
        let open: Vec<String> = self.waiting.take().map(|c| c.id).into_iter().chain(self.pending.drain(..).map(|(id, ..)| id)).collect();
        for id in open {
            self.results.push(Block::ToolResult { id, content: "Stopped by the user.".into(), is_error: true });
        }
        if !self.results.is_empty() {
            let results = std::mem::take(&mut self.results);
            self.messages.push(Message { role: Role::User, blocks: results });
        }
    }

    /// Goes back to before message `at` (a request of the user): what came later is
    /// removed.
    pub fn truncate(&mut self, at: usize) {
        self.stop();
        self.messages.truncate(at);
        self.notice = None;
        // The session of a program still has what came later.
        self.session = None;
    }

    /// The result of the call `id`, once it ran.
    pub fn result(&self, id: &str) -> Option<(&str, bool)> {
        let done = self.messages.iter().flat_map(|m| &m.blocks).chain(&self.results);
        done.filter_map(|b| match b {
            Block::ToolResult { id: i, content, is_error } => Some((i, content.as_str(), *is_error)),
            Block::Ran { id: i, result: Some(content), is_error, .. } => Some((i, content.as_str(), *is_error)),
            _ => None,
        })
        .find(|(i, ..)| i.as_str() == id)
        .map(|(_, c, e)| (c, e))
    }

    /// The request for the agent program of `kind`, if one is due: the text for its
    /// input and the session to go on with. A new session gets the chat so far.
    pub fn program_request(&mut self, kind: Kind, instructions: &str) -> Option<(String, Option<String>)> {
        if !self.due {
            return None;
        }
        self.due = false;
        self.program = Some(Turn { kind: Some(kind), ..Default::default() });
        let session = self.session.as_ref().filter(|s| s.kind == kind).map(|s| s.id.clone());
        let at = self.messages.iter().rposition(Message::is_request).unwrap_or(0);
        let earlier: Vec<(bool, String)> = match session {
            Some(_) => Vec::new(),
            None => self.messages[..at].iter().filter(|m| m.role == Role::Assistant || m.is_request()).map(|m| (m.role == Role::User, m.text())).filter(|(_, t)| !t.trim().is_empty()).collect(),
        };
        let last = self.messages.get(at);
        let context: Vec<&str> = last.into_iter().flat_map(|m| &m.blocks).filter_map(|b| if let Block::Context { text } = b { Some(text.as_str()) } else { None }).collect();
        let request = last.map(Message::text).unwrap_or_default();
        Some((program::prompt(instructions, &earlier, &context.join("\n"), &request), session))
    }

    /// A line the program wrote.
    pub fn program_line(&mut self, line: &str) {
        let Some(kind) = self.program.as_ref().and_then(|t| t.kind) else { return };
        for e in program::events(kind, line) {
            self.program_event(kind, e);
        }
    }

    fn program_event(&mut self, kind: Kind, event: Event) {
        let Some(turn) = self.program.as_mut() else { return };
        match event {
            Event::Session(id) if !id.is_empty() => self.session = Some(Session { kind, id }),
            Event::Session(_) => {}
            Event::Delta(text) => {
                turn.live.push_str(&text);
                turn.calling = None;
            }
            Event::Calling(name) => turn.calling = Some(name),
            Event::Text(text) => {
                turn.live.clear();
                self.add_block(Block::Text { text });
            }
            Event::Tool { id, name, input } => {
                self.flush_live();
                self.add_block(Block::Ran { id, name, input, result: None, is_error: false });
            }
            Event::Result { id, content, is_error } => {
                turn.calling = None;
                let blocks = self.messages.iter_mut().rev().take_while(|m| m.role == Role::Assistant).flat_map(|m| m.blocks.iter_mut());
                for b in blocks {
                    if let Block::Ran { id: i, result, is_error: e, .. } = b {
                        if *i == id {
                            *result = Some(chat::cut(content, RESULT_LIMIT));
                            *e = is_error;
                            break;
                        }
                    }
                }
            }
            Event::Done => turn.done = true,
            Event::Failed(why) => {
                let why = if why.trim().is_empty() { tr("The program reported an error.").to_string() } else { why };
                self.notice = Some(why);
            }
        }
    }

    /// The text written so far becomes a block of the answer.
    fn flush_live(&mut self) {
        let Some(turn) = self.program.as_mut() else { return };
        let text = std::mem::take(&mut turn.live);
        if !text.trim().is_empty() {
            self.add_block(Block::Text { text });
        }
    }

    fn add_block(&mut self, block: Block) {
        match self.messages.last_mut() {
            Some(m) if m.role == Role::Assistant => m.blocks.push(block),
            _ => self.messages.push(Message { role: Role::Assistant, blocks: vec![block] }),
        }
    }

    /// The program ended; `failure` says why when it did not end well.
    pub fn program_end(&mut self, failure: Option<String>) {
        self.flush_live();
        let Some(turn) = self.program.take() else { return };
        if !turn.done {
            if self.notice.is_none() {
                self.notice = Some(failure.filter(|f| !f.trim().is_empty()).unwrap_or_else(|| tr("The program ended without an answer.").to_string()));
            }
            // A session that failed (one the program no longer knows) is not tried again.
            self.session = None;
        }
    }
}

/// The instructions of the model: what the host says, the mode and the language of
/// the user.
pub fn system(host_instructions: &str, mode: Mode, language: &str) -> String {
    let mode = match mode {
        Mode::Ask => "You are in Ask mode: read the project with the tools and answer; you cannot change it.",
        Mode::Agent => {
            "You are in Agent mode: you may change the project with the tools. The user allows each change before it runs and \
can take back a whole request with one undo; say what you changed."
        }
    };
    format!("{host_instructions}\n\n{mode} Answer in {language} unless the user writes in another language. Keep answers short; use Markdown lists and code spans where they help.")
}

#[cfg(test)]
mod tests;
