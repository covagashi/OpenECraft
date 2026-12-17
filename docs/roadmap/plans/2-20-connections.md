# Plan 2.20: Connections from the drawing, data on definition points

Roadmap item [2.20](../phase-2-object-model.md#2-20): connections generated from the drawing, user data on
connection definition points. Decision: [D-AG02](../decisions.md#d-ag02) and
[ADR 0009](../../adr/0009-connections-on-definition-points.md). Design:
[domain-model.md](../../architecture/domain-model.md), section "Connections and definition points".

Written by lane B from a read of master `10d038a15` (13 Dec 2026). Nothing was built or run for it.

## Done-when

Connections derive from the drawing. A number set on a definition point survives edits to the line, covered by a
test. The test reads the number from `connections()`, not from `Wire.number`, and runs no `conndef::apply` between
the edits. The edits are: move, stretch, reroute, a split by an inserted symbol, a collinear join and an end
reconnected to another pin.

## What exists today

- **Connections are already derived.** `netlist::connections(prj, nl, open)`
  (`crates/openecraft-design/src/netlist.rs:595`) and its query `CONNECTIONS` (`netlist/queries.rs:38`) build them
  from the pages. Nothing stores a connection row. The B2 step of 2.4 is merged, so 2.20 does not wait for the rest
  of 2.4. The 2.4 plan asks to keep the query's signature stable.
- **`Connection` has no key** (`netlist.rs:565-584`). Its ends `a` and `b` are `PinRef { page, sym, pin }`, which
  are indices, not IDs. `pin_net` is keyed by `(symbol id, pin index)`.
- **The ends depend on user data.** `ends::orient` (`netlist/ends.rs:22`) orders `a` and `b` by
  `layout.connection_sources`, by presets, by placement or by device tag. `exchange_connection_ends` and a tag
  rename can swap them.
- **An untraced connection gets every wire of its net** (`wires: route.unwrap_or(&net.wires)`). On a net with three
  or more pins, one wire does not name one pair.
- **`ConnDef`** (`crates/openecraft-model/src/model.rs:3113-3138`) has `id`, `pos`, `number`, `color`,
  `cross_section`, `class`, `cable` (+ `cable_ref`), `core` and `description`. It has no line, no `t`, no target
  and no `extra`, so an older build drops unknown fields on re-save. It is the page object `conn_defs`
  (`engine/object.rs:237`); the variant name stays.
- **Values are pushed onto wires.** `conndef.rs` finds the wire by geometry (`wire_at`, 0.01), and `apply` /
  `apply_all` copy the point's values onto the wires (`wirenum::set(.., fixed = true)`). Nothing reads a point.
  Every reader reads `Wire.number`, `color`, `cross_section`, `cable` and `core`. `wirenum::number_of`
  (`wirenum.rs:116`) takes the first non-empty wire number. `apply` runs only when a point is added or edited and
  on `Cmd::ApplyConnDefs`, never after a line edit.
- **Points already follow their wire on a move.** `routing::Before::of` (`routing.rs:337`) holds
  `HeldPoint { wire, along }`, and `place_points` (`:727`) puts the point back at the same share of the length.
  This is `line` and `t`, recomputed per move and never stored. Tests: `design_crate/routing.rs:566-652`.
- **A split clears the number.** `insert_into_wires` (`routing.rs:194`) keeps the old ID on one piece and clears
  its number unless `number_fixed`. The new piece gets a new ID with no number. A join keeps wire `i` and maps `j`
  through `joined_into` (`:1205`); `Wire::same_properties` blocks a join of two different fixed numbers.
- **A symbol replace keeps the symbol ID and maps pins by index** (`ops::replace_symbol`, `ops.rs:490`). A
  `(symbol id, pin index)` pair survives it, unless the new symbol has fewer pins or another pin order.
- **No report object for connections.** `properties::Object` (`properties.rs:1068`) has Project, Page, Device,
  Function (by symbol ID), Cable and Part.
- **Writers of `Wire.number`:** `wirenum::renumber` / `set` / `clear`, `update_wire number=`
  (`builtin/drawing.rs:1380`), the Connections table edit (`core/tables.rs:532-572`), the properties panel, cables
  and process panes, the EPR import (`epr/convert.rs:1076-1084`) and the transfer clear. About 40 sites read it:
  render label, checks, search, revision, nailboard, wire list, marking, panel wiring, routing3d, rules, harness,
  connectors, KBL.
- **Formats:** `FORMAT` 8, `STANDARDS_FORMAT` 9, `REGIONS_FORMAT` 10, `NEWEST_FORMAT` 11 (points placed for a
  number and planned connections, PR 4 and 5). `API_VERSION` 1.
- **Tests today:** `conndef/tests.rs` has 4 tests. None covers a line edit.

## Design decisions

1. **Nothing is stored per connection except its definition points** (ADR 0009). `Connection` gains a derived
   `key` and, from PR 3, `points` and the source of each value. `CONNECTIONS` keeps its signature.
2. **`ConnectionKey` lives in `openecraft-model`** (new `model/connection.rs`), so `Object`, cores (2.29) and routes
   (2.27) can name it without the design crate. Its interim content is a pair of `(symbol id, pin index)`. 2.43
   later swaps it for connection point IDs; callers use only the type, its `Display`, parse and serde.
3. **Identity is the sorted pair; orientation stays in `a` / `b`.** ADR 0009 orders the key by the source and
   target rule. That rule reads user data (`ends::orient`, see above), so an exchange of ends would change the key with no
   endpoint replaced. The sorted pair avoids that. This deviates from the ADR wording (open question 2).
4. **A point binds to its line.** `ConnDef` gains `line: u64` (the `Wire` ID, the domain model's `line_id`), `t`
   (0 to 1, from `Wire.a`), `targets` (`this` or `bundle`; only `this` acts in 2.20), `from` / `to` (a
   `ConnectionKey` for a pre-planned connection with `line = 0`) and `fixed`. `pos` stays and is rewritten on every
   rebind: it draws an orphan point, and an older build that dropped `line` / `t` is bound again by geometry on the
   next open. So no format bump is needed (open question 3). Values stay plain strings, empty meaning "not set
   here"; property paths and override levels come with 2.6.
5. **Edits to the line** (all in `routing.rs`, written through operations):
   - Move, stretch, shorten: `line` and `t` stay; `place_points` writes them instead of `pos` alone.
   - Reroute or bend: the piece holding the share `t` of the total length becomes `line`, `t` the local share.
   - Split (`insert_into_wires`): a point before the cut stays on the kept ID, a point after it moves to the new
     ID, `t` rescaled. The other piece is a new connection with no values (E-06-028).
   - Join: `line = joined_into(joins, line)`, `t` rescaled. Both points apply (decision 7).
   - End reconnected: the line keeps its ID, so the point keeps its line; the connection key changes, as the ADR
     intends.
   - Line deleted: the point keeps its stale `line` and is reported by `orphan_definition_point`, not deleted.
   - Paste and macros (`ops.rs:1216,1262`, `macros.rs:148,321,369`) remap `line` through their wire ID maps.
6. **Which connections a point applies to:** every `Connection` whose `wires` hold `(page, line)`. On a traced
   route that is one pair. On an untraced net it is every pair of the net, which equals today's `apply` to the
   whole open net. `NumberPer::Wire` splits stay as `wirenum::units` defines them. Per-pair targeting on untraced
   nets is F06.5 (open question 1).
7. **Value precedence**, strongest first: definition point, legacy wire field (until PR 4 removes the writers),
   cable definition line, connection class, potential, project setting. This prepends the point to
   `potentials::props_at`. With several points on one connection the point nearer the source end `a` wins, the
   lowest point ID on an untraced net, and `conflicting_definition_points` reports it.
8. **One read funnel, proven equal before it flips.** All readers go through one function (`conndef::effective`,
   PR 3) that first still returns the wire value. An equality test over the demo and every `sample::EXAMPLES`
   project after `apply_all` shows point-first reading equals wire reading. Only then does the funnel turn
   point-first. This is decision 5 of the 3.20 plan applied here.
9. **Numbering writes points** (ADR 0009, `operations.md:157`) in PR 4: `renumber` places a point where there is
   none, on the label wire at a unique place (E-06-015). `fixed` replaces `Wire.number_fixed`. A point placed by
   numbering draws no label of its own, so the number shows once. Whether automatic numbers become points at all
   is open question 4.
10. **The report object** is `Object::Connection(ConnectionKey)`, a lookup key like `Function(u64)`, not a stored
    record. Its properties need the analysis, so they are read through the hook of 3.20 E2.
11. **External protocol: additive only.** `list_connections` and the report reader's `connections()` gain `key`
    (and later `points`, `sources`). `update_wire number=` keeps its parameters and result but writes a point
    from PR 4. `add_connection_definition` keeps `wires_changed`. New commands `place_definition_point` and
    `move_definition_point` go in `builtin/drawing.rs` `COMMANDS`. `API_VERSION` stays 1; `docs/plugins.md` is
    updated with each PR.
12. **Out of scope:** the designation-keyed stores (`Harness.connections`, `wiring_marks`, `layout.terminations`,
    `connection_sources`, `frozen` / `controls` / `laying`) move to `ConnectionKey` in the items that own them
    (2.27, 2.29, 2.42). Hose numbers stay on `Wire` (open question 5). Removing the number fields from `Wire` is a
    later format change.

## Pull requests

| PR | Title | Size | Needs | Unblocks |
| --- | --- | --- | --- | --- |
| 1 | Connection key and report object | S | B2 of 2.4 (merged) | 3.20 E2 connection root, 2.29 `core.connection_id`, 2.27 route connection ID |
| 2 | Points bound to their line | M | 1 | 3, F24B.4 correction run, 4.1 EPLAN import |
| 3 | Read side and the done-when test | M | 2 | 2.20 done, 3.20 PR 5 (after E2), F06.7 |
| 4 | Writers move to points | L | 3 | F25.1 wire numbers on points |
| 5 | Conflicts, navigator edits, unplaced connections | S | 3 | F06.5, F06.8, later F06.13 |

Total size L, as on the roadmap. PRs 1 to 3 meet the done-when; PRs 4 and 5 meet the rest of ADR 0009.

### PR 1: Connection key and report object (S)

- `ConnectionKey` in `openecraft-model` with `Display`, parse and serde (decisions 2 and 3).
- `Connection.key`, filled in `connections()`. The `CONNECTIONS` signature is unchanged.
- `Object::Connection(ConnectionKey)` with its title, a new text "Connection {}" in the four required languages
  (then `cargo run -p openecraft-i18n --example tidy`), and the lookups `connection_key(from, to)` and
  `connection(&an, key)`.
- `key` added to `list_connections` (`builtin/tables.rs:94-104`), to the report reader's `connections()` and to
  `docs/plugins.md`.
- Done when: a connection's key is the same after an unrelated edit, a page reorder, a save and reload and
  `exchange_connection_ends`; it differs after an end is reconnected; `Object::Connection` round-trips through the
  property reader. Covered by tests in `design_crate/netlist_queries.rs` and `properties/tests.rs`.

### PR 2: Points bound to their line (M)

- `ConnDef` gains `line`, `t`, `targets`, `from`, `to` and `fixed` (decision 4). A loader binds points without
  `line`, or with a stale one, through `conndef::wire_at(pos)`; a point on no wire keeps `line = 0` and is reported.
- `place_points`, `insert_into_wires`, the join, paste and macros keep `line` / `t` (decision 5). `Before::of`
  reads `line` / `t` instead of searching by geometry.
- New check `orphan_definition_point` in `project_checks` (`issue!`, texts in four languages).
  `place_definition_point` refuses `t` outside 0 to 1 and a `line` not on the page.
- Fixture: a project with a point on a wire, written without `line` / `t`, beside
  `crates/openecraft-core/src/archive/fixtures/format0-7.oec`. Points stay in `pages/<id>.json`, the engineering
  file of 3.25 (`storage/graphics.rs:133-139`).
- Done when: a point keeps `line` / `t` through a move, a stretch, a reroute, a split before and after its place
  and a join, and a file without `line` / `t` loads bound, covered by extending `design_crate/routing.rs:566-652`
  and by the fixture test.

### PR 3: Read side and the done-when test (M)

- `conndef::values_of(connection)` with the source of each value (decision 7) and `definition_points_of`, using an
  index of points by `(page, line)` built once per query run, not per wire.
- `conndef::effective(...)` is the single read funnel (decision 8). `wirenum::number_of`, the value fill in
  `connections()` (`netlist.rs:649-652` and `props_at`), the Connections table display, the properties panel display
  and the render label (`render.rs:1220-1240`) call it.
- First commit: the funnel returns the wire value, and the equality test over every sample passes. Second commit:
  the funnel turns point-first. `insert_into_wires` stops clearing the kept piece's number when a point is bound.
- `conndef::apply` is no longer called when a point is placed or edited. `Cmd::ApplyConnDefs` stays until open
  question 6 is answered. The "not applied" info of `connection_definitions` goes.
- **Done-when test** (`crates/openecraft-analysis/tests/it/design_crate/conndef.rs`, new):
  1. A two-pin connection; set `number = "W7"` on a point only.
  2. Move, stretch, reroute, insert a symbol that splits the line, delete it so the line rejoins, reconnect the far
     end.
  3. After each step `connections()` gives "W7" for the connection that carries the point, through the incremental
     `QueryDb` and through a full `Netlist::build`, with equal results.
  4. After the split the other piece has no number. `Wire.number` stays empty throughout.
- Regression: a three-pin untraced net, where the point numbers every pair of the unit (decision 6).
- `CHANGELOG.md` entry: numbers on definition points survive edits to the line.
- Done when: the done-when test, the regression and the equality test pass.

### PR 4: Writers move to points (L)

- `wirenum::renumber`, `set` and `clear` write points through one helper `conndef::set_values(key, values)` that
  places a point where there is none (decision 9). `fixed` replaces `number_fixed`.
- Callers moved: `update_wire number=`, the Connections table edit, the properties panel
  (`properties_panel.rs:295,408`, `properties_panel/steps.rs:318`), cables pane clear, the EPR import and the
  transfer clear (`core/transfer.rs:485-519`).
- A load migration turns `Wire.number` (fixed or not) into points on the label wire and empties the wire fields.
- The direct readers of `Wire.number` not in the funnel switch to `Connection` or `values_of`: `check_wires`
  (`checks.rs:596-657`, also `:221,234`), search, revision, nailboard, wire list, marking, panel
  `RoutedWire` / `OpenWire`, routing3d, rules, harness, connectors, KBL. A ratchet test fails on a new write of
  `Wire.number` outside the migration.
- `Wire::same_properties` stops comparing numbers. `cabledef::apply` keeps writing `Wire.cable` / `core` until 2.29.
- The 16 sample files that call `sample::number_wires` stay free of errors and warnings (`sample/tests.rs`).
- Can be split by crate if review time is short; the wire fallback in `values_of` keeps each part correct.
- Done when: renumbering a sample places points, a fixed point survives renumbering, the `update_wire` answer is
  unchanged and the number is drawn once, covered by the `wirenum`, `builtin/drawing` and editor steps tests.

### PR 5: Conflicts, navigator edits, unplaced connections (S)

- Check `conflicting_definition_points` (decision 7), texts in four languages.
- `place_definition_point` with `line = 0` and `from` / `to` (F06.8); `connections()` yields such a connection
  with no wires.
- Navigator and table edits write to the connection's points, placing one at a unique place (E-06-015).
- Editor: `ConnDefTool` places bound points (`crates/openecraft-canvas/src/editor.rs:2799-2803`); the properties
  panel shows where each value comes from.
- Done when: two points on a joined line give the nearer-source value and one issue, an unplaced connection
  appears in the connection list and a table edit creates a point, covered by tests.

## Order and parallelism

- PR 1 → PR 2 → PR 3, then PR 4 and PR 5 in parallel.
- PR 1 needs neither 2.19 nor 2.43, so it can start now. Once it lands, 3.20 E2 can add the connection root and
  2.29 can store keys on cores. 3.20 PR 5 (the ten connection reports) still needs E2's analysis hook, and its
  point values need PR 3.
- 2.27 needs 2.26 as well; PR 1 is all it needs from 2.20.
- 2.4 E4 (connections as a query per page) touches the same code as PR 3. Agree the order with whoever claims E4.
- When 2.43 lands, it swaps the inside of `ConnectionKey` for connection point IDs and remaps the stored keys once.
  The first stored keys are those of 2.29.

## Risks

- **The interim key.** `(symbol id, pin index)` survives a symbol replace (pins mapped by index) but changes when
  a symbol is deleted and placed again, or when the new symbol has fewer pins or another pin order. 2.19 may also
  separate functions from symbols. Keys stored by 2.29 can go stale until 2.43; a check for keys that resolve to
  no connection covers it.
- **Untraced nets with three or more pins.** A point numbers every pair of the unit. That matches today, not
  EPLAN's per-connection numbers (F06.5).
- **The join winner** "nearer the source" needs a traced route; untraced nets fall back to the lowest point ID.
- **PR 4's reach:** about 40 readers and 8 writers in 8 crates, the samples and the EPR import. A missed reader
  shows the wire value after the migration; the ratchet test and the wire fallback limit the damage.
- **Speed.** Numbering a 2,000-page project creates thousands of points. Batch them as one step and look points up
  in an index built once per query run, never per wire in the render loop.
- **Older builds.** They drop `line` / `t` on re-save (no `extra` on `ConnDef`); `pos` rebinds the point on the
  next open, lossy only where two wires overlap at the point. After PR 4 an older build shows wires without
  numbers.

## Open questions for the maintainer

1. On an untraced net with three or more pins, does a point number every pair of the net (this plan, today's
   behaviour) or only the pair nearest to it (EPLAN, needs traced routes)?
2. Is the key's identity the sorted pair (this plan) or the source and target order of ADR 0009, which changes when
   ends are exchanged? If the sorted pair, ADR 0009 gets an amendment.
3. File format: keep `pos` beside `line` / `t` with no bump (this plan, deviating from the domain model's field
   list), or write format 11 for projects with bound points? Decided 2026-12-17: format 11 for projects with
   points placed for a number or of planned connections; a bound point alone keeps the format.
4. Do automatic numbers become points (EPLAN, ADR 0009, many points in the samples), or only numbers set by hand,
   with automatic numbers kept as a derived numbering result?
5. Do hose numbers move to points in PR 4 or stay on `Wire` until the fluid lines of 2.29?
6. Is `Cmd::ApplyConnDefs` kept as a correction run (F24B.4) or retired with its ribbon place?
7. Is the check `connection_definitions` split into `orphan_definition_point` and `conflicting_definition_points`
   (names visible to plugins and scripts), or kept as an alias beside them?
8. Should the 2.20 row list 2.43 as a soft dependency ("key fully stable after 2.43"), or is the interim key enough?
9. Parallel cable cores between the same two pins, and two cables with the same source and target, give two
   connections with the same key (found in PR 1; plain parallel wires give one connection). Does the key carry an
   occurrence number or the core, or is a parallel connection one connection with several wires?
