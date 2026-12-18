# User interface

| | |
| --- | --- |
| **Status** | Proposal for discussion (December 2026). Comments as GitHub issues or pull requests against this file |
| **Scope** | The target of the editor's user interface: what it keeps from EPLAN, what it changes and why, the visual system, and the rules a change to the UI follows. How windows and workspaces work is in [windows.md](windows.md); the open UI work is [F23](../roadmap/phase-4-parity/23-ui.md) |

The people who use OpenECraft come from EPLAN and work in it for hours a day, often on two or three monitors, with
projects of thousands of pages. The interface keeps what makes them fast in EPLAN and changes what EPLAN does only
because of its age, its database or its separate products. It is written as the ideal, not as a description of the
editor today.

## Principles

| Principle | Meaning |
| --- | --- |
| Familiar first | An EPLAN user finds a function where EPLAN has it: ribbon, navigators, backstage, Insert center, properties |
| Dense, not crowded | Engineers read tables of thousands of rows; information density wins over white space, but every element has one clear place |
| Generated from data | Panes that show properties, settings, lists and navigators are built from definitions, not laid out by hand per pane |
| One command table | Every function is one command: ribbon, keys, command search, context menus, the command line, MCP and the assistant read the same table |
| Edit in place | Changes are operations with undo, so editing happens live in panes and on the page, not in modal OK / Cancel dialogs |
| Never wait | The UI thread only draws; checks, reports, exports and imports run as jobs with progress and cancel |
| One interface everywhere | Desktop, browser and tablet run the same UI; the device changes the density and the workspace, not the program |
| One visual system | One set of tokens for colours, spacing and density, owned in one place and used by every front end |

## Kept from EPLAN

| Topic | Why it is right | EPLAN |
| --- | --- | --- |
| Ribbon with task groups; context tabs that follow the active editor | Users keep their habits, and only the tools of the open editor are shown | [E-23-002, E-23-003](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/23-ui.md) |
| Command search that shows where a command lives | Functions are found without knowing the menus, and the place is learnt on the way | E-23-006 |
| File as a full-window backstage | Project work (open, archive, settings, help) is kept apart from drawing | E-23-029 |
| Dockable panes, tab groups, panes that hide to an edge, a main working window | Schematic work runs on several monitors with a reference page kept open beside the edited one | E-23-018 to E-23-024 |
| Named workspaces and the layout kept between sessions | Design, panel layout and workshop each need a different arrangement | E-23-025 to E-23-027 |
| Navigators with a tree and a list, filters, "go to graphic" and marks on faulty objects | A project is found by structure and device, not only by page | E-23-041 to E-23-052 |
| Dense tables and editors (strips, plugs, properties, parts) | Bulk work happens in tables, and scrolling costs time | E-23-059, E-23-060 |
| Dialog memory: last tab, line, branch and splitter place | Repeated work starts where it stopped | E-23-032, E-23-036 |
| Status bar with coordinates, snap, grid and markers for outdated data | Precise drawing needs them in sight all the time | E-23-015, E-23-016 |
| A light and a dark design; read-only display without the right to edit | Expected of any tool used all day and by teams | E-23-001, E-23-035 |

## Changed, and why

| Topic | EPLAN | Here | Why |
| --- | --- | --- | --- |
| Property dialogs | Fixed tabs per object kind, rows tuned by hand (E-23-060) | The properties pane is generated from the property definitions and named property views assigned per type in one central table, with *All* one click away ([below](#which-properties-are-shown), [F23.7](../roadmap/phase-4-parity/23-ui.md#f23-7)) | User, plugin and standard properties appear without code; the company decides in one place what users see first |
| Settings | Hundreds of dialog pages, one per setting group | Settings are properties with levels ([3.23](../roadmap/phase-3-project-file.md#3-23)), shown by the same generated pane with search | One mechanism; every setting is searchable and scriptable |
| Navigators | Fixed kinds (devices, cables, terminals, …) with filter schemes on top | Stored views: a query, a grouping and columns ([2.41](../roadmap/phase-2-object-model.md#2-41), [F23.6](../roadmap/phase-4-parity/23-ui.md#f23-6)); the built-in navigators are views users can copy | One mechanism instead of a dozen special cases |
| Modal dialogs | Edit, then OK or Cancel | Edit in place; every change is an operation and Undo is the way back ([Operations](operations.md#operations-and-history)) | Faster, nothing blocks the page, and the change is seen at once |
| Checks | A check run, then messages (E-23-049) | Messages update as the project changes ([Queries](queries.md#computation-and-extensibility)) | Errors are seen when they are made |
| Automation | Actions and scripts beside the UI, able to do less than a user | Every command of the UI is a command of a plugin, the same for the command line, MCP and the assistant ([Agents](automation.md#agents-and-automation)) | AI first; every button can be tested without a window |
| Assistant | None | A pane that sees the selection, proposes changes as a reviewable proposal and applies them as one undo step | Engineers stay in control of what an agent changes |
| Workshop, viewing, tablet | Separate products (eView, Smart Wiring) | The same program with a touch density and a workshop workspace, in the browser too | One engine, one place to fix a bug |
| Long tasks | The program waits | Jobs with progress and cancel ([Speed](speed.md#editing-speed)) | The UI never freezes |
| Several users | Locks of the database | Who is on which page, locks and mark-ups shown in place ([Collaboration](collaboration.md#collaboration)) | Teams see each other's work where it happens |
| Customisation | Ribbon export and import as XML (E-23-012) | Ribbon, keys and workspaces are JSON files in the settings folders, readable and shareable by git | Like every other file of OpenECraft |

## Which properties are shown

An object can have hundreds of properties; a user needs a dozen at a glance. What the properties pane, the lists and
Edit in table show is decided centrally by **property views**, not by the code of a pane.

- **Views.** A view is a named list of properties in a chosen order, such as *Default*, *Terminal*, *Contact*,
  *Cable* or *Commissioning*. Anyone with the right builds new ones, often by copying one. Each view is a library item
  ([Storage](storage.md#storage)).
- **Assigned per type, set globally.** An assignment table says which view an object shows by default: per object
  kind or function category (terminals get *Terminal*, contacts get *Contact*), and *Default* for everything without
  an assignment. The company sets the table for everyone; a project, a workspace (schematic, panel layout, workshop)
  or a user may override an entry, with the levels of the settings ([3.23](../roadmap/phase-3-project-file.md#3-23)).
  An override is marked and can be reset.
- **Switch in the pane.** The pane opens in the assigned view. A list at its top switches to any other view or to
  *All*, which shows every property with a find field. Filled-only and "differs from the part" marks work in every
  view (E-23-069).
- **Edited where it is seen.** "Add to this view" and "remove from this view" are popup items of a property in the
  pane, written to the view at the level the user may change.
- **Same views everywhere.** Lists, Edit in table, the command line and MCP (`get_properties --view`) use the same
  views, so agents read what people read.

This builds on EPLAN's property configuration schemes on purpose: user-defined configurations per object kind that
decide which properties appear and in which order, switched by the user (E-23-069, E-23-070, E-23-072). It changes
two things: views are assigned per type in one central table with a company level (EPLAN stores schemes per user or
per project only, E-23-051), and *All* is always one click away.

## Visual system

One set of design tokens drives every front end: the editor, the website, the parts manager and the servers' pages.

- **Tokens.** Surfaces (window, pane, card, header, selection), text (primary, secondary, disabled), lines and the
  state colours (ok, warning, error, info, changed, locked), for the light and the dark design. They live in
  `openecraft_shell::style`, next to the state colours that are there today; nothing else defines a colour.
- **Density modes.** *Compact* (default on desktop), *comfortable* and *touch* change row height, spacing and target
  size through the tokens. Tablet and workshop use is the touch mode, never a size typed into one pane.
- **Contrast.** Every pair of text and surface tokens is tested in both designs and at both ends of the text
  contrast setting (WCAG AA for text).
- **Widgets.** Shared widgets (card, toolbar, segmented tabs, chips, table header, collapse toggle) are in
  `openecraft-ui`, so the canvas, the website and the parts manager use the same ones; they take their look from the
  tokens.
- **Icons.** Vector paths in `openecraft_ui::icons`, one stroke style, readable at 16 px; no bitmap or font glyph icons.
- **Look.** Modern and calm, with flat surfaces, few borders and colour kept for state, but as dense as EPLAN.

## What is generated and what is drawn by hand

| Generated from data | Drawn by hand |
| --- | --- |
| Properties pane, settings, navigators and lists, Edit in table, report and form editors ([3.20](../roadmap/phase-3-project-file.md#3-20)), command search, ribbon, context menus, plugin dialogs ([F23.12](../roadmap/phase-4-parity/23-ui.md#f23-12)) | Page editor, panel layout in 2D and 3D, lighting view, wiring and mounting workbench, start page, symbol editor canvas |

Work on the look of a generated surface goes into its generator or the shared widgets, so that every pane of the kind
gets it at once. A pane drawn by hand still takes its colours, spacing and widgets from the visual system.

## Rules for a change to the UI

- A function is a command of `openecraft-shell` with a place in the ribbon, the backstage or View › Panes, and a
  command of a built-in plugin when it changes the project ([AGENTS.md](../../AGENTS.md)).
- No new colour, size or widget outside the visual system; a missing token or widget is added there first, with its
  test.
- No hand layout of a surface that the table above lists as generated.
- A pane is restyled where it lives after roadmap [2.46](../roadmap/phase-2-object-model.md#2-46), in
  `openecraft-panes`, not in the editor's `app/<pane>.rs`.
- A fix of behaviour is its own pull request with a regression test, not part of a restyle.
- Changes to the look come with screenshots of both designs and of the touch density.

Back to the [architecture](README.md).
