# Plan 3.13: Content hashes and revisions per library item

Roadmap item [3.13](../phase-3-project-file.md#3-13) (content hashes with revision history and changed date per
library item). Design: [storage.md](../../architecture/storage.md#storage) ("One readable JSON file per item", "Hash
and date together"), the history of [plan 3.26](3-26-operation-journal.md#history) and
[D-S6](../decisions.md#d-s6). Cited code is `master` at `c64dec714` and the branch `feat/stamps` of PR #611 (plan 3.27
PR 1, not merged), read and not run. **Assumption** marks what was not verified in code. Revised after the review of
#627.

The item file stays as it is: the hash is computed from the item, and the revisions are lines of the folder's
`history/`, so two branches that edit an item in parallel never conflict on them (storage.md, decided 2026-12-03).

## Goal and done-when

Every library item of a project folder has a content hash, a list of revisions and a changed date, and no
synchronization takes an older copy of an item over a newer one.

1. **Older copy kept out.** Synchronizing a project's library from another project folder or library folder that
   holds an older revision of an item, or an item the project removed, leaves the project as it is and reports it; a
   newer one is offered, in tests on the command line, through the editor's MCP endpoint and in the editor (3.13).
2. **Hash and revisions shown.** Every item shows its hash, its changed date and its revisions (date, author,
   hash, previous hash, front end) in the editor's Library items pane, through the command line and MCP and through
   the editor's MCP endpoint, in tests (3.13).
3. **Nothing changes in the item files.** The files of every example are byte for byte those of today after a save,
   and a folder written by this version opens in the build before it.

"A library sync with an older copy" means, concretely: taking items from another folder of the same layout (another
project folder, or a folder holding `library/<standard>/<kind>/` files, such as a company library on a share or in
git) into the project, through the new tool `sync_library` or the editor's *Synchronize library…* dialog. The
by-name imports of the front ends (company forms, property libraries) follow the same rule in PR 6. A file copied
into `library/` by hand, or set back by git, is not a sync: it is reported, not undone (question 5).

Not in the done-when: master libraries that follow, pin or send back items (3.8), macro updates (3.9), split
projects (`.oecp`) and the project server, which have no `history/` (section 7).

## Current state (`master`)

- **Item files** `crates/openecraft-core/src/storage/library.rs` (3.4 slices 1 to 3, #544, #604 and #686): the 19 kinds of
  `KINDS` are written as `library/general/<kind>/<stem>.json` (the folder names of the code are the singular kind
  names, not the plural ones of storage.md's tree), the order as `library/general/<kind>.order.json`. The file is an
  `Envelope { format, id, kind, standard, key, name, item }` written by `storage::canonical`. `extract_kinds` puts the
  whole record into `item`, naming field included; `Head::of(&item).text(key)` reads the key back from it for the
  `List` and `Whole` sources, while `Map` (`report_form`) and `One` (`plot_style_table`, `dictionary`) keep their key
  in the envelope only. `restore` puts the items back before `storage::join`. No hash, revision or date anywhere.
- **IDs** `crates/openecraft-model/src/identity.rs` (model types moved there by #592): `Project::library_ids` holds the
  UUIDv7 by kind and key, `library_keys` lists the keys of the 19 kinds, `library_id` falls back to
  `derived_library_id`, `sync_library_ids` / `follow_library_ids` keep an ID through a rename.
- **Folder store** `crates/openecraft-core/src/store/layout.rs`: `ProjectFolder::read` reads every
  `library::is_file` file and hashes it with SHA-256 into `Seen`; `save` and `commit` write the library files first
  (`write_order`, `write_file`), and `write_file` already reads the old content of a file before it replaces it.
  `create_at_in` refuses a folder that is not empty and saves `prj.as_new_project()` ("a project of its own"); it
  serves Save as into a new folder and `import`. `ProjectFolderStore::save_to` opens a new store for every save
  (`openecraft-panes/src/io.rs`, `cli/src/session.rs`), so nothing of one open lives in the store between saves.
  `FOLDER_LAYOUT` is 13.
- **File system** `crates/openecraft-base/src/fsys.rs`: no append; `write_atomic` always writes `<path>.tmp` and
  renames it, so two writers of one path share the temporary file; `Lock::take` is an exclusive lock file made with
  `create_new` and a nonce of the file system (works in the browser). A lock left by a killed program stays until
  removed.
- **History on disk: not written yet.** `history/` is only named: the archive and backup take it
  (`archive_with`, `backup_archive`), `unpack` writes it back (`in_folder`), `ATTRIBUTES` has `history/** -text`
  and `*.jsonl -text`, and `IGNORE` leaves it in git. Nothing writes a line into it: the operation journal (3.26)
  and the full history (3.15) are not built. The segment form is decided: one file per client, editing session and
  day, `history/<client>/<date>-<session>.jsonl` ([plan 3.26](3-26-operation-journal.md#history)), every line with a
  version, the sequence number and the session, the command line appending to one segment per client, day and
  branch ([D-S6](../decisions.md#d-s6)).
- **Working copies** `crates/openecraft-model/src/working_copy.rs` (3.28): a working copy takes a client number of
  1 to 63, never 0, but `Project::client` is 0 for a single file, the project server and a run without a computer
  record; copies on one computer share their number (a shortcut of the module). The computer's record outside git
  (`Computer`, `computer.json` in the local data folder, put in place by `working_copy::install`, reached through
  `with_installed`) keeps the id counter of each client by project and the folders each project was opened at.
- **Folder hashes** `crates/openecraft-core/src/store/integrity.rs`: `journal/folded.json` holds the SHA-256 of each
  file as this app last wrote it. On `feat/stamps` (#611) `Folded` gains `blake3`, and `storage::stamps::hash` is the
  one BLAKE3 hash of a file (hex). `blake3` is already a dependency of `openecraft-core` (`storage/part_file.rs`).
- **What synchronizes library items today**, all by name and without any notion of newer:
  - `forms::merge` (`crates/openecraft-core/src/forms.rs`) replaces title blocks and report schemes of the same name;
    called by the command line's `parts_company_forms` (`cli/src/tools/parts.rs`) and the editor
    (`openecraft/src/app/files.rs`).
  - `properties::merge_library` / `merge_library_bound` (`crates/openecraft-model/src/properties.rs`) merge property
    definitions, function definitions and schemes; called by `import_property_library`
    (`cli/src/tools/properties.rs`), the editor's property database (`openecraft/src/app/properties_ui.rs`),
    subprojects (`openecraft-core/src/subproject.rs`) and the insertion of macros
    (`openecraft-design/src/macros.rs`).
  - Parts from the parts server: `portal::check_updates` / `apply_updates` (`crates/openecraft-parts/src/portal.rs`)
    compare the server's revision number (`Part::revision`).
  - Copying item files between project folders by hand, or git merges, which the folder reads as they are.
- **Layers** (`CORE_RULES` in `openecraft/src/conventions/tests.rs`, docs/architecture.md): `forms` (layer 5) may not
  refer to `store` or `storage` (layer 8); `storage` may use `archive`, `document`, `fsys`, `model`, `objectid`,
  `parallel`; `store` may use `archive`, `fsys`, `model`, `storage`, `working_copy`, `zip`. `openecraft-model` cannot
  call core at all.
- **Front ends:** no pane lists the library items of all kinds; the Insert center (`Pane::Library`) shows symbols,
  macros and devices. Built-in commands are tables of `crates/openecraft-api/src/builtin/<area>.rs`, read-only ones
  named `list_…` (`builtin::effect`); tools that need files are `Tool`s of `cli/src/tools/<area>.rs`. The editor's
  assistant and MCP endpoint offer `EditorHost` tools only: `ProjectHost` (`output::TOOLS` and the plugin commands)
  plus `EDITOR_TOOLS` (`get_selection`, `show_items`), chosen by `editor_offer`
  (`crates/openecraft-assistant/src/host.rs`); none of the command line's `Tool`s.

## Target

```text
Plant A/
  library/general/symbol/K_NO.json                unchanged: envelope and item, no hash, no date
  history/12/2026-12-07-e4f1c07a-a1b2.jsonl        working copy e4f1c07a, editor session a1b2, that day (UTC)
  history/12/2026-12-07-e4f1c07a-cli-main.jsonl    working copy e4f1c07a, the command line's runs on branch main that day
  journal/history.lock                             held while a line is written (not in git)
```

### 1. The item hash

- **What is hashed:** the `item` of the envelope as the folder writes it, the whole record: not the envelope's `id`,
  `kind`, `standard`, `key`, `name` or `format`, but every field the model stores in the item, its naming field
  included. A rename is therefore a content change with a new hash, and the same item under another key in another
  project has another hash; the ID, not the hash, says that two items are the same (section 5).
- **The naming field per source** (so it is clear what a rename changes):

  | Source (`storage::library::Source`) | Kinds | Naming field, inside the hashed item |
  | --- | --- | --- |
  | `List` | `part`, `symbol` | `number`, `key` |
  | `Whole` | `title_block`, `plot_frame`, `macro`, `report_scheme`, `property_scheme`, `table`, `page_template`, `layer`, `rule_set`, `labeling_scheme`, `report_definition` | `name` (`labeling_scheme`: items of the nested field `marking/schemes` of `project.json`) |
  | `Whole` | `function_definition`, `property`, `page_type` | `key` |
  | `Map` | `report_form` | none: the key (the report) is the envelope's only, so not hashed |
  | `One` | `plot_style_table`, `dictionary` | none: the key is always `project` |

  The envelope's display `name` is taken from the item's `name` field where the item has one, so it is hashed
  through that field; where the item has none it is not hashed.
- **Normal form:** the item's JSON with object keys sorted and no blanks, hashed with BLAKE3, written as 64 hex
  digits (`storage::library::item_hash`). It does not depend on the line layout of `storage::canonical`, so a change
  of the layout (3.25) changes no hash. A change of the model's serde form does; the save after it writes the item
  file anew and records that as a revision, so the chain stays linked (section 2).
- **One hash for file and memory:** `library::items(prj)` gives kind, key, ID and hash of every item, computed from
  the store form the folder writes (the library kinds through `storage::split_in` and `extract`), so the hash shown
  equals the hash of the `item` of its file. **Assumption:** splitting only the library kinds is cheap; PR 1
  measures it on the 5,000-page bench project and caches per item in the session if it is not.
- The hex form is that of `storage::stamps::hash` (#611); PR 1 calls `blake3` directly and moves to the shared
  function once #611 has merged. Nothing else of 3.13 needs #611.

### 2. Revision lines in `history/`

3.13 writes the first lines of the folder's history, in the form of [plan 3.26](3-26-operation-journal.md#history),
before the journal exists. One line per save or commit and origin that changed library items:

```json
{"v": 1, "copy": "e4f1c07a", "seq": 812, "client": "12", "session": "e4f1c07a-a1b2", "time": "2026-12-07T14:05:09.120Z", "front_end": "editor", "author": "ann", "command": "save", "library": [{"kind": "symbol", "id": "0193a4c2-…", "key": "K_NO", "hash": "9f2c…", "prev": ["41aa…"]}]}
```

- **Entries:** one per item added (`prev` empty), changed (`prev` the hash of the item the save replaced), renamed
  (the same ID under a new key and a new hash; the old file's removal and the new file's write are one entry) and
  removed (`hash` null, `prev` the removed hash: a tombstone). `prev` is a list: a sync that takes the source over
  diverged copies names both (section 5).
- **Where they come from:** `save` and `commit` already read the old file before replacing it (`write_file`) and
  before removing it; for library item files they now return the old and new envelope, and
  `store::history::revisions(old, new)` makes the entries, matched by ID. Order files and record items without a
  file of their own (an empty or repeated key) make no entry. A file another program changed is kept by the save
  (`saved.foreign`) and makes no entry.
- **The working copy's ID (`copy`):** a random 4-byte name per working copy, written as 8 hex digits, kept in the
  computer's record (`Computer`, a new map by project ID and canonical folder path, beside `counters`), so a reclone at
  the same place finds it again, while two clones on one computer, a folder copied by hand and two computers never share
  one (4 bytes, so that two of a project's working copies practically never draw the same one). A run without a record
  (a browser without storage, no data folder) draws one per open. It does not rely on `Project::client`, which is 0 for
  such runs and shared by copies on one computer.
- **Segments:** `history/<client>/<date>-<copy>-<session>.jsonl`, the date in UTC. The editor's session is a random name
  per open; the command line and MCP use `cli-<branch>` (the branch read from the `HEAD` of the git folder above the
  folder, following a `.git` file's `gitdir:` in a worktree or submodule; `detached` for a detached HEAD, `cli` outside
  git), so their runs of one working copy, day and branch share one segment ([D-S6](../decisions.md#d-s6)) and no two
  working copies ever write the same file: git merges of `history/` never conflict.
- **Sequence number:** counted per working copy, kept in the computer's record with `copy`. Before the first line of
  a writer it is raised to the highest `seq` of the working copy's own segments (`history/*/*-<copy>-*.jsonl`), so a
  record that was lost or reset never gives a number twice. The pair (`copy`, `seq`) identifies a line across all
  copies; the reader and the sync de-duplicate by it. `journal/folded.json` gets no field; plan 3.26 then takes its
  writer's number from the same record rather than from `folded.json` (see Order).
- **Writing under a lock:** the writer takes `fsys::Lock` on `journal/history.lock` (ignored by git, as all of
  `journal/`), raises `seq`, appends the line with `FileSystem::append` (3.26 PR 1 added it; the memory file system
  reads and writes the file whole, which the lock keeps from interleaving) and drops the lock. (As built in PR 2:
  the plan's read, add and `write_atomic` was written before `append` existed.) Holding the lock also makes the writer the only user of the segment's
  `.tmp` file. A lock still held after 2 s is waited for no longer and the line is kept for the next save. A lock file
  older than 30 s (its `Stat::modified`; writing a line takes milliseconds) was left by a killed program: the writer
  removes it, takes the lock again and reports the take-over once (the session's warning, `check`). A line that cannot
  be written does not fail the save; it is kept in memory and written by the next. Lines still pending when the session
  closes are written then; those that still cannot be written are dropped and counted, and `check` reports them as a
  gap.
- **The writer belongs to the open project:** `store::history::Writer { copy, session, front_end, author, pending }`
  is a value made when a front end opens a folder and kept by its session (`openecraft_session::Session`, the
  command line's `Session`), passed to every save and commit (`ProjectFolderStore::save_to` and `commit` gain a
  writer parameter; none writes no lines). Closing and opening another project makes a new one. The process keeps
  only the default author name. Tests pass writers of their own, so parallel tests never share one.
- **Origin per edit:** a line's `front_end` is the origin of the edits it records: `editor`, `editor-agent` for edits
  made through `EditorHost` (the assistant and the MCP endpoint, which the editor's session marks), `cli`, `mcp`.
  A save that records edits of two origins writes one line per origin.
- **Author:** the OS login name, overridable in the settings and by an option of the command line
  ([question 3](#open-questions-for-the-maintainer)).
- **When 3.26 lands:** its PR 4 writes the library entries into its transaction lines and this writer is removed;
  lines written before stay valid history lines (version 1, with `copy`, `seq` and `session`). The hash chain between
  segments is 3.26 PR 4's: a segment of 3.13 has no head naming the segments it follows, and PR 4 treats such
  segments as the first of their working copy ([question 1](#open-questions-for-the-maintainer)).

### 3. New folders: Save as and import

`create_at_in` stays as it is: a project of its own, started without history, also for Save as into a new folder
and for `import` from `.oec` or `.oecp` ([question 4](#open-questions-for-the-maintainer)). Its first save gets no
writer, so it writes no "added" entries; the items have their hash and no revisions until their first change, whose
entry names the hash they came with as `prev`. A sync with the original folder still works: the new project's
hashes are in the original's chains. `.oecz` archives keep carrying `history/` as today; `.oec` has none.

### 4. Reading the history of an item

- `store::history::library(fs, dir) -> LibraryHistory` reads every segment below `history/` and keeps the library
  entries by ID, de-duplicated by (`copy`, `seq`). Read on demand (the pane, the tools, a sync), never at open, so
  opening is not slower; the index joins the open cache's indexes in [plan 3.27](3-27-open-cache.md) PR 5 when the
  history grows with 3.26.
- **Time:** written in one form, UTC with milliseconds and `Z` (`2026-12-07T14:05:09.120Z`); read as RFC 3339
  (offsets and missing fractions accepted, as copied lines may hold them) into an instant, never compared as text.
- **Order of an item's entries:** by the chain first (an entry whose `prev` names another entry's `hash` follows
  it), then by `seq` within one working copy, and by time only between entries that neither link nor share a working
  copy. A clock that is wrong on one computer can then only misplace unlinked entries.
- **Per item:** the current hash (section 1), the revisions in that order, the **changed date** (the time of the
  latest entry, in that order, whose hash is the current one), and its **chain**: every `hash` and `prev` value of
  its entries, copied ones included.
- **Gaps:** an item whose current hash is the `hash` of none of its entries was changed outside the history (a build
  before this one, a merge by the merge driver, a hand edit). It is shown as "changed outside the history" with the
  current hash and no date; the next save of it records `prev` = that hash, which links the chain again. An item
  whose current hash is an older entry's (a merge kept one branch's version) is no gap: its date is that entry's.
- A line that does not parse, or of a newer `v`, is skipped and counted; `check` reports it (as plan 3.26 does for
  the journal).

### 5. The rule of a sync

For each item of the source (another folder: its items by `restore`, its history by section 4) matched with the
project's by ID, else by kind and key, and for each tombstone of either side, the cases of storage.md ("Hash and date
together") with the removals added:

| Case | Result |
| --- | --- |
| Same hash | Nothing to do |
| The project's hash is in the source item's chain | The source is newer: offered, taken by default |
| The source's hash is in the project item's chain | The project is newer: kept, reported as "older in the source" |
| Each hash in the other's chain (a revert on one side) | Treated as both changed |
| Neither hash in the other's chain | Both changed: both dates shown, the newer proposed, the user decides |
| An item with no entries on either side | Its date from the last git commit of the file, else the file's time, proposed with a warning; the user decides |
| Only in the source, and its ID or hash in the chain of an item the project removed | "Removed in the project": reported, not taken by default |
| Only in the source otherwise | New: offered, taken by default |
| In the project, and the source's history ends the item's ID with a tombstone whose `prev` is in the project item's chain | "Removed in the source": reported, kept by default, removed only when chosen |

- **Never replaced silently:** without a decision (the tools without `take`) only the "source newer" and "new" items
  are taken; the others are listed with their case and both dates. `take` names the keys to take (or remove)
  despite their case.
- **Taking an item:** its source envelope replaces the project's item through the library files (`restore` of the kinds
  touched), so it reaches the model as an open would read it, as typed ops (`Session::edit_ops`, a `set_field` op per
  record field the take touches; `Ctx::edit` in the command line's session), not `Session::edit`, which
  `legacy_writes.txt` counts as a bypass: one undo step, journalled under 3.26. The project keeps its ID for an item
  matched by key.
- **One owner of the take's history:** the sync does not write history itself. It leaves a pending note per taken ID
  on the session's `Writer` (`pending`: command `sync_library`, the source's chain head for a diverged take, the
  source's entries of the item the project lacks). The save that follows writes, under the same lock, the copied
  entries first (each wrapped as `{"v": 1, "copy": …, "seq": …, "copied": <the source line with only that item's
  entry>}`, keeping its time, author and source `copy` and `seq`), then its own entry for the ID with the note merged
  in: one entry, `command` `sync_library`, `prev` = [the project's hash, and the source's head for a diverged take].
  An undo of the take is an edit like any other: the next save writes one entry back to the project's hash with the
  source's as `prev`; the copied entries stay (they are true of the source), so the next sync reports the source as
  "older in the source", and `take` brings it again.
- **The rule is pure:** `store::library_sync::plan(ours, theirs) -> SyncPlan` and `apply`, without files; the tools
  and the editor read the folders and call it.

### 6. Showing it

- **One implementation for every host:** `store::history` and `store::library_sync` also give the answers of the
  tools as JSON (`history_json`, `sync_json`), so the command line and the editor's host answer alike.
- **Command line and MCP:** the built-in command `list_library_items` (a new area
  `crates/openecraft-api/src/builtin/library.rs`, plugin `library`, a `CtxSpec` listed in `TYPED`; read-only by its
  name) gives kind, key, ID and hash of every item, from the project alone, so the editor's Plugins tab, the
  website's studio and external hosts have it too. The tools `library_history` (one item's revisions, or every
  item's changed date and number of revisions) and `sync_library` (source folder, `dry_run`, `take`) are `Tool`s of
  `cli/src/tools/library.rs`, since they read folders.
- **The editor's assistant and MCP endpoint:** `EditorHost` gains an optional library access (the open folder's
  manifest and the session's writer) and then offers `library_history` and `sync_library` beside `EDITOR_TOOLS`,
  calling the same functions; `editor_offer` lists them. Without a folder (`.oec`, the browser before OPFS) they are
  not offered.
- **Editor:** a pane **Library items** (`ToolPane::LibraryItems`, a command in `openecraft-shell/src/commands.rs`
  with a place in the ribbon's *Master data* tab beside the symbol editor and the forms): a list by kind with key,
  ID, short hash (the full one on hover and copy), changed date and number of revisions; the selected item's
  revisions below. A project not in a folder shows hashes and "no history". **Synchronize library…** (*Master data*
  tab) picks a folder (`openecraft_ui::io::pick_folder`), shows the plan of section 5 with a choice per item for the
  cases that need one, and applies it. The pane's rows and the dialog's choices are kept in a module without UI code
  (`openecraft-panes`), unit tested.
- **Texts:** every new message, column and help text in English, German, French and Spanish
  (`catalog/<area>/required.tsv`), and the further languages where possible; the US spelling "Synchronize", as the
  catalog's existing *Synchronize* entries.

### 7. Placement and what does not change

- **Crates and layers:** `item_hash` and `items` in `storage::library` (layer 8; only the `blake3` crate, no new
  module dependency); `store::history` and `store::library_sync` inside `store` (they use `fsys`, `model`, `storage`
  and `working_copy`, all allowed for `store` in `CORE_RULES`); the new map of `Computer` in `openecraft-model`'s
  `working_copy`; the command in `openecraft-api`; the host access in `openecraft-assistant`; the pane and dialog in
  `openecraft-panes` and the shell. No `CORE_RULES` change. `forms` and `openecraft-model`'s `properties` stay
  untouched (PR 6). docs/architecture.md's paragraph on `storage` and `store` names the new modules.
- **No layout raised:** the item files, `project.json` and the order files are unchanged; `FOLDER_LAYOUT` stays 13
  and `ARCHIVE_VERSION` 8; `folded.json` is unchanged. A build before this one opens the folder, ignores `history/`
  and carries it in its archives and backups (it already does); its saves make no revision lines, which shows as a
  gap (section 4).
- **Split projects and the project server** (`.oecp`, `storage::folder`) have no `history/`: their items show
  hashes and no revisions, until question 3 of [plan 3.1](3-1-project-folder-store.md#open-questions-for-the-maintainer)
  is decided.

## Steps (each a pull request: buildable, tested, editor, CLI/MCP and website work as before)

**PR 1 (S). Item hashes.** `library::item_hash` and `library::items` (section 1); the `library` area with
`list_library_items`; `docs/plugins.md` and its three translations (`docs/de|fr|es/plugins.md`). Tests: for every
example the hash of each item equals the hash of the `item` of its written file; the hash does not change with the
ID, key order or blanks, changes with any field of the content, and changes with a rename of a `List` and a `Whole`
kind; a repeated save keeps every hash; the command runs through a `Plugins` in the test (as `host/tests.rs` does).

**PR 2 (M). Revision lines.** `store::history`: the line form, the `Writer` per open project, the working copy's
ID and `seq` in the computer's record with the raise from the segments, segments, the lock; `save` and `commit` make
the entries of added, changed, renamed and removed items (section 2); `save_to` and `commit` take the writer, and
the editor, the session crate and the command line keep one per open project; `create_at` writes none (section 3).
`docs/command-line.md` and its three translations: the project folder and integrity bullets name `history/`,
`journal/history.lock` and that Save as starts without history. Tests on `MemoryFs` with writers of their own:
- an edit of a symbol writes one line with the old and new hash, a rename one entry with the same ID and a new hash, a
  delete a tombstone, an unchanged save no line; a foreign change makes no line;
- two editor opens write two segments; command line runs of one day and branch append to one segment; two clones on
  the same branch and day (two folders, one computer record, the same client number) write two segments, and their
  folders merged file by file (as git merges them) have no history file in common and no (`copy`, `seq`) twice;
- a reclone: the folder deleted and cloned again at the same place continues `seq` above its segments; with the
  computer record deleted too, `seq` still continues above every line of that working copy; a folder copied by hand
  gets a new `copy`;
- two writers on one `MemoryFs` that interleave reading, adding and writing keep both lines; a lock held by another writer is
  waited for, and one older than 30 s is taken over and reported; a line that cannot be written is written by the
  next save, and pending lines are written when the session closes;
- Save as and an import from `.oec` write no history and no entries, and the first change of an item there names
  the hash it came with;
- the item files of every example are byte for byte unchanged; after a save with a writer every file outside
  `history/` (item, order and record files, `project.json`, the manifest with layout 13) equals that of a save
  without one, so a build before, which already carries `history/`, reads the folder as today.

As built: the editor's session name is 8 random hex digits (two opens of one working copy on one day must not
share a segment); without a computer record the writer keeps the working copy in a record of its own (one per
open). The author is the login name; its setting and command line option follow with `check` in PR 3. A lock taken
over and lines given up are told by the front ends with their other notes (the editor's notes, the warning of a tool's
answer). The branch is read at every write: a program open across a `git switch` writes to the segment of the new
branch (the editor to a new session name); a reftable repository, whose `HEAD` file names no branch, writes to `cli`.
A save that fails after writing item files keeps their line pending for the next save; while lines are pending the
lock is tried once without waiting. A commit takes its files into place as one step (3.26 PR 2) and the line follows the
step: one that did not begin gives no line, one that stopped keeps its line pending for the commit that finishes it. A
crash between the step and its line, or before a stopped step is finished by the next open, leaves a gap ("changed
outside the history"). A line after one cut off by a crash starts on a line of its own. The sequence number is raised from the last lines of the working copy's segments
of the newest day only. A fold of the editor
holds the steps of up to 10 s (3.26 PR 2) and writes one line, with the hashes before and after the fold, named after
the last of its steps that changed library items (`undo` and `redo` as in the journal); a line per step comes with
3.26 PR 4. "With the computer record deleted too" is tested as a record set back (the working copy found, its number
behind the segments) and as a record lost (a new working copy, whose numbers never meet the old ones).

**PR 3 (M). Revisions shown.** `store::history::library` (section 4) with the order, gaps and skipped lines; the
tool `library_history`; the Library items pane, its command and ribbon place, the rows module; texts in four
languages; `docs/command-line.md` and translations; a row *Master data › Library items* in `docs/user-interface.md`
and its three translations. Done-when 2 except the editor's MCP endpoint (PR 4). Tests: an item edited three times
shows three revisions with their dates and authors, the latest date as changed date; two working copies' segments
where the merge kept the older entry's hash show that entry's date and no gap; a working copy whose clock is a day
behind still lists linked entries in chain order; a time with an offset and one without fractions are read; an item
changed by an older build shows "changed outside the history" and the next save links it; a damaged line is skipped
and counted; the rows module lists every item of the demo with its hash; the shell tests find the command's place
and the pane's command.

As built: `store::history::library` reads lines copied by a sync (`copied`) already as the lines they copy, so PR 4
only writes them; revisions linked both ways (a revert on two working copies) are taken by time. `history_json`
gives `notes` (what `LibraryHistory::check` reports) and `skipped_lines`; there is no folder check in the shared
`check` tool, which knows no folder: the command line's `check` of a project folder adds the notes as its warning,
and the pane shows them above the list (the writer's notes of a lock taken over and lines given up are already
shown by both front ends, PR 2). The pane re-reads the history when the project changes or is saved (a job
beside the window, every two seconds at most) and by *Refresh*; its rows and its drawing are one module, `openecraft-panes/src/app/library_items_ui.rs` (the rows,
`Listing`, without UI code and unit tested), in a ribbon group *Library* of the *Master data* tab; dates are shown
in UTC; it does not group revisions by session and day yet (question 7). The author is the identity
the user set for creators and editors (`project.identity`, F27B.9, *Settings › General*; one setting for the name,
not two), else the login name; the command line's option `--author` wins over it for a run and gives way to a command's own
parameter of that name after the command (`import_pdf_comments --author`).

**PR 4 (M). The sync rule, the tools and the editor's host.** `store::library_sync` (section 5) with the tombstone
rows, the tool `sync_library` with `dry_run` and `take`, the pending notes on the writer, the JSON answers shared by
both hosts, and `EditorHost`'s library access with `library_history` and `sync_library`. Done-when 1 on the command
line and through `EditorHost`; done-when 2 for the MCP endpoint. Tests:
- one per row of the table, the removals included: an item the project deleted is not brought back by a sync from a
  library that still has it, and one the source deleted is reported and kept;
- the main test copies a project folder, edits an item in the copy twice, then syncs the copy from the original (the
  older copy): the item stays and is reported, and syncing the original from the copy takes it;
- a sync then a second sync with the same source finds nothing to do; an item matched by key keeps the project's ID;
- a take writes exactly one entry, with `command` `sync_library`; a diverged take with `take` writes one entry
  naming both previous hashes; the copied entries are written in the same save; an undo of a take writes one entry
  back, and the next sync reports the source as older;
- `EditorHost` lists `library_history` and `sync_library` with a folder and not without, and answers as the
  command line does for the same folder.

As built: the rule is `store::library_sync` (`plan`, `apply`, `sync`, `sync_json`); a side is the library files below
a folder (`side_of`: a project folder or any folder with `library/`, its items by `library::items_of` of those files)
with the folder's history, the project's own items taken from the open project. Where each hash is in the other's
chain the side whose history holds every revision of the other's (by `copy` and `seq`) is the newer one, so that an
undo of a take, whose source revisions were copied, is "older in the source" as the tests ask; otherwise it is both
changed. An item without revisions on either side is dated by its file's time only (git's date of the file follows
with 3.29). A take goes through `storage::library::with_files`: the library kinds of the project (without its pages)
split into their files, the source's envelope put in place (with the project's ID for an item matched by key) and read
back with `restore` and `join`, of which only the kinds touched are put into a copy of the project; the front end makes
it one undo step of typed ops (`engine::diff`: the command line's `edit_typed`, the editor's `edit_copy_as` through
`Workspace::change`). Every taken item is named in `library_ids`, also by an ID derived from its key, so that the
front end's `follow_library_ids` keeps the source's ID instead of giving a new key a new one. A row whose key another
item of the project holds (`held_by`: the source renamed an item to the key of one it removed, or of one the project
added) is taken by default only when that item's row is, and refused when chosen without it: its file would
overwrite that item's. The notes are `history::Synced`, left with `Writer::note_sync` before the edit (the editor
writes its folder within the edit); the copied lines are pending lines of their own, and the take's entry follows the
source's head too for a decided take (`prev` = [the project's hash, the source's hash]). `take` is a string of
`<kind>:<key>` names separated by commas (the parameters know no list of texts); an unknown name is refused, and
`dry_run` lists what would be taken. Name, help and parameters of both tools are `openecraft_api::builtin::library`'s
`HISTORY` and `SYNC` with the functions both hosts call; the editor's host reaches the folder and the writer through
`Workspace::folder` and `Workspace::note_sync` rather than fields of `EditorHost`, since the session it works on owns
both.

**PR 5 (M). Synchronize in the editor.** The command and dialog of section 6 on top of PR 4, desktop only (the
browser's folders follow 3.30's OPFS); a row *Master data › Synchronize library…* in `docs/user-interface.md` and
its three translations. Done-when 1 in the editor. Tests: the dialog's model (no UI code) shows the cases of a
prepared pair of folders, proposes the newer date for diverged items and applies only the chosen ones; the shell
tests.

As built: the command `sync_library` of the shell (*Master data › Library*, beside *Library items*; enabled where
the editor has a file system) picks the folder and opens a dialog; its model is `SyncDialog` of
`openecraft-panes/src/app/library_sync_ui.rs` over `store::library_sync::sides`, `plan` and `apply` (`sides` is the
part of `sync` that reads both folders, shared now). A row is first chosen when the rule takes it by default or,
changed on both sides, when the source's date is newer and no other item holds its key; *Proposal* sets the choices
back. *Synchronize* leaves the notes on the session's writer and makes the take one undo step through `edit_copy`
(typed ops), as the editor's host does, and folds the session's journal into the folder, so that the notes are
written with the take; the dialog folds it before it reads the dates too. A plan made before the project changed is made again (the choices of its
rows kept) and nothing is taken until the user confirms again. The tests run on two project folders in the
temporary folder, edited through sessions, since the editor's session writes its folder on the disk.

**PR 6 (S). The by-name imports of the front ends follow the rule.** The merge functions stay as they are
(`forms::merge` in layer 5 and `properties::merge_library` in `openecraft-model` cannot reach `store`). Instead
`store::library_sync::older(fs, dir, prj, incoming)` gives the incoming items whose hash is in the project item's
chain and is not its current hash (the incoming items hashed by putting them into a copy of the project's library
kinds and running `library::items`), and the four callers that take a library from outside filter them out before
the merge and report them as older: `parts_company_forms` (`cli/src/tools/parts.rs`), `import_property_library`
(`cli/src/tools/properties.rs`), the editor's company forms (`openecraft/src/app/files.rs`) and property library
import (`openecraft/src/app/properties_ui.rs`). Subprojects (`subproject.rs`) and macro insertion
(`openecraft-design/src/macros.rs`) carry definitions that belong to the project, not a library sync, and stay as
they are. A part update from the parts server stays on the server's revision numbers
([question 6](#open-questions-for-the-maintainer)). Tests: importing a form library that holds an older revision of
a title block keeps the project's, a newer one is taken as today, the report names the kept items; the editor's and
the command line's filters give the same counts; a subproject and an inserted macro merge their definitions as
before.

**Every PR** adds a `changelog.d/<branch-key>.md` fragment (each is user-visible: a command, history lines in the
folder, a pane, tools, a dialog, import behaviour) and updates docs/architecture.md where it adds a module.

**Conversion.** No project file and no layout change. `history/` gains segments, the computer's record gains the
working copies' IDs and counters. Nothing is converted on open.

## Order and parallelism

- PR 1 → PR 2 → PR 3; PR 4 after PR 2 (it needs the chains and the writer, not the pane); PR 5 after PR 3 and PR 4;
  PR 6 after PR 4. PR 3 and PR 4 can run in parallel.
- **#611 (3.27 PR 1):** not required; PR 1 moves to `storage::stamps::hash` once it has merged. 3.13 no longer
  touches `Folded`, so the two do not meet.
- **With other items:** 3.26 PR 1 takes its sequence number from the computer's record of section 2 instead of
  `folded.json` (plan 3.26 to be amended with it), and its PR 4 takes over the writer of PR 2; 3.15 adds the hash
  chain of segments, the history queries that absorb `library_history`, and its clean-up command keeps library
  entries ([question 2](#open-questions-for-the-maintainer)); 3.27 PR 5 keeps the library history index in the open
  cache; a later pull request of 3.28 (a number per open session) leaves `copy` as it is; 3.8 (master data) builds on PR 4's rule for
  following, pinning and sending back items; 3.9 updates macros with it; 3.29 shows the history of an item with
  git's.

## Risks

- **History lines before the journal:** a second form of writing `history/` until 3.26 PR 4 replaces it. Kept small:
  the line form is 3.26's, and PR 2's writer is one function the journal replaces.
- **A lock left by a killed program** delays revision lines for at most 30 s, never the save itself: the next writer
  takes it over and reports it. 3.26's `.lock` of the folder replaces it.
- **The computer's record** now also keeps working copy IDs; a record lost with its counters is recovered from the
  segments (section 2), so it costs at most a new `copy` for a reclone at another place.
- **A serde change makes revisions:** a model change that writes items differently records a revision of every item
  it touches at the next save. The chain stays right; such lines carry the command that caused them (`convert`).
- **A rename is a new hash:** two projects that name the same item differently never see "same hash"; the ID matches
  them, and the cases of the table decide.
- **Membership, not order:** the rule checks whether a hash is in the other's chain, as storage.md defines it; a
  revert on one side makes both look newer, which the table treats as both changed and leaves to the user.
- **History grows in git:** every library edit adds a line; small, and what 3.15 does for every operation anyway.
- **Authors in git:** the history names who changed an item; 3.15's exports without history and clean-up command
  remove names where a project is handed on.

## Tests per step

PR 1: hash equal to the file's item for every example, independent of ID, key order and blanks, renames per source,
stable under a repeated save, the command through `Plugins`. PR 2: one line per edit, rename, delete, none when
unchanged or foreign, segments per open, per command line day and branch and per working copy, two clones merged,
reclones with and without the record, interleaved writers, stale lock, failed writes retried, Save as and import
without history, item files unchanged, nothing but `history/` added. PR 3: revisions and changed date, merged branches
without a false gap, clock skew, time forms, gaps, damaged lines, the rows of the demo, shell places. PR 4: every row
of the table with the removals, the older copy kept (done-when 1), repeated sync, IDs, one entry per take, diverged
takes, undo of a take, `EditorHost`'s tools. PR 5: the dialog model, shell places. PR 6: older form library kept,
newer taken, same counts in editor and command line, subprojects and macros unchanged. Every PR:
`cargo test --workspace`, both clippy lines, glyph and catalog tests (new texts in all four languages), the
openecraft-site tests of the translated documents it changes.

## Open questions for the maintainer

1. **Write `history/` before 3.26:** 3.13 writes library revision lines in 3.26's form now (section 2), or waits for
   3.26 PR 4 and records nothing until then. Default: write now; 3.26 PR 4 takes the writer over and reads these
   lines as segments without a chain head, and 3.26 PR 1 takes its sequence number from the computer's record.
2. **Clean-up of the history (3.15):** whether removing old history also removes library entries, which a sync
   needs to tell older from newer. Default: the clean-up keeps library entries (hash, previous hash, time, `copy`,
   `seq`) and may blank their authors.
3. **Author of a revision:** default the OS login name, a setting of the editor and an option of the command line
   override it; alternatives: git's `user.name`, or the name of the client (`Clients`).
4. **Save as into a new folder and import:** default they start without history, as they start with a new ID
   (section 3); the chains still link through the hashes the items came with. Alternative: a `create_from(source)`
   that copies the source's segments under a "copied" marker, so the new project shows the old revisions too.
5. **An older item put in place by hand or by git** (a file copied over a newer one, `git checkout <old> --
   file`): default reported after the open, with the data check of changed files (`Loaded::changed`), as "an older
   revision of the item" with both dates, never undone automatically; the folder watcher of storage.md comes later.
6. **Parts from the parts server:** default they keep the server's revision numbers (`portal::check_updates`), with
   PR 6's rule only as an extra guard (an update whose hash is in the project's chain is not offered); the parts
   server records content hashes in a later item.
7. **Revisions per save or per session:** the folder is saved on every change, so an item edited in twenty steps
   gets twenty revisions. Default: one entry per save, the pane groups them by session and day; alternative: one
   entry per item and session, rewritten in the segment until the session ends.
