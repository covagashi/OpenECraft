//! The save journal of a project folder (plan 3.26 PR 2): the files of one fold, or of one
//! commit, take their places as one step. Each new file is written beside its place
//! (`<file>.tmp`) and flushed to the disk; then a journal, [`JOURNAL`], names them and is
//! flushed; then they are renamed into place, the files to remove are removed, the folders
//! are flushed and the journal goes. A crash before the journal leaves the folder as it was
//! (the temporary files are no part of the project); after it, the next open finishes the
//! step ([`recover`]). The journal names the hashes of the new files and of those they replace,
//! so a file another program changed meanwhile (a `git pull` after a crash, an older version)
//! stays as it is. A rename or a removal that another program refuses for a moment (a
//! virus scanner, a search indexer, a sync client) is tried again with a growing wait
//! ([`Retry`]). Folder flushes are as good as the file system offers
//! ([`fsys::flush_unsupported`]); Windows cannot flush a folder.

use crate::fsys::{self, FileSystem};
use crate::parallel::par_map;
use crate::storage::stamps;
use openecraft_i18n::{io_error, tr_fmt};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The folder of the files of a save in progress in a project folder (no part of the project).
pub const DIR: &str = ".save";
/// The journal of a step, in [`DIR`].
pub const JOURNAL: &str = ".save/fold.json";
/// The suffix of a file written beside its place.
const TMP: &str = ".tmp";

/// How often a rename or a removal refused by another program is tried, and the first wait,
/// doubled after every try.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Retry {
    pub tries: u32,
    pub first: Duration,
}

impl Default for Retry {
    /// 6 tries, 20 ms to 320 ms apart: about 0.6 s in all.
    fn default() -> Retry {
        Retry { tries: 6, first: Duration::from_millis(20) }
    }
}

impl Retry {
    /// Runs `f` until it succeeds, fails with another error than a file held by another
    /// program, or the tries are used up.
    fn run(&self, mut f: impl FnMut() -> io::Result<()>) -> io::Result<()> {
        let mut wait = self.first;
        for _ in 1..self.tries.max(1) {
            match f() {
                Err(e) if super::journal::held(&e) => {
                    std::thread::sleep(wait);
                    wait = wait.saturating_mul(2);
                }
                done => return done,
            }
        }
        f()
    }
}

/// What [`JOURNAL`] holds: the files written beside their places and the files to remove,
/// by their paths in the project folder, in the order the step takes, with the hashes that
/// tell whether a file is still the one the step was made for.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Entry {
    write: Vec<String>,
    remove: Vec<String>,
    /// The BLAKE3 hashes of the new files of `write`, and of those in their places before the
    /// step (empty: there was none).
    blake3: Vec<String>,
    before: Vec<String>,
    /// The hashes of the files of `remove`.
    removed: Vec<String>,
}

/// Why a step did not end. `journaled`: its journal is on the disk, so the next open, commit
/// or save finishes it; otherwise the folder is as it was before.
#[derive(Clone, Debug, PartialEq)]
pub struct Stopped {
    pub error: String,
    pub journaled: bool,
}

impl From<String> for Stopped {
    fn from(error: String) -> Stopped {
        Stopped { error, journaled: false }
    }
}

/// Writes `writes` and removes `removes` (paths in the project folder `dir`, `/` separated)
/// as one step, in their order: all of it happens, also after a crash, or nothing. A
/// file is written to the target of a link that has its path. A step of one file needs no
/// journal: its rename is one step.
pub fn apply(fs: &dyn FileSystem, dir: &Path, writes: &[(String, Vec<u8>)], removes: &[String], retry: &Retry) -> Result<(), Stopped> {
    if writes.is_empty() && removes.is_empty() {
        return Ok(());
    }
    let paths: Vec<PathBuf> = writes.iter().map(|(rel, _)| fsys::written_path(fs, &dir.join(rel))).collect();
    for folder in paths.iter().filter_map(|p| p.parent()).collect::<BTreeSet<_>>() {
        fs.create_dir_all(folder).map_err(|e| cannot_write(folder, &e))?;
    }
    // A step that did not begin leaves nothing beside the files.
    let unstage = |error: String| {
        for path in &paths {
            let _ = fs.remove_file(&tmp_path(path));
        }
        Stopped::from(error)
    };
    // Beside their places and on the disk first: the project stays as it was until all are.
    let staged: Vec<(&PathBuf, &Vec<u8>)> = paths.iter().zip(writes.iter().map(|(_, content)| content)).collect();
    let written = par_map(&staged, |(path, content)| {
        let tmp = tmp_path(path);
        fs.write(&tmp, content).and_then(|()| fs.flush(&tmp)).map_err(|e| cannot_write(path, &e))
    });
    if let Some(error) = written.into_iter().find_map(Result::err) {
        return Err(unstage(error));
    }
    if writes.len() + removes.len() == 1 {
        return place(fs, dir, writes.iter().map(|(rel, _)| rel.as_str()), removes, retry).map_err(unstage);
    }
    let path = dir.join(JOURNAL);
    let journal = || -> Result<(), String> {
        let hashes = |paths: &[PathBuf]| par_map(paths, |path| hash_of(fs, path)).into_iter().collect::<Result<Vec<_>, _>>();
        let gone: Vec<PathBuf> = removes.iter().map(|rel| dir.join(rel)).collect();
        let entry = Entry {
            write: writes.iter().map(|(rel, _)| rel.clone()).collect(),
            remove: removes.to_vec(),
            blake3: writes.iter().map(|(_, content)| stamps::hash(content)).collect(),
            before: hashes(&paths)?,
            removed: hashes(&gone)?,
        };
        let json = serde_json::to_vec(&entry).map_err(|e| e.to_string())?;
        write_durable(fs, &path, &json).map_err(|e| cannot_write(&path, &e))
    };
    journal().map_err(unstage)?;
    let done = place(fs, dir, writes.iter().map(|(rel, _)| rel.as_str()), removes, retry).and_then(|()| drop_journal(fs, dir, retry));
    done.map_err(|error| Stopped { error, journaled: true })
}

/// Finishes a step a crash stopped after its journal was written: none when there was none,
/// otherwise the files left as they are because another program changed them since the step
/// was made. A journal that cannot be read was not finished: its step never began, the journal
/// goes. Only paths inside the folder are touched, whatever it names ([`confined`]).
pub fn recover(fs: &dyn FileSystem, dir: &Path, retry: &Retry) -> Result<Option<Vec<String>>, String> {
    let path = dir.join(JOURNAL);
    let bytes = match fs.read(&path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(cannot_read(&path, &e)),
    };
    let mut kept = Vec::new();
    if let Ok(entry) = serde_json::from_slice::<Entry>(&bytes) {
        if entry.write.iter().chain(&entry.remove).all(|rel| confined(rel)) {
            kept = finish(fs, dir, &entry, retry)?;
        }
    }
    // The program that made the step may run still, and have gone on with its next one.
    if fs.read(&path).is_ok_and(|now| now == bytes) {
        drop_journal(fs, dir, retry)?;
    }
    Ok(Some(kept))
}

/// Puts the files of `entry` that are not in place yet there, as far as each place still holds
/// the file the step was made for and the file beside it is whole, and returns the others. The
/// graphics of a page stay with its page. When files of the project stay, so do those of the
/// journal (the folded number, the record of the hashes): its lines are not all in the files.
fn finish(fs: &dyn FileSystem, dir: &Path, entry: &Entry, retry: &Retry) -> Result<Vec<String>, String> {
    let n = entry.write.len();
    if entry.blake3.len() != n || entry.before.len() != n || entry.removed.len() != entry.remove.len() {
        // A journal without hashes (a build of the development).
        place(fs, dir, entry.write.iter().map(String::as_str), &entry.remove, retry)?;
        return Ok(Vec::new());
    }
    let of_journal = |rel: &str| rel.strip_prefix(super::journal::DIR).is_some_and(|rest| rest.starts_with('/'));
    let (mut writes, mut kept): (Vec<&str>, Vec<String>) = (Vec::new(), Vec::new());
    for ((rel, new), before) in entry.write.iter().zip(&entry.blake3).zip(&entry.before) {
        let path = fsys::written_path(fs, &dir.join(rel));
        let tmp = tmp_path(&path);
        // The file beside first: a program that still runs may move it meanwhile.
        let whole = hash_of(fs, &tmp)? == *new;
        let now = hash_of(fs, &path)?;
        if now == *new {
            if whole {
                let _ = fs.remove_file(&tmp);
            }
        } else if whole && now == *before {
            writes.push(rel);
        } else if !of_journal(rel) {
            kept.push(rel.clone());
        }
    }
    let page = |rel: &str| rel.strip_prefix("pages/").and_then(|file| file.split('.').next()).map(str::to_string);
    let theirs: BTreeSet<String> = kept.iter().filter_map(|rel| page(rel)).collect();
    writes.retain(|rel| {
        let stays = page(rel).is_some_and(|page| theirs.contains(&page));
        if stays {
            kept.push(rel.to_string());
        }
        !stays
    });
    let mut removes = Vec::new();
    for (rel, before) in entry.remove.iter().zip(&entry.removed) {
        let now = hash_of(fs, &dir.join(rel))?;
        if now.is_empty() {
            continue;
        }
        if now == *before {
            removes.push(rel.clone());
        } else {
            kept.push(rel.clone());
        }
    }
    if !kept.is_empty() {
        writes.retain(|rel| !of_journal(rel));
    }
    place(fs, dir, writes.into_iter(), &removes, retry)?;
    Ok(kept)
}

/// Removes the journal of a step that is in place; another program may have done it already.
fn drop_journal(fs: &dyn FileSystem, dir: &Path, retry: &Retry) -> Result<(), String> {
    let path = dir.join(JOURNAL);
    match retry.run(|| fs.remove_file(&path)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(cannot_write(&path, &e)),
        _ => {}
    }
    flush_folder(fs, &dir.join(DIR));
    Ok(())
}

/// The hash of the file `path`, empty when there is none.
fn hash_of(fs: &dyn FileSystem, path: &Path) -> Result<String, String> {
    match fs.read(path) {
        Ok(bytes) => Ok(stamps::hash(&bytes)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(cannot_read(path, &e)),
    }
}

/// Renames the written files into place and removes the others, then flushes their folders
/// (the second part of a step; it may be repeated).
fn place<'a>(fs: &dyn FileSystem, dir: &Path, writes: impl Iterator<Item = &'a str>, removes: &[String], retry: &Retry) -> Result<(), String> {
    let mut folders = BTreeSet::new();
    for rel in writes {
        let path = fsys::written_path(fs, &dir.join(rel));
        let tmp = tmp_path(&path);
        match retry.run(|| fs.rename(&tmp, &path)) {
            // Moved before a crash.
            Err(e) if e.kind() == io::ErrorKind::NotFound && fs.exists(&path) => {}
            done => done.map_err(|e| cannot_write(&path, &e))?,
        }
        folders.extend(path.parent().map(Path::to_path_buf));
    }
    for rel in removes {
        let path = dir.join(rel);
        match retry.run(|| fs.remove_file(&path)) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(cannot_write(&path, &e)),
            _ => {}
        }
        folders.extend(path.parent().map(Path::to_path_buf));
    }
    for folder in folders {
        flush_folder(fs, &folder);
    }
    Ok(())
}

/// Writes `path` beside its place, flushes it, renames it into place and flushes its folder.
fn write_durable(fs: &dyn FileSystem, path: &Path, content: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs.create_dir_all(parent)?;
    }
    let tmp = tmp_path(path);
    fs.write(&tmp, content)?;
    fs.flush(&tmp)?;
    fs.rename(&tmp, path)?;
    if let Some(parent) = path.parent() {
        flush_folder(fs, parent);
    }
    Ok(())
}

/// Flushes a folder as far as the file system can; a failure costs only the durability of
/// the names in it against a power cut, never the step.
fn flush_folder(fs: &dyn FileSystem, folder: &Path) {
    let _ = fs.flush(folder);
}

/// A relative path inside the project folder: no root, no drive, no `.` or `..`. `\` and `:`
/// are characters of a name outside Windows.
fn confined(rel: &str) -> bool {
    !rel.is_empty() && rel.split('/').all(|part| !part.is_empty() && part != "." && part != ".." && !(cfg!(windows) && part.contains(['\\', ':'])))
}

fn tmp_path(path: &Path) -> PathBuf {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(TMP);
    tmp.into()
}

fn cannot_read(path: &Path, e: &io::Error) -> String {
    tr_fmt!("Cannot read {}: {}", path.display(), io_error(e))
}

fn cannot_write(path: &Path, e: &io::Error) -> String {
    tr_fmt!("Cannot write {}: {}", path.display(), io_error(e))
}

#[cfg(test)]
mod tests;
