# Plan 3.27 and 3.3: Open cache and pages on demand

Roadmap items [3.27](../phase-3-project-file.md#3-27) (open cache) and [3.3](../phase-3-project-file.md#3-3) (pages
loaded on demand), with the cache layer of [2.11](../phase-2-object-model.md#2-11) (results cache). Design:
[ADR 0015](../../adr/0015-json-project-store.md) ("Fast open"), [ADR 0004](../../adr/0004-incremental-analysis.md),
[storage.md](../../architecture/storage.md#speed-of-the-storage-layer) (open cache, results cache, indexes at open,
pages on demand), [speed.md](../../architecture/speed.md). Cited code is `master` at `0a5d56284`, read and not run.
**Assumption** marks what was not verified in code. Revised after the review of #610.

The two items are one plan: the cache makes the engineering of every page cheap to open, and pages on demand keep
the drawn content out of the open and out of memory. The cache never holds graphics.

## Goal and done-when

A project folder (`.oecproj`) opens in under a second at any size, its memory holds the engineering of every page and
the drawing of the pages in use, and a file changed by git, an agent or another editor is never missed.

1. **Fast open.** A 5,000-page project opens from the cache in under 1 s (model and open-time indexes in memory, the
   first page drawn and editable), in the benchmark (3.27).
2. **Never stale.** A file changed by git invalidates its part of the cache; an edit of the same size in the same
   time step as its stamp was taken is found (racily clean); a cache of another program version, another folder or
   user, or a damaged one, is rebuilt, in tests (3.27).
3. **Graphics on demand.** Opening a 5,000-page project and showing one page loads the graphics of that page only,
   shown by the counter of loaded pages in a test (3.3).
4. **Analysis without graphics.** Analysis (revision marks included), checks and reports of every example, and an
   external check that declares it needs no graphics, run with a graphics source that fails the test on any load (3.3).
5. **Memory measured.** The benchmark reports the memory of an open project, from files and from the cache, at 1,000
   and 5,000 pages (3.27).

Not in the done-when: split projects (`.oecp`) and the project server, which keeps them (section 7).

## Current state (`master`)

- **Folder read** `crates/openecraft-core/src/store/layout.rs`: `ProjectFolder::load` → `read` → `read_rows` reads
  `project.json` and every file below `pages/` and `data/` (`walk` over `FileSystem::list`), then every library
  file, and hashes each with SHA-256 into `Seen`, kept per folder in the process (`remember`, `SEEN`) for the save's
  foreign-change check. `integrity::read_hashes` reads the hashes this app last wrote (`journal/folded.json`), and
  `integrity::changed` names the files that differ; only those are checked for merge markers.
- **Split projects** `crates/openecraft-core/src/storage/folder.rs` (`store::split_folder`, index `*.oecp`):
  `open_tracked` / `save_tracked` keep a `Tracked` with a `Stamp { len, modified, hash }` per file; `on_disk` reuses a
  stamp whose size and time match and hashes the rest (SHA-256, no racily clean rule). Used by the editor
  (`openecraft-panes/src/io.rs`), the command line (`cli/src/session.rs`) and the project server
  (`project-server/src/store.rs`), which opens every shared project at start and saves each change this way. Whether
  `.oecp` stays a project format is question 3 of [plan 3.1](3-1-project-folder-store.md#open-questions-for-the-maintainer).
- **Join** `storage::join` parses every file, builds one JSON text of the whole project and parses it again through
  `archive::convert`; `join_pages` joins a page file with its graphics file. Structure identifiers and names are
  stored as IDs (`structure_refs::store_form`) and resolved at the end of `Project::read_json`
  (`resolve_structure_refs`, `resolve_names`) under thread-local switches: a rename changes one row and no page.
- **Graphics apart since #563** (3.25 PR 2): `pages/<id>.graphics.json` holds `document`, `shapes`, `dimensions`,
  `images`, `ref_drawings`, and exists only for a page that has drawn content (`storage/graphics.rs`);
  `engineering_eq` names every `Page` field. The test `the_analysis_equals_the_analysis_without_the_graphics_files`
  (`openecraft-analysis/tests/it/graphics_files.rs`) left the revision marks out.
- **Model** `crates/openecraft-model/src/model.rs` (since #592): the graphics fields are plain `pub` fields of `Page`,
  read and written at about 200 places in about 40 files outside tests (most in `openecraft-design/src/ops.rs`,
  `openecraft-core/src/grips.rs`, `openecraft-canvas/src/editor.rs`, `openecraft-model/src/graphics.rs`, the engine's
  `engine/object.rs`, `openecraft-pdf`, `render.rs`, `compare.rs`, `revision.rs`).
- **Readers of graphics inside the analysis:** the revision marks (`pending` in `analysis/queries.rs` →
  `revision::pending` → `revision::compare`) compare whole pages, `document` included, with the last released
  revision (`Snapshot(Arc<Vec<Page>>)`). `fix_next_id` (`Project::normalize`) takes the highest of `object_ids`, which
  include the graphics' IDs (`options::item_ids`).
- **External plugins** `crates/openecraft-api/src/external.rs`: `project_value` sends the whole project
  (`serde_json::to_value`) with every check, report, export, command and prompt; `answered_project` parses a command's
  answer back.
- **Opening in the front ends:** the editor reads a folder on the UI thread (`io::open_project`,
  `App::reopen_folder`); `Session::new` / `replace` normalise and build the analysis on a thread behind a loading
  screen (`Session::opening`). In the browser there are no threads: `openecraft_ui::io::background` runs work at once.
- **File system layer** `crates/openecraft-base/src/fsys.rs` (3.30): `list` gives size and change time per entry
  (`Stat`), not following links; `Native` and `MemoryFs` (one microsecond per write). No OPFS yet.
- **`.gitignore`:** the full `IGNORE` (with `/.cache/`) is written only into a folder without one; an existing one
  gets only `OWN_FILES` (`/journal/`, `/backup.oecz`), so folders of earlier builds do not ignore `.cache/`.
- **Dependencies:** `blake3` (core), `serde_json`, `miniz_oxide`, `memmap2`; no binary serde format.
- **Measured:** the speed benchmark's open (`Project::from_json` of one JSON text plus `Analysis::build`) takes about
  6 s at 1,000 pages on Windows; the storage benchmark opens 5,000 pages in blocks of 16 (9,062 files, no analysis)
  in 4.7 s, about 0.5 ms per file ([storage.md](../../architecture/storage.md#the-line-format-and-kind-blocks-plan-325-pr-6)).
  Neither measures memory.

## Target

```text
Plant A/
  pages/0.17.json              engineering: read at open, or taken from the cache
  pages/0.17.graphics.json     graphics: read when the page is shown, edited or exported
  journal/folded.json          the hashes this app last wrote: SHA-256 as today and BLAKE3 beside them
  .cache/                      ignored by git; can always be deleted
    open.bin                   the open cache (3.27)
    results/                   the results cache (2.11), the same stamps and header
```

### 1. One table of stamps (3.27, shared with `.oecp` and 2.11)

`Stamp` and `on_disk` move out of `storage/folder.rs` into `storage::stamps`, the one implementation used by
`Tracked` (`.oecp`), by `ProjectFolder` in place of `Seen`, by the cache and by 2.11:

- **Stamp per file:** size, change time, on Unix also the inode's change time (`ctime`) and number (both from the
  listing's `lstat`), BLAKE3 hash, the file system time at which the stamp was taken, and for a graphics file the
  highest ID of each client in it.
- **Check:** a file whose size and times equal its stamp is unchanged; any other is read and hashed. Equal hash (a
  checkout that touched it): only its stamp changes. A link is stat'ed through to its target (`Stat` learns
  `is_link`) and hashed at every check, since its target may lie on another file system with another clock and
  resolution; a link whose target is gone gets the hash `gone` (a save counts it as changed by another program).
  Saves write into the target of a link (`fsys::written_path`), so a link stays a link.
- **Racily clean, per stamp:** a file whose change time is not older than its stamp's capture time minus the file
  system's resolution is hashed at every check until a later stamp of it is older. The capture time is a time of the
  file system (the change time of a file the same step wrote: the save's files, or `.oecclock.tmp`, written and
  removed by a save before it lists the folder), never the clock. Reading a project writes nothing: the stamps of a
  read have no time, so the next check hashes their files. The resolution is 2 s when every listed time of the folder
  is a whole second (FAT, some shares), otherwise the coarsest of 100, 10 and 1 ms the listed times show. Each stamp carries its own time, so writing the table later (the
  cache a minute after a save) cannot make a racy stamp look clean.
- **Left open:** on Windows the listing gives no file ID or `ctime`, so a file restored with the same size and the
  time of its stamp (a copy tool that keeps times) is missed until its next change; Unix catches it by `ctime`.
- **Hashes on disk** (owned here; plans 3.25 and 3.26 and storage.md point to this PR): `journal/folded.json` gains
  `"blake3"` beside its SHA-256 `"hashes"`, which stay for the files written, so a build before this one keeps
  finding only the files really changed; they are dropped later ([question 8](#open-questions-for-the-maintainer)).
  No layout is raised: the hashes are not in the project files, and embedded files keep their SHA-256 names. A
  `Tracked` keeps its BLAKE3 stamps under the new key `stamps`; one stored before (SHA-256 stamps under `files`) is
  compared once by SHA-256 at the next save, and a build before this one finds no `files` in the new form, so the
  files are unknown to it and never falsely its own. The project folder records the stamps in PR 1 but still reads
  every file at open; skipping unchanged files comes with the cache (PR 2).

### 2. The cache file (3.27)

`.cache/open.bin`, written through the file system layer with `write_atomic`:

| Part | Content |
| --- | --- |
| Header | Magic `OECOPEN`, cache format version, program version and build ID, `storage::LAYOUT`, `FOLDER_LAYOUT`, codec, the canonical path of the folder, the folded sequence number (3.26), a keyed BLAKE3 hash of everything after it, the length of each part |
| Stamps | Section 1, as of the save or fold the sections show |
| Sections | One per source file: the index fields, each page's engineering, each record group or record file, each `data/<area>.json`, each library item; the converted model in the store form (identifiers as IDs, not resolved), not the JSON |
| Indexes | One section per named open-time index, each with its own version (section 4) |

- **A miss is never an error:** any mismatch of the header (format, version, build ID, layouts, codec, folder path,
  sequence number) or of the keyed hash is a miss: the folder is read from its files and the cache written anew.
- **Keyed to the user and the folder:** the hash key is a random key per user in the settings folder (in the
  browser, in the origin's storage). A cache copied with a folder, planted by another user on a share, or made for
  another folder is a miss, so the files always win over a cache this user did not write here.
- **Sections by file** give the two things an open needs: a changed file replaces only its section, and the sections
  are decoded on all threads (`parallel::par_map`), each thread inside the reading switches of the model
  (`structure_refs::reading` and the document reader). Identifiers are resolved once on the assembled model
  (`resolve_structure_refs`, `resolve_names`), so a renamed structure row reaches every page without touching its
  section.
- **Codec: MessagePack with named fields** (`rmp_serde::to_vec_named`, `Serializer::with_struct_map`) through the
  model's serde derives. The model needs a self-describing form: `#[serde(flatten)] extra`, two `untagged` enums and
  about 900 `skip_serializing_if` rule out positional forms (`bincode`, `postcard`, and MessagePack's own default of
  structs as arrays, where a skipped field shifts the next value into the wrong field). Derive-based formats (`rkyv`,
  `bitcode`) would need a second derive on every model type. PR 2 measures JSON in one file (no new crate) against
  named MessagePack on 5,000 pages and takes MessagePack only if it opens at least twice as fast
  ([question 1](#open-questions-for-the-maintainer)); the header's codec keeps both readable.
- **Not in the cache:** graphics (a page section holds the engineering; its graphics file has only its stamp).
  Not compressed at first ([question 4](#open-questions-for-the-maintainer)).
- **Build ID:** `OPENECRAFT_BUILD_ID` when the build sets it (CI and the Docker builds pass the commit they already
  know as a build argument), else the git commit and a dirty flag from a build script, else in a release build the
  program version alone; a debug build without any writes no cache ([question 2](#open-questions-for-the-maintainer)).

### 3. Open with the cache (3.27)

1. Read the manifest (as today), then `open.bin`; check the header and the keyed hash.
2. List the folder and check it against the stamps (section 1).
3. Unchanged files: their sections. Changed, added or removed files: read and parsed alone into their section (a
   page into a `Page`, a group file into its records, an area into its field, the index into page order and the
   small fields) and checked for merge markers (`integrity::check_markers`), as today only for changed files.
   `Loaded::changed` names them as today. *As built (PR 3):* PR 2 keeps everything but the pages in one section
   (`sections::REST`), so a changed file other than a page or graphics file reads all files but the pages into that
   section (`storage::join_rest`); a changed page file is its section as it stands (the files and the sections share
   the store form in JSON), and the index always gives the page order. The cache written after an open takes its
   sections from the files the same way (`sections::of_files`), not from the normalised project, which lacks what
   nothing used at that moment. A section per record, area or library file
   is left for later.
4. A changed file that cannot be applied alone (an older layout, one that needs `archive::convert`) reads every file.
5. The model is assembled and its identifiers resolved; the indexes of unchanged inputs are taken and the others
   rebuilt (first version: all of them when any file changed); the save's tracking is filled from the stamps.
6. With 3.26: the journal is replayed after the folded sequence number the header and `folded.json` agree on.

### 4. Open-time indexes (3.27, with 3.14 and 3.15)

The indexes the engine builds on every open are named and kept in the cache: what `Project::normalize` derives
(device IDs, `fix_next_id`, the pins of symbols, part assignments), the symbol table, and later the indexes of
storage.md ("Indexes at open"). PR 5 first measures the open in phases (list, read, parse, convert, resolve,
normalise, session indexes, analysis) and caches what is a pure function of the files, largest first.
**Assumption:** `normalize` and the session's indexes are a large share of an open from one JSON text.

*As built (PR 5):* the phases are marks of `openecraft_base::phases` (measured only when a caller asks: the speed
benchmark, tests, `OPENECRAFT_CACHE_LOG`). At 1,000 pages on the memory file system an open from the cache took about
260 ms, of it normalising 58 ms, the largest phase that is a pure function of the files (decode 30 ms, resolve 25 ms;
the rest is reading, listing and checking). The indexes are parts of the cache after the sections, named
`index/<name>/<version>` (`storage::indexes`, cache format 3), each saying which files feed it (`Feeds`); an open with
changed files keeps only the indexes none of them feeds. The first, `normalised`, holds the counter of ids and what
tells its sections (pages, device IDs); it is written by a save, only when normalising the project changes nothing (an open
of the files writes the files' sections as they stand and no index), and an open from the cache that takes it does
not normalise. The references to devices and cables (`DeviceRef`, `CableRef`) are
not in the sections and take no part in `==`, nor do the ids the rows of the device tables are kept under: taking the
index keeps the rows under the ids of their devices (`Project::adopt_device_ids`) and binds the references
(`Project::bind_devices`), and the index is written only when that gives them as normalising does
(`Project::bound_ids`, `Project::device_tables_agree`); the tests compare both for the cached open and the files.
`Feeds::Pages` includes `project.json`, which holds the order of the pages, and `data/` and `documents/`, whose rows
(the levels of the structure, by id) and files a page names and its read resolves.
Every file feeds it: a patched cache has none until it is written
whole again (a save, or PR 4's background write). The symbol table measured 0 ms (built from the user symbols only
when used, and no longer at an open from the cache), so it has no index; neither do the session's indexes, which
the session builds lazily, or the analysis (2.11). The session normalises once more (`Session::new`, `replace`,
about 45 ms): left for a follow-up that hands the session the store's normalised project; until then an open in the editor is
no faster, so the changelog claims no speed. Building the index clones and normalises the project inside the cache
write, which is synchronous until PR 4 moves it to the background with the rest of the write. 3.14 and 3.15 have no
indexes on this branch yet; they join `storage::indexes::INDEXES`.

### 5. Writing the cache (3.27)

- **The saved state only:** the cache shows the project as the last save or fold wrote it, never a later edit: the
  save hands the writer the project it wrote (as `Tracked` keeps `last`) with the stamps it took, and the header
  records the folded sequence number. An edit after the fold lives in the journal only, so a reopen applies it once.
- **Off the UI thread:** on desktops a job of `openecraft-jobs`, writing section by section into the temporary file
  of `write_atomic`; a newer write cancels an older one (`Slots`). In the browser the OPFS worker of 3.30 writes and
  decodes the cache, not `openecraft_jobs::Runner`, which runs inline there. A cancelled or failed write leaves the
  old cache.
- **When:** after an open that read files, after a save or fold at most once a minute, and on close.
- **Who:** the program that writes the folder (the host of [plan 3.26](3-26-operation-journal.md), decision 5); a
  client or a read-only open reads the cache and never writes it.
- **Never in the project:** `ignore_own_files` adds `/.cache/` (with `/.session/`, `/.save/`, `/output/`) to an
  existing `.gitignore`; archives and backups leave `.cache/` out; `Reorganise` deletes it.

### 6. Graphics on demand (3.3)

- **In memory:** the five graphics fields move into `PageGraphics`, held by `Page` as a private `Drawn`: loaded
  (`Arc<PageGraphics>`, copied on write), loading, or on disk. A page on disk holds a cell shared by all its clones
  (the file's stamp, the folder's `GraphicsSource`), so loading through any clone loads it for the undo steps that
  share it. A reader cannot forget to load: the fields are not reachable otherwise. (Rejected: fields left empty until
  loaded; a reader or a save that forgot would see or write an empty drawing.)
- **Accessors:** `pg.graphics()` (loads synchronously; for jobs, commands and exports on desktops),
  `pg.graphics_mut()`, `pg.graphics_ready()` (the loaded graphics, or none and a load requested, after which the
  front end repaints; what the canvas uses, so drawing never waits on the disk, also in the browser, where the OPFS
  worker loads), `pg.graphics_if_loaded()`, `pg.has_graphics()` and `Page::with_graphics` (loads for one call and
  keeps nothing that was not loaded before). In the browser a synchronous load of a page on disk is a debug
  assertion: a command that needs the graphics of pages asks the session to load them first.
- **Same file forms:** `Page`'s serde form is unchanged (`.oec`, the exchange form of plugins and the split files,
  byte for byte; a test over every example), so serialising a page loads its graphics.
- **Cheap copies and comparisons:** two pages on disk from the same stamp are equal without loading, so undo
  snapshots, the history's base, the query inputs and `engine::diff` never load a page they did not change.
- **Opening:** the folder store reads the engineering files only; a page with a graphics file is on disk. `.oec`,
  `.oecz` and a folder picked in the browser are read whole, as today.
- **Loading:** `GraphicsSource::load(page)` reads the graphics file and the `documents/` files it names (embedded
  documents and pictures are no longer read at open) and counts the load (`loaded()`, read by the done-when test).
  A file whose hash differs from its stamp, or that is missing (git removed the drawing: no file means no drawing),
  was changed by another program: the page takes it (an empty drawing for a missing file), is reported as changed as
  `Loaded::changed` does, and stays editable. A file that exists and does not parse marks the drawing failed, shown
  on the page; its graphics file is never written until it loads.
- **Unloading:** graphics equal to their file of pages not shown are dropped after the most recent N pages (an LRU,
  [question 5](#open-questions-for-the-maintainer)); undo steps that hold an older `Arc` keep theirs.
- **Saving:** a page whose graphics are on disk or unchanged writes no graphics file (`Changeset` compares
  `engineering_eq` and the graphics' `Arc` or stamp, never by loading). Before a save removes or overwrites a graphics
  file whose cell is not loaded (a page deleted), it loads the cell, so an undo of the delete still has the drawing.
- **Save as and other targets:** Save as into a folder copies the graphics through `with_graphics` and then rebinds
  every page on disk to the new folder's source and the stamps the save took; Save as `.oec` or `.oecz` loads them
  into memory. A reopen or branch switch replaces the project and its source as today.
- **IDs:** `fix_next_id` takes the highest ID of each graphics file from its stamp; without a cache it takes the
  counter kept on the computer ([3.28](../phase-3-project-file.md#3-28)), and without either the graphics files are
  scanned for their highest ID before the project can be edited (a first open of a clone).
- **Revision marks** compare the engineering with `engineering_eq` and the graphics by hash: the stamp's hash of
  graphics on disk or unchanged, the hash of the canonical graphics file of changed ones, against the hash of the
  released page's graphics (computed once per revision). No page is loaded for the marks.
- **Analysis and search** never call `graphics()`; free texts are engineering (3.25 PR 2). **Assumption:** no other
  built-in check or report reads a graphics field; PR 7's reader list confirms it.
- **External plugins** (an extension point first, as AGENTS.md asks): a check, report, export or command declares in
  its manifest entry that it needs no graphics (`"graphics": false`, default true for compatibility); the host then
  sends the engineering form only. After a command's answer, graphics are compared by the hash of their canonical
  file with the stamp, so unchanged ones stay on disk. In the `Registry`, the external protocol, `docs/plugins.md`
  and every front end; `API_VERSION` is not raised (an old plugin omits the field).
- **Whole-project readers:** PDF, SVG, DXF, print, page pictures (3.19), archives and the project comparison
  (`compare.rs`) run as jobs through `with_graphics`, so memory stays bounded. The data check after a merge
  (`changed_note`) loads only the graphics files that changed.
- **Engine:** an operation on a graphics object goes through `graphics_mut`, so a command line or MCP edit, or a
  journal replay (3.26), of a page on disk loads it first.

### 7. Split projects and the project server

`.oecp` projects get the shared stamps of section 1 (BLAKE3, links, the racily clean rule) in PR 1, and PR 7's
accessors with everything loaded, but no open cache and no graphics on demand: they stay fully loaded until question
3 of plan 3.1 is decided. The project server, which keeps its shared projects in that form, likewise
([question 6](#open-questions-for-the-maintainer)).

## Steps (each a pull request: buildable, tested, editor, CLI/MCP and website work as before)

**PR 1 (M). One table of stamps.** `storage::stamps` from `Stamp` and `on_disk`, used by `Tracked` and in place of
`Seen`; BLAKE3, `ctime` and inode on Unix, links (hashed at every check, written through), the capture time per
stamp (none for reads, which write nothing); `"blake3"` in `folded.json` beside
the SHA-256 hashes; `MemoryFs` gets a coarse clock (2 s steps) and links. Tests: an unchanged folder hashes nothing
(reads counted on `MemoryFs`), a touched file with the same content changes only its stamp, a same-size edit in the
time step of a stamp's capture is found when the table is written a minute later, a linked library file whose target
changes is found, a `.oecp` folder gets the same rules, a build before this one reading the new `folded.json` sees
only the files really changed, an old stored `Tracked` is migrated by SHA-256 at its first save and a build before
this one finds the new one unknown, reads write nothing, a save writes a linked file into its target.

**PR 2 (M). The cache file.** Section 2: header, stamps, sections in the store form, the keyed hash, named
MessagePack measured against JSON, the build ID with `OPENECRAFT_BUILD_ID` in CI and the Docker builds; a full hit
assembles the model on all threads and resolves it, a miss reads the files and writes the cache; `/.cache/` added to
existing `.gitignore` files. Tests: the project from the cache equals the project from the files for the demo and
every example, a cache of another version, build ID, layout, folder or user is rebuilt, a truncated cache and one
with a flipped bit are rebuilt without an error, a folder with the `.gitignore` of an earlier build ignores
`.cache/` after the first open, `.cache/` is not in an archive or backup; the editor-web image's check script
(`installer/docker/check-editor-web.sh`) asserts that the build ID is set.

**PR 3 (M). Changed files patch the cache.** Section 3 steps 3 and 4. Tests: a checkout that changes three pages
reads three files, a page added and one removed, the page order changed through the index, a group file changed by a
merge, a structure row renamed in its file only changes the identifiers on every page, a file of an older layout
reads every file, a file with merge markers is refused as today. As built: "reads three files" counts the page files
(the index is read for the order at every patched open); a changed file outside `pages/` reads all files outside
`pages/` (step 3).

**PR 4 (M). Written in the background.** Section 5: the saved state, the job, the times, the writing program only,
cancellation; the editor's open of a folder moves to a job too. Tests: the UI thread never waits on a slow file
system (a `MemoryFs` that sleeps), a write cancelled halfway leaves the old cache valid, a read-only client never
writes the cache, an edit after a save then a cache write and a kill reopens with the files' project (with 3.26: the
operation applied once), a save followed by an open reads no file.
*As built:* an open or save hands a `cache::Write` of what the files held (the project and the stamps it read or
wrote) to the writer of the process (`cache::write_in_background`; the editor installs one on its jobs runner, a
`Slots` entry per folder; without one, the command line, the write runs at once). The save's write takes the time of
the file system and stamps the files again when it runs, so a file changed in between keeps the save's stamp. A write
appends section by section to its temporary file and stops at the next section when cancelled or when a newer write
of the folder was handed out (a number per folder, checked again under a lock before the rename), removing its
temporary file. Deviation: the editor's commits write only the files that changed, and the project in memory is not
always what they leave (a normalised open, a file of another program kept, a group file merged), so the cache after
commits is not encoded from the project but refreshed from the files (`ProjectFolder::refresh_cache`: the files changed
since the cache are read into their sections as section 3 reads them), at most once a minute after a commit and as a
step of the closing window; a full save still hands over the project it wrote. The writer of the folder is the process
that read it to edit (`load`); a read (`peek`) never hands a write over. The editor reads a project folder as a job and
shows that it reads it instead of the project until it is read. Tests: a `MemoryFs` on a share that sleeps and stops
for `.cache/` (the save returns, the old cache stays until the write ends), a write cancelled after its temporary file
was begun, an older write stopped by a newer one, a read-only client, a save, a commit, its write and a kill, a save
followed by an open that reads no project file, a commit that kept a file of another program, and in the session one
cache write per minute and the last at the close. With 3.26 (not on this branch): the cache records the folded
sequence number and the journal is replayed after it, so the operation after the save is applied once; here the
commit's files give it. After review: "on close" is best effort as well: the closing window waits for the last refresh
at most three seconds, then asks it to stop and closes (a write stuck on a share ends with the process; the old cache
stays). A refresh runs the write of its read inside itself, under its own number and cancellation (`Writer::within`),
so a save handed out while it reads wins and a cancel of its job stops it; a stopped write never removes `.cache/`,
which a newer write may have begun in. A commit left due when another project replaces the folder's is handed over
then, and the close uses the folder of the last commit (no manifest read on the UI thread). Opens dropped onto the
window or read while a folder is read wait for it, so the last choice wins. The editor installs the writer before
its window opens (`App::write_caches_beside`), not in `App::new`, so the editor's tests keep writing at once. Tests
added: a hung last write does not hold the close, a save during a refresh's read stops the refresh, a refresh
cancelled while it writes leaves the old cache, an open write stopped by a save leaves `.cache/` to it, a commit
hands its write to the session's writer and a replaced project hands over the due one, a project dropped while a
folder is read opens after it, and building an `App` installs no writer. After the third review: the close also waits,
within the same three seconds, for the writes already handed to the process writer (the first commit of a minute, an
open that read files, a save: `cache::background_writer`, `Writer::busy`); a refresh takes the cache context of its
commit to the thread it runs on; a folder opened with File › Open replaces the project in front when it was chosen,
not the one in front when its read ends; the page of the last session waits for the folder read again at the start;
an open stopped by the close question is told. Tests: the closing writes are written (the caches of both project
windows), the close waits for the writes handed over and not longer than its limit, a frame during the read keeps the
last page, File › Open in a project window replaces that project.

**PR 5 (M). Open-time indexes.** The open measured in phases; `normalize`'s results and the symbol table first, as
named and versioned sections; the indexes of 3.14 and 3.15 join as they are built. Tests: the indexes from the cache
equal those built from the files for every example; a changed file rebuilds the indexes it feeds. As built: the
symbol table measured nothing and has no index (section 4).

**PR 6 (S). Benchmark and memory.** `speed.rs` writes the bench project as a folder and times an open from files and
from the cache at 1,000 and 5,000 pages (limits measured plus half, lowered as work lands); a counting allocator in
the bench reports the bytes of an open project; storage.md gets the results, also on a share. Done-when 1 and 5.

**PR 7 (L, in parts). `PageGraphics` behind accessors.** The reader list in storage.md (every read and write of the
five fields by crate and kind: drawing, editing, export, comparison, IDs, and the readers inside the analysis:
`revision::compare` with `document`, `options::item_ids`); the accessors of section 6, `graphics_ready` included,
added while the fields stay; the readers moved crate by crate (one S pull request each), with a ratchet file
`graphics_fields.txt` in the conventions tests counting direct field uses per file (as `legacy_writes.txt`); the last
part makes the fields private. Everything stays loaded. Tests: the `.oec` and split files of every example are byte
for byte unchanged, an edit of a shape copies one `Arc`, a `.oecp` save writes no graphics file for an unchanged
page, the ratchet fails a new direct use.

As built (#615, #666, #730, #736, #761 and the last part): the readers moved crate by crate; the last part moved
those of `openecraft-model` (`engine/object`: the lists of `page_objects!` are given as a read and a write path, the
drawn ones `graphics().shapes()` / `graphics_mut().shapes_mut()`; `graphics`: layers of drawn items; `options`:
`take_list!` and `put` of parked content) and the editor's `app/pages_ui` (a page's document saved), then made the
five fields private. They stay fields of `Page`, not yet a `Drawn` (PR 8 brings it with the on-disk state), so serde,
the store form and equality are unchanged: the `.oec` and split files of the demo and every example were compared
byte for byte before and after (by hand); `storage::graphics`'s `the_drawn_fields_keep_their_file_forms` pins the
`.oec`, engineering and graphics forms of a page with every drawn field (it passes on the commit before as well), while
`every_example_writes_the_same_files_through_the_accessors` only shows that the accessors write what the fields hold,
in one build. Only `model/page_graphics` names them; `graphics_fields.txt` lists it alone. A struct literal of
`Page` with `..` outside `model` no longer compiles (private fields), so the few that remained (tests, the page
properties' `PageFields::page`, `routing3d::queries::view`, the check of enclosure models, `revision`) build the page
with `Page::new` or `Page::default()` and set fields. The engineering comparison of the split files
(`storage::graphics::engineering_eq`), which names every field of `Page` so that a new one does not compile until it
has a side, moved into the model as `Page::same_engineering`, where the private fields can be named. The side of
every field is listed in the model's `page_graphics` test `every_page_field_has_a_side`, which destructures `Page`
whole (a new field does not compile there until listed), compares the drawn ones with `PageGraphics::FIELDS` and reads
`same_engineering` to see that it leaves out exactly those and compares every other field. The whole-project writers
of the model (`graphics::for_each_layer_field`, `options::take`) take `graphics_mut()` of every page, and
`page_objects!` and the layer lists read `graphics()` of every page; free today, PR 8 has them look before they load
or copy (a read before the write, or `has_graphics()`), so that a rename of a layer or a parked option does not load
and rewrite the graphics of every page.

**PR 8 (M). Graphics loaded on demand.** The on-disk and loading states, `GraphicsSource` with its counter, the folder
open without graphics files, missing and damaged files, foreign changes at load, the LRU, saves that never write
unloaded graphics and load before removing, the IDs, and the revision marks by hash. Tests: done-when 3 (5,000 pages,
one page shown, `loaded() == 1`), done-when 4 for the built-in analysis (every example, a released revision
included, with a source that panics), the revision marks equal the whole-page comparison on the examples with
drawing changes and without, an edit of the engineering of a page on disk writes no graphics file, a graphics file
changed after the open is reported, a branch switch that removes a graphics file leaves an empty, editable drawing,
a damaged graphics file is never written over, an unloaded page deleted, saved, undone, saved and reopened keeps its
drawing, a new shape never takes the ID of an unloaded one.

As built (PR 8, first part): the on-disk state is not a `Drawn` enum beside empty fields but an optional
`DiskCell` beside the five fields (`Page::disk`, skipped by serde): loaded pages keep their fields as before, so the
file forms and the accessors' borrows stay; a page on disk has empty fields and its cell (source, page ID, stamp hash,
`Summary`, `OnceLock` of the loaded drawing). An edit takes the drawing into the fields (no `Arc` copy on write yet).
`Page`'s serde is derived as `Page::serialize` / `Page::deserialize` (`remote = "Self"`) and wrapped by the traits,
which load a page on disk for the call; `PartialEq` is `same_engineering` plus the drawing, by cell when both are the
same file. Deviations: the open still reads every graphics file once, for its stamp and the `Summary` (the drawn IDs
that `fix_next_id`, `object_ids`, the check of duplicate IDs and the engine's search take without loading; the
counter of 3.28 and PR 11's stamps will spare the read), but parses no drawing and reads no embedded file it names;
`graphics_ready` loads at once (one file; in the background with PR 12); the revision marks load a drawing, for one
call, where the hashes differ, so that their changes stay item by item (none is loaded for a drawing that is the
release's); a whole save removes no embedded file while pages are on disk (their files are not in the split). Save as
into another folder, `.oec`, `.oecp` and archives load every drawing (`graphics_left_on` names the one folder whose
files stay), as do the layer lists (`layer_names`, `layer_count`) and the other whole-project readers of PR 9; the
layer renames and parked options read before they take a drawing for the edit. The LRU drops drawings in the project
and the history's committed copy; the analysis' query inputs keep the clones they hold until their page changes.
Left for later: a load-time change is reported by `FolderGraphics::take_changed` but no front end shows it yet; the
loads in the background (`graphics_ready` without waiting); rebinding the pages a save wrote to their new files (an
edited page stays loaded until the next open).

As built (PR 8, after review): a drawing whose file cannot be read is never written without it: `Serialize` of the
page fails (`.oec`, archives, a revision snapshot), as does its graphics file in the split files of any save but its
own folder's (Save as, `.oecp`), naming the page and the file; a file damaged at the open has a `Summary::unread`
(the page is not empty; its drawn IDs stay unknown until it is repaired). The session lets go only of drawings of
the folder it saves to (`Session::drawings`) and only while their files hold what the folder last read or wrote
(`GraphicsSource::holds`): after Save as the pages keep the drawings they loaded instead of a rebind (PR 9), and an
undo across a save is not replaced by the file. The `Summary` holds the layers of the drawn items, so the layer lists
load nothing and a rename loads only the pages it changes. The revision marks keep the changes of a drawing that
differs from the release by the hashes of both sides (`revision::Drawn`): a refresh loads it again only when it
changed. The load-time changes reach the user as a session note (`Session::take_notes`), once per file; a damaged
graphics file of a deleted page stays while an undo step holds the page. Equality of two cells of one file is
symmetric when either load failed.

As built (PR 8, second review): a whole-project reader that meets a damaged graphics file marks the drawing failed
(`with_graphics`, `try_with_graphics`), as `graphics()` does; every exporter of `Plugins` runs inside
`page_graphics::drawings_read`, so an export that read such a drawing (PDF, SVG, DXF, …) fails naming the page instead
of writing it empty, while one that reads no drawing runs; the revision marks mark no drawn change of an unreadable
drawing and keep nothing of it. The command state of Reload reference drawings asks `ref_drawing::any`
(`drawn_counts`) instead of reading every drawing each frame; `options::item_ids_mut` (the repair of duplicate IDs,
renumbering copies) reads the drawn IDs first and takes a drawing only when one of its IDs changes. The LRU also lets
go of the drawings in the session's copy of the folder (`stored`, which shares the cells), and the pages of second
views count as shown (`Session::show_also`). The folder sources are held weakly by the process. Left as known: a page
on disk answers its drawn IDs from the summary of the open, so a graphics file another program changed after the open
can bring an ID that `new_id` gave meanwhile; the check of duplicate IDs finds it once the page is loaded and the repair
renumbers it (the counter of 3.28 removes the case). Save as, `.oec`, `.oecp` and archives still load every drawing
into the shared cells (PR 9); the next page that leaves the 32 shown last drops them again.

**PR 9 (M). Whole-project readers and Save as.** Exports, archives, the project comparison and the data check
through `with_graphics` on jobs; Save as rebinding. Tests: exporting 5,000 pages keeps at most N graphics loaded, an
archive of a folder with pages on disk equals the archive of the loaded project, Save as into a new folder then
deleting the old one shows every page, Save as `.oec` holds every drawing.

As built (PR 9): the whole-project readers read a drawing on disk for one call and keep none loaded:
`render::draw_page` (SVG, PDF, DXF, print, page pictures, the PDF of an archive) takes the drawing through
`with_graphics`, while the canvas' `draw_page_with_core_labels` keeps `graphics()` for the page shown; the split files
of every save but the folder's own (Save as, `.oecp`, archives) through `storage::graphics::file_of` and
`same_drawing` (`try_with_graphics`) instead of `graphics_checked`; `.oec` already wrote through
`try_with_graphics`. The project comparison and the data check needed no change (hashes and summaries; tested). Exports
already ran on jobs in the editor (`start_export`, a snapshot of the project); the archive of the Projects pane now
runs on one too. Save as: a `DiskCell`'s source and hash can change (`DiskCell::rebind`, behind a lock), so a rebind
reaches every clone (pages, undo steps, the session's copy of the folder, the analysis' inputs) without finding
them; `GraphicsSource::cells` lists the live cells of a folder. `FolderGraphics::adopt`, called by
`Session::attach_store` and the command line after a save into a folder, rebinds each cell of the other folders whose
drawing the new folder's file holds (equal hashes, or read once and hashed: no cell loaded) and loads the others (undo
steps of pages the new folder lacks); edited drawings held in memory go on disk where the files hold them
(`FolderGraphics::binder`, `Project::bind_graphics`, in the project, the history's committed copy and the copy of the
folder alike, so that they stay equal without loading), also when a page leaves the 32 shown last. Saved as `.oec` or
`.oecp`, `layout::hold_drawings` loads the drawings on disk (the file holds them all). A page on disk not loaded and
one in memory compare by the file's hash before loading (`Page::same_graphics`). Deviations: a cell loaded from a file
whose bytes differ from the new folder's (an older form) stays loaded instead of rebinding; the done-when test counts
loaded cells (`FolderGraphics::held`) after an export of 5,000 pages, not the peak during it (one drawing per page
read, dropped after its page).

As built (PR 9, review): `adopt` and `hold_drawings` take the folder the project was saved to before (the
session's `drawings`, the command line's earlier path), whose cells undo steps or the history may hold when no page
of the project is still on disk there. A read that keeps nothing (`with_graphics`, `try_with_graphics`: exports and
archives on jobs) and the load of a cell take a lock of the cell in turn, so a job never reads a graphics file that a
save wrote after loading the cell (`FolderGraphics::keep`), and never takes it as changed by another program.
`attach_store` loads the drawings on disk only when the project was saved to a file (not a folder): a project
detached from its folder (an upgrade declined, a folder that failed to open) keeps them on disk.
`ref_drawing::all` loads only the pages whose summary counts a reference drawing. Not changed: the binder of the
pages leaving the 32 shown last needs no guard for a write in flight, because a folder's files are written on the
session's thread (`flush_store`), which records their hashes before it returns.

As built (PR 9, second review): `.oec` did not write through `try_with_graphics` after all: every writer of a
project file called `Project::to_json`, which turned the serialize error into an empty file. `Project::try_to_json`
returns it, and the writers of a whole-project file take it: Save and Save as `.oec` (desktop and browser), the command
line's `save`, `convert`, `extract_subproject` and vault upload, `projects::write_new` and batches; `archive_with`
(its fallback as one project file) and `archive::pack` (autosave, the state at exit) return a `Result`, and a project
that cannot be packed leaves the last autosave as it is. The archive job of the Projects pane reads the `models/`,
`library/` and `history/` files on the window's thread (`ProjectFolder::beside_project`) and writes the archive with
them on the job (`archive_beside`), so the window's saves meanwhile change nothing of it. `Adopted::failed` (and
`hold_drawings`, which returns an `Adopted` now) counts the drawings of undo steps whose file in the old folder cannot
be read; the editor notes it and the command line warns: keep that folder. A rebound cell leaves the list of its old
folder (`GraphicsSource::forget`), whose `held` and `keep` no longer count or load it. The binder compares the
drawings in memory with the folder's files when a page leaves the 32 shown last only after a write to the folder since
the last comparison (`Session::store_writes`), so a folder that cannot be written does not serialize every edited
drawing at each page change (`FolderGraphics::compared` counts them).

**PR 10 (S). External plugins without graphics.** The manifest field, the engineering form, the hash comparison of a
command's answer; `docs/plugins.md`. Tests: done-when 4 with an external check declaring `"graphics": false`
registered in a `Plugins`, an external command that changes one field writes one page file, an old plugin without
the field still gets the whole project.

As built (PR 10): the field is `"graphics"` of an entry of `describe` (command, check, report, export, prompt;
importers and mergers send no project), with `"graphics": false` in `plugin.json` as the default of the plugin's
entries; without either an entry reads drawings, as before. No `Registry` field: an in-process plugin gets `&Project`
and loads only what it reads through the accessors, so only the external protocol needed it. The engineering form is
`graphics_apart` around the project's serialisation, with `revisions` and `baselines` written whole again (their pages
are never on disk and their drawings are needed by the revision marks of the answer). The answer of a command goes
through `answered_project`: `Page::keep_drawing_of` gives each page the drawing of the page sent with its ID (in order
where old files repeat IDs) when it answered none in the engineering form, or when its drawing hashes as the sent
page's graphics file (`DiskCell::hash_of` against `file_hash`, no load); a drawing the plugin changed, or one it
answered for a page sent without it, stays as answered and is written. The engine's `diff` loaded the drawing of a
page on disk whose engineering changed (`copy_objects` of `page_change` copied every list through `graphics_mut`); it
now skips the drawn lists of two pages of the same file, as `page_ops` did. Tests: done-when 4 for an external check,
report and export with a source that panics (`an_external_check_that_needs_no_graphics_loads_no_drawing`), one
field changed by a command writes one page file both without graphics and for an old plugin (by hash), an old plugin
gets the drawings, a command without graphics, its undo and redo load nothing, the model's `keep_drawing_of` cases and
the engine's diff of a page on disk.

As built (PR 10, review): the engineering form leaves the drawings out of every page, also those of `revisions` and
`baselines` and those parked by `model_options`: the snapshots of a revision or baseline made in the session are
clones of the pages and share their disk cells, so writing them whole loaded every graphics file per request (and a
damaged one made `revisions` null), and parked pages lost theirs under `graphics_apart` without being given them back.
`Project::keep_drawings_of` (model, `page_graphics.rs`) now gives the drawings back everywhere: pages and parked pages
matched by ID across both (a command may park or unpark a page), the pages of a revision or baseline with those of
the one of its name, else with the pages of the project; a revision or baseline that stays as sent shares its `Arc`
again. In the engineering form a drawing answered for a page sent without one is refused with an error naming the
page, instead of replacing a drawing the plugin never saw. The old-plugin path still compares the re-serialised
drawing with the hash of the file's bytes: a file written by an older version does not match, so its page is loaded
by the diff, which finds the drawing equal and leaves the cell of the page as it is (a cost of one load, as the
request of such a plugin already had: it got every drawing).
Tests: `the_engineering_form_loads_no_drawing_of_revisions_baselines_or_parked_pages`,
`a_command_without_graphics_keeps_the_drawings_of_parked_and_snapshot_pages`,
`a_command_without_graphics_that_answers_a_drawing_is_refused` (`openecraft-api`) and
`an_answered_project_keeps_the_drawings_of_pages_moved_into_parked_pages_and_revisions` (model).

As built (PR 10, second review): a revision or baseline of the answer was paired with the one sent by its name
alone, and one without a namesake took the drawings of the live pages: a command without graphics that renamed
revision "A" gave it today's drawings, and of two baselines named alike the second took the first one's. They are now
paired by name in order of occurrence, a renamed one with the next one sent that no name took (`pairs`), and the pages
of a paired one keep only the drawings of its own pages; only a revision or baseline the command adds falls back to
the pages sent. A page answered under a new ID stays a new page without a drawing (it cannot be told apart from a
delete and a create), which `docs/plugins.md` now says, as it says that a command without graphics cannot draw on a
page that exists and declares `"graphics": true` to do so.
Test: `renamed_and_namesake_revisions_and_baselines_keep_their_own_drawings` (model).

**PR 11 (S). Cache and graphics together.** The stamps' graphics entries (highest IDs) feed section 6 on an open
from the cache; the benchmark opens 5,000 pages from the cache, shows one page and reports loaded pages and memory.
Done-when 1 and 3 together.

As built (PR 11): the cache's part of the files (`cache::Files`) gains `drawings`, by page a `cache::Drawn`: the
hash of the graphics file, its `Summary` (drawn IDs, counts, layers, document) and the embedded files it names. An
open that keeps the drawings on disk (`load`, a refresh) takes the record of a file whose stamp has its hash and
reads no graphics file at all, only checking that the embedded files named are there (one gone is a miss, as
before); a file without a record or of another hash (changed since: a patched open) is read alone for its record.
The records come from what the open read: the read of the files (`Drawn::of` of each file), the cache, and for the
writes after a save from the project (`FolderGraphics::drawings`: a page on disk not loaded gives what the open knew
of its file, the folder source keeping the embedded names; a loaded page the canonical file of its drawing when that
has the stamp's hash; any other page none, so the next open reads its file). A cache of the build before (no
records) reads the drawings once and is written again with them (a restamp). The highest drawn ID of the records
passes the ID counter at `put_on_disk`, as `fix_next_id` does for a whole read (a graphics file another program
changed may bring a higher ID). Deviation: the stamps table itself is unchanged; the records sit beside it in the
same part. A read-only open (`peek`, `load_to_save`) still joins the drawings and reads their files. The speed
benchmark opens the folder from its cache, shows one page (loads its drawing) and prints the drawings loaded, the
pages still on disk and the bytes of the open project (a counting global allocator in `speed.rs`); it asserts one
drawing loaded. Tests: the 5,000-page project opened from its cache reads fewer than 50 files (no page or graphics file)
and showing one page loads one drawing (done-when 1 and 3 together, `drawn::tests`); an open from the cache reads no
graphics or embedded file, a drawing changed since is the only one read and the patched cache knows it, an embedded
file of a drawing gone is a miss, a cache without records learns them.

As built (PR 11, after review): the benchmark project draws nothing, so the step found no page on disk and failed at
every run; it now opens a copy with a line drawn on every page (a folder of its own, opened twice first so that its
cache is written and its stamps clean), through a file system that counts the page and graphics
files read and asserts none read by the open and one by the page shown (a miss, or records the cache lost, read
them all and fail it), with one load; it runs as many times as the other folder steps and reports the median. The
counting allocator counts only while the open project is dropped (the bytes it frees: what it held, without the
stamps the process keeps for the folder's saves), so the other budgets pay one read of a flag per allocation.
`FolderGraphics::drawings` gives the record the open made for every page still holding the file it read, loaded or
not, a damaged file's too: the open after a save no longer writes the cache again for it. Tests: a save records a
damaged drawing and one shown as the next open makes them; a drawn ID known only from the cache (another program's,
after the patched open and from the cache) is never handed out again. The two 5,000-page tests are in the slow list
of the `quick` nextest profile.

As built (PR 11, second review): a graphics file another program changed after the open reaches the ID counter when
its page is loaded, not only when the change came before the open: `FolderGraphics::load` notes the drawn IDs of a
file whose hash is not the stamp's in a `DrawnIds` of the source (counters by client), which `put_on_disk` shares
with the project (`Project::share_drawn_ids`, kept in `IdFloor` beside the counter: never compared, cloned with the
project, kept by an undo); `new_id` passes it, whichever clone loaded the page. The read of a refresh of the cache
(`refresh_cache`, held while it writes) puts its pages on disk with a source of its own, so that a save meanwhile
(`FolderGraphics::keep`) loads only the pages of the session and `loaded()` counts only those. The benchmark draws
200 lines on three layers on every page (as many drawn IDs and layers in the cache as a real project), and waits a
time step of the file system (`stamps::resolution`, 2 s on FAT or a share of whole seconds) before the open that
takes the stamps anew, instead of a fixed 50 ms. Tests: a new ID after loading a drawing changed since the open, from
the project, a clone or an undo, is none of its IDs; a save while a refresh writes the cache loads no drawing of the
refresh's project.

**PR 12 (S). Browser.** After the OPFS implementation of 3.30: the cache and the graphics source in the OPFS worker,
`graphics_ready` answered from it. Tests in the web build: a reopen from OPFS uses the cache, a page shown loads one
graphics file without blocking the frame.

**As built (PR 12, the file system's side; plan 3.30, "As built (slice 3, the times of the snapshot)").** The
mirror of the private file system (`fsys::mirror::MirrorFs`) reports change times: those the worker read of the
files of a load (`File.lastModified`, snapshot version 3) and the page's clock for its own writes, never before a
time loaded or written before. So `stamps::now` takes a time on a mirror, the stamps of a folder there hold without
hashing and the open cache is written and read as on the desktop: a folder opened twice on a mirror is served from
the cache the second time, and after a load of the page (the disk's times, not those of the page's writes) the
first open hashes every file once, keeps the cache and takes the new stamps
(`store::cache::tests::a_folder_on_the_mirror_of_the_browser_opens_from_the_cache`). The time the worker reports
of a file is the later of `lastModified` and the time it recorded before it last wrote or moved the file
(`/.openecraft-times`), so a stamp never holds for content written later even where a browser does not move
`lastModified` on a write of an access handle; with the files' times ahead of the page's clock, the stamps stay
racy (hashed, never stale) until the clock catches up (plan 3.30, "The worker's own times"). A worker that records
nothing (a tab of an earlier build across a deploy, a site rolled back) can still leave a stamp holding for content it
wrote with the same length where a browser does not move `lastModified`: the check of `lastModified` in a browser
comes before the web editor's cache context (plan 3.30, "Writers that record nothing"); a page with a build ID asks
for the worker of its build (`opfs.js?build=<ID>`). The stamps' safety with the worker's clock as close to the
page's as in a browser is tested
(`store::cache::tests::a_stamp_on_the_mirror_fails_for_a_file_the_worker_wrote_after_it`). Left of PR 12: the graphics
source and `graphics_ready` in the OPFS worker (after PR 8 and 3.3; the mirror holds every file in memory today,
pages on demand need the worker to keep size and time of a file not read and fetch its content), the open cache
in the web editor, after that check in a browser (its autosave folder takes none, `ProjectFolderStore::without_copies`;
the editor's own folders have the build ID and the kept record of the computer, whose ID is the secret),
the cache written in the background (PR 4), the clock file of
`stamps::now` (two changes for the worker per time taken, the file made and removed; the mirror could give `FileSystem::now` without a
file), and the tests in the web build (a reopen from OPFS that uses the cache, a page shown that loads one
graphics file without blocking the frame).

**Conversion.** Neither item changes a project file or raises a layout. `folded.json` gains `"blake3"` (PR 1); a
build before it reads the SHA-256 hashes as before. The cache is ignored by every older build.

## Order and parallelism

- **3.27:** PR 1 → PR 2 → PR 3 → PR 4; PR 5 after PR 2; PR 6 after PR 4, again after PR 5 and PR 11.
- **3.3:** PR 7 can start at once, in parallel with PR 1 to 3 (its parts in parallel once the accessors exist);
  PR 8 after PR 7 and PR 1 (it needs the stamps, not the cache); PR 9 and PR 10 after PR 8; PR 11 after PR 4 and
  PR 8; PR 12 after 3.30's OPFS. The roadmap row of 3.3 lists 3.27 (PR 1) and 3.30 for this.
- **With other items:** 3.26 replays after section 3 and stores the folded sequence number the cache header checks;
  2.11 (2.4 PR E6) writes `.cache/results/` with the same header, stamps and writer; 2.4 PR E5 (pages as `Arc`)
  makes the saved state cheap to keep and is not required; 3.14 and 3.15 put their indexes into PR 5's sections;
  3.28's computer counter makes the ID scan of section 6 rare.

## Risks

- **A stale cache gives a wrong project, silently.** Versions, build ID, folder path, sequence number and the keyed
  hash in the header, the per-stamp racily clean rule, a full read on anything unexpected; tests and debug builds can
  compare the cache with the files on every open (an environment variable, set in CI's tests); the cache can always
  be deleted. Left open: the Windows gap of section 1.
- **Change times on shares, OneDrive placeholders and antivirus:** a listing without a time, or with one that moves,
  hashes files on every open: slower, never wrong. PR 6 measures a share.
- **The cache write's memory:** the saved project and one section as bytes at a time.
- **The migration of 3.3 is large** (about 200 sites): the ratchet lets it land in small parts.
- **A hidden reader of all pages** (a navigator, a thumbnail list, a plugin that does not declare `"graphics":
  false`) loads every graphics file: the counter test, and a debug warning for synchronous loads on the UI thread.
- **Revision snapshots hold whole pages,** drawing included ([question 7](#open-questions-for-the-maintainer)).

## Tests per step

PR 1: nothing hashed when unchanged, touched files, racy edits a minute before the table is written, links, `.oecp`,
an older build's view, old `Tracked`. PR 2: cache equals files for every example, mismatches of version, build ID,
layout, folder and user, damaged caches, old `.gitignore`, the image's build ID. PR 3: three pages read three files,
added and removed pages, order, merged groups, a renamed structure row, older layouts, markers. PR 4: slow file
system, cancelled write, read-only client, edit then kill, save then open. PR 5: indexes equal and rebuilt. PR 6:
the benchmark with memory. PR 7: byte-identical files, one `Arc` per edit, `.oecp` saves, the ratchet. PR 8: one page
of 5,000, the built-in analysis and revision marks with a panicking source, no unloaded graphics written, foreign,
missing and damaged files, delete and undo, IDs. PR 9: bounded exports, archives, Save as. PR 10: external check
without graphics, one field changed, old plugins. PR 11: the benchmark with loaded pages. PR 12: web build. Every
PR: `cargo test --workspace`, both clippy lines, glyph and catalog tests (new messages in all four languages).

## Open questions for the maintainer

1. **Codec of the cache:** a new dependency, `rmp-serde` (named MessagePack), if it opens at least twice as fast as
   one JSON file in PR 2's measurement; otherwise JSON in one file. Default: as measured.
2. **Build ID:** `OPENECRAFT_BUILD_ID`, else the git commit from a build script, else the program version in release
   builds; a debug build without any writes no cache. Default: as written.
3. **What "opens in under 1 s" includes:** default: the model, the open-time indexes and the first page drawn and
   editable; the analysis comes from the results cache of 2.11. Until 2.11 the editor shows the page while the
   analysis is built, instead of the loading screen of `Session::opening`.
4. **Compression of the cache:** default none; revisited if PR 6 finds a share slower than reading the files.
5. **How many pages keep their graphics:** default the 32 most recently shown on desktops and 4 on phones and
   tablets, a setting; or a memory budget instead of a count.
6. **`.oecp` and the project server:** default fully loaded, without the cache, until question 3 of plan 3.1 is
   decided; the project server then moves to project folders and gets both.
7. **Revision snapshots on demand:** the released pages are a copy of every page with its drawing. Default: a
   follow-up item, sized by PR 6's memory numbers.
8. **When the SHA-256 hashes leave `folded.json`:** default with the first release after 3.26, after which older
   builds no longer share folders with newer ones.
9. **Memory budget for phones and tablets:** default none until PR 6 has measured, then the measurement plus half.
