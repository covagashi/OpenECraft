use super::*;
use openecraft_ui::bug_report::{self, Action};
pub(crate) use openecraft_panes::app::bug_report_ui::*;

impl App {
    /// Opens the bug report with the details as they are now and a screenshot: in
    /// `bug_report_window`, as the device index is taken out of the session while the
    /// ribbon and the panes (which run the command) are drawn.
    pub(super) fn report_bug(&mut self) {
        self.bug_report_wanted = true;
    }

    fn bug_report_details(&self, ctx: &egui::Context) -> String {
        let issues = &self.session.analysis.issues;
        let count = |s: Severity| issues.iter().filter(|i| i.severity == s && !i.accepted).count();
        let prj = &self.session.prj;
        let facts = ProjectFacts {
            pages: prj.pages.len(),
            page: self.session.page,
            page_kind: prj.pages.get(self.session.page).map(|p| format!("{:?}", p.kind)).unwrap_or_default(),
            devices: self.session.index.devices.len(),
            connections: self.session.analysis.connections.len(),
            errors: count(Severity::Error),
            warnings: count(Severity::Warning),
            notes: count(Severity::Info),
            unsaved: self.session.dirty(),
            shared: self.remote.project().is_some(),
        };
        let mut tool = format!("{:?}", self.editor.tool);
        tool.truncate(tool.char_indices().nth(80).map_or(tool.len(), |(i, _)| i));
        let shell = [
            ("Workspace", self.workspace.title().to_string()),
            ("Document pane", format!("{:?}", self.active_doc)),
            ("Last pane used", self.active_pane.map(|p| format!("{p:?}")).unwrap_or_else(|| "none".into())),
            ("Tool", tool),
            ("UI scale", format!("{:.2}", self.shell.ui_scale)),
            ("Text contrast", format!("{:.2}", self.shell.text_contrast)),
            ("Graphics", self.graphics.clone().unwrap_or_else(|| "unknown".into())),
            ("Title bar", if self.own_title_bar() { "app" } else if self.driver_frame { "system (graphics driver)" } else if self.title_bar_choice() { "system (setting)" } else { "system" }.to_string()),
        ];
        let plugins: Vec<String> = self
            .plugins
            .list()
            .iter()
            .filter(|p| matches!(p.origin, openecraft_api::Origin::External(_)))
            .map(|p| format!("{} {}{}", p.info.id, p.info.version, if p.enabled { "" } else { " (disabled)" }))
            .collect();
        let messages: Vec<(crate::style::Level, String)> = self
            .messages
            .iter()
            .map(|m| (m.level, if m.detail.is_empty() { m.text.clone() } else { format!("{} ({})", m.text, m.detail) }))
            .collect();
        let mut out = bug_report::environment(ctx, "OpenECraft", env!("CARGO_PKG_VERSION"));
        out.push_str(&details(&facts, &shell, &plugins, &messages));
        let a = &self.assistant;
        let provider = a.settings.provider();
        let assistant = AssistantFacts {
            provider: provider.map(|p| format!("{:?}", p.kind)),
            program: provider.and_then(|p| a.versions.get(&p.id)).map(|v| v.clone().unwrap_or_else(|e| format!("not found: {e}"))),
            mode: format!("{:?}", a.agent.mode),
            changes_without_asking: a.settings.approvals.everything,
            endpoint: a.settings.endpoint,
            endpoint_trusted: a.settings.endpoint_trusted,
            last_error: a.agent.last_error().map(str::to_string),
        };
        out.push_str(&assistant_details(&assistant));
        out
    }

    /// The dialog of the bug report; hidden while its screenshot is taken. Esc keeps it
    /// open: what was written is only dropped by Close.
    pub(super) fn bug_report_window(&mut self, ctx: &egui::Context) {
        if std::mem::take(&mut self.bug_report_wanted) {
            let mut details = self.bug_report_details(ctx);
            match self.bug_report_about.take() {
                Some(issue) => {
                    details.push_str(&issue.details);
                    self.bug_report.begin_about(ctx, details, &issue.title, &issue.what, &issue.steps);
                }
                None => self.bug_report.begin(ctx, details),
            }
        }
        self.bug_report.poll(ctx);
        if self.bug_report.draft.is_none() || self.bug_report.capturing() {
            return;
        }
        let (window, _esc) = self.dialogs.window(ctx, tr("Report a bug"), "bug_report", None);
        let mut open = true;
        let height = (ctx.content_rect().height() - 220.0).clamp(160.0, 640.0);
        let mut action = Action::None;
        window.open(&mut open).default_width(560.0).show(ctx, |ui| {
            action = bug_report::form(ui, &mut self.bug_report, height);
        });
        match action {
            Action::Close => open = false,
            Action::SaveScreenshot => {
                if let Some(draft) = &mut self.bug_report.draft {
                    if let Some(png) = draft.screenshot_png() {
                        let result = png.and_then(|bytes| self.io.save_bytes_as("openecraft-bug-report.png", ("PNG", "png"), &bytes)).map(|path| path.is_some());
                        draft.saved(result);
                    }
                }
            }
            Action::None => {}
        }
        if !open {
            self.bug_report.close();
        }
    }
}

#[cfg(test)]
mod tests;
