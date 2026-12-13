//! Project tools: files, project properties, undo / redo.

use super::{edit_copy, optional, param, Args, Kind, Param, Tool};
use crate::session::{Session, Upgrade};
use openecraft_core::index::Index;
use openecraft_core::model::*;
use openecraft_core::issue::Severity;
use openecraft_core::sample;
use openecraft_i18n::{tr, tr_const, tr_fmt};
use serde_json::{json, Value};

const DISCARD: Param = optional("discard", Kind::Bool, tr_const!("Discard unsaved changes of the open project"));
const UPGRADE: Param = optional("upgrade", Kind::Bool, tr_const!("Upgrade a project of an older file format to the current one; the original is kept as <file>.format<N>.bak"));

pub static TOOLS: &[Tool] = &[
    Tool {
        name: "new_project",
        help: tr_const!("Creates a new project (optionally the demo project) and saves it if a path is given"),
        params: &[
            optional("path", Kind::Str, tr_const!("File to save the project to (.oec; .oecproj: a project folder; .oecp: a split project in the folder of the file)")),
            optional("name", Kind::Str, tr_const!("Project name")),
            optional("creator", Kind::Str, tr_const!("Who creates the project (Created by)")),
            optional("date", Kind::Str, tr_const!("Date of the project")),
            optional("demo", Kind::Bool, tr_const!("Start from the demo project")),
            optional("example", Kind::Str, tr_const!("Start from an example project (names: list_examples)")),
            optional("template", Kind::Str, tr_const!("Start from a project template (list_project_templates: the bundled ones such as Machine or Motor starter direct on line, and those of the templates folder) or a template file")),
            optional("values", Kind::Object, tr_const!("Values of the parameters of the template (name: value, e.g. POWER_KW: 7.5); the others keep their default")),
            optional("wizard", Kind::Object, tr_const!("Start from the project wizard for meter cabinets with these answers (see plan_meter_cabinet)")),
            optional("edit", Kind::Bool, tr_const!("Open the template itself to change it: placeholders, parameters and page conditions stay (save_project_template saves it)")),
            optional("overwrite", Kind::Bool, tr_const!("Replace the file at path if it exists")),
            DISCARD,
        ],
        needs_project: false,
        run: new_project,
    },
    Tool {
        name: "list_examples",
        help: tr_const!("Lists the example projects, from a first circuit to a whole plant, with the features each one shows"),
        params: &[],
        needs_project: false,
        run: list_examples,
    },
    Tool {
        name: "open_project",
        help: tr_const!("Opens a project file or archive (one of an older file format is saved only with upgrade)"),
        params: &[param("path", Kind::Str, tr_const!("Project file (.oec), project folder (.oecproj), index of a split project (.oecp) or archive (.oecz)")), DISCARD, UPGRADE],
        needs_project: false,
        run: open_project,
    },
    Tool {
        name: "import_project",
        help: tr_const!("Opens the project file of another program, e.g. of Elektroplanung (.epr), as a new project; it has no file until save_project gets a path"),
        params: &[
            param("path", Kind::Str, tr_const!("File of the other program, e.g. a project of Elektroplanung (.epr)")),
            optional("importer", Kind::Str, tr_const!("Name of the importer (default: chosen by the extension)")),
            optional("options", Kind::Str, tr_const!("Parameters of the importer as name=value, separated by commas, e.g. fit=true")),
            optional("inspect", Kind::Bool, tr_const!("Imports nothing: says what to know before the import (e.g. how many sheets do not fit their page) and which parameters the importer has")),
            DISCARD,
        ],
        needs_project: false,
        run: import_project,
    },
    Tool {
        name: "import_into",
        help: tr_const!("Imports a file of another system into the open project, e.g. a device list: matches its records to the objects by their foreign key, else by device tag, and lists what would be added and changed; with dry_run false it makes the change as one undo step and records the foreign keys of the new devices"),
        params: &[
            param("path", Kind::Str, tr_const!("File of the other system, e.g. a device list (.csv)")),
            optional("merger", Kind::Str, tr_const!("Name of the import (default: chosen by the extension)")),
            optional("options", Kind::Str, tr_const!("Parameters of the import as name=value, separated by commas, e.g. system=erp")),
            optional("dry_run", Kind::Bool, tr_const!("Only list what the import would change (default: true)")),
            optional("only", Kind::Str, tr_const!("Imports only the records of these device tags, separated by commas (default: all but deletions; a device is deleted only when its tag is named here)")),
            optional("scheme", Kind::Str, tr_const!("Import scheme of the project that says which columns hold the tag, the ID and the fields (list_import_schemes)")),
        ],
        needs_project: true,
        run: import_into,
    },
    Tool {
        name: "save_project",
        help: tr_const!("Saves the project to its file or to a new path"),
        params: &[optional("path", Kind::Str, tr_const!("New file name (save as)")), optional("upgrade", Kind::Bool, tr_const!("Agree that a project of an older file format is written over in the current one; the original is kept beside it"))],
        needs_project: true,
        run: save_project,
    },
    Tool {
        name: "new_project_id",
        help: tr_const!("Gives the open project folder a new project ID, e.g. a folder copied by hand that is to be a project of its own; the project stays as it is"),
        params: &[optional("keep", Kind::Bool, tr_const!("Keeps the ID instead: opening the folder copied by hand no longer says it is a copy"))],
        needs_project: true,
        run: new_project_id,
    },
    Tool {
        name: "project_info",
        help: tr_const!("Shows the project properties, file, number of pages and devices and the check result"),
        params: &[],
        needs_project: true,
        run: project_info,
    },
    Tool {
        name: "set_project_info",
        help: tr_const!("Changes project properties"),
        params: &[
            optional("name", Kind::Str, tr_const!("Project name")),
            optional("description", Kind::Str, tr_const!("Description")),
            optional("company", Kind::Str, tr_const!("Company")),
            optional("creator", Kind::Str, tr_const!("Creator")),
            optional("date", Kind::Str, tr_const!("Date")),
            optional("revision", Kind::Str, tr_const!("Revision")),
            optional("properties", Kind::Object, tr_const!("User defined properties (name: value; an empty value removes it)")),
            optional("logo", Kind::Str, tr_const!("PNG or JPEG file of the project logo (cover page, title blocks); empty removes it")),
        ],
        needs_project: true,
        run: set_project_info,
    },
    Tool {
        name: "replay_conflicts",
        help: tr_const!("Lists the changes of the operation journal that opening the project folder replayed over files changed meanwhile (a git pull, another program) and that conflict with them, per object and property: the files' value, which the project kept, the journal's value and whether it can be taken (take_replayed)"),
        params: &[],
        needs_project: true,
        run: replay_conflicts,
    },
    Tool {
        name: "take_replayed",
        help: tr_const!("Decides the conflicts of the replay of the operation journal (replay_conflicts): the ones picked take the journal's value as one step that can be undone, the others keep the files' value; the list is empty afterwards"),
        params: &[optional("take", Kind::Str, tr_const!("Indices of the conflicts that take the journal's value, separated by ','; none: all keep the files' value"))],
        needs_project: true,
        run: take_replayed,
    },
    Tool { name: "undo", help: tr_const!("Undoes the last change"), params: &[], needs_project: true, run: undo },
    Tool { name: "redo", help: tr_const!("Redoes the last undone change"), params: &[], needs_project: true, run: redo },
];

fn ensure_unsaved_ok(s: &Session, a: &Args) -> Result<(), String> {
    if s.unsaved() && !a.flag("discard") {
        return Err(tr("The open project has unsaved changes: save it first or pass discard").to_string());
    }
    Ok(())
}

fn summary(s: &mut Session) -> Result<Value, String> {
    let an = s.checked()?;
    let prj = s.project()?;
    let count = |sev| an.issues.iter().filter(|i| i.severity == sev && !i.accepted).count();
    let i = &prj.info;
    Ok(json!({
        "name": i.name,
        "description": i.description,
        "company": i.company,
        "creator": i.creator,
        "date": i.date,
        "revision": i.revision,
        "properties": i.properties,
        "logo": i.logo.as_ref().map(|l| json!({ "name": l.file.name, "px": l.px })),
        "file": s.path.as_ref().map(|p| p.display().to_string()),
        "unsaved": s.unsaved(),
        "pages": prj.pages.len(),
        "devices": Index::build(prj).devices.len(),
        "unknown_property_rows": openecraft_core::properties::unknown_rows(prj),
        "errors": count(Severity::Error),
        "warnings": count(Severity::Warning),
        "can_undo": s.can_undo(),
        "can_redo": s.can_redo(),
    }))
}

fn new_project(s: &mut Session, a: &Args) -> Result<Value, String> {
    ensure_unsaved_ok(s, a)?;
    if let Some(path) = a.str("path").filter(|p| std::path::Path::new(p).exists() && !a.flag("overwrite")) {
        return Err(tr_fmt!("{} exists already: pass overwrite to replace it", path));
    }
    let mut prj = if a.flag("demo") {
        sample::demo_project()
    } else if let Some(key) = a.str("example") {
        sample::example(key).ok_or_else(|| tr_fmt!("Unknown example {}: see list_examples", key))?
    } else if let Some(answers) = a.value("wizard") {
        let w: openecraft_core::project_wizard::Wizard = serde_json::from_value(answers.clone()).map_err(|e| tr_fmt!("Not valid answers of the wizard: {}", e))?;
        w.check().map_err(|name| openecraft_api::builtin::common::too_large(name, answers.get(name)))?;
        openecraft_core::project_wizard::build(&w, &openecraft_core::project_wizard::catalog())?
    } else if let Some(t) = a.str("template") {
        let template = super::templates::find(s, t)?;
        if a.flag("edit") {
            openecraft_core::project_templates::from_template(&template, "", "")
        } else {
            openecraft_core::project_templates::instantiate(&template, a.str("name").unwrap_or_default(), "", &super::templates::given(a))?
        }
    } else {
        Project::new_default()
    };
    if let Some(name) = a.str("name") {
        prj.info.name = name.into();
    }
    // Empty values, as MCP clients send for those not given, keep the template's.
    if let Some(creator) = a.str("creator").filter(|v| !v.trim().is_empty()) {
        prj.info.creator = creator.into();
    }
    if let Some(date) = a.str("date").filter(|v| !v.trim().is_empty()) {
        prj.info.date = date.into();
    }
    s.replace(prj, None);
    if let Some(path) = a.str("path") {
        // A new project is a project folder unless the name asks for a file (a project
        // extension or `.json`); a dot in a name is no extension.
        let path = if path.to_lowercase().ends_with(".json") { path.to_string() } else { openecraft_core::projects::with_ext(path, openecraft_core::store::layout::EXT) };
        s.save(Some(&path))?;
    }
    summary(s)
}

fn list_examples(_: &mut Session, _: &Args) -> Result<Value, String> {
    let list: Vec<Value> = sample::EXAMPLES
        .iter()
        .map(|e| json!({ "name": e.key, "level": e.level, "title": tr(e.title), "description": tr(e.description) }))
        .collect();
    Ok(json!(list))
}

fn open_project(s: &mut Session, a: &Args) -> Result<Value, String> {
    ensure_unsaved_ok(s, a)?;
    let conv = s.open_as(a.req("path"), if a.flag("upgrade") { Upgrade::Agreed } else { Upgrade::Ask })?;
    let mut out = summary(s)?;
    out["format"] = json!(conv.from);
    if let Some(note) = conv.message() {
        out["conversion"] = json!(note);
    }
    // Changes to a project of an older format stay in memory until the user agrees.
    if let Some(note) = s.not_written() {
        out["not_written"] = json!(note);
    }
    if !s.replay_conflicts().is_empty() {
        out["replay_conflicts"] = json!(s.replay_conflicts().len());
    }
    add_changed(s, &mut out)?;
    add_copy(s, &mut out);
    Ok(out)
}

/// A project folder that looks like a copy made by hand of another one (`copy_of`, the
/// manifest of the other), added to an answer with what to do about it (`copy_note`);
/// an answer that is no object gets it on stderr. An MCP server confined to a folder
/// does not name another folder outside it.
pub(crate) fn add_copy(s: &Session, out: &mut Value) {
    let Some(of) = s.copy_of() else { return };
    let found = copy_answer(std::path::Path::new(of), s.mcp_root.as_deref());
    match out {
        Value::Object(map) => map.extend(found),
        _ => eprintln!("{}", Value::Object(found)),
    }
}

/// What [`add_copy`] adds for a copy of the folder of the manifest `of`, by an MCP server
/// confined to `root` if it is.
fn copy_answer(of: &std::path::Path, root: Option<&std::path::Path>) -> serde_json::Map<String, Value> {
    let visible = root.is_none_or(|root| crate::mcp::resolve(of).starts_with(crate::mcp::resolve(root)));
    let shown = openecraft_core::fsys::display_path(of);
    let note = match visible {
        true => tr_fmt!("This project folder looks like a copy of {}: new_project_id gives it a project ID of its own, new_project_id --keep keeps the ID", shown),
        false => tr("This project folder looks like a copy of another folder on this computer: new_project_id gives it a project ID of its own, new_project_id --keep keeps the ID").to_string(),
    };
    let mut found = serde_json::Map::new();
    if visible {
        found.insert("copy_of".into(), json!(shown));
    }
    found.insert("copy_note".into(), json!(note));
    found
}

/// Files of a project folder changed since this app last wrote it (a merge, a pull), as
/// the session read them: added to an answer (`changed_files`) with the data check of
/// `check_project_data` (`data_check`, read only: nothing is written into the folder).
/// An answer that is no object gets them on stderr.
pub(crate) fn add_changed(s: &Session, out: &mut Value) -> Result<(), String> {
    if s.changed.is_empty() {
        return Ok(());
    }
    let check = openecraft_api::builtin::management::data_check(s.project()?);
    match out {
        Value::Object(map) => {
            map.insert("changed_files".into(), json!(s.changed));
            map.insert("data_check".into(), check);
        }
        _ => eprintln!("{}", json!({ "changed_files": s.changed, "data_check": check })),
    }
    Ok(())
}

fn import_project(s: &mut Session, a: &Args) -> Result<Value, String> {
    let inspect = a.flag("inspect");
    if !inspect {
        ensure_unsaved_ok(s, a)?;
    }
    let path = a.req("path");
    // What can be imported, for the answer to a file or a name no importer knows.
    let known = || s.plugins.importers().map(|i| format!("{} (.{})", i.name, i.extensions.join(", ."))).collect::<Vec<_>>().join("; ");
    let importer = match a.str("importer") {
        Some(name) => s.plugins.importer(name).ok_or_else(|| tr_fmt!("No importer named {} (importers: {})", name, known()))?,
        None => s.plugins.importer_for(path).ok_or_else(|| tr_fmt!("No importer reads {} (importers: {})", path, known()))?,
    }
    .clone();
    let bytes = std::fs::read(path).map_err(|e| tr_fmt!("Cannot read {}: {}", path, e))?;
    if inspect {
        let parameters: Vec<Value> = importer.params.iter().map(|p| json!({ "name": p.name, "help": openecraft_api::params::text(&p.help) })).collect();
        return Ok(json!({ "importer": importer.name, "notes": importer.notes_of(&bytes)?, "parameters": parameters }));
    }
    let mut options = serde_json::Map::new();
    for (k, v) in super::output::split_options(a.str("options").unwrap_or_default())? {
        let p = importer.params.iter().find(|p| p.name == k).ok_or_else(|| tr_fmt!("Unknown parameter: {}", k))?;
        let value = p.kind.parse(&v).ok_or_else(|| tr_fmt!("Parameter {} has the wrong type", k))?;
        options.insert(k, value);
    }
    let got = (importer.run)(&bytes, &openecraft_api::Args(&options))?;
    s.replace(got.project, None);
    let mut out = summary(s)?;
    out["importer"] = json!(importer.name);
    out["not_imported"] = json!(got.left_out);
    Ok(out)
}

fn import_into(s: &mut Session, a: &Args) -> Result<Value, String> {
    use openecraft_core::interchange::{self, Action};
    let path = a.req("path");
    let known = || s.plugins.mergers().map(|m| format!("{} (.{})", m.name, m.extensions.join(", ."))).collect::<Vec<_>>().join("; ");
    let merger = match a.str("merger") {
        Some(name) => s.plugins.merger(name).ok_or_else(|| tr_fmt!("No import named {} (imports: {})", name, known()))?,
        None => s.plugins.merger_for(path).ok_or_else(|| tr_fmt!("No import reads {} (imports: {})", path, known()))?,
    }
    .clone();
    let bytes = std::fs::read(path).map_err(|e| tr_fmt!("Cannot read {}: {}", path, e))?;
    let mut options = serde_json::Map::new();
    for (k, v) in super::output::split_options(a.str("options").unwrap_or_default())? {
        let p = merger.params.iter().find(|p| p.name == k).ok_or_else(|| tr_fmt!("Unknown parameter: {}", k))?;
        let value = p.kind.parse(&v).ok_or_else(|| tr_fmt!("Parameter {} has the wrong type", k))?;
        options.insert(k, value);
    }
    let incoming = (merger.run)(&bytes, &openecraft_api::Args(&options))?;
    let prj = s.project()?;
    let scheme = a.str("scheme").filter(|n| !n.trim().is_empty()).map(|n| interchange::scheme(prj, n.trim())).transpose()?;
    let mut proposal = interchange::propose_with(prj, &incoming, scheme)?;
    // A deletion only when its tag is named.
    let chosen = match a.str("only") {
        Some(only) => only.split(',').map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect(),
        None => proposal.rows.iter().filter(|r| r.action != Action::Delete).map(|r| r.key.clone()).collect(),
    };
    let apply = proposal.only(&chosen);
    if a.str("only").is_some() {
        proposal = apply.clone();
    }
    let dry_run = a.value("dry_run").and_then(Value::as_bool).unwrap_or(true);
    let applied = !dry_run && apply.changes_anything();
    if applied {
        edit_copy(s, "import_into", |prj| {
            interchange::apply(prj, &apply);
            Ok(())
        })?;
    }
    Ok(json!({
        "merger": merger.name,
        "system": proposal.system,
        "applied": applied,
        "added": proposal.count(Action::Add),
        "changed": proposal.count(Action::Change),
        "unchanged": proposal.count(Action::Unchanged),
        "ambiguous": proposal.count(Action::Ambiguous),
        "not_in_file": proposal.count(Action::Missing),
        "to_delete": proposal.count(Action::Delete),
        "deleted": if applied { apply.count(Action::Delete) } else { 0 },
        "scheme": proposal.scheme,
        "columns": proposal.columns,
        "rows": proposal.rows,
        "ignored_fields": proposal.ignored,
        "not_imported": proposal.left_out,
    }))
}

fn save_project(s: &mut Session, a: &Args) -> Result<Value, String> {
    if a.flag("upgrade") {
        s.agree_upgrade();
    }
    let path = s.save(a.str("path"))?;
    let mut out = json!({ "path": path.display().to_string() });
    // Files another program changed meanwhile were kept and read in.
    add_changed(s, &mut out)?;
    Ok(out)
}

fn new_project_id(s: &mut Session, a: &Args) -> Result<Value, String> {
    if a.flag("keep") {
        // False for a folder that was not told as a copy: nothing was recorded.
        return Ok(json!({ "kept": s.keep_project_id()? }));
    }
    let id = s.new_project_id()?;
    Ok(json!({ "project_id": id }))
}

fn project_info(s: &mut Session, _: &Args) -> Result<Value, String> {
    summary(s)
}

fn set_project_info(s: &mut Session, a: &Args) -> Result<Value, String> {
    let logo = match a.str("logo") {
        Some("") => Some(None),
        Some(path) => Some(Some(super::sheets::read_picture(path)?)),
        None => None,
    };
    edit_copy(s, "set_project_info", |prj| {
        let info = &mut prj.info;
        for (name, field) in [
            ("name", &mut info.name),
            ("description", &mut info.description),
            ("company", &mut info.company),
            ("creator", &mut info.creator),
            ("date", &mut info.date),
            ("revision", &mut info.revision),
        ] {
            if let Some(v) = a.str(name) {
                *field = v.into();
            }
        }
        if let Some(Value::Object(props)) = a.value("properties") {
            let mut values = Vec::new();
            for (k, v) in props {
                let text = match v {
                    Value::String(s) => s.clone(),
                    Value::Number(n) => n.to_string(),
                    Value::Bool(b) => b.to_string(),
                    Value::Null => String::new(),
                    _ => return Err(tr_fmt!("Property {} needs a text or a number", k)),
                };
                // A setting is checked as `set_setting` checks it, before a property is written.
                if let Some(d) = openecraft_core::settings::defs().find(|d| d.key == *k) {
                    openecraft_core::settings::check_project(&d.key, &text)?;
                    d.check(&text)?;
                }
                values.push((k.clone(), text));
            }
            for (k, v) in values {
                if openecraft_core::settings::defs().any(|d| d.key == k) {
                    openecraft_core::settings::set(prj, &k, &v)?;
                    continue;
                }
                let info = &mut prj.info;
                match v.trim() {
                    "" => info.properties.remove(&k),
                    _ => info.properties.insert(k, v),
                };
            }
        }
        if let Some(logo) = logo {
            prj.info.logo = logo;
        }
        Ok(())
    })?;
    summary(s)
}

/// The conflicts of the replay of the operation journal on opening, as rows ([`openecraft_session::conflicts`]).
fn replay_conflicts(s: &mut Session, _: &Args) -> Result<Value, String> {
    let rows = openecraft_session::conflicts::rows(s.project()?, s.replay_conflicts());
    let rows: Vec<Value> = rows
        .into_iter()
        .map(|r| json!({ "index": r.index, "seq": r.seq, "object": r.subject, "property": r.property, "files": r.files, "journal": r.journal, "takes": r.takes }))
        .collect();
    Ok(json!({ "conflicts": rows }))
}

fn take_replayed(s: &mut Session, a: &Args) -> Result<Value, String> {
    let picked = a
        .str("take")
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(|t| t.parse::<usize>().map_err(|_| tr_fmt!("There is no conflict {}", t)))
        .collect::<Result<std::collections::BTreeSet<_>, _>>()?;
    let picked: Vec<usize> = picked.into_iter().collect();
    let all = s.replay_conflicts().len();
    s.take_replayed(&picked)?;
    Ok(json!({ "taken": picked.len(), "kept": all - picked.len() }))
}

fn undo(s: &mut Session, _: &Args) -> Result<Value, String> {
    let done = s.undo()?;
    Ok(json!({ "undone": done, "can_undo": s.can_undo(), "can_redo": s.can_redo() }))
}

fn redo(s: &mut Session, _: &Args) -> Result<Value, String> {
    let done = s.redo()?;
    Ok(json!({ "redone": done, "can_undo": s.can_undo(), "can_redo": s.can_redo() }))
}

#[cfg(test)]
mod tests;
