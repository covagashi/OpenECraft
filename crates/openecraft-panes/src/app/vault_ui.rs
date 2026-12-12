//! Autodesk Vault window: signing in, browsing and searching the folders of the vault,
//! importing one of its files (project, parts, 2D / 3D model of a part, drawing,
//! document, file of another system) and putting the project, exports and connector
//! exports into the vault. The client is `crate::vault`.

use crate::session::Session;
use crate::vault::Use;
use openecraft_client::vault::FileVersion;
use openecraft_core::parts::PartsDb;
use openecraft_i18n::tr_fmt;
use openecraft_ui::part_editor::{self as pe, ModelKind};

/// Puts the model of the vault file `name` into the part `number`: into the project's part as the step
/// `assign_model`, else into the database's. Gives the message to show; a model that cannot be read changes
/// nothing.
pub fn import_part_model(session: &mut Session, db: &mut PartsDb, number: &str, kind: ModelKind, name: &str, bytes: &[u8]) -> Result<String, String> {
    if session.prj.parts.iter().any(|p| p.number == number) {
        return super::edit_step(session, "assign_model", |prj| {
            let part = prj.parts.iter_mut().find(|p| p.number == number).ok_or_else(|| tr_fmt!("part {} not found", number))?;
            pe::apply_model(part, kind, name, bytes)
        });
    }
    let part = db.parts.iter_mut().find(|p| p.number == number).ok_or_else(|| tr_fmt!("part {} not found", number))?;
    pe::apply_model(part, kind, name, bytes)
}

/// Example address of a Vault server (not translated).
pub const URL_HINT: &str = "https://vault.example.com";

/// What is put into the vault.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum What {
    #[default]
    Project,
    /// An export of the registry, by name.
    Export(String),
    /// A connector of the integration layer, by index.
    Connector(usize),
}

#[derive(Default)]
pub struct VaultUi {
    /// Use of the selected file; None: by its name.
    pub using: Option<Use>,
    /// Project part that gets a downloaded model.
    pub model_part: String,
    /// Connector reading a file of another system.
    pub connector: usize,
    pub what: What,
    pub name: String,
    pub comment: String,
    /// History revision of the project when it was checked in.
    pub saving_rev: u64,
}

pub enum Action {
    SignIn,
    SignOut,
    Refresh,
    Up(usize),
    Enter(String, String),
    Search,
    Import(FileVersion, Use),
    Upload,
    CheckIn,
    SyncItems,
}
