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

Amended with PR 4: a segment is `history/<client>/<date>-<session>.jsonl` of the client, session and day of each
line (`store::history::keep`), so a host that folds the lines of several clients writes each to its client's
segment, and a replay that drops the segments of a killed session appends their lines to that session's segments.
The header (the first line) names each followed segment with the length of its whole lines then and their BLAKE3
hash, not the hash of the whole file: a segment may still grow after another followed it (the command line's
segment of the day, a session's segment that a second program's segment followed), and its later lines count as
concurrent with the follower. A new segment follows the segments of its client with lines no other segment
follows. The order is rebuilt from that graph and the numbers (`history::ordered`): one writer numbers all
clients of a session, and the numbers of two computers are not comparable, so a segment comes after the lines
it saw of the segments it follows and concurrent segments go by their numbers. A run of the command line, which
has no journal, numbers its steps after the journal and its segment of the day (`cli-<branch>`, the branch read
from `.git/HEAD`) and records the number as folded only when no journal line waits; until PR 5 an editor that has
the folder open counts on its own. Library revisions as entries and what shows or checks the history for the user
are left to 3.15 (`history::check` and `history::read` are there for it).

### Other front ends

- **Shared session:** only the host journals ([ADR 0008](../../adr/0008-network-share-collaboration.md)), and each
  transaction reaches the share before the host confirms it. A takeover waits until the old host's lease has expired and creates the next session file ([ADR 0008](../../adr/0008-network-share-collaboration.md#review-2026-12-03-file-lease)), then
  compares sequence numbers: the new host keeps whichever is further, the old host's journal or the transactions it
  received as a guest, and guests resend what was not confirmed.
- **Server:** the same, with the server's disk.
- **Two programs on one computer:** the first program that opens the folder is the host and holds `.lock` with an
  exclusive lock of the operating system; a second program (an agent through the command line or MCP, another
  editor) joins it as a client through `.session` and never journals, and takes over when the host closes
  ([collaboration.md](../../architecture/collaboration.md#several-programs-on-one-computer)). Amended with PR 5a:
  the editor hosts and a command line or MCP run joins it. Amended with PR 5b: a second editor joins as a guest
  and takes over when the host closes or is killed; a long-lived MCP server or command line run that hosts is
  left for later. Amended with PR 5c: an MCP server that opens a folder no program hosts is its host, with a
  journal of its own, and answers the other programs between its tool calls; a one-shot command line run does not host.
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
`core.autocrlf=true` keeps the chain, the order of two clients' operations is rebuilt. Amended with PR 4: also a fold and a replay
that keep their lines in the history before the journal segments go, and the runs of the command line in one
segment per day and branch; library revisions as entries move to 3.15 with the queries.

**PR 5 (M). Browser, shares, local clients and git.** OPFS through a worker; the host tab and client tabs; the
host-only journal of a shared session flushed to the share per transaction, the takeover by sequence numbers; a
second program on the same computer joining as a client; the flush and fold when the app is suspended; the fold
requested by the pre-commit hook. Tests in the web build, a second tab that joins and takes over, the editor and a
command line run on one folder (the run's edits appear in the editor, one journal), a takeover after the host lost
power before a flush (the guests' transactions are kept), a commit refused while unfolded transactions wait; the
takeover test of 5.11 uses it. Amended with PR 5: split in two. **PR 5a** (this one) builds what runs natively:
the editor's session hosts its project folder (`store::local`: `.lock` held with `FileSystem::try_hold`, a listener on
127.0.0.1 named with a key in `.session/local.json`); a command line or MCP run that opens the folder asks it to fold,
reads the files and sends each step, which the editor applies as a step of its history from the run's origin and
journals, flushed before it answers (one journal); a step the editor refuses (a value it changed meanwhile) makes the
run read the project again, and a host that does not answer leaves the run without writes. `fold_journal` of the
command line is what the pre-commit hook calls (`local::fold_before_commit`): the commit is refused while lines wait
unfolded. The editor flushes and folds when its window loses the focus (`Session::window_focused`, which in the browser
also covers a hidden page). Tests: the editor and a command line run on one folder, a refused step, a host that does
not answer, a commit refused with unfolded transactions, the fold when the window goes to the background. **PR 5b**:
only the editor hosts so far (a second editor still journals beside the first, and an MCP server does not take over
when the editor closes: the takeover by a client); the hook is not installed in `.git/hooks` (with 3.29, git in the
editor); the browser (OPFS through a worker, host and client tabs through a channel of the browser, the takeover, tests
in the web build); the share (the host-only journal flushed per transaction, the takeover by sequence numbers, the
test of a host that lost power before a flush).
Amended with PR 5b (this one): **other hosts and the takeover.** A second editor that opens a folder another
editor hosts follows it as a guest instead of journaling beside it (`store::local::guest`): it sends its
transactions on a thread of its own, and the host publishes every line it journaled (`Host::publish`, flushed
first while a guest follows, decision 1), which the listener gives to the guests without the host's thread
(`Request::Since`, a long poll of a second); the guest applies them by the rule of the final values as changes
no undo takes back. A gap (another epoch: a change of whole fields, a line the journal refused; a guest more than
4,096 lines behind) and a refused transaction make the guest read the files after a fold. When the host goes the
guest takes over (`Session::take_over_host`): it holds `.lock`, replays what the old host's journal holds,
continues the numbers after every number it saw (`Journal::go_on_after`: the takeover by sequence numbers; the
new host keeps whichever is further, the old journal or what it received) and journals the transactions the old
host never confirmed; when another program took over first it follows that one and sends them there. A command
line run whose host was killed replays the host's lines before it writes alone. **Shares:** `store::lease` holds
the lease of ADR 0008 (`.session/<n>.json` by exclusive create, heartbeat, takeover after the lease, the fences
`.save/<n>/` moved to `.save/stale/`, the check before a write), tested on the file system in memory; nothing uses
it yet. The command-line docs show the one-line pre-commit hook. Tests: a second editor follows the host (one
journal, the host's change no undo of the guest's), the guest takes over when the host closes, a takeover after
the host lost power before a flush keeps the guests' transactions (the lines the share lost, numbers after the
ones the guest saw), a run whose host was killed replays its lines, the lease (takeover after it, two at once,
hand-over, fencing). Left for later: a long-lived MCP server or command line run as the host (it needs a journal
of its own and to answer between tool calls); the guests on a network share (the connection over the network, its
certificate and the host-only journal flushed to the share per transaction through the lease; 5.11 tests it on
the servers and NAS of ADR 0008); the saves staged in `.save/<n>/`; the hook installed by the editor (3.29); the
browser (OPFS through a worker, host and client tabs through a channel of the browser, tests in the web build);
the dialog per property for a refused or conflicting transaction.

Amended with PR 5c: **an MCP server as the host.** An MCP server (`openecraft-cli mcp`) that opens a project folder
no program hosts holds it as the editor does (`cli/src/session/hosting.rs`): a journal of its own (`Journal::open`)
takes every step of its history at once (undo and redo as such), published to the guests and flushed first while
one follows; the files follow in a fold of what the run's project and the files differ in (the run has no change
sets of the editor's history yet), with the folded number, the folded segments to the history and the replayed
ones dropped, after the fold times of decision 2, on a request, on `save_project`, when the server opens another
project or saves elsewhere and when it ends; a failed fold is tried again after 1 s, doubled up to 30 s. Its
input is read on a thread of its own, so that the loop of the server answers the requests of the other programs
(`Session::serve_clients`: a fold, a transaction applied as a step of its history from the sender's origin)
between the messages, woken by the listener; one that arrives during a tool call waits for its end (the
listener's 60 s before a request not taken is withdrawn). A command line run or a second MCP server joins it as
before, an editor follows it as a guest (PR 5b), and a second MCP server that joined it hosts the folder when it
ends (`rejoin`: the steps the host never took are its first lines). When the server ends it answers the guests of
this program, folds and lets go of the journal and then the lock; killed, its journal is replayed by the guest
that takes over. `fold_journal` of the server itself folds directly instead of asking its own listener. A one-shot
command line run does not host: it writes the folder before it ends, and a host for the length of one command
would only make the next program wait for it. Tests: the MCP server hosts and a one-shot run does not, an MCP
host and an editor guest (each edit once, in order, the undo of each side), the guest takes over when the host
ends and when it is killed (nothing lost), a second MCP server joins and hosts after the first ended, a request
during a tool call is answered after it, the fold of the pre-commit hook through the loop of a server waiting for
its agent. Still left for later: a joined MCP server does not follow the host's changes between its tool calls
(it reads them again when a step is refused); the folds compare the whole project. (An edit a guest made before
its first read of the files after the host's fold was no undo step of it; PR 5b now keeps it.)
Amended with PR 5c after review: a fold that kept files another program changed (`Saved::foreign`; the fold
itself succeeds and records its number) reads the project again from the files, with a warning, as a save does,
instead of taking the run's project for written; the tools that read or write the files of the hosted folder from
the disk (`show_file`, `check_files`, `find_device`, `fmt`, `copy_project`, `convert_project`, `reorganize_project`)
fold it first (`Session::files_current`); a step the journal refused or holds without its values counts as unsaved
until a fold, and a transaction of a guest whose line did not reach the disk is folded before the answer; a run
that takes the folder over from a host that went without an answer (`rejoin`) writes the folder alone once, then
hosts, so a step the old host journaled is not journaled twice; a manifest named without its folder is hosted in
the current one. Kept as decided: a request waits for the end of a tool call, and one not taken within the
listener's 60 s is withdrawn (a one-shot run then does not write its changes, the pre-commit hook refuses the
commit), as for an editor busy in a long frame.
Amended with PR 5c after a second review: the server lets go of the folder it hosts for `open_project` only when
that folder is opened again (another project is read first) and hosts it again, or joins the program that took it,
when an open or a save elsewhere fails, so that it never writes the files beside a host; every step is flushed to
the journal before the tool answers, also without a guest (once per tool call; the editor still does not wait per
edit). Kept as decided: a fold that keeps foreign files drops the run's changes to them, guests' steps included
(their lines go to the history), as the editor host does; tools name a project folder, not a folder above it.
Amended with PR 5c, **staged saves** (left for later by PR 5b): a fold or commit of a folder written under the
lease of a share (`ProjectFolderStore::stage_under`, `Session::host_under_lease`; `lease::Held` shares the lease
between the saves and the heartbeat) is staged in the fence `.save/<n>/` of its session (`fold::apply_staged`):
the files go there as `w<i>`, the save journal is written there and renamed to `.save/fold.json` (with the session
and the BLAKE3 hash of every file), the files are renamed into place from the fence, a file to remove is moved into
the fence and removed there, and the journal moves back into the fence at the end, so every rename needs the fence.
A host whose fence a new host moved to `.save/stale/` changes no file more and fails with `LeaseError::Lost`; a
commit starts only while the last renewal is younger than half the lease, and the folds of the session renew it
first when the heartbeat is due. A step a crash stopped is finished by its host at its next commit, or by the new
host from `.save/stale/<n>/` with the files that hold the journal's hashes (`fold::recover_as`); a program without
the lease leaves a step whose fence is still there to its host. **Decided: staging only under the lease.** The ADR
names the lock of the operating system as the guard on a local disk and the lease as the only one on a share, and
staging needs the session number of a lease (there is none under `.lock`) and costs a rename more per removed file
and a journal moved twice; on a local disk the steps stay beside their places as in PR 2. Tests (in memory): a step
staged and renamed into place, a host stalled in a save whose fence a takeover moved aside changes no file
afterwards, a crash between two renames repaired by the host and by a new host, a staged file without its hash left
out, a host whose renewal is older than half the lease starts no save, a commit after a takeover refused, the
session's folds staged, renewed and refused after a takeover. Still left for later: claiming the lease when a
folder lies on a share and the heartbeat of a host that does not edit (with the guests on a share, 5.11); a whole
save (`ProjectFolder::save`) is checked against the lease but not staged.
Amended after the review of PR 5c: a program that only reads (`fold::recover`, run by every load, peek and page
read: a guest, a tool, a host that lost the lease) never finishes a staged step, also when its fence was moved
aside; only a writer does (`fold::recover_as`), which names the files whose staged bytes lost their hash, and a
commit counts them with the files another program changed (`Saved::foreign`) instead of leaving a half repaired step
unreported. The daily backup, the `.gitignore` and `.gitattributes` and the manifest (a raised layout, a change of
format) of a commit under a lease are files of its staged step, no longer written beside it after a check. A host
removes the session files and the fences of the hosts before it after its first commit (`Held::clean_once`), never
while a save journal waits and never a fence of its number or above, and nothing once it lost the lease. A takeover
moves a fence that a stalled host still holds a file open in again after a growing wait. **Decided: the folders a
staged step needs are still made before it**, outside the fence: making them through the fence needs a folder
creation that never makes the fence again, which the file system interface lacks, and a host that lost the lease
meanwhile leaves at most an empty folder (its renames find no source). Tests: a reader leaves a step of a fence
moved aside, damaged staged files named, a commit under a lease writes only in the fence, the hosts before cleaned
after the first commit, a lost host cleans nothing, a fence held open moved after the wait.
Amended after the second review of PR 5c: the repair of a staged step needs the fence of the host that repairs, as
a step of its own does: a file to remove and the journal are moved into its fence and removed there (a staged file
renamed into place is gone from where a later host would look), so a host that lost the lease in the middle of a
repair removes no file and no journal of the host after it. The takeover finishes the step the host before left
(`lease::claim`) before the new host or anyone reads the files, so that its open replays the old host's journal
over the files of the whole step and readers never keep seeing half of it; a file whose staged bytes lost their
hash there is counted by the first save (`Held::take_damaged`). A commit that finishes a step of its own host sees
the files the step put in place as they are now, so that its record of hashes names them. The journal of a staged
step is `.save/staged.json`: a program before staged saves finishes `.save/fold.json` as a step beside its places
and would remove the files of a staged step and its journal. Tests: a host stalled in a repair removes nothing of
the next host, a staged journal never at `.save/fold.json`, a takeover finishes the step before the open, a commit
that finishes its own step records its files.
Amended with PR 5d: **the guests on a network share** (left for later by PR 5b, 5c and the staged saves). A program
that opens a folder on a share claims the lease instead of `.lock` (`store::share::open`); a share is told by its
path (`\\server\share`, which the canonical path of a mapped drive is too, a network mount of `/proc/self/mounts`;
`Session::set_share` for any folder, as the tests and a front end with a setting do). The first hosts: it listens
on every address of its computer and writes the address, a new key, its program and process into its session file,
renews the heartbeat on a thread of its own while it runs (`share::Hosting`, also when nobody edits) and hands the
lease over when it closes. The next joins it with the requests and answers of one computer (`local::Request`,
`Answer`, the same listener and guest), sealed (`share::wire`). **Decided: a key instead of a certificate.** The ADR
names an encrypted connection whose certificate guests check against a fingerprint in the session file; no crate
of the workspace makes a certificate (`rustls` and `ring` are in the lock file through the HTTP clients, `rcgen`
is not, and `ring` does not build for the browser that core builds for), so host and guest prove the key of the
session file to each other with a keyed BLAKE3 hash of two random numbers, never sending it, and every message is
then encrypted with a BLAKE3 key stream and carries a keyed hash of its number (the simplest secure option of the
ADR: only who reads the share joins, and no other machine poses as the host). Unlike a certificate it gives no
forward secrecy; the random numbers come from the hash seeds of std (`uuid::random`), as the keys of one computer
do. Per transaction the host checks the lease before it applies a guest's transaction, flushes the line to the
share, and checks again before it confirms or publishes it (`Host::confirm`, `share::confirmed`), and so before it publishes a line to a guest; a host
that finds a higher number refuses and writes nothing more (`Host::lost`). The takeover is `lease::claim` once the
heartbeat is older than the lease (at once after a hand-over): the next number, the old fence to `.save/stale/`,
and the old host's lines replayed up to its last complete one though its program may still hold them as live
(`replay::pending_taken_over`, `share::taken_over_lines`). Tests (the file system in memory, loopback, an injected
clock per program): a guest follows the host over the network (one journal, on the share before the answer), a
refused authentication (a guest with another key, and a request of the protocol of one computer, reach nothing),
a takeover after the heartbeat stopped whose old host wakes, writes nothing and rejoins the new host as a guest,
the heartbeat of a host that does not edit and a lost host noticing it, two guests taking over at once with one
winner, the sealed messages (no key and no text on the wire, a changed message refused); in the session (a folder
on the disk told to be a share): a second editor follows the host over the network and takes over when it closes,
a host that lost the lease confirms nothing. Still left for later: a session whose host lost the lease rejoins the
new host by itself (done after the review, below); a guest whose host went without a
hand-over asks again at every frame until the lease runs out; the fold of a new host still stops below the lines of
an old host whose program holds them as live (done after the review, below); guests that cannot reach the host opening
read-only, the permanent owner and the check-out; an MCP server or command line run on a share (they keep the
lock); the lease times as project settings; macOS mounts not told as shares; 5.11's tests on the servers and NAS of
ADR 0008.

Amended after the review of PR 5d: **a host that lost the lease.** The new host records how far it read the old
host's journal, as ADR 0008 says (`journal/<client>-<session>.cut`, `journal::write_cut`, written by
`share::taken_over_lines`); the lines of that session after the cut are never read (`journal::segments`,
`replay::drop_replayed`, which drops the segment and the cut with the last segment of its session), and
`journal::live_floor` leaves a session with a cut to the new host, so its fold no longer stops below the lines it
took over. A session that opens a folder on a share and takes it over (not only a guest whose host went) replays
those lines too (`Session::replay_taken_over`). The old host, once its heartbeat or a check of the lease finds the
higher number, gives a request it holds no answer (a guest hears none, `Failed::Unanswered`, and sends its
transaction to the new host instead of dropping it as refused), closes its listener, drops its journal and follows
the new host by itself, sending it its own steps journaled after the cut (`Session::leave_lost_host`; without a
cut the new host has not read the journal yet and reads them all). A check of the lease that fails after the line
is written answers nothing either (whether the new host read it is not known; sent again, a transaction already in
the project is refused as stale and the guest reads the files). A check that fails for a moment before a line is
published (the share) makes the guests read the files again instead of leaving a gap. **The two guards exclude each
other:** a program that would take `.lock` joins a host that holds the lease within it (`lease::holder`,
`Client::join`, `Host::start`), and a program that would claim the lease joins the program that holds `.lock`; each
looks for the other after it took its own, so of two that start at once one sees the other (where the lock of the
operating system reaches across the share). The lease names the host it took over from as `claim` read it
(`Lease::previous`), not as read before. Only a host that has not written where it is reached is asked again
(`share::Unopened`); a share that cannot be read is not. The listener serves at most 64 connections at once and
closes one idle for a minute, also in the middle of a message; the debug form of a session file hides its key; the
name of a Linux computer comes from `/proc/sys/kernel/hostname` or `/etc/hostname` when the environment has none, and
a host of a computer without a name is never taken for one of this program. Tests: in the session a guest of a host
that lost the lease reaches the new host, a lease check that fails for a moment makes the guest read the files, a
lost host sends its later step and leaves nothing to replay, a share that cannot be read is not asked again; in
core the cut, the fold past the lines taken over, both guards joining each other, the bound of connections, the
name of the computer, the previous host and the hidden key. Still left for later: the claim and the connection on a
job thread instead of the session's; the moment between the new host reading the old host's journal and writing the
cut (a line written then is neither read nor sent again).

Amended after the second review of PR 5d: **no write without the lease, and no line left behind.** An editor whose
folder lies on a share and that can neither host nor join it (`share::open` fails, the retries for a host that has
not announced itself run out, the journal cannot be opened) no longer goes on alone, which wrote the files without
a lease or a fence beside the host: it drops its journal, refuses its folds with the reason, says so once and tries
again every 2 s from `serve_clients` (`session::local::Unhosted`; `fold_due_in` wakes the window for it), then hosts
and journals, or joins and sends, what no host confirmed and the steps made meanwhile. A new host that cannot read
the old host's journal or write the cut no longer hosts (`share::taken_over_lines` fails on a cut not written,
`Session::give_up_share` hands the lease back and becomes unhosted), and `lease::claim` reads an expired session
file the share did not give once more and fails on an error of the share instead of taking over without the host
before (`Lease::previous` none only for a file that does not parse). The lost host without a cut sends all its
steps journaled after the folded number (a new host that read them refuses them as stale). **Decided: the cut
stays.** `replay::drop_replayed` no longer removes a cut with the last segment of its session: whether the program
of a session still runs is told by the lock of the operating system, which ADR 0008 does not trust on a share, and
a removed cut would let its later lines be replayed; a cut is a few bytes per takeover. The check, write and check
of a guest's transaction is one function the session uses (`share::confirmed`, which replaces the test-only
`share::record`), and a check that fails for a moment (`LeaseError::Stale`, `Io`) answers nothing instead of
refusing, so the guest sends it again instead of losing it. A guest on a share bounds its waits (handshake 10 s,
`Since` 6 s, `Apply` 80 s, a fold as on one computer) and a guest that closes waits for its sender at most 5 s, since
over a network a host whose computer went sends no reset (no TCP keepalive in std). The listener takes at most 8
connections of one address before they prove the key (`local::HANDSHAKES_PER_ADDRESS`). The session file names the
lease of its host (`SessionFile::lease`), which `lease::claim` and `lease::holder` wait for when it is longer than
their own. The debug form of `local::Announcement` hides its key. **Not changed: the random numbers of the key.**
`uuid::random` hashes with keys std seeds from the random numbers of the operating system per thread, and the key is
a BLAKE3 hash of eight of them; a fixed `uuid::set_source` is mixed in by XOR, which takes nothing from them, and
the targets without random numbers of the system (the browser) have no sockets; `getrandom` would be a dependency of
core with a branch per target. Tests: in core a session file the share fails to give is not taken over, a shorter
lease waits for the host's, the cut stays and the old host's lines after it stay unread when its segment is written
again, the outcomes of `confirmed` (a check that fails for a moment, a takeover while the line is written), a guest
whose host goes silent hears it within seconds and closes at once, a flood of one address holds 8 connections, the
hidden key of an announcement; in the session a folder that can be neither hosted nor joined is not written until it
can, a new host that cannot write the cut does not host and the old host sends its steps, and a lease check that
fails for a moment answers a guest nothing.

Amended after the security review of PR 5d: **the key from the operating system, and writing needs more than
reading** ([collaboration.md, Security of the connections](../../architecture/collaboration.md#security-of-the-connections)).
The decision of the second review on the random numbers is reversed: the key and the random numbers of the handshake
come from the operating system (`getrandom` 0.4 with `wasm_js`, already in the lock file, which builds for the
browser without a branch per target; `wire::fresh`), and nothing is hosted when it gives none; `uuid::random` (the
hash seeds of std, not promised to be unpredictable) stays for names that are not secret. The handshake is
`OECSHARE/2`: the host sends its random number first and proves the key last, after the guest's proof, so it gives a
machine without the key no hash of the key to guess against; both proofs and all keys hash the transcript (protocol,
both numbers), so a changed version fails. The handshake has one deadline (10 s) instead of a wait per read, which a
peer sending a byte now and then stretched to minutes; at most 16 connections in all (`local::MAX_HANDSHAKES`) and 8
of one address have not proved the key, so a few machines no longer fill the 64. A frame carries a keyed hash of
its number and length, checked before the message is read, and the message is read as it arrives, so a changed
length costs neither 512 MiB nor a minute. **Decided: an admission for writing.** The key lies in a file every
reader of the share reads; a guest writes `.session/guests-<n>/<id>` (the hash of a secret of its own) and sends
the id and the secret with an `Apply` or `Fold` (`share::Admission`, `share::Admit`); `Since` needs none, so who
may only read follows. The host listens on the address it names (`share::reached`) instead of every network. Handing
over empties the key of the session file, and a released file is not joined; `Lease::clean` removes the admissions
of the hosts before. **One computer uses the same handshake** with the key of `.session/local.json` (a key of the
operating system too), which now names its computer: a program no longer sends its key to whatever listens at the
port (another user, or nothing of a host of another computer whose lock a share shows), believes no answer without
the host's proof, and joins no session file of another computer (`Client::local`). The key is overwritten when it
goes and the requests a host has not answered are counted by its name (`Secret::name`). **Not changed, with the
reason:** a certificate or an exchange of keys (X25519, Ed25519) for forward secrecy and a host only the host can
be: no crate of the lock file does it for every target of core; until one does, a share must be encrypted where the
network is not trusted (written in collaboration.md). The session number is not hashed into the transcript (the key
is new for every session); an end of the connection between two messages is not authenticated (one request and one
answer per connection: a cut answer is no answer, and the request is sent again). Tests: in core the bytes of the
operating system and no key without them, a peer that proves nothing gets no proof of the host, a trickled handshake
cut off at its deadline, a guest of version 1 refused, a changed length refused before the message is read, the
bound of handshakes in all, a reader of the share that follows but changes nothing while a guest that wrote its
admission changes the project (a copied hash and a name with a path are refused), a handed-over session file without
the key and not joined, a session file of another computer and an older program not joined, a program at the
host's port gets no key and is not believed, a request of the protocol before refused.

Amended after the third review of PR 5d: **a flood of handshakes does not keep a guest out, and a reader follows.**
With 16 places for handshakes shared by all, a machine holding 16 slow ones (8 of each of two addresses, opened again
at the deadline) made the host drop every guest, which took the drop for a refusal: its sender threw its
transactions away and its follower stopped for good. Now a new handshake beyond the bound of its address (2) or of
all (16) cuts off the oldest instead of being refused (`local::Shaking`; the cut thread ends within 50 ms, as a
shutdown does not wake a read on every system), the deadline is 3 s, a host that refuses a guest's proof answers with
random bytes in place of its own, so a dropped connection is no refusal (`Failed::Unanswered`, only a proof that
fails is `PermissionDenied`), a client tries a handshake that was cut off again with a growing wait
(`Client::handshake`), and a follower that is refused asks again later instead of stopping. Write admission had made
a guest without one (a reader, or one whose `Admission::write` failed) loop for ever: its first reload asked a fold
that was refused. A fold needs no admission now (it writes only what the host journaled); a transaction without one
is answered `Answer::NotAdmitted` (`Failed::NotAdmitted`, `Event::NotAdmitted`), which the session tells once and
takes back by reading the files, never sending it again; the admission is written up to three times. One computer
checks the same admission (`.session/guests-local/`, emptied by each host that starts): a user of a terminal server
who may only read the folder reads `local.json` too. A program keeps its admission for the joins of one session
(`Admission::of`), and the host reads an admission again after 5 s, so one removed from the folder admits nothing
more. Tests: in core 16 slow handshakes present and a guest's transaction applied, the bounds cut off the oldest, a
host that cuts the handshake off is no refusal, a guest without an admission (through `Guest::start`) reads the
files, follows the host and is told its changes are not taken, a program of this computer without an admission
cannot apply, one admission for the joins of a session and a removed one admits no more.

Amended after the fourth review of PR 5d: **the handshakes are counted before a place, and nothing young is cut.**
The places of the listener were taken before the handshake was counted, and a handshake cut off kept its place until
its thread noticed: one address reconnecting fast filled all 64 and kept every guest out. Now `Shaking::start` runs
first and may close a new connection at once; one cut off counts until its thread ends (an address at most 4, all at
most 32); a handshake younger than `HANDSHAKE_GRACE` (500 ms) is never cut off, a new one when all are younger is
closed, and IPv6 addresses count by their network of 64 bits. A flood of more than 8 addresses still keeps new
connections out while it lasts (a limit in `collaboration.md`): what it no longer does is cut off a handshake that
began. The host's check of an admission takes only a file that is gone (or holds another hash) for no admission: a
read that fails otherwise keeps what it read before, or answers nothing, so a share that reconnects no longer throws
a guest's edits away (`Admit::admits` is `Option<bool>`). A wrong key at the handshake is `Failed::OtherKey`, not a
refusal: the sender takes the host for gone at once, keeping the transaction, and the follower and the fold of a
reload after three in a row, so a guest whose host's port was taken by another rejoins instead of waiting forever.
A join writes its admission only for a program that changes the project (`Client::join_to_read`, `Client::admit`): a
commit of git and a command line run that only reads leave none. Tests: one address reconnecting as fast as it can
holds at most 4 places, the bounds of one address and of all with the grace and those cut off, a guest's handshake
not cut off by nine reconnecting addresses, an admission the share cannot read for a moment still admits, a guest
whose host's address answers with another key hears Gone and keeps its transaction, a commit leaves no admission.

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
