//! The open cache of a project folder (plan 3.27, section 2): `.cache/open-<key>.bin`, the project
//! as its files gave it, in sections (`storage::sections`), with the stamps of the files it
//! was read from. An open whose files all hold their stamps decodes the sections on all
//! threads instead of reading and converting every file; any other reads the files changed
//! since alone into their sections, or every file when they cannot be taken alone.
//!
//! ```text
//! OECOPEN\0                magic
//! hash                     keyed BLAKE3 of everything after it (32 bytes)
//! header length, header    JSON: cache format, program version, build ID, layouts,
//!                          model format, codec, canonical folder path, parts and lengths
//! parts                    the files (stamps, SHA-256 hashes, embedded files named),
//!                          then the sections
//! ```
//!
//! - A miss is never an error: another format, version, build ID, layout, codec or folder,
//!   a hash that does not match (a cache damaged, cut short, or written by another user:
//!   the hash is keyed by a secret of the user), or a section that does not decode reads
//!   the files and writes the cache anew. `.cache/` ignores itself (its own `.gitignore`,
//!   so an open changes no file git tracks), and archives and backups leave it out.
//! - One file per user ([`Context::file`]): users of a folder on a share keep a cache each
//!   instead of writing over each other's. Another build of the same user writes over it
//!   (a miss for the other build). A write removes the cache files of other keys (other
//!   users, computers, records made anew) not written for [`PRUNE_AFTER`].
//! - Written through the file system layer, a temporary file of its own made anew and a
//!   rename, never through a link; never by a read-only open. `.cache/` is made only for a
//!   cache that is written. A build without a build ID writes and reads none ([`build_id`]).
//! - Not in the cache: the graphics of the pages, only what an open that keeps them on disk
//!   needs of each file ([`Drawn`]: hash, drawn IDs, embedded files named), so that it reads
//!   none (an open that joins them reads them with the sections), and the embedded files
//!   (read from `documents/`).
//! - Files changed since the cache was written (a checkout, a merge, another program) are
//!   read alone and replace their sections (`layout::ProjectFolder`, plan 3.27 section 3):
//!   a page file its page, a graphics file the drawing of its page; any other file (the
//!   index, `data/`, the library) the section of the rest, read from those files. A file
//!   that cannot be taken alone (another layout or format, a page with its graphics, an
//!   embedded file of another name) reads every file. A file below `pages/` or `data/`
//!   that is not `.json` (`.DS_Store`, the `*.orig` of a merge tool) is never read.
//! - After the sections, the open-time indexes (`storage::indexes`, plan 3.27 section 4): what
//!   the open derives from the files beyond the model, each a part named by its name and
//!   version (`index/<name>/<version>`). An open from the cache takes them; one with
//!   changed files rebuilds those the changed files feed.
//!
//! - Written as the files were saved, never a later edit (plan 3.27, section 5): an open or
//!   save hands a [`Write`] of the project it read or wrote, with the stamps of those files,
//!   to the [`Writer`] of the process ([`write_in_background`]: the editor's jobs, a job per
//!   folder) or, without one, writes it at once on its own thread (the command line). The
//!   write takes the time of the file system and stamps the files again when it runs, so a
//!   file changed meanwhile keeps the stamp of the save and is read by the next open. It
//!   writes section by section into its temporary file and stops at the next section when
//!   it is cancelled or a newer write of the folder was handed out, removing its temporary
//!   file: the cache before stays as it was. Only the newest write of a folder renames.
//!
//! shortcut: the rest of the project is one section: a changed record or library file reads all of them (never the pages); a section per file is left for later

use crate::fsys::FileSystem;
use crate::model::page_graphics::Summary;
use crate::model::{Project, FORMAT as MODEL_FORMAT};
use crate::storage::sections::{self, Codec};
use crate::storage::stamps::{self, Table};
use crate::storage::{self, graphics, indexes};
use crate::working_copy;
use openecraft_jobs::{Runner, Slots};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

/// The folder of the caches in a project folder.
pub const DIR: &str = ".cache";
/// What `.cache/.gitignore` holds: the folder ignores itself.
pub(super) const IGNORE_ALL: &[u8] = b"*\n";
const MAGIC: &[u8; 8] = b"OECOPEN\0";
/// Version of the layout of the cache file: a cache of another one is a miss.
pub const FORMAT: u32 = 3;
/// The codec this build writes.
pub const CODEC: Codec = Codec::Json;
/// The context of the key derived from the user's secret (BLAKE3 `derive_key`).
const KEY_CONTEXT: &str = "OpenECraft 2026-12-07 open cache key";
const HASH_LEN: usize = 32;
/// The part of the files the sections came from.
const FILES_PART: &str = "files";
/// The age after which a write removes the cache files of other keys and the temporary
/// files a write left in `.cache/` (the caches of co-workers who open the folder stay).
pub const PRUNE_AFTER: Duration = Duration::from_secs(30 * 86_400);

/// What tells this build from others that may read the model another way: the variable
/// `OPENECRAFT_BUILD_ID` of the build (CI, the Docker images and the installer scripts set
/// the commit). A build without one keeps no cache: the version alone does not tell two
/// builds of other code apart.
pub fn build_id() -> Option<&'static str> {
    build_id_of(option_env!("OPENECRAFT_BUILD_ID"))
}

/// The build ID `raw` the build was given: none when empty.
fn build_id_of(raw: Option<&'static str>) -> Option<&'static str> {
    raw.filter(|id| !id.trim().is_empty())
}

/// Who a cache is for: the key of its hash, from a secret of the user, and the build.
#[derive(Clone)]
pub struct Context {
    key: [u8; 32],
    build: String,
}

impl fmt::Debug for Context {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Context").field("build", &self.build).finish_non_exhaustive()
    }
}

impl Context {
    /// The context of the user with `secret` and the build `build`.
    pub fn new(secret: &[u8], build: &str) -> Context {
        Context { key: blake3::derive_key(KEY_CONTEXT, secret), build: build.to_string() }
    }

    /// The context of the build `build` and the user of the computer's record
    /// (`working_copy::Installed::secret`); none without a build ID or a kept record
    /// (`layout::CacheFor::Installed`). Takes the record: never call it while the record is
    /// held (`working_copy::with_installed`).
    pub(crate) fn installed_as(build: Option<&str>) -> Option<Context> {
        let build = build?;
        let secret = working_copy::with_installed(|record| record.secret().map(str::to_string)).flatten()?;
        Some(Context::new(secret.as_bytes(), build))
    }

    /// The cache file of this context in a project folder, `.cache/open-<key>.bin`, named by
    /// a hash of its key.
    pub fn file(&self) -> String {
        format!("{DIR}/open-{}.bin", &blake3::hash(&self.key).to_hex()[..8])
    }
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Header {
    format: u32,
    version: String,
    build: String,
    layout: u32,
    folder_layout: u32,
    model_format: u32,
    codec: Codec,
    folder: String,
    parts: Vec<(String, u64)>,
}

/// The files of the folder the sections came from.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Files {
    /// The stamps of the files read, by path in the folder (`documents/` by name: no hash).
    pub stamps: Table,
    /// Their SHA-256 hashes, for the record of the builds before BLAKE3.
    pub sha256: BTreeMap<String, String>,
    /// The embedded files the sections name (`files/<hash>.<ext>`).
    pub documents: BTreeSet<String>,
    /// What the graphics files of the pages hold, by page (plan 3.27 PR 11): an open that
    /// keeps the drawings on disk takes it for a file of the same hash instead of reading it.
    /// None in a cache of a build before: the files are read.
    #[serde(default)]
    pub drawings: BTreeMap<u64, Drawn>,
}

/// What a page on disk needs of its graphics file without reading it (plan 3.27 / 3.3,
/// section 6 and PR 11): the file's hash, its [`Summary`] (the drawn IDs, counts and layers)
/// and the embedded files it names (`files/<hash>.<ext>`), whose presence the open checks.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Drawn {
    pub hash: String,
    pub summary: Summary,
    pub embedded: BTreeSet<String>,
}

impl Drawn {
    /// The record of the graphics file `content` of the hash `hash`; a file that cannot be read
    /// has a [`Summary::unread`].
    pub fn of(hash: String, content: &[u8]) -> Drawn {
        let summary = graphics::summary(content).unwrap_or_else(|_| Summary::unread());
        Drawn { hash, summary, embedded: storage::named_embedded(content) }
    }

    /// The records of the graphics files `drawn` (by page: hash and content), on all threads.
    pub fn all_of(drawn: BTreeMap<u64, (String, Vec<u8>)>) -> BTreeMap<u64, Drawn> {
        let list: Vec<(u64, (String, Vec<u8>))> = drawn.into_iter().collect();
        let records = crate::parallel::par_map(&list, |(_, (hash, content))| Drawn::of(hash.clone(), content));
        list.iter().map(|(id, _)| *id).zip(records).collect()
    }
}

/// The project of a cache ([`Cached::project`]).
pub struct Decoded {
    pub project: Project,
    /// The embedded files read (`documents/<name>`).
    pub named: BTreeSet<String>,
    /// The drawings not joined, by page ([`Drawn`]).
    pub drawn: BTreeMap<u64, Drawn>,
}

/// A cache read and checked: its header fits this build, the folder and the user.
pub struct Cached {
    pub files: Files,
    codec: Codec,
    bytes: Vec<u8>,
    /// The sections: name and place in `bytes`.
    sections: Vec<(String, std::ops::Range<usize>)>,
    /// The open-time indexes (`storage::indexes`): name and place in `bytes`.
    indexes: Vec<(String, std::ops::Range<usize>)>,
}

/// The canonical path of the folder `dir`, as the header names it.
fn folder_name(fs: &dyn FileSystem, dir: &Path) -> String {
    fs.canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf()).display().to_string()
}

/// Reads the cache of the folder `dir` of the folder layout `folder_layout`; the error says
/// why it does not fit (a miss, never shown).
pub fn read(fs: &dyn FileSystem, dir: &Path, ctx: &Context, folder_layout: u32) -> Result<Cached, String> {
    let bytes = fs.read(&dir.join(ctx.file())).map_err(|e| e.to_string())?;
    let start = MAGIC.len() + HASH_LEN;
    if bytes.len() < start + 4 || !bytes.starts_with(MAGIC) {
        return Err("no open cache".into());
    }
    if blake3::keyed_hash(&ctx.key, &bytes[start..]).as_bytes() != &bytes[MAGIC.len()..start] {
        return Err("the hash does not match".into());
    }
    let len = u32::from_le_bytes(bytes[start..start + 4].try_into().unwrap_or_default()) as usize;
    let at = start + 4;
    let header: Header = bytes.get(at..at + len).ok_or("cut short").and_then(|h| serde_json::from_slice(h).map_err(|_| "no header"))?;
    let expected = Header { parts: header.parts.clone(), codec: header.codec, ..header_of(fs, dir, ctx, folder_layout) };
    if header != expected {
        return Err(format!("written for another build, layout or folder: {header:?}"));
    }
    let mut parts = Vec::new();
    let mut from = at + len;
    for (name, len) in &header.parts {
        let to = usize::try_from(*len).ok().and_then(|len| from.checked_add(len)).filter(|to| *to <= bytes.len()).ok_or("cut short")?;
        parts.push((name.clone(), from..to));
        from = to;
    }
    if from != bytes.len() {
        return Err("longer than its parts".into());
    }
    let mut parts = parts.into_iter();
    let files = match parts.next() {
        Some((name, range)) if name == FILES_PART => header.codec.decode::<Files>(&bytes[range])?,
        _ => return Err("no files".into()),
    };
    let (indexes, sections) = parts.partition(|(name, _)| name.starts_with(indexes::PREFIX));
    Ok(Cached { files, codec: header.codec, bytes, sections, indexes })
}

/// The header of a cache of the folder `dir` written now, without its parts.
fn header_of(fs: &dyn FileSystem, dir: &Path, ctx: &Context, folder_layout: u32) -> Header {
    Header {
        format: FORMAT,
        version: env!("CARGO_PKG_VERSION").into(),
        build: ctx.build.clone(),
        layout: storage::LAYOUT,
        folder_layout,
        model_format: MODEL_FORMAT,
        codec: CODEC,
        folder: folder_name(fs, dir),
        parts: Vec::new(),
    }
}

impl Cached {
    /// The project of the sections with the graphics files of its pages and the embedded
    /// files it names, read from the folder `dir`: a graphics file must hold the hash of its
    /// stamp. An embedded file that is not there is left out (`sections::decode` fails for
    /// one the project needs). Also gives the embedded files read (`documents/<name>`).
    /// `on_disk`: the drawings are given back (by page: [`Drawn`]) instead of joined, for pages
    /// kept on disk (plan 3.27, section 6); a graphics file the cache knows at the hash of its
    /// stamp ([`Files::drawings`]) is not read at all (PR 11), only the presence of the embedded
    /// files it names is checked. What normalising the project derives is taken from its index
    /// when the cache has one (`storage::indexes::NORMALISED`).
    pub fn project(&self, fs: &dyn FileSystem, dir: &Path, on_disk: bool) -> Result<Decoded, String> {
        let normalised = indexes::find(&self.indexes().collect::<Vec<_>>(), &indexes::NORMALISED);
        self.project_with(fs, dir, &self.sections().collect::<Vec<_>>(), &self.files.stamps, &self.files.documents, on_disk, normalised)
    }

    /// The sections of this cache, by name, in their order: [`sections::REST`], then the pages.
    pub fn sections(&self) -> impl Iterator<Item = (&str, &[u8])> {
        self.sections.iter().map(|(name, range)| (name.as_str(), &self.bytes[range.clone()]))
    }

    /// The open-time indexes of this cache, by the names of their parts (`storage::indexes`).
    pub fn indexes(&self) -> impl Iterator<Item = (&str, &[u8])> {
        self.indexes.iter().map(|(name, range)| (name.as_str(), &self.bytes[range.clone()]))
    }

    /// The codec of the sections.
    pub fn codec(&self) -> Codec {
        self.codec
    }

    /// [`Cached::project`] of the sections `sections` (in the codec of this cache), the
    /// graphics files holding the hashes of the stamps `stamps`, the sections naming the
    /// embedded files `documents`: those of the cache with the files changed since applied
    /// (plan 3.27, section 3). The project is normalised: changed files feed every index.
    /// `on_disk` as for [`Cached::project`].
    pub fn project_of(&self, fs: &dyn FileSystem, dir: &Path, sections: &[(&str, &[u8])], stamps: &Table, documents: &BTreeSet<String>, on_disk: bool) -> Result<Decoded, String> {
        self.project_with(fs, dir, sections, stamps, documents, on_disk, None)
    }

    /// [`Cached::project_of`], normalised unless the index `normalised` fits.
    #[allow(clippy::too_many_arguments)]
    fn project_with(&self, fs: &dyn FileSystem, dir: &Path, sections: &[(&str, &[u8])], stamps: &Table, documents: &BTreeSet<String>, on_disk: bool, normalised: Option<&[u8]>) -> Result<Decoded, String> {
        let drawn: Vec<(String, String)> = sections
            .iter()
            .filter(|(name, _)| *name != sections::REST)
            .filter_map(|(name, _)| Some((name.to_string(), graphics::path(sections::page_id(name)?))))
            .filter(|(_, file)| stamps.contains_key(file))
            .collect();
        // The drawings the cache knows as their files are now (pages on disk only).
        let mut apart: BTreeMap<u64, Drawn> = BTreeMap::new();
        if on_disk {
            for (section, file) in &drawn {
                let Some(id) = sections::page_id(section) else { continue };
                let known = self.files.drawings.get(&id).filter(|known| !known.summary.unread && stamps.get(file).is_some_and(|stamp| stamp.hash == known.hash));
                if let Some(known) = known {
                    apart.insert(id, known.clone());
                }
            }
        }
        let unknown: Vec<&(String, String)> = drawn.iter().filter(|(section, _)| sections::page_id(section).is_none_or(|id| !apart.contains_key(&id))).collect();
        let read = crate::phases::time("graphics", || {
            crate::parallel::par_map(&unknown, |(page, file)| -> Result<(String, Vec<u8>), String> {
                let content = fs.read(&dir.join(file)).map_err(|e| e.to_string())?;
                if stamps.get(file).is_none_or(|stamp| stamp.hash != stamps::hash(&content)) {
                    return Err(format!("{file} changed"));
                }
                Ok((page.clone(), content))
            })
        });
        let mut drawn: BTreeMap<String, Vec<u8>> = read.into_iter().collect::<Result<_, _>>()?;
        if on_disk {
            let mut read = BTreeMap::new();
            for (section, content) in std::mem::take(&mut drawn) {
                let Some(id) = sections::page_id(&section) else { continue };
                // A field this version does not know is kept by the read of the files only
                // (`graphics::join_into`), as when the drawings are joined (`graphics::read_into`).
                if graphics::unknown_fields(&content) {
                    return Err(format!("{section}: a drawing with other fields"));
                }
                let hash = stamps.get(&graphics::path(id)).map(|stamp| stamp.hash.clone()).unwrap_or_default();
                read.insert(id, (hash, content));
            }
            apart.extend(Drawn::all_of(read));
            // The embedded files of the drawings are read with them; one gone is a miss, as when
            // the drawings are joined.
            let gone = apart.values().flat_map(|drawn| &drawn.embedded).find(|path| {
                let name = path.strip_prefix(storage::EMBEDDED).unwrap_or(path);
                !storage::is_embedded_name(name) || !fs.is_file(&dir.join(super::layout::DOCUMENTS).join(name))
            });
            if let Some(path) = gone {
                return Err(format!("{path} gone or named otherwise"));
            }
        }
        let mut named: BTreeSet<String> = documents.clone();
        for content in drawn.values() {
            named.extend(storage::named_embedded(content));
        }
        named.retain(|path| path.strip_prefix(storage::EMBEDDED).is_some_and(storage::is_embedded_name));
        let mut documents = BTreeMap::new();
        for path in &named {
            let name = path.strip_prefix(storage::EMBEDDED).unwrap_or(path);
            if let Ok(content) = fs.read(&dir.join(super::layout::DOCUMENTS).join(name)) {
                documents.insert(path.clone(), content);
            }
        }
        let mut project = sections::decode_resolved(sections, self.codec, &drawn, &documents)?;
        if !normalised.is_some_and(|index| crate::phases::time("indexes", || indexes::Normalised::take(index, &mut project))) {
            project.normalize();
        }
        let named = documents.keys().map(|path| path.strip_prefix(storage::EMBEDDED).unwrap_or(path).to_string()).collect();
        Ok(Decoded { project, named, drawn: apart })
    }

    /// Writes this cache again with the files `files` (stamps taken anew, the same hashes) and
    /// the same sections and indexes; `stop` as for [`write`].
    pub fn restamp(&self, fs: &dyn FileSystem, dir: &Path, ctx: &Context, folder_layout: u32, files: Files, stop: &dyn Fn() -> bool) -> Result<(), String> {
        let files = Files { documents: self.files.documents.clone(), ..files };
        write_parts(fs, dir, ctx, folder_layout, self.codec, &files, &self.sections().chain(self.indexes()).collect::<Vec<_>>(), stop)
    }
}

/// Writes the cache of the sections `encoded` (in [`CODEC`]) of the files `files` of the folder
/// `dir` (stamps and SHA-256 hashes; the embedded files are added), through a temporary file
/// and a rename. Returns whether it was written: not when a section names an embedded file
/// that is not among the files. The open-time indexes `built` (`storage::indexes::build` of
/// the project the sections encode, none for sections of the files as they stand) are
/// written after the sections. Once `stop` says so (checked before every section and
/// before the rename), the write ends with [`STOPPED`] and the cache before stays.
#[allow(clippy::too_many_arguments)]
pub fn write(fs: &dyn FileSystem, dir: &Path, ctx: &Context, folder_layout: u32, encoded: sections::Encoded, built: Vec<(String, Vec<u8>)>, files: Files, stop: &dyn Fn() -> bool) -> Result<bool, String> {
    // A document the folder does not hold under the name of the section: the cache would
    // look for it.
    let read = |path: &String| path.strip_prefix(storage::EMBEDDED).is_some_and(|name| files.stamps.contains_key(&format!("{}/{name}", super::layout::DOCUMENTS)));
    if !encoded.documents.iter().all(read) {
        return Ok(false);
    }
    let files = Files { documents: encoded.documents, ..files };
    let parts: Vec<(&str, &[u8])> = encoded.sections.iter().chain(&built).map(|(name, bytes)| (name.as_str(), bytes.as_slice())).collect();
    write_parts(fs, dir, ctx, folder_layout, CODEC, &files, &parts, stop)?;
    Ok(true)
}

/// Writes the cache of the files `files` and the sections `sections` in `codec`: this one
/// with the files changed since applied (plan 3.27, section 3), followed by the indexes none of
/// them feeds (`storage::indexes::kept`); the others are derived again at each open until the
/// cache is written whole. `stop` as for [`write`].
#[allow(clippy::too_many_arguments)]
pub fn write_sections(fs: &dyn FileSystem, dir: &Path, ctx: &Context, folder_layout: u32, codec: Codec, files: &Files, sections: &[(String, Vec<u8>)], stop: &dyn Fn() -> bool) -> Result<(), String> {
    let sections: Vec<(&str, &[u8])> = sections.iter().map(|(name, bytes)| (name.as_str(), bytes.as_slice())).collect();
    write_parts(fs, dir, ctx, folder_layout, codec, files, &sections, stop)
}

/// Writes the cache of the files `files` and the sections `sections` in `codec`.
#[allow(clippy::too_many_arguments)]
fn write_parts(fs: &dyn FileSystem, dir: &Path, ctx: &Context, folder_layout: u32, codec: Codec, files: &Files, sections: &[(&str, &[u8])], stop: &dyn Fn() -> bool) -> Result<(), String> {
    let files = codec.encode(files)?;
    let mut parts: Vec<(&str, &[u8])> = vec![(FILES_PART, &files)];
    parts.extend_from_slice(sections);
    let header = Header { codec, parts: parts.iter().map(|(name, bytes)| (name.to_string(), bytes.len() as u64)).collect(), ..header_of(fs, dir, ctx, folder_layout) };
    let header = serde_json::to_vec(&header).map_err(|e| e.to_string())?;
    let len = u32::try_from(header.len()).map_err(|e| e.to_string())?.to_le_bytes();
    // The hash of everything after it, taken before the first byte is written.
    let mut hash = blake3::Hasher::new_keyed(&ctx.key);
    hash.update(&len);
    hash.update(&header);
    for (_, bytes) in &parts {
        hash.update(bytes);
    }
    let mut head = Vec::with_capacity(MAGIC.len() + HASH_LEN + len.len() + header.len());
    head.extend_from_slice(MAGIC);
    head.extend_from_slice(hash.finalize().as_bytes());
    head.extend_from_slice(&len);
    head.extend_from_slice(&header);
    if stop() {
        return Err(STOPPED.into());
    }
    make_dir(fs, dir)?;
    let ignore = Path::new(DIR).join(".gitignore");
    if !fs.is_file(&dir.join(&ignore)) {
        put(fs, dir, &ignore, &[IGNORE_ALL], &|| false)?;
    }
    let mut chunks = vec![head.as_slice()];
    chunks.extend(parts.iter().map(|(_, bytes)| *bytes));
    put(fs, dir, Path::new(&ctx.file()), &chunks, stop)?;
    prune(fs, dir, &ctx.file());
    Ok(())
}

/// The error of a write of the cache that stopped: it was cancelled, or a newer write of the
/// folder was handed out. The cache before stays as it was.
pub const STOPPED: &str = "stopped: cancelled, or a newer write of the folder";

/// A folder of a file system, as the caches of the process key it.
type Key = (u64, PathBuf);

/// The newest write handed out for each folder ([`Write::new`]): an older one stops.
static LATEST: Mutex<BTreeMap<Key, u64>> = Mutex::new(BTreeMap::new());
/// The number of the last write handed out.
static GENERATION: AtomicU64 = AtomicU64::new(0);
/// Held from the last check of a write to its rename, so that a write that stopped never
/// renames over a newer one.
static RENAME: Mutex<()> = Mutex::new(());

/// What a write does: given the question whether to stop, whether it wrote the cache.
pub(crate) type Work = Box<dyn FnOnce(&dyn Fn() -> bool) -> Result<bool, String> + Send>;

/// A write of the open cache of a folder, handed out by an open or save with what the files
/// held then, to run now or later on another thread ([`submit`]).
pub struct Write {
    key: Key,
    generation: u64,
    work: Work,
}

impl fmt::Debug for Write {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Write").field("folder", &self.key.1).field("generation", &self.generation).finish_non_exhaustive()
    }
}

impl Write {
    /// The write `work` of the cache of the folder `dir`: the newest of the folder, so that
    /// the writes handed out before stop.
    pub(crate) fn new(fs: &dyn FileSystem, dir: &Path, work: impl FnOnce(&dyn Fn() -> bool) -> Result<bool, String> + Send + 'static) -> Write {
        let key = (fs.id(), dir.to_path_buf());
        let generation = GENERATION.fetch_add(1, Ordering::Relaxed) + 1;
        if let Ok(mut latest) = LATEST.lock() {
            latest.insert(key.clone(), generation);
        }
        Write { key, generation, work: Box::new(work) }
    }

    /// The folder whose cache this writes.
    pub fn folder(&self) -> &Path {
        &self.key.1
    }

    /// Writes the cache; stops (with [`STOPPED`]) once `cancelled` says so or a newer write
    /// of the folder was handed out. Whether the cache was written.
    pub fn run(self, cancelled: &dyn Fn() -> bool) -> Result<bool, String> {
        let Write { key, generation, work } = self;
        let newer = || LATEST.lock().ok().and_then(|latest| latest.get(&key).copied()).is_some_and(|newest| newest != generation);
        work(&|| cancelled() || newer())
    }
}

/// Where the writes of the open cache run.
#[derive(Clone)]
pub struct Writer(Arc<Mode>);

enum Mode {
    /// A job of the runner per folder; a newer write of a folder cancels the older one.
    Jobs(Runner, Mutex<Slots<Key, Result<bool, String>>>),
    /// Kept until the caller takes them ([`Writer::take_held`]).
    Held(Mutex<Vec<Write>>),
    /// At once, on the thread that hands the write over.
    Inline,
    /// Kept without a number of their own, to run inside another write ([`Writer::within`]).
    Within(Mutex<Vec<Work>>),
}

impl fmt::Debug for Writer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match &*self.0 {
            Mode::Jobs(..) => "Writer::Jobs",
            Mode::Held(_) => "Writer::Held",
            Mode::Inline => "Writer::Inline",
            Mode::Within(_) => "Writer::Within",
        })
    }
}

impl Writer {
    /// Writes as jobs of `runner` (the editor's: on another thread).
    pub fn jobs(runner: Runner) -> Writer {
        Writer(Arc::new(Mode::Jobs(runner, Mutex::new(Slots::default()))))
    }

    /// Writes at once, on the thread that hands the write over, as without a writer.
    pub fn inline() -> Writer {
        Writer(Arc::new(Mode::Inline))
    }

    /// Keeps the writes for the caller (tests): [`Writer::take_held`].
    pub fn held() -> Writer {
        Writer(Arc::new(Mode::Held(Mutex::new(Vec::new()))))
    }

    /// The writes kept by a [`Writer::held`], in the order they were handed over.
    pub fn take_held(&self) -> Vec<Write> {
        match &*self.0 {
            Mode::Held(held) => held.lock().map(|mut held| std::mem::take(&mut *held)).unwrap_or_default(),
            Mode::Jobs(..) | Mode::Inline | Mode::Within(_) => Vec::new(),
        }
    }

    /// Whether a write handed over is not over yet.
    pub fn busy(&self) -> bool {
        match &*self.0 {
            Mode::Jobs(_, slots) => slots.lock().is_ok_and(|mut slots| {
                slots.finished();
                !slots.is_empty()
            }),
            Mode::Held(held) => held.lock().is_ok_and(|held| !held.is_empty()),
            Mode::Within(kept) => kept.lock().is_ok_and(|kept| !kept.is_empty()),
            Mode::Inline => false,
        }
    }

    /// Hands `write` over; its result when it ran at once.
    fn submit(&self, write: Write) -> Option<Result<bool, String>> {
        match &*self.0 {
            Mode::Jobs(runner, slots) => {
                if let Ok(mut slots) = slots.lock() {
                    slots.finished();
                    let key = write.key.clone();
                    slots.start(runner, key, "open cache", move |job| write.run(&|| job.cancelled()));
                }
                None
            }
            Mode::Held(held) => {
                if let Ok(mut held) = held.lock() {
                    held.push(write);
                }
                None
            }
            Mode::Inline | Mode::Within(_) => Some(write.run(&|| false)),
        }
    }

    /// Keeps the works handed over for [`Writer::run_kept`], without a [`Write`] of their own:
    /// for the writes of a read that is itself part of a write (a refresh of the cache), so
    /// that they run under its number and with its question whether to stop, and a newer
    /// write of the folder handed out meanwhile still wins.
    pub(crate) fn within() -> Writer {
        Writer(Arc::new(Mode::Within(Mutex::new(Vec::new()))))
    }

    /// Keeps `work` when this is a [`Writer::within`]; otherwise gives it back.
    pub(crate) fn keep(&self, work: Work) -> Option<Work> {
        match &*self.0 {
            Mode::Within(kept) => {
                if let Ok(mut kept) = kept.lock() {
                    kept.push(work);
                }
                None
            }
            Mode::Jobs(..) | Mode::Held(_) | Mode::Inline => Some(work),
        }
    }

    /// Runs the works a [`Writer::within`] kept, in their order, with `stop`: the result of
    /// the last (none kept: nothing written).
    pub(crate) fn run_kept(&self, stop: &dyn Fn() -> bool) -> Result<bool, String> {
        let Mode::Within(kept) = &*self.0 else { return Ok(false) };
        let works = kept.lock().map(|mut kept| std::mem::take(&mut *kept)).unwrap_or_default();
        let mut last = Ok(false);
        for work in works {
            last = work(stop);
        }
        last
    }
}

/// The writer of the process: none writes at once.
static BACKGROUND: Mutex<Option<Writer>> = Mutex::new(None);

/// Has `writer` write the open caches of the process (the editor: its jobs, beside the
/// window); none writes each on the thread of the open or save that hands it over.
pub fn write_in_background(writer: Option<Writer>) {
    if let Ok(mut background) = BACKGROUND.lock() {
        *background = writer;
    }
}

/// Hands `write` to the writer of the process ([`write_in_background`]); without one it
/// runs at once, and its result is given.
pub fn submit(write: Write) -> Option<Result<bool, String>> {
    submit_to(None, write)
}

/// The writer of the process ([`write_in_background`]): the close waits a moment for the
/// writes it still runs ([`Writer::busy`]).
pub fn background_writer() -> Option<Writer> {
    BACKGROUND.lock().ok().and_then(|background| background.clone())
}

/// Whether the process has a writer of its own ([`write_in_background`]).
pub fn writes_in_background() -> bool {
    BACKGROUND.lock().is_ok_and(|background| background.is_some())
}

/// [`submit`] to `writer` when there is one.
pub fn submit_to(writer: Option<&Writer>, write: Write) -> Option<Result<bool, String>> {
    match writer.cloned().or_else(|| BACKGROUND.lock().ok().and_then(|b| b.clone())) {
        Some(writer) => writer.submit(write),
        None => Some(write.run(&|| false)),
    }
}

/// Removes the files of `.cache/` in the folder `dir` beside `own`, the cache just written,
/// that were not written for [`PRUNE_AFTER`]: the caches of other keys and the temporary
/// files of writes that failed. The age is measured by the time of `own`, a time of the
/// file system, never the clock.
fn prune(fs: &dyn FileSystem, dir: &Path, own: &str) {
    let Some(edge) = fs.stat(&dir.join(own)).ok().and_then(|s| s.modified).and_then(|now| now.checked_sub(PRUNE_AFTER)) else { return };
    let own = Path::new(own).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    for entry in fs.list(&dir.join(DIR)).unwrap_or_default() {
        let kept = (entry.name.starts_with("open-") && entry.name.ends_with(".bin")) || entry.name.ends_with(".tmp");
        if kept && entry.name != own && !entry.stat.is_dir && entry.stat.modified.is_some_and(|time| time < edge) {
            let _ = fs.remove_file(&entry.path);
        }
    }
}

/// Makes `.cache/` in the folder `dir` unless it is there; whether it was made. A `.cache`
/// that is a link is refused: the cache never writes through a link the folder holds.
fn make_dir(fs: &dyn FileSystem, dir: &Path) -> Result<bool, String> {
    let cache = dir.join(DIR);
    if fs.link_target(&cache).is_some() {
        return Err(format!("{} is a link", cache.display()));
    }
    if fs.is_dir(&cache) {
        return Ok(false);
    }
    fs.create_dir_all(&cache).map_err(|e| e.to_string())?;
    Ok(true)
}

/// Writes the file `rel` of the folder `dir` through a temporary file of this write, made
/// anew (`create_new`: never through a link at its name; another program writing the same
/// file has its own), and a rename, which replaces a link at `rel` instead of writing
/// through it. The content is `chunks` one after the other, appended to the temporary file
/// in pieces of at least [`PIECE`] bytes; before each chunk and before the rename `stop` is
/// asked, and once it says so the temporary file is removed and the write ends with
/// [`STOPPED`].
fn put(fs: &dyn FileSystem, dir: &Path, rel: &Path, chunks: &[&[u8]], stop: &dyn Fn() -> bool) -> Result<(), String> {
    let path = dir.join(rel);
    let mut tmp = path.clone().into_os_string();
    tmp.push(format!(".{:016x}.tmp", fs.nonce()));
    let tmp = PathBuf::from(tmp);
    let failed = |e: String| {
        let _ = fs.remove_file(&tmp);
        e
    };
    let mut made = false;
    let mut piece: Vec<u8> = Vec::new();
    for (at, chunk) in chunks.iter().enumerate() {
        if stop() {
            return Err(failed(STOPPED.into()));
        }
        piece.extend_from_slice(chunk);
        if piece.len() >= PIECE || at + 1 == chunks.len() {
            let written = if made { fs.append(&tmp, &piece) } else { fs.create_new(&tmp, &piece) };
            written.map_err(|e| failed(e.to_string()))?;
            made = true;
            piece.clear();
        }
    }
    if !made {
        fs.create_new(&tmp, &[]).map_err(|e| failed(e.to_string()))?;
    }
    let _renaming = RENAME.lock();
    if stop() {
        return Err(failed(STOPPED.into()));
    }
    fs.rename(&tmp, &path).map_err(|e| failed(e.to_string()))
}

/// The bytes [`put`] collects before it appends them to its temporary file.
/// In the tests every chunk is a piece, so that a write can stop between them.
const PIECE: usize = if cfg!(test) { 1 } else { 1 << 20 };

/// The time of the file system now in the folder `dir` (`stamps::now` in `.cache/`, which
/// git ignores): taken before the files are listed (an open) or after they were written (a
/// save) for the stamps of a cache. Also says whether `.cache/` was made for it: an open or
/// save that then writes no cache removes it again ([`unmake`]).
pub fn clock(fs: &dyn FileSystem, dir: &Path) -> Option<(SystemTime, bool)> {
    let made = make_dir(fs, dir).ok()?;
    let now = stamps::now(fs, &dir.join(DIR));
    if now.is_none() && made {
        unmake(fs, dir);
    }
    Some((now?, made))
}

/// Removes `.cache/` of the folder `dir` when it is empty: [`clock`] made it, and no cache
/// was written.
pub fn unmake(fs: &dyn FileSystem, dir: &Path) {
    let _ = fs.remove_dir(&dir.join(DIR));
}

/// Whether what the cache does is logged: `OPENECRAFT_CACHE_LOG` is set.
pub fn logging() -> bool {
    std::env::var_os("OPENECRAFT_CACHE_LOG").is_some()
}

/// Says what the cache did when `OPENECRAFT_CACHE_LOG` is set (on the error output), with
/// the phases of each open (`crate::phases`).
pub fn log(dir: &Path, what: &str) {
    if logging() {
        eprintln!("open cache of {}: {what}", dir.display());
    }
}

#[cfg(test)]
mod tests;
