//! The settings of the project checks ("Prüfläufe"): levels, switched off checks,
//! accepted messages and the check scheme file. The built-in checks themselves are
//! registry entries of `openecraft-analysis`.

use crate::issue::{Issue, Severity};
use crate::model::*;

/// Applies the project's check settings to the issues the checks found: changed
/// levels (`Off` removes the message) and accepted messages. The host skips disabled
/// checks before running them ([`is_enabled`]).
pub fn apply_settings(prj: &Project, issues: Vec<Issue>) -> Vec<Issue> {
    use crate::model::checks::Level;
    let s = &prj.check_settings;
    issues
        .into_iter()
        .filter_map(|mut i| {
            match s.level(&i.code()) {
                Some(Level::Off) => return None,
                Some(Level::Error) => i.severity = Severity::Error,
                Some(Level::Warning) => i.severity = Severity::Warning,
                Some(Level::Info) => i.severity = Severity::Info,
                None => {}
            }
            if !s.accepted.is_empty() {
                let id = i.finding_key();
                i.accepted = s.accepted.iter().any(|a| a.id == id);
            }
            Some(i)
        })
        .collect()
}

/// The check runs (not switched off in the project's check settings).
pub fn is_enabled(prj: &Project, check: &str) -> bool {
    prj.check_settings.is_enabled(check)
}

/// Accepts a message as checked (or takes the acceptance back with `accept` false).
pub fn accept(prj: &mut Project, issue: &Issue, accept: bool, note: &str, user: &str, date: &str) {
    let id = issue.finding_key();
    prj.check_settings.accepted.retain(|a| a.id != id);
    if accept {
        prj.check_settings.accepted.push(crate::model::checks::Accepted { id, message: issue.message(), note: note.into(), user: user.into(), date: date.into() });
    }
}

/// The check scheme of the project as a file: checks switched off and changed message
/// levels (the accepted messages belong to the project and stay out), the form every
/// version reads.
pub fn scheme_json(prj: &Project) -> String {
    let s = &prj.check_settings;
    let scheme = crate::model::checks::CheckSettings { disabled: s.disabled_checks(), levels: s.message_levels(), ..Default::default() };
    serde_json::to_string_pretty(&scheme).unwrap_or_default()
}

/// Takes the checks switched off and the message levels of a scheme file into the scheme the
/// project uses (made when it has none); the accepted messages of the project stay.
pub fn apply_scheme(prj: &mut Project, json: &str) -> Result<(), String> {
    let name = prj.check_settings.active_mut().name.clone();
    import_scheme(prj, &name, json)
}

/// Makes the check scheme `name` (a library item) from a scheme file, or gives the one of that
/// name its checks switched off and its message levels (categories and severities stay), and
/// lets the project use it.
pub fn import_scheme(prj: &mut Project, name: &str, json: &str) -> Result<(), String> {
    let not_scheme = |e: String| openecraft_i18n::tr_fmt!("Not a check scheme: {}", e);
    let value: serde_json::Value = serde_json::from_str(json).map_err(|e| not_scheme(e.to_string()))?;
    // Any other JSON object (a project, a settings scheme) would pass as an empty scheme.
    let Some(map) = value.as_object() else {
        return Err(not_scheme("JSON object expected".into()));
    };
    if let Some(key) = map.keys().find(|k| !SCHEME_KEYS.contains(&k.as_str())) {
        return Err(not_scheme(format!("unknown field `{key}`")));
    }
    let scheme: crate::model::checks::CheckSettings = serde_json::from_value(value).map_err(|e| not_scheme(e.to_string()))?;
    let s = &mut prj.check_settings;
    s.upgrade();
    s.scheme = name.to_string();
    s.set_disabled(&scheme.disabled);
    s.set_levels(scheme.levels);
    Ok(())
}

/// The fields of a check scheme file.
const SCHEME_KEYS: [&str; 3] = ["disabled", "levels", "accepted"];

/// Accepted messages that no check reports any more (the object changed or the
/// problem was solved).
pub fn stale_accepted<'a>(prj: &'a Project, issues: &[Issue]) -> Vec<&'a crate::model::checks::Accepted> {
    let live: std::collections::HashSet<String> = issues.iter().map(Issue::finding_key).collect();
    prj.check_settings.accepted.iter().filter(|a| !live.contains(&a.id)).collect()
}

/// The messages as CSV (`Severity;Code;Message;Page;Item;Accepted`).
pub fn issues_csv(prj: &Project, issues: &[Issue]) -> String {
    let cell = |s: &str| if s.contains([';', '"', '\n']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.to_string() };
    let mut out = String::from("Severity;Code;Message;Page;Item;Accepted\n");
    for i in issues {
        let page = i.target.and_then(|t| prj.pages.get(t.0)).map(|p| p.name.clone()).unwrap_or_default();
        let item = i.target.map(|t| t.1).filter(|id| *id != 0).map(|id| id.to_string()).unwrap_or_default();
        out.push_str(&format!("{};{};{};{};{};{}\n", i.severity.key(), cell(&i.code()), cell(&i.message()), cell(&page), item, if i.accepted { "yes" } else { "" }));
    }
    out
}

/// Drops the accepted messages whose last object the step from `before` deleted (roadmap 2.34):
/// the state of a finding goes in the step that deletes what it is about, so that undo brings it
/// back. One with an object left, one about no object and one whose objects were gone before stay
/// (maintenance removes those, `maintenance::remove_resolved_state`). Only a page or what it holds
/// deleted drops a message; `pages`: the pages the step changed, `None` for all. Gives how many it dropped.
pub fn follow(prj: &mut Project, before: &Project, pages: Option<&[u64]>) -> usize {
    use std::collections::HashSet;
    if prj.check_settings.accepted.is_empty() {
        return 0;
    }
    let held = |p: &Project| -> HashSet<u64> {
        p.pages.iter().filter(|pg| pages.is_none_or(|ids| ids.contains(&pg.id))).flat_map(|pg| std::iter::once(pg.id).chain(crate::options::item_ids(pg))).collect()
    };
    let (was, is) = (held(before), held(prj));
    if was.is_subset(&is) {
        return 0;
    }
    // An object not on the pages compared is looked for in the whole project (a plugin may name an enclosure or an item of
    // the layout too), only for a message about an object gone from them.
    let off = prj.ids_off_pages();
    let exists = |id: u64| is.contains(&id) || prj.pages.iter().any(|pg| pg.id == id || crate::options::item_ids(pg).contains(&id)) || off.contains(&id);
    let gone = |key: &str| {
        let ids = crate::issue::parse_key(key).map(|(_, _, ids)| ids).unwrap_or_default();
        ids.iter().any(|id| was.contains(id) && !is.contains(id)) && !ids.iter().any(|id| exists(*id))
    };
    let n = prj.check_settings.accepted.len();
    prj.check_settings.accepted.retain(|a| !gone(&a.id));
    n - prj.check_settings.accepted.len()
}

#[cfg(test)]
mod tests;
