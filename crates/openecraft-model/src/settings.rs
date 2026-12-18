//! Settings levels (roadmap 3.23, AG-24 of `docs/architecture/storage.md`): a setting is a
//! built-in property of the project (`PropDef::setting`) that resolves through the program
//! default, the company, the workstation, the user and the project; the most specific level
//! wins. The project level is the project's own value (`info.properties`, saved in the project
//! file); the outer levels are files of this computer the front ends read at start and
//! [`install`] here, never a field of the project.

use crate::model::properties::{PropDef, Values};
use crate::model::Project;
use crate::properties::{self, Object, Origin};
use openecraft_i18n::{tr_const, tr_fmt};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::RwLock;

/// Moving a device leaves its lines and lists a warning per line (roadmap 1.25).
pub const WARN_MOVED: &str = "project.warn_moved";

/// The editor reopens the project of the last session when it starts (roadmap F01.1).
/// Asked before a project is open: only the levels of this computer count ([`outer`]).
pub const REOPEN_PROJECT: &str = "project.reopen_last_project";

/// A project reopened at the start shows the page that was shown when the editor ended.
pub const REOPEN_PAGE: &str = "project.reopen_last_page";

/// A project reopened at the start opens the dialogs again that were open when the editor
/// ended.
pub const REOPEN_DIALOGS: &str = "project.reopen_dialogs";

/// Environment variable naming the settings file of the company level.
pub const COMPANY_VAR: &str = "OPENECRAFT_COMPANY_SETTINGS";

/// A level a setting may come from, least specific first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingLevel {
    Default,
    Company,
    Workstation,
    User,
    Project,
}

impl SettingLevel {
    pub const ALL: [SettingLevel; 5] = [SettingLevel::Default, SettingLevel::Company, SettingLevel::Workstation, SettingLevel::User, SettingLevel::Project];
    /// The levels of this computer, in the order they are asked.
    pub const OUTER: [SettingLevel; 3] = [SettingLevel::User, SettingLevel::Workstation, SettingLevel::Company];

    pub fn key(self) -> &'static str {
        match self {
            SettingLevel::Default => "default",
            SettingLevel::Company => "company",
            SettingLevel::Workstation => "workstation",
            SettingLevel::User => "user",
            SettingLevel::Project => "project",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            SettingLevel::Default => tr_const!("Program default"),
            SettingLevel::Company => tr_const!("Company"),
            SettingLevel::Workstation => tr_const!("Workstation"),
            SettingLevel::User => tr_const!("User"),
            SettingLevel::Project => tr_const!("Project"),
        }
    }

    pub fn parse(text: &str) -> Result<SettingLevel, String> {
        SettingLevel::ALL.into_iter().find(|l| l.key() == text.trim()).ok_or_else(|| tr_fmt!("Unknown settings level: {}", text))
    }
}

/// The values of the levels of this computer, by setting key.
#[derive(Clone, Debug, Default, PartialEq, Hash)]
pub struct Levels {
    pub company: Values,
    pub workstation: Values,
    pub user: Values,
}

impl Levels {
    /// The values of an outer level; `None` for the default and the project.
    pub fn of(&self, level: SettingLevel) -> Option<&Values> {
        match level {
            SettingLevel::Company => Some(&self.company),
            SettingLevel::Workstation => Some(&self.workstation),
            SettingLevel::User => Some(&self.user),
            SettingLevel::Default | SettingLevel::Project => None,
        }
    }

    pub fn of_mut(&mut self, level: SettingLevel) -> Option<&mut Values> {
        match level {
            SettingLevel::Company => Some(&mut self.company),
            SettingLevel::Workstation => Some(&mut self.workstation),
            SettingLevel::User => Some(&mut self.user),
            SettingLevel::Default | SettingLevel::Project => None,
        }
    }
}

/// The values of the file of `level`: a JSON object of setting keys and texts. Keys that
/// are no setting and values the setting refuses are left out (a newer program may have
/// written them), with a note each. A setting given both by its key and by its last part
/// takes the key's value, with a note. A whole number written as a JSON float (`50.0`) is
/// read as the number; one outside the range of its setting is kept within it, with a note.
pub fn parse(text: &str, level: SettingLevel) -> Result<(Values, Vec<String>), String> {
    let map: BTreeMap<String, serde_json::Value> = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| tr_fmt!("Not a settings file: {}", e))?;
    let (mut values, mut notes) = (Values::new(), Vec::new());
    for (key, v) in &map {
        if let Some(d) = def(key).filter(|d| d.key != *key && map.contains_key(&d.key)) {
            notes.push(tr_fmt!("Setting {} is given twice: its full key counts", d.key));
            continue;
        }
        let mut text = match v {
            // JSON null: no value.
            serde_json::Value::Null => continue,
            serde_json::Value::Array(_) | serde_json::Value::Object(_) => {
                notes.push(tr_fmt!("Setting {} takes a single value, not a list or an object: its value is left out", key));
                continue;
            }
            serde_json::Value::Number(n) => match n.as_f64().filter(|f| !n.is_i64() && !n.is_u64() && f.fract() == 0.0 && f.abs() < 9e15) {
                Some(f) => format!("{}", f as i64),
                None => n.to_string(),
            },
            other => value_text(other.clone()),
        };
        if let Some((d, (least, most))) = def(key).and_then(|d| Some((d, range(&d.key)?))) {
            if let Some(n) = text.trim().parse::<i64>().ok().map(|n| n.clamp(least, most)).filter(|n| n.to_string() != text.trim()) {
                notes.push(tr_fmt!("Setting {} takes a whole number from {} to {}: {} is read as {}", d.key, least, most, text.trim(), n));
                text = n.to_string();
            }
        }
        if let Err(e) = check_level(level, key, &text).and_then(|_| set_in(&mut values, key, &text)) {
            notes.push(e);
        }
    }
    Ok((values, notes))
}

/// The text of a value of a settings file: a JSON text as it is, anything else as JSON.
pub fn value_text(v: serde_json::Value) -> String {
    match v {
        serde_json::Value::String(s) => s,
        other => other.to_string(),
    }
}

/// Sets `key` to `value` in the values of a level ("" removes it), checked as the setting
/// checks it. Returns the full key.
pub fn set_in(values: &mut Values, key: &str, value: &str) -> Result<&'static str, String> {
    let d = def(key).ok_or_else(|| tr_fmt!("Unknown setting: {}", key))?;
    let v = d.check(value)?;
    if d.key == crate::representation::ACTIVE_TYPES {
        crate::representation::check_active(&v)?;
    }
    check_range(&d.key, &v)?;
    if v.is_empty() {
        values.remove(&d.key);
    } else {
        values.insert(d.key.clone(), v);
    }
    Ok(&d.key)
}

/// Refuses a value of a setting of the user alone ([`user_only`]) for the company or the
/// workstation level ("" removes nothing and passes).
pub fn check_level(level: SettingLevel, key: &str, value: &str) -> Result<(), String> {
    let full = def(key).map_or(key, |d| d.key.as_str());
    if user_only(full) && matches!(level, SettingLevel::Company | SettingLevel::Workstation) && !value.trim().is_empty() {
        return Err(tr_fmt!("{} is a setting of the user: only the settings file of the user holds it", full));
    }
    Ok(())
}

static LEVELS: RwLock<Levels> = RwLock::new(Levels { company: BTreeMap::new(), workstation: BTreeMap::new(), user: BTreeMap::new() });

thread_local! {
    /// The levels of [`with_levels`], which win over the installed ones on this thread.
    static OVERRIDE: RefCell<Option<Levels>> = const { RefCell::new(None) };
}

static ALL_READ: AtomicBool = AtomicBool::new(true);

/// Whether every settings file of this computer that exists was read at the last
/// [`install`] (`places::install_settings` tells it): while one was not, a setting may
/// show its default only because its file could not be read, so what it limits is not
/// cut by it (the recent projects).
pub fn all_read() -> bool {
    ALL_READ.load(Ordering::Relaxed)
}

pub fn set_all_read(read: bool) {
    ALL_READ.store(read, Ordering::Relaxed);
}

/// Puts the levels of this computer in place for every project of the program.
pub fn install(levels: Levels) {
    *LEVELS.write().unwrap_or_else(|e| e.into_inner()) = levels;
}

/// The levels in place.
pub fn installed() -> Levels {
    OVERRIDE.with(|o| o.borrow().clone()).unwrap_or_else(|| LEVELS.read().unwrap_or_else(|e| e.into_inner()).clone())
}

/// A number for the levels in place, another one when a value of them changes: for a report that can show a setting
/// (`Report::stamp`), since the levels are no part of the project.
pub fn stamp() -> u64 {
    let mut h = DefaultHasher::new();
    installed().hash(&mut h);
    h.finish()
}

/// Runs `f` with `levels` in place of the installed ones on this thread alone (tests: the
/// installed levels are shared by every thread).
#[doc(hidden)]
pub fn with_levels<R>(levels: Levels, f: impl FnOnce() -> R) -> R {
    struct Restore(Option<Levels>);
    impl Drop for Restore {
        fn drop(&mut self) {
            OVERRIDE.with(|o| *o.borrow_mut() = self.0.take());
        }
    }
    let _restore = Restore(OVERRIDE.with(|o| o.borrow_mut().replace(levels)));
    f()
}

/// The value of the most specific level of this computer that has one, and that level.
pub fn outer(key: &str) -> Option<(String, SettingLevel)> {
    let find = |l: &Levels| SettingLevel::OUTER.into_iter().filter(|level| check_level(*level, key, "x").is_ok()).find_map(|level| Some((l.of(level)?.get(key)?.clone(), level)));
    match OVERRIDE.with(|o| o.borrow().as_ref().map(find)) {
        Some(found) => found,
        None => find(&LEVELS.read().unwrap_or_else(|e| e.into_inner())),
    }
}

/// The project's value of a setting from the field older versions kept it in, asked while
/// the project has no value of its own. The field is cleared when the setting is written
/// (`properties::set`), so nothing is written to it again.
pub fn legacy(prj: &Project, key: &str) -> Option<String> {
    (key == WARN_MOVED && prj.wire_settings.warn_moved).then(|| "true".to_string())
}

/// Clears the field an older version kept the setting `key` in.
pub fn clear_legacy(prj: &mut Project, key: &str) {
    if key == WARN_MOVED {
        prj.wire_settings.warn_moved = false;
    }
}

/// The settings: the built-in properties marked as one.
pub fn defs() -> impl Iterator<Item = &'static PropDef> {
    properties::builtin().iter().filter(|d| d.setting)
}

/// A setting by its key or its last part (`warn_moved`).
pub fn def(name: &str) -> Option<&'static PropDef> {
    let name = name.trim();
    defs().find(|d| d.key == name).or_else(|| defs().find(|d| d.key.rsplit('.').next() == Some(name)))
}

fn known(name: &str) -> Result<&'static PropDef, String> {
    def(name).ok_or_else(|| tr_fmt!("Unknown setting: {}", name))
}

/// The value of a setting for the project and the level it comes from.
pub fn resolve(prj: &Project, key: &str) -> (String, SettingLevel) {
    let (value, origin) = properties::get_origin(prj, &Object::Project, key);
    let level = match origin {
        Origin::User => SettingLevel::User,
        Origin::Workstation => SettingLevel::Workstation,
        Origin::Company => SettingLevel::Company,
        Origin::Default | Origin::None => SettingLevel::Default,
        _ => SettingLevel::Project,
    };
    (value, level)
}

/// A yes / no setting; no value is no.
pub fn get_bool(prj: &Project, key: &str) -> bool {
    resolve(prj, key).0 == "true"
}

/// The name written as creator of a new project, as author of a new revision and of
/// comments, markups and approvals while no name is known from the project server, in
/// place of the fallback name ([`signer`]; roadmap F27B.9, override identity). A setting of
/// this computer ([`machine_only`]) and of the user alone ([`user_only`]).
pub const IDENTITY: &str = "project.identity";

/// The undo steps kept (roadmap F27B.9); none: [`crate::history::MAX_STEPS`].
pub const UNDO_STEPS: &str = "project.undo_steps";

/// The entries of the editor's list of recent projects (roadmap F27B.9); none:
/// [`RECENT_PROJECTS_DEFAULT`]. A setting of this computer ([`machine_only`]).
pub const RECENT_PROJECTS: &str = "project.recent_projects";

/// The entries of the list of recent projects without a setting.
pub const RECENT_PROJECTS_DEFAULT: usize = 12;

/// The undo steps and the entries of the list of recent projects a setting may ask for.
const UNDO_STEPS_RANGE: (i64, i64) = (1, 10_000);
const RECENT_PROJECTS_RANGE: (i64, i64) = (0, 100);

/// A setting of this computer alone: the project level neither takes nor gives a value
/// ([`IDENTITY`]: a project file must not sign for its users; [`REOPEN_PROJECT`],
/// [`REOPEN_PAGE`], [`REOPEN_DIALOGS`] and [`RECENT_PROJECTS`]: asked before a project is open;
/// the settings of the environment ([`ENVIRONMENT`]): how this computer shows every project;
/// the paths, the category tree and the backup ([`PATHS`]): the folders and files of this
/// computer; the import of 3D data ([`IMPORT`]): read into the parts of this computer, before
/// a project).
pub fn machine_only(key: &str) -> bool {
    matches!(key, REOPEN_PROJECT | REOPEN_PAGE | REOPEN_DIALOGS | IDENTITY | RECENT_PROJECTS) || ENVIRONMENT.contains(&key) || PATHS.contains(&key) || IMPORT.contains(&key)
}

/// The size of the grips of a selected item in the flat views and of the control points
/// in the 3D view, px (roadmap F27B.9, handler size); none: [`HANDLE_SIZE_DEFAULT`].
pub const HANDLE_SIZE: &str = "project.handle_size";
/// How near the pointer snaps to a key point (an object snap), px; none:
/// [`KEY_POINT_RADIUS_DEFAULT`].
pub const KEY_POINT_RADIUS: &str = "project.key_point_radius";
/// How long the marker of a key point stays after the pointer left it, ms; none: 0.
pub const KEY_POINT_TIME: &str = "project.key_point_time";
/// The colour of what is selected in the 2D and 3D views (`#rrggbb`); none: the theme's.
pub const SELECTION_COLOR: &str = "project.selection_color";
/// The colour of what is highlighted (potentials, the selected wire and its ends).
pub const HIGHLIGHT_COLOR: &str = "project.highlight_color";
/// The colour of a new object while it is placed (the preview at the pointer).
pub const NEW_OBJECT_COLOR: &str = "project.new_object_color";
/// The 3D view shows no axis triad in its corner.
pub const HIDE_AXIS_TRIAD: &str = "project.hide_axis_triad";

/// The settings of the 2D and 3D environment of the user (roadmap F27B.9, E-27-443 and
/// E-27-447), in the order the settings dialog shows them.
pub const ENVIRONMENT: [&str; 7] = [HANDLE_SIZE, KEY_POINT_RADIUS, KEY_POINT_TIME, SELECTION_COLOR, HIGHLIGHT_COLOR, NEW_OBJECT_COLOR, HIDE_AXIS_TRIAD];

/// The colours of the environment.
pub const COLORS: [&str; 3] = [SELECTION_COLOR, HIGHLIGHT_COLOR, NEW_OBJECT_COLOR];

pub const HANDLE_SIZE_DEFAULT: usize = 7;
pub const KEY_POINT_RADIUS_DEFAULT: usize = 10;
const HANDLE_SIZE_RANGE: (i64, i64) = (3, 30);
const KEY_POINT_RADIUS_RANGE: (i64, i64) = (2, 50);
const KEY_POINT_TIME_RANGE: (i64, i64) = (0, 10_000);

/// The size of the grips ([`HANDLE_SIZE`]), px.
pub fn handle_size() -> f32 {
    outer_count(HANDLE_SIZE, HANDLE_SIZE_DEFAULT, HANDLE_SIZE_RANGE) as f32
}

/// How near the pointer snaps to a key point ([`KEY_POINT_RADIUS`]), px.
pub fn key_point_radius() -> f32 {
    outer_count(KEY_POINT_RADIUS, KEY_POINT_RADIUS_DEFAULT, KEY_POINT_RADIUS_RANGE) as f32
}

/// How long the marker of a key point stays ([`KEY_POINT_TIME`]), seconds.
pub fn key_point_time() -> f64 {
    outer_count(KEY_POINT_TIME, 0, KEY_POINT_TIME_RANGE) as f64 / 1000.0
}

/// The colour of the levels of this computer for `key` (one of [`COLORS`]), if one is set.
pub fn color(key: &str) -> Option<[u8; 3]> {
    outer(key).and_then(|(v, _)| parse_color(&v))
}

/// Whether the 3D view shows its axis triad ([`HIDE_AXIS_TRIAD`]).
pub fn axis_triad() -> bool {
    outer(HIDE_AXIS_TRIAD).is_none_or(|(v, _)| v != "true")
}

/// A colour written `#rrggbb`.
pub fn parse_color(text: &str) -> Option<[u8; 3]> {
    let hex = text.trim().strip_prefix('#').filter(|h| h.len() == 6 && h.is_ascii())?;
    let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

/// The text of a colour: `#rrggbb`.
pub fn color_text([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// The folder the dialogs open and save projects in (roadmap F27B.9, default paths,
/// E-27-445); none: where the system's dialog starts.
pub const PROJECTS_FOLDER: &str = "project.projects_folder";
/// The folder the dialogs open project, page and structure templates and title blocks in.
pub const TEMPLATES_FOLDER: &str = "project.templates_folder";
/// The folder the dialogs open parts, macros, symbols, rule sets and property libraries in.
pub const LIBRARIES_FOLDER: &str = "project.libraries_folder";
/// The category tree of the part browser (E-27-446): the categories it shows first, in
/// this order, one a line or separated by `;` (`openecraft_parts::CategoryOrder`).
pub const PART_CATEGORIES: &str = "project.part_categories";
/// Saving a project file over an older one keeps the older one as `<file>.bak` first
/// (auto backup); none: no backup.
pub const AUTO_BACKUP: &str = "project.auto_backup";

/// The default folders.
pub const FOLDERS: [&str; 3] = [PROJECTS_FOLDER, TEMPLATES_FOLDER, LIBRARIES_FOLDER];

/// The settings of paths, the category tree and the backup of the user (roadmap F27B.9),
/// in the order the settings dialog shows them.
pub const PATHS: [&str; 5] = [PROJECTS_FOLDER, TEMPLATES_FOLDER, LIBRARIES_FOLDER, PART_CATEGORIES, AUTO_BACKUP];

/// The default folder of `key` (one of [`FOLDERS`]) of the levels of this computer, if one
/// is set.
pub fn folder(key: &str) -> Option<String> {
    outer(key).map(|(v, _)| v.trim().to_string()).filter(|v| !v.is_empty())
}

/// The category tree of the part browser ([`PART_CATEGORIES`]), "" for none.
pub fn part_categories() -> String {
    outer(PART_CATEGORIES).map(|(v, _)| v).unwrap_or_default()
}

/// Whether saving a project file keeps the older file as a backup ([`AUTO_BACKUP`]).
pub fn auto_backup() -> bool {
    outer(AUTO_BACKUP).is_some_and(|(v, _)| v == "true")
}

/// How finely the B-rep of an imported STEP, IGES, Parasolid or SolidCraft model is
/// tessellated (roadmap F27B.9, import of 3D data, E-27-448); none: normal.
pub const IMPORT_TESSELLATION: &str = "project.import_tessellation";
/// The unit of length of an imported 3D model whose file names none (STEP without a length
/// unit, STL, OBJ); none: millimetres.
pub const IMPORT_UNIT: &str = "project.import_unit";
/// The bodies kept of an imported 3D model with several: all or the largest; none: all.
pub const IMPORT_BODIES: &str = "project.import_bodies";
/// The axis of an imported 3D model's file that points up, turned to Z; none: Z.
pub const IMPORT_UP_AXIS: &str = "project.import_up_axis";

/// The import settings of 3D data of the user (roadmap F27B.9), in the order the settings
/// dialog shows them.
pub const IMPORT: [&str; 4] = [IMPORT_TESSELLATION, IMPORT_UNIT, IMPORT_BODIES, IMPORT_UP_AXIS];

/// The import settings of 3D data of the levels of this computer ([`IMPORT`]).
pub fn import_options() -> openecraft_parts::import3d::ImportOptions {
    use openecraft_parts::import3d::{Bodies, ImportOptions, ModelUnit, Tessellation, UpAxis};
    let value = |key: &str| outer(key).map(|(v, _)| v).unwrap_or_default();
    ImportOptions {
        tessellation: Tessellation::parse(&value(IMPORT_TESSELLATION)),
        unit: ModelUnit::parse(&value(IMPORT_UNIT)),
        bodies: Bodies::parse(&value(IMPORT_BODIES)),
        up: UpAxis::parse(&value(IMPORT_UP_AXIS)),
    }
}

/// A whole number of a setting of the levels of this computer within its range.
fn outer_count(key: &str, default: usize, range: (i64, i64)) -> usize {
    count(&outer(key).map(|(v, _)| v).unwrap_or_default(), default, range)
}

/// A setting of the user alone: the company and workstation files neither give nor take a
/// value ([`IDENTITY`]: a shared file must not sign for everyone).
pub fn user_only(key: &str) -> bool {
    key == IDENTITY
}

/// Refuses a value of a setting of this computer for the project (`key` the full key; ""
/// removes nothing and passes) and one that names an unknown representation type. Every path
/// that writes project settings asks it before it writes anything.
pub fn check_project(key: &str, value: &str) -> Result<(), String> {
    if machine_only(key) && !value.trim().is_empty() {
        return Err(tr_fmt!("{} is a setting of this computer: set it in the settings dialog or with set_setting_level", key));
    }
    if key == crate::representation::ACTIVE_TYPES {
        crate::representation::check_active(value)?;
    }
    Ok(())
}

/// The whole numbers a setting takes, for those that have a range.
pub fn range(key: &str) -> Option<(i64, i64)> {
    match key {
        UNDO_STEPS => Some(UNDO_STEPS_RANGE),
        RECENT_PROJECTS => Some(RECENT_PROJECTS_RANGE),
        HANDLE_SIZE => Some(HANDLE_SIZE_RANGE),
        KEY_POINT_RADIUS => Some(KEY_POINT_RADIUS_RANGE),
        KEY_POINT_TIME => Some(KEY_POINT_TIME_RANGE),
        _ => None,
    }
}

/// Refuses a value outside the range of a setting and a colour not written `#rrggbb`
/// (`key` the full key, `value` checked by its type; "" passes).
pub fn check_range(key: &str, value: &str) -> Result<(), String> {
    if COLORS.contains(&key) && !value.trim().is_empty() && parse_color(value).is_none() {
        return Err(tr_fmt!("{} takes a colour written #rrggbb, not {}", key, value.trim()));
    }
    let (Some((least, most)), Ok(n)) = (range(key), value.trim().parse::<i64>()) else { return Ok(()) };
    if n < least || n > most {
        return Err(tr_fmt!("{} takes a whole number from {} to {}", key, least, most));
    }
    Ok(())
}

/// The override identity ([`IDENTITY`]) of the user, if one is set.
pub fn identity() -> Option<String> {
    outer(IDENTITY).map(|(v, _)| v.trim().to_string()).filter(|v| !v.is_empty())
}

/// The name written as creator and editor: the override identity when one is set, else
/// `fallback` (the account name or the project's creator).
pub fn identity_or(fallback: &str) -> String {
    identity().unwrap_or_else(|| fallback.trim().to_string())
}

/// Who signs a record (comments, markups, approvals, revisions, the creator of a new
/// project): a name the project server or the sign-in knows (`known`, in this order: the
/// user of the open shared project, the caller the server names, the signed-in user, the
/// typed sign-in name), else the override identity, else `fallback` (the account name or
/// the project's creator). Every front end asks it.
pub fn signer(known: &[&str], fallback: &str) -> String {
    match known.iter().map(|k| k.trim()).find(|k| !k.is_empty()) {
        Some(name) => name.to_string(),
        None => identity_or(fallback),
    }
}

/// The names a record signed without a known name may carry: the override identity and
/// the account name, those that are set.
pub fn default_names() -> Vec<String> {
    identity().into_iter().chain([account_name()]).map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).collect()
}

/// The name of the account of this computer (empty in the browser).
pub fn account_name() -> String {
    std::env::var("USERNAME").or_else(|_| std::env::var("USER")).unwrap_or_default()
}

/// Names the creator of a new project that names none by [`signer`] (`known` as there,
/// the account name as fallback); every path that makes a new project asks it.
pub fn sign_new(prj: &mut Project, known: &[&str]) {
    if prj.info.creator.trim().is_empty() {
        prj.info.creator = signer(known, &account_name());
    }
}

/// The undo steps kept for the project ([`UNDO_STEPS`]), at least one.
pub fn undo_steps(prj: &Project) -> usize {
    count(&resolve(prj, UNDO_STEPS).0, crate::history::MAX_STEPS, UNDO_STEPS_RANGE)
}

/// The undo steps of the levels of this computer ([`UNDO_STEPS`] without the project's
/// own value): what a project without one keeps.
pub fn outer_undo_steps() -> usize {
    let value = outer(UNDO_STEPS).map(|(v, _)| v).unwrap_or_default();
    count(&value, crate::history::MAX_STEPS, UNDO_STEPS_RANGE)
}

/// The entries of the list of recent projects ([`RECENT_PROJECTS`]). Asked without a
/// project: only the levels of this computer count.
pub fn recent_projects() -> usize {
    let value = outer(RECENT_PROJECTS).map(|(v, _)| v).unwrap_or_default();
    count(&value, RECENT_PROJECTS_DEFAULT, RECENT_PROJECTS_RANGE)
}

/// A whole number of a setting kept within its range (a value stored before the range was
/// checked, or by hand); no value: `default`.
fn count(value: &str, default: usize, (least, most): (i64, i64)) -> usize {
    match value.trim().parse::<i64>() {
        Ok(n) => usize::try_from(n.clamp(least, most)).unwrap_or(default),
        Err(_) => default,
    }
}

/// The value of each level, least specific first ("" = none).
pub fn at_levels(prj: &Project, key: &str) -> Vec<(SettingLevel, String)> {
    let levels = installed();
    SettingLevel::ALL
        .into_iter()
        .map(|l| {
            let v = match l {
                SettingLevel::Default => def(key).map(|d| d.default.clone()),
                SettingLevel::Project => project_value(prj, key),
                _ => levels.of(l).and_then(|v| v.get(key).cloned()).filter(|_| check_level(l, key, "x").is_ok()),
            };
            (l, v.unwrap_or_default())
        })
        .collect()
}

/// Sets a setting for the project ("" removes the project's value). Returns the full key.
pub fn set(prj: &mut Project, key: &str, value: &str) -> Result<&'static str, String> {
    let d = known(key)?;
    properties::set(prj, &Object::Project, &d.key, value)?;
    Ok(&d.key)
}

/// Removes the project's value: the setting resolves from the level above.
pub fn reset(prj: &mut Project, key: &str) -> Result<&'static str, String> {
    set(prj, key, "")
}

/// The project's own values of the settings (the project level), with those of the fields
/// of older versions.
pub fn project_values(prj: &Project) -> Values {
    defs().filter_map(|d| Some((d.key.clone(), project_value(prj, &d.key)?))).collect()
}

/// The project's own value of a setting (the project level), else that of the field of
/// older versions.
pub fn project_value(prj: &Project, key: &str) -> Option<String> {
    if machine_only(key) {
        return None;
    }
    properties::stored(prj, &Object::Project, key).map(|v| v.into_owned()).or_else(|| legacy(prj, key))
}

#[cfg(test)]
mod tests;
