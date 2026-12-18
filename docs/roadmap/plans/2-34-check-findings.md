# Plan 2.34: Check findings with stable keys, acceptance state, schemes, scoped runs

Roadmap item [2.34](../phase-2-object-model.md#2-34) (M, needs [2.4](../phase-2-object-model.md#2-4), whose core is
merged). Design: [queries.md#checks](../../architecture/queries.md#checks), resolving
[AG-16](../../architecture/coverage.md#ag-16-checks-findings-acceptance-state-schemes-scoped-runs). Issue #1078. Cited
code is `master` at `743b2594d`.

## Done-when

A finding keeps its key across runs, an accepted finding stays accepted, and a scoped run covers only its scope, tested.

## What exists today

- **Issue** (`openecraft-base/src/issue.rs`): severity, message template and arguments, one `target` (page index,
  item id), `check`, `accepted`. `code()` is `check.<hash of the template>`; `fingerprint()` is
  `code:<hash of the arguments>:<item id>` and is what an acceptance is stored by.
- **Acceptance** (`openecraft-model/src/model/checks.rs`): `CheckSettings::accepted`, a list of `Accepted { id, message,
  note, user, date }` with the fingerprint as `id`. `checks::apply_settings` marks issues accepted, `accept` adds or
  removes an entry, `stale_accepted` lists entries no issue matches. The entries change through commands
  (`accept_message`, `remove_stale_accepted`, the Check pane), so already by operations (`engine/op.rs` has
  `check_settings`). Three places read the stored id as text: `working_copy::renumber_texts` rewrites its item id on a
  client clash, `openecraft_api::accepted_check` takes the check name from it (runs of completed findings, the stale
  list of a scoped run), and the MCP / command line output and `accept_message` call it `fingerprint`.
- **Scoped runs** (roadmap F15.3, `openecraft-core/src/ext.rs`, `openecraft_api::run_check`): `RunScope` (project, pages,
  items), `entire_project`, `completed_only`; a check is `Local` or `Global` and may have a per-page entry
  (`Check::pages`). `CheckRun::covers` decides by the issue's one `target`, so a finding of a global check about two
  objects is in the scope only by the object it points at.
- **Schemes**: a JSON file with `disabled` and `levels` (`checks::scheme_json` / `apply_scheme`); no library kind
  `schemes/checks`, no categories, no parameters.

## Design decisions

- **The key stays readable, not an opaque hash.** Key = `<check>.<template hash>:<discriminator hash>:<object ids>`,
  ids sorted and joined by `+` (`0` for none). The check name and the ids must stay readable: the renumbering of a
  working copy rewrites ids inside it, and completed-only runs read the check name. This is the hash of queries.md
  written out in parts; the parts are what the design hashes.
- **The default discriminator is the arguments**, as in today's fingerprint. A finding with one object and no
  discriminator of its own therefore has exactly the key it has today, so stored acceptances stay valid: an old
  `id` is already a key and is taken as it is (no check needs to run on load). A check gives a discriminator of its own
  (`Issue::discriminated`) where its arguments hold names or places; the key then survives a rename or a move of the
  object too. Until a check does that, its key survives runs and unrelated edits, not a rename of its object.
- **Findings name all their objects** (`Issue::about`): a duplicate-tag finding names every device. The key, the
  renumbering and the scope read them; `target` stays the place the editor shows.
- **Findings without an object stay without one.** A page-level finding (`(page, 0)`) or one without target cannot
  gain its page ID on load, because the old fingerprint holds no page; it keeps arguments as its identity until its
  check names the page object (PR 2, with a one-time match of the old key).
- **Acceptance stays in `check_settings.accepted`**, a record per key; it gains a `state` only when the maintainer
  wants "completed" apart from "accepted" (open question).
- **No new file format**: the field names stay (`id` holds the key), so an older build still reads the file.

## Pull requests

1. **(M) Finding keys and acceptance by key.** `Issue::objects`, `Issue::discriminator`, `Issue::about`,
   `Issue::discriminated`, `Issue::finding_key` (`fingerprint` goes); `apply_settings`, `accept`, `stale_accepted`
   and the CSV by key; `Accepted` documented as a finding state record (the ids of an old file are keys of the same
   form already and are taken as they are); `renumber_texts` renumbers every id of a key; the worker carries the new fields; external
   plugins may send `objects` and `discriminator` with an issue. MCP and the command line keep the name `fingerprint`
   (`key` there is the message template), now holding the finding key. Tests: a key is the same in two
   runs and after an unrelated edit; an accepted finding stays accepted after a run and after save and reload; an old
   file's accepted entries convert. No change to the checks themselves.
2. **(M) Stable discriminators in the built-in checks**, after the open 2.19 and 2.20 PRs that change
   `openecraft-analysis/src/checks.rs` have landed: the checks whose arguments hold tags, page names or places
   (`loc_str`) give a discriminator and name their objects; page-level findings name the page; an old key matches
   once and is rewritten by an operation. Test: an accepted finding stays accepted after its device is renamed and
   moved.
3. **(S) Scoped runs by objects.** `CheckRun::covers` asks every object of a finding (PR 1 lists an accepted
   finding as resolved by a scoped run only when all its objects are in the scope, so that it never says resolved for
   a finding the run did not cover); `RunScope::Items` from a
   selection or a function in every front end. Test: a global finding about objects in and out of the scope is in it,
   one about objects out of it is not, and a scoped run changes nothing outside.
4. **(M) Check schemes as library items** (`schemes/checks`): per check enabled, severity, category and parameters;
   the project and the parts library name their scheme; today's scheme JSON imports into one; the message list groups
   by category. Needs the library kinds of [2.6](../phase-2-object-model.md#2-6).
5. **(S) Finding states with their objects.** A state record whose objects are all deleted is deleted with the last one
   (by the operation that deletes it); maintenance removes the rest, as today.

## Risks

- Changing a check's discriminator changes its keys: every such change needs the one-time match of PR 2 and a test.
- `host.rs` and `working_copy.rs` are changed by many open PRs; PR 1 touches them in a few lines only.

## Open questions for the maintainer

- Should "completed" (EPLAN's flag on a message, E-15-019) be a state of its own beside "accepted", or is an accepted
  finding the completed one, as `completed_only` treats it today?
- Is a key that an older build silently does not match (after PR 2) acceptable, or should PR 2 raise the file format?
- The finding key is called `fingerprint` in the MCP and command line answers and in `accept_message`, because `key`
  there names the message template: rename both at the next `API_VERSION`?
