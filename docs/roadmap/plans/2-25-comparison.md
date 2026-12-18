# Plan 2.25: Comparison of two states or projects, verification of an incoming project

Roadmap item [2.25](../phase-2-object-model.md#2-25) (M, needs [2.4](../phase-2-object-model.md#2-4), whose core is
merged). Design: [queries.md#comparison](../../architecture/queries.md#comparison) and the verification paragraph after
it, resolving [AG-07](../../architecture/coverage.md#ag-07-revision-data-project-comparison-and-verification-of-an-incoming-project).
Issue #1095. Cited code is `master` at `34e838448`.

## Done-when

Comparing two projects lists added, changed and removed objects by ID, and an incoming project is verified in a test.

## What exists today

- **`compare::diff`** (`openecraft-core/src/compare.rs`): the differences of the project to another state as a list
  of `Difference` (element, added / removed / modified, a name, detail texts). Pages and their items, cables,
  harnesses and enclosures pair by ID; **devices pair by tag** (a renamed device is one removed and one added), parts,
  potentials, connection classes, strips, plugs and PLC cards by name; 19 sections of settings are compared whole.
  `take` / `take_all` take selected differences over. Baselines (`model/compare.rs`, a stored copy of the whole
  project) and revisions (pages only) are compared the same way.
- **`revision::compare`**: the items of the pages by page and item ID, with the changed fields as `Detail` (field,
  old, new). An item that went to another page is one removed and one added; there is no "moved".
- **The Compare pane** (`openecraft-panes/src/app/compare_ui.rs`) shows `diff` against a baseline, a revision, a
  project file or a kept version, and takes differences over. **No command** of a plugin compares: the command line
  and MCP cannot.
- **Verification** (`verify.rs`, `openecraft_analysis::verify`, command `check_project_data`): the data check of one
  project (ids, references, options, subprojects) and the counts of the check issues. The planning rules run apart
  (`rules::verify`, command `verify_project`). Nothing compares an incoming project with a reference, and nothing
  tells the findings that are new in it.
- **Not there:** comparison schemes for unrelated projects (matching keys per kind, ambiguous keys, properties
  compared), the comparison as a job with partial results, deleted objects read from the operation log.

## Design decisions

- **A change record as in queries.md**, beside `Difference`: kind (added, removed, changed, moved), kind of object, ID
  in a and in b, name, property, old value, new value; one record per changed property. `diff`, `take` and the pane
  stay as they are in PR 1: the pane's take-over is by element and stays so until PR 4.
- **Within one history objects pair by ID only**: devices by the ID of `Project::names`, so a rename is a changed tag,
  not a removal and an addition; an item whose ID is on another page in b is moved. Objects without an ID (parts,
  potentials, connection classes, strips, plugs, PLC cards) keep their name as key until they get one.
- **Verification of an incoming project is a read-only report** of three parts on the incoming project and a
  reference: the comparison with the reference, the findings of the data check and the checks that the reference does
  not have (by fingerprint, the finding key once [2.34](2-34-check-findings.md) PR 1 is merged), and the violations of
  the planning rules. It changes neither project. The reference is a baseline of the project, or another project
  given whole (a file, a revision snapshot, an archive read by the caller).
- **Commands of the management plugin**, read only, so the editor, the command line and MCP get them at once; the
  other project is a parameter as project JSON (on the command line `--other @file`), as `renumber_working_copy`
  takes `theirs`.

## Pull requests

1. **(M) Changes by ID and verification of an incoming project.** `compare::changes(a, b)` with the change record;
   devices paired by ID, items moved between pages as moved; `openecraft_analysis::incoming::verify_incoming(incoming,
   reference)`; commands `compare_projects` and `verify_incoming` (with `other` / `reference` as project JSON or
   `baseline` by name). Tests: a renamed device is changed (not removed and added), a symbol moved to another page is
   moved, an added page and a deleted cable are listed with their IDs; an incoming copy of the demo with an edit and
   broken data is verified against the demo, with its changes, its new findings and the reference findings left out,
   and neither project changes. Fixes #1095 by the done-when.
2. **(M) Comparison schemes for unrelated projects** (library `schemes/comparison`): per kind of object a matching key
   as a format, tried in order and stepwise (pages by name and type, devices by tag within the paired page, terminals
   by device and designation), foreign keys first, ambiguous keys reported and not paired; the properties compared per
   kind and whether added and removed objects count, project settings included. Needs the library kinds of
   [2.6](../phase-2-object-model.md#2-6) and the format language of [2.7](../phase-2-object-model.md#2-7).
3. **(S) Deleted objects from the operation log**: the comparison of two states of one project folder names the
   deletions of the journal ([3.26](../phase-3-project-file.md#3-26)) between them, with the user and the time, and
   the revision overview lists deleted pages from it.
4. **(M) The Compare pane on the change records**: one row per object with its changed properties, moved objects,
   devices by ID (a renamed device is taken over as a rename), a verification of an incoming project from a file;
   the comparison as a job with partial results (one kind after the other), cancellable ([2.5](../phase-2-object-model.md#2-5)).

PR 1 meets the done-when and closes the item; PRs 2 to 4 go beyond it and become follow-ups of their own once
2.6, 2.7 and 3.26 allow them.

## Risks

- `compare.rs`, `verify.rs` and `revision.rs` are changed by open PRs (#1072 placements, #878 and #883 line types).
  PR 1 adds a module beside them and touches them in a line or two.
- A device without an ID (a project not yet given its IDs) falls back to its tag; `Project::sync_device_ids` runs on
  open, so only a hand-made project meets it.

## Open questions for the maintainer

- Should the Compare pane pair devices by ID too (PR 4)? Taking a rename over then renames the device instead of
  removing one and adding another.
- Is a comparison scheme a library item of its own (as in EPLAN), or part of the check scheme of 2.34 PR 4, whose
  settings queries.md also names for the verification?
- Is the reference of a verification also an archive (`.oecz`) read by the command itself, or is reading it left to
  the caller (the command line reads `@file` today)?
