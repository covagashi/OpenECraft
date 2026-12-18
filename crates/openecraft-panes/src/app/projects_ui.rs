//! Project management window: project database (folders, search, batch changes of
//! project properties, verification of many projects), subprojects, options that
//! show or hide model content, archives and the verification of the open project.

use openecraft_i18n::tr;
use super::{edit_copy, plugins_ui};
use crate::session::Session;
use openecraft_api::Plugins;
use openecraft_core::engine::{FieldValue, Op, TypedOp};
use openecraft_core::model::Project;
use openecraft_core::projects::{self, Batch, Database, Entry};
use openecraft_core::issue::Severity;
use openecraft_core::{subproject, verify};
use egui::RichText;
use openecraft_ui::io as fs;
use serde_json::json;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Database,
    Subprojects,
    Options,
    Archive,
    Verification,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum BatchOp {
    #[default]
    Set,
    Remove,
    Replace,
    Rename,
}

impl BatchOp {
    pub fn title(self) -> &'static str {
        match self {
            BatchOp::Set => tr("Set value"),
            BatchOp::Remove => tr("Remove property"),
            BatchOp::Replace => tr("Replace text"),
            BatchOp::Rename => tr("Rename property"),
        }
    }
}

#[derive(Default)]
pub struct ProjectsUi {
    pub open: bool,
    pub tab: Tab,
    /// Stored by the app.
    pub db: Database,
    pub query: String,
    /// Files of the selected entries.
    pub selected: BTreeSet<String>,
    pub verify_scan: bool,
    pub op: BatchOp,
    pub key: String,
    /// Value to set, text to find or new property name.
    pub value: String,
    pub with: String,
    pub log: Vec<String>,
    pub sub_name: String,
    pub sub_description: String,
    pub sub_structure: String,
    pub sub_pages: BTreeSet<u64>,
    pub new_option: String,
    pub comment: String,
    pub pdf: bool,
    pub compact: bool,
    pub result: Option<verify::Verification>,
    pub repaired: Vec<String>,
    /// What the copies of the selected projects hold.
    pub copy_scope: openecraft_core::project_copy::Scope,
}

pub enum Action {
    Open(String),
    Goto(usize, u64),
    Notify(String),
    Extract,
    Insert,
    OpenArchive,
    Archive,
    Batch(Vec<String>),
    /// Copies the selected projects into a folder.
    Copy(Vec<String>),
    /// A click that changes the project, run after drawing ([`projects_step`]).
    Step(Step),
}

pub fn scan(folder: &str, verify: bool) -> Vec<Entry> {
    fs::files_in(folder, projects::is_project_file).into_iter().map(|p| Entry::load(&p, verify.then_some(openecraft_analysis::checked_analysis as verify::Analyse))).collect()
}

pub fn severity_icon(ui: &egui::Ui, s: Severity) -> RichText {
    match s {
        Severity::Error => RichText::new("⛔").color(crate::style::error()),
        Severity::Warning => RichText::new("⚠").color(crate::style::warning()),
        Severity::Info => RichText::new("ℹ").color(ui.visuals().weak_text_color()),
    }
}

/// The commands of the project management plugin the pane runs.
const COMMANDS: [&str; 8] = ["check_project_data", "discard_subproject", "define_model_option", "remove_model_option", "assign_model_option", "unassign_model_option", "set_model_option", "apply_model_options"];

/// The commands of the project management plugin are there (the plugin is switched on).
pub fn commands_on(plugins: &Plugins) -> bool {
    COMMANDS.iter().all(|c| plugins.command(c).is_some())
}

/// Why the clicks that run its commands are unavailable.
pub fn plugin_off() -> &'static str {
    tr("The plugin Project management is switched off")
}

/// A click of the pane that changes the project: one undo step each.
pub enum Step {
    /// Changes the project properties of the open project (the batch of the project database).
    Batch(Batch),
    /// Gives up the subproject of the name: its pages are unlocked again.
    Discard(String),
    /// Takes the pages out as the subproject of the name and description on the date (its file is saved already).
    Extract { name: String, description: String, pages: Vec<u64>, date: String },
    /// Inserts the edited subproject on the date.
    Insert(Box<Project>, String),
    /// Adds the model option of the name (an option of the name keeps its description and condition).
    Define(String),
    /// Shows or hides the content of the option of the name.
    SetActive(String, bool),
    /// Makes the pages or page items of the ids content of the option of the name.
    Assign(String, Vec<u64>),
    /// Takes the pages or page items of the ids out of their option.
    Unassign(Vec<u64>),
    /// Removes the option of the name; its content stays in the project.
    Remove(String),
    /// Switches the options with a condition by the configurator options.
    ApplyConditions,
    /// Repairs the repairable findings of the verification.
    Repair,
}

/// What a step did, for the message of the pane.
#[derive(Debug, PartialEq)]
pub enum Done {
    Nothing,
    /// Changes of the batch.
    Changes(usize),
    Inserted(subproject::Inserted),
    /// Options switched by their conditions.
    Switched(usize),
    /// The findings repaired.
    Repaired(Vec<String>),
    /// Done with a note: the regions an assignment left out.
    Note(String),
}

/// Runs the click `step` as one undo step (an edit still open, a description typed, is committed first). Discarding a
/// subproject, the clicks on model options and the repair run the commands of the project management plugin; with the
/// plugin switched off they give [`plugin_off`] and change nothing (the pane disables them). The batch and taking out
/// and inserting a subproject have no command of their own and are steps of the pane. A step refused changes nothing.
pub fn projects_step(session: &mut Session, plugins: &Plugins, step: Step) -> Result<Done, String> {
    let command_step = matches!(step, Step::Discard(_) | Step::Define(_) | Step::SetActive(..) | Step::Assign(..) | Step::Unassign(_) | Step::Remove(_) | Step::ApplyConditions | Step::Repair);
    if command_step && !commands_on(plugins) {
        return Err(plugin_off().to_string());
    }
    let mut run = |name: &str, args: serde_json::Value| plugins_ui::run_named(session, plugins, name, args);
    match step {
        Step::Discard(name) => run("discard_subproject", json!({ "name": name })).map(|_| Done::Nothing),
        Step::Define(name) => run("define_model_option", json!({ "name": name.trim() })).map(|_| Done::Nothing),
        Step::SetActive(name, active) => run("set_model_option", json!({ "name": name, "active": active })).map(|_| Done::Nothing),
        Step::Assign(name, ids) => run("assign_model_option", json!({ "name": name, "ids": ids })).map(|a| a["note"].as_str().map_or(Done::Nothing, |note| Done::Note(note.into()))),
        Step::Unassign(ids) => run("unassign_model_option", json!({ "ids": ids })).map(|_| Done::Nothing),
        Step::Remove(name) => run("remove_model_option", json!({ "name": name })).map(|_| Done::Nothing),
        Step::ApplyConditions => run("apply_model_options", json!({})).map(|a| Done::Switched(a["switched"].as_array().map_or(0, Vec::len))),
        Step::Batch(b) => {
            let mut n = 0;
            edit_copy(session, "change_project_properties", |prj| {
                n = b.apply(prj)?.len();
                Ok(())
            })?;
            Ok(Done::Changes(n))
        }
        Step::Extract { name, description, pages, date } => {
            edit_copy(session, "extract_subproject", |prj| subproject::extract(prj, &name, &description, &pages, &date).map(|_| ()))?;
            Ok(Done::Nothing)
        }
        Step::Insert(sub, date) => {
            let mut done = None;
            edit_copy(session, "insert_subproject", |prj| {
                done = Some(subproject::insert(prj, &sub, &date)?);
                Ok(())
            })?;
            Ok(done.map_or(Done::Nothing, Done::Inserted))
        }
        Step::Repair => run("check_project_data", json!({ "repair": true }))
            .map(|a| Done::Repaired(a["repaired"].as_array().map(|r| r.iter().filter_map(|v| v.as_str().map(String::from)).collect()).unwrap_or_default())),
    }
}

/// The description and condition typed into the row `row` of the model options, for the option `name`.
#[derive(Clone, Debug, PartialEq)]
pub struct OptionFields {
    pub row: usize,
    pub name: String,
    pub description: String,
    pub condition: String,
}

/// The descriptions and conditions `typed` instead of the project's, as an edit that stays open while the user types:
/// one undo step at the commit after the gesture. Each row names its option: the row when it still holds the option,
/// otherwise the option of the name; one that is gone is left out. Only these texts are compared (the content an
/// option hides holds measures, which may not be numbers).
pub fn open_model_options(session: &mut Session, typed: &[OptionFields]) -> Result<(), String> {
    let now = &session.prj.model_options;
    let row = |f: &OptionFields| now.options.get(f.row).is_some_and(|o| o.name == f.name).then_some(f.row).or_else(|| now.options.iter().position(|o| o.name == f.name));
    let changed: Vec<(usize, &OptionFields)> = typed.iter().filter_map(|f| row(f).map(|i| (i, f))).filter(|(i, f)| now.options[*i].description != f.description || now.options[*i].condition != f.condition).collect();
    if changed.is_empty() {
        return Ok(());
    }
    let mut after = now.clone();
    for (i, f) in changed {
        after.options[i].description = f.description.clone();
        after.options[i].condition = f.condition.clone();
    }
    // Made from the project's own field: the op fits.
    let op = TypedOp::set_field(FieldValue::model_options(now.clone()), FieldValue::model_options(after));
    session.apply_ops(vec![Op::Typed(op)]).map_err(|e| e.to_string())
}
