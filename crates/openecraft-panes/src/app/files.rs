//! Files of the editor: saving, exports through the registry, imports of the files the
//! user opens (projects, parts, libraries, drawings, tables, …).

use super::*;
use openecraft_ui::part_editor as pe;

/// What an export or import on another thread brings back.
pub enum Done {
    /// The file name, the file type (title and extension) and the content.
    Export { name: String, title: String, extension: String, out: Result<(Vec<u8>, Vec<openecraft_api::Changed>), String> },
    /// A model file read for the part it was chosen for.
    Model { name: String, model: Result<pe::Model, String> },
    /// Parts read from a parts file; `merge`: EPLAN data (EDZ, parts XML, enclosure
    /// package), merged into the parts already known.
    Parts { list: Result<Vec<parts::Part>, String>, merge: bool, source: openecraft_edz::report::Source },
    /// The sheets of a floor plan for a level (its id).
    FloorPlan { level: u64, name: String, sheets: Result<Vec<openecraft_scan::Sheet>, String> },
    /// Drawing files read for reference drawings.
    RefDrawings(Vec<super::ref_drawings_ui::Reading>),
}

/// Runs the exporter `e` on the project with its texts in `lang` (and an analysis in
/// that language).
pub fn export_in(prj: &Project, reports: Vec<openecraft_api::Report>, e: &openecraft_api::Exporter, lang: &str, args: &Map<String, serde_json::Value>) -> Result<openecraft_api::Exported, String> {
    translation::with_language(prj, lang, |prj| {
        let mut an = Analysis::build(prj);
        an.set_reports(reports);
        (e.run)(prj, &an, &Args(args))
    })
}

/// What happens to the original of a project of an older file format that is upgraded
/// as it opens (D-R5); it picks the question.
pub enum Keep {
    /// A file or folder on this computer (its path, and the bytes of a file as they were
    /// read): the original is kept beside it first.
    Backup(String, Vec<u8>),
    /// An archive, a file of the vault or one the browser cannot write: it stays as it is.
    Stays,
    /// A file or folder the browser writes back to: saving writes over it.
    Overwrites,
}

impl Keep {
    /// The question whether to upgrade the project `name` of the file format `from`; an
    /// error when no place for the original can be found (the root of a drive).
    pub fn question(&self, name: &str, from: u32) -> Result<String, String> {
        self.question_to(name, from, FORMAT)
    }

    /// [`Keep::question`] for the file format `to`.
    pub fn question_to(&self, name: &str, from: u32, to: u32) -> Result<String, String> {
        let name = io::short_name(name);
        Ok(match self {
            Keep::Backup(path, read) => {
                let backup = openecraft_core::store::backup_path(std::path::Path::new(path), from, read)?;
                tr_fmt!("Upgrade {} from file format {} to {}? The original is kept as {}.", name, from, to, io::short_name(&backup.display().to_string()))
            }
            Keep::Stays => tr_fmt!("Upgrade {} from file format {} to {}? The original stays as it is.", name, from, to),
            Keep::Overwrites => tr_fmt!("Upgrade {} from file format {} to {}? Saving writes over the original: no backup is kept.", name, from, to),
        })
    }

    /// Keeps the original of a converted project (`Backup`): the message about the
    /// conversion (none when nothing was converted), or why the original could not be kept.
    pub fn keep(&self, conv: &openecraft_core::archive::Conversion) -> Result<Option<String>, String> {
        let Some(note) = conv.message() else { return Ok(None) };
        let Keep::Backup(path, read) = self else { return Ok(Some(note)) };
        Ok(Some(match openecraft_core::store::backup_original(std::path::Path::new(path), conv, Some(read))? {
            Some(b) => tr_fmt!("{} (original kept as {})", note, io::short_name(&b.display().to_string())),
            None => note,
        }))
    }
}

/// The extension Save suggests: a project folder (`.oecproj`, saved per operation) on the
/// desktop for a new project and for a project folder, the single file elsewhere (the web
/// editor downloads one file) and for a project opened from a file.
pub fn save_ext(file_name: Option<&str>, in_place: bool) -> &'static str {
    let folder = file_name.is_none_or(|f| openecraft_core::store::layout::is_manifest(std::path::Path::new(f)));
    if folder && in_place { openecraft_core::store::layout::EXT } else { PROJECT_EXT }
}

/// File › Copy project: the name and the scope of the copy of the open project.
#[derive(Clone, Debug, PartialEq)]
pub struct CopyProject {
    pub name: String,
    pub scope: openecraft_core::project_copy::Scope,
}

impl CopyProject {
    /// A copy of `prj`, named after it, of the whole project.
    pub fn new(prj: &Project) -> CopyProject {
        CopyProject { name: tr_fmt!("{} copy", prj.info.name), scope: Default::default() }
    }

    /// Why the copy cannot be made: it has no name. Any other name will do; its file gets
    /// `_` in place of the characters file systems refuse ([`CopyProject::file_name`]).
    pub fn problem(&self) -> Option<String> {
        self.name.trim().is_empty().then(|| tr("The project name is empty").to_string())
    }

    /// The copy of `prj` as the dialog asks for it.
    pub fn copy(&self, prj: &Project) -> Result<Project, String> {
        if let Some(problem) = self.problem() {
            return Err(problem);
        }
        let mut copy = openecraft_core::project_copy::copy(prj, self.scope);
        copy.info.name = self.name.trim().to_string();
        Ok(copy)
    }

    /// The file the copy is saved as, by the extension `ext`: named after the copy
    /// ([`openecraft_core::projects::file_name`]).
    pub fn file_name(&self, ext: &str) -> String {
        openecraft_core::projects::file_name(&self.name, ext)
    }
}
