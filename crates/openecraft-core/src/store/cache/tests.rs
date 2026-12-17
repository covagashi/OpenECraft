use super::*;
use crate::document::Document;
use crate::fsys::{Entry, Fs, MemoryFs, Stat};
use crate::model::{Page, PageKind, Shape};
use crate::sample::{demo_project, EXAMPLES};
use crate::store::layout::{with_open_cache, CacheFor, Opened, ProjectFolder, FOLDER_LAYOUT, OPENED_BUILD};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// A change of a cache, by what it changes.
type Change<T> = (&'static str, fn(&mut T));

fn ctx() -> Context {
    Context::new(b"the user's secret", "test build")
}

const MANIFEST: &str = "/mem/cache/plant/Plant.oecproj";

fn dir() -> &'static Path {
    Path::new(MANIFEST).parent().unwrap()
}

fn cache_path() -> PathBuf {
    dir().join(ctx().file())
}

/// A folder of `prj` on its own file system at `manifest`, read with the cache of [`ctx`].
fn folder_at(fs: &Fs, manifest: &str, prj: &Project) -> ProjectFolder {
    let mut folder = ProjectFolder::create_at_in(fs, Path::new(manifest), prj).unwrap();
    folder.cache = CacheFor::Given(ctx());
    folder
}

/// `folder` read with the cache of `cache`.
fn with_cache(folder: &ProjectFolder, cache: Option<Context>) -> ProjectFolder {
    let mut folder = folder.clone();
    folder.cache = cache.map_or(CacheFor::None, CacheFor::Given);
    folder
}

/// A file system in memory that records the files read, the folders listed and the times
/// taken, refuses to remove the files whose path ends with `refused`, gives the file whose
/// path ends with `future` a change time in the future, and before the next time is taken
/// in a folder (`stamps::CLOCK`) does what `before_clock` says.
#[derive(Debug, Default)]
struct Watched {
    inner: Arc<MemoryFs>,
    reads: Mutex<Vec<PathBuf>>,
    lists: Mutex<Vec<PathBuf>>,
    clocks: Mutex<usize>,
    refused: Mutex<Option<String>>,
    future: Mutex<Option<String>>,
    before_clock: Mutex<Option<Foreign>>,
}

/// Another program replaces `from` by `to` in the file `path`, then `wait` passes.
#[derive(Debug)]
struct Foreign {
    path: PathBuf,
    from: &'static str,
    to: &'static str,
    wait: std::time::Duration,
}

impl Watched {
    fn clock(&self, path: &Path) {
        if !path.ends_with(stamps::CLOCK) {
            return;
        }
        *self.clocks.lock().unwrap() += 1;
        if let Some(foreign) = self.before_clock.lock().unwrap().take() {
            let text = String::from_utf8(self.inner.read(&foreign.path).unwrap()).unwrap();
            assert!(text.contains(foreign.from));
            self.inner.write(&foreign.path, text.replacen(foreign.from, foreign.to, 1).as_bytes()).unwrap();
            self.inner.advance(foreign.wait);
        }
    }
}

impl Watched {
    /// `stat` of the file `path`, dated a day ahead when it is the `future` one.
    fn dated(&self, path: &Path, mut stat: Stat) -> Stat {
        if self.future.lock().unwrap().as_ref().is_some_and(|end| path.to_string_lossy().ends_with(end.as_str())) {
            stat.modified = stat.modified.map(|time| time + std::time::Duration::from_secs(86_400));
        }
        stat
    }
}

impl FileSystem for Watched {
    fn read(&self, path: &Path) -> std::io::Result<Vec<u8>> {
        self.reads.lock().unwrap().push(path.to_path_buf());
        self.inner.read(path)
    }
    fn write(&self, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        self.clock(path);
        self.inner.write(path, bytes)
    }
    fn create_new(&self, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        self.clock(path);
        self.inner.create_new(path, bytes)
    }
    fn rename(&self, from: &Path, to: &Path) -> std::io::Result<()> {
        self.inner.rename(from, to)
    }
    fn remove_file(&self, path: &Path) -> std::io::Result<()> {
        if self.refused.lock().unwrap().as_ref().is_some_and(|end| path.to_string_lossy().ends_with(end.as_str())) {
            return Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "refused"));
        }
        self.inner.remove_file(path)
    }
    fn remove_dir(&self, path: &Path) -> std::io::Result<()> {
        self.inner.remove_dir(path)
    }
    fn create_dir_all(&self, path: &Path) -> std::io::Result<()> {
        self.inner.create_dir_all(path)
    }
    fn list(&self, dir: &Path) -> std::io::Result<Vec<Entry>> {
        self.lists.lock().unwrap().push(dir.to_path_buf());
        let mut entries = self.inner.list(dir)?;
        for entry in &mut entries {
            entry.stat = self.dated(&entry.path, entry.stat);
        }
        Ok(entries)
    }
    fn stat(&self, path: &Path) -> std::io::Result<Stat> {
        self.inner.stat(path).map(|stat| self.dated(path, stat))
    }
    fn flush(&self, path: &Path) -> std::io::Result<()> {
        self.inner.flush(path)
    }
    fn canonicalize(&self, path: &Path) -> std::io::Result<PathBuf> {
        self.inner.canonicalize(path)
    }
    fn link_target(&self, path: &Path) -> Option<PathBuf> {
        self.inner.link_target(path)
    }
    fn id(&self) -> u64 {
        self.inner.id()
    }
}

/// The project of the folder from its files, without a cache.
fn from_files(folder: &ProjectFolder) -> Project {
    with_cache(folder, None).peek().unwrap().project
}

/// The open of `folder` with its cache does what the open from its files does, and does
/// not take the project from the cache.
fn same_as_files(folder: &ProjectFolder) {
    let files = with_cache(folder, None).peek();
    match folder.open_project(true) {
        Ok((loaded, opened)) => {
            assert!(matches!(opened, Opened::Files | Opened::Written), "{opened:?}");
            assert!(loaded.project == files.unwrap().project);
        }
        Err(e) => assert_eq!(Err(e), files.map(|_| ())),
    }
}

fn with_document() -> Project {
    let mut prj = demo_project();
    let id = prj.new_id();
    let mut doc = Page::new(id, "8", "Data sheet", PageKind::Document);
    *doc.graphics_mut().document_mut() = Some(Document::new("sheet.pdf", b"%PDF-1.4 test"));
    prj.pages.push(doc);
    prj
}

/// The demo without definition points and with a plot frame of the standard IEC in front of
/// General: file format 9.
fn with_standards() -> Project {
    let mut prj = demo_project();
    prj.pages.iter_mut().for_each(|pg| pg.conn_defs.clear());
    let frame = crate::frame::PlotFrame { name: "Client".into(), ..Default::default() };
    prj.standards.libraries.entry("iec".into()).or_default().plot_frame.push(frame);
    prj.standards.order = vec!["iec".into()];
    prj.format = prj.file_format();
    prj
}

#[test]
fn the_project_of_the_cache_is_the_project_of_the_files() {
    let projects = [demo_project(), with_document(), with_standards()].into_iter().chain(EXAMPLES.iter().map(|e| (e.build)()));
    for prj in projects {
        let fs: Fs = MemoryFs::shared();
        let folder = folder_at(&fs, MANIFEST, &prj);
        let files = from_files(&folder);
        let (written, opened) = folder.open_project(true).unwrap();
        assert_eq!(opened, Opened::Written, "{}", prj.info.name);
        assert!(written.project == files, "{}", prj.info.name);
        let (cached, opened) = folder.open_project(true).unwrap();
        assert_eq!(opened, Opened::Cache, "{}", prj.info.name);
        assert!(cached.project == files, "{}: the project of the cache differs from that of the files", prj.info.name);
        assert_eq!((cached.changed, cached.conversion.from, cached.conversion.steps), (written.changed, written.conversion.from, written.conversion.steps));
        assert_eq!(cached.conversion.from, prj.file_format(), "{}: the format of the files", prj.info.name);
        // A save after an open from the cache knows the files: it changes none.
        let saved = folder.save(&cached.project).unwrap();
        assert_eq!((saved.changed, saved.foreign), (0, 0), "{}", prj.info.name);
    }
}

#[test]
fn a_saved_project_opens_from_the_cache_as_from_its_files() {
    let fs: Fs = MemoryFs::shared();
    let folder = folder_at(&fs, MANIFEST, &with_document());
    let mut prj = folder.load().unwrap().project;
    // A working copy keeps the counter of its client out of the files.
    prj.use_client(3);
    let id = prj.new_id();
    prj.pages.push(Page::new(id, "9", "Added", PageKind::Schematic));
    prj.pages[0].name.push_str(" (edited)");
    folder.save(&prj).unwrap();
    let (cached, opened) = folder.open_project(true).unwrap();
    assert_eq!(opened, Opened::Cache);
    assert!(cached.project == from_files(&folder));
}

#[test]
fn a_changed_file_patches_the_cache_and_writes_it_anew() {
    let fs: Fs = MemoryFs::shared();
    let folder = folder_at(&fs, MANIFEST, &demo_project());
    folder.load().unwrap();
    let page = dir().join(format!("pages/{}.json", demo_project().pages[0].id));
    let text = String::from_utf8(fs.read(&page).unwrap()).unwrap().replacen("\"name\": \"", "\"name\": \"Renamed ", 1);
    fs.write(&page, text.as_bytes()).unwrap();
    let (loaded, opened) = folder.open_project(true).unwrap();
    assert_eq!(opened, Opened::Patched);
    assert!(loaded.project.pages[0].name.starts_with("Renamed "));
    let (cached, opened) = folder.open_project(true).unwrap();
    assert_eq!(opened, Opened::Cache);
    assert!(cached.project == from_files(&folder));
    // A page file removed.
    fs.remove_file(&page).unwrap();
    same_as_files(&folder);
}

#[test]
fn a_read_only_open_writes_no_cache_but_reads_one() {
    let fs: Fs = MemoryFs::shared();
    let folder = folder_at(&fs, MANIFEST, &demo_project());
    assert_eq!(folder.open_project(false).unwrap().1, Opened::Files);
    assert!(!fs.exists(&cache_path()) && !fs.exists(&dir().join(DIR)));
    folder.load().unwrap();
    assert_eq!(folder.open_project(false).unwrap().1, Opened::Cache);
}

#[test]
fn a_folder_without_a_context_has_no_cache() {
    let fs: Fs = MemoryFs::shared();
    let folder = with_cache(&folder_at(&fs, MANIFEST, &demo_project()), None);
    assert_eq!(folder.open_project(true).unwrap().1, Opened::Files);
    folder.save(&demo_project()).unwrap();
    assert!(!fs.exists(&cache_path()));
}

/// Writes the cache file with `body`, keyed as [`ctx`] keys it.
fn rewrite(fs: &Fs, body: &[u8]) {
    let mut out = MAGIC.to_vec();
    out.extend_from_slice(blake3::keyed_hash(&ctx().key, body).as_bytes());
    out.extend_from_slice(body);
    fs.write(&cache_path(), &out).unwrap();
}

/// The body of a cache file of `header` and `parts`.
fn body(header: &Header, parts: &[(String, Vec<u8>)]) -> Vec<u8> {
    let header = serde_json::to_vec(header).unwrap();
    let mut body = (header.len() as u32).to_le_bytes().to_vec();
    body.extend_from_slice(&header);
    for (_, bytes) in parts {
        body.extend_from_slice(bytes);
    }
    body
}

/// Rewrites the cache of the folder with `change` applied to its header, keyed as [`ctx`]
/// keys it: only the header tells it apart.
fn rewrite_header(fs: &Fs, change: impl FnOnce(&mut Header)) {
    let bytes = fs.read(&cache_path()).unwrap();
    let start = MAGIC.len() + HASH_LEN;
    let len = u32::from_le_bytes(bytes[start..start + 4].try_into().unwrap()) as usize;
    let mut header: Header = serde_json::from_slice(&bytes[start + 4..start + 4 + len]).unwrap();
    change(&mut header);
    let rest = bytes[start + 4 + len..].to_vec();
    rewrite(fs, &body(&header, &[(String::new(), rest)]));
}

#[test]
fn a_cache_of_another_version_build_layout_or_folder_is_written_anew() {
    let changes: [Change<Header>; 7] = [
        ("cache format", |h| h.format += 1),
        ("program version", |h| h.version = "0.0.1".into()),
        ("build", |h| h.build = "another build".into()),
        ("split layout", |h| h.layout -= 1),
        ("folder layout", |h| h.folder_layout -= 1),
        ("model format", |h| h.model_format -= 1),
        ("folder", |h| h.folder = "/elsewhere/plant".into()),
    ];
    for (what, change) in changes {
        let fs: Fs = MemoryFs::shared();
        let folder = folder_at(&fs, MANIFEST, &demo_project());
        folder.load().unwrap();
        // Unchanged, the rewritten cache is read.
        rewrite_header(&fs, |_| {});
        assert_eq!(folder.open_project(true).unwrap().1, Opened::Cache, "{what}");
        rewrite_header(&fs, change);
        let (loaded, opened) = folder.open_project(true).unwrap();
        assert_eq!(opened, Opened::Written, "{what}");
        assert!(loaded.project == from_files(&folder), "{what}");
        assert_eq!(folder.open_project(true).unwrap().1, Opened::Cache, "{what}");
    }
}

#[test]
fn the_codec_is_read_from_the_header() {
    let fs: Fs = MemoryFs::shared();
    let folder = folder_at(&fs, MANIFEST, &with_document());
    let mut prj = folder.load().unwrap().project;
    let files = read(&*fs, dir(), &ctx(), FOLDER_LAYOUT).unwrap().files;
    let encoded = sections::encode(&mut prj, Codec::MessagePack).unwrap().unwrap();
    let mut parts = vec![(FILES_PART.to_string(), Codec::MessagePack.encode(&Files { documents: encoded.documents, ..files }).unwrap())];
    parts.extend(encoded.sections);
    let header = Header { codec: Codec::MessagePack, parts: parts.iter().map(|(n, b)| (n.clone(), b.len() as u64)).collect(), ..header_of(&*fs, dir(), &ctx(), FOLDER_LAYOUT) };
    rewrite(&fs, &body(&header, &parts));
    let (loaded, opened) = folder.open_project(true).unwrap();
    assert_eq!(opened, Opened::Cache);
    assert!(loaded.project == from_files(&folder));
}

#[test]
fn a_cache_of_another_user_or_folder_is_written_anew() {
    let fs: Fs = MemoryFs::shared();
    let folder = folder_at(&fs, MANIFEST, &demo_project());
    folder.load().unwrap();
    let theirs = Context::new(b"another user's secret", "test build");
    let other = with_cache(&folder, Some(theirs.clone()));
    assert_eq!(other.open_project(true).unwrap().1, Opened::Written);
    assert_ne!(theirs.file(), ctx().file(), "a cache file each");
    assert_eq!(folder.open_project(true).unwrap().1, Opened::Cache, "the cache of the other user leaves this one's");
    assert_eq!(other.open_project(true).unwrap().1, Opened::Cache);
    // The cache of the other user under this one's name.
    fs.write(&cache_path(), &fs.read(&dir().join(theirs.file())).unwrap()).unwrap();
    assert_eq!(folder.open_project(true).unwrap().1, Opened::Written, "the cache of the other user is none of this one");
    // The folder copied with its cache.
    let copy = Path::new("/mem/copy/plant/Plant.oecproj");
    copy_dir(&fs, dir(), copy.parent().unwrap());
    assert!(fs.exists(&copy.parent().unwrap().join(ctx().file())));
    let copied = with_cache(&ProjectFolder::open_in(&fs, copy).unwrap(), Some(ctx()));
    assert_eq!(copied.open_project(true).unwrap().1, Opened::Written);
    assert_eq!(copied.open_project(true).unwrap().1, Opened::Cache);
}

fn copy_dir(fs: &Fs, from: &Path, to: &Path) {
    fs.create_dir_all(to).unwrap();
    for entry in fs.list(from).unwrap() {
        if entry.stat.is_dir {
            copy_dir(fs, &entry.path, &to.join(&entry.name));
        } else {
            fs.write(&to.join(&entry.name), &fs.read(&entry.path).unwrap()).unwrap();
        }
    }
}

#[test]
fn a_damaged_cache_is_written_anew_without_an_error() {
    let damages: [Change<Vec<u8>>; 4] = [
        ("cut short", |b| b.truncate(b.len() / 2)),
        ("a bit flipped", |b| {
            let at = b.len() * 2 / 3;
            b[at] ^= 0x10;
        }),
        ("empty", Vec::clear),
        ("one byte more", |b| b.push(0)),
    ];
    for (what, damage) in damages {
        let fs: Fs = MemoryFs::shared();
        let folder = folder_at(&fs, MANIFEST, &with_document());
        folder.load().unwrap();
        let mut bytes = fs.read(&cache_path()).unwrap();
        damage(&mut bytes);
        fs.write(&cache_path(), &bytes).unwrap();
        let (loaded, opened) = folder.open_project(true).unwrap();
        assert_eq!(opened, Opened::Written, "{what}");
        assert!(loaded.project == from_files(&folder), "{what}");
        assert_eq!(folder.open_project(true).unwrap().1, Opened::Cache, "{what}");
    }
}

#[test]
fn a_section_that_does_not_decode_is_a_miss() {
    let fs: Fs = MemoryFs::shared();
    let folder = folder_at(&fs, MANIFEST, &demo_project());
    folder.load().unwrap();
    let mut bytes = fs.read(&cache_path()).unwrap();
    // The last page section damaged under a hash that fits: a byte that starts no JSON value
    // (and no MessagePack one).
    let at = read(&*fs, dir(), &ctx(), FOLDER_LAYOUT).unwrap().sections.last().unwrap().1.start;
    bytes[at] = 0xc1;
    rewrite(&fs, &bytes[MAGIC.len() + HASH_LEN..]);
    let (loaded, opened) = folder.open_project(true).unwrap();
    assert_eq!(opened, Opened::Written);
    assert!(loaded.project == from_files(&folder));
}

#[test]
fn a_drawing_changed_patches_the_cache_and_an_embedded_file_gone_is_a_miss() {
    let fs: Fs = MemoryFs::shared();
    let prj = with_document();
    let folder = folder_at(&fs, MANIFEST, &prj);
    folder.load().unwrap();
    // The drawing that names the embedded file, the same content written anew.
    let drawing = dir().join(graphics::path(prj.pages.last().unwrap().id));
    let mut content = fs.read(&drawing).unwrap();
    content.push(b' ');
    fs.write(&drawing, &content).unwrap();
    let (loaded, opened) = folder.open_project(true).unwrap();
    assert_eq!(opened, Opened::Patched);
    assert!(loaded.project == from_files(&folder));
    let document = fs.list(&dir().join("documents")).unwrap().remove(0);
    assert_eq!(folder.open_project(true).unwrap().1, Opened::Cache);
    fs.remove_file(&document.path).unwrap();
    same_as_files(&folder);
}

#[test]
fn an_open_changes_no_file_git_tracks_and_the_cache_ignores_itself() {
    let fs: Fs = MemoryFs::shared();
    let folder = folder_at(&fs, MANIFEST, &demo_project());
    let ignore = dir().join(".gitignore");
    fs.write(&ignore, b"/journal/\n/backup.oecz\n").unwrap();
    assert_eq!(folder.open_project(true).unwrap().1, Opened::Written);
    assert_eq!(fs.read(&ignore).unwrap(), b"/journal/\n/backup.oecz\n");
    assert_eq!(fs.read(&dir().join(DIR).join(".gitignore")).unwrap(), b"*\n");
    // A save adds no line for it either: `.cache/` ignores itself.
    folder.save(&demo_project()).unwrap();
    assert_eq!(fs.read(&ignore).unwrap(), b"/journal/
/backup.oecz
");
    assert_eq!(folder.open_project(true).unwrap().1, Opened::Cache);
}

#[test]
fn an_empty_build_id_is_none() {
    assert_eq!(build_id_of(None), None);
    assert_eq!(build_id_of(Some("")), None);
    assert_eq!(build_id_of(Some("  ")), None);
    assert_eq!(build_id_of(Some("abc")), Some("abc"));
}

#[test]
fn the_key_is_the_users_and_never_printed() {
    assert_ne!(Context::new(b"a", "b").key, Context::new(b"c", "b").key);
    assert!(!format!("{:?}", ctx()).contains("key"), "the key is never printed");
}


#[test]
fn a_name_in_a_drawing_never_reads_outside_the_documents() {
    let watched = Arc::new(Watched::default());
    let fs: Fs = watched.clone();
    let mut prj = demo_project();
    let names = ["file:files/../outside.bin", "file:files//mem/outside.bin", "file:files/..", "file:files/C:outside.bin"];
    for name in names {
        let id = prj.new_id();
        prj.pages[0].graphics_mut().shapes_mut().push(Shape { id, layer: name.into(), ..Default::default() });
    }
    let folder = folder_at(&fs, MANIFEST, &prj);
    fs.write(&dir().join("outside.bin"), b"not of the project").unwrap();
    fs.write(Path::new("/mem/outside.bin"), b"not of the project").unwrap();
    let outside = |reads: &[PathBuf]| reads.iter().filter(|p| p.to_string_lossy().contains("outside") || p.ends_with("..")).cloned().collect::<Vec<_>>();
    for expected in [Opened::Written, Opened::Cache] {
        watched.reads.lock().unwrap().clear();
        let (loaded, opened) = folder.open_project(true).unwrap();
        assert_eq!(opened, expected);
        assert!(loaded.project.pages[0].graphics().shapes().iter().any(|s| s.layer == names[0]), "the text stays as it is");
        assert_eq!(outside(&watched.reads.lock().unwrap()), Vec::<PathBuf>::new(), "{expected:?}");
    }
}

#[test]
fn a_save_leaves_stamps_the_next_opens_find_clean() {
    let fs: Fs = MemoryFs::shared();
    let folder = folder_at(&fs, MANIFEST, &with_document());
    let mut prj = folder.load().unwrap().project;
    prj.pages[0].name.push_str(" (edited)");
    folder.save(&prj).unwrap();
    let saved = read(&*fs, dir(), &ctx(), FOLDER_LAYOUT).unwrap();
    assert!(saved.files.stamps.values().filter(|s| !s.hash.is_empty()).all(|s| s.taken.is_some()), "every file stamped with a time");
    // The clock of the memory file system counts writes (a microsecond each): past the
    // resolution of the times, as a person's next open is.
    for _ in 0..3_000 {
        fs.write(Path::new("/mem/tick"), b"").unwrap();
    }
    // The first open hashes what was written within the resolution of the save's time and
    // keeps the new stamps; from then on the files are clean.
    assert_eq!(folder.open_project(true).unwrap().1, Opened::Cache);
    let first = fs.read(&cache_path()).unwrap();
    assert_eq!(folder.open_project(true).unwrap().1, Opened::Cache);
    assert!(fs.read(&cache_path()).unwrap() == first, "no stamp to take anew: the files are clean");
}

/// The clock of the page of [`a_folder_on_the_mirror_of_the_browser_opens_from_the_cache`],
/// in milliseconds since 1970.
static PAGE_CLOCK: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1_765_000_000_000);

/// Lets `ms` milliseconds pass on the page's clock.
fn pass(ms: u64) {
    PAGE_CLOCK.fetch_add(ms, std::sync::atomic::Ordering::Relaxed);
}

/// The files of the cache in `dir` whose stamps do not hold on `fs`: those an open hashes.
fn not_held(fs: &Fs) -> Vec<String> {
    let files = read(&**fs, dir(), &ctx(), FOLDER_LAYOUT).unwrap().files;
    let stats: Vec<(&String, Stat)> = files.stamps.iter().filter(|(_, s)| !s.hash.is_empty()).map(|(name, _)| (name, fs.stat(&dir().join(name)).unwrap())).collect();
    let resolution = stamps::resolution(stats.iter().map(|(_, stat)| stat));
    stats.into_iter().filter(|(name, stat)| !files.stamps[*name].holds(stat, resolution)).map(|(name, _)| name.clone()).collect()
}

/// The open cache in the browser (3.27 PR 12, the file system's side): the mirror of the
/// private file system dates its writes by the page's clock and the files of a load by the
/// times the worker read (`File.lastModified`), so the stamps of a folder hold without
/// hashing and the second open is served from the cache, also after a load of the page.
#[test]
fn a_folder_on_the_mirror_of_the_browser_opens_from_the_cache() {
    use crate::fsys::mirror::{self, Batch, MirrorFs};
    let clock = || PAGE_CLOCK.load(std::sync::atomic::Ordering::Relaxed);
    let page = Arc::new(MirrorFs::new(1).with_clock(clock));
    let fs: Fs = page.clone();
    let folder = folder_at(&fs, MANIFEST, &with_document());
    assert_eq!(folder.open_project(true).unwrap().1, Opened::Written);
    pass(10_000);
    // The files written within the time step of the save are hashed once more.
    assert_eq!(folder.open_project(true).unwrap().1, Opened::Cache);
    assert_eq!(not_held(&fs), Vec::<String>::new(), "every file holds its stamp");
    let first = fs.read(&cache_path()).unwrap();
    pass(10_000);
    assert_eq!(folder.open_project(true).unwrap().1, Opened::Cache);
    assert!(fs.read(&cache_path()).unwrap() == first, "no stamp to take anew: the files are clean");

    // The worker makes the changes on the disk; the next load of the page reads the folder
    // back with the times of the disk.
    let disk = MemoryFs::shared();
    disk.advance(std::time::Duration::from_secs(1_700_000_000));
    let batch = Batch::decode(&page.take().encode().unwrap()).unwrap();
    for change in &batch.changes {
        mirror::apply(&*disk, change).unwrap();
    }
    pass(10_000);
    let reloaded = Arc::new(MirrorFs::new(2).with_clock(clock));
    let snapshot = mirror::encode_timed_snapshot(reloaded.id(), &mirror::snapshot(&*disk, dir()).unwrap(), &mirror::times(&*disk, dir()).unwrap()).unwrap();
    let (_, entries, times) = mirror::decode_snapshot(&snapshot).unwrap();
    reloaded.load_with_times(reloaded.id(), 0, entries, &times).unwrap();
    let fs: Fs = reloaded;
    let folder = with_cache(&ProjectFolder::open_in(&fs, Path::new(MANIFEST)).unwrap(), Some(ctx()));
    // The times of the disk are not those of the page's writes: hashed once, the same
    // content, so the cache serves the open and takes the new stamps.
    assert_eq!(folder.open_project(true).unwrap().1, Opened::Cache);
    assert_eq!(not_held(&fs), Vec::<String>::new());
    let restamped = fs.read(&cache_path()).unwrap();
    pass(10_000);
    let (cached, opened) = folder.open_project(true).unwrap();
    assert_eq!(opened, Opened::Cache);
    assert!(fs.read(&cache_path()).unwrap() == restamped, "the files are clean");
    assert!(cached.project == from_files(&folder));
    // A page changed on the mirror is read again, by its new time.
    let page_file = dir().join(sections::page_section(with_document().pages[0].id));
    let text = String::from_utf8(fs.read(&page_file).unwrap()).unwrap().replacen("\"name\": \"", "\"name\": \"Renamed ", 1);
    fs.write(&page_file, text.as_bytes()).unwrap();
    assert_eq!(not_held(&fs), vec![sections::page_section(with_document().pages[0].id)]);
    let (loaded, opened) = folder.open_project(true).unwrap();
    assert_eq!(opened, Opened::Patched);
    assert!(loaded.project.pages[0].name.starts_with("Renamed "));
}

/// The clock of [`a_stamp_on_the_mirror_fails_for_a_file_the_worker_wrote_after_it`], shared by
/// the page and the worker as in a browser, in milliseconds since 1970.
static SHARED_CLOCK: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1_765_000_000_000);

fn shared_clock() -> u64 {
    SHARED_CLOCK.load(std::sync::atomic::Ordering::Relaxed)
}

/// `opfs.js` on a disk whose `lastModified` never moves: it makes the page's batches and dates
/// each file written or moved by the time it recorded, after every time it recorded or loaded
/// before (`latest`) and not before the clock.
struct RecordingWorker {
    disk: Fs,
    recorded: crate::fsys::mirror::Times,
    latest: u64,
}

impl RecordingWorker {
    fn apply(&mut self, page: &crate::fsys::mirror::MirrorFs) {
        use crate::fsys::mirror::{self, Batch, Change};
        let batch = Batch::decode(&page.take().encode().unwrap()).unwrap();
        let time = shared_clock().max(self.latest + 1);
        self.latest = time;
        for change in &batch.changes {
            if let Change::Write { path, .. } | Change::Append { path, .. } | Change::Rename { to: path, .. } = change {
                self.recorded.insert(path.clone(), std::time::UNIX_EPOCH + std::time::Duration::from_millis(time));
            }
            mirror::apply(&*self.disk, change).unwrap();
        }
    }

    /// The folder loaded into a new mirror of the page, each file with the latest time recorded
    /// for it or a folder it is in.
    fn load(&mut self, id: u64) -> Arc<crate::fsys::mirror::MirrorFs> {
        use crate::fsys::mirror::{self, MirrorFs, Times};
        let entries = mirror::snapshot(&*self.disk, dir()).unwrap();
        let mut times = Times::new();
        for (path, content) in &entries {
            if content.is_some() {
                if let Some(time) = path.ancestors().filter_map(|at| self.recorded.get(at)).max() {
                    times.insert(path.clone(), *time);
                    let ms = time.duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
                    self.latest = self.latest.max(ms);
                }
            }
        }
        let page = Arc::new(MirrorFs::new(id).with_clock(shared_clock));
        page.load_with_times(page.id(), 0, entries, &times).unwrap();
        page
    }
}

/// The safety of the stamps on the mirror with the worker's times close to the page's (one
/// clock, as in a browser): the worker dates the writes of a batch in the millisecond the page
/// made them, the stamps hold after a load, and a file written again with the same length after
/// the stamps were taken is dated after them, also with the clock set back meanwhile.
#[test]
fn a_stamp_on_the_mirror_fails_for_a_file_the_worker_wrote_after_it() {
    use crate::fsys::mirror::MirrorFs;
    let pass = |ms: u64| SHARED_CLOCK.fetch_add(ms, std::sync::atomic::Ordering::Relaxed);
    let start = shared_clock();
    let page = Arc::new(MirrorFs::new(3).with_clock(shared_clock));
    let fs: Fs = page.clone();
    let folder = folder_at(&fs, MANIFEST, &with_document());
    assert_eq!(folder.open_project(true).unwrap().1, Opened::Written);
    let mut worker = RecordingWorker { disk: MemoryFs::shared(), recorded: Default::default(), latest: 0 };
    worker.apply(&page);
    pass(10_000);
    assert_eq!(folder.open_project(true).unwrap().1, Opened::Cache);
    worker.apply(&page);

    // The page loaded again: the worker's times are those of the page's writes, so every stamp
    // holds and the open hashes nothing.
    let reloaded = worker.load(4);
    let fs: Fs = reloaded.clone();
    let folder = with_cache(&ProjectFolder::open_in(&fs, Path::new(MANIFEST)).unwrap(), Some(ctx()));
    assert_eq!(not_held(&fs), Vec::<String>::new(), "the worker's times are the page's");
    let kept = fs.read(&cache_path()).unwrap();
    assert_eq!(folder.open_project(true).unwrap().1, Opened::Cache);
    assert!(fs.read(&cache_path()).unwrap() == kept, "no stamp taken anew");

    // The clock set back to the time of the stamps; a page written again with the same length
    // in the next batch is dated after every time the worker recorded or loaded.
    SHARED_CLOCK.store(start, std::sync::atomic::Ordering::Relaxed);
    let page_file = dir().join(sections::page_section(with_document().pages[0].id));
    let mut bytes = fs.read(&page_file).unwrap();
    let at = String::from_utf8(bytes.clone()).unwrap().find("\"name\": \"").unwrap() + 9;
    bytes[at] = if bytes[at] == b'X' { b'Y' } else { b'X' };
    let renamed = bytes[at] as char;
    fs.write(&page_file, &bytes).unwrap();
    worker.apply(&reloaded);
    let fs: Fs = worker.load(5);
    let folder = with_cache(&ProjectFolder::open_in(&fs, Path::new(MANIFEST)).unwrap(), Some(ctx()));
    assert_eq!(not_held(&fs), vec![sections::page_section(with_document().pages[0].id)]);
    let (loaded, opened) = folder.open_project(true).unwrap();
    assert_eq!(opened, Opened::Patched);
    assert!(loaded.project.pages[0].name.starts_with(renamed), "{}", loaded.project.pages[0].name);
}

/// Moves the clock of the memory file system past the resolution of its times: it counts
/// writes (a microsecond each).
fn tick(fs: &Fs) {
    for _ in 0..3_000 {
        fs.write(Path::new("/mem/tick"), b"").unwrap();
    }
}

#[test]
fn a_file_dated_in_the_future_does_not_write_the_cache_at_every_open() {
    let watched = Arc::new(Watched::default());
    let fs: Fs = watched.clone();
    let folder = folder_at(&fs, MANIFEST, &demo_project());
    *watched.future.lock().unwrap() = Some(sections::page_section(demo_project().pages[0].id));
    assert_eq!(folder.open_project(true).unwrap().1, Opened::Written);
    tick(&fs);
    assert_eq!(folder.open_project(true).unwrap().1, Opened::Cache);
    let first = fs.read(&cache_path()).unwrap();
    // The file is hashed at every open (its time is not before the time taken), but its
    // stamp taken anew would not spare the next open that: the cache stays as it is.
    for _ in 0..2 {
        assert_eq!(folder.open_project(true).unwrap().1, Opened::Cache);
        assert!(fs.read(&cache_path()).unwrap() == first, "the cache is not written again");
    }
}

#[test]
fn an_open_after_a_change_lists_the_folder_and_takes_the_time_once() {
    let watched = Arc::new(Watched::default());
    let fs: Fs = watched.clone();
    let folder = folder_at(&fs, MANIFEST, &demo_project());
    folder.load().unwrap();
    let page = dir().join(sections::page_section(demo_project().pages[0].id));
    let text = String::from_utf8(fs.read(&page).unwrap()).unwrap().replacen("\"name\": \"", "\"name\": \"Renamed ", 1);
    fs.write(&page, text.as_bytes()).unwrap();
    watched.lists.lock().unwrap().clear();
    *watched.clocks.lock().unwrap() = 0;
    let (loaded, opened) = folder.open_project(true).unwrap();
    assert_eq!(opened, Opened::Patched);
    assert!(loaded.project.pages[0].name.starts_with("Renamed "));
    assert_eq!(*watched.clocks.lock().unwrap(), 1, "one time taken");
    let pages = watched.lists.lock().unwrap().iter().filter(|dir| dir.ends_with("pages")).count();
    assert_eq!(pages, 1, "the pages listed once");
    assert_eq!(folder.open_project(true).unwrap().1, Opened::Cache);
}

#[test]
fn a_write_removes_the_old_caches_of_other_keys() {
    let memory = Arc::new(MemoryFs::new());
    let fs: Fs = memory.clone();
    let folder = folder_at(&fs, MANIFEST, &demo_project());
    let key = |secret: &[u8]| Context::new(secret, "test build");
    let file = |ctx: &Context| dir().join(ctx.file());
    with_cache(&folder, Some(key(b"left"))).load().unwrap();
    let left_tmp = dir().join(DIR).join("open-00000000.bin.0123456789abcdef.tmp");
    fs.write(&left_tmp, b"a write that failed").unwrap();
    memory.advance(PRUNE_AFTER + std::time::Duration::from_secs(60));
    with_cache(&folder, Some(key(b"co-worker"))).load().unwrap();
    // Another program's temporary file of now: never removed by a write.
    let writing = dir().join(DIR).join("open-11111111.bin.fedcba9876543210.tmp");
    fs.write(&writing, b"being written").unwrap();
    with_cache(&folder, Some(ctx())).load().unwrap();
    assert!(!fs.exists(&file(&key(b"left"))), "a cache not written for 30 days goes");
    assert!(!fs.exists(&left_tmp), "a temporary file left as long ago goes");
    assert!(fs.exists(&file(&key(b"co-worker"))) && fs.exists(&writing), "recent files stay");
    assert!(fs.exists(&cache_path()) && fs.exists(&dir().join(DIR).join(".gitignore")));
    let names: Vec<String> = fs.list(&dir().join(DIR)).unwrap().into_iter().map(|e| e.name).filter(|n| n.ends_with(".tmp")).collect();
    assert_eq!(names, vec!["open-11111111.bin.fedcba9876543210.tmp".to_string()], "the writes left no temporary file");
}

#[test]
fn a_load_for_a_save_remembers_the_files_but_writes_no_cache() {
    let fs: Fs = MemoryFs::shared();
    let folder = folder_at(&fs, MANIFEST, &demo_project());
    let prj = folder.load_to_save().unwrap().project;
    assert!(!fs.exists(&dir().join(DIR)), "no cache for a read the save follows");
    let saved = folder.save(&prj).unwrap();
    assert_eq!((saved.changed, saved.foreign), (0, 0), "the files are known");
    assert_eq!(folder.open_project(true).unwrap().1, Opened::Cache, "the save writes the cache");
}

#[test]
fn a_file_another_program_wrote_in_the_time_step_of_a_save_is_hashed_again() {
    // Time steps of 2 seconds: another program writes a page file the save wrote, with the
    // same size, in the time step of the save, and time passes before the save takes the
    // time for the stamps of its cache.
    let watched = Arc::new(Watched { inner: Arc::new(MemoryFs::coarse()), ..Default::default() });
    let fs: Fs = watched.clone();
    let folder = folder_at(&fs, MANIFEST, &demo_project());
    let mut prj = folder.load().unwrap().project;
    prj.pages[0].name = "Saved".into();
    let page = dir().join(sections::page_section(prj.pages[0].id));
    *watched.before_clock.lock().unwrap() = Some(Foreign { path: page, from: "\"Saved\"", to: "\"Other\"", wait: std::time::Duration::from_secs(5) });
    folder.save(&prj).unwrap();
    assert!(watched.before_clock.lock().unwrap().is_none(), "the save took the time");
    watched.inner.advance(std::time::Duration::from_secs(5));
    let (loaded, opened) = folder.open_project(true).unwrap();
    assert_eq!(opened, Opened::Patched, "the stamp of the save is never taken for the file another program wrote");
    assert_eq!(loaded.project.pages[0].name, "Other");
}

#[test]
fn a_save_that_could_not_remove_a_file_writes_no_cache() {
    let watched = Arc::new(Watched::default());
    let fs: Fs = watched.clone();
    let folder = folder_at(&fs, MANIFEST, &demo_project());
    let mut prj = folder.load().unwrap().project;
    let before = fs.read(&cache_path()).unwrap();
    let gone = prj.pages.remove(0);
    *watched.refused.lock().unwrap() = Some(format!("{}.json", gone.id));
    folder.save(&prj).unwrap();
    assert!(fs.exists(&dir().join(sections::page_section(gone.id))), "the file stayed");
    assert_eq!(fs.read(&cache_path()).unwrap(), before, "no cache of a folder the save did not leave as the project");
}

#[test]
fn pages_held_in_the_index_write_no_cache() {
    let fs: Fs = MemoryFs::shared();
    let mut prj = demo_project();
    // Pages that share an id stay in the index.
    let twin = prj.pages[0].clone();
    prj.pages.push(twin);
    let folder = folder_at(&fs, MANIFEST, &prj);
    assert_eq!(folder.open_project(true).unwrap().1, Opened::Files);
    assert!(!fs.exists(&cache_path()));
}

#[test]
fn a_folder_of_an_older_layout_gets_no_cache() {
    let fs: Fs = MemoryFs::shared();
    folder_at(&fs, MANIFEST, &demo_project());
    let mut manifest: serde_json::Value = serde_json::from_slice(&fs.read(Path::new(MANIFEST)).unwrap()).unwrap();
    manifest["layout"] = (FOLDER_LAYOUT - 1).into();
    fs.write(Path::new(MANIFEST), manifest.to_string().as_bytes()).unwrap();
    let folder = with_cache(&ProjectFolder::open_in(&fs, Path::new(MANIFEST)).unwrap(), Some(ctx()));
    for _ in 0..2 {
        assert_eq!(folder.open_project(true).unwrap().1, Opened::Files);
        assert!(!fs.exists(&dir().join(DIR)), "an open of an older layout writes nothing");
    }
}

/// Renames the embedded file of the document page of `with_document` in the folder by
/// `rename` and gives it the content `content`, the drawing naming it as renamed.
fn change_document(fs: &Fs, rename: fn(&str) -> String, content: Option<&[u8]>) {
    let document = fs.list(&dir().join("documents")).unwrap().remove(0);
    let name = rename(&document.name);
    let bytes = content.map_or_else(|| fs.read(&document.path).unwrap(), <[u8]>::to_vec);
    fs.remove_file(&document.path).unwrap();
    fs.write(&dir().join("documents").join(&name), &bytes).unwrap();
    for page in fs.list(&dir().join("pages")).unwrap() {
        let text = String::from_utf8(fs.read(&page.path).unwrap()).unwrap();
        if text.contains(&document.name) {
            fs.write(&page.path, text.replace(&document.name, &name).as_bytes()).unwrap();
        }
    }
}

#[test]
fn a_document_under_a_name_of_another_version_opens_without_a_cache() {
    // A drawn document whose file has an extension in capitals: the cache would not read it.
    let fs: Fs = MemoryFs::shared();
    let folder = folder_at(&fs, MANIFEST, &with_document());
    change_document(&fs, |name| name.replace(".pdf", ".PDF"), None);
    for _ in 0..2 {
        let (loaded, opened) = folder.open_project(true).unwrap();
        assert_eq!(loaded.project.pages.last().unwrap().graphics().document().unwrap().bytes().unwrap(), b"%PDF-1.4 test");
        assert_eq!(opened, Opened::Files);
        assert!(!fs.exists(&dir().join(DIR)), "no `.cache/` for a cache not written");
    }
    // A document of the project data whose file holds another content than its name says:
    // its section names the file as the project data does.
    let mut prj = demo_project();
    prj.info.logo = Some(crate::model::forms::Picture { file: Document::new("logo.png", b"logo"), px: [1, 1] });
    let fs: Fs = MemoryFs::shared();
    let folder = folder_at(&fs, MANIFEST, &prj);
    change_document(&fs, str::to_string, Some(b"other logo"));
    for expected in [Opened::Written, Opened::Cache] {
        let (loaded, opened) = folder.open_project(true).unwrap();
        assert_eq!(loaded.project.info.logo.as_ref().unwrap().file.bytes().unwrap(), b"other logo");
        assert_eq!(opened, expected);
        assert!(loaded.project == from_files(&folder));
    }
}

#[test]
fn the_cache_never_writes_through_a_link_in_the_folder() {
    let memory = MemoryFs::shared();
    let fs: Fs = memory.clone();
    let folder = folder_at(&fs, MANIFEST, &demo_project());
    // Links where the cache writes its temporary files and its clock.
    fs.create_dir_all(&dir().join(DIR)).unwrap();
    let victims: Vec<PathBuf> = (0..3).map(|n| PathBuf::from(format!("/mem/victim{n}"))).collect();
    let planted = [stamps::CLOCK.to_string(), ".gitignore.tmp".into(), format!("{}.tmp", Path::new(&ctx().file()).file_name().unwrap().to_string_lossy())];
    for (victim, name) in victims.iter().zip(&planted) {
        fs.write(victim, b"not of the project").unwrap();
        memory.link(&dir().join(DIR).join(name), victim).unwrap();
    }
    assert_eq!(folder.open_project(true).unwrap().1, Opened::Written);
    assert_eq!(folder.open_project(true).unwrap().1, Opened::Cache);
    folder.save(&demo_project()).unwrap();
    for victim in &victims {
        assert_eq!(fs.read(victim).unwrap(), b"not of the project");
    }
    // `.cache` itself a link: no cache.
    let memory = MemoryFs::shared();
    let fs: Fs = memory.clone();
    let folder = folder_at(&fs, MANIFEST, &demo_project());
    let elsewhere = Path::new("/mem/elsewhere");
    fs.create_dir_all(elsewhere).unwrap();
    memory.link(&dir().join(DIR), elsewhere).unwrap();
    assert_eq!(folder.open_project(true).unwrap().1, Opened::Files);
    folder.save(&demo_project()).unwrap();
    assert_eq!(fs.list(elsewhere).unwrap().len(), 0);
}

/// The manifest of the project folder `dir` on the disk.
fn manifest_in(dir: &Path) -> PathBuf {
    std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).find(|p| p.extension().is_some_and(|e| e == "oecproj")).unwrap()
}

/// The files below `dir` on the disk.
fn files_below(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files.extend(files_below(&path));
        } else {
            files.push(path);
        }
    }
    files.sort();
    files
}

#[test]
fn tools_that_only_read_a_folder_write_no_cache() {
    let dir = std::env::temp_dir().join(format!("openecraft-cache-{}-read-only", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    ProjectFolder::create(&dir.join("plant"), &demo_project()).unwrap();
    let manifest = manifest_in(&dir.join("plant"));
    let before = files_below(&dir.join("plant"));
    let (entry, after, loaded) = with_open_cache(ctx(), || {
        let entry = crate::projects::Entry::load(&manifest.to_string_lossy(), None);
        let folder = ProjectFolder::open(&manifest).unwrap();
        folder.export(&dir.join("plant.oec")).unwrap();
        folder.peek().unwrap();
        let after = files_below(&dir.join("plant"));
        folder.load().unwrap();
        (entry, after, files_below(&dir.join("plant")))
    });
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(entry.error, "");
    assert_eq!(after, before, "an index entry, an export and a peek read the folder only");
    assert!(loaded.len() > before.len(), "an open writes the cache");
}

#[test]
fn a_folder_opened_while_the_record_is_held_reads_its_cache_later() {
    // `recognise` opens the folder while it holds the computer's record (`whereabouts`): a
    // folder opened from its manifest in a build with an ID looks up the cache context when
    // the project is read, never when it is opened, or the open would wait for itself.
    working_copy::install(working_copy::Computer::new(|| 7), Some(working_copy::Store { read: Box::new(|| None), write: Box::new(|_| Ok(())) }));
    let dir = std::env::temp_dir().join(format!("openecraft-cache-{}-record", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    ProjectFolder::create(&dir.join("plant"), &demo_project()).unwrap();
    let manifest = manifest_in(&dir.join("plant"));
    let (done, wait) = std::sync::mpsc::channel();
    let opening = manifest.clone();
    std::thread::spawn(move || {
        // Only the folders of this thread have a build: those of the other tests keep none.
        OPENED_BUILD.with(|build| build.set(Some("test build")));
        let place = crate::store::layout::recognise(&opening);
        let folder = ProjectFolder::open(&opening).unwrap();
        let _ = done.send((place, folder.open_project(true).map(|(_, opened)| opened)));
    });
    let (place, opened) = wait.recv_timeout(std::time::Duration::from_secs(120)).expect("recognise and the open finish");
    // No record again, as before the test.
    working_copy::uninstall();
    assert_eq!(place, working_copy::Place::Known);
    assert_eq!(opened, Ok(Opened::Written));
    assert!(std::fs::read_dir(dir.join("plant").join(DIR)).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().starts_with("open-")));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Writes `prj` into the files of `folder` as another program does (a checkout, a merge):
/// the cache stays as it was.
fn checkout(folder: &ProjectFolder, prj: &Project) {
    with_cache(folder, None).save(prj).unwrap();
}

/// Takes the stamps of the files of `folder` anew past the resolution of the times, so
/// that the next open hashes only the files changed since (as a person's next open).
fn clean(folder: &ProjectFolder, fs: &Fs) {
    tick(fs);
    assert_eq!(folder.open_project(true).unwrap().1, Opened::Cache);
}

/// The engineering files of pages `watched` read since it was cleared, without repeats.
fn page_files_read(watched: &Watched) -> BTreeSet<String> {
    let reads = watched.reads.lock().unwrap();
    reads.iter().map(|path| path.strip_prefix(dir()).unwrap_or(path).to_string_lossy().replace('\\', "/")).filter(|rel| sections::page_id(rel).is_some()).collect()
}

/// The open of `folder` takes the cache with the changed files (`Opened::Patched`), gives
/// the project of the files, and the next open takes the cache written so.
fn patched(folder: &ProjectFolder) -> Project {
    let (loaded, opened) = folder.open_project(true).unwrap();
    assert_eq!(opened, Opened::Patched);
    let files = from_files(folder);
    assert!(loaded.project == files, "the project of the patched cache differs from that of the files");
    let (again, opened) = folder.open_project(true).unwrap();
    assert_eq!(opened, Opened::Cache);
    assert!(again.project == files);
    loaded.project
}

#[test]
fn a_checkout_that_changes_three_pages_reads_three_page_files() {
    let watched = Arc::new(Watched::default());
    let fs: Fs = watched.clone();
    let folder = folder_at(&fs, MANIFEST, &demo_project());
    let mut prj = folder.load().unwrap().project;
    clean(&folder, &fs);
    assert!(prj.pages.len() > 4);
    for pg in &mut prj.pages[1..4] {
        pg.name.push_str(" (checked out)");
    }
    checkout(&folder, &prj);
    watched.reads.lock().unwrap().clear();
    let (loaded, opened) = folder.open_project(true).unwrap();
    assert_eq!(opened, Opened::Patched);
    let three: BTreeSet<String> = prj.pages[1..4].iter().map(|pg| sections::page_section(pg.id)).collect();
    assert_eq!(page_files_read(&watched), three);
    assert!(loaded.project.pages[1..4].iter().all(|pg| pg.name.ends_with(" (checked out)")));
    assert!(loaded.project == from_files(&folder));
    assert_eq!(folder.open_project(true).unwrap().1, Opened::Cache);
}

#[test]
fn what_only_a_file_put_back_uses_is_not_dropped_from_the_cache() {
    let fs: Fs = MemoryFs::shared();
    let mut prj = demo_project();
    prj.pages[0].function = "FX".into();
    let folder = folder_at(&fs, MANIFEST, &prj);
    // The page no longer names the structure row when the cache is written: the project drops
    // the row, its file still holds it.
    let page = dir().join(sections::page_section(prj.pages[0].id));
    let before = fs.read(&page).unwrap();
    let mut fields: serde_json::Map<String, serde_json::Value> = serde_json::from_slice(&before).unwrap();
    assert!(fields.remove("function").is_some());
    fs.write(&page, serde_json::to_string_pretty(&fields).unwrap().as_bytes()).unwrap();
    let (loaded, opened) = folder.open_project(true).unwrap();
    assert_eq!(opened, Opened::Written);
    assert!(loaded.project.structures.segments.iter().all(|row| row.identifier != "FX"));
    // The page put back (`git checkout` of the file): its row is there again.
    fs.write(&page, &before).unwrap();
    assert_eq!(patched(&folder).pages[0].function, "FX");
}

#[test]
fn a_field_of_a_drawing_this_version_does_not_know_stays_as_in_a_full_open() {
    let fs: Fs = MemoryFs::shared();
    let prj = with_document();
    let folder = folder_at(&fs, MANIFEST, &prj);
    let drawing = dir().join(graphics::path(prj.pages.last().unwrap().id));
    let mut fields: serde_json::Map<String, serde_json::Value> = serde_json::from_slice(&fs.read(&drawing).unwrap()).unwrap();
    fields.insert("of_a_later_version".into(), serde_json::json!([1, 2]));
    fs.write(&drawing, serde_json::to_string_pretty(&fields).unwrap().as_bytes()).unwrap();
    assert!(!from_files(&folder).pages.last().unwrap().extra.is_empty());
    for _ in 0..2 {
        same_as_files(&folder);
    }
}

#[test]
fn a_page_added_and_one_removed_patch_the_cache() {
    let fs: Fs = MemoryFs::shared();
    let folder = folder_at(&fs, MANIFEST, &with_document());
    let mut prj = folder.load().unwrap().project;
    let gone = prj.pages.remove(1);
    let id = prj.new_id();
    prj.pages.insert(2, Page::new(id, "99", "Added", PageKind::Schematic));
    checkout(&folder, &prj);
    let opened = patched(&folder);
    assert!(opened.pages.iter().all(|pg| pg.id != gone.id));
    assert_eq!(opened.pages[2].id, id);
}

#[test]
fn the_order_of_the_pages_changed_in_the_index_reads_no_page_file() {
    let watched = Arc::new(Watched::default());
    let fs: Fs = watched.clone();
    let folder = folder_at(&fs, MANIFEST, &demo_project());
    let mut prj = folder.load().unwrap().project;
    clean(&folder, &fs);
    prj.pages.swap(0, 2);
    checkout(&folder, &prj);
    watched.reads.lock().unwrap().clear();
    let (loaded, opened) = folder.open_project(true).unwrap();
    assert_eq!(opened, Opened::Patched);
    assert_eq!(page_files_read(&watched), BTreeSet::new(), "only the index changed");
    let ids = |prj: &Project| prj.pages.iter().map(|pg| pg.id).collect::<Vec<_>>();
    assert_eq!(ids(&loaded.project), ids(&prj));
    assert!(loaded.project == from_files(&folder));
}

#[test]
fn a_group_file_changed_by_a_merge_patches_the_cache() {
    let fs: Fs = MemoryFs::shared();
    let folder = folder_at(&fs, MANIFEST, &demo_project());
    assert!(!folder.load().unwrap().project.cables.is_empty());
    let group = fs.list(&dir().join("data/cables")).unwrap().into_iter().find(|e| e.name.ends_with(".json") && e.name != "order.json").unwrap();
    let mut records: serde_json::Map<String, serde_json::Value> = serde_json::from_slice(&fs.read(&group.path).unwrap()).unwrap();
    for record in records.values_mut() {
        record["description"] = "merged".into();
    }
    fs.write(&group.path, serde_json::to_string_pretty(&records).unwrap().as_bytes()).unwrap();
    let opened = patched(&folder);
    assert!(opened.cables.iter().any(|c| c.description == "merged"));
}

#[test]
fn a_structure_row_renamed_in_its_file_renames_it_on_every_page() {
    let watched = Arc::new(Watched::default());
    let fs: Fs = watched.clone();
    let mut prj = demo_project();
    for pg in &mut prj.pages {
        pg.function = "FX".into();
    }
    let folder = folder_at(&fs, MANIFEST, &prj);
    folder.load().unwrap();
    clean(&folder, &fs);
    let rows = dir().join("data/structures.json");
    let text = String::from_utf8(fs.read(&rows).unwrap()).unwrap();
    assert!(text.contains("\"FX\""));
    for pg in fs.list(&dir().join("pages")).unwrap() {
        assert!(!String::from_utf8(fs.read(&pg.path).unwrap()).unwrap().contains("\"FX\""), "the pages name the row by its id");
    }
    fs.write(&rows, text.replace("\"FX\"", "\"FY\"").as_bytes()).unwrap();
    watched.reads.lock().unwrap().clear();
    let (loaded, opened) = folder.open_project(true).unwrap();
    assert_eq!(opened, Opened::Patched);
    assert_eq!(page_files_read(&watched), BTreeSet::new(), "no page file changed");
    assert!(loaded.project.pages.iter().all(|pg| pg.function == "FY"));
    assert!(loaded.project == from_files(&folder));
}

#[test]
fn a_file_that_cannot_be_taken_alone_reads_every_file() {
    // A page file that holds its graphics, as one of a layout before graphics files.
    let fs: Fs = MemoryFs::shared();
    let prj = with_document();
    let folder = folder_at(&fs, MANIFEST, &prj);
    folder.load().unwrap();
    let id = prj.pages.last().unwrap().id;
    let (page, drawing) = (dir().join(sections::page_section(id)), dir().join(graphics::path(id)));
    let mut fields: serde_json::Map<String, serde_json::Value> = serde_json::from_slice(&fs.read(&page).unwrap()).unwrap();
    let drawn: serde_json::Map<String, serde_json::Value> = serde_json::from_slice(&fs.read(&drawing).unwrap()).unwrap();
    fields.extend(drawn);
    fs.write(&page, serde_json::to_string_pretty(&fields).unwrap().as_bytes()).unwrap();
    fs.remove_file(&drawing).unwrap();
    same_as_files(&folder);
    assert!(from_files(&folder).pages.last().unwrap().graphics().document().is_some(), "the drawing is read from the page file");
    // An index of an older layout.
    let fs: Fs = MemoryFs::shared();
    let folder = folder_at(&fs, MANIFEST, &demo_project());
    folder.load().unwrap();
    let index = dir().join("project.json");
    let mut value: serde_json::Value = serde_json::from_slice(&fs.read(&index).unwrap()).unwrap();
    value["layout"] = (storage::LAYOUT - 1).into();
    fs.write(&index, serde_json::to_string_pretty(&value).unwrap().as_bytes()).unwrap();
    same_as_files(&folder);
}

#[test]
fn a_changed_file_with_merge_markers_is_refused_as_without_the_cache() {
    let fs: Fs = MemoryFs::shared();
    let folder = folder_at(&fs, MANIFEST, &demo_project());
    folder.load().unwrap();
    let page = dir().join(sections::page_section(demo_project().pages[0].id));
    let text = String::from_utf8(fs.read(&page).unwrap()).unwrap();
    let merged = format!("<<<<<<< ours\n{text}=======\n{text}>>>>>>> theirs\n");
    fs.write(&page, merged.as_bytes()).unwrap();
    assert!(with_cache(&folder, None).peek().is_err());
    same_as_files(&folder);
}

#[test]
fn a_read_only_open_patches_the_cache_without_writing_it() {
    let fs: Fs = MemoryFs::shared();
    let folder = folder_at(&fs, MANIFEST, &demo_project());
    let mut prj = folder.load().unwrap().project;
    let before = fs.read(&cache_path()).unwrap();
    prj.pages[0].name.push_str(" (checked out)");
    checkout(&folder, &prj);
    let (loaded, opened) = folder.open_project(false).unwrap();
    assert_eq!(opened, Opened::Patched);
    assert!(loaded.project == from_files(&folder));
    assert_eq!(fs.read(&cache_path()).unwrap(), before, "a read-only open writes no cache");
}

#[test]
fn files_left_by_the_system_or_a_merge_tool_do_not_turn_off_the_patched_open() {
    let watched = Arc::new(Watched::default());
    let fs: Fs = watched.clone();
    let folder = folder_at(&fs, MANIFEST, &demo_project());
    let mut prj = folder.load().unwrap().project;
    clean(&folder, &fs);
    prj.pages[0].name.push_str(" (checked out)");
    checkout(&folder, &prj);
    let page = sections::page_section(prj.pages[0].id);
    fs.write(&dir().join("pages/.DS_Store"), b"\0\0\0\x01Bud1").unwrap();
    fs.write(&dir().join(format!("{page}.orig")), b"<<<<<<< ours\n").unwrap();
    fs.write(&dir().join("data/x.json.orig"), b"<<<<<<< ours\n").unwrap();
    watched.reads.lock().unwrap().clear();
    let (loaded, opened) = folder.open_project(true).unwrap();
    assert_eq!(opened, Opened::Patched);
    assert_eq!(page_files_read(&watched), BTreeSet::from([page]));
    assert!(loaded.project.pages[0].name.ends_with(" (checked out)"));
    assert!(loaded.project == from_files(&folder));
    assert_eq!(folder.open_project(true).unwrap().1, Opened::Cache);
    // Only such files changed: the cache is taken with their stamps.
    fs.write(&dir().join("data/x.json.orig"), b"changed").unwrap();
    patched(&folder);
}

#[test]
fn page_files_the_index_does_not_list_take_the_same_place_as_in_a_full_open() {
    let fs: Fs = MemoryFs::shared();
    let folder = folder_at(&fs, MANIFEST, &demo_project());
    folder.load().unwrap();
    let index = dir().join("project.json");
    let mut value: serde_json::Value = serde_json::from_slice(&fs.read(&index).unwrap()).unwrap();
    let pages = value["pages"].as_array_mut().unwrap();
    assert!(pages.len() > 3);
    // Two pages a merge left out of the order, as files of their own still there.
    let (first, third) = (pages[0].clone(), pages[2].clone());
    pages.retain(|stem| *stem != first && *stem != third);
    fs.write(&index, serde_json::to_string_pretty(&value).unwrap().as_bytes()).unwrap();
    let opened = patched(&folder);
    let ids = |prj: &Project| prj.pages.iter().map(|pg| pg.id).collect::<Vec<_>>();
    assert_eq!(ids(&opened), ids(&from_files(&folder)));
    let last: BTreeSet<String> = opened.pages[opened.pages.len() - 2..].iter().map(|pg| pg.id.to_string()).collect();
    assert_eq!(last, BTreeSet::from([first.as_str().unwrap().to_string(), third.as_str().unwrap().to_string()]), "the unlisted pages come last");
}
