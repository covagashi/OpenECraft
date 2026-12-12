//! The log file of the command line and the MCP server (roadmap F24.5): `OPENECRAFT_LOG`
//! names the file, which gets the failed commands (name and kind of the error) and the
//! panics (failed debug asserts too); `OPENECRAFT_TRACE` adds the traces of the modules it
//! lists (separated by commas, `tools` for `openecraft_cli::tools`, `*` for all of
//! OpenECraft). Only OpenECraft's own modules are traced: the HTTP crates below would write
//! tokens and passwords. One line per entry: time (UTC), level, module and message, with
//! line breaks and backslashes escaped. Nothing is written to stdout, which carries the
//! answers.

use log::{Level, LevelFilter, Log, Metadata, Record};
use std::io::Write;
use std::path::Path;
use std::sync::Mutex;

/// The file the log is written to.
pub const LOG_VAR: &str = "OPENECRAFT_LOG";
/// The modules whose traces are written.
pub const TRACE_VAR: &str = "OPENECRAFT_TRACE";

pub struct FileLog {
    file: Mutex<std::fs::File>,
    modules: Vec<String>,
}

impl FileLog {
    /// The log appended to `path`, with the traces of `modules` (as `OPENECRAFT_TRACE`).
    pub fn open(path: &Path, modules: &str) -> std::io::Result<FileLog> {
        let file = std::fs::OpenOptions::new().create(true).append(true).open(path)?;
        let modules = modules.split(',').map(str::trim).filter(|m| !m.is_empty()).map(String::from).collect();
        Ok(FileLog { file: Mutex::new(file), modules })
    }

    /// The traces of the module `target` are written: a module of OpenECraft whose path is a listed one or has
    /// it as a part.
    fn traced(&self, target: &str) -> bool {
        target.starts_with("openecraft") && self.modules.iter().any(|m| m == "*" || target == m || target.starts_with(&format!("{m}::")) || target.ends_with(&format!("::{m}")) || target.contains(&format!("::{m}::")))
    }

    fn level(&self) -> LevelFilter {
        if self.modules.is_empty() { LevelFilter::Warn } else { LevelFilter::Trace }
    }
}

impl Log for FileLog {
    fn enabled(&self, meta: &Metadata) -> bool {
        meta.level() <= Level::Warn || self.traced(meta.target())
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        if let Ok(mut file) = self.file.lock() {
            let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
            let message = escape(&record.args().to_string());
            let _ = writeln!(file, "{} {:<5} {}: {message}", openecraft_core::engine::journal::utc_time(ms), record.level(), escape(record.target()));
        }
    }

    fn flush(&self) {
        if let Ok(mut file) = self.file.lock() {
            let _ = file.flush();
        }
    }
}

/// A text on one line: backslashes, line feeds and carriage returns written `\\`, `\n` and `\r`, so that a
/// message cannot end its record or write one of its own.
fn escape(text: &str) -> String {
    text.replace('\\', "\\\\").replace('\n', "\\n").replace('\r', "\\r")
}

/// Writes the failure of the command `name` to the log: name and kind of the error, and the message (which may
/// repeat values of parameters) only with the trace of `tools`.
pub fn failed(name: &str, error: &str) {
    log::warn!(target: "openecraft_cli::tools", "{name} failed [{}]", openecraft_api::kind_of(error).code());
    log::debug!(target: "openecraft_cli::tools", "{name}: {error}");
}

/// Switches the log file on when `OPENECRAFT_LOG` names one; a file that cannot be opened
/// is said on stderr. Panics are logged before they are reported as before.
pub fn install_from_env() {
    let Some(path) = std::env::var_os(LOG_VAR).filter(|p| !p.is_empty()) else { return };
    let modules = std::env::var(TRACE_VAR).unwrap_or_default();
    let log = match FileLog::open(Path::new(&path), &modules) {
        Ok(log) => log,
        Err(e) => {
            eprintln!("{}: {e}", Path::new(&path).display());
            return;
        }
    };
    let level = log.level();
    if log::set_boxed_logger(Box::new(log)).is_ok() {
        log::set_max_level(level);
        let before = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            log::error!(target: "panic", "{info}");
            log::logger().flush();
            before(info);
        }));
    }
}

#[cfg(test)]
mod tests;
