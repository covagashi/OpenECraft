# Plan 3.22: Interchange (foreign IDs, import mapping with dry run, export profiles)

Roadmap item [3.22](../phase-3-project-file.md#3-22). Depends on 2.3 (typed operations; [plan](2-3-operations.md))
and 2.1 (hidden ObjectIds). Architecture: [storage.md, Interchange](../../architecture/storage.md#interchange) (foreign keys, import,
external editing, export profiles, open question 7), [operations.md](../../architecture/operations.md). Not repeated
here.

## Goal and done-when

An importer never writes: it proposes operations, the user sees them as a diff and accepts or rejects them. Every
object that came from or went to another system can carry that system's ID, so a second import finds it again.
Exporters take a profile instead of hard-wired settings.

Done when (roadmap): an import shows a dry-run diff before it applies, and a re-import matches objects by foreign ID,
covered by a test.

Unblocks: 4.1 (EPLAN import keeps the EPLAN object IDs), 4.17 (EPLAN round trip), 5.10 (SAP, Teamcenter, Windchill),
1.10, 1.11 and 1.13 on the new model ([phase 1](../phase-1-speed.md#migration-to-the-new-model)). 4.16 (characters
of a target) becomes a field of the export profile.

Not in this item: library items as files (3.4; shipped profiles move there when it lands), the format language (2.7;
scheme keys start as a fixed list), the operation journal (3.26), the EPLAN formats themselves (4.1, 4.17).

## Current state (`master`, 2026-12-10)

- **Foreign keys (PR 1).** Objects have ObjectIds (`objectid`, `Project::names` for devices, `id` of pages, symbols,
  cables, harnesses; all in `openecraft-model`). `Project::foreign_keys` (`model::foreign_keys::ForeignKeys`,
  `openecraft-model`) holds by system and foreign ID the object, one key per object and system, written by the
  typed op `TypedOp::ForeignKey` (`engine/object.rs`, the table ops in `engine/tables.rs`); an edit that changes the
  table becomes key ops, not the whole field. Stored in the index of a project folder (a field without a rule in
  `storage.rs`), kept by `collab`. Commands `list_foreign_keys`, `set_foreign_key` and `remove_foreign_key` of the
  plugin `integration` (`openecraft-api`); the check `foreign_keys` (`openecraft-analysis`) lists keys whose object
  is gone. Nothing fills the table yet.
- **`Project::import_sources`** (`Rule::Map` in `storage.rs` of `openecraft-core`): source records an importer keeps
  for data without a native field, by a key of the importer. Untyped JSON, no link to an object.
- **Importers** (`ext::Importer` of `openecraft-core`; `openecraft_formats::importers::builtin`: `.epr` and `.epj`;
  plugins add more) read a file as a **new project** (`Imported { project, left_out }`). Nothing imports into the open
  project through the registry.
- **Imports into the open project** exist outside it, each with its own matching: ERP/PLM (`openecraft-integration`:
  `integration::import` builds a `Preview` of `Change`s with old and new value and conflicts, `integration::apply`
  writes them), AutomationML (`openecraft-aml`: `aml::import(&mut Project, …)`, writes at once), tables from CSV
  (`openecraft-panes`: `app::tables_ui::import_csv`) and DXF blocks as symbols with tags (`openecraft-dxf`:
  `dxf_import::import_page`).
- **Exporters** (`ext::Exporter`) take `Args`; AutomationML derives GUIDs from names (`aml::guid`), so a rename
  changes the GUID.

## Target (summary)

- **`ForeignKeys`** in the project: (system, foreign ID) → ObjectId, unique on (system, foreign ID), at most one key
  per object and system. Written only by the op `TypedOp::ForeignKey`, so it is logged, undone and shared.
- **`Proposal`**: what an import would do, as typed ops plus rows for the user (added, changed, deleted; object,
  property, old and new value; matched by foreign key or by scheme key; ambiguous and unmatched records). Applying it
  is one transaction, one undo step, with the foreign keys of new objects in the same transaction.
- **A new extension kind** in `Registry`: an importer into the open project (`Merger`, name to be settled in review)
  that returns a `Proposal` from `(&Project, bytes, &Args)`. Built-in and external plugins get it, the editor shows
  the diff, the command line and MCP have `--dry-run` (the default) and `--apply`.
- **Import scheme**: key per kind (device tag, page name, part number, cable tag; the format language of 2.7 later),
  field assignment with a status per field, rules for an empty value, an object missing from the file (leave, mark,
  delete) and the key property.
- **Export profile**: exporter, object set, fields, languages, the characters the target accepts (4.16) and the
  foreign-key system to write; derived GUIDs (name-based UUID from the project ID and the ObjectId, system
  `openecraft`) for formats with a place for one.

## Steps (each a pull request: buildable, tested, editor, CLI/MCP and website work as before)

**PR 1 (S, done). Foreign keys.** `ForeignKeys` (a field of `Project`, kept in the index of a project folder: one
file per system, `Rule::Map` with a new layout, follows when 4.1 fills the table),
`TypedOp::ForeignKey { system, foreign, before: Option<u64>, after: Option<u64> }` with inverse and the checks
Stale (another object holds the key) and Invalid (the object has a key of that system already); merge in `collab`.
Commands `list_foreign_keys` (by system or object) and `set_foreign_key` / `remove_foreign_key` as `CtxSpec` entries.
A check: a key whose object is gone (kept, not deleted with the object: a re-import reports it). Texts in the four
languages. Tests: undo and redo, uniqueness, save and load, the data of a shared project, paste and macros.

**PR 2 (M, done). Proposal and the import extension.** `Proposal` with its rows and `Proposal::apply` as one transaction;
the extension kind in `Registry`, `Plugins`, `external.rs` and `docs/plugins.md` (backwards compatible: a new
message); `import_into` on the command line and MCP with `dry_run` (default true). Matching by foreign key first,
then by the scheme key, else new; ambiguous matches listed, never guessed. A test plugin imports a CSV of devices
twice: the second run matches every row by foreign key and proposes only the changed values (the done-when).

**PR 3 (M, done). Diff in the editor.** A pane that shows a proposal (rows grouped by added, changed, deleted, with old and
new value, a filter, rows that can be unticked); accept applies the ticked rows as one undo step. The pane's state
and drawing in `openecraft-panes` (`app::<pane>`); command, ribbon place and `ToolPane` per `openecraft-shell`; texts
in the four languages. Done as *File › Import › Import into open project*: the file is read once per value of the
parameters, an edit of the project only matches again. Left for later: a dropped file or one opened by *File › Open*
opening the preview, and a choice between two imports of one extension (the pane takes the first, `import_into` has
`merger`).

**PR 4 (M). Import schemes and the first users**, in two pull requests:

- **4a (done). Import schemes.** `ImportScheme` (`Integration::import_schemes`, in the project until 3.4 makes
  them library items): the columns of the device tag, the foreign ID and each field, each with a conversion (steps
  `trim`, `upper`, `lower`, `prefix:`, `suffix:`, `strip:`, `replace:old=new`; the format language of 2.7 later),
  and the rule for a device with a key of the system that the file no longer names: leave, mark (listed) or delete
  (proposed, done only when chosen; a device used beside the device list is only listed, and its key stays, so that
  a later import says it was deleted). An empty value keeps the filled one. `interchange::map` and `propose_with`,
  the column status (found, missing, ignored) in the proposal; a merger keeps the columns as the file names them
  (`Record::source`). Commands `set_import_scheme`, `list_import_schemes`, `remove_import_scheme`; `import_into`
  takes `scheme` and deletes only what `only` names; the preview chooses and edits schemes.
- **4b (done). The first users.** ERP/PLM import (`integration`) moves onto `Proposal` (its `Preview` and conflicts
  become rows of the kinds part, placement, wire, document and project, `FieldChange::conflict`) and finds a renamed
  page by its document number, a foreign key of the connector recorded at the export and the import. AutomationML
  import too: `aml::propose` (rows of stations, bus systems and modules, `Proposal::whole`: applied as a whole),
  `import_automationml` takes `dry_run`, the editor shows an AutomationML file in the import preview first, and the
  ID of each module is a foreign key of the system `automationml`, so a card renamed since is found again.

**PR 5 (M). Export profiles**, in two pull requests:

- **5a (done). Profiles.** `ExportProfile` (`Integration::export_profiles`, in the project until 3.4 makes them
  library items): the exporter, the language, the values of its parameters as text and the characters of 4.16.
  Commands `set_export_profile`, `list_export_profiles`, `remove_export_profile`; `export` takes `profile` (the
  parameters given win, `format` is optional then); an exporter with `accepts` gets the characters as the argument
  `charset` (`interchange::charset_of`), and the PLC exporters (1.10) write their tags in them. File › Export lists
  the profiles of the project.
- **5b (done). IDs.** `ProjectInfo::id` (a v7 UUID for every new project, also one made from a template; none in a
  file of an older version). `objectid::guid` derives the GUID of an object from it and the object's id (UUIDv8),
  `object_of_guid` reads the id back, so an object deleted since is reported, and refuses GUIDs of another project or
  of a project without an ID. The system `openecraft` (`interchange::OWN`) matches by these GUIDs and records no
  keys; the exporter `device_list` writes them (or the keys of `system`, which a profile can hold), the merger
  `device_list` reads the edited list back. The AutomationML modules get the GUID of their device instead of an
  `aml::guid` name, and an import finds a renamed card by it.

1.11 and 1.13 move onto this model in their own pull requests afterwards.

## Order and parallelism

PR 1 first; PR 2 needs it; PR 3 and PR 4 can run in parallel after PR 2; PR 5 needs only PR 1 and 4.16 and can start
after PR 1. 4.1 can record EPLAN object IDs as soon as PR 1 is merged.

## Risks

- **Two IDs for one object.** An object copied in the editor must not copy its foreign key (the copy is a new object
  for the other system): paste and macros drop keys, covered by a test in PR 1.
- **Deletion.** A key of a deleted object stays, so that a re-import says "deleted in OpenECraft" instead of
  creating it again; the check of PR 1 lists them and `remove_foreign_key` clears them.
- **Size.** An EPLAN project has hundreds of thousands of objects; the table is sorted maps by system, in the index
  of the project folder until 4.1 fills it, then saved per system and part of the speed benchmark.

## Open questions

1. Name of the new extension kind (`Merger`, `ImportInto`, or `Importer` with a mode). Answered by PR 2: `Merger`
   (`Registry::merger`, the request `merge`), the command `import_into`.
2. Whether schemes wait for 3.4 or live in the project first (proposed: in the project, moved by 3.4). Answered
   by PR 4a: in the project, `Integration::import_schemes`.
3. Whether `import_sources` gets a link to the object whose record it keeps (useful for 4.17), or stays keyed by
   the importer.
