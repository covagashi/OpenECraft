# Plan 3.30: The browser's private file system

Roadmap item [3.30](../phase-3-project-file.md#3-30) (file system layer), the part left after #507: the browser's
implementation of `FileSystem` on the origin private file system (OPFS), so that the store conformance suite and
the journal tests run on every implementation. Used by [3.14](../phase-3-project-file.md#3-14) (the web editor saves
to OPFS), [3.26](../phase-3-project-file.md#3-26) (journal) and [3.27](../phase-3-project-file.md#3-27) (open
cache). Cited code is `master` at `8f38e46cb`. Browser behaviour is from the specifications (File System Standard,
WHATWG) and was not run here: **Assumption** marks it.

## The problem

`FileSystem` (`crates/openecraft-base/src/fsys.rs`) is synchronous: the stores call `read`, `write`, `rename`,
`list` and `flush` and use the answer at once, and the journal and the folder store are written that way. The
browser offers files to a page only asynchronously: `FileSystemDirectoryHandle.getFileHandle`, `removeEntry` and
`File.arrayBuffer` return promises. Synchronous file access exists only as `FileSystemSyncAccessHandle`, which a
**dedicated worker** gets (`createSyncAccessHandle`), and even there opening a file, a folder, a removal and a move
stay asynchronous; only `read`, `write`, `truncate`, `getSize` and `flush` of an open handle are synchronous. The
editor (egui on the page's canvas) runs on the page's thread, which must never block.

## Options

1. **A worker that owns the files, the page waiting for its answers** (`SharedArrayBuffer` and `Atomics.wait`).
   Rejected: `Atomics.wait` is not allowed on the page's thread, so the page cannot wait at all; `SharedArrayBuffer`
   also needs cross-origin isolation (`Cross-Origin-Opener-Policy: same-origin`,
   `Cross-Origin-Embedder-Policy: require-corp`), which `trunk serve` does not send without configuration, the Docker
   site (`installer/docker/editor-web.conf`) does not send, a static host (GitHub Pages) cannot send, and which
   breaks the cross-origin requests of the editor (parts servers, the EPLAN Data Portal) that answer without CORP.
2. **The whole editor in a worker** (egui on an `OffscreenCanvas`, files synchronous there). Rejected for now:
   eframe draws on the page's canvas and takes its events there; moving it is far larger than this item, and opening
   files and folders stays asynchronous in a worker too.
3. **Asynchronous stores** (`async fn` in `FileSystem`, or JSPI). Rejected: every store, the journal, the command
   line and the tests would turn asynchronous for one platform, and JSPI is not in every browser.
4. **A mirror in memory, written behind to OPFS by a worker** (chosen). The page keeps the files of the open project
   folders in memory and answers every call at once; every change is logged in order; a dedicated worker takes the
   log in batches and makes the changes on OPFS with synchronous access handles; the folder is read back into the
   mirror when it is opened (asynchronously, before the store opens).

## The design

**`MirrorFs`** (`crates/openecraft-base/src/fsys/mirror.rs`, no browser code, tested natively): a `MemoryFs` with an
ordered log of `Change`s (`Write`, `Rename`, `RemoveFile`, `RemoveDir`, `CreateDir`, `Flush`) numbered from 1. A
failed call logs nothing, nor does a `create_dir_all` of a folder that exists or a rename onto itself (a worker
without `move` would copy the file onto itself and remove it); a path the worker could not make (not rooted, empty,
`..`, a drive, a name that is no UTF-8 or holds a `\`) is refused before the memory changes, and paths go to the
worker in one spelling (`wire`: a `/` and the names joined by `/`). `take()` hands the changes since the last call to the page's glue as a `Batch`, which
`Batch::encode` makes one buffer (a versioned binary format, transferred to the worker without a copy); the batch
carries the id of its mirror, and the worker's answers carry it back, so that an answer for the mirror of a project
closed meanwhile is not taken by the next one. `confirm(mirror, n)` takes the worker's answer (ignoring one for
another mirror, for a change not handed out or after a failure); `confirmed()` says which changes the worker made (a
snapshot sees them), durable up to the last confirmed `Flush`. `fail(mirror, n, message)` takes a failure of the
worker on change `n` (quota used up, OPFS cleared): the changes before `n` are made, the changes not handed out yet
never are, no later answer is taken (the disk keeps a prefix of the log), and every later change is refused, so the
journal turns the editor read-only (3.26) instead of losing an operation; a second failure, or one for a change not
handed out, is ignored too. `load(mirror, as_of, snapshot)` takes a `snapshot` of a folder that the worker read (the
folder first, so an empty one exists too) without logging it; `as_of` is the last change of the mirror the worker had
made before it began to read, as the worker may make a batch while it reads. It is refused (`ResourceBusy`) when the
snapshot is older than a change logged (`as_of < logged()`), for another mirror, and after a failure with its message
for good: the page has to be loaded again. Otherwise it replaces what the mirror held below the folder once the whole
snapshot was checked, counts `as_of` as confirmed and gives the mirror a new id: the caches of the process
(`store::layout` keeps hashes, backups and the files it read by the id of the file system and the path) then forget
what they knew of a folder whose files were swapped. No batch carries the old id any more, as every change was
made. `apply` is the reference of how the worker makes one change; the native tests
replay batches through it.

**Order is the contract.** Changes are never merged or reordered, not even two writes of one file in one batch:
a page killed at any time leaves the changes up to some point of the log, as a disk does after a crash. The atomic
save (`write_atomic`: a temporary file, then a rename) and the journal's appends then keep their guarantees. `flush`
logs a barrier and returns at once; the worker flushes the files written before it before it confirms the barrier.
A change confirmed without a later confirmed barrier is made, not necessarily durable; a caller that needs
durability (the journal when hosting, 3.26) waits for the barrier's confirmation.

**The worker** (`openecraft/opfs.js`, beside `worker.js`; slice 2): takes `{batch: ArrayBuffer}` messages, decodes
them as `Batch::decode` does and makes each change in order: a write by `createSyncAccessHandle`, the new content from offset 0,
`truncate` to its length, `flush` and `close`; a rename by `FileSystemHandle.move`, replacing a file at the target, as
every atomic save ends in a rename onto the file it replaces (**Assumption**: `move` of OPFS entries exists and
replaces an existing target file in Chromium, Safari and Firefox at the versions the editor supports; a page test of
slice 3 checks both, see "As built (slice 2)"). A rename by a copy and a removal, or by a removal of the target first, is not atomic: a page
killed in between leaves the target torn or missing, which is what `write_atomic` exists to prevent. So the worker
needs a `move` that replaces: in a browser without one, projects are not opened writable on OPFS (the web editor
keeps its IndexedDB autosave there). It answers `{mirror, done: last}` or `{mirror, failed: number, message}`;
`{mirror, load: path}` answers a snapshot of a folder with `as_of`, the last change of that mirror it had made before
it began to read. Every answer carries the `mirror` of its batch. After a change it could not make, the worker
makes nothing more of that mirror: it drops the rest of the batch and every later batch of the mirror and answers
only the failure, so the disk keeps a prefix of the log (the glue may have posted later batches before the failure
arrived). The glue in `openecraft_ui::io` (slice 2, small: the page's worker already exists for routings) starts the
worker, posts `take()` after every frame that logged changes, and passes the answers to `confirm` and `fail`.

**Several tabs.** OPFS is shared by the tabs of an origin, the mirror is not. The worker holds a Web Lock
(`navigator.locks`) named after the project folder while it is open; a second tab that does not get it opens the
folder read-only, as a second program on a folder does until 5.11 (3.26). `MirrorFs::nonce` takes a number the page
drew (`crypto.getRandomValues`), so that lock files of two tabs differ. The mirror never reads the disk again after
`load`: a change another tab made behind it (without the lock) is seen only when the folder is read again. The
store conformance test checks a foreign change made through the mirror, not one made behind it.

**Limits, for later slices.** The mirror holds every file of the open folders in memory: right for the projects the
web editor holds in memory anyway, not for pages on demand (3.3), which will keep the size and time of a file not yet
read and fetch its content through the worker. The change times of the memory count from the load and would repeat
on the next load of the page, while the stamps of a split folder (`folder::Tracked`, kept with the editor's state)
take an equal size and time for an unchanged file. So `MirrorFs` reports no change times (`stat` and `list` give
`modified: None`): every stamp check hashes the file, as it does for a folder that was only read. The open cache
(3.27) and the quick check of the stamps need the real times of the files from the worker's snapshot
(`File.lastModified`), which needs a `MemoryFs` method to set a time (after #642, which changes `fsys.rs`): slice 3.
Until then `stamps::now` still makes and removes its clock file (`.oecclock.tmp`, then, as no time is read, a second
one named by the nonce) at every save of a split folder, four changes for the worker for a time it cannot read;
giving the mirror real times in slice 3 makes the probe useful again (`stamps.rs` is left alone here). The journal's
`append` (#642) is a whole write in the log until the mirror overrides it with an `Append` change (a new tag, wire
version 2). The module doc of `fsys.rs` names `mirror::MirrorFs` beside `Native` and `MemoryFs`.

## Slices

1. **Mirror and protocol** (this pull request): `MirrorFs`, `Batch` with its encoding, `apply`, `snapshot`; its
   tests (the shared file system contract and locks, order, every prefix a state the mirror went through, numbering,
   answers of another mirror, failures, loads, damaged batches), and the store conformance suite and the foreign
   change check on the mirror with every reopen reading the store's folder from what the replayed log left on a disk.
2. **Worker and glue**: `opfs.js`, the glue in `openecraft_ui::io`, the Web Lock, the worker tested in Node.js on a
   private file system in memory (the page test in a browser moved to slice 3); the journal tests (3.26 PR 1, #642) on the mirror.
3. **The web editor on OPFS** (3.14): a project folder kept on OPFS instead of the IndexedDB autosave, with a
   migration of the autosaved project; the times of the snapshot for the stamps and the open cache; `Append`. The
   project folder store (`store::layout`) still reads the clock and the process id of std (`new_id`, the daily
   backups), which panic on wasm32: they move to the caller or the file system (`nonce`, a time the page gives), and
   a check on wasm keeps them out. The store conformance test on the mirror runs natively only until then.

Project files: unchanged.

## As built (slice 2)

- **The worker** is `openecraft/opfs.js`, a classic dedicated worker of plain JavaScript (no second instance of the
  module), copied beside the page by trunk (`openecraft/index.html`; `installer/docker/check-editor-web.sh` fetches
  it at `/` and `/editor/`, `openecraft_ui::io` tests that the page copies it). It handles one message after the
  other (a promise chain), so a load reads exactly what the batches sent before it made, and runs each batch and
  each load under the Web Lock `openecraft-opfs-io` of the origin, so that a load of another tab neither reads a
  folder in the middle of a batch nor a file a batch holds open (which the browser refuses). A write opens a
  `FileSystemSyncAccessHandle`, writes the new content from offset 0 and then cuts the file to its length, so a
  write that fails part way (the quota) leaves a file that only grows (a journal segment) with its old content. The
  handles stay open within a batch and are flushed every time they are closed: before a rename or removal (a file
  open for writing is locked), before a load, at a barrier and at the end of each batch; `close` itself does not
  flush, so a barrier finds every file written before it flushed, also one closed before the barrier came (one
  flush per written file and batch: the price of that; a file closed unflushed and flushed by a new handle at the
  barrier would be cheaper, but the specification promises a flush only for the writes of its own handle, and the
  whole-file writes of journal segments, the larger cost, end with `Append` in slice 3). A rename is `FileSystemHandle.move` onto the target's
  folder and name; a browser without `move` fails the change (the mirror turns read-only) instead of copying.
  Mirror ids and change numbers travel as BigInts: the ids of mirrors start at 2^62, past the integers of a
  JavaScript number.
- **The snapshot** goes to the page in the batch format (`mirror::encode_snapshot`: a batch numbered from 1 that
  creates each folder and writes each file in the order of the snapshot; `decode_snapshot` refuses any other
  change), so there is one wire format and its version. The worker's answers are `mirror::Answer` (`Done`,
  `Failed`, `Loaded`, `NotLoaded`); `MirrorFs::answer` passes them to `confirm`, `fail` and `load`, ignores a load's
  answer for another mirror (one closed meanwhile, or this one before its last load) as it ignores the others, and
  refuses a snapshot of another folder or mirror than the answer names. A load carries `MirrorFs::handed`, the last
  change the page handed out, and the worker answers it as of that change (as of the last one it made if a batch
  of the mirror failed, whose failure reaches the page first): a load gives the mirror a new id, under which the
  worker has made nothing yet, so the worker's own count per id would refuse every load after the first.
- **The glue** is `openecraft_ui::io::OpfsWorker` (`start`, `send`, `poll`, `load`, `lock`, `unlock`, `held`,
  `stopped`); the parts without the browser (`Opfs::batch`, `Opfs::load`, `Opfs::deliver`) are tested natively. A
  worker that stopped (it could not start, a message failed) fails the mirror at the first change not confirmed,
  also when a batch finds it stopped (not at the batch's own first change, which would pass a barrier handed out
  before), and refuses a load, failing the mirror: changes handed out may not have reached the worker, and a
  snapshot without them would drop them unnoticed. So the editor turns read-only and no change is lost silently.
  A batch lost without a mirror to fail (its head cannot be read, the Web Lock refused) stops the worker itself:
  it answers `{error}`, makes no later batch and refuses every load.
  Dropping the glue sends `{end: true}`: the worker makes the batches sent before and then ends with its locks
  (`terminate` would cut a batch off between a write and its flush). The messages of a stopped worker (its own
  failure, or a browser error) are details like the system's text of an `io::Error`: the journal's sentence around
  them is translated. One load at a time per mirror: a load gives the
  mirror a new id, so the answer of a second load asked for before it is ignored. Nothing calls the glue yet: the
  editor opens projects on the mirror in slice 3.
- **The Web Lock** is `openecraft-opfs:<path>` (the path as `wire` spells it), waited for at most two seconds, so a
  tab reloaded or opened again gets the lock the worker of the page before it gives back as it ends, and a second
  tab learns soon that it does not hold it (`held` false: the folder opens read-only; `ifAvailable` where
  `AbortSignal.timeout` is missing). A folder locked twice in one tab is held until it was unlocked twice; the worker
  answers every lock and unlock with whether it holds the folder, and `held` waits for all of them, so a late answer
  of a lock given back meanwhile is never taken for the next one; a browser
  without `navigator.locks` never holds one. The lock only advises: the worker makes the changes of any batch, and
  a load makes its folder when it is missing (the mirror does not log a folder it loaded, so the disk needs it
  before the first change below it), also for a tab without the lock. Slice 3 sends no changes of a folder the
  page does not hold.
- **Tests**: the journal tests (3.26 PR 1) run once more on mirrors (`store::journal::tests::
  the_journal_tests_pass_on_the_mirror_of_the_browser`: the log of each mirror replayed through its encoding ends as
  the mirror, and a mirror loaded from that disk reads the same journal; every journal test is in its list or
  named with the reason it does not run on a mirror), every prefix of a journal's log is a journal, and a failure
  of the worker turns the journal read-only with its lines kept. `openecraft/opfs-test.js` runs `opfs.js` in
  Node.js on a private file system in memory that keeps what a flush made lasting apart from what was written (CI
  job `web`): a barrier after a rename and a barrier in the batch after the write flush the file, a write that
  fails part way keeps the old content, a mirror loads again under the id of its last load, a load of a second
  tab waits for the batch of the first, a folder locked twice is held until both unlocks, a tab waits for the
  lock of a tab ending, and the end of a worker makes the batches before it.
- **Not checked yet**: no test runs `opfs.js` in a browser. A page test (`wasm-bindgen-test` in a headless browser)
  was left out: it needs a test crate compiled for wasm32 only, which the rule of AGENTS.md on
  `cfg(target_arch = "wasm32")` does not allow outside `openecraft-ui/src/io.rs` and the `main.rs` files, and a new
  locked dependency. So the **Assumption** above (a `move` that replaces an existing target file) is still
  unchecked in Chromium, Safari and Firefox, and so is the move of a folder (`FileSystemDirectoryHandle.move`, a
  Rename of a directory), which the specification has but not every browser may: a browser that refuses it fails
  the change and the mirror turns read-only. Slice 3 adds the page test before the editor writes projects to OPFS.

## As built (slice 3, first part)

Slice 3 was too large for one pull request. This part makes the store wasm-safe, keeps the web editor's
autosaved project in a project folder on OPFS and moves the project autosaved in IndexedDB there, and adds
`Append`; the rest is listed below.

- **The store without the clock of std**: `FileSystem::now` is the time a store dates by (the system's by
  default; `MirrorFs::with_clock` takes the page's, `Date.now()` through `openecraft_ui::io::unix_millis`).
  `store::layout` takes the day of the daily backup (`backup_at`, `reorganize`) from it and the ID of a new
  folder (`new_id`) from its time, `FileSystem::nonce` and a counter of the process instead of
  `SystemTime::now` and `std::process::id`, both of which panic on `wasm32-unknown-unknown`. The check is a
  convention test (`store_modules_read_no_clock_or_process_of_std`): the store modules of
  `STORE_MODULES` name neither `SystemTime::now`, `Instant::now` nor `process::id`; the journal is pinned
  (its writer thread runs only where there are threads). A compile-time guard was not used: it would need a
  `cfg(target_arch = "wasm32")` outside `openecraft-ui/src/io.rs` and the `main.rs` files. The ID counter
  and `uuid::set_source` (installed by `io::install_ids` in the web editor's `main.rs`) give the rest.
- **`Append`** (tag 7, wire version 2): `MirrorFs::append` logs the bytes added, not the whole file; `apply`
  appends. A batch with an append is encoded as version 2, one without as version 1, so a worker of slice 2
  still takes every batch that has none; `Batch::decode` and `opfs.js` read both and refuse an append in a
  version 1 batch. The worker appends after `getSize()` of the open handle and cuts the file back to that
  size when the append fails part way (the quota), so a journal segment keeps whole lines. The snapshot of a
  load stays version 1.
- **The autosaved project on OPFS** (`openecraft_panes::autosave::folder`): the folder
  `/openecraft/autosave` with the manifest `autosave.oecproj`, on a `MirrorFs` (nonce and clock of the page)
  and the worker `OpfsWorker` behind the trait `folder::Worker` (natively tested with a disk in memory,
  `autosave/folder/disk.rs`). At the start it asks for the Web Lock of the folder, then loads the folder into
  the mirror; once the lock and the load are answered the folder is open or not (the review below: a lock not
  answered in 15 seconds, a load not answered in 5 minutes, by the page's clock, or a worker that stopped,
  give the folder up). While it is open, `Autosave::save` writes the project into it through
  `ProjectFolderStore` (`create_in` the first time, then `load_to_save` and `save`: only the files that
  differ), instead of packing it into IndexedDB; the parts database stays in IndexedDB. A recovery copy
  (`Autosave::backup`) is claimed once the worker confirmed the changes of the save. Every frame
  (`Autosave::poll`) hands the changes to the worker and takes its answers.
- **The migration**: the project read from IndexedDB waits until the folder is decided. A folder that holds
  a project has the last word; otherwise the project of IndexedDB is restored as before and the next save
  writes it into the folder. Once the worker confirmed that save, the IndexedDB value is emptied and the
  editor tells it once ("The project of the last session is now kept in the browser's file system.", in all
  languages but Chinese, Japanese and Korean, which need the fonts subset again). A folder that cannot be
  read, a tab without the lock (another tab has the folder) and a folder whose save fails (a browser without
  `move`, the quota) leave the project to IndexedDB, as before this slice; the value there is only emptied
  after the folder holds the project.
- **Tests**: natively, the folder (an empty folder, saves that write what changed and are read back by the
  next page, another tab, a folder that cannot be read, the wait limit), the autosave with the folder (the
  move from IndexedDB, saves that go to the folder and not to IndexedDB, a tab without the lock), the daily
  backup and the IDs on a mirror with the page's clock, `Append` on the mirror and its versions; in Node.js
  (`opfs-test.js`, Electron of VS Code as Node), appends of the worker (after the file, a missing file, after
  a write of the batch, cut back on a failure), the versions 1, 2 and 3.
- **Not run in a browser**: nothing of this slice ran in a browser (none with a driver on the machine it was
  built on). Unchecked there: that OPFS and `FileSystemHandle.move` exist and replace a file (the
  **Assumption** above), `getSize` and `write` at an offset of a `FileSystemSyncAccessHandle`, the Web Lock,
  the start of `opfs.js` from the page, the first save of the folder and the move from IndexedDB, and the
  message of the move.

- **Review of this part**: the folder no longer has the last word at the start. Beside the folder the store
  keeps `project_where`: `store` when a project was last written to IndexedDB (a tab without the lock, a
  folder that failed, the close of the editor, `autosave::store_project`), `folder` once the worker confirmed
  a save of the folder. The copy written last is restored; a copy of IndexedDB taken moves into the folder,
  one older than the folder's is emptied once the folder holds the project, one not taken (the session was
  changed before it arrived, or it cannot be read) stays and is not told as moved; the message of the move is
  only shown for a folder that held no project (an earlier version's copy). Without a value (an earlier
  version's IndexedDB) the folder's project wins when it holds one. `Folder::save` fails when the worker
  refused the batch at once (it stopped, or a failure was waiting), so that save goes to IndexedDB too; a
  worker that stops while the folder is open closes it at the next frame; a folder given up lets its Web Lock
  go (`Worker::unlock`). The wait is split: 15 seconds for the lock, 5 minutes for the load (a large project
  read after another tab's batches). A tab without the lock loads the folder without it and starts with its
  project (read only: its saves go to IndexedDB, marked `store`), so that a reload while the page before still
  holds the lock no longer starts with the start-up project. The store's convention test now also refuses
  `elapsed`, `Instant` and an alias of std's clock, pins only the journal's writer thread (`fn run`) and
  covers `openecraft-model`'s `working_copy.rs`, whose temporary file is named by `FileSystem::nonce` instead
  of the process id. Tests: a store copy newer than the folder (a failed batch, the close, a second tab), a
  folder newer than the store copy, a copy not taken, a stopped worker on a save and between saves, the
  unlock, the load's longer wait, a tab without the lock reading the folder.

- **Second review of this part**: a copy is told newer only when it holds a change. The autosave keeps the
  generation of the project a copy beside the folder holds (`Prj::generation`: restored, written to
  IndexedDB, or made by the worker); eframe's save every 30 seconds and the close write nothing to IndexedDB
  while it is unchanged, and a save of the folder that changed nothing does not write `folder`, so an idle
  tab (with the lock or without) never outranks the edits another tab kept since. A session is the newest
  copy only when the folder was read (open, or read without its lock) or it came from IndexedDB's copy not
  marked `folder`: a folder that failed before it was read (its load refused, a worker that stopped, a wait
  that ran out) keeps the last word, so the start-up project and its edits are written to IndexedDB marked
  `folder` and never written over the folder's project. `store` is written after the project and only when
  that write succeeded (`Store::store_after`), so a write refused by the quota leaves no older copy marked
  newer. `io::install_ids` (`openecraft-panes`), which the web editor's `main.rs` calls, installs the
  page's clock and random numbers for `uuid`: the review's report that nothing calls `uuid::set_source` was
  wrong. Tests: a folder refused at its load, then a save, an edit and the close, then a start that reads it;
  an idle tab with the lock and one without, each beside the edits of the other; the store's conditional
  write with a value that cannot be written.

- **Review before the merge**: a save of the folder is one step (`Folder::save` commits the changes since the
  project the folder holds, `store::fold`), so a page closed in the middle leaves the project of before or the one
  saved, never pages of both. A folder without its index (a page closed during the first save) holds no project: the
  copy of IndexedDB is restored and the next save empties the folder first. The folder takes no daily backup
  (`ProjectFolderStore::without_copies`): nobody can open it there, and it would keep a replaced project in the
  browser. A folder that fails with a save under way gives that state to IndexedDB at once, and the editor tells it
  (`Autosave::take_trouble`), as it tells a folder with the last project that cannot be read.

## As built (slice 3, the times of the snapshot)

- **The snapshot with times** (wire version 3): the worker reads `File.lastModified` of each file of a load
  and sends it with the file (tag 8: path, the time in whole milliseconds as `u64`, content); a file the
  browser gives no time goes as before (tag 1), a folder too (tag 5). `mirror::encode_timed_snapshot`
  writes it, `decode_snapshot` reads version 3 and version 1 (the snapshot of an earlier worker, whose files
  then have no time) and gives the times beside the entries (`mirror::Times`). Version 3 is never a batch:
  `Batch::decode` and the worker still refuse it, so the versions of batches and snapshots stay apart.
- **The times on the mirror**: `MemoryFs::set_modified` dates a file (none: a file whose time is not known;
  not a write, the clock stays). `MirrorFs::load_with_times` gives each file of a snapshot its time
  (`load` is the same without times); `stat` and `list` report the times (the mirror no longer drops them).
  A write, `create_new` and an append of the mirror date the file by the page's clock (`with_clock`,
  natively the system's), never before the change before or just after the latest time loaded: a stamp of a
  file loaded never holds for content written later, also when the page's clock is behind the disk's or set
  back; a rename keeps the time, as on a disk.
- **The stamps and the open cache on the mirror**: `stamps::now` reads a time again (its clock file is dated
  by the mirror), so the stamps of a folder hold without hashing, a stamp saved by an earlier load holds on
  the next load for a file no one changed (the time of the disk is the same) and not for one another tab
  changed with the same size (a new time), and the open cache of 3.27 is written and used on a mirror. After
  a load of the page the times are the disk's, not those of the page's writes, so the first open hashes every
  file once and takes the new stamps into the cache; the opens after it hash nothing. `stamps.rs` is
  unchanged.
- **Tests**: natively, `MemoryFs::set_modified`; the times of a load, of writes (after the times loaded, the
  clock set back), of an append and a rename; the snapshot of version 3 and its bytes as `opfs.js` writes
  them, version 1 still read, version 3 refused as a batch; an answer of a load that dates the files; a
  stamp on the mirror that holds on the next load until another tab changes the file
  (`store::tests::a_stamp_taken_on_the_mirror_holds_until_the_file_changes`); a folder on a mirror opened
  twice, the second open from the cache with every stamp held, again after a load of the page from the
  disk's snapshot, and a page changed on the mirror read again
  (`store::cache::tests::a_folder_on_the_mirror_of_the_browser_opens_from_the_cache`); the conformance of
  the stores and the autosave's worker without a browser (`autosave/folder/disk.rs`) load timed snapshots.
  In Node.js (`opfs-test.js`): the snapshot is of version 3, each file with its `lastModified`, a file
  without a time as in version 1, a file written again dated later.
- **The worker's own times** (after the review): whether a browser moves `File.lastModified` with every
  write and truncate of a `FileSystemSyncAccessHandle` is not relied on (the worker keeps a file open for the
  rest of a batch, and an engine may date it only at the flush or the close, or not at all). Before a batch
  changes anything the worker appends a line `[path, time]` for each file it writes or appends to and for the
  target of each move (a folder moved dates what is below it) to `/.openecraft-times` at the root of the
  private file system, and flushes it. A load reports the later of `lastModified` and the times recorded for
  the file and its folders; no load holds the record, and a load folds it to a line per path that exists once
  it holds more than twice as many lines as paths plus 1,000. The worker's times never go back: each is after
  every time it recorded or read before (also those of a load, so after the times the page dates its writes
  after), when the clock goes back too. A line cut short when the page was killed is ended before the next
  one. A file written by a worker before this (no line) keeps its `lastModified` alone.
- **Page and worker of different builds**: `opfs.js` is copied unhashed beside the content-hashed wasm, so a
  page and its worker can come from different builds. The page asks for times (`timed: true` in the load
  message); a worker sends version 3 only then, and version 1 otherwise, which every page reads. A page of an
  earlier build with this worker so keeps its folder instead of failing the load and falling back to
  IndexedDB.
- **A disk ahead of the page's clock**: a load raises the earliest time of the mirror's writes to just after
  the newest time loaded, and a write sets it to its own time, not after it. When the files' times are ahead
  of `Date.now()` (the clock corrected back after the worker wrote), every write and every clock file of
  `stamps::now` gets that same time until the page's clock catches up: each stamp then has its time equal to
  the file's and stays racy, the folder is hashed on every open and the open cache gives nothing for that
  while. Safe, never stale; deliberately not a clock of the page that runs ahead, whose stamps could then be
  later than the times the worker records for the same writes.
- **Tests (review)**: in Node.js, a load without `timed` gets version 1; with the disk's `lastModified`
  unmoved by writes, a file written again with the same length, a file moved over another and a file in a
  folder moved are each dated later; another worker reads the times recorded; the clock set back dates a
  write after the times read; a line cut short does not cost the next (seen failing without the guard); the
  record is in no load, also not of the root; a load folds a record of 1,100 lines.
- **The fold** (second review): the folded record is written to `/.openecraft-times.folding`, flushed and
  moved over the record, never written in place, where a write cut short could leave the folded line of a
  path over its old ones and neither readable (Node.js: a fold cut short inside that line keeps the path's
  time, seen failing with the fold in place). The folding file left by a fold cut short is in no load.
- **Writers that record nothing** (second review): the record dates only the writes of workers that keep
  it. A write of a worker before it (a tab of an earlier build left open across a deploy, a site rolled
  back) leaves the older line of the file, and where a browser does not move `lastModified` on a write of
  the same length, the file keeps the time of a stamp taken before the write: that stamp holds and the open
  cache serves the content before it. A page of a build with a build ID (the only one with an open cache)
  asks for `opfs.js?build=<ID>`, so no cache in between hands it the worker of another build
  (`openecraft_ui::io::opfs_script`). The case left needs both an unrecording writer and an engine that does
  not move `lastModified`: before the web editor's cache context is turned on, check in a browser that
  `lastModified` moves on a write, a truncate and a `move` of OPFS (all of Chromium, Firefox and Safari keep
  OPFS files in files of the disk). Neither the time of a line no older than `lastModified` (that is the
  stale case itself) nor the length (a write of the same length) tells such a write apart; only a hash of
  the content in the record would, at the cost of hashing every file at every load.
- **Close clocks** (second review): the safety of the stamps with the worker's times as close to the
  page's as in a browser (`store::cache::tests::a_stamp_on_the_mirror_fails_for_a_file_the_worker_wrote_after_it`):
  the worker dates a batch in the millisecond of the page's writes, every stamp holds after a load, and a
  page written again with the same length after the stamps, the clock set back to their time meanwhile, is
  dated after them (seen failing with a worker that dates by the clock alone).
- **Not run in a browser**: `File.lastModified` of OPFS after a write, a truncate and a `move` (no longer
  relied on for the worker's own writes, see above; still for writers that record nothing), the flush of
  the record before the batch's changes, and the whole open from the cache in the web editor.
- **The web editor's autosave folder** has no open cache (`ProjectFolderStore::without_copies`; review before
  the merge). A released page has a cache context (a build ID and the kept record of the computer,
  `Context::installed_as`), so the times alone would have turned the cache on before the check of
  `lastModified` in a browser; and a save of the folder is one step that writes no cache, so the cache would
  keep a project replaced by another until the next start. The editor's own folders on OPFS take the cache
  once that check is done.
- **Review before the merge**: a worker reads the record again before it records when the record has another
  size than it left (the worker of another tab recorded or folded meanwhile), so that its times are after that
  worker's also with the clock set back; a load is answered before the record is folded.

### Left for the next part of slice 3

- ~~**The editor's own project folders on OPFS**~~: built, see "As built (slice 3, the editor's project
  folders)" below; what it left is listed there.
- **A page test in a browser** (`wasm-bindgen-test` or a test page run by hand) of `move` over a file, of a
  folder's move, of appends at an offset and of the Web Lock. Still not done: the editor's own folders went to
  OPFS without it (nothing of them ran in a browser either).

## As built (slice 3, the editor's project folders)

- **The durability barrier** (`FileSystem::barrier`, `FileSystem::durable`): a mark of the changes made so
  far and whether they are on the disk. The desktop and memory give 0 and true (a flush waits for the disk);
  `MirrorFs` gives the number of its last change and whether the worker confirmed it, an error once the
  worker could not make a change (the mirror's `failed`). The worker flushes every handle it wrote at the end
  of each batch, so a confirmed change is a flushed one, also without a `Flush` of its own.
- **The journal waits for the worker** (plan 3.26): `Sink::durability` gives the file system of a
  `FolderSink`; after each flush the writer records the highest line flushed with the mark of the file
  system, and `Journal::status` (never waits) raises `Status::durable` as the marks are confirmed. Where a
  flush waits for the disk, `durable` is `synced`. A barrier the worker never reaches is an error of the
  journal for good (read-only), also for lines appended before the failure: those are not written again,
  since the mirror refuses every later change until the page loads again; the project in memory keeps them.
  `Journal::open_inline` is `Journal::open` on the caller's thread for the browser.
- **The session on any file system** (`Session::replace_in`): the session keeps the file system of its
  project file (none: the computer's disk) and opens, writes and indexes the folder through it
  (`ProjectFolderStore::open_in`, `layout::project_key_in`, `FileSystem::is_file`); `session.rs` and
  `copies.rs` are in the store convention's `STORE_MODULES`, so no std file call or clock is left on that
  path. A folder on a file system of its own is never told as a copy made by hand (no record of the
  computer's folders there). `Session::journal(inline)` starts the folder's operation journal: each step of
  the history's log becomes a line before the folder's files are written (undo and redo with the command
  `undo` and `redo`); a replacement ends it. A write counts as saved only once the file system confirmed it:
  `Session::poll_disk` (every frame) marks the state saved, or makes a barrier that failed a save error;
  `awaiting_disk` tells it, and until then `dirty()` is true, so the title and the guard show the project as
  not yet saved. `Session::detach_store` shows a folder without writing it.
- **The folders kept** (`openecraft_panes::browser_projects`): each opened folder has a `MirrorFs` and an
  `OpfsWorker` of its own, below `/openecraft/projects/<name>-<time>/`; the list is a file per folder in
  `/openecraft/kept/` (two tabs never write the same file), read at the start without a lock. Opening asks
  for the folder's Web Lock, then loads it; a copy (`copy_in`) writes the files the browser handed over into
  the empty folder and its line of the list, then reads the project from the mirror. A tab without the lock
  reads the folder and opens it read-only (`Event::Opened { read_only }`); a copy into a folder another tab
  holds is refused. The waits of the autosave folder apply (15 seconds for the lock, 5 minutes for the load).
  `picked_files` takes the manifest at the top of the folder picked and every file below it but hidden
  folders (`.git`, `.cache`).
- **In the editor**: File › Open of a `.oecproj` in the browser asks for its folder (the modal of split
  projects, with its own sentence), reads it with `FileIo::open_folder` (the directory picker, or the file
  input with `webkitdirectory`) and copies it in; the project replaces the main one on `replace_project_in`
  with the mirror, its journal is started inline, and every frame pumps the workers and `poll_disk`. File ›
  Open project lists the folders kept under the recent projects ("Projects in the browser"); a click asks
  about unsaved changes first (`Replace::Browser`). A folder opened read-only makes the page editor and the
  page commands read-only ("Another tab of the browser edits this project – read only"). Another project
  replacing it closes its worker and lets its lock go. Texts in English, German, French and Spanish.
- **Tests** (natively, the workers replaced by the disk in memory of the autosave tests): the barrier of the
  mirror; a journal line on the mirror durable only after the worker confirmed its flush, and read-only after
  a failure; `Journal::open_inline` going on after the folder's numbers; the session saving a folder in
  memory per operation, on the mirror saved only after the worker confirmed it and a save error after its
  failure, journaling a line per step with `undo`, and a detached folder not written; the folders kept: the
  files picked, a copy opened with its lock and listed for the next page and opened again from the disk, a
  tab without the lock opening read-only and refused a copy, the session's saves and journal reaching the
  disk through the worker, a folder that cannot be read.
- **Not run in a browser**: nothing of this part ran in a browser (no driver on the machine it was built
  on): the folder picker and the copy, the Web Lock between two tabs, the start of a worker per folder, the
  list on File › Open project, the read-only tab, the title while the worker has not confirmed a write.

### As built (the review of the editor's project folders)

- **An undo back to the saved state while a write waits for the worker** is written too: the session
  skips a write only when the folder holds the state already (the last write, confirmed or not), not
  when the state is the last one saved; `dirty()` is true while a write waits for its file system, and
  the status bar says *Saving…* then (`Session::awaiting_disk`).
- **A folder copied in counts as saved once the worker made its files** (`Opened::copied`,
  `Session::await_disk`), and its line of the list is written only then, so a folder listed is whole on
  the disk; a list that could not be read is asked for once more for it, so a copy made before the list
  answered is listed all the same.
- **The folder open in the tab, opened again from the list**, is read from its mirror under the lock
  the tab holds instead of asking a new worker for that lock (which waited for it and opened the folder
  read only).
- **Save on a kept folder** downloads nothing (it is saved on every change); a download (*Save as*)
  leaves the folder: the session drops its file system and journal (`Session::attach_store` without a
  folder), the worker lets the lock go, and a read-only tab is read only no more.
- **A read-only tab** runs no edit of the project data a viewer of a shared project may not run (new
  terminal strip, formats, delete completely, exchange connection ends, rename cable, copying into it):
  `App::view_only`.
- **Not changed**: a `.oecproj` picked with a writable handle is copied in too. Before this part the
  browser opened no `.oecproj` folder (`open_folder_target` reads split projects, `.oecp`, which still
  write back to their folder); the copy leaves the original as it is, so the upgrade question, which
  is about keeping the original, is not asked. The list on *File › Open project* is content of that
  page, as the recent projects are, not a command of its own (left below).
- **Tests** (natively, the workers on the disk in memory, a worker with the browser's Web Locks between
  tabs and one slower than the page): the undo written and unsaved until confirmed; the copy saved and
  listed only after the worker made it; a copy listed although the list failed; the open folder opened
  again stays editable while another tab still opens it read only; a folder saved elsewhere leaving its
  journal; Save on a kept folder; the commands of a read-only tab. **Not run in a browser**: all of it,
  as above, and the *Saving…* of the status bar.

### As built (the second review of the editor's project folders)

- **A read-only tab writes nothing**: `App::replace_project_in` takes `read_only` and detaches the
  folder's saves before any edit; the links of PLC parts made on opening are not made there (a view
  takes no edit, and the project opens saved). A folder opened without its lock never hands its mirror
  to the worker either, not even when it is closed (`Folder::writes`).
- **The folder open in the tab, opened again**, waits for the changes of the session before that its
  worker has not confirmed (`Opened::written`, the mirror's barrier; was `Opened::copied`), so a slow or
  failing write is not shown as saved.
- **A folder closed or replaced** while its worker has not made its last changes is kept, with its lock,
  until the worker did (`BrowserProjects::closing`); a failure of them is told once
  (`BrowserProjects::take_failures`, *The changes could not be saved*). Opened again meanwhile, it is
  open once more under the lock it still holds.
- **A write awaited that fails** leaves the project unsaved at any state (`Session::poll_disk` drops
  the saved state): the folder lacks a write that was marked saved before it.
- **`Session::await_disk` keeps the later mark** of a write the session made before (the links made on
  opening a folder copied in).
- **The read-only flag belongs to the main project**: `App::view_only` is about the project in front, so
  the project of another window stays editable; copying into the main project and editing its formats
  check `App::main_view_only`.
- **Save in the unsaved-changes question** waits for the worker of a kept folder
  (`App::saves_under_way`), then runs the action.
- **Tests** (natively, as before): the read-only opening without a step or a write; another window
  editable; the question waiting for the worker; the earlier mark; a failed awaited write; a read-only
  mirror never sent; the folder opened again waiting for its worker and told its failure; a folder
  replaced keeping its lock and telling its failure. **Not run in a browser**: all of it.

### As built (on master, the third review of the editor's project folders)

- **Folds** (#782): a kept folder gets the files of an edit with a fold, as on the desktop, and its line of the
  journal at once. The journal starts by itself with the folder (inline on a file system of its own), so
  `Session::journal` is gone. A fold counts as saved once its changes are confirmed; a change the worker could
  not make ends the folds of the folder (the mirror refuses every later one), and *File › Save* downloads the
  project then.
- **The folder open before is folded before the next one opens**: its worker goes with the opening, and a later
  fold would have reached a mirror nobody reads. What is folded is handed to the worker in the same frame.
- **Nothing waits in the browser**: the lock of the library history and a fold are tried once on a file system
  of its own (`thread::sleep` panics on `wasm32-unknown-unknown`).
- **No open cache and no daily backup** in a kept folder (`ProjectFolderStore::without_copies`), as for the
  autosave: the cache until `lastModified` is checked in browsers. A copy leaves out what git ignores in a
  project folder (`journal/`, `output/`, `backup.oecz`).
- **Removing a kept folder** (`BrowserProjects::remove`): asked about first, under the lock of the folder, so one
  open here or in another tab stays; its line of the list goes last.

### Left after the editor's project folders

- **Reopening at the start**: a project of OPFS restored by the autosave keeps its file name but is not
  opened on its mirror again; *File › Settings › On startup* and the recent list do not reopen it.
- **Saving a kept folder back** to the folder it came from (a download as an archive works today).
- **A copy cut short** (the page closed, the quota reached) leaves an unlisted folder below
  `/openecraft/projects`; nothing removes it yet.
- **A command** of its own for the list (it sits on File › Open project as the recent projects do).
- **The journal's replay** (3.26 PR 3): a page closed before the fold (up to 2 seconds after the last edit, 10
  while edits keep coming) leaves these edits in the journal only.
- **A worker shared** by the folders of a page instead of one per folder, and the mirror of a folder closed
  dropped from memory.
- **A read-only tab and the assistant**: the assistant's and the MCP endpoint's commands still change the
  project of a read-only tab (only the commands of the editor are off there); their changes stay unsaved.
- **A copy of an older format** is converted in the copy without a note of it (the original stays as it is).
