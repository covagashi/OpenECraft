//! Files of saved workspaces (`openecraft_shell::workspaces::Layout`): exported by the
//! editor, imported on another computer, copied, overwritten from a built-in workspace
//! as a template. Shared by the editor and the command line, which keeps the fields of
//! a workspace it does not know as they are ([`Raw`]). The command line hands the editor
//! a workspace to open at its next start in [`OPEN_FILE`].

use openecraft_i18n::{tr, tr_fmt};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// `kind` of a workspace file.
pub const KIND: &str = "openecraft_workspaces";

/// The keys of the built-in workspaces, the templates of a saved one
/// (`openecraft_shell::workspaces::Workspace::key`).
pub const TEMPLATES: [&str; 8] = ["schematic", "panel", "wiring", "mounting", "review", "preplanning", "simulation", "lighting"];

/// The workspace file the editor takes in and opens at its next start, then empties:
/// a setting of this computer (`openecraft_ui::io::read_setting`,
/// [`crate::places::machine_data_dir`]).
pub const OPEN_FILE: &str = "workspace_open.json";

/// A saved workspace as the operations of this module see it.
pub trait Definition: Sized {
    fn name(&self) -> &str;
    fn set_name(&mut self, name: String);
    fn description(&self) -> &str;
    /// A workspace in the default arrangement of the built-in workspace `template` (a
    /// key of [`TEMPLATES`]).
    fn from_template(name: String, description: String, template: &str) -> Self;
}

/// What happens to an imported workspace whose name is taken.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Conflict {
    /// Nothing is imported.
    #[default]
    Refuse,
    /// It gets the next free name, `Name (2)`.
    Rename,
}

impl Conflict {
    pub fn parse(text: &str) -> Result<Conflict, String> {
        match text {
            "" | "refuse" => Ok(Conflict::Refuse),
            "rename" => Ok(Conflict::Rename),
            other => Err(tr_fmt!("Unknown conflict rule: {} (refuse or rename)", other)),
        }
    }
}

/// A workspace whose fields only the editor knows: the command line keeps them as they are.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Raw(pub Map<String, Value>);

impl Raw {
    fn text(&self, key: &str) -> &str {
        self.0.get(key).and_then(Value::as_str).unwrap_or("")
    }

    /// The key of its built-in workspace.
    pub fn workspace(&self) -> &str {
        self.text("workspace")
    }
}

impl Definition for Raw {
    fn name(&self) -> &str {
        self.text("name")
    }

    fn set_name(&mut self, name: String) {
        self.0.insert("name".into(), name.into());
    }

    fn description(&self) -> &str {
        self.text("description")
    }

    fn from_template(name: String, description: String, template: &str) -> Raw {
        let mut map = Map::new();
        map.insert("name".into(), name.into());
        if !description.is_empty() {
            map.insert("description".into(), description.into());
        }
        map.insert("workspace".into(), template.into());
        Raw(map)
    }
}

#[derive(Deserialize)]
struct File<T> {
    kind: String,
    workspaces: Vec<T>,
}

/// `name`, or with ` (2)`, ` (3)`, … the first name no workspace of `list` has.
pub fn free_name<T: Definition>(list: &[T], name: &str) -> String {
    let name = name.trim();
    let taken = |n: &str| list.iter().any(|l| l.name() == n);
    if !taken(name) {
        return name.to_string();
    }
    (2..).map(|n| format!("{name} ({n})")).find(|n| !taken(n)).unwrap_or_default()
}

fn find<'a, T: Definition>(list: &'a mut [T], name: &str) -> Result<&'a mut T, String> {
    list.iter_mut().find(|l| l.name() == name).ok_or_else(|| tr_fmt!("No workspace named {}", name))
}

/// Adds a copy of the workspace `from` named `to`; returns the name.
pub fn copy<T: Definition + Clone>(list: &mut Vec<T>, from: &str, to: &str) -> Result<String, String> {
    let to = to.trim();
    if to.is_empty() {
        return Err(tr("A workspace needs a name").to_string());
    }
    if list.iter().any(|l| l.name() == to) {
        return Err(tr_fmt!("A workspace named {} exists already", to));
    }
    let mut copy = find(list, from)?.clone();
    copy.set_name(to.to_string());
    list.push(copy);
    Ok(to.to_string())
}

/// Adds the workspaces `incoming` to `list`; returns their names in `list`. With
/// [`Conflict::Refuse`] nothing is added when a name is taken.
pub fn import<T: Definition>(list: &mut Vec<T>, incoming: Vec<T>, conflict: Conflict) -> Result<Vec<String>, String> {
    if incoming.iter().any(|l| l.name().trim().is_empty()) {
        return Err(tr("A workspace needs a name").to_string());
    }
    if conflict == Conflict::Refuse {
        let mut seen: Vec<&str> = list.iter().map(Definition::name).collect();
        let mut taken = Vec::new();
        for l in &incoming {
            let name = l.name().trim();
            if seen.contains(&name) {
                taken.push(name.to_string());
            }
            seen.push(name);
        }
        if !taken.is_empty() {
            return Err(tr_fmt!("A workspace named {} exists already", taken.join(", ")));
        }
    }
    let mut names = Vec::new();
    for mut l in incoming {
        let name = free_name(list, l.name());
        l.set_name(name.clone());
        list.push(l);
        names.push(name);
    }
    Ok(names)
}

/// Puts the workspace `name` into the default arrangement of the built-in workspace
/// `template`; its name and description stay.
pub fn overwrite<T: Definition>(list: &mut [T], name: &str, template: &str) -> Result<(), String> {
    if !TEMPLATES.contains(&template) {
        return Err(tr_fmt!("Unknown workspace template: {} ({})", template, TEMPLATES.join(", ")));
    }
    let l = find(list, name)?;
    *l = T::from_template(l.name().to_string(), l.description().to_string(), template);
    Ok(())
}

/// The workspaces of `list` named in `names`, all of them without names.
pub fn pick<T: Definition + Clone>(list: &[T], names: &[String]) -> Result<Vec<T>, String> {
    if names.is_empty() {
        return Ok(list.to_vec());
    }
    names.iter().map(|n| list.iter().find(|l| l.name() == n).cloned().ok_or_else(|| tr_fmt!("No workspace named {}", n))).collect()
}

/// The text of a workspace file.
pub fn to_file<T: Serialize>(list: &[T]) -> String {
    serde_json::to_string_pretty(&serde_json::json!({ "kind": KIND, "workspaces": list })).unwrap_or_default()
}

/// The workspaces of a workspace file.
pub fn from_file<T: DeserializeOwned>(text: &str) -> Result<Vec<T>, String> {
    let file: File<T> = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| tr_fmt!("Not a workspace file: {}", e))?;
    if file.kind != KIND {
        return Err(tr_fmt!("Not a workspace file: {}", file.kind));
    }
    Ok(file.workspaces)
}

#[cfg(test)]
mod tests;
