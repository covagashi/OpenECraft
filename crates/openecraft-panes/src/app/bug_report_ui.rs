//! Report a bug (Help, the quick access row): the form of `openecraft_ui::bug_report`
//! in a dialog, with the technical details of the editor: what is open, how much the
//! project holds and the last messages, but no names or contents of the project.

use openecraft_ui::bug_report::{self};
use std::fmt::Write as _;

/// The last messages of the session a report lists, each cut to `MESSAGE_CHARS`.
pub const REPORT_MESSAGES: usize = 8;
pub const MESSAGE_CHARS: usize = 300;

/// What the details say about the open project: counts only.
pub struct ProjectFacts {
    pub pages: usize,
    pub page: usize,
    pub page_kind: String,
    pub devices: usize,
    pub connections: usize,
    pub errors: usize,
    pub warnings: usize,
    pub notes: usize,
    pub unsaved: bool,
    pub shared: bool,
}

/// What the details say about the AI assistant: its settings and the last error, no
/// keys and no chat.
pub struct AssistantFacts {
    /// The kind of the provider in use (`Codex`, `Anthropic`, …); `None`: none set up.
    pub provider: Option<String>,
    /// What the check of an agent program found (its version and path, or the error).
    pub program: Option<String>,
    pub mode: String,
    pub changes_without_asking: bool,
    pub endpoint: bool,
    pub endpoint_trusted: bool,
    pub last_error: Option<String>,
}

/// One line of text of a report: the home folder hidden, cut to `MESSAGE_CHARS`.
fn report_line(text: &str) -> String {
    let mut text: String = bug_report::hide_home(text).replace('\n', " ");
    if text.chars().count() > MESSAGE_CHARS {
        text = format!("{}…", text.chars().take(MESSAGE_CHARS).collect::<String>());
    }
    text
}

/// The assistant's part of the technical details (Markdown).
pub fn assistant_details(a: &AssistantFacts) -> String {
    let yes = |b: bool| if b { "yes" } else { "no" };
    let mut out = String::from("\n### Assistant\n");
    let _ = writeln!(out, "- Provider: {}", a.provider.as_deref().unwrap_or("none"));
    if let Some(program) = &a.program {
        let _ = writeln!(out, "- Program: {}", report_line(program));
    }
    let _ = writeln!(out, "- Mode: {}", a.mode);
    let _ = writeln!(out, "- Changes without asking: {}", yes(a.changes_without_asking));
    let endpoint = if !a.endpoint { "off" } else if a.endpoint_trusted { "on, changes without asking" } else { "on" };
    let _ = writeln!(out, "- MCP endpoint for agents: {endpoint}");
    let _ = writeln!(out, "- Last error: {}", a.last_error.as_deref().map(report_line).unwrap_or_else(|| "none".into()));
    out
}

/// The editor's part of the technical details (Markdown).
pub fn details(facts: &ProjectFacts, shell: &[(&str, String)], plugins: &[String], messages: &[(crate::style::Level, String)]) -> String {
    let yes = |b: bool| if b { "yes" } else { "no" };
    let mut out = String::new();
    for (name, value) in shell {
        let _ = writeln!(out, "- {name}: {value}");
    }
    let _ = writeln!(out, "- External plugins: {}", if plugins.is_empty() { "none".to_string() } else { plugins.join(", ") });
    let _ = write!(
        out,
        "\n### Project\n- Pages: {} (current: {} of {}, {})\n- Devices: {}\n- Connections: {}\n- Check: {} errors, {} warnings, {} notes\n- Unsaved changes: {}\n- Shared on a project server: {}\n",
        facts.pages,
        facts.page + 1,
        facts.pages,
        facts.page_kind,
        facts.devices,
        facts.connections,
        facts.errors,
        facts.warnings,
        facts.notes,
        yes(facts.unsaved),
        yes(facts.shared),
    );
    let shown = messages.len().min(REPORT_MESSAGES);
    if shown == 0 {
        out.push_str("\n### Messages\nnone\n");
    } else {
        let _ = writeln!(out, "\n### Messages (last {shown} of {})", messages.len());
        for (level, text) in &messages[messages.len() - shown..] {
            let _ = writeln!(out, "- {level:?}: {}", report_line(text));
        }
    }
    out
}
