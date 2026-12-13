# Plan 2.3: typed operations as the only write path

Roadmap item [2.3](../phase-2-object-model.md#2-3). Depends on 0.2 ([ADR 0002](../../adr/0002-operations-write-path.md), accepted) and 2.1
(hidden ObjectIds, file format 3; assumed merged first). Architecture:
[operations.md](../../architecture/operations.md), [ids-and-names.md](../../architecture/ids-and-names.md),
[object-model.md](../../architecture/object-model.md). Not repeated here.

**State 2026-12-12: done.** The last PR removed `Prj::legacy_mut`, `History::track`, `track_as` and `amend`, the
allowlist `legacy_writes.txt` and `Session::edit_in_next_revision` (no front end used it; released pages take their
next revision inside a command, `Plugins::run_txn`). The write guard (`no_write_bypasses_an_operation` in
`openecraft/src/conventions/tests.rs`) fails any real bypass; `Ctx::edit` is none ([D-R3](../decisions.md#d-r3)). Every
remaining writer of derived state is placed (the "Hidden derived state" risk below):

- `Project::normalize` and the working copy of a project folder (`Project::work_here`) run on the project before
  `History::new` / `History::replace`, so they are no step and undo never reaches before them.
- A project that becomes a working copy later (`Session::work_on_copy`, after a save into a folder) takes its client
  number through `History::rebase`: the committed project and every undo step take it too.
- The fixups of a commit (device ids, library ids, structure boxes, cable glands) run on the project after the ops and
  join their transaction (`History::track_ops`, `Engine::apply_over`): undo takes them back with the edit.
- The pages of report blocks that follow the project are typed ops: joined to the step that moved their rows
  (`History::join_last`) when nothing is pending, else kept open for the next commit.
- An open edit that a rebase lands under (changes of others, `Session::sync` and `take_over`) is made again of the
  ops between the new committed project and the project, so it still fits. Ops that still do not fit at a commit (a
  value that is not equal to itself, a NaN, makes every op on it stale) are not compared whole any more: the change
  and its fixups are taken back and the user is told, as on the command line. An object holding a NaN therefore
  cannot be edited until the value is a number again; project files cannot hold one (JSON has no NaN).

Tests set up a project before the session is made, write through ops, or use `Prj::test_edit()` and `Session::edit`
(feature `test-support` of `openecraft-session`, module `session/test_support.rs`, enabled only by dev-dependencies): a guard that records what it
changed as typed ops (`engine::diff` against a copy), the `Ctx::edit` pattern. The tests of `History` make their steps
with the ops of `engine::diff`. The external plugin protocol is unchanged: a returned project is diffed into one
transaction (`Plugins::run_txn`).

## Goal and done-when

Every change to a project, from the editor, command line, MCP, plugins and importers, is a typed, invertible operation applied by one engine.
Undo, redo and history are read from the operation log.

Done when (roadmap): a test fails any write that bypasses an operation, and undo and redo work from the log for every command.

Not in this item: persistence of the log (3.1, 3.15), incremental queries (2.4), batches as a feature (2.18), shared-session undo rules (2.40),
branches (3.12), numbering allocation (2.31). 2.3 builds the seams they need.

## Current state (base: checkout `objectids`)

- **History by snapshot.** `openecraft-core/src/history.rs`: `History::track(&Project, can_commit)` compares the project with `committed` (full
  `Project` equality plus a full clone per step, max 200 steps). `undo`/`redo` copy whole projects back. `rev` is the cache key for everything derived.
  `rebase` rewrites all steps for foreign changes (`storage::take_over`, split folders).
- **Session** (`openecraft-session/src/session.rs`): `pub prj`, `pub history`. `commit(can_commit)` runs `structure_boxes::follow` and
  `routing3d::glands::follow` (both take `&mut Project` plus the `before` project) and then `history.track`. `undo`/`redo` call the history.
  Analysis, device index and routing are rebuilt when `history.rev` changes (`refresh`, `refresh_analysis`, `invalidate`). `dirty` compares `history.state()`.
- **Editor** (`openecraft/src/app.rs:1464`, `app/remote_ui.rs:492`) and **website** (`website/src/studio.rs:131`, `views.rs:65`) call `session.commit` once per frame.
  All editor tools (canvas, panel layout, property panes, dialogs) mutate `session.prj` directly.
- **CLI/MCP** (`cli/src/session.rs`): own `Session` with `Option<History>`; `run_command` calls `Plugins::run`, then the `follow` fixups and `session.commit()`
  (`cli/src/tools.rs`, about lines 160-180). Some tools replace the whole project (`cli/src/tools/management.rs`: extract and insert subproject, `*s.project_mut()? = edited`).
- **Plugins** (`openecraft-api/src/host.rs`, `Plugins::run`): checks parameters, clones the project (`before`), calls `CommandFn = dyn Fn(&mut Project, &Args)`
  (`openecraft-core/src/ext.rs`), restores the clone on error. About 58 built-in command tables in `builtin/<area>.rs`; `builtin::effect(name)` classifies `Read` vs `Change`
  by name prefix and a `READ` list. External plugins (`external.rs`) get the project as JSON and return a changed one. The website runs commands through `Studio::run` (`website/src/studio.rs`).
- **Collaboration** (`openecraft-core/src/collab.rs`): whole-part locks and merge of locked parts; `Snapshot` and `SaveRequest` carry whole projects.
- **Model** (`openecraft-core/src/model.rs`, 2738 lines; `model/ops.rs` holds `Clip`): `Project` is one serde struct with `Vec<Page>` and `BTreeMap` side tables keyed by tag.
  Some kinds already have `u64` ids from `Project::next_id`; 2.1 adds ObjectIds beneath the tags. `openecraft-core/src/ops.rs` (1533 lines) is the existing editing library
  (place, move, rotate, delete, paste): mutate-in-place functions taking `&mut Project`.
- Size of the job: about 980 `&mut Project` occurrences in 177 files outside tests.
- `openecraft/src/conventions/tests.rs` (`CORE_RULES`) enforces layering; it is the natural home of the bypass test.

## Target design (summary)

Details in operations.md; only the shape needed for the steps is listed.

- `Op`: a versioned enum of typed records naming objects by ObjectId (2.1). Each has an inverse computed at apply time from the old value.
- `Txn`: a group of ops with client, time, front end and command name; the unit of undo.
- `Engine` (new, in `openecraft-core`, headless): owns the `Project`; `apply(Txn) -> Applied { changed, inverse }`; keeps the op log, per-client undo and redo stacks and a
  sequence number. It replaces `History`. `rev` stays as a derived counter so caches keep working.
- Front ends hold `&Project` for reading. Writes are `engine.apply`. A command body emits ops through a sink instead of mutating.
- Interim op `Op::Legacy`: a coarse op carrying a before/after patch of the changed top-level project fields. It is what snapshot comparison turns into. It makes undo, redo and
  the log uniform from PR 2 on; each later PR shrinks its use until it is deleted.

## Migration: sequence of pull requests

Each PR is buildable and tested alone, and the editor, CLI/MCP and website work after it. Strangler: the snapshot path lives on as `Op::Legacy` until the last PR.

**PR 1. Operation vocabulary and engine skeleton, no behaviour change.**
Add `openecraft-core/src/engine/` (`op.rs`, `txn.rs`, `log.rs`, `engine.rs`): `Op` (only `Legacy`), `Txn`, `ClientId`, `Origin` (editor, cli, mcp, plugin, import),
`Engine::new(Project)`, `apply`, `undo`, `redo`, `log()`. `Legacy` stores the changed top-level fields as before/after values (per-field `PartialEq` table finds them; the model's
`Shared<T>` helps sharing), so it costs less than a full project clone. Register in `CORE_RULES` and `docs/architecture.md`. No front end uses it yet.

**PR 2. `History` becomes a thin wrapper over the engine.**
`History::track` calls `Engine::apply` with one `Legacy` op (same 200-step cap, same `rev`, `state`, `committed`, `rebase` semantics). `rebase` becomes an op kind that cannot be
undone across, as today. Session and CLI session are unchanged. Existing `history/tests.rs` pass untouched; new tests on the log (each step has client, front end, time). First
behaviour-identical swap, easy to review.

**PR 3. Write guard and the bypass test (the ratchet).**
- `Session.prj` and the CLI `Session.project` become private with `prj() -> &Project` and `edit(origin, command, |&mut Project|)`, which wraps the closure in a txn and records
  `Legacy` for what changed. The old `project_mut()` stays only as `legacy_mut()`.
- A `conventions` test scans the workspace for `&mut Project` parameters, writes through `session.prj` and `legacy_mut` calls and compares them with an allowlist
  `openecraft/src/conventions/legacy_writes.txt` (path, count). It fails when a site appears off the list and when a listed count falls (forcing the list down: a ratchet).
  This is the roadmap's "test fails any write that bypasses an operation" once the list is empty.
- Debug and test builds: `Engine::apply` panics on a `Legacy` op from a command marked typed (PR 6 on). Release builds
  do not check this (`Engine::check_typed`); the tests are the guard. `Op::Legacy` itself is gone since PR 16
  (`da7c3509`).
About 20 call sites change in `openecraft`, `website`, `cli`.

**PR 4. Commands run through the engine (CLI, MCP, website, editor Plugins tab).**
`Plugins::run` gains a variant taking the engine: opens a txn with origin and command name, runs the command on the engine's working copy, drops it on error and commits on success
(replacing the clone-and-restore in `host.rs`). The `follow` fixups (`structure_boxes`, `routing3d::glands`) run inside the same txn so they undo together; today they sit in
`Session::commit` and `cli/src/tools.rs`. Whole-project replacement (`management.rs` subproject tools, open, replace) becomes an op `ReplaceProject` that clears undo, as today.
`openecraft-api` keeps its layer rule. External plugins keep the JSON protocol: a returned project is diffed into `Legacy`, so no `API_VERSION` bump. `docs/plugins.md` says commands are recorded and undoable.

**PR 5. Typed ops for the core objects (needs 2.1).**
First real ops over ObjectIds: `Create(kind, parent, data)`, `Delete`, `SetProp(object, prop, value)`, `Move`, `Reorder` (sort keys come with 2.15). Addressing before 2.6: a `PropRef` enum of
known fields per kind (`SymbolInst` tag, position, rotation, ...; `Page` name, ...), not string paths; 2.6 replaces it with schema paths. Each op has `apply` and `inverse`.
Convert the functions of `openecraft-core/src/ops.rs` (place, move, rotate, delete, paste) to emit these; the canvas tools call them. A txn open during a drag is committed once at its
end (this replaces the `can_commit` flag of `track`).

**PR 6 to N. Convert area by area (parallel).**
One PR per `builtin/<area>.rs` (about 58 tables; small ones grouped): the body takes a context whose methods emit ops; a command listed in a `TYPED` table in `builtin.rs` must not
produce `Legacy` (the check of PR 3). Order by use: `pages`, `devices`, `structure`, `properties`, `drawing`, `wiring`, `terminals`, then the rest. Importers and sample builders
(`importers.rs`, `kicad`, `aml`, `dxf_import`) emit one `Import` txn of typed ops. Editor panes (property panels, `panel_ui`, parts assignment) convert in their own PRs per area. Every
PR removes its entries from `legacy_writes.txt`.

**Last PR. Remove the fallback.**
Delete `Op::Legacy` (done, PR 16), `legacy_mut`, snapshot `PartialEq` tracking and `History`; `Session.history` becomes `engine`; `rev` is the op sequence number. The bypass test has no
real bypass left and fails any new one; `&mut Project` inside an engine step (`Ctx::edit`) is allowed ([D-R3](../decisions.md#d-r3), amended 2026-12-03). Update AGENTS.md (the "Undo" rule says to mutate the `Project` and rely on snapshot comparison) to "every feature defines its
operations and their inverses".

## Order, parallelism, dependencies

- Serial: PR 1, 2, 3, 4. They touch core files that everybody touches; keep them small and merge fast.
- PR 1 to 4 do not need 2.1 and can start before it merges. PR 5 onward needs ObjectIds.
- After PR 4, area PRs for commands that need no create or delete (reports, exports, check settings) can start with value-setting ops on side tables; the rest wait for PR 5.
- Parallel: area PRs and editor-pane PRs (different files, different people or agents).
- Unblocks: 2.4 (changed set from `Applied.changed`), 2.18 (batch = txn with deferred refresh), 2.40, 2.12, 2.16, 2.17, 2.19, 2.31, 3.1, 3.5, 3.12, 3.15, 3.19, 3.22.
- Independent of 2.2. 2.6 replaces `PropRef` (small follow-up).

## Risks

- **Performance.** Per-op cost must stay below today's full clone plus `==` per frame. Ops record only old values; `Legacy` diffing is per field and skipped while `can_commit` is false;
  the log is bounded in memory until 3.1. A benchmark on the largest sample project is added in PR 2 and checked in every later PR. A drag must stay one txn.
- **File compatibility.** 2.3 saves no log, so no file change. Op serialisation is versioned from the start so 3.1 and 3.15 can persist it; no variant is renamed after a release.
- **Persisting the log (3.26).** The journal keeps its own sequence number, since `Log` restarts on open and on `replace`; a replay treats an op whose target already holds its new value as applied (today a second `SetProp` is `Stale`); and a `Legacy` or `Rebase` patch is journalled as the names of its changed fields only, folded at once ([plan 3.26](3-26-operation-journal.md#journal-lines)).
- **Merge conflicts.** Area PRs touch the same trees as other phase-1 and phase-2 work (`model.rs`, `ops.rs`, `builtin/*`). Convert a file in one PR, avoid reformatting, rebase often.
  The allowlist file conflicts easily: one line per file, sorted.
- **Plugin protocol.** Must stay backwards compatible; a returned project is diffed, not refused.
- **Hidden derived state.** What `follow` and `normalize` write into the project must be inside the txn or marked derived, else undo drifts. Audit in PR 4.
- **Inverse correctness** of structural ops (delete then recreate under the old ID, name clashes): property tests, below.
- **Undo semantics.** Per-client stacks replace the single stack; a solo session has one client, so what users see is the same until 2.40.

## Tests per step

- PR 1: op serialisation round trip; `Legacy` apply then inverse equals the original; log entries carry client, origin, time, command.
- PR 2: existing history tests unchanged; differential test of undo and redo against the old `History` on a recorded session; the 200-step cap; benchmark baseline.
- PR 3: the conventions test fails on a seeded fixture with a new `&mut Project` site and on a stale allowlist count.
- PR 4: for every built-in command (`Plugins::commands` with `Effect::Change`, sample arguments from the registry): run, undo equals the project before, redo equals after; a failing command
  leaves project and log unchanged; `follow` fixups undo with the command; an external plugin result is one undoable txn.
- PR 5 onward: per-op inverse property test (random project from `testkit`, random op, apply, inverse, equal); a drag is one txn; paste, delete and undo keep ids.
- Area PRs: the area's commands leave the allowlist, and a test asserts no `Legacy` op for them. The PR 4 test, tightened to "no `Legacy`", is the done-when test at the end.
- All PRs: `cargo test --workspace`, both clippy commands, the i18n catalogs for any new user-visible text (undo list labels from command names need `tr_const!` in four languages).

## Open questions for the maintainer

1. Property addressing before 2.6: typed `PropRef` per kind (proposed; more work per kind, checked by the compiler) or generic serde paths (covers everything fast, loses types)?
2. How long may `Op::Legacy` live? *Answered: it is gone (PR 16); the ratchet is frozen and falls area by area ([D-R3](../decisions.md#d-r3)).*
3. Where does the engine live: `openecraft-core` (proposed; `ops.rs` needs it) or a new `openecraft-engine` crate?
4. External plugins: keep returning a whole project that is diffed into one op, or require ops from the next `API_VERSION` on?
5. Undo list in the UI: show command names from the log (catalog entries for about 150 commands) or a generic "Edit" until editor ops are named?
6. Shared sessions before 2.40: is "own stack only" the right visible behaviour for the undo count in the quick access row?
