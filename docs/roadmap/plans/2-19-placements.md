# Plan 2.19: Functions, placements and representation types

Roadmap item [2.19](../phase-2-object-model.md#2-19): one function placed in several representations; it moves 1.8
(cross-probing) to the new model. Design: [domain-model.md](../../architecture/domain-model.md#functions-placements-and-representations)
("Functions, placements and representations", AG-01).

Written by lane B. Lane B's 2.22 and 2.43 wait on this item. The item stays lane A's to build. Lane B can take
PRs of it if lane A agrees on the claim issue.

## Done-when

One function is placed on a schematic page, as a single-line symbol and in the panel layout, and editing it updates
all three, covered by a test.

## What exists today

- A placed symbol (`SymbolInst` on `Page::symbols`) is the function and its placement at once:
  - function data: `tag`, `device`, `function_text`, `function_def`, `values`, `level`, `plc_bindings`;
  - placement data: `sym`, `pos`, `rot`, `mirror`, the text places.
- Its `id` is a hidden ID (2.2b), and property rows (2.6) are keyed by it.
- Devices are records by tag (`Project::devices`) with a hidden ID. A device's functions are the symbols that carry
  its tag. There is no function row.
- Single-line symbols are a symbol set (`Category::SingleLine`) drawn on schematic pages. A single-line symbol and
  the multi-line symbols of the same tag are separate functions of one device today. There is no page kind of its
  own.
- Panel items (`PanelItem`) refer to their device by hidden ID (2.2b PR 3c), not to a function.
- Overview pages (`PageKind::Overview`) and contact images (pair cross references) exist. Contact images are drawn
  from the coil's symbol; they are not symbols of their own.
- Page types as a library kind with flags (2.38, #865 and #871) are open. They give a page its `analysed` flag, which
  representation types need too.

## Design decisions

1. **Representation types are derived first, stored later.** A built-in registry (`openecraft-model::representation`)
   holds the twelve types of domain-model.md with their flags: `surface`, `analysed`, `main_allowed`,
   `counts_for_cross_reference`, `repeatable`, `has_function`. The type of a placement comes from where it sits:
   - a symbol of the set `single_line` on a page: `single_line`;
   - a symbol on an overview page: `overview`;
   - another symbol: `multi_line`;
   - a panel item: `panel_2d`;
   - a 3D model item: `layout_3d`.

   Company types as a library kind (`representation.<n>`) come after page types (2.38) are merged, because a page
   type then names the representation types it allows.
2. **The function row comes in two steps.**
   - **Step 1 (this item):** a symbol may name another symbol as its function: `SymbolInst::function: u64`, where 0
     means the symbol is a function itself. Such a symbol is a further placement and holds no function data of its
     own. Every reader of function data asks the model (`prj.function_of(&SymbolInst) -> &SymbolInst`), never the
     placed symbol. The function keeps its hidden ID, so property rows, references and IDs in exchange files stay
     valid, and old files load unchanged.
   - **Step 2 (after 3.25 split files):** the function data moves into rows of its own (`functions/`), and the
     first placement becomes a placement like the others.

   The reads go through `function_of` from step 1 on, so step 2 changes only the model.
3. **Rules as in domain-model.md** (the operations table):
   - `place_function`: the type must be active, allowed on the page, and not already used unless repeatable;
   - `move_placement`;
   - `replace_symbol`: the connection points must fit;
   - `remove_placement`: the main role stays until it is moved;
   - `set_main_function`.

   They are typed operations of 2.3 and commands of a built-in plugin, so the editor, the command line and MCP get
   them at once.
4. **The panel layout links to the main function.** A panel item that names a device is the `panel_2d` placement of
   the device's main function. Changing the main function moves it. A panel item without a device stays a
   placement without a function (`has_function` false), like graphics.
5. **Cross references and cross-probing read placements.**
   - A cross reference lists the placements of types with `counts_for_cross_reference`, by type and in schematic
     order; with the project setting `first_only` the first one per type.
   - Selecting in one view selects every placement of the same function: schematic, single-line, panel 2D and 3D,
     bill of materials, PLC. That is 1.8 "by ObjectId and placement".

## Pull requests

### PR 1: Representation types and the placements query (M)

- The registry of decision 1. The project setting for the active types and its check came with PR 3.
- The query `placements(prj, function_or_device)` gives the type, container and position of each placement. The
  command `list_placements` (`device` or `symbol`) uses it.
- No change to the file format.
- Done when: the placements of a device on a schematic and a mounting page are listed with their types, covered by a
  test.

### PR 2: Further placements of a function (L, may split by reader area)

- `SymbolInst::function` and `Project::function_of`. Every reader of function data goes through it: properties
  (`values_mut`, rows), the device index, the netlist (a further placement of type `single_line` is not analysed),
  reports, exports, formats, the PLC tables.
- `conventions/tests.rs` gets a guard: no read of `function_text`, `function_def` or `values` on a placed symbol
  outside the model.
- Files: `function` is written when non-zero, and old files load unchanged. A file of a newer version that has it
  opens in an older one as separate functions; the format version says so (3.x rule).
- Done when: a single-line symbol that is a placement of a schematic function shows its function text, and a change
  of that text shows on both, covered by a test.

### PR 3: Placement operations (M)

- The five operations of decision 3 as typed operations, with their refusals, as commands of the built-in plugin
  `drawing`:
  - `place_function`: a symbol key and a position on a page (panel items: PR 4);
  - `move_placement`;
  - `remove_placement`;
  - `set_main_function`;
  - `replace_symbol`, which extends `update_symbol --symbol`.
- The project setting `project.active_representation_types` (default: all built-in), as a property of the project
  record (3.23), and the check `representation_types` for symbols of inactive types.
- Texts in four languages, docs/plugins.md, a changelog fragment.
- Done when: each refusal of domain-model.md's table is tested.

### PR 4: Panel layout and cross references (M)

In two PRs: the panel layout first, then the cross references. The link of a panel item is derived from the tag of its
device, nothing is stored for it.

- Decision 4: a panel item of a device is the `panel_2d` placement of its main function. `place_function` takes
  a panel item too.
- Decision 5: cross references from placements.
- The done-when test of 2.19: one function on a schematic page, as a single-line symbol and in the panel layout.
  Editing its function text, tag and a property updates all three.

### PR 5: Editor and cross-probing (M)

In two PRs:

- **5a, probing by function:** placements of the selected function are marked in every open view. 1.8 by placement:
  one test per pair of views. Where a function has no further placements, the views select what they did before.
- **5b:** "Place in another representation" in the context menu and the ribbon.

## Order and parallelism

- PR 1, then PR 2.
- PR 3 and PR 4 can run in parallel after PR 2. PR 5 needs PR 3 and PR 4.
- 2.43 (connection points with stable IDs) can start after PR 2.
- 2.22 (part references and function templates) can start after PR 2, because templates fill function rows
  through `function_of`.

## Risks

- **Readers of function data are many.** Every crate reads `function_text` or `values` off a symbol. PR 2's guard
  finds them. PR 2 may split by crate into PRs of size M, each adding its area to the guard.
- **Netlist semantics.** A further placement draws connection points that must not join nets twice. Only analysed
  types join nets. The tests of the netlist run on the examples with a single-line copy of a motor circuit.
- **Older versions of the editor** opening a newer file see the further placements as functions of their own. That
  is acceptable for one version and is said in the changelog.
- **Foreign keys of functions.** The import of EPLAN project exports keeps the object ID of a function (`O17`) as a
  foreign key of the system `eplan` on the placed symbol, which is the function today. When functions get objects of
  their own, these keys move to them (#1061).

## Open questions for the maintainer

1. Is the two-step function row of decision 2 acceptable? The alternative is a `functions/` table now, which
   changes every file and every reader in one PR.
2. Should single-line become a page type (after 2.38), so that a single-line symbol on a schematic page is refused?
   Or should both stay allowed?
