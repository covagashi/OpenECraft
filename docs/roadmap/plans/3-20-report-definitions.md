# Plan 3.20: Report definitions

Roadmap item [3.20](../phase-3-project-file.md#3-20): report definitions with data, filter, grouping, sums and
columns as formats; a report designer; the built-in reports shipped as definitions. Design:
[queries.md](../../architecture/queries.md#reports) ("Reports", "Views"), [storage.md](../../architecture/storage.md)
(library kind `report_definition`).

## Done-when

Every built-in report runs from a definition, with output equal to today's. A user-defined report is made in the
designer.

## What exists today

- **56 built-in reports** (`ReportKind::ALL`, `openecraft-model`), each a Rust function behind
  `openecraft_analysis::reports::table(prj, an, kind)`. Each returns a `Table` (headers, rows, a group column) and
  is published as a `Report` of the plugin `project_reports` (`openecraft_core::ext::Report`: `name`, `title`,
  `run`, optional `reads` with its `areas`).
- **Report schemes** (`forms::ReportScheme`: name, report, `ReportForm` with columns shown, filters `RowFilter`,
  sort `SortKey`) and **report blocks** (`report_blocks::ReportBlock`: report, scheme, pages per group) shape and
  place a report's table. Their filters and sorts work on the finished table, by column name.
- **Formats** (2.7, merged): `block_format::evaluate_text(prj, &Object, text)` evaluates a format for one object,
  with property paths, functions, sets, filters and the aggregates `count`, `sum`, `avg`, `min`, `max` (2.7 PR 5).
  Objects a format can start from: `Object::{Project, Page, Device, Function, Cable, Part}`.
- **Library kinds as files** (3.4, merged): every library kind is one file per item under `library/`. There is no
  kind `reports/` yet.

## Design decisions

1. **A report definition is a library item** of the kind `reports/` (`ReportDef`). It holds:
   - a key and a title;
   - a **root kind**: page, device, function, terminal (functions that are terminals), PLC point, cable or part;
   - a **filter**: a format that must give true;
   - **group levels**: formats that give the group keys;
   - **sorts**: formats with a direction;
   - **columns**: a header, a format and an optional aggregate for the group or total row;
   - optionally, a **code step** (below).

   Names in the formats are bound to property IDs like every stored format (2.7 PR 2), so renaming a property does
   not break a definition.
2. **One evaluator.** `openecraft_analysis::report_def::run(prj, an, &ReportDef) -> Table` does the following in
   order:
   1. lists the objects of the root kind;
   2. keeps those the filter accepts;
   3. evaluates the columns per object;
   4. sorts;
   5. groups, with the aggregates on group rows.

   The result is the same `Table` the reports give today, so schemes, report blocks, export, the Reports pane and
   the website take it unchanged.
3. **Definitions are reports.** `project_reports` publishes every definition as a `Report`: the shipped ones and the
   project's own (the latter through a new project-dependent extension point, PR 1b). A front end lists only what
   `Plugins` offers and never special-cases a definition. A project's definition may not take the name of a shipped
   report; the copy in the designer gets a new name.
4. **Code where it is needed.** A report the format language cannot express keeps its Rust function. Examples are
   diagrams, the structure overview, the totals of ducts and rails, and the results of calculations (short circuit,
   selectivity, temperature rise, lighting). Its definition names that function as its code step (`code:
   "<report name>"`) and may add a filter, sorts and columns on top. This way "every built-in report runs from a
   definition" holds for all 56. The code step is an extension point of `Registry`, so a plugin can add one: a
   plugin step that turns a table into a table, carried in the external protocol as a `report` request with the
   rows. This follows the rule that built-in and third-party plugins have the same powers.
5. **Equal output is tested, not assumed.** Each converted report gets a test that runs the definition and the old
   function on the demo and on every example project (`sample::EXAMPLES`) and compares the tables cell by cell. The
   old function is deleted only in the PR whose test proves the definition equal.
6. **Incremental.** The evaluator declares what it reads from the root kind and the formats (the reads of 2.7 PR 7),
   so a definition leaves `reads_everything.txt` the day it replaces a function.
7. **The designer** is a pane of `openecraft-panes`, opened by a command of `openecraft-shell`. It shows:
   - the root kind, the filter, the group levels and the sorts;
   - the columns as a table (header, format, aggregate), each format edited in the format dialog of 2.7 PR 8;
   - a live preview of the first 50 rows.

   It writes the same item a command writes. Every edit is a typed operation, so undo works as for any edit.

## Pull requests

### PR 1a: The evaluator and the equality harness (M)

- `ReportDef` in `openecraft-model` (a type only, not stored yet) and `openecraft_analysis::report_def::run`.
  - The evaluator compiles each format once (`block_format::program` caches by text) and evaluates it per object.
  - Group and total rows are the evaluator's own aggregation: the aggregates of the format language work inside one
    object's evaluation, over sets reachable from it, not across the rows of a report.
  - Terminals and PLC points are functions with a filter, because `Object` has no kinds of their own.
- The command `run_report_definition` of the built-in plugin `reports`, which runs a definition given inline (a dry
  run; nothing is stored).
- The equality harness of decision 5. It runs a definition and a report function on the demo and on every example
  project and compares them cell by cell.
- Done when: one plain built-in report whose root kind is an `Object` kind runs from a definition, equal to its
  function on all of them. PRs 4 to 8 reuse the harness.

### PR 1b: Stored definitions and the extension point (M)

- **Storage.** The library kind `report_definition`: one file per item (3.4) and a key in `Project::library_keys`.
  This raises the folder layout (13) and the archive version (8) the way the labeling schemes did (#686). That is lane C's area,
  so the bump is agreed on lane C's claim issue first.
- **Extension point.** `Plugins::reports()` and `report(name)` know no project; the `Registry` is built once from
  the plugins. A project's own definitions therefore need a project-dependent report source in `Registry`, consumed
  by every front end, by `external.rs` and in `docs/plugins.md`, before decision 3 can hold.
- Commands `define_report`, `list_report_definitions` and `delete_report`.
- **Names.** A name of a shipped report is refused for now (decision 3 is narrowed). Allowing it later is backwards
  compatible; refusing it later would break saved projects.
- Done when: a user-defined parts list (root part, group by part number, a count column) is stored in the project,
  listed by the Reports pane and placed by a report block, covered by a test.

### PR 2: The designer (M)

- The pane and its command in the ribbon (Reports group), as described in decision 7.
- Done when: a report made in the designer is the same item `define_report` writes, covered by a test of
  `openecraft-panes` on its state (no egui drawing in the assertion).

### PR 3: The code step (S)

- `Registry::report_step` and the code step of decision 4, in every front end and in the external protocol
  (`docs/plugins.md`).
- Done when: a plugin step changes the table of a definition, covered by a test through `Plugins`.

### What PR 4 found: the evaluator first

A read of the ten reports of PR 4 against the evaluator of PR 1a (13 Dec 2026) found that **none** of them can be a
plain definition yet; as the plan stands, all ten would move to PR 8. The reasons repeat across the reports, so they
are extensions of the evaluator, each a PR of its own before PRs 4 to 7 (each S or M):

| Ext. | What | Needed by (PR 4) |
| --- | --- | --- |
| E1 | **Row targets** for the roots device (its main function, else its first symbol) and cable; `objects()` gives none today | device list, cable overview |
| E2 | **Analysis-backed roots**: `run(prj, an, def)` and roots for nets (potentials), PLC points (per channel, merged by link group), hoses / fluid lines and, with 2.20, connections. Their properties live above `openecraft-model` (netlist, index), so the evaluator needs a hook to read them | potential list, PLC assignment, hose list, tubing list, marking, PCT loops |
| E3 | **One row per element of a set** (a device's part references: the device list has a row per part) | device list, bill of materials |
| E4 | **Table flags per column**: device tag columns and device link columns (`Table::tag_columns`, `device_link_columns`), which report pages use | device list, cable overview, others |
| E5 | **Reads of a definition as `Area`s** (from its root and the reads of its formats, 2.7 PR 7), so a shipped definition declares its reads. Without it a converted report that declares its reads today (device list, potential list) would read everything again, and `reads_everything.txt` may only shrink | every report |
| E6 | **Derived properties** the reports compute today: a device's location as a plain reference, its number of auxiliary functions, the function text with its path fallback, the used cores and the oriented ends of a cable, a cable length as a plain number (`value_of`) | device list, cable overview |

Reports whose rows are a diff (revision overview) or a sum over several sources (bill of materials: device parts,
harnesses, cable lengths, field material, panel layout material) stay code steps (PR 8).

Done in the meantime: headers of shipped definitions are borrowed from the catalog and translated where shown, and the
equality harness compares headers as shown and the cells in English and in German.

### PR 4 to PR 8: The built-in reports as definitions (M each)

Ten or so reports per PR, in this order. Plain lists come first, then those with groups and sums, then those that
keep a code step:

| PR | Reports |
| --- | --- |
| 4 | device list, bill of materials, potential list, PLC assignment, revision overview, marking, cable overview, hose list, tubing list, PCT loops |
| 5 | connection list, device connections, pin connections, cable connections, terminal connections, panel wiring, routing list, bundle list, field routing, bonding |
| 6 | table of contents, terminal strip overview, terminal lineup, cable totals, harness data, panel legend, copper bars, fluid device groups, hose configuration, installation circuits |
| 7 | safety functions, verification, inspection, inspection summary, inspection sources, power supply budget, load calculation, board overview, assembly ratings, PV strings, rack elevation |
| 8 (code step) | structure overview, terminal diagram, plug diagram, cable diagram, cable sizing, duct fill, ducts and rails totals, drilling pattern, climate, temperature rise, short circuit, selectivity, lighting, fluid netlist, electro-fluid |

Each PR moves its reports, proves them equal by decision 5, deletes their old functions and their lines of
`reads_everything.txt`, and adds no new text unless a definition's title changes. A report that turns out not to fit
the formats moves to PR 8, and the PR says why.

## Order and parallelism

- PR 1a first, then PR 1b. PR 2 and PR 3 can run in parallel after PR 1b.
- PRs 4 to 7 need only PR 1a (they ship definitions and compare them; they are stored once PR 1b is in) and can run
  in parallel; each touches only its own reports.
- PR 8 needs PR 3.
- E1 to E6 come before the PRs 4 to 7 that need them (table above); E1, E3 and E4 are small and independent, E2
  and E5 are the large ones.

## Risks

- **Formats too slow for large reports.** The bill of materials evaluates formats for every part of 2,000 pages.
  The compiled formats of 2.7 PR 3 and the benchmark `cargo bench -p openecraft-analysis --bench reads` decide
  this. A definition slower than twice its function stays a code step until the evaluator is fast enough.
- **Cell differences hidden in today's code:** rounding, unit display, sort order of equal keys. The equality test
  shows them. The fix goes into the evaluator only when it is a general rule; otherwise into the definition.
- **Root kinds without an `Object`:** terminals, PLC points, connections, wires and hoses. Terminals and PLC points
  are functions with a filter. Connections, hoses and PLC points are rows of the analysis (`DerivedKind`); wires
  have no root yet.

## Open questions for the maintainer

1. Should the shipped definitions be files in the repository (`library/reports/*.json`, read at build time) or
   generated from Rust tables like the shipped function definitions? This plan takes files: users can read them and
   copy them.
2. Shipped names are reserved for now (decision 3). Should a project's definition be able to replace a shipped
   report later?
