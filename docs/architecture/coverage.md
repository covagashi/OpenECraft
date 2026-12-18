# Architecture coverage of the EPLAN reference

Does the target architecture carry every area of the [EPLAN reference](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/README.md), so that features
can be built later without changing the object model or the storage? This file lists, per area, what the architecture
must support, which architecture section says how, and where it does not yet. Every gap has an ID (AG-nn) and a
proposed resolution, listed under [Gaps](#gaps).

**How to read it.** "Covered" means the architecture text says how. The generic mechanisms (a table per kind, properties
by ID, one record kind of links, operations, incremental queries) can hold many more kinds than the text names, but a kind whose
structure or rules the text does not state is listed as a gap, not as covered. Row IDs (E-04-073) point to the
reference; EPLAN behaviour is stated only as those rows state it.

## Coverage by area

| Area | What the architecture must support | Covered by | Gap |
| --- | --- | --- | --- |
| [01 Projects](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/01-project.md) | Project kinds (project, basic project, template, macro project, subproject; E-01-040, E-01-071); settings at several levels with schemes (E-01-010, E-01-030); copy, rename, compress, reorganise, synchronise project and master data (E-01-064, E-01-110, E-01-120); backup and restore (E-01-130); working sections and subprojects (E-01-140, E-01-150); users and rights (E-01-160); project events (E-01-182) | [storage.md#storage](storage.md#storage) (project folder, hash comparison with libraries), [storage.md#backups-and-integrity](storage.md#backups-and-integrity), [standards.md#standards](standards.md#standards) (copy a project, project templates), [collaboration.md#collaboration](collaboration.md#collaboration) (rights per operation), [versions.md#schema-evolution-and-versions](versions.md#schema-evolution-and-versions) | AG-21, AG-24, AG-28 |
| [02 Pages and graphics](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/02-pages.md) | Page types that decide analysis (E-02-011); page tree, numbering, copy between projects (E-02-025, E-02-027); graphic elements, dimensions, groups (E-02-062, E-02-081); layers; path function texts (E-02-073); plot frames; grid and snap (E-02-047); operational sequence sheets (E-02-091) | [ids-and-names.md#ids](ids-and-names.md#ids) (copy with new IDs), [object-model.md#manual-order](object-model.md#manual-order) (page order), [drawing-output.md#layers-and-plot-styles](drawing-output.md#layers-and-plot-styles), [properties.md#block-properties-and-formats](properties.md#block-properties-and-formats) (`function_text`), [properties.md#property-arrangements](properties.md#property-arrangements), [speed.md](speed.md) (R-tree, snaps) | AG-19, AG-20 |
| [03 Structure identifiers](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/03-structure.md) | Identifier blocks, prefixes, separators, reserved characters (E-03-006, E-03-010); structure management and stored order (E-03-026, E-03-058); copy between different structures (E-03-014); structure boxes and tag adoption (E-03-019, E-03-046, E-03-048); reference identification EN 81346 / 61355 (E-03-015, E-03-017) | [standards.md#structure-identifiers](standards.md#structure-identifiers) (stored as parts, rules), [object-model.md#manual-order](object-model.md#manual-order) | AG-19 |
| [04 Functions and devices](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/04-devices.md) | Device, item, function, component (E-04-073); main and auxiliary functions; device boxes and nested tags (E-04-064, E-04-067); device list, modules, groups (E-04-094, E-04-096); part and device selection, function template matching (E-04-102, E-04-127); spare items and unplaced functions (E-04-125); change and device protection (E-04-054, E-04-058); tag syntax check (E-04-062) | [object-model.md#object-model](object-model.md#object-model) (devices, main function, merge, general definitions, names), [standards.md#structure-identifiers](standards.md#structure-identifiers) (reserved characters), [object-model.md#manual-order](object-model.md#manual-order) (function templates in order) | AG-01, AG-04, AG-18, AG-19 |
| [05 Symbols](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/05-symbols.md) | Symbol with connection points, variants A to H (E-05-017); symbol type; exchange of a placed symbol and change of standard (E-05-021, E-05-070); single-line representation (E-05-085); symbol editor | [ids-and-names.md#ids](ids-and-names.md#ids) (item numbers, variant level), [standards.md#standards](standards.md#standards) (switching, connection point matching), [properties.md#property-arrangements](properties.md#property-arrangements) | AG-01, AG-27 |
| [06 Connections](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/06-connections.md) | Connections generated from geometry (E-06-001); source and target rule (E-06-005); designations and inherited properties (E-06-016, E-06-031); unplaced connections and reuse (E-06-018, E-06-019); definition points (E-06-021); interruption points (E-06-050); potentials and signals (E-06-058); net-based connections (E-06-067); correction run (E-06-075) | [queries.md#computation-and-extensibility](queries.md#computation-and-extensibility) (nets as incremental queries), [domain-model.md#connections-and-definition-points](domain-model.md#connections-and-definition-points) (definition points), [standards.md#standards](standards.md#standards) (reconnect when points move), [storage.md#storage](storage.md#storage) (connectivity tables) | AG-02 (resolved), AG-27 |
| [07 Cross-references](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/07-cross-references.md) | Four kinds of cross reference (E-07-001); main and auxiliary links (E-07-007); pair cross references and further representation types (E-07-012, E-07-015); interruption point, PLC and manual references (E-07-016, E-07-024, E-07-027); display formats and contact image (E-07-031, E-07-038) | [queries.md#computation-and-extensibility](queries.md#computation-and-extensibility) (cross references as incremental queries), [standards.md#standards](standards.md#standards) (schemes for cross references) | AG-01 |
| [08 Terminals and plugs](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/08-terminals-plugs.md) | Strip definition as object (E-08-011); main and auxiliary terminals, independent areas (E-08-030, E-08-031); multi-level and potential terminals (E-08-039, E-08-043); jumpers incl. saddle jumpers (E-08-046, E-08-049); distributed terminals (E-08-057); accessories (E-08-067); part references per terminal (E-08-002); sort and numbering (E-08-082, E-08-085); plugs, male and female pins (E-08-093, E-08-097) | [object-model.md#manual-order](object-model.md#manual-order) (terminals in a strip, pins, cores), [storage.md#storage](storage.md#storage) (relations in one links table) | AG-01, AG-03, AG-04, AG-13, AG-27 |
| [09 Cables](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/09-cables.md) | Cable as device built from connections, cores, shields (E-09-001, E-09-014); predefined and unplaced cables (E-09-006); generation, numbering, automatic selection (E-09-025, E-09-031, E-09-036); source and target (E-09-038); routing network and routed connections (E-09-058, E-09-071); lengths (E-09-079); harness and cable unit definitions (E-09-084) | [object-model.md#manual-order](object-model.md#manual-order) (cores of a cable), [properties.md#block-properties-and-formats](properties.md#block-properties-and-formats) (`sum(...cross_section)`, navigation to the cable), [queries.md#computation-and-extensibility](queries.md#computation-and-extensibility) (routing as query, jobs) | AG-09, AG-11, AG-13 |
| [10 PLC and bus](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/10-plc-bus.md) | Rack, card, channel, point as functions with stable identity (E-10-010); multi-function I/O points (E-10-013); addressing, start addresses, symbolic addresses (E-10-029, E-10-036); assignment lists and file exchange (E-10-042, E-10-047); AutomationML (E-10-062, E-10-068); schematic generation from configuration (E-10-123); bus ports and networks (E-10-141) | [object-model.md#manual-order](object-model.md#manual-order) (channels of a PLC card), [properties.md#block-properties-and-formats](properties.md#block-properties-and-formats) (navigation to the PLC card, bus port), [ids-and-names.md#ids](ids-and-names.md#ids) | AG-12, AG-13, AG-14, AG-22 |
| [11 Properties](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/11-properties.md) | Properties by number per object class (E-11-001, mapped by name here); indexed properties (E-11-004); value bounds and validation (E-11-007); user-defined properties, import and export, write protection (E-11-013, E-11-019, E-11-025); block properties and formats (E-11-029); placement and arrangements (E-11-055, E-11-060); block and global editing (E-11-062, E-11-073); find and replace (E-11-082) | [properties.md#property-definitions](properties.md#property-definitions), [properties.md#block-properties-and-formats](properties.md#block-properties-and-formats), [properties.md#property-arrangements](properties.md#property-arrangements), [properties.md#property-catalog](properties.md#property-catalog), [operations.md#operations-and-history](operations.md#operations-and-history) (batches for global editing) | AG-18 |
| [12 Macros and project options](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/12-macros.md) | Window, symbol, page, pre-planning macros (E-12-002, E-12-005); variants per representation type (E-12-012, E-12-014); macro projects and boxes (E-12-027, E-12-032); placeholders and value sets bound to any property (E-12-059, E-12-063); update and exchange of macros (E-12-051); project options and option groups (E-12-070) | [standards.md#standards](standards.md#standards) (macros resolve by name through the standards), [operations.md#operations-and-history](operations.md#operations-and-history) (inserting a macro is one transaction), [storage.md#storage](storage.md#storage) (`macros/` folder with "value sets and representation types", named only) | AG-01, AG-05, AG-19 |
| [13 Parts and master data](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/13-parts.md) | Parts with function templates, accessories (required flag, placement), assemblies, modules, variants (E-13-037, E-13-057, E-13-026); drilling and connection point patterns (E-13-055, E-13-061); BOM and parts on connections (E-13-077, E-13-083); ECLASS, VDMA, Data Portal import (E-13-088, E-13-068, E-13-098); sync of project and master data (E-13-001, E-13-169); data sources (E-13-016) | [storage.md#storage](storage.md#storage) (one JSON per part, hash and date comparison, update from master), [ids-and-names.md#ids](ids-and-names.md#ids) (product-group numbering of parts), [object-model.md#manual-order](object-model.md#manual-order) (function templates), [properties.md#property-definitions](properties.md#property-definitions) (properties on part references) | AG-04, AG-22 |
| [14 Reports, forms and labeling](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/14-reports-forms.md) | Reports as queries with page or embedded output (E-14-001); filter, sort, page-break schemes (E-14-016); templates, source and report projects (E-14-025, E-14-030); update, freeze, delete (E-14-033); forms and form editor, plot frames, placeholders (E-14-040, E-14-055, E-14-059); labeling and manufacturing export (E-14-066); report API (E-14-075) | [queries.md#reports](queries.md#reports) (definitions are queries; columns are formats), [storage.md#storage](storage.md#storage) (`forms/`, `reports/`), [standards.md#standards](standards.md#standards) | AG-15, AG-22 |
| [15 Checks and messages](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/15-checks.md) | Check schemes and runs (E-15-009); message list, completed flag, recheck, selection scope (E-15-019, E-15-021, E-15-023); system messages (E-15-028); project verification of an incoming project (E-15-001, E-15-003, E-15-005) | [queries.md#computation-and-extensibility](queries.md#computation-and-extensibility) (checks as incremental queries), [standards.md#standards](standards.md#standards) (mixing check, "each can be accepted"), [storage.md#storage](storage.md#storage) (`schemes/checks/`) | AG-07, AG-16 |
| [16 Panel layout](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/16-panel-layout.md) | 2D placement as a representation of a function (E-16-005); outlines and logic (E-16-035); layout spaces independent of pages (E-16-043); 3D macros, assemblies, unite solids (E-16-047); mates, mounting points, areas (E-16-083, E-16-088); connection point patterns (E-16-099); model views (E-16-124); routing connections, wiring combs (E-16-139, E-16-163); copper and busbars (E-16-164); import of device data (E-16-175); drilling patterns (E-16-180); thermal and weight (E-16-187, E-16-192) | [object-model.md#object-model](object-model.md#object-model) (3D placements are functions, main function in 3D), [storage.md#storage](storage.md#storage) (`models/`, geometry tables), [speed.md](speed.md) (3D budgets, BVH, mates named), [queries.md#future-capabilities](queries.md#future-capabilities) (layout optimisation) | AG-01, AG-08, AG-09 |
| [17 Fluid power and process engineering](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/17-fluid-process.md) | Trades and trade defaults (E-17-010, E-17-011); fluid tags and numbering (E-17-015); connection point types and port types (E-17-023, E-17-024); pipe and tube classification (E-17-027); conduit, piping and hose line definitions (E-17-034, E-17-036); routing in 3D (E-17-040); hose line configurator and exchange (E-17-051, E-17-053) | [ids-and-names.md#ids](ids-and-names.md#ids) (trades 2 and 3 in the numbering tree), [queries.md#computation-and-extensibility](queries.md#computation-and-extensibility) | AG-09, AG-11, AG-13, AG-27 |
| [18 Pre-planning](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/18-preplanning.md) | Planning objects, segments, structure segments, PCT loops, containers (E-18-004, E-18-011, E-18-015); several placements of one segment (E-18-024); segment templates, nested templates (E-18-041, E-18-044); links (E-18-050); detail planning from planning objects and update after change (E-18-029, E-18-033); P&I diagrams (E-18-121); planning depth checks (E-18-118) | [storage.md#storage](storage.md#storage) (`macros/pre-planning/`), [properties.md#property-definitions](properties.md#property-definitions) (segment as an object kind, navigation to the segment) | AG-01, AG-05, AG-10 |
| [19 Revisions and comments](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/19-revisions.md) | Change tracking and property comparison as one mechanism (E-19-020); revision generation and index (E-19-026, E-19-028); markers and their look (E-19-033, E-19-048); comparison of two projects with alternative identification (E-19-042, E-19-044); revision data and overview (E-19-054, E-19-055); comments and PDF comments (E-19-001); working sections (E-19-030) | [drawing-output.md#revision-marking](drawing-output.md#revision-marking), [operations.md#operations-and-history](operations.md#operations-and-history) (snapshots, full history), [collaboration.md#mark-up-and-review](collaboration.md#mark-up-and-review) (comments) | AG-07, AG-21 |
| [20 Collaboration and cloud services](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/20-collaboration.md) | Several users in one project, locks, undo per user (E-20-001, E-20-004, E-20-007); accounts, SSO, roles (E-20-018, E-20-022, E-20-165); cloud storage and sharing (E-20-030, E-20-034); review in a viewer with redlining (E-20-044, E-20-052); rule-based project generation (eBuild, E-20-058); parts in the cloud (E-20-078) | [collaboration.md#collaboration](collaboration.md#collaboration), [ADR 0016](../adr/0016-object-locks.md) (object locks), [collaboration.md#collaboration-on-a-network-share](collaboration.md#collaboration-on-a-network-share), [collaboration.md#mark-up-and-review](collaboration.md#mark-up-and-review), [storage.md#storage](storage.md#storage) (parts server) | AG-06, AG-21, AG-23 |
| [21 Import, export and printing](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/21-import-export.md) | External editing round trip (E-21-001, E-21-011); DXF/DWG import with block attribute mapping (E-21-015, E-21-022); image, PDF, print (E-21-035, E-21-040, E-21-055); project XML, EDZ, other exchange formats (E-21-068, E-21-080); export actions (E-21-062) | [drawing-output.md#layers-and-plot-styles](drawing-output.md#layers-and-plot-styles) (screen, PDF, print, DXF use one `Draw` path), [standards.md#structure-identifiers](standards.md#structure-identifiers) (exporters declare accepted characters), [storage.md#storage](storage.md#storage) (interchange), [D-OQ7](../roadmap/decisions.md#d-oq7) (IDs in exports) | AG-17, AG-22 |
| [22 Translation](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/22-translation.md) | Dictionary with keywords, placeholders and numbers (E-22-001, E-22-003, E-22-005); do-not-translate list (E-22-011); source, translation and display languages, extent (E-22-014, E-22-022); translate on input (E-22-026); missing-word list (E-22-030); multilingual string (E-22-037) | [properties.md#property-definitions](properties.md#property-definitions) (multilingual values, translate flag, translatable displayed names), [storage.md#storage](storage.md#storage) (`dictionaries/`, JSON value per language), [properties.md#block-properties-and-formats](properties.md#block-properties-and-formats) (`lang()`) | AG-17 |
| [23 User interface](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/23-ui.md) | Ribbon, status bars, docking, workspaces (E-23-004, E-23-019); navigators, filters, trees, property overview schemes (E-23-041, E-23-052, E-23-063, E-23-070); drag and drop; keyboard; lightweight viewer (E-23-087); ribbon API (E-23-120) | [windows.md#windows](windows.md#windows) (windows, workspaces per monitor setup, drag and drop between projects), [automation.md#agents-and-automation](automation.md#agents-and-automation) (one command registry) | AG-25, AG-28 |
| [24 Automation, scripting and the API](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/24-automation.md) (also [24b](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/24b-actions.md), [24c](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/24c-action-parameters.md)) | Scheme of automated actions and scripts (E-24-001, E-24-013); command line, unattended runs (E-24-008, E-24-010); add-ins and extension points, XML processors, custom editors (E-24-025, E-24-158, E-24-092); project change notifications (E-24-038); one action per function (E-24-022); the action rows of 24b | [automation.md#agents-and-automation](automation.md#agents-and-automation) (command registry, headless, skills, dry run, batches), [operations.md#operations-and-history](operations.md#operations-and-history) (batches), [queries.md#computation-and-extensibility](queries.md#computation-and-extensibility) (plugins add queries) | AG-28 |
| [25 Numbering](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/25-numbering.md) | Connection numbering with format groups and counters (E-25-010, E-25-017); preview (E-25-028); online and offline device numbering (E-25-031, E-25-054); identifier sets (E-25-047); page and other renumbering (E-25-066) | [collaboration.md#collaboration](collaboration.md#collaboration) (names given by the host), [properties.md#block-properties-and-formats](properties.md#block-properties-and-formats) (formats build the strings), [standards.md#standards](standards.md#standards) (`schemes/numbering/`), [automation.md#agents-and-automation](automation.md#agents-and-automation) (dry run) | AG-13 |
| [26 Manufacturing data](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/26-manufacturing.md) | NC export, zero position, drilling templates, drill exceptions, tools (E-26-001, E-26-009, E-26-010, E-26-014, E-26-016); wire fabrication machines and limits (E-26-039, E-26-048); AutomationML to a processing centre (E-26-057); production data export (E-26-062) | [queries.md#computation-and-extensibility](queries.md#computation-and-extensibility) (jobs), [standards.md#structure-identifiers](standards.md#structure-identifiers) (per-target character mapping, reported) | AG-08, AG-11, AG-22 |
| [27 Harness proD and Cable proD](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/27-harness-cable-prod.md) (also [27b](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/27b-harness-cable-prod.md)) | Part library for harnesses (E-27-010); 3D harness workspace, auto routing, task list (E-27-040, E-27-050, E-27-052); nailboard and cable drawing (E-27-060); projects, variants, revisions, multi-user (E-27-030, E-27-034); exchange with the schematic (E-27-070); API object model (E-27-091); text import of library data (E-27-112) | [storage.md#storage](storage.md#storage), [operations.md#operations-and-history](operations.md#operations-and-history), [queries.md#computation-and-extensibility](queries.md#computation-and-extensibility) (only as generic mechanisms; no harness section) | AG-26 |
| [28 Engineering Configuration](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/28-engineering-configuration.md) (also [28b](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/28b-engineering-configuration.md)) | Classes, instances, inheritance (E-28-006); formula language (E-28-010); enabler for variants (E-28-059); job server and workers (E-28-017); data sources, transformation, IMX and Excel import (E-28-020, E-28-041, E-28-043); text and document generation (E-28-029, E-28-030); schematic and panel generation (E-28-034, E-28-038); scripting, Form-UI (E-28-040, E-28-375); PLC address and picture methods (E-28-362) | [properties.md#block-properties-and-formats](properties.md#block-properties-and-formats) (expression language, plugin functions), [queries.md#computation-and-extensibility](queries.md#computation-and-extensibility) (jobs, workers in enterprise mode), [operations.md#operations-and-history](operations.md#operations-and-history) (generation as typed operations) | AG-06, AG-14, AG-22 |

Areas with no gap: none. Every area has at least one gap or a question to settle, because the architecture describes
the platform (identity, operations, storage, queries) and states the domain rules for only a few kinds (devices, main
functions, standards, structure identifiers, properties, reports, revision marking).

## Gaps

Each gap names the need, the rows that show it, why the text does not carry it, and a resolution: an **architecture
change** (an addition to a named file) or an **ADR** (a decision for the user, with options). Marked **ADR** below are
AG-02, AG-05, AG-06, AG-08, AG-21 and AG-26; all others are additions.

### AG-01 Representation types and several placements of one function

- **Status.** Resolved in [domain-model.md#functions-placements-and-representations](domain-model.md#functions-placements-and-representations).

- **Need.** One function placed several times, each placement in a representation type (multi-line, single-line, pair
  cross reference, overview, graphics, 2D panel, 3D, P&I, fluid, topology, functional, pre-planning); each type
  enabled per project; macros and symbols that hold content per type; "once per type" rules; pair cross references and
  the "first reference per type" display.
- **Rows.** E-04-073, E-05-085, E-07-012, E-07-013, E-07-015, E-08-004, E-12-012, E-12-014, E-16-005, E-18-024; list in
  [structure.md section 4](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/structure.md#4-representation-types).
- **Why not carried.** [object-model.md](object-model.md#object-model) says any representation that places the function
  can hold the main function, and a format path reads `self.representation(multi_line)`, but no table, kind or rule
  defines a placement: its identity, its type, the page or space it sits on, and what a function may have more than
  once.
- **Resolution (change).** Add a section "Functions, placements and representations" to object-model.md: a function is
  a logical row; a **placement** is its own row (function ID, representation type ID, container ID such as page,
  layout space or planning page, geometry, symbol key); representation types are a library registry kind (built-in set
  plus company types, each with flags: analysed, may hold the main function, counts for cross references); a project
  setting activates types. State "one placement per type unless the type allows more" (distributed terminals, E-18-024
  allow more). Overview and pair types are placements without main-function right, as already stated.

### AG-02 Stable identity and stored data of derived connections, nets and potentials (ADR)

- **Status.** [D-AG02](../roadmap/decisions.md#d-ag02): Decided: connections are generated; user data is on definition points (see [domain-model.md#connections-and-definition-points](domain-model.md#connections-and-definition-points)).

- **Need.** Data that users enter on a connection (wire number, colour, cross-section, cable core assignment,
  manual designation) must survive redraws; unplaced connections (pre-planned, reused); definition points and net
  definition points; potentials and signals as concepts of their own; a correction run that fixes stale data.
- **Rows.** E-06-001, E-06-012, E-06-016, E-06-018, E-06-019, E-06-031, E-06-058, E-06-067, E-06-075, E-25-001,
  E-09-019.
- **Why not carried.** The architecture derives nets as incremental queries and its connectivity records hold
  "connection points by their IDs", but it does not say whether a connection is a stored row. A purely derived
  connection has no ID to hang user data on; an unplaced connection has no geometry to derive from.
- **Resolution (ADR).** Question: what is a connection?
  - **A. Derived only,** user data keyed by the pair of endpoint IDs (cheap, breaks when an endpoint is replaced).
  - **B. Persisted connection row,** created and kept by a reconcile query that matches derived nets to stored rows by
    endpoint IDs (stable ID, supports unplaced connections; needs the reconcile rule and operations that make
    connections).
  - **C. Persisted only when it carries user data,** derived otherwise.
  Decided (D-AG02): derived only, with user data on stored definition points (a variant of A keyed by definition
  points, not endpoint pairs); no `connections` table.

### AG-03 Compound devices: terminal strips, multi-level and distributed terminals, jumpers, plugs

- **Status.** Resolved in [domain-model.md#compound-devices](domain-model.md#compound-devices).

- **Need.** A strip as an object with its definition data and ordered terminals; independent areas of a strip; levels
  of a multi-level terminal with their own potential types; distributed terminals (pieces of one terminal on several
  pages); jumpers of several kinds as relations between terminals; plugs and pins; strip-level output switches and
  forms.
- **Rows.** E-08-001, E-08-011, E-08-015, E-08-030, E-08-031, E-08-039, E-08-043, E-08-046, E-08-049, E-08-057,
  E-08-063, E-08-093, E-08-097.
- **Why not carried.** Only the sort key for terminals and pins is stated ([Manual order](object-model.md#manual-order)).
  There is no rule for what a strip, a level, a piece or a jumper is in the model.
- **Resolution (change).** Add to object-model.md "Compound devices": strip and plug are devices whose children are
  functions ordered by sort key; a level is a property `level` plus a membership rule checked as a query (adjacent,
  same tag); a distributed terminal is several placements of one function (AG-01) with a piece index; a jumper is a
  record of the links data with a kind and the connection point IDs it joins; independent areas are a derived grouping.

### AG-04 Part references, function templates, accessories, assemblies and part variants

- **Status.** Resolved in [domain-model.md#part-references-and-function-templates](domain-model.md#part-references-and-function-templates).

- **Need.** Up to many part references per device or terminal with quantity; function templates that decide which
  functions a part brings and how device selection matches them; accessories (required flag, placement, accessory
  lists); assemblies, modules, housings; variants of a part; unplaced functions that exist only as template slots.
- **Rows.** E-04-102, E-04-125, E-04-127, E-08-002, E-13-026, E-13-037, E-13-057, E-13-061, E-13-117, E-13-174.
- **Why not carried.** Parts are library items and part references carry properties, but the architecture does not
  define the part reference as a row linking a device to a part, nor the matching rule between function templates and
  functions, nor the structure of a part's JSON beyond "technical, commercial and mounting data".
- **Resolution (change).** Add to object-model.md a "Part references" subsection (row: object ID, part key, quantity,
  role main/accessory) and a "Function templates" subsection (ordered by sort key; matching by function definition and
  designation on selection; unfilled templates are listed as spare items). Document the part file's sections (templates,
  accessories, assembly records, patterns) in storage.md.

### AG-05 Options, variants, macros with value sets and placeholders (ADR)

- **Status.** [D-AG05](../roadmap/decisions.md#d-ag05): Open. Macros, variants, placeholders and value sets: proposed in
  [ADR 0017](../adr/0017-macros-as-component-classes.md) (macros are the component classes of AG-06; symbols declare
  inputs and draw by conditions). Project options: recommendation A below.

- **Need.** A macro as parameterised content: placeholders bound to any property of any object (not only text), value
  sets, variants per representation type, macro boxes and macro projects, preset macro per part; project options and
  option groups that switch whole areas of one starting project on or off, with hidden areas left out of reports.
- **Rows.** E-12-005, E-12-012, E-12-027, E-12-032, E-12-054, E-12-059, E-12-063, E-12-070, E-12-074, E-28-059,
  E-20-133.
- **Why not carried.** Inserting a macro is "one transaction" and the macros folder lists "value sets and
  representation types", but placeholders, value sets and options have no definition, and no query rule says how
  inactive content is excluded everywhere (checks, reports, exports, drawing).
- **Resolution (ADR).** Question: how is inactive option content stored?
  - **A. Membership flag:** each object carries option membership (a property); every query filters by the active
    options (content stays in the object tables, visible to history and comparison).
  - **B. Parked store:** inactive content moves to a separate table and returns on activation (as the current code
    does), which loses object identity unless IDs are kept.
  - **C. Options as branches:** each option state is a branch (heavy).
  Recommendation: A. Separately add to storage.md a macro file schema: parameters (name, kind, target property path),
  value sets, variants, and an insertion mode, so placeholders can bind to properties.

### AG-06 Rule-based configuration: component classes, instances, generation (ADR)

- **Status.** [D-AG06](../roadmap/decisions.md#d-ag06): Decided: in scope, fully integrated.

- **Need.** A modular system of component classes with parameters, inheritance, extension points, formula-driven
  enablement, generating documents for several disciplines (schematic, panel, text, PLC) from one configuration; jobs
  run by workers; data sources and form-based input.
- **Rows.** E-28-001, E-28-003, E-28-006, E-28-017, E-28-052, E-28-059, E-20-058, E-20-065.
- **Why not carried.** Generation by typed operations is possible ([Operations](operations.md#operations-and-history)),
  but there is no model of components or classes, and no rule for regenerating without losing hand edits.
- **Resolution (ADR).** Question: is a configuration layer in scope?
  - **A. No:** macros, options and the formula language (AG-05, AG-14) are the whole mechanism.
  - **B. Thin:** A plus a *provenance* rule: objects made by a generation record the generator, its inputs and the
    operation batch, so a regeneration replaces exactly them.
  - **C. Full:** a component-class model outside the project, as a library kind with its own editor.
  Recommendation: B now, leaving C possible; add the provenance field to operations.md.

### AG-07 Revision data, project comparison and verification of an incoming project

- **Status.** Resolved in [operations.md#revisions](operations.md#revisions).

- **Need.** Revisions as objects (index, date, author, description, per-page marker data, overview); comparing two
  projects that share no history (a project from a customer against a reference) with a choice of matching keys;
  comparison schemes naming the properties compared; deleted-object tracking for pages.
- **Rows.** E-19-026, E-19-028, E-19-042, E-19-043, E-19-044, E-19-053, E-19-054, E-19-055, E-19-060, E-15-001, E-15-003,
  E-15-005.
- **Why not carried.** [Revision marking](drawing-output.md#revision-marking) compares a project with its own snapshot,
  which has the same IDs. Two unrelated projects have different IDs.
- **Resolution (change).** Add to queries.md a "Comparison" query: two states in, a list of (kind of change, object,
  property) out; for unrelated projects, a matching scheme (library item `schemes/comparison`) chooses the key per
  kind (device tag, page number, terminal designation). Add a revision table (row per revision, linked to its snapshot)
  to operations.md; revision overview and page revision data are reports (AG-15) on it.

### AG-08 3D layout space: assemblies, mates, mounting logic, drilling and NC data (ADR)

- **Status.** [D-AG08](../roadmap/decisions.md#d-ag08): Decided: handles and mounting-point pairs first, constraints stored from the start.

- **Need.** Layout spaces as objects independent of pages; cabinet, panel, rail, duct, busbar and component placements
  with transforms and an assembly hierarchy; mounting points, areas, mounting aids, mates; plane and item types;
  connection point patterns; drilling patterns and cut-outs; model views; copper bundles; thermal and weight totals;
  data for NC machines and templates.
- **Rows.** E-16-043, E-16-047, E-16-083, E-16-088, E-16-093, E-16-099, E-16-124, E-16-164, E-16-180, E-16-187,
  E-16-192, E-26-001, E-26-009, E-26-014.
- **Why not carried.** [3D placements are functions](object-model.md#object-model); models are files in `models/`; the
  speed budget names a bounding volume tree and mates. Nothing defines the 3D geometry rows, the hierarchy, or the
  constraint model, so storage would have to change when the first 3D feature is built.
- **Resolution (ADR + new file).** Add `layout-3d.md` to the architecture: tables for spaces, placements (transform,
  parent), mounting features (points, areas, planes), patterns (drilling, connection), registry of item and plane
  types. Question: are mates constraints solved by the engine, or placements with mounting-point snapping only?
  Recommendation: mounting-point snapping with stored mounting features first; constraints later as a query that
  proposes transforms, so the storage does not change.

### AG-09 Routing networks and routes as derived data

- **Status.** Resolved in [queries.md#routing](queries.md#routing).

- **Need.** A network of nodes (with elevation) and segments; routes of wires, cables, tubes and pipes through it;
  lengths, fill, joint paths; manual routing paths and overrides; routing in wiring systems and in 3D; route
  changes after a layout edit.
- **Rows.** E-09-058, E-09-062, E-09-071, E-09-079, E-16-139, E-16-146, E-16-155, E-16-163, E-17-040, E-17-041.
- **Why not carried.** Routing is named as an incremental query and a future job with partial results, but nothing says
  where the network lives, where results are stored (cache or rows), or how a manual override is kept.
- **Resolution (change).** Add to queries.md "Routing": the network is a kind (nodes and segments) in the project; a
  route is a derived result of the connection (AG-02) kept in the results cache; a manual route or pinned segment is a
  stored row (an operation) that the routing query respects; lengths feed block properties.

### AG-10 Pre-planning objects and refinement to detail

- **Status.** Resolved in [domain-model.md#pre-planning-objects](domain-model.md#pre-planning-objects).

- **Need.** Planning objects at levels of detail, structure segments, PCT loops and functions, containers, connection
  planning objects; segment templates (nested), definitions and user-defined segment kinds; placement on planning pages
  (AG-01); links; transfer to detail engineering by macro and update after later changes.
- **Rows.** E-18-004, E-18-011, E-18-015, E-18-017, E-18-029, E-18-033, E-18-041, E-18-044, E-18-050, E-18-102,
  E-18-118, E-18-144, E-18-146.
- **Why not carried.** "Segment" is only a navigation step and a property object kind. The relation between a planning
  object and the detail objects made from it, needed for "update after changes", is not modelled.
- **Resolution (change).** Add to object-model.md: planning objects are device-like kinds; segment definitions are
  library items (kind `segment-definitions`); a **refinement link** (planning object to generated objects, in the links
  table) records what a transfer created; "update" is a query that diffs the two and proposes operations (a dry run,
  as in [Agents and automation](automation.md#agents-and-automation)). Planning depth is a project setting checked by
  a check (AG-16).

### AG-11 Cables, shields, cores, conduits, pipe and hose lines, harness units

- **Status.** Resolved in [domain-model.md#bundles-of-connections](domain-model.md#bundles-of-connections).

- **Need.** A cable as a device made from connections; cores, shields (named, distributed, external); lines of other
  media (conduit, pipe and hose lines, phase busbars); predefined and unplaced cables; automatic generation,
  selection from a preselection list, spare cores; source and target taken from connections; fabrication data per
  wire.
- **Rows.** E-09-001, E-09-006, E-09-014, E-09-015, E-09-025, E-09-036, E-09-037, E-09-042, E-09-084, E-17-034,
  E-17-036, E-26-039, E-26-048.
- **Why not carried.** Cores are ordered by sort key, and a format reaches "the cable"; there is no definition of a
  cable's relation to the connections it bundles, nor of lines of other media.
- **Resolution (change).** Add to object-model.md "Bundles of connections": one kind `line` with a media kind (cable,
  conduit, pipe, hose, busbar), children `core` rows each linked to a connection (AG-02); shields as children with an
  extent; generation and selection as operations (AG-13). Fabrication data are properties and queries (AG-08, AG-22).

### AG-12 PLC and bus: racks, channels, addresses, networks

- **Status.** Resolved in [domain-model.md#plc-structure](domain-model.md#plc-structure).

- **Need.** Rack, card, channel, point as an ordered structure; multi-function points; address ranges per card, start
  addresses, consolidation across cards; symbolic addresses; assignment lists synchronised with an external list;
  bus systems, ports and physical networks; schematic generated from a configuration.
- **Rows.** E-10-004, E-10-010, E-10-013, E-10-029, E-10-036, E-10-042, E-10-044, E-10-112, E-10-115, E-10-123,
  E-10-141.
- **Why not carried.** Identity is by hidden ID ([IDs](ids-and-names.md#ids)) and channels have a sort key, but the
  structure, the address model and bus networks are not described.
- **Resolution (change).** Add to object-model.md "PLC structure": card, channel, point and port as device and function
  kinds; a network as a row linking ports; address as an allocated value (AG-13) with the format language building
  its text; assignment-list exchange under AG-22.

### AG-13 Numbering and allocation

- **Status.** Resolved in [operations.md#allocation](operations.md#allocation).

- **Need.** Counters and format groups; online numbering on insert and offline renumbering; numbering of devices,
  connections, terminals, cables, pages, PLC addresses; preview; reuse of freed numbers; identifier sets by standard;
  schemes; numbering the copies of pasted objects.
- **Rows.** E-25-010, E-25-017, E-25-028, E-25-031, E-25-039, E-25-047, E-25-054, E-25-066, E-08-085, E-09-031,
  E-10-086, E-10-087, E-17-015.
- **Why not carried.** The host gives automatic names for collaborative inserts and numbering formats are format
  expressions, but there is no allocator: state of counters, reuse of free values, scope of a number (per structure,
  page, project), and the preview.
- **Resolution (change).** Add to operations.md "Allocation": a numbering scheme (library `schemes/numbering`) defines
  a format, scope and counter; counter state is project data changed only by operations; allocation always runs on the
  host in a shared session; a numbering run is a batch with a dry-run preview and one undo step; freed values return to
  a pool the scheme may reuse.

### AG-14 Formula language additions

- **Status.** Resolved in [properties.md#formula-additions](properties.md#formula-additions).

- **Need.** PLC address functions (byte, word, even-byte steps), error raising, fixing a result as a literal, formulas
  over parameters of configuration objects, string and picture helpers used in generation.
- **Rows.** E-28-010, E-28-362, E-28-366, E-28-424, E-28-370.
- **Why not carried.** The language in [properties.md](properties.md#block-properties-and-formats) is richer than
  needed for properties (regular expressions, units, sets, lookup) and plugins can add functions, but PLC address
  functions and a literal-fix operation are not listed. Not confirmed here how the full EEC function set compares; the
  reference rows are ☐.
- **Resolution (change).** List an `address` function group and a "freeze to literal" command in properties.md; decide
  parameters of configuration objects with AG-06.

### AG-15 Report blocks, generated pages and forms

- **Status.** Resolved in [queries.md#report-blocks](queries.md#report-blocks).

- **Need.** Reports whose result lands on pages in the page structure (report block, generated pages, freeze, delete,
  update, "changed pages" filter, a page generated even when empty); drawn forms with placeholders, reporting
  direction and summation by area; combined output of several functions on one page; labels.
- **Rows.** E-14-001, E-14-010, E-14-022, E-14-033, E-14-035, E-14-048, E-14-059, E-14-066, E-14-085.
- **Why not carried.** [Reports](queries.md#reports) are queries with a definition, but the stored side is missing:
  generated pages are project objects, not cache.
- **Resolution (change).** Add to queries.md: a **report block** row (definition key, form, scope, state live or
  frozen) owning its generated pages; regenerating is an operation that rewrites those pages; a frozen block is not
  rewritten. Forms stay library items with placeholder elements bound to format expressions.

### AG-16 Checks: findings, acceptance state, schemes, scoped runs

- **Status.** Resolved in [queries.md#checks](queries.md#checks).

- **Need.** A check as a query returning findings with a stable key; acceptance and "completed" state kept in the
  project; named check schemes with categories; runs limited to a selection; system messages; checks of own
  extensions.
- **Rows.** E-15-009, E-15-012, E-15-016, E-15-019, E-15-021, E-15-023, E-15-028, E-04-063, E-18-118.
- **Why not carried.** Checks are incremental queries and a mixing check says "each can be accepted", but the finding
  key and where acceptance is stored are not stated.
- **Resolution (change).** Add to queries.md "Checks": finding = (check ID, object IDs, discriminator), derived and
  cached; acceptance and completion are rows (operations) keyed by the finding key; schemes are library items;
  scope is a query filter on object IDs.

### AG-17 Translation: dictionary, language set, missing words

- **Status.** Resolved in [properties.md#translation](properties.md#translation).

- **Need.** Project languages (source, translation, display); a dictionary of keywords with placeholders and numbers
  and a do-not-translate list; translation as a bulk change; missing-word list; translate on input; output languages
  of PDF and reports.
- **Rows.** E-22-001, E-22-003, E-22-005, E-22-011, E-22-014, E-22-018, E-22-022, E-22-026, E-22-030, E-21-050.
- **Why not carried.** Multilingual values and a `dictionaries/` kind exist, but not the query that finds untranslated
  values, the matching rules, nor the project language set.
- **Resolution (change).** Add to properties.md "Translation": project language set as project properties; missing
  words as a query over values with the translate flag; applying a dictionary is a batch; dictionary matching rules
  are fields of the dictionary item.

### AG-18 Property definitions: validation, bounds, protection

- **Status.** Resolved in [properties.md#validation-and-protection](properties.md#validation-and-protection).

- **Need.** Value bounds and patterns per property; tag syntax per component; write protection of properties and
  change or device protection of objects; checked on input and by a check.
- **Rows.** E-11-007, E-11-019, E-04-054, E-04-056, E-04-058, E-04-062, E-04-063, E-18-053.
- **Why not carried.** The [definition table](properties.md#property-definitions) had no bounds, pattern or protection
  field (they are checked since roadmap 2.36); the only locks were hard locks for bulk operations and released revisions (object locks came later, with
  [ADR 0016](../adr/0016-object-locks.md); protection stays a separate, stored flag).
- **Resolution (change).** Add fields "Bounds", "Pattern" and "Protection" to Property definitions, and an object
  protection flag checked when an operation is applied (rejected like a conflict), with an operation to change it
  and rights to override.

### AG-19 Regions that assign structure and names by geometry

- **Status.** Resolved in [domain-model.md#regions](domain-model.md#regions).

- **Need.** Structure boxes, device boxes, macro boxes and mounting panels that give contained objects a structure
  identifier or a tag prefix (adoption of names, nested tags); box scale; objects moved in or out change inherited
  values.
- **Rows.** E-03-019, E-03-021, E-03-046, E-03-047, E-03-048, E-04-028, E-04-064, E-04-067, E-12-032, E-02-097.
- **Why not carried.** Structure identifiers are stored as parts on objects and values can be inherited, but
  inheritance from a containing region is not a rule.
- **Resolution (change).** Add to object-model.md and queries.md: a region is an object with a polygon; "contained
  in" is an R-tree query; an inheritance source "containing region" is added to the resolution order (device, part,
  symbol, page, default; [storage.md](storage.md#speed-of-the-storage-layer)). Tag adoption is a derived value
  with a stored override.

### AG-20 Page kinds and page-level analysis

- **Status.** Resolved in [domain-model.md#page-kinds](domain-model.md#page-kinds).

- **Need.** A registry of page types with flags (analysed, autoconnect, report, graphic, planning, topology);
  interactive and automatic pages; page document kinds and the page tree layout; operational sequence sheets.
- **Rows.** E-02-011, E-02-015, E-02-091, E-02-093, E-02-095, E-03-017.
- **Why not carried.** Pages appear as objects with sort keys; the architecture does not say that page kind is a
  registry entry or that analysis follows its flags. (The branch now carries a page document kind and a configurable
  page tree; whether it matches this registry is not checked here.)
- **Resolution (change).** Add to object-model.md a library kind `page-types` with the flags above, extendable by a
  standard or plugin; queries consult the flags; pages without analysis never enter the net queries.
- **Built.** Roadmap 2.38: library kind `page_type` (`crates/openecraft-model/src/model/page_types.rs`), `Page::type_key`,
  the commands `list_page_types`, `define_page_type`, `set_page_type`; the netlist, the checks, the reports and the calculations take the pages of an `analysed` type
  (`Project::analysed`; the page types are part of the query area `Pages`), the device index what `Project::device_scope` says.

### AG-21 Working sections, subprojects and scoped rights (ADR)

- **Status.** [D-AG21](../roadmap/decisions.md#d-ag21): Decided: a working section is a saved filter (see [collaboration.md#working-sections-and-subprojects](collaboration.md#working-sections-and-subprojects)).

- **Need.** A project divided by a filter into sections; a subproject exported for one person and merged back (extend
  only, status); rights per section, page or object kind; project administrator.
- **Rows.** E-01-140, E-01-142, E-01-144, E-01-150, E-01-153, E-01-155, E-01-160, E-19-030, E-20-165.
- **Why not carried.** Rights are "per operation"; branches are forked operation streams. A subset of the project with
  its own rights is neither.
- **Resolution (ADR).** Question: how is a section defined and enforced?
  - **A. Saved query** (a filter on object IDs) used as both export scope and right scope; a subproject is a branch
    limited to the section.
  - **B. Section as a stored object** that objects belong to (explicit membership).
  Recommendation: A, with rights as grants on (operation kind, section query).

### AG-22 Exchange: foreign IDs, import mapping, external editing, export profiles

- **Status.** Resolved in [storage.md#interchange](storage.md#interchange).

- **Need.** Import from foreign formats (EPLAN XML, DXF/DWG attributes, AutomationML, PLC files, ECLASS, Excel and CSV,
  IMX) matched to existing objects; export, edit outside, import again (external editing); field assignment schemes
  and import rules; export profiles per target; manufacturing and labeling files.
- **Rows.** E-21-001, E-21-011, E-21-022, E-21-068, E-21-080, E-10-047, E-10-062, E-10-068, E-13-068, E-13-088,
  E-16-176, E-16-177, E-18-111, E-26-057, E-26-062, E-28-041, E-28-043, E-28-457.
- **Why not carried.** Which exports keep IDs is decided ([D-OQ7](../roadmap/decisions.md#d-oq7): stable IDs derived
  from project and object IDs), and exporters declare accepted characters, but foreign IDs, the matching of imports to existing objects, and mapping schemes are not described.
- **Resolution (change).** Add to storage.md "Interchange": a foreign-key table (object ID, system, foreign ID);
  an import reads a file, matches by foreign key then by scheme key, and produces operations as a dry-run diff the user
  accepts; field assignment and import rules are library schemes (`schemes/import`); an export profile is a scheme per
  target. It builds on [D-OQ7](../roadmap/decisions.md#d-oq7).

### AG-23 Undo in shared sessions

- **Status.** Resolved in [operations.md#undo-in-shared-sessions](operations.md#undo-in-shared-sessions).

- **Need.** Each person undoes their own work while others edit; what happens when an inverse operation hits an object
  changed since.
- **Rows.** E-20-007, E-20-004.
- **Why not carried.** Operations are "invertible" and an agent and a person "can undo their own work", but the rule
  when the inverse conflicts is not stated.
- **Resolution (change).** Add to operations.md: undo applies the inverse as a new operation by the same client; if a
  later edit touched the same property, the undo is refused and the author told, as for a rejected edit.

### AG-24 Settings levels and project maintenance

- **Status.** Resolved in [storage.md#settings-and-maintenance](storage.md#settings-and-maintenance).

- **Need.** Settings at program, user, company and project level with schemes; settings export and import; compress a
  project (drop unused data), reorganise, synchronise project data with master data, referenced files in backups.
- **Rows.** E-01-010, E-01-016, E-01-110, E-01-111, E-01-112, E-01-120, E-01-121, E-01-132, E-01-192.
- **Why not carried.** The override levels of properties and `schemes/settings` exist, and backup and library updates
  are described. Where project settings are stored, and the maintenance commands, are not.
- **Resolution (change).** State in storage.md that project settings are properties of the project (`.oecproj`) with the
  existing override levels; list maintenance as commands (compress, remove unused library items, rebuild caches, synchronise)
  that are operations or jobs.

### AG-25 Navigators, filters and trees as stored query definitions

- **Status.** Resolved in [queries.md#views](queries.md#views).

- **Need.** Navigator tree and list views configured by scheme; filters as schemes of criteria in the format language;
  property overview configurations; several quick inputs; project-specific navigator schemes.
- **Rows.** E-23-041, E-23-052, E-23-063, E-23-070, E-23-130, E-04-083, E-08-072.
- **Why not carried.** Reports are definitions; navigators are not described as such, although filters and schemes
  are library kinds.
- **Resolution (change).** Add to queries.md: a view definition (kind, filter expression, grouping, sort, columns) is
  the same item as a report definition without a form; navigators and filters use it.

### AG-26 Scope of harness and cable design (ADR)

- **Status.** [D-AG26](../roadmap/decisions.md#d-ag26): Decided: in scope, fully integrated.

- **Need.** The Harness proD and Cable proD capabilities: connector, wire and clip libraries, 3D harness design, auto
  routing, nailboard drawings, harness variants and revisions, MCAD import; 78 of these rows are ✗.
- **Rows.** E-27-001, E-27-010, E-27-040, E-27-050, E-27-060, E-27-070, E-27-091.
- **Why not carried.** No section exists; [harness-interface.md](../harness-interface.md) shows only exports.
- **Resolution (ADR).** Question: is harness design part of OpenECraft's model?
  - **A. Out of scope:** exchange only (KBL, JSON), so the architecture needs nothing.
  - **B. Another application on the same engine,** using the layout (AG-08), routing (AG-09) and line (AG-11) kinds.
  - **C. Part of the editor.**
  Recommendation: A or B; decide before AG-08 and AG-11 are fixed.

### AG-27 Connection point logic

- **Status.** Resolved in [domain-model.md#connection-points](domain-model.md#connection-points).

- **Need.** Per connection point: connection point type, signal type, potential type, direction, termination, number
  of targets, saddle jumpers, potential transfer, fluid port type; presets from the function definition; designations
  and descriptions.
- **Rows.** E-08-008, E-08-007, E-17-023, E-17-024, E-17-025, E-05-046, E-06-062, E-06-021.
- **Why not carried.** The definition "carries connection point designations", and the "points" level fixes the count,
  but the attributes above are not listed. (E-17-023 is ≠: type follows from the symbol.)
- **Resolution (change).** Add to ids-and-names.md or object-model.md a table of connection point attributes as
  property definitions of the kind `connection-point`, with defaults on the function definition and an override on the
  placed point, using the existing override levels in [properties.md](properties.md#property-definitions).

### AG-28 API surface: events, extension points, stored scripts

- **Status.** Resolved in [automation.md#extension-points](automation.md#extension-points).

- **Need.** Notifications of project changes; extension points for importers and exporters, custom property editors,
  ribbon and navigator additions; scripts and automation schemes stored with the project or the library; an action
  per function with enabled state.
- **Rows.** E-01-182, E-24-001, E-24-004, E-24-013, E-24-038, E-24-052, E-24-092, E-24-156, E-24-158, E-24-176,
  E-23-120.
- **Why not carried.** [Agents and automation](automation.md#agents-and-automation) gives one command registry and
  headless use; events, the list of extension points, and stored command sequences are not named.
- **Resolution (change).** Add to automation.md: operation events (subscribe by kind, object, client) delivered like
  results; a library kind `scripts` (a command sequence run as one batch); a list of extension points (importer,
  exporter, check, report, function, property editor, view) with their protocol and version rules from
  [versions.md](versions.md#schema-evolution-and-versions).
