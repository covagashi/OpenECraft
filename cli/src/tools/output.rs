//! The project check, reports, exports and prompts are tools of `openecraft_api::output`
//! (shared with the editor's AI assistant); the command line writes their files.

use crate::session::Session;
use openecraft_api::params::Args;
pub(super) use openecraft_api::output::split_options;
use openecraft_i18n::tr_fmt;

/// Files of the tools are written to disk.
pub struct Disk;

impl openecraft_api::output::Files for Disk {
    fn write(&mut self, path: &str, bytes: &[u8]) -> Result<(), String> {
        std::fs::write(path, bytes).map_err(|e| tr_fmt!("Cannot write {}: {}", path, openecraft_i18n::io_error(&e)))
    }

    fn read(&mut self, path: &str) -> Result<Vec<u8>, String> {
        std::fs::read(path).map_err(|e| tr_fmt!("Cannot read {}: {}", path, openecraft_i18n::io_error(&e)))
    }
}

/// Runs the exporter `format` of `a` on the open project; `file` is the name of the
/// file it goes to.
pub(super) fn export_content(s: &Session, a: &Args, file: Option<&str>) -> Result<openecraft_api::Exported, String> {
    openecraft_api::output::export_content(&s.plugins, s.project()?, a, file)
}

#[cfg(test)]
mod tests;
