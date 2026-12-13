//! Workspace files: the saved workspaces of the editor as it exports them, listed,
//! copied, imported, exported, made from a built-in workspace and handed to the editor
//! to open at its next start (`openecraft_client::workspaces`).

use super::{optional, param, Args, Kind, Tool};
use crate::session::Session;
use openecraft_client::workspaces::{self as file, Conflict, Definition, Raw};
use openecraft_i18n::{tr_const, tr_fmt};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const FILE: &str = tr_const!("Workspace file (JSON, exported by the editor)");

pub static TOOLS: &[Tool] = &[
    Tool {
        name: "list_workspaces",
        help: tr_const!("Lists the workspaces of a workspace file with their built-in workspace and description"),
        params: &[param("path", Kind::Str, FILE)],
        needs_project: false,
        run: list_workspaces,
    },
    Tool {
        name: "workspace_save",
        help: tr_const!("Saves a workspace in a workspace file (created if missing): a new one, or one of the file overwritten, in the arrangement of a built-in workspace as its template"),
        params: &[
            param("path", Kind::Str, FILE),
            param("name", Kind::Str, tr_const!("Name of the workspace")),
            param("builtin", Kind::Str, tr_const!("Built-in workspace: schematic, panel, wiring, mounting, review, preplanning, simulation or lighting")),
            optional("description", Kind::Str, tr_const!("Description (default: the one the workspace has)")),
        ],
        needs_project: false,
        run: workspace_save,
    },
    Tool {
        name: "workspace_open",
        help: tr_const!("Hands a workspace of a workspace file to the editor of this computer, which opens it at its next start and keeps it as a saved workspace"),
        params: &[param("path", Kind::Str, FILE), param("name", Kind::Str, tr_const!("Name of the workspace"))],
        needs_project: false,
        run: workspace_open,
    },
    Tool {
        name: "copy_workspace",
        help: tr_const!("Copies a workspace of a workspace file under a new name"),
        params: &[
            param("path", Kind::Str, FILE),
            param("name", Kind::Str, tr_const!("Name of the workspace")),
            param("to", Kind::Str, tr_const!("Name of the copy")),
            optional("description", Kind::Str, tr_const!("Description of the copy (default: the one of the workspace)")),
        ],
        needs_project: false,
        run: copy_workspace,
    },
    Tool {
        name: "delete_workspace",
        help: tr_const!("Removes a workspace from a workspace file"),
        params: &[param("path", Kind::Str, FILE), param("name", Kind::Str, tr_const!("Name of the workspace"))],
        needs_project: false,
        run: delete_workspace,
    },
    Tool {
        name: "import_workspaces",
        help: tr_const!("Adds the workspaces of another workspace file to a workspace file (created if missing)"),
        params: &[
            param("path", Kind::Str, FILE),
            param("workspaces", Kind::Str, tr_const!("Workspace file to take the workspaces of")),
            optional("conflict", Kind::Str, tr_const!("A name in use: refuse (default, nothing is imported) or rename (the next free name, Name (2))")),
        ],
        needs_project: false,
        run: import_workspaces,
    },
    Tool {
        name: "export_workspaces",
        help: tr_const!("Writes workspaces of a workspace file to another workspace file"),
        params: &[
            param("path", Kind::Str, FILE),
            param("output", Kind::Str, tr_const!("Output file (JSON)")),
            optional("names", Kind::Str, tr_const!("Names of the workspaces, separated by commas (default: all)")),
        ],
        needs_project: false,
        run: export_workspaces,
    },
];

fn read(path: &str) -> Result<Vec<Raw>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| tr_fmt!("Cannot read {}: {}", path, openecraft_i18n::io_error(&e)))?;
    file::from_file(&text)
}

/// The workspaces of a file; none when the file is missing.
fn read_or_new(path: &str) -> Result<Vec<Raw>, String> {
    if Path::new(path).exists() {
        read(path)
    } else {
        Ok(Vec::new())
    }
}

/// Writes the file whole or not at all: through a file beside it, renamed (the editor
/// may read it at the same time).
fn write(path: &Path, list: &[Raw]) -> Result<(), String> {
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    let written = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| std::fs::write(&tmp, file::to_file(list)))
        .and_then(|()| std::fs::rename(&tmp, path));
    written.map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        tr_fmt!("Cannot write {}: {}", path.display(), openecraft_i18n::io_error(&e))
    })
}

fn describe(l: &Raw) -> Value {
    json!({ "name": l.name(), "workspace": l.workspace(), "description": l.description() })
}

fn set_description(l: &mut Raw, a: &Args) {
    if let Some(d) = a.str("description") {
        l.0.insert("description".into(), d.trim().into());
    }
}

fn list_workspaces(_: &mut Session, a: &Args) -> Result<Value, String> {
    let list = read(a.req("path"))?;
    Ok(json!({ "workspaces": list.iter().map(describe).collect::<Vec<_>>() }))
}

fn workspace_save(_: &mut Session, a: &Args) -> Result<Value, String> {
    let path = a.req("path");
    let mut list = read_or_new(path)?;
    let (name, template) = (a.req("name").trim(), a.req("builtin"));
    if !list.iter().any(|l| l.name() == name) {
        file::import(&mut list, vec![Raw::from_template(name.to_string(), String::new(), "schematic")], Conflict::Refuse)?;
    }
    file::overwrite(&mut list, name, template)?;
    let saved = list.iter_mut().find(|l| l.name() == name).ok_or_else(|| tr_fmt!("No workspace named {}", name))?;
    set_description(saved, a);
    let answer = describe(saved);
    write(Path::new(path), &list)?;
    Ok(answer)
}

/// Where the editor of this computer looks for a workspace to open at its start.
fn open_file() -> Result<PathBuf, String> {
    let dir = openecraft_client::places::machine_data_dir("OpenECraft");
    dir.map(|d| d.join(file::OPEN_FILE)).ok_or_else(|| tr_fmt!("Cannot write {}: {}", file::OPEN_FILE, openecraft_i18n::io_error(&std::io::Error::from(std::io::ErrorKind::NotFound))))
}

fn workspace_open(_: &mut Session, a: &Args) -> Result<Value, String> {
    open_into(a, &open_file()?)
}

/// Writes the workspace named by `a` to the file `path` the editor opens at its start.
fn open_into(a: &Args, path: &Path) -> Result<Value, String> {
    let list = file::pick(&read(a.req("path"))?, &[a.req("name").to_string()])?;
    write(path, &list)?;
    Ok(json!({ "workspace": describe(&list[0]), "path": path.display().to_string() }))
}

fn copy_workspace(_: &mut Session, a: &Args) -> Result<Value, String> {
    let path = a.req("path");
    let mut list = read(path)?;
    let name = file::copy(&mut list, a.req("name"), a.req("to"))?;
    if let Some(copy) = list.last_mut() {
        set_description(copy, a);
    }
    write(Path::new(path), &list)?;
    Ok(json!({ "copied": name, "workspaces": list.len() }))
}

fn delete_workspace(_: &mut Session, a: &Args) -> Result<Value, String> {
    let path = a.req("path");
    let mut list = read(path)?;
    let name = a.req("name");
    file::pick(&list, &[name.to_string()])?;
    list.retain(|l| l.name() != name);
    write(Path::new(path), &list)?;
    Ok(json!({ "deleted": name, "workspaces": list.len() }))
}

fn import_workspaces(_: &mut Session, a: &Args) -> Result<Value, String> {
    let path = a.req("path");
    let mut list = read_or_new(path)?;
    let conflict = Conflict::parse(a.str("conflict").unwrap_or_default().trim())?;
    let names = file::import(&mut list, read(a.req("workspaces"))?, conflict)?;
    write(Path::new(path), &list)?;
    Ok(json!({ "imported": names, "workspaces": list.len() }))
}

fn export_workspaces(_: &mut Session, a: &Args) -> Result<Value, String> {
    let all = read(a.req("path"))?;
    let names = a.str("names").unwrap_or_default().trim();
    // A name with a comma in it is taken whole.
    let names: Vec<String> = if all.iter().any(|l| l.name() == names) { vec![names.to_string()] } else { names.split(',').map(str::trim).filter(|n| !n.is_empty()).map(String::from).collect() };
    let list = file::pick(&all, &names)?;
    let to = a.req("output");
    write(Path::new(to), &list)?;
    Ok(json!({ "exported": list.iter().map(|l| l.name()).collect::<Vec<_>>(), "path": to }))
}

#[cfg(test)]
mod tests;
