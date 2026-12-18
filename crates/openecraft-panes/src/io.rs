//! Files of the editor. Dialogs, the browser file picker and downloads are
//! implemented in `openecraft_ui::io`.

pub use openecraft_ui::io::short_name;
use openecraft_core::archive::{self, Conversion};
use openecraft_core::model::Project;
use openecraft_core::engine::Origin;
use openecraft_core::store::history::Writer;
use openecraft_core::store::layout::{self, ProjectFolderStore};
use openecraft_core::store::ProjectStore as _;
use openecraft_core::store::split_folder::{self as folder, Tracked};
use openecraft_core::verify;
use openecraft_i18n::{tr, tr_fmt};
use std::path::Path;
use openecraft_ui::io::{FileKind, Guard, Handle, Write};
use openecraft_core::storage::Files;
use openecraft_ui::part_editor::ModelKind;

/// What a file is opened for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    Project,
    /// A project to open in a window of its own beside the open ones.
    ProjectInWindow,
    /// A project dropped onto the window of a project (its number): it replaces that
    /// project, whichever is in front when it has been read.
    Dropped(u32),
    /// Import into the parts database.
    Parts,
    /// 2D / 3D model of a part.
    Model(ModelKind),
    /// Macro library (JSON) to merge.
    Macros,
    /// A project file that starts a new project (project template).
    ProjectTemplate,
    /// PLC symbol table (CSV).
    PlcTable,
    /// Symbol library (JSON) to merge into the project.
    Symbols,
    /// Title blocks (JSON) to add to the project.
    Forms,
    /// The project file of another program, opened by an importer.
    ImportProject,
    /// A file of another system, such as a device list, to import into the open project.
    ImportInto,
    /// A drawing (DXF, DWG) to import as a page.
    Drawing,
    /// The netlist of a board designed in KiCad, to add the board as a device.
    KicadBoard,
    /// A drawing (DXF, DWG) of another trade as a reference drawing.
    RefDrawing(RefTarget),
    /// A floor plan on paper (PDF, picture) to put under a level (its id).
    FloorPlan(u64),
    /// A table (CSV) changed in a spreadsheet.
    Table(openecraft_core::tables::TableKind),
    /// Translation dictionary (CSV) of the project texts.
    Dictionary,
    /// Another project that gets report pages of this one.
    OutputTarget,
    /// PLC hardware configuration (AutomationML).
    Aml,
    /// A year of weather (EPW) for the daylight of the rooms.
    Weather,
    /// Device descriptions of PLC hardware (GSDML, ESI).
    DeviceDescription,
    /// Structure template (JSON) to apply to the project.
    StructureTemplate,
    /// A file to embed as a document page.
    Document,
    /// A bitmap to place on a page.
    Image,
    /// A bitmap for the selected image element of a title block or report form.
    FormImage,
    /// The fallback image of the part picture selected in the symbol editor.
    SymbolPicture,
    /// A picture or SVG drawing to make a new user symbol of in the symbol editor.
    SymbolImage,
    /// The logo of the project.
    Logo,
    /// Page templates (JSON) to add to the project.
    PageTemplates,
    /// A project to compare with.
    Compare,
    /// Change requests (CSV, JSON) of another system.
    ChangeRequests,
    /// A PDF export of the project with comments of a reviewer.
    PdfComments,
    /// Pre-planning segments and devices (CSV, Excel).
    Preplanning,
    /// Check scheme (JSON): checks switched off and message levels.
    CheckScheme,
    /// Settings scheme (JSON) of a project.
    SettingsScheme,
    /// Plot style table (.ctb, .stb) of AutoCAD.
    PlotStyles,
    /// Customer rule sets (JSON) to add to the project.
    RuleSets,
    /// Property library (JSON) to merge into the project.
    PropertyLibrary,
    /// Edited subproject to insert into the project.
    Subproject,
    /// A file of an ERP, PDM, PLM, ECAD, MCAD, procurement system or wiring machine.
    Integration,
    /// Ribbon customisation (JSON) exported before.
    Ribbon,
    /// Favorites of the Insert center (JSON) exported before.
    Favorites,
    /// Saved workspaces (JSON) exported before, here or on another computer.
    Workspaces,
}

/// What a drawing file is read for as a reference drawing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefTarget {
    /// A new reference drawing under a page or a level.
    New(openecraft_core::ref_drawing::Owner),
    /// A new revision of the reference drawing with this id.
    Revision(u64),
}

impl FileKind for Purpose {
    fn writable(self) -> bool {
        self == Purpose::Project
    }

    fn start_folder(self) -> Option<String> {
        openecraft_core::settings::folder(self.default_folder()?)
    }

    fn filter(self) -> (&'static str, &'static [&'static str]) {
        match self {
            Purpose::Project | Purpose::ProjectInWindow | Purpose::Dropped(_) => (tr("OpenECraft project or archive"), &[PROJECT_EXT, "oecz", INDEX_EXT, layout::EXT, "json"]),
            Purpose::ProjectTemplate => (tr("OpenECraft project template"), &[PROJECT_EXT, "oecz", INDEX_EXT, layout::EXT, "json"]),
            Purpose::Compare | Purpose::Subproject => (tr("OpenECraft project"), &[PROJECT_EXT, INDEX_EXT, layout::EXT, "json"]),
            Purpose::OutputTarget => (tr("OpenECraft project"), &[PROJECT_EXT, "json"]),
            Purpose::ChangeRequests => (tr("Change requests (CSV, JSON)"), &["csv", "json", "txt"]),
            Purpose::PdfComments => (tr("PDF with comments"), &["pdf"]),
            Purpose::Preplanning => (tr("Pre-planning (CSV, Excel)"), &["csv", "xlsx", "txt"]),
            Purpose::CheckScheme => (tr("Check scheme (JSON)"), &["json"]),
            Purpose::SettingsScheme => (tr("Settings scheme (JSON)"), &["json"]),
            Purpose::PlotStyles => (tr("Plot style table (CTB, STB)"), &["ctb", "stb"]),
            Purpose::Parts => (tr("Parts (CSV, JSON, BMEcat, EPLAN XML, EDZ, ZIP)"), &["csv", "json", "xml", "txt", "edz", "zip"]),
            Purpose::Model(kind) => kind.filter(),
            Purpose::Macros => (tr("Window macros (JSON, EMA, EDZ)"), &["json", "ema", "edz"]),
            Purpose::PlcTable => ("PLC symbol table (CSV)", &["csv", "txt"]),
            Purpose::Symbols => (tr("Symbol library (JSON, EMA, EDZ, KiCad)"), &["json", "ema", "edz", "kicad_sym"]),
            Purpose::Forms => (tr("OpenECraft title blocks and report schemes (JSON)"), &["json"]),
            Purpose::StructureTemplate => (tr("OpenECraft structure template (JSON)"), &["json"]),
            Purpose::PageTemplates => (tr("OpenECraft page templates (JSON)"), &["json"]),
            Purpose::RuleSets => (tr("OpenECraft rule sets (JSON)"), &["json"]),
            Purpose::PropertyLibrary => (tr("OpenECraft property library (JSON)"), &["json"]),
            Purpose::Image | Purpose::FormImage | Purpose::Logo | Purpose::SymbolPicture => (tr("Images (PNG, JPEG)"), &["png", "jpg", "jpeg"]),
            Purpose::SymbolImage => (tr("Images (PNG, JPEG, SVG)"), &["png", "jpg", "jpeg", "svg"]),
            Purpose::Document => (tr("Documents"), &["pdf", "docx", "doc", "xlsx", "xls", "pptx", "odt", "ods", "png", "jpg", "jpeg", "txt", "*"]),
            Purpose::Table(_) => (tr("CSV or Excel"), &["csv", "txt", "xlsx"]),
            Purpose::Dictionary => ("CSV", &["csv", "txt"]),
            // The importers of plugins read further files.
            Purpose::ImportProject => (tr("Project of another program"), &["epr", "epj", "*"]),
            Purpose::ImportInto => (tr("File of another system (device list)"), &["csv", "*"]),
            Purpose::Drawing | Purpose::RefDrawing(_) => (tr("Drawing (DXF, DWG)"), &["dxf", "dwg"]),
            Purpose::KicadBoard => (tr("KiCad netlist"), &["net"]),
            Purpose::FloorPlan(_) => (tr("Floor plan (PDF, PNG, JPEG, TIFF)"), &["pdf", "png", "jpg", "jpeg", "tif", "tiff", "gif", "webp", "bmp"]),
            Purpose::Aml => ("AutomationML", &["aml", "xml"]),
            Purpose::Weather => (tr("Weather file (EPW)"), &["epw"]),
            Purpose::Integration => (tr("Files of other systems (CSV, JSON, KiCad, FreeCAD)"), &["csv", "json", "txt", "net", "FCStd", "fcstd"]),
            Purpose::DeviceDescription => (tr("Device description (GSDML, ESI)"), &["xml"]),
            Purpose::Ribbon => (tr("Ribbon (JSON)"), &["json"]),
            Purpose::Favorites => (tr("Favorites (JSON)"), &["json"]),
            Purpose::Workspaces => (tr("Workspaces (JSON)"), &["json"]),
        }
    }
}

impl Purpose {
    /// The default folder of the user its dialog starts in (roadmap F27B.9): projects,
    /// templates or libraries; none for the other files.
    pub fn default_folder(self) -> Option<&'static str> {
        use openecraft_core::settings::{LIBRARIES_FOLDER, PROJECTS_FOLDER, TEMPLATES_FOLDER};
        match self {
            Purpose::Project | Purpose::ProjectInWindow | Purpose::Compare | Purpose::Subproject | Purpose::OutputTarget => Some(PROJECTS_FOLDER),
            Purpose::ProjectTemplate | Purpose::StructureTemplate | Purpose::PageTemplates | Purpose::Forms => Some(TEMPLATES_FOLDER),
            Purpose::Parts | Purpose::Macros | Purpose::Symbols | Purpose::RuleSets | Purpose::PropertyLibrary => Some(LIBRARIES_FOLDER),
            _ => None,
        }
    }
}

/// The default folder of projects of the user (roadmap F27B.9): where Save as starts.
pub fn projects_folder() -> Option<String> {
    openecraft_core::settings::folder(openecraft_core::settings::PROJECTS_FOLDER)
}

/// Keeps the project file at `path` as `<path>.bak` before it is saved over, when the
/// user asked for a backup (`backup`, roadmap F27B.9: auto backup). Returns the backup
/// written; none without a file there (a new file, the browser).
pub fn keep_backup(path: &str, backup: bool) -> Result<Option<std::path::PathBuf>, String> {
    if !backup || !Path::new(path).is_file() {
        return Ok(None);
    }
    let to = std::path::PathBuf::from(format!("{path}.bak"));
    std::fs::copy(path, &to).map_err(|e| tr_fmt!("Cannot keep the backup {}: {}", to.display(), e))?;
    Ok(Some(to))
}

pub type FileIo = openecraft_ui::io::FileIo<Purpose>;
pub type Loaded = openecraft_ui::io::Loaded<Purpose>;

pub const PROJECT_EXT: &str = "oec";
pub use openecraft_core::storage::INDEX_EXT;

/// Gives the hidden IDs of library items (`openecraft_core::uuid`) the clock and the random
/// numbers of the platform: std has neither in the browser.
pub fn install_ids() {
    openecraft_core::uuid::set_source(openecraft_ui::io::unix_millis, openecraft_ui::io::random);
}

/// Puts the record of this computer's working copies in place
/// ([`openecraft_core::working_copy`]), made with a new computer ID the first time: on
/// the desktop the file in the local data folder the command line shares, in the browser
/// its storage. Where it cannot be kept (no folder, a browser that keeps no storage), a
/// record of this run alone, which registers no client number.
pub fn install_computer() {
    use openecraft_core::working_copy::{self, Computer, Store, FILE};
    use openecraft_ui::io::{read_setting, write_setting};
    if openecraft_ui::io::has_file_system() {
        if let Err(e) = working_copy::install_file(openecraft_client::places::machine_data_dir("OpenECraft").map(|d| d.join(FILE))) {
            log::error!("{e}");
        }
        return;
    }
    let stored = Computer::parse(read_setting(FILE).as_deref());
    let kept = stored.is_some();
    let computer = stored.unwrap_or_else(|| Computer::new(openecraft_ui::io::random));
    let store = (kept || write_setting(FILE, &computer.to_json()).is_ok())
        .then(|| Store { read: Box::new(|| read_setting(FILE)), write: Box::new(|c| write_setting(FILE, &c.merged(read_setting(FILE).as_deref()))) });
    working_copy::install(computer, store);
}

/// Puts the settings levels of this computer in place (`openecraft_core::settings`): the
/// files of the user, the workstation and the company the command line reads too. The
/// browser has none: there a setting comes from the project or the program default.
pub fn install_settings() {
    let notes = openecraft_client::places::install_settings();
    for note in &notes {
        log::warn!("{note}");
    }
    *SETTINGS_NOTES.lock().unwrap_or_else(|e| e.into_inner()) = notes;
}

static SETTINGS_NOTES: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// The notes of reading the settings files at start ([`install_settings`]), once: the
/// editor shows them as a message.
pub fn take_settings_notes() -> Vec<String> {
    std::mem::take(&mut *SETTINGS_NOTES.lock().unwrap_or_else(|e| e.into_inner()))
}

/// Keeps a setting as the user's default for every project: the user's settings file.
pub fn set_user_setting(key: &str, value: &str) -> Result<(), String> {
    openecraft_client::places::set_setting_level(openecraft_core::settings::SettingLevel::User, key, value).map(|_| ())
}

/// `path` with the extension `ext` unless it ends in a project extension
/// ([`openecraft_core::projects::with_ext`]): the save dialogs of Linux leave out the one
/// of the filter when the user types a name without it.
pub fn with_ext(path: &str, ext: &str) -> String {
    openecraft_core::projects::with_ext(path, ext)
}

/// The path names the index file of a split project.
pub fn is_split(path: &str) -> bool {
    folder::is_index(Path::new(path))
}

/// The project of a file the user opened: a project file or an archive (`true`)
/// from its content, a split project from the folder of its index file. Only read (a
/// comparison, a template, a subproject): a project folder is peeked at, its files are not
/// remembered for a save and its open cache is not written.
pub fn read_project(name: &str, bytes: &[u8]) -> Result<(Project, Conversion, bool), String> {
    open_as(name, bytes, false).map(|o| (o.project, o.conversion, o.archive))
}

/// A project opened to edit ([`open_project`]).
pub struct Opened {
    pub project: Project,
    pub conversion: Conversion,
    /// Read from an archive: saving writes a project file.
    pub archive: bool,
    /// The files of a split project as they were read, for saving it.
    pub tracked: Option<Tracked>,
    /// Files of a project folder changed since this app last wrote it (a merge, a pull).
    pub changed: Vec<String>,
}

/// Like [`read_project`], for the project to edit: with the files of a split
/// project as they were read, for saving it.
pub fn open_project(name: &str, bytes: &[u8]) -> Result<Opened, String> {
    open_as(name, bytes, true)
}

/// The project `name` is a project folder the editor reads beside its window
/// ([`open_project`] on a job): its files, or its open cache, can take long on a slow disk
/// or share. In the browser, which has no folders, it is refused at once.
pub fn reads_beside(name: &str) -> bool {
    layout::is_manifest(Path::new(name)) && openecraft_ui::io::has_file_system()
}

/// [`open_project`] (`edit`: a project folder is loaded for its saves) or [`read_project`].
fn open_as(name: &str, bytes: &[u8], edit: bool) -> Result<Opened, String> {
    if layout::is_manifest(Path::new(name)) {
        if !openecraft_ui::io::has_file_system() {
            return Err(tr("A project folder is a folder of files: the browser cannot open it. Convert it to a project file (.oec) first.").into());
        }
        let store = ProjectFolderStore::open(Path::new(name))?;
        let loaded = if edit { store.load()? } else { store.peek()? };
        return Ok(Opened { project: loaded.project, conversion: loaded.conversion, archive: false, tracked: None, changed: loaded.changed });
    }
    if !is_split(name) {
        let (project, conversion) = archive::read_project(bytes)?;
        return Ok(Opened { project, conversion, archive: archive::is_archive(bytes), tracked: None, changed: Vec::new() });
    }
    if !openecraft_ui::io::has_file_system() {
        return Err(tr("A split project is a folder of files: the browser cannot open it. Convert it to a project file (.oec) or an archive (.oecz) first.").into());
    }
    let (project, conversion, tracked) = folder::open_tracked(Path::new(name))?;
    Ok(Opened { project, conversion, archive: false, tracked: Some(tracked), changed: Vec::new() })
}

/// The note for a project folder whose files changed since this app last wrote them (a
/// merge, a pull): the data check of `check_project_data` ([`verify`] without the other
/// checks) runs on them, as the command line's `open_project` (`data_check` of
/// `openecraft_api::builtin::management`); none when it finds no error.
pub fn changed_note(prj: &Project, changed: &[String]) -> Option<String> {
    if changed.is_empty() {
        return None;
    }
    let found = verify::verify_data(prj).count(openecraft_core::issue::Severity::Error);
    (found > 0).then(|| tr_fmt!("{} files of the project changed since it was last saved here (a merge?) and the project data check found {} errors: verify the project to see and repair them", changed.len(), found))
}

/// The project of a folder picked in the browser: the split project of the index
/// `index` the user chose as a file (see [`folder::pick`]).
pub fn open_folder(index: &str, files: Vec<(String, Vec<u8>)>) -> Result<(Project, Conversion), String> {
    folder::open_picked(short_name(index), files)
}

/// [`open_folder`] with the place to save it back to (`handle`: the picked folder).
pub fn open_folder_target(index: &str, files: Vec<(String, Vec<u8>)>, handle: Handle) -> Result<(Project, Conversion, WebTarget), String> {
    let (found, files) = folder::read_picked(short_name(index), files)?;
    let (prj, conv) = openecraft_core::storage::join(&files)?;
    // Paths begin with the picked folder; writes go below it.
    let inside = found.split_once('/').map_or("", |(_, rest)| rest);
    let (dir, name) = inside.rsplit_once('/').map_or((String::new(), inside.to_string()), |(dir, name)| (format!("{dir}/"), name.to_string()));
    Ok((prj, conv, WebTarget::Folder { handle, dir, index: name, files }))
}

/// Where Save writes a project the browser opened with a [`Handle`].
pub enum WebTarget {
    /// A project file or (`archive`) an archive, of the file format `format` as it was read.
    File { handle: Handle, archive: bool, format: u32 },
    /// The folder of a split project: the folder of the index below the picked one
    /// (`dir`: empty or ending in `/`), the name of the index and the files of the
    /// project as they were read or last saved.
    Folder { handle: Handle, dir: String, index: String, files: Files },
}

impl WebTarget {
    pub fn handle(&self) -> Handle {
        match self {
            WebTarget::File { handle, .. } | WebTarget::Folder { handle, .. } => *handle,
        }
    }

    /// The file format of the file or folder as it was read or last saved (a file: as it was read).
    pub fn format(&self) -> Option<u32> {
        match self {
            WebTarget::File { format, .. } => Some(*format),
            WebTarget::Folder { index, files, .. } => files.get(index).and_then(|f| openecraft_core::storage::index_format(f)),
        }
    }

    /// What saving `prj` writes (`archive`: the archive of the project) and, for a
    /// folder, its files after that.
    pub fn write(&self, prj: &Project, archive: impl FnOnce() -> Result<Vec<u8>, String>) -> Result<(Write, Option<Files>), String> {
        match self {
            WebTarget::File { archive: true, .. } => Ok((Write::File(archive()?), None)),
            WebTarget::File { .. } => Ok((Write::File(prj.checked_json()?.into_bytes()), None)),
            WebTarget::Folder { dir, index, files, .. } => {
                // A large record keeps the file of its own it has (`storage::split_in`).
                let mut new = openecraft_core::storage::split_in(prj, &|name| files.contains_key(name))?;
                // A group file whose last record went stays, empty.
                let emptied = openecraft_core::storage::emptied_groups(files.keys(), &new);
                new.extend(emptied);
                let (write, after) = folder_write(dir, index, files, new);
                Ok((write, Some(after)))
            }
        }
    }
}

/// The files to write and remove when a split project in `dir` (index `index`)
/// that holds `old` is saved as `new`, and the files of the folder after that.
///
/// The browser writes file by file, without the journal of the desktop program:
/// the index comes after the pages and records it lists, files of deleted pages
/// are removed after it. Embedded files are not removed: a page that another
/// program added may use them (the desktop program removes those left over). The
/// write is refused while the journal of a stopped save is there, and when another
/// program changed a file that it writes or removes since the project was read
/// (the guards); files others changed and the project did not are left as they are.
/// So are the files of an older layout the project did not change: written again only in
/// the form of this version, they would refuse the save for any change another program made
/// (not those of an older format, nor the pages and the index of a layout before the
/// graphics files, nor the cables and harnesses of a layout before the group files, nor the
/// parts of a layout before the part files by number: those are written whole, `folder::reformed`).
fn folder_write(dir: &str, index: &str, old: &Files, mut new: Files) -> (Write, Files) {
    use openecraft_core::storage::{graphics, EMBEDDED, INDEX};
    let path = |name: &str| if name == INDEX { format!("{dir}{index}") } else { format!("{dir}{name}") };
    // The graphics file of a page that stays stays too.
    let stay = graphics::stay(old.keys(), &new);
    new.extend(stay);
    let (writes, removes) = folder::changes(old, &new);
    let reformed = folder::reformed(old);
    let (unchanged, mut writes): (Vec<String>, Vec<String>) = writes.into_iter().partition(|name| old.contains_key(name) && reformed.get(name) == new.get(name));
    writes.sort_by_key(|name| name == INDEX);
    let removes: Vec<String> = removes.into_iter().filter(|name| !name.starts_with(EMBEDDED)).collect();
    let mut guards = vec![Guard { path: format!("{dir}{}", folder::JOURNAL), was: None }];
    // An embedded file is named by its content: any file of its name is the same.
    guards.extend(writes.iter().chain(&removes).filter(|name| !name.starts_with(EMBEDDED)).map(|name| Guard { path: path(name), was: old.get(name).cloned() }));
    // The index names the format: nothing is written beside one another program rewrote
    // (a newer version's, D-R5), as on the desktop.
    if !writes.iter().any(|name| name == INDEX) {
        guards.push(Guard { path: path(INDEX), was: old.get(INDEX).cloned() });
    }
    let write = Write::Folder { writes: writes.iter().map(|name| (path(name), new[name].clone())).collect(), removes: removes.iter().map(|name| path(name)).collect(), guards };
    let mut after = new;
    for name in unchanged {
        after.insert(name.clone(), old[&name].clone());
    }
    for (name, content) in old {
        if name.starts_with(EMBEDDED) && !after.contains_key(name) {
            after.insert(name.clone(), content.clone());
        }
    }
    (write, after)
}

/// The message of a write back to a folder that another program changed.
pub fn folder_changed(dir: &str, changed: &[String]) -> String {
    if changed.iter().any(|path| path.strip_prefix(dir) == Some(folder::JOURNAL)) {
        return folder::save_stopped();
    }
    let names: Vec<&str> = changed.iter().map(|path| path.strip_prefix(dir).unwrap_or(path)).collect();
    folder::changed_by_both(&names)
}

/// The files of a picked folder to read for the split project of `index`; all index
/// files when there is none to pick, so that opening says why.
pub fn folder_files(index: &str, paths: &[String]) -> Vec<usize> {
    match folder::pick(short_name(index), paths) {
        Ok(picked) => picked.into_iter().map(|(at, _)| at).collect(),
        Err(_) => (0..paths.len()).filter(|&at| is_split(&paths[at])).collect(),
    }
}

/// Writes the project to `path`: a project file, or for an index file the changes
/// to the folder of a split project (`tracked`: its files as the project was read,
/// see [`folder::save_tracked`]). Returns the number of files of the folder another
/// program changed meanwhile: they were kept and are not in `prj`. A project folder saved
/// over gives its library revisions to `writer` (`store::history`), as a `save`.
pub fn write_project(io: &FileIo, path: &str, prj: &Project, tracked: &mut Option<Tracked>, writer: Option<&mut Writer>) -> Result<usize, String> {
    if layout::is_manifest(Path::new(path)) {
        let file = Path::new(path);
        let mut writer = writer;
        // Save and Save as are the user's: named `editor` whatever the last step was (the lines
        // of the steps are written by their commits, with their own front end).
        if let Some(w) = writer.as_deref_mut() {
            w.set_origin(Origin::Editor);
            w.command = "save".into();
        }
        // A manifest that is not there yet makes a project folder.
        let saved = ProjectFolderStore::save_to(file, prj, writer)?;
        Ok(saved.foreign)
    } else if is_split(path) {
        folder::save_tracked(Path::new(path), prj, tracked).map(|saved| saved.foreign)
    } else {
        // A file another program rewrote in a newer format is kept (D-R5).
        if let Ok(bytes) = std::fs::read(path) {
            openecraft_core::archive::refuse_newer_file(&bytes)?;
        }
        keep_backup(path, openecraft_core::settings::auto_backup())?;
        io.save_to(path, &prj.checked_json()?).map(|_| 0)
    }
}

#[cfg(test)]
mod tests;
