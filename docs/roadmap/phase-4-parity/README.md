# Phase 4: EPLAN parity on the new model

Features grouped by area of the [EPLAN reference](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/README.md), built on the foundations of phases 2 and 3. Cross-area items are listed here; each area has a file of its own.

## Areas

One file per area of the reference; the files are listed in the table below once written.

| Area | Items |
| --- | --- |
| [F01 Projects](01-project.md) | 16 |
| [F02 Pages and graphics](02-pages.md) | 17 |
| [F03 Structure identifiers](03-structure.md) | 6 |
| [F04 Functions and devices](04-devices.md) | 16 |
| [F05 Symbols](05-symbols.md) | 13 |
| [F06 Connections](06-connections.md) | 15 |
| [F07 Cross-references](07-cross-references.md) | 7 |
| [F08 Terminals and plugs](08-terminals-plugs.md) | 18 |
| [F09 Cables, shields, harnesses and topology](09-cables.md) | 15 |
| [F10 PLC and bus systems](10-plc-bus.md) | 11 |
| [F11 Properties](11-properties.md) | 6 |
| [F12 Macros and project options](12-macros.md) | 7 |
| [F13 Parts and master data](13-parts.md) | 15 |
| [F14 Reports, forms and labeling](14-reports-forms.md) | 12 |
| [F15 Checks and messages](15-checks.md) | 8 |
| [F16 Panel layout](16-panel-layout.md) | 19 |
| [F17 Fluid power and process engineering](17-fluid-process.md) | 17 |
| [F18 Pre-planning](18-preplanning.md) | 20 |
| [F19 Revisions and comments](19-revisions.md) | 8 |
| [F20 Collaboration and cloud services](20-collaboration.md) | 17 |
| [F21 Import, export and printing](21-import-export.md) | 12 |
| [F22 Translation](22-translation.md) | 6 |
| [F23 User interface](23-ui.md) | 15 |
| [F24 Automation, scripting and the API](24-automation.md) | 7 |
| [F24B Eplan Actions](24b-actions.md) | 11 |
| [F25 Numbering](25-numbering.md) | 11 |
| [F26 Manufacturing data](26-manufacturing.md) | 13 |
| [F27 Harness proD and Cable proD](27-harness-cable-prod.md) | 16 |
| [F27B Harness proD and Cable proD: drawings, reports, settings and the cable assembly workspace](27b-harness-cable-prod.md) | 10 |
| [F28 Engineering configuration](28-engineering-configuration.md) | 15 |
| [F28B Engineering configuration, part 2](28b-engineering-configuration.md) | 9 |


Back to the [roadmap](../README.md). Item numbers are stable: rows of the reference link to them.

| # | Item | Needs | Size | Done when |
| --- | --- | --- | --- | --- |
| <a id="4-1"></a>4.1 | EPLAN project import from EPLAN's XML exports, with a mapping of EPLAN symbols (needs 0.11) | 0.11, 2.19, 2.20, 3.4, 2.2, 2.21, 2.29, 2.30, 3.22 | L | The EPLAN sample projects of 0.11 import with their symbols mapped and pass the checks without errors. |
| <a id="4-2"></a>4.2 | Macros with several representation types in one macro: multi-line, single-line, panel layout, pre-planning | 2.19, 3.4 | M | One macro holds all four representation types and placing it on each kind of page draws the matching one. |
| <a id="4-3"></a>4.3 | Macro projects and automatic macro generation | 4.2 | M | A macro project generates its macros automatically and the generated files equal a reference set in a test. |
| <a id="4-4"></a>4.4 | Part variants, part data per language, price lists in several currencies | 2.22 | M | A part shows its text in the project language and its price in a chosen currency, and variants select by rule. |
| <a id="4-5"></a>4.5 | Manufacturer schematic macros and 3D macros with mounting points and placement areas on parts | 2.22, 2.26 | M | A part brings its schematic and 3D macros and snaps by its mounting points in a test. |
| <a id="4-6"></a>4.6 | Document type aspect (IEC 61355) and user-defined structure aspects; customisable prefixes and sub-identifier separators checked against the parsing rules; reserved characters only in tags; white space rules and visible marks for line breaks and tabs | 2.2 | M | A custom prefix or separator that breaks the parsing rules is refused, and reserved characters occur only in tags, tested. |
| <a id="4-7"></a>4.7 | Plot frames as free drawings with path areas | 3.4 | M | A plot frame drawn freely with a path area fills from the page properties on screen and in exports. |
| <a id="4-8"></a>4.8 | Editable 2D panel layout pages drawn from parts | 2.22, 2.26 | M | A panel layout page draws parts to scale and an edit moves the 3D placement as well, covered by a test. |
| <a id="4-9"></a>4.9 | Several mounting planes in one enclosure, with routing between them (#297) | 2.26, 2.27 | L | An enclosure with two mounting planes routes a cable between them and the fill is derived, covered by a test. |
| <a id="4-10"></a>4.10 | Drawn forms with several row kinds (group headers, sub-rows) and symbols | 3.20 | M | A drawn form with group headers, sub-rows and symbols renders a report equal to a reference output. |
| <a id="4-11"></a>4.11 | Rights per function and per project, checked per operation | 2.3 | M | An operation without the right is refused in editor, CLI and MCP alike, covered by a test per right. |
| <a id="4-12"></a>4.12 | Audit views of the history: who changed what, per object, page and revision (needs 3.15) | 3.15 | S | The audit view lists author, time and change per object, page and revision, and matches the history in a test. |
| <a id="4-13"></a>4.13 | Translation while typing and machine translation of project texts | 2.35 | M | Typing a text offers dictionary translations, and machine translation fills the missing words as one undoable operation. |
| <a id="4-14"></a>4.14 | Scripting for end users inside the editor | 2.44 | M | A user script runs from a pane in the editor, uses the same commands as the CLI and can be undone as one step. |
| <a id="4-15"></a>4.15 | 3D harness routing on the machine's MCAD geometry | 2.42 | L | A harness routes through imported machine geometry and its lengths match a reference model within tolerance. |
| <a id="4-16"></a>4.16 | Exporters declare the characters their targets accept, map the rest and list every changed tag | 2.2 | S | An export to a target with a limited character set maps the rest and lists every changed tag, covered by a test. |
| <a id="4-17"></a>4.17 | EPLAN round trip: a project imported from EPLAN's project export, changed in OpenECraft and exported back opens in EPLAN with the change and nothing else different. The import keeps the records and attributes it does not model and the EPLAN object ID of every object; the export writes the untouched records back unchanged and only the changes from the operation journal; new objects use the symbols and function definitions of the export's own libraries and get IDs that cannot clash; what EPLAN cannot hold is mapped or listed in an export report, never dropped silently; reports and overview pages are left for EPLAN to update | 4.1, 2.1, 3.26, 4.16 | L | An EPLAN sample project of 0.11 exported without edits gives the same records; an edited one opens in EPLAN with the edit and nothing else changed, checked in an EPLAN installation; whatever was not written is listed in the export report; tests cover both. |

**After phase 5.** These items need an item of phase 5 or 6 and are built after it, outside the done-when of this
phase: [F01.10](01-project.md#f01-10), [F04.15](04-devices.md#f04-15), [F19.5](19-revisions.md#f19-5),
[F20.1](20-collaboration.md#f20-1) to [F20.4](20-collaboration.md#f20-4), [F20.6](20-collaboration.md#f20-6) to
[F20.9](20-collaboration.md#f20-9), [F24.7](24-automation.md#f24-7), [F25.8](25-numbering.md#f25-8),
[F26.8](26-manufacturing.md#f26-8), [F26.11](26-manufacturing.md#f26-11), [F26.12](26-manufacturing.md#f26-12) and
[F28.11](28-engineering-configuration.md#f28-11).

**Done when** the EPLAN sample projects of 0.11 import and pass the checks, and no row of the [EPLAN reference](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/README.md) is ☐ without a built item or a ✗ with a reason; the items listed under *After phase 5* are done with the phase they need.
