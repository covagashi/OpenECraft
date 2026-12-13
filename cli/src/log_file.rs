//! The log file of the command line and the MCP server (roadmap F24.5): `OPENECRAFT_LOG`
//! names the file, which gets the failed commands (name and kind of the error) and the
//! panics (failed debug asserts too); `OPENECRAFT_TRACE` adds the traces of the modules it
//! lists (separated by commas, `tools` for `openecraft_cli::tools`, `*` for all of
//! OpenECraft). Only OpenECraft's own modules are traced: the HTTP crates below would write
//! tokens and passwords. One line per entry: time (UTC), level, module and message, with
//! line breaks and backslashes escaped. Nothing is written to stdout, which carries the
//! answers. A file that reaches [`MAX_SIZE`] is moved to `<file>.old` and started again, so
//! a log left switched on stays bounded.

use log::{Level, LevelFilter, Log, Metadata, Record};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The file the log is written to.
pub const LOG_VAR: &str = "OPENECRAFT_LOG";
/// The modules whose traces are written.
pub const TRACE_VAR: &str = "OPENECRAFT_TRACE";
/// The size in bytes at which the log file is moved to `<file>.old` (replacing the one before).
pub const MAX_SIZE: u64 = 10 * 1024 * 1024;

pub struct FileLog {
    file: Mutex<Out>,
    modules: Vec<String>,
}

impl FileLog {
    /// The log appended to `path`, with the traces of `modules` (as `OPENECRAFT_TRACE`).
    pub fn open(path: &Path, modules: &str) -> std::io::Result<FileLog> {
        FileLog::open_limited(path, modules, MAX_SIZE)
    }

    /// [`FileLog::open`] with the file moved aside at `max` bytes.
    fn open_limited(path: &Path, modules: &str, max: u64) -> std::io::Result<FileLog> {
        let file = Out::open(path, max)?;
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
        if let Ok(mut out) = self.file.lock() {
            let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
            let message = escape(&record.args().to_string());
            out.write(&format!("{} {:<5} {}: {message}\n", openecraft_core::engine::journal::utc_time(ms), record.level(), escape(record.target())));
        }
    }

    fn flush(&self) {
        if let Ok(mut out) = self.file.lock() {
            let _ = out.file.flush();
        }
    }
}

/// The open log file, its size and the size at which it is moved aside.
struct Out {
    file: std::fs::File,
    path: PathBuf,
    size: u64,
    max: u64,
}

impl Out {
    /// The file at `path` to append to; one of `max` bytes or more is moved to `<file>.old` first.
    fn open(path: &Path, max: u64) -> std::io::Result<Out> {
        if std::fs::metadata(path).is_ok_and(|m| m.len() >= max) {
            std::fs::rename(path, old_path(path))?;
        }
        let file = std::fs::OpenOptions::new().create(true).append(true).open(path)?;
        let size = file.metadata()?.len();
        Ok(Out { file, path: path.to_path_buf(), size, max })
    }

    /// Appends `line`; at `max` bytes the file is moved aside and a new one started.
    fn write(&mut self, line: &str) {
        if self.file.write_all(line.as_bytes()).is_ok() {
            self.size += line.len() as u64;
        }
        if self.size >= self.max {
            let _ = self.file.flush();
            if let Ok(out) = Out::open(&self.path, self.max) {
                *self = out;
            }
        }
    }
}

/// Where a full log file is moved: `<file>.old`.
fn old_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".old");
    PathBuf::from(name)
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
