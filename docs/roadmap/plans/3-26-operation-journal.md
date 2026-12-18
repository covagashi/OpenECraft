# Plan 3.26: Operation journal

Roadmap item [3.26](../phase-3-project-file.md#3-26) (operation journal), with the history of
[3.15](../phase-3-project-file.md#3-15). Design: [ADR 0015](../../adr/0015-json-project-store.md),
[ADR 0002](../../adr/0002-operations-write-path.md), [operations.md](../../architecture/operations.md#operations-and-history),
[storage.md](../../architecture/storage.md#backups-and-integrity). Cited code is `arch/next` at `0f05c9ad`,
read and not run. **Assumption** marks what was not verified in code.

## Goal and done-when

Every operation is safe on disk within milliseconds, the project's files are written in the background, and a save
costs what changed, not what the project holds.

1. **Nothing lost.** A kill right after an operation loses nothing on reopening (kill test).
2. **No waiting.** The UI thread never waits for the journal or a fold (a test with a slow disk).
3. **Saves by what changed.** A fold writes only the files the folded operations touched, and its time does not grow
   with the project (benchmark at 500, 2,000 and 5,000 pages).
4. **Foreign changes.** A replay over files that git changed meanwhile is merged or asked, never applied blindly.
5. **History.** Folded operations land in `history/`, committed to git, and two branches that both edited merge
   their history without a conflict.

## Current state (`arch/next`)

- **Engine** `crates/openecraft-model/src/engine.rs`: `Engine::apply(Txn)` applies all ops of a transaction or none and
  returns its sequence number; `Log` and `Entry` (`engine/log.rs`) keep applied transactions in memory for undo and
  are `Serialize`. Nothing of the log is written to disk. The log's sequence number is the last entry's plus one and
  `Engine::replace` clears the log, so it restarts at 1 on every open and replacement: the journal needs its own.
- **Applying twice:** `SetProp` and `SetField` return `Stale` when the value is not their `before`, `Reorder` when the
  index moved (`engine/object.rs`); a second `Create` of an ID is `Invalid` and a second `Delete` `Missing`. So
  applying a line twice is a conflict today, not a no-op.
- **No flush:** nothing in `openecraft-core`, the session, the command line or the project server calls `sync_all`;
  the save journal survives a crash of the app, not a power cut.
- **Operations** `engine/op.rs`: `Op::Typed(TypedOp)` addresses objects by ID; `Rebase` and `ReplaceProject` mark foreign changes and
  opens. `Op::Legacy` is gone (2.3 PR 16, `da7c3509`): `engine::diff` makes every step typed, and when ids repeat it
  falls back to a `SetField` that carries whole `pages`, `devices` or `parts` (`TypedOp::is_whole_objects`). 2.3 PR 14 and 15 (#106, #107) type the last areas.
- **Saves** `store.rs`: `ProjectStore::commit(&Changeset)`, with `Changeset::between(old, new)` comparing the whole
  project (`storage::split_since`), which is why even an unchanged save grows with the project (415 to 538 ms at
  2,000 pages, [storage.md](../../architecture/storage.md#speed-of-the-storage-layer)).
- **Save journal** `storage/folder.rs` (`.oecp-save`): the files of one save are written beside the old ones, a journal
  names them, then they are renamed, so a save is all or nothing.

## Target

```text
Plant A/
  journal/                       local, not in git
    12-2026-12-03-a1b2.jsonl     the open segment: one transaction per line
    folded.json                  the hashes of the files the last fold produced
    seq.json                     the last folded sequence number
  history/                       committed to git
    12/2026-12-03-a1b2.jsonl     folded transactions of client 12 in one editing session on one day (UTC)
```

### Journal lines

One line per transaction, JSON, appended by a writer thread and handed to the operating system per transaction ([decision 1](#decisions-2026-12-03)):

```json
{"v":1,"seq":4711,"client":"12","session":"a1b2","time":"2026-12-03T14:05:09.120Z","front_end":"editor","command":"move_symbol","ops":[{"typed":{"set_prop":{"object":13194139533400,"page":13194139533313,"prop":"symbol_pos","before":{"pos":{"x":100.0,"y":80.0}},"after":{"pos":{"x":120.0,"y":80.0}}}}}]}
```

Amended with PR 1: an op is the engine's typed op (`{"typed": …}`), `"replace_project"`, or the names of the
fields an op set whole (`{"fields": ["pages"]}`); the folded number is in `journal/seq.json`, not in
`folded.json`, which builds before the journal rewrite on every save without it.

- **Version:** `v` is the version of the operation format; old lines are upgraded when read
  ([versions.md](../../architecture/versions.md)).
- **Sequence number:** the writer's own, one counter for every client the writer orders (alone, host or server),
  never restarted: it continues from `journal/seq.json` and the journal on open, and a replacement of the project folds
  first and starts a new segment. It is not the undo log's number. With `session` it gives the order of all clients'
  operations in the history.
- **Final values:** an op holds the new value (and the old one for undo and history), never a delta. A replay
  checks each op first: if its target already holds the new value (an object that exists for a create, one that is
  gone for a delete, a position already taken for a move or reorder), the op counts as applied; if it holds the old
  value, the op is applied; anything else is `Stale`. Applying a line twice therefore gives the same result.
- **Torn last line:** a line without its newline or that does not parse, at the end of a segment, is from a crash
  and is ignored; anywhere else it is an error that `check` reports.
- **Whole-field operations:** an `Op::Rebase` patch, or a typed `SetField` that carries whole `pages`, `devices` or
  `parts` (`TypedOp::is_whole_objects`), holds whole top-level fields, about 57 MB at 2,000 pages, so its line holds
  only the names of the fields it changed, and the writer folds those fields' files at once. Until the fold such an
  edit is as safe as a save today; the history records which fields changed, without values. `Ctx::edit` refuses
  them; open question: whether `History::track_as` can still emit one, and if not, whether the rule is
  needed for `Rebase` only (amended 2026-12-03).

### Folding

- After 2 s without an edit, after at most 10 s of continuous editing, and at once on Save, close, a branch switch,
  before a git command of the editor and when the pre-commit hook asks ([decision 2](#decisions-2026-12-03)), the
  writer folds: the transactions since the last fold
  name the objects they touched, the store maps objects to files (plan [3.25](3-25-readable-files.md)), and only
  those files are written, through the save journal. `Changeset::between` is no longer needed for saves.
  Amended with PR 2: the session folds on its own thread, as the commits before it wrote (a writer thread for the
  fold stays for when a fold is seen to stop the window); the objects touched are the history's change sets of
  the transactions (`ChangeSet`, the same ops the lines hold, with the pages a rename of a structure level
  reaches), which name the pages: only those pages are compared and split (`Changeset::touched_in`), the fields
  beside the pages are still compared, and a change of the structure rows compares every page. The first fold
  after the folder is attached compares the whole project, since a restored project and a client number
  registered on opening have no lines.
- Before writing, the writer checks that each file still has the hash it had when read; a file changed by someone
  else is merged first ([decision 4](#decisions-2026-12-03)).
- The same atomic save writes `journal/folded.json` with the BLAKE3 hashes of the files, and `journal/seq.json`
  with the last folded sequence number, before the folded lines are dropped (amended with PR 1: older builds
  rewrite `folded.json` without the number); the hashes are those of the
  files (BLAKE3 since [plan 3.27](3-27-open-cache.md) PR 1, with the SHA-256 hashes beside them for older builds).
- **Durable order:** the new files and the save journal are flushed to the disk, then renamed into place, then the
  folder is flushed (`FlushFileBuffers` on Windows); only then are the history lines appended and the folded lines
  dropped from the journal. A rename refused because another program holds the file (antivirus, search indexer,
  OneDrive) is retried with backoff.
- Folded lines are appended to the client's history segment for this editing session and day, and dropped from the
  journal.
- **Write errors:** when a line cannot be written (disk full, a lost share or USB drive), the writer keeps the
  transactions in memory and retries; the editor turns read-only with a banner that says why until they are
  written. A failed fold leaves the journal as it was and is retried with backoff. Amended with PR 2: while the
  journal cannot write (or cannot be opened), every commit folds at once instead, so the changes reach the files
  as before the journal and the editor stays writable; a fold that fails shows its error and is retried after
  1 s, doubled up to 30 s, and at once after the next commit.
- **Suspended apps:** when the browser hides the page (`visibilitychange`, `pagehide`) or a tablet or phone app is
  sent to the background, the writer flushes the journal and folds, as on close, since the system may end the app
  without notice.

### Opening and replay

1. Read `folded.json`. If the files still have the hashes it names (checked through the open cache's folder
   listing), replay the journal lines after the sequence number of `seq.json`.
2. If files changed meanwhile (a `git pull`, a branch switch, an agent's edit), replay through the engine: an op whose
   `old` value no longer matches is `Stale`. Stale ops that touch different properties are merged; the rest are shown
   per object and property and the user decides.
3. A branch switch while the project is open is the same case: the editor folds first, then follows the files.

Amended with PR 3: both cases take the same path (`store::replay`, `engine::replay`): every op is checked by the
rule of the final values, applied one by one, and a stale op is merged where it sets an object, a device row or a
setting whole (a three-way merge of the values as JSON, by key at any depth); the hash check
(`ProjectFolder::changed_since_fold`) only tells whether the files changed since the last fold, for the note shown.
A conflict keeps the files' value and the op that takes the journal's (`Session::replay_conflicts`,
`Session::take_replayed`); the dialog per property is not built yet. The replay is no undo step: the session's
history starts with the replayed project, the first fold writes it at once and then drops the replayed segments. A
run of the command line replays in memory too and, having no journal, writes the folded number and drops the
segments after its next write. A project restored with unsaved changes (`attach_store_to`) does not replay.

### History

- A segment per client, editing session and day ([decision 3](#decisions-2026-12-03); `history/<client>/<date>-<session>.jsonl`,
  the date in UTC), appended only by that session, so two branches never append to the same file and merges never
  conflict. A run of the command line or MCP is not an editing session of its own: the runs of one client append
  to one segment per day and branch (the branch is part of the session name, amended 2026-12-03 in the
  [review](../decisions.md#d-s6)), so two branches never share a file.
- Plain JSON lines in the working tree; git compresses them. `.gitattributes` turns off line-end conversion for
  `history/**` and `*.jsonl`, since a converted line would break the hash chain.
- Each line keeps the writer's sequence number and the session, so the order of all clients' operations, and the
  project at any moment, can be rebuilt across segments.
- Each segment starts with the hashes of the segments it follows (on the same client; several after a merge), so a
  missing or changed segment is found; the segments of several branches form a graph, as commits do.
- Library item revisions are history entries: the op that changes an item records its new and previous hash.
- Privacy: author names and deleted content are in the history; exports without history and a clean-up command (3.15)
  remove them where a project is handed on.

### Other front ends

- **Shared session:** only the host journals ([ADR 0008](../../adr/0008-network-share-collaboration.md)), and each
  transaction reaches the share before the host confirms it. A takeover waits until the old host's lease has expired and creates the next session file ([ADR 0008](../../adr/0008-network-share-collaboration.md#review-2026-12-03-file-lease)), then
  compares sequence numbers: the new host keeps whichever is further, the old host's journal or the transactions it
  received as a guest, and guests resend what was not confirmed.
- **Server:** the same, with the server's disk.
- **Two programs on one computer:** the first program that opens the folder is the host and holds `.lock` with an
  exclusive lock of the operating system; a second program (an agent through the command line or MCP, another
  editor) joins it as a client through `.session` and never journals, and takes over when the host closes
  ([collaboration.md](../../architecture/collaboration.md#several-programs-on-one-computer)).
- **Git:** the pre-commit hook asks a running editor, through `.session`, to fold before the commit; if no editor
  answers and `journal/` holds unfolded transactions, the commit is refused with a message. A `git pull` or branch
  switch is a replay over changed files.
- **Browser:** the same files in OPFS, written by a worker through a synchronous access handle (**assumption:** the
  handle's flush is durable enough; measured in PR 5). The handle is exclusive, so the first tab is the host and a
  second tab joins it as a client through a channel of the browser, taking over when the host tab closes.
- **Every platform** writes through the file system layer of plan 3.25 PR 0, so the writer has no platform code.

## Steps (each a pull request: buildable, tested, editor, CLI/MCP and website work as before)

**PR 1 (M). Journal writer.** The line format with `v`, `seq`, `client` and `session`, the writer's own sequence
number continued on open, a writer thread fed by the engine through a channel, segments, the torn-line rule, whole-field
lines as changed fields, write errors kept in memory. Tests: lines round-trip, a torn last line is ignored, the UI
thread never blocks on a slow writer, the sequence continues after a reopen and a replacement, an operation for which `TypedOp::is_whole_objects` holds writes
only its field names, a full disk turns the editor read-only and loses nothing.

**PR 2 (M). Fold from operations.** Objects touched → files, the fold through the save journal with `folded.json` and `seq.json`,
the durable order and the retried renames, the fold times of decision 2, the check for foreign changes of decision
4. Tests: a fold writes only touched files, equal files to a full save, a kill in the middle of a fold, continuous
editing folds within 10 s, a file changed by another program is merged, not overwritten, a rename refused twice
succeeds on retry. Amended with PR 2: the save journal of a project folder is `.save/fold.json` (`store::fold`),
with the hashes of the new and the replaced files, so that finishing a stopped step overwrites no file changed since,
and every commit of a project folder goes through it; a replacement folds and then opens a journal of a new
editing session (not a new segment of the same one); the fold times are `FoldTimes` of the session, not yet
settings of the editor; the folds of a branch switch, a git command and the pre-commit hook come with 3.29 and PR 5.

**PR 3 (M). Replay.** Open with replay, the hash check, the rule for ops already applied, the merge of stale ops and
the dialog per property. Tests: kill after an op, replay over files changed by git, the same line replayed twice
gives the same project, a create, delete and reorder replayed twice. Amended with PR 3: a kill also before the fold of
a replay (the same project again), a replay by a command line run; the dialog per property moves to a later pull
request (the conflicts and the ops to take the journal's values are there for it).

**PR 4 (M). History.** Segments per client, session and day (UTC), one per day for command line runs, hash chain,
library revisions as entries; 3.15 builds its queries, undo across sessions and the clean-up command on it. Tests:
two branches merge their history without a conflict, a changed segment fails the chain, a checkout with
`core.autocrlf=true` keeps the chain, the order of two clients' operations is rebuilt.

**PR 5 (M). Browser, shares, local clients and git.** OPFS through a worker; the host tab and client tabs; the
host-only journal of a shared session flushed to the share per transaction, the takeover by sequence numbers; a
second program on the same computer joining as a client; the flush and fold when the app is suspended; the fold
requested by the pre-commit hook. Tests in the web build, a second tab that joins and takes over, the editor and a
command line run on one folder (the run's edits appear in the editor, one journal), a takeover after the host lost
power before a flush (the guests' transactions are kept), a commit refused while unfolded transactions wait; the
takeover test of 5.11 uses it.

**PR 6 (S). Benchmark.** Save cost at 500, 2,000 and 5,000 pages before and after; results into
[storage.md](../../architecture/storage.md#speed-of-the-storage-layer). Done-when 3.

## Order and parallelism

- After the last pull request of 2.3 (the typed operations; #106 and #107 first), 3.24, 3.28 and plan 3.25
  PR 0 to 3 (the file system layer and the files a fold writes). PR 1 to 3 in order, PR 4 after PR 2, PR 5 and 6 last.
- 3.3 with 3.27 (pages on demand, open cache) and 3.29 (git in the editor) build on it.

## Risks

- **Flush cost on Windows and shares:** a flush per transaction may cost milliseconds. The writer batches lines that
  arrive within a few milliseconds; measured in PR 6, with the durable fold (the 0.8 ms of plan 3.25 is for one
  file, a fold writes several plus the folder).
- **History size in git:** every edit stays forever. JSON lines compress well in git; the clean-up command removes
  old detail where a team wants it.
- **Clock skew:** times come from each computer; order is by the writer's sequence number, never by time.

## Tests per step

PR 1: round trip, torn line, slow writer, sequence after reopen, legacy lines, full disk. PR 2: only touched files,
equal to a full save, kill in a fold, fold within 10 s, foreign change merged, retried rename. PR 3: kill after an op,
replay over changed files, a line replayed twice. PR 4: merge of two branches' history, broken chain, line ends,
order across clients. PR 5: web build, second tab, editor and command line on one folder, takeover after a lost
flush, commit refused with unfolded transactions. PR 6: the benchmark. Every PR: `cargo test --workspace`, both clippy lines, glyph and
catalog tests.

## Decisions (2026-12-03)

1. **Durability.** Working alone: each transaction is flushed to the operating system at once (survives a crash of
   the app) and to the disk at every fold and at least once a second (a power cut loses at most about a second).
   Hosting a shared session or running the server: each transaction reaches the share or the disk before it is
   confirmed to anyone, since others already act on it; transactions that arrive together share one flush.
2. **When files are written:** batched, never per edit (the journal already makes every edit safe; rewriting files
   per edit would rewrite the same page dozens of times and keep git, sync tools, virus scanners and shares busy).
   A fold runs after 2 s without an edit, after at most 10 s of continuous editing, and at once on Save, close, a
   branch switch, before a git command of the editor and when the pre-commit hook asks for it. Both times are
   settings.
3. **History segments:** a new segment per editing session and per day (UTC); command line and MCP runs of one
   client share one segment per day and branch.
4. **No lost foreign change:** before a fold writes a file, the writer checks that the file has not changed since it
   was read. If it has (an agent, an editor, a `git pull`), the change is merged first as in a replay; a fold never
   overwrites a change it did not make.
5. **One writer per folder on a computer:** the first program is the host, a second one (an agent, another editor, a
   second browser tab) joins it as a client.
6. **Same property:** the user decides, in a replay and in live editing
   ([collaboration.md](../../architecture/collaboration.md)).
