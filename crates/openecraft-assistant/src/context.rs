//! What the editor adds to a request of the user, as the model reads it: the page
//! shown, the selection and the messages of the project check. The user chooses what
//! goes along (the chips above the input).

use openecraft_core::issue::{Issue, Severity};
use openecraft_core::model::Project;
use openecraft_core::structure::page_full_name;

/// Errors and warnings named, at most.
const ISSUES: usize = 8;

/// The context of a request; empty when nothing goes along. `issues`: the messages of the
/// check and whether they are current (false: of an earlier state, the check was cancelled).
pub fn context(prj: &Project, page: Option<usize>, selection: &[u64], issues: Option<(&[Issue], bool)>) -> String {
    let mut out = Vec::new();
    let pg = page.and_then(|p| prj.pages.get(p));
    if let Some(pg) = pg {
        let desc = if pg.description.trim().is_empty() { String::new() } else { format!(" (\"{}\")", pg.description.trim()) };
        out.push(format!("The editor shows page {}{desc}.", page_full_name(pg)));
    }
    if let (Some(pg), false) = (pg, selection.is_empty()) {
        let named: Vec<String> = pg.symbols.iter().filter(|s| selection.contains(&s.id)).map(|s| if s.tag.is_empty() { format!("{} (id {})", s.sym, s.id) } else { format!("{} {} (id {})", s.tag, s.sym, s.id) }).collect();
        let others: Vec<String> = selection.iter().filter(|id| !pg.symbols.iter().any(|s| s.id == **id)).map(u64::to_string).collect();
        let mut text = format!("Selected there: {} items", selection.len());
        if !named.is_empty() {
            text += &format!("; symbols {}", named.join(", "));
        }
        if !others.is_empty() {
            text += &format!("; other items with the ids {}", others.join(", "));
        }
        out.push(text + ".");
    }
    if let Some((issues, current)) = issues {
        let open: Vec<&Issue> = issues.iter().filter(|i| !i.accepted && i.severity != Severity::Info).collect();
        let count = |s| open.iter().filter(|i| i.severity == s).count();
        let mut text = format!("Project check: {} errors, {} warnings.", count(Severity::Error), count(Severity::Warning));
        if !current {
            text += " These are the messages of an earlier state: the project changed since it was last checked.";
        }
        for i in open.iter().take(ISSUES) {
            let place = i.target.and_then(|(p, _)| prj.pages.get(p)).map(|p| format!(" (page {})", page_full_name(p))).unwrap_or_default();
            text += &format!("\n- {}: {}{place}", i.severity.key(), i.message());
        }
        if open.len() > ISSUES {
            text += &format!("\n- and {} more", open.len() - ISSUES);
        }
        out.push(text);
    }
    out.join("\n")
}

#[cfg(test)]
mod tests;
