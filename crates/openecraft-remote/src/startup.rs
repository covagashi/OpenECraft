//! What the editor opens when it starts (Settings › On startup) and where the open
//! project comes from: a local file, a project open on the project server or the local
//! copy of a server project. The status bar and Save show it ([`Origin`]).

use crate::remote::Link;
use openecraft_core::model::Project;
use openecraft_core::settings::{self, SettingLevel};
use openecraft_i18n::{tr, tr_const, tr_fmt};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// A project on a project server.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerProject {
    pub url: String,
    pub name: String,
}

/// A project to open at the start.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Target {
    File(String),
    Server(ServerProject),
}

/// Settings › On startup.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Startup {
    /// File › Start: recent files, the demo and the examples and the projects of the
    /// project server; no project is open (unsaved work of the last session stays).
    #[default]
    ProjectManager,
    /// The project of the last session, from where it came.
    ReopenLast,
    /// The project list of the project server, no project of the last session.
    ProjectServer,
    /// Always the same project.
    Project(Target),
}

/// The modes offered, with title and description.
pub const MODES: [(Mode, &str, &str); 4] = [
    (Mode::ProjectManager, tr_const!("Show the start page"), tr_const!("File › Start on every start: recent projects, the demo and example projects and the projects of the project server")),
    (Mode::ReopenLast, tr_const!("Reopen last project"), tr_const!("A local file opens locally, a server project is opened on the project server again")),
    (Mode::ProjectServer, tr_const!("Open project server"), tr_const!("Connects to the project server and shows its projects, without the project of the last session")),
    (Mode::Project, tr_const!("Open a specific project"), tr_const!("A local file or a project on the project server")),
];

/// The kind of [`Startup`], for choosing it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    ProjectManager,
    ReopenLast,
    ProjectServer,
    Project,
}

impl Startup {
    pub fn mode(&self) -> Mode {
        match self {
            Startup::ProjectManager => Mode::ProjectManager,
            Startup::ReopenLast => Mode::ReopenLast,
            Startup::ProjectServer => Mode::ProjectServer,
            Startup::Project(_) => Mode::Project,
        }
    }

    /// Switches to `mode`; a specific project starts as `target`.
    pub fn set_mode(&mut self, mode: Mode, target: Target) {
        if mode == self.mode() {
            return;
        }
        *self = match mode {
            Mode::ProjectManager => Startup::ProjectManager,
            Mode::ReopenLast => Startup::ReopenLast,
            Mode::ProjectServer => Startup::ProjectServer,
            Mode::Project => Startup::Project(target),
        };
    }
}

/// What the start does with the project restored from the last session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Keep it (a local file, a new project).
    Keep,
    /// Show File › Start without a project (unsaved work of the last session stays).
    ShowStart,
    /// Show the project list of the project server.
    ShowServer,
    Open(Target),
}

/// What to do at the start. `file` is the local file of the restored project, `server`
/// the server project it is a copy of.
pub fn plan(startup: &Startup, file: Option<&str>, server: Option<&ServerProject>) -> Action {
    match startup {
        Startup::ProjectManager => Action::ShowStart,
        Startup::ProjectServer => Action::ShowServer,
        Startup::ReopenLast => match server {
            Some(s) => Action::Open(Target::Server(s.clone())),
            // The restored state is the file, with the changes not saved yet.
            None => Action::Keep,
        },
        Startup::Project(Target::File(path)) if server.is_none() && file == Some(path.as_str()) => Action::Keep,
        Startup::Project(target) => Action::Open(target.clone()),
    }
}

/// The values of the levels of this computer for [`settings::REOPEN_PROJECT`]. The project
/// level does not count: it is asked before a project is open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reopen {
    /// The user's own value.
    pub user: Option<bool>,
    /// The value of the workstation, else of the company, and its level.
    pub machine: Option<(bool, SettingLevel)>,
}

impl Reopen {
    /// The values of the levels in place.
    pub fn installed() -> Reopen {
        let levels = settings::installed();
        let value = |level: SettingLevel| Some(levels.of(level)?.get(settings::REOPEN_PROJECT)? == "true");
        Reopen {
            user: value(SettingLevel::User),
            machine: [SettingLevel::Workstation, SettingLevel::Company].into_iter().find_map(|l| Some((value(l)?, l))),
        }
    }

    /// The value that decides and its level; `None`: the stored choice of Settings › On
    /// startup decides. The user's value wins; a choice the user made in Settings wins over
    /// the workstation and the company, whose value counts only while the user never chose.
    /// `chosen` is the flag Settings › On startup sets (`ShellState::startup_chosen`); stores
    /// of earlier versions have none, there any choice but the default counts as made.
    pub fn deciding(&self, stored: &Startup, chosen: bool) -> Option<(bool, SettingLevel)> {
        let never_chose = !chosen && *stored == Startup::default();
        self.user.map(|on| (on, SettingLevel::User)).or(self.machine.filter(|_| never_chose))
    }

    /// The value of the user level to write when Settings › On startup changes the stored
    /// choice from `before` (with the flag `chosen` before) to `after`, a choice made now:
    /// `None` when whether the last project is reopened does not change or nothing needs
    /// writing, `""` (remove the user's value) when the choice alone gives the result, else
    /// `"true"` / `"false"`.
    pub fn user_value(&self, before: &Startup, chosen: bool, after: &Startup) -> Option<&'static str> {
        let reopens = |stored: &Startup, chosen: bool, r: &Reopen| effective(stored, chosen, r) == Startup::ReopenLast;
        let wanted = after.mode() == Mode::ReopenLast;
        if reopens(before, chosen, self) == wanted && reopens(after, true, self) == wanted {
            return None;
        }
        let without = Reopen { user: None, ..*self };
        if reopens(after, true, &without) == wanted {
            return self.user.is_some().then_some("");
        }
        Some(if wanted { "true" } else { "false" })
    }
}

/// The page of a project reopened at the start is shown again ([`settings::REOPEN_PAGE`]
/// of the levels of this computer).
pub fn reopen_page_setting() -> bool {
    settings::outer(settings::REOPEN_PAGE).is_some_and(|(v, _)| v == "true")
}

/// The dialogs open when the editor ended open again in the project reopened at the start
/// ([`settings::REOPEN_DIALOGS`] of the levels of this computer).
pub fn reopen_dialogs_setting() -> bool {
    settings::outer(settings::REOPEN_DIALOGS).is_some_and(|(v, _)| v == "true")
}

/// What the start does ([`Reopen::deciding`]): on, the last project is reopened; off, a
/// stored *Reopen last project* shows the start page instead and the other choices stay.
pub fn effective(stored: &Startup, chosen: bool, reopen: &Reopen) -> Startup {
    match reopen.deciding(stored, chosen).map(|(on, _)| on) {
        Some(true) => Startup::ReopenLast,
        Some(false) if *stored == Startup::ReopenLast => Startup::ProjectManager,
        _ => stored.clone(),
    }
}

/// The position of the page with the id `last` (shown when the editor ended); `None` for
/// none (0) or a page that is gone.
pub fn last_page(prj: &Project, last: u64) -> Option<usize> {
    if last == 0 {
        return None;
    }
    prj.pages.iter().position(|p| p.id == last)
}

/// What the file system tells of a path for [`gone`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found {
    /// Not there.
    No,
    /// There.
    Yes,
    /// There, but it cannot tell of what is below it: an empty folder (an unmounted mount
    /// point stays one) or a mount point.
    Unsure,
}

/// The file of the restored project when it is gone: the start does not show the copy of
/// a file that was moved or deleted. `look` asks the file system. Only a file that is not
/// there in a folder that is there and holds something counts (for the manifest of a
/// project folder or the index of a split project, also the project's folder that is not
/// there in such a folder). A drive or share that is not there, an empty folder (a mount
/// point that is not mounted), a mount point and any error leave the project as it is. A
/// relative path (of a program before paths were kept absolute) depends on the folder the
/// editor started in and is not judged.
pub fn gone(file: Option<&str>, look: impl Fn(&Path) -> std::io::Result<Found>) -> Option<&str> {
    file.filter(|f| {
        let path = Path::new(f);
        if !path.is_absolute() {
            return false;
        }
        let in_folder = openecraft_core::store::layout::is_manifest(path) || openecraft_core::store::is_split_index(path);
        // The missing path and the folders above it up to the first one that is there.
        let mut missing = 0;
        for p in path.ancestors() {
            match look(p) {
                Ok(Found::Yes) => break,
                Ok(Found::No) if p.parent().is_some() => missing += 1,
                // A root that is not there (a drive, a share), an empty folder or a mount
                // point, or an error: not told.
                _ => return false,
            }
        }
        missing == 1 || (in_folder && missing == 2)
    })
}

/// The page of the last session waiting for the project reopened at the start to open
/// (a server project, a format upgrade): it belongs to that project alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingPage {
    /// The restored file (`""` for a project without one) or the server project.
    pub of: Target,
    pub page: u64,
}

impl PendingPage {
    /// The page for the project `opened`, taken; when another project opens it is dropped.
    /// A server project is known by its server and its name.
    pub fn take_for(pending: &mut Option<PendingPage>, opened: &Target) -> Option<u64> {
        let same = |of: &Target| match (of, opened) {
            (Target::File(a), Target::File(b)) => a == b,
            (Target::Server(a), Target::Server(b)) => a.url == b.url && a.name == b.name,
            _ => false,
        };
        pending.take().filter(|p| same(&p.of)).map(|p| p.page)
    }
}

/// Where the open project comes from and where Save puts it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin<'a> {
    /// Not saved yet (new project, demo, example).
    New,
    File(&'a str),
    /// Open on the project server; `link` is the state of its connection.
    Server { url: &'a str, name: &'a str, link: Link },
    /// A local copy of a server project: restored from the last session or closed on the server.
    Recovery(&'a ServerProject),
}

impl Origin<'_> {
    /// Text of the status bar: where the project is (not only a colour).
    pub fn label(&self) -> String {
        match self {
            Origin::New => tr("New project, not saved yet").to_string(),
            Origin::File(path) => tr_fmt!("Local file: {}", openecraft_ui::io::short_name(path)),
            Origin::Server { url, name, link: Link::Online } => tr_fmt!("Project server: {} / Project: {}", url, name),
            Origin::Server { url, name, link: Link::Offline } => tr_fmt!("Project server: {} / Project: {} – connection lost", url, name),
            Origin::Server { url, name, link: Link::Ended } => tr_fmt!("Project server: {} / Project: {} – reconnecting", url, name),
            Origin::Server { url, name, link: Link::SignedOut } => tr_fmt!("Project server: {} / Project: {} – sign-in required", url, name),
            Origin::Server { url, name, link: Link::Refused } => tr_fmt!("Project server: {} / Project: {} – not available", url, name),
            Origin::Recovery(p) => tr_fmt!("Local recovery copy of server project: {}", p.name),
        }
    }

    /// Tooltip of Save: where the project goes.
    pub fn save_tip(&self) -> String {
        match self {
            Origin::New => tr("Save locally").to_string(),
            Origin::File(path) => tr_fmt!("Save locally to {}", openecraft_ui::io::short_name(path)),
            Origin::Server { name, link: Link::Online, .. } => tr_fmt!("Save to project server: {}", name),
            Origin::Server { name, link: Link::Offline, .. } => tr_fmt!("Save to project server: {} – the connection is lost, saving tries again", name),
            Origin::Server { name, link: Link::Ended, .. } => tr_fmt!("Save to project server: {} – the project is being opened again first", name),
            Origin::Server { name, link: Link::SignedOut, .. } => tr_fmt!("Save to project server: {} – sign in again first", name),
            Origin::Server { name, link: Link::Refused, .. } => tr_fmt!("Save to project server: {} – not available, keep working on a local copy", name),
            Origin::Recovery(p) => tr_fmt!("Save locally; {} on the project server stays unchanged", p.name),
        }
    }

    /// A project of the project server, open or as a local copy.
    pub fn is_server(&self) -> bool {
        matches!(self, Origin::Server { .. } | Origin::Recovery(_))
    }
}

/// A server project being opened at the start, until it is open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reconnect {
    pub project: ServerProject,
    pub state: ReconnectState,
    /// The dialog asks for the user name the session opens with: there was none when it
    /// opened (a browser opening a link for the first time). It keeps asking while the
    /// dialog is open, so that the field stays while the name is typed.
    pub ask_name: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReconnectState {
    Connecting,
    /// The server did not open it: the dialog offers retry, another project, the local copy.
    Failed(String),
    /// Waits for the sign-in in the project server pane.
    SignIn,
}

#[cfg(test)]
mod tests;
