//! The save journal of a project folder (plan 3.26 PR 2): the files of one fold, or of one
//! commit, take their places as one step. Each new file is written beside its place
//! (`<file>.tmp`) and flushed to the disk; then a journal, [`JOURNAL`], names them and is
//! flushed; then they are renamed into place, the files to remove are removed, the folders
//! are flushed and the journal goes. A crash before the journal leaves the folder as it was
//! (the temporary files are no part of the project); after it, the next open finishes the
//! step ([`recover`]). A rename or a removal that another program refuses for a moment (a
//! virus scanner, a search indexer, a sync client) is tried again with a growing wait
//! ([`Retry`]). Folder flushes are as good as the file system offers
//! ([`fsys::flush_unsupported`]); Windows cannot flush a folder.
//!
//! A host under the lease of a share ([`lease`]) stages its steps in its fence `.save/<n>/`
//! instead ([`apply_staged`], plan 3.26 PR 5c): a host whose fence a new host moved aside
//! changes no file more, also in the middle of a repair ([`recover_as`]). Its journal is
//! [`STAGED`], which programs before staged saves do not finish as a step of their own. On a local disk, where the lock of the operating system guards the
//! folder, the steps stay beside their places (the plan's amendment with PR 5c).

use super::lease;
use crate::fsys::{self, FileSystem};
use crate::parallel::par_map;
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
/// The journal of a step staged in the fence of its host ([`apply_staged`]): another name
/// than [`JOURNAL`], which programs before staged saves finish as a step beside its places.
pub const STAGED: &str = ".save/staged.json";
/// The name of the journal of a staged step in the fence of its host.
const JOURNAL_NAME: &str = "fold.json";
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
    pub(crate) fn run(&self, mut f: impl FnMut() -> io::Result<()>) -> io::Result<()> {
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
/// by their paths in the project folder, in the order the step takes.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Entry {
    write: Vec<String>,
    remove: Vec<String>,
    /// The session of a step staged in its fence `.save/<n>/` ([`apply_staged`]), which holds
    /// the files of `write` as `w<i>`.
    #[serde(skip_serializing_if = "Option::is_none")]
    stage: Option<u64>,
    /// The BLAKE3 hashes of the files of `write`, of a staged step.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    blake3: Vec<String>,
}

/// Writes `writes` and removes `removes` (paths in the project folder `dir`, `/` separated)
/// as one step, in their order: all of it happens, also after a crash, or nothing. A
/// file is written to the target of a link that has its path. A step of one file needs no
/// journal: its rename is one step.
pub fn apply(fs: &dyn FileSystem, dir: &Path, writes: &[(String, Vec<u8>)], removes: &[String], retry: &Retry) -> Result<(), String> {
    if writes.is_empty() && removes.is_empty() {
        return Ok(());
    }
    let paths: Vec<PathBuf> = writes.iter().map(|(rel, _)| fsys::written_path(fs, &dir.join(rel))).collect();
    for folder in paths.iter().filter_map(|p| p.parent()).collect::<BTreeSet<_>>() {
        fs.create_dir_all(folder).map_err(|e| cannot_write(folder, &e))?;
    }
    // Beside their places and on the disk first: the project stays as it was until all are.
    let staged: Vec<(&PathBuf, &Vec<u8>)> = paths.iter().zip(writes.iter().map(|(_, content)| content)).collect();
    let written = par_map(&staged, |(path, content)| {
        let tmp = tmp_path(path);
        fs.write(&tmp, content).and_then(|()| fs.flush(&tmp)).map_err(|e| cannot_write(path, &e))
    });
    if let Some(error) = written.into_iter().find_map(Result::err) {
        for path in &paths {
            let _ = fs.remove_file(&tmp_path(path));
        }
        return Err(error);
    }
    let journal = (writes.len() + removes.len() > 1).then(|| dir.join(JOURNAL));
    if let Some(path) = &journal {
        let entry = Entry { write: writes.iter().map(|(rel, _)| rel.clone()).collect(), remove: removes.to_vec(), ..Entry::default() };
        let json = serde_json::to_vec(&entry).map_err(|e| e.to_string())?;
        write_durable(fs, path, &json).map_err(|e| cannot_write(path, &e))?;
    }
    place(fs, dir, writes.iter().map(|(rel, _)| rel.as_str()), removes, retry)?;
    if let Some(path) = &journal {
        fs.remove_file(path).map_err(|e| cannot_write(path, &e))?;
        flush_folder(fs, &dir.join(DIR));
    }
    Ok(())
}

/// [`apply`] by the host of session `n` under the lease of a share (ADR 0008, "Fencing
/// without locks"): the files are written into its fence `.save/<n>/` (named `w<i>` by their
/// place in the step) and renamed into place from there, the files to remove are moved into
/// the fence and removed there, and the journal is written in the fence, renamed beside it
/// and moved back when the step is done. Every rename thus needs the fence, which is never
/// made again: once a new host moved it aside, this host changes no file more and the error
/// says it lost the lease ([`lease::lost`]).
pub fn apply_staged(fs: &dyn FileSystem, dir: &Path, n: u64, writes: &[(String, Vec<u8>)], removes: &[String], retry: &Retry) -> Result<(), String> {
    if writes.is_empty() && removes.is_empty() {
        return Ok(());
    }
    let fence = lease::fence(dir, n);
    // A failure while the fence is gone: the lease was lost.
    let fenced = |error: String| if fs.is_dir(&fence) { error } else { lease::lost(fs, dir, n).to_string() };
    if !fs.is_dir(&fence) {
        return Err(fenced(String::new()));
    }
    let paths: Vec<PathBuf> = writes.iter().map(|(rel, _)| fsys::written_path(fs, &dir.join(rel))).collect();
    for folder in paths.iter().filter_map(|p| p.parent()).collect::<BTreeSet<_>>() {
        fs.create_dir_all(folder).map_err(|e| cannot_write(folder, &e))?;
    }
    let staged: Vec<(PathBuf, &Vec<u8>)> = writes.iter().enumerate().map(|(i, (_, content))| (fence.join(format!("w{i}")), content)).collect();
    let unstage = || {
        for (at, _) in &staged {
            let _ = fs.remove_file(at);
        }
    };
    let written = par_map(&staged, |(at, content)| fs.write(at, content).and_then(|()| fs.flush(at)).map_err(|e| cannot_write(at, &e)));
    if let Some(error) = written.into_iter().find_map(Result::err) {
        unstage();
        return Err(fenced(error));
    }
    let entry = Entry {
        write: writes.iter().map(|(rel, _)| rel.clone()).collect(),
        remove: removes.to_vec(),
        stage: Some(n),
        blake3: writes.iter().map(|(_, content)| blake3::hash(content).to_hex().to_string()).collect(),
    };
    let journal = writes.len() + removes.len() > 1;
    let (path, kept) = (dir.join(STAGED), fence.join(JOURNAL_NAME));
    if journal {
        let json = serde_json::to_vec(&entry).map_err(|e| e.to_string())?;
        let placed = fs.write(&kept, &json).and_then(|()| fs.flush(&kept)).and_then(|()| retry.run(|| fs.rename(&kept, &path)));
        if let Err(e) = placed {
            unstage();
            let _ = fs.remove_file(&kept);
            return Err(fenced(cannot_write(&path, &e)));
        }
        flush_folder(fs, &dir.join(DIR));
    }
    place_staged(fs, dir, &fence, &entry, retry, false, Some(&fence)).map_err(fenced)?;
    if journal {
        retry.run(|| fs.rename(&path, &kept)).map_err(|e| fenced(cannot_write(&path, &e)))?;
        let _ = fs.remove_file(&kept);
        flush_folder(fs, &dir.join(DIR));
    }
    Ok(())
}

/// What a writer's [`recover_as`] finished: the files of the step put in place or removed,
/// and those left as they were because their staged bytes lost their hash.
#[derive(Debug, Default, PartialEq)]
pub struct Repaired {
    pub changed: Vec<String>,
    pub damaged: Vec<String>,
}

/// Finishes a step a crash stopped after its journal was written; returns whether there was
/// one. A journal that cannot be read was not finished: its step never began, the journal
/// goes. Only paths inside the folder are touched, whatever it names ([`confined`]). A step
/// staged under the lease of a share is left to the host ([`recover_as`]): a program that only
/// reads (a guest, a tool, a host that lost the lease) changes no file of it, also when its
/// fence was moved aside.
pub fn recover(fs: &dyn FileSystem, dir: &Path, retry: &Retry) -> Result<bool, String> {
    finish(fs, dir, None, retry).map(|done| done.is_some())
}

/// [`recover`] by a program that writes the folder: the host of session `own` under the lease
/// of a share (none: a program under the lock of the operating system). A step staged by a
/// host whose fence is still there is that host's to finish: left to it unless it is `own`.
/// A step of a host whose fence a new host moved aside is finished from there
/// (`.save/stale/<n>/`), each file only when it holds the hash the journal names. Under a
/// lease the repair needs the fence of `own` as a step of its own does: a file to remove and
/// the journal are moved into it and removed there, and a staged file renamed into place is
/// gone from where a later host would find it, so a host that lost the lease in the middle
/// of a repair removes nothing of the host after it. None when no step was finished.
pub fn recover_as(fs: &dyn FileSystem, dir: &Path, own: Option<u64>, retry: &Retry) -> Result<Option<Repaired>, String> {
    finish(fs, dir, Some(own), retry)
}

/// [`recover`] (`writer` none) and [`recover_as`] (`writer`: the session it writes as): the
/// journal of a step beside its places, then that of a staged step.
fn finish(fs: &dyn FileSystem, dir: &Path, writer: Option<Option<u64>>, retry: &Retry) -> Result<Option<Repaired>, String> {
    let mut done: Option<Repaired> = None;
    for journal in [JOURNAL, STAGED] {
        if let Some(one) = finish_one(fs, dir, journal, writer, retry)? {
            let all = done.get_or_insert_with(Repaired::default);
            all.changed.extend(one.changed);
            all.damaged.extend(one.damaged);
        }
    }
    Ok(done)
}

/// [`finish`] of the journal `journal`.
fn finish_one(fs: &dyn FileSystem, dir: &Path, journal: &str, writer: Option<Option<u64>>, retry: &Retry) -> Result<Option<Repaired>, String> {
    let path = dir.join(journal);
    let bytes = match fs.read(&path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(tr_fmt!("Cannot read {}: {}", path.display(), io_error(&e))),
    };
    // The fence of a writer under a lease: once it is gone, the lease was lost.
    let own_fence = writer.flatten().map(|k| (k, lease::fence(dir, k)));
    let fenced = |error: String| match &own_fence {
        Some((k, fence)) if !fs.is_dir(fence) => lease::lost(fs, dir, *k).to_string(),
        _ => error,
    };
    if own_fence.as_ref().is_some_and(|(_, fence)| !fs.is_dir(fence)) {
        return Err(fenced(String::new()));
    }
    let mut repaired = Repaired::default();
    if let Ok(entry) = serde_json::from_slice::<Entry>(&bytes) {
        if entry.write.iter().chain(&entry.remove).all(|rel| confined(rel)) {
            match entry.stage {
                None => place(fs, dir, entry.write.iter().map(String::as_str), &entry.remove, retry)?,
                Some(n) => {
                    let Some(own) = writer else { return Ok(None) };
                    let fence = lease::fence(dir, n);
                    let from = match fs.is_dir(&fence) {
                        true if own != Some(n) => return Ok(None),
                        true => fence,
                        false => dir.join(DIR).join(lease::STALE_DIR).join(n.to_string()),
                    };
                    let aside = own_fence.as_ref().map(|(_, fence)| fence.as_path());
                    repaired.damaged = place_staged(fs, dir, &from, &entry, retry, true, aside).map_err(fenced)?;
                    // What was not put in place leaves the fence of this host.
                    if own == Some(n) {
                        for i in 0..entry.write.len() {
                            let _ = fs.remove_file(&from.join(format!("w{i}")));
                        }
                    }
                }
            }
            repaired.changed = entry.write.iter().filter(|rel| !repaired.damaged.contains(rel)).chain(&entry.remove).cloned().collect();
        }
    }
    match &own_fence {
        Some((_, fence)) => {
            let kept = fence.join(JOURNAL_NAME);
            retry.run(|| fs.rename(&path, &kept)).map_err(|e| fenced(cannot_write(&path, &e)))?;
            let _ = fs.remove_file(&kept);
        }
        None => fs.remove_file(&path).map_err(|e| cannot_write(&path, &e))?,
    }
    flush_folder(fs, &dir.join(DIR));
    Ok(Some(repaired))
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

/// Renames the files of the staged step `entry` from `from` (the fence of its host, or where
/// a new host moved it) into place and removes the others, then flushes their folders.
/// `check`: the repair of a stopped step, which puts a file in place only when it holds the
/// hash the journal names (a file missing there was put in place before); returns the files
/// left out because their staged bytes lost their hash. `aside`: the fence of the host that
/// writes, which a file to remove is moved into first, so that the removal needs the fence
/// (none: a program under the lock of the operating system removes it where it is).
fn place_staged(fs: &dyn FileSystem, dir: &Path, from: &Path, entry: &Entry, retry: &Retry, check: bool, aside: Option<&Path>) -> Result<Vec<String>, String> {
    let (mut folders, mut damaged) = (BTreeSet::new(), Vec::new());
    for (i, rel) in entry.write.iter().enumerate() {
        let path = fsys::written_path(fs, &dir.join(rel));
        let source = from.join(format!("w{i}"));
        folders.extend(path.parent().map(Path::to_path_buf));
        if check {
            let Ok(bytes) = fs.read(&source) else { continue };
            if entry.blake3.get(i).is_some_and(|want| *want != blake3::hash(&bytes).to_hex().to_string()) {
                damaged.push(rel.clone());
                continue;
            }
        }
        retry.run(|| fs.rename(&source, &path)).map_err(|e| cannot_write(&path, &e))?;
    }
    for (i, rel) in entry.remove.iter().enumerate() {
        let path = dir.join(rel);
        folders.extend(path.parent().map(Path::to_path_buf));
        match aside {
            Some(fence) => {
                let aside = fence.join(format!("r{i}"));
                match retry.run(|| fs.rename(&path, &aside)) {
                    Ok(()) => {
                        let _ = fs.remove_file(&aside);
                    }
                    // Gone already; with the fence gone the lease was lost.
                    Err(e) if e.kind() == io::ErrorKind::NotFound && fs.is_dir(fence) => {}
                    Err(e) => return Err(cannot_write(&path, &e)),
                }
            }
            None => match retry.run(|| fs.remove_file(&path)) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(cannot_write(&path, &e)),
                _ => {}
            },
        }
    }
    for folder in folders {
        flush_folder(fs, &folder);
    }
    Ok(damaged)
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

/// A relative path inside the project folder: no root, no drive, no `.` or `..`.
fn confined(rel: &str) -> bool {
    !rel.is_empty() && rel.split('/').all(|part| !part.is_empty() && part != "." && part != ".." && !part.contains(['\\', ':']))
}

fn tmp_path(path: &Path) -> PathBuf {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(TMP);
    tmp.into()
}

fn cannot_write(path: &Path, e: &io::Error) -> String {
    tr_fmt!("Cannot write {}: {}", path.display(), io_error(e))
}

#[cfg(test)]
mod tests;
