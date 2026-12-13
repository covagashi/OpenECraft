//! The Help pane (F1): the quick guide, the tutorial (`docs/tutorial.md`, rendered),
//! the keyboard shortcuts, the version, the version history (one page per version of
//! `CHANGELOG.md`, grouped by series: `whats_new`) and the legal texts (the legal
//! notice of who runs a web editor, the disclaimer, the privacy notice). F1 or the pane
//! menu › Help opens the tutorial chapter of the pane in use.

use super::*;

pub const TUTORIAL: &str = include_str!("../../../../docs/tutorial.md");
pub const PRODUCT: &str = "OpenECraft";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Guide,
    /// Chapter of the tutorial (index of its `##` heading; 0 is the introduction).
    Tutorial(usize),
    Shortcuts,
    About,
    Legal,
    /// The version history: every version with its headlines.
    Versions,
    /// A version of the history (index in `whats_new::history`, newest first).
    Version(usize),
}

pub struct HelpUi {
    pub section: Section,
    pub scroll_top: bool,
    /// The legal notice of who runs this web editor, read when first shown.
    pub legal: Option<openecraft_parts::legal::LegalNotice>,
}

impl Default for HelpUi {
    fn default() -> Self {
        HelpUi { section: Section::Guide, scroll_top: false, legal: None }
    }
}

/// The chapters of the tutorial: heading and lines.
pub fn chapters() -> Vec<(String, Vec<&'static str>)> {
    let mut out: Vec<(String, Vec<&'static str>)> = vec![(String::new(), Vec::new())];
    for line in TUTORIAL.lines() {
        if let Some(h) = line.strip_prefix("## ") {
            out.push((h.trim().to_string(), Vec::new()));
        } else if let Some(h) = line.strip_prefix("# ") {
            out[0].0 = h.trim().to_string();
        } else if let Some(last) = out.last_mut() {
            last.1.push(line);
        }
    }
    out
}

/// The tutorial chapter of a pane (by the number in its heading).
pub fn chapter_of(pane: Pane) -> usize {
    use ToolPane as T;
    match pane {
        Pane::Navigator(LeftTab::Pages) => 2,
        Pane::Page | Pane::PageView(_) | Pane::Library | Pane::Navigator(LeftTab::Devices | LeftTab::Unplaced) | Pane::Properties => 3,
        Pane::Navigator(LeftTab::Connections | LeftTab::Cables) | Pane::Tool(T::Potentials | T::ConnectionClasses | T::Cables) => 4,
        Pane::Tool(T::Parts | T::DataPortal) => 5,
        Pane::Navigator(LeftTab::Strips) | Pane::Tool(T::TerminalStrips | T::Plugs) => 6,
        Pane::Navigator(LeftTab::Plc) | Pane::Tool(T::PlcOverview | T::PlcHardware) => 7,
        Pane::Navigator(LeftTab::Check) => 8,
        Pane::Tool(T::Reports | T::ReportBlocks | T::ReportDesigner | T::Tables | T::Forms) => 9,
        Pane::LayoutSpaces | Pane::LayoutView | Pane::LayoutProperties | Pane::WiringChecklist | Pane::WiringWorkbench | Pane::LightingView | Pane::Tool(T::Lighting | T::LightingResults | T::LightingYear) => 10,
        Pane::Navigator(LeftTab::Review) | Pane::Tool(T::Revisions | T::Compare | T::ChangeRequests) => 12,
        Pane::Tool(T::Plugins) => 13,
        _ => 1,
    }
}

/// The chapter F1 opens: the one of the pane in use (`active`, else the document
/// `doc`); in the Help pane itself F1 keeps what it shows (`None`).
pub fn key_help(active: Option<Pane>, doc: Pane) -> Option<usize> {
    match active {
        Some(Pane::Tool(ToolPane::Help)) => None,
        other => Some(chapter_of(other.unwrap_or(doc))),
    }
}

/// Renders the Markdown of the tutorial and the changelog: headings, lists, paragraphs,
/// code blocks, `code`, *emphasis*, **strong** and the text of [links](address).
pub fn markdown(ui: &mut egui::Ui, lines: &[&str]) {
    let mut para = String::new();
    let mut code = false;
    let flush = |ui: &mut egui::Ui, para: &mut String| {
        if !para.trim().is_empty() {
            ui.label(inline(ui, para.trim()));
            ui.add_space(4.0);
        }
        para.clear();
    };
    for line in lines {
        let t = line.trim_end();
        if t.trim_start().starts_with("```") {
            flush(ui, &mut para);
            code = !code;
            continue;
        }
        if code {
            ui.monospace(t);
            continue;
        }
        if let Some(h) = t.strip_prefix("### ") {
            flush(ui, &mut para);
            ui.label(RichText::new(h).strong());
        } else if t.trim_start().starts_with("- ") || starts_numbered(t) {
            flush(ui, &mut para);
            para.push_str(t.trim_start());
        } else if t.is_empty() {
            flush(ui, &mut para);
        } else {
            if !para.is_empty() {
                para.push(' ');
            }
            para.push_str(t.trim());
        }
    }
    flush(ui, &mut para);
}

pub fn starts_numbered(t: &str) -> bool {
    let t = t.trim_start();
    let digits = t.chars().take_while(|c| c.is_ascii_digit()).count();
    digits > 0 && t[digits..].starts_with(". ")
}

/// The text of a line without the addresses of its links: `[text](address)` → `text`.
pub fn link_texts(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(open) = rest.find('[') {
        let after = &rest[open + 1..];
        let link = after.find("](").and_then(|mid| after[mid + 2..].find(')').map(|end| (mid, mid + 2 + end)));
        match link {
            Some((mid, end)) if !after[..mid].contains('[') => {
                out.push_str(&rest[..open]);
                out.push_str(&after[..mid]);
                rest = &after[end + 1..];
            }
            _ => {
                out.push_str(&rest[..=open]);
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// A line with `code` (monospace), *emphasis* (italics) and **strong** text.
pub fn inline(ui: &egui::Ui, s: &str) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let body = egui::TextStyle::Body.resolve(ui.style());
    let mono = egui::TextStyle::Monospace.resolve(ui.style());
    let color = ui.visuals().text_color();
    let strong = ui.visuals().strong_text_color();
    let s = link_texts(s);
    let text = s.strip_prefix("- ").map(|r| format!("•  {r}")).unwrap_or_else(|| s.clone());
    let mut code = false;
    for (i, part) in text.split('`').enumerate() {
        if i > 0 {
            code = !code;
        }
        if code {
            job.append(part, 0.0, egui::TextFormat::simple(mono.clone(), color));
            continue;
        }
        for (k, run) in part.split("**").enumerate() {
            let bold = k % 2 == 1;
            for (j, seg) in run.split('*').enumerate() {
                let italics = j % 2 == 1;
                let fmt = egui::TextFormat { italics, ..egui::TextFormat::simple(body.clone(), if bold || italics { strong } else { color }) };
                job.append(seg, 0.0, fmt);
            }
        }
    }
    job.wrap.max_width = ui.available_width();
    job
}
