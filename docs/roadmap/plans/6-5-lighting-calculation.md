# Plan 6.5: Lighting calculation from floor plans, as an area of its own

Roadmap item [6.5](../phase-6-beyond.md#6-5) (size XL, needs 2.5), issue #278. Design:
[ADR 0004](../../adr/0004-incremental-analysis.md) (jobs, results never stored),
[queries.md](../../architecture/queries.md#future-capabilities) (jobs, GPU compute, results cache),
[architecture.md](../../architecture.md) ("Where a new feature goes"). Cited code is `master` at `c4ec35f5e`, read and
not run. **Assumption** marks what was not verified.

## Goal and done-when

The luminaires already placed in the rooms of a project give a lux map on the working plane, from the manufacturer's
LDT or IES file of each part, in a workspace of its own: **Lighting**, beside Schematic, Panel layout and Simulation.
It is a planning aid ("where do the lamps go, are there enough"), not a proof for a standard; the report says so.

The work is **one pull request with one commit per step** ([decided](#decided-2026-12-06)): 19 commits in three
stages. Stage 1 is artificial light in empty rooms, stage 2 furniture, glare, emergency lighting and the daylight
factor, stage 3 sun, skies, a year of weather, glare from windows and blinds.

1. **Roadmap done-when:** a sample floor plan yields illuminance values within tolerance of a reference calculation,
   as a cancellable job.
2. **Area:** the Lighting workspace opens with its ribbon tab, its view and its panes, shows the lux map of a level
   and updates it after a luminaire moves, without a step by the user.
3. **Everywhere:** the calculations, their report, their checks and their exports are entries of a built-in plugin
   `lighting`, so the editor, the command line and the MCP server offer them.
4. **Both questions of the issue:** a basic calculation inside OpenECraft, and a hand-over of rooms and luminaire
   positions to DIALux and Relux without placing everything again.
5. **Furniture:** a desk, a shelf or a cabinet in a room throws its shadow on the map and takes part in the
   reflected light; a task area on a desk has its own values and requirement.
6. **Glare:** every room has a UGR value for the worst seat and direction, compared with the limit of its use.
7. **Emergency lighting:** escape routes and open areas show their illuminance and uniformity with the emergency
   luminaires alone, and a check tells where a route is too dark.
8. **Daylight factor:** windows and roof windows give a daylight-factor map of each room, and the map of artificial
   light can be shown together with daylight at a given brightness outside.
9. **Sun and skies:** for a date, a time and a sky (clear, intermediate, overcast) the view shows the daylight in
   lux with the patches of sunlight, and how many hours of sun a room gets on a day.
10. **A year of weather:** from a weather file the results say for which share of the hours of use daylight alone
    is enough, at every point and per room.
11. **Glare from windows:** every seat has a daylight glare probability for a moment, and the share of the hours
    of use in which it disturbs.
12. **Blinds:** a blind on a window, lowered by hand or by a rule, changes daylight, sun patches and glare, at a
    moment and over the year.

Not in 6.5: mirror-like reflections (glossy desks, glass façades opposite), fixed shading parts of a façade
(overhangs, fins), light control that follows daylight and its energy, exterior lighting, light through open doors
into the next room, the supply of the emergency luminaires (batteries, central systems). See [Later](#later).

## Current state

- **Rooms exist.** A room is an `Enclosure` of `EnclosureKind::Room` in `Project.layout` (`model/panel.rs`): name,
  inside ceiling `height`, `outline` (inside faces of the walls, mm, right angles only), `inner_walls`, `level`,
  `items`. Buildings have levels with `elevation` and `height`. Walls are derived from the outline
  (`panel/rooms.rs`), have no thickness and are not shared by two rooms; roofs cut ceilings (`panel/roofs.rs`).
  A room has no use, no reflectances, no working plane.
- **Luminaires exist.** A placed one is a `PanelItem` of the room with `part`, `tag`, position on a `face` and a
  `rotation` in steps of 90°. `installation::Kind::Light` classifies the part, `installation::placed` gives its plant
  position, height above the floor and ceiling. No suspension length, no free aiming.
- **Windows exist, as holes.** A window is a `PanelItem` with `Opening::Window` on a wall face (sill and size from
  the item); a `RoofWindow` has a size and a part. Neither has glazing data or a blind.
- **The place exists, the time does not.** The plot's `GeoReference` has `north` and, if known, latitude and
  longitude (`set_reference_point`). There is no time zone and no weather data.
- **No furniture.** A room holds devices, openings and the cabinets that stand in it; there is no desk, shelf or
  partition, and no area of a task.
- **Emergency lighting is a symbol.** `inst_emergency` and parts whose subgroup says "emergency"
  (`installation::default_plan_symbol`); no escape route, no flux in emergency operation.
- **The plan exists.** `PageKind::InstallationPlan(level)` is drawn from the rooms through `render::Draw`
  (`render/installation_plan.rs`); `page_map` converts plant and page coordinates.
- **No photometry.** No LDT, IES, candela or lux anywhere. Parts carry `Luminous flux: N lm` as text in `tech_data`
  (bundled Ledvance and Signify catalogs); `GEN.LAMP-*` only in the description. A part's 3D model is parsed at
  import and embedded (`Part.model_3d: Option<Shared<Mesh3d>>`); `AttachmentKind` has no photometric kind.
- **Jobs exist.** `openecraft-jobs` (`Runner`, `Ctx`, `Handle`, `Slots`) is used by the session for the analysis,
  the checks and the report tables (`Session::report`: one slot per result, the earlier result shown while the new
  one is computed) and by the editor for exports and the 3D scene. Nothing in production calls `Ctx::partial` yet.
  The browser has no worker threads until [1.6](../phase-1-speed.md#1-6): a job runs at once on the UI thread.
  The progress files still list 2.5 as upcoming although its local part is in the code.
- **A heat map exists, the wrong way.** `panel/thermal.rs` `HeatMap` is drawn with the egui painter in
  `panel_ui.rs`, each frame, with alpha, and is not exported. `render::Draw` has filled polygons in RGB
  (`Ink::Color`), lines, texts and rectangles on the canvas, in SVG and in PDF, but no transparency and no colour
  images.
- **A workspace is a known shape.** The circuit simulation (#394) is the template: `Workspace`, default dock tree,
  context ribbon tab, commands, tool panes, `app/simulation_ui.rs`, plugin `builtin/simulation.rs`, tools of the
  command line, `docs/features/simulation.md` in four languages.
- **Exports.** The IFC export writes enclosures as distribution boards: no storeys, no `IfcSpace`, no light
  fixtures. There is no export of rooms.
- **Examples.** None has ceiling luminaires in a room; the `.epr` import brings rooms with generic ceiling lights.

## Target

### The area

| Piece | What |
| --- | --- |
| Workspace | `Workspace::Lighting`, key `lighting`, title "Lighting"; command `workspace_lighting` in the Tools tab |
| Centre | A view of its own, `Pane::LightingView` ([decided](#decided-2026-12-06)): the rooms of a level in plant coordinates with the map, levels one at a time or side by side, in 2D and in 3D with the colours on the surfaces |
| Ribbon | Context tab "Lighting", key tip `U` (`L` is the layout space): Calculate / Stop, scene with date, time and sky, what the map shows, Arrange, add (furniture, task area, seat, escape route, blind), level, 2D / 3D, display (colours, isolines, values), panes, report, export |
| Right pane | `ToolPane::Lighting`: the data of what is picked: room, luminaire (with its light distribution as a polar diagram), window with glazing and blind, furniture, task area, seat, escape route |
| Bottom pane | `ToolPane::LightingResults`: one row per room, task area, seat and escape route: required and reached values, state; a click shows it |
| Year pane | `ToolPane::LightingYear` (stage 3): the year of a room or point as days by hours, the place, the weather file and the hours of use |
| Status bar | Progress and Cancel of the running calculation (as the exports) |

The view is `LightingUi` in `crates/openecraft-canvas/src/lighting_ui.rs`, as the layout space is `PanelUi`: the
editor draws it in the centre (`dock_ui.rs` `pane_content`), the website can show it later. It is the main document
of the workspace and is shown by one command, `lighting_view`. The three panes get a section "Lighting" of their
own in View › Panes ("Tools" holds 10 of its 12).

- **2D:** the rooms are drawn by the room drawing of `render/installation_plan.rs` through `render::Draw`
  (`EguiDraw`), without a page: walls, openings, plan symbols of the luminaires (**Assumption**: that drawing can
  be called without a page; if not, commit 5 splits it out). Under them the map: bands, isolines, values, legend,
  drawn through `Draw` too, so the report prints the same picture. `Draw` has no transparency, hence under, not
  over.
- **Working in it:** pan and zoom, pick a room, pick and move a luminaire (typed ops, the map follows), the value
  under the pointer, the room's numbers beside its name. From stage 2: draw and move furniture, task areas, seats
  and escape routes the same way. From stage 3: a slider for the time of day moves the patches of sunlight.
- **3D:** the rooms with the illuminance of floor, walls and ceiling as colours, which the radiosity gives without
  more calculation, on the scene and camera of the layout space (**Assumption**: `panel_ui`'s `scene3d` and `gpu3d`
  can be used from a second view; commit 7 finds out first).
- **Not a page:** the installation-plan pages stay as they are; the map on a printed plan is the lighting report.

The panes and the view take the `Session` and their own state, not `App` (`panes_on_app.txt`); writes go through
typed ops.

### Scenes and what the map shows

A scene says which light is on; the view shows one scene at a time, and results are kept per room and scene.

| Scene | Light | Calculated |
| --- | --- | --- |
| Normal | all luminaires, maintained | direct and reflected |
| Emergency | emergency luminaires at their emergency flux | direct only, on the floor |
| Daylight factor | overcast sky through windows and roof windows | direct from the sky and reflected, in percent of outside |
| Normal with daylight | both, at a typed illuminance outside | sum of the two maps |
| Daylight at a moment | sun and sky for a date, a time and a sky (clear, intermediate, overcast, or the hour of the weather file), blinds as set | direct from sun and sky and reflected, in lux |
| Year | every hour of the weather file, blinds by their rule | values per hour, summed up to shares of the hours of use |

The map shows illuminance (lx), daylight factor (%), daylight autonomy (% of the hours of use), hours of sun, or
glare at the seats (UGR for luminaires, daylight glare probability for windows). Values are calculated on the
working plane of the room, on task areas, on the floor (emergency), along escape routes and at seats.

### Data

- **Photometry on the part:** `openecraft_parts::photometry` (serde only): `Photometry` (C planes, gamma angles,
  cd/klm, symmetry, lamp flux, light output ratio, luminous area, power), readers for EULUMDAT (`.ldt`) and IESNA
  LM-63 (`.ies`), interpolation `intensity(c, gamma)`, flux by integration. `Part.photometry:
  Option<Shared<Photometry>>`, parsed at import and embedded like `model_3d`, so it travels with the project and
  the parts server. `AttachmentKind::Photometry` keeps the manufacturer's file on the server.
- **Without a file:** a luminaire with only `Luminous flux` is calculated with a diffuse distribution, its room is
  marked "estimated" and a check says which parts lack a file. The bundled catalogs work from the first day.
- **Room:** `Enclosure.lighting: RoomLighting` (`skip_serializing_if` default, as `climate`): use (a row of the
  requirements table), required lx and uniformity (from the use or typed), working plane (750 mm), wall zone
  (500 mm), reflectances of ceiling, walls and floor (0.7 / 0.5 / 0.2), maintenance factor (0.8), grid (automatic).
- **Luminaire:** no data of its own. An item on the ceiling already has its height above that face (`z`): that
  is how far a luminaire hangs below the ceiling, and the 3D view and the plan draw it there. The C0 plane
  follows `rotation`, which turns in quarters; a free angle waits until items have one.
- **Requirements:** a table of uses as data rows with `tr_const!` names: required lx, uniformity, UGR limit,
  daylight factor, hours of use ([decision 2](#decisions-for-the-maintainer)); a file once rule sets are data
  ([6.3](../phase-6-beyond.md#6-3)).
- **Furniture (stage 2):** `Enclosure.obstructions`: boxes with a name, place, turn, size, height of the lower edge
  and reflectance (desk, shelf, partition, machine), with a few presets. The cabinets that stand in a room count
  without being drawn again (**Assumption**: their place in the room is in the model as the 3D view draws it).
- **Task areas (stage 2):** `Enclosure.task_areas`: rectangles at a height with a use of their own, calculated with
  a band of 500 mm around them; the room's working plane stays the background.
- **Seats (stage 2):** `Enclosure.observers`: place, eye height (1,200 mm seated, 1,700 mm standing) and direction
  of view. Without any, seats are assumed on a grid, looking along both axes of the room in both directions.
- **Emergency (stage 2):** `Level.escape_routes` (a line of points through rooms and doors, a width),
  `RoomLighting.open_area` (a room people cross without a marked route), a task area marked as high risk. The flux
  of a luminaire in emergency operation is the part's `Emergency luminous flux` or a share of its flux; a placed
  luminaire can override it.
- **Windows (stage 2):** light transmittance and frame share on window openings and `RoofWindow`s, from the part
  if it states them, else defaults (0.7 and 0.3), and a dirt factor per room.
- **Place and time (stage 3):** latitude, longitude and north of the plot's `GeoReference` as they are, a time
  zone beside them, the reflectance of the ground outside (0.2). Without a place, the scenes with sun say so
  instead of guessing.
- **Weather (stage 3):** `Layout.weather`: place, time zone and, per hour of a year, the direct and the diffuse
  radiation, read from an EPW file the user picks and kept reduced as a document of the project (**Assumption**:
  stored as the pictures of floor plans are). No weather file ships with the program.
- **Blinds (stage 3):** a window or roof window has a `shade`: a fabric (transmittance, openness) or slats (width,
  spacing, angle, reflectance), how far it is lowered, and its rule for the year (stays as set, or lowered while
  the sun reaches the room). Presets for common ones.
- **Results** are never stored in the project: the session keeps them per room and scene with the hash of their
  inputs; the cache on disk is [2.11](../phase-2-object-model.md#2-11). The year of daylight does not depend on the
  luminaires, so moving a luminaire does not start it again.

### Engine

`openecraft-design/src/lighting.rs` and `lighting/` (beside `climate` and `installation`, re-exported as
`openecraft_core::lighting`; an entry in `CORE_RULES`; may use `geom`, `parallel`, `issue`, `table`, `model`,
`panel`, `installation`, `loads`, `parts`; not `analysis`, `render`, `svg`). Since commit 3 it holds the inputs:
the uses with their requirements, the luminaires of a room, the check. The calculation follows as modules:

- `scene`: one room as surfaces (floor, ceiling, walls from the outline, inner walls as occluders, windows dark),
  luminaires with position, direction and photometry. The only reader of the room model, so
  [6.20](../phase-6-beyond.md#6-20) (walls as objects) changes this file alone.
- `grid`: points on the working plane inside the outline less the wall zone.
- `direct`: point by point, `E = I(C, gamma) * cos / d²`; a luminaire nearer than five times its luminous size is
  split into parts; the line of sight is tested against inner walls and re-entrant corners.
- `indirect`: radiosity by progressive refinement over patches of the surfaces. Every round is a usable result, so
  it reports partial results and stops between rounds; a fixed order and `f64` make native and WASM equal
  ([ADR 0004](../../adr/0004-incremental-analysis.md)).
- `result`: values in lx, maintained average, minimum, maximum, uniformity, power per area, share of direct light.
- `isolines`: bands and contour lines for the drawing. `estimate`: how many luminaires a room needs, and a
  regular field of them.

Stage 2:

- `visibility`: one test "does A see B" for every part of the engine, against inner walls, corners and
  furniture, with a grid over the room so that many boxes cost little. Furniture also becomes patches of the
  radiosity: it shades and reflects.
- `glare`: UGR by the formula of CIE 117 for a seat and a direction: the luminance of each luminaire towards the
  eye from its intensity and its luminous area seen from there, its solid angle, the position index, and the
  background luminance from the reflected light at the eye. The room's value is the worst seat and direction.
  Outside the range the formula is made for (very small or very large luminous areas, indirect luminaires,
  luminaires without a light distribution) the result says "not rated" instead of a number.
- `emergency`: the Emergency scene: direct light only, as the usual rule for emergency lighting, on the floor;
  along an escape route the points of its centre line and of its middle band, in an open area the floor less a
  border; minimum and the ratio of largest to smallest value. A route is calculated room by room; light through
  doors does not count. A check on places: an emergency luminaire near every exit door and bend of a route.
- `daylight`: the sky as a dome of patches, each with a luminance; a window is an opening the sky is seen
  through, less transmittance, frame and dirt. Sky light that reaches the grid is the direct part; sky light that
  reaches walls, floor and furniture goes into `indirect`, which is reused unchanged. With the CIE overcast sky
  the result is the daylight factor: inside over outside under the open sky; it needs no north and no place.
  Outside, the other buildings of the plot and the roof of the own building hide the sky and reflect a little
  (**Assumption**: their outer shape can be taken from rooms, levels and roofs as the 3D view draws them).

Stage 3:

- `sun`: where the sun stands for a place, a date and a time, from the usual closed formulas; sunrise and sunset.
- `sky`: the luminance of every patch of the dome for the standard skies of the CIE (clear, intermediate,
  overcast) and, for an hour of weather, by the Perez all-weather model from the direct and the diffuse radiation,
  with its luminous efficacy to get from radiation to light ([decision 12](#decisions-for-the-maintainer)).
- The sun in `daylight`: a beam through the windows, with the glass passing less at flat angles; where it lands is
  a patch of sunlight, which then lights the room through `indirect`. Hours of sun of a point on a day are the
  times its line to the sun is free.
- `shade`: what a blind does to light: a fabric passes a share straight through its openings and scatters the
  rest; slats pass the sun only below their cut-off angle and send the rest up to the ceiling and down into the
  room in shares that follow from their geometry and reflectance. A window behind a blind becomes a dimmer,
  scattering source.
- `year`: daylight coefficients: the reflected light is solved once with one channel per patch of the sky, so the
  costly part, visibility, is done once and every hour is a multiplication. The sun of each hour is added
  directly. A second set of coefficients with the blinds lowered serves the hours the rule lowers them; all
  blinds of a room move together ([decision 14](#decisions-for-the-maintainer)). Results: per point and room the
  share of the hours of use above the required illuminance (daylight autonomy), the shares too dark, useful and
  too bright, the hours with direct sun, and the median illuminance outside, which replaces the typed one of the
  daylight-factor target.
- `window_glare`: daylight glare probability at a seat: the illuminance at the eye and, as glare sources, every
  piece of sky seen through a window and the sun itself, each with its luminance, solid angle and position
  index; classes from imperceptible to intolerable. Over the year the simple form from the illuminance at the
  eye, with every hour the sun is seen counted as glare ([decision 15](#decisions-for-the-maintainer)). From a
  model of diffuse surfaces, not from a picture: reflections on glossy things are not seen.

CPU only: `par_map` over the grid points. GPU compute, which queries.md names for this row, is not needed for
rooms (**Assumption**, measured in commit 6, with furniture in commit 11 and for the year in commit 18, the one
place it may be needed).

### Plugin `lighting`

`crates/openecraft-api/src/builtin/lighting.rs`, `CtxSpec` commands: `list_lighting` (rooms with inputs),
`list_lighting_uses`, `set_room_lighting`, `set_luminaire`, `set_part_photometry` (with the tool
`import_photometry` of the command line, which reads the file), `calculate_lighting` (room or level, scene with date, time and sky,
quality; returns the results, optionally the grid), `estimate_luminaires`, `arrange_luminaires`; stage 2:
`add_obstruction` / `set_obstruction`, `add_task_area` / `set_task_area`, `add_observer` / `set_observer`,
`add_escape_route` / `set_escape_route`, `set_glazing`, each with its delete; stage 3: `set_time_zone`,
`set_weather` (as `set_floor_plan` takes its picture, **Assumption**), `set_shade`, `sun_position`,
`calculate_daylight_year`. Report `lighting` (the table of the bottom pane) with declared reads. Check `lighting`
with declared reads, on inputs only: luminaire without a light distribution, room with luminaires but no use,
luminaire outside its room, a scene with sun but a plot without a place, a weather file from another place
([decision 4](#decisions-for-the-maintainer)); stage 2 adds the check `emergency_lighting`, which is quick enough
to give its verdict. Exporters: the lighting report and the hand-over files. All existing extension kinds: the
registry and `API_VERSION` stay. The command context has no progress or cancel: the command line calculates in
one call, the editor as a job.

## Steps (one pull request, one commit each)

One draft pull request into `master` ([decided](#decided-2026-12-06)), opened with commit 1. Its description holds this plan in short and where the work stands, and is updated with
every commit. Every commit builds, passes the tests and clippy of the crates it touches and leaves the editor
usable, so the pull request is reviewed commit by commit. The full gates (`cargo test --workspace`, the clippy
runs of the workspace and of the web target) run in the last stage, before the pull request leaves its draft
([decided](#decided-2026-12-06)); what they find then is fixed in commits of its own. `master` is merged in at
least weekly (the catalogs by `tidy`). One fragment `changelog.d/278-lighting.md` and one `docs/features/lighting.md` in four languages grow with the
commits; every commit adds its texts to the catalogs of the four languages; the 16 others follow at the end of
each stage, when the texts have settled (then `subset.py` for Chinese, Japanese and Korean). The description of the pull request lists per commit what
was tested.

### Stage 1: artificial light in empty rooms

#### Commit 1: Photometry library
`openecraft-parts/src/photometry.rs` with `photometry/tests.rs`: types, both readers, symmetry, interpolation, flux.
Tests: small LDT and IES files written for the tests (no manufacturer files in the repository), flux of a known
distribution, a file with each symmetry, broken files refused with a message.

#### Commit 2: Photometry on parts
`Part.photometry`, `AttachmentKind::Photometry` (server and client together, `openecraft_parts::api`), "Import
LDT / IES" and the polar diagram in the part editor (`openecraft-ui`, so the parts manager has it), generated
distributions for the `GEN.LAMP-*` parts, the part refreshed from an import keeps or takes it. Tests: a part
round trip with photometry, the server keeps and returns it with the models, models stored before open unchanged.
The command line assigns a file in commit 3: as a tool of its own it would write the project past the typed ops.

#### Commit 3: Rooms, luminaires and the plugin
`RoomLighting` on rooms, the requirements table (`lighting::USES`), the luminaires of a room with their place,
suspension, turn and light, plugin `lighting` with `list_lighting`, `list_lighting_uses`, `set_room_lighting`,
`set_luminaire` and `set_part_photometry` as typed ops, the tool `import_photometry` of the command line, the
check on inputs. The check reports only once a room of the project says what its light has to reach: projects
that are not lit by calculation stay free of its messages. Tests through `Plugins`; the check stays off
`reads_everything.txt`; samples stay free of warnings.

#### Commit 4: Direct light
`lighting/{scene,grid,direct,result}` and `calculate_lighting`, with the indirect part as one average value
(reflected flux spread over the room). Tests against closed forms: a point source over a plane, a diffuse disc
and a diffuse square on their axis, the flux that lands on a plane, a wall and the corner of an L-shaped room that
shade, the grid of an L-shaped room. Tolerance 1 %.

As built: the points follow the grid rule of EN 12464-1 (p = 0.2 · 5^log10(d), at most 200 along a side) inside
the wall zone, or the distance set for the room; a luminaire nearer than five times its size is split into up to
12 pieces along a side, each with its share of the same distribution; a luminaire on a wall is a point; a point
sees a luminaire while the line between them on the plan crosses no wall, inner walls standing from floor to
ceiling. The check on results (a room that misses what its use asks for) comes with the reports of stage 1, when
the reflected light is calculated: one average value is too coarse to warn by.

#### Commit 5: The Lighting area
`Workspace::Lighting`, dock tree, context tab, commands, the two panes in their section of View › Panes,
`Pane::LightingView` with `LightingUi` in 2D for one level (rooms, the map through `render::Draw`: bands,
isolines, values, legend; pan, zoom, pick, move a luminaire, the value under the pointer), `Session` slots per
room (input hash, earlier result while computing), progress and Cancel in the status bar. Shell tests updated
(`Workspace::ALL` 8, `ToolPane::ALL` 45, the count of panes that are no tools 5 to 6, context tabs, key tips, one
place per command, one command per pane); `docs/user-interface.md` in four languages. `lighting_ui/tests.rs` for
what needs no window: picking, plant and screen coordinates, the bands of a known result. Verified in the web
editor: move a luminaire, the map follows.

As built: the map is drawn by `render::lighting_plan` at 1 : 50 with the plan drawing of the installation plans
(walls, doors, windows, the symbols of the luminaires) and the view zooms on top of it; the bands are boxes of
the points of the grid, the isolines marching squares between them (`lighting::isolines`, twelve limits from
20 to 2,000 lx with thirteen colours that also read in grey). The results are no slots of `Session` but
`openecraft_session::lighting::Results`, owned by the state of the area (`LightingPanes`): one job per room,
keyed by `Scene::key`, asked for again when the history revision of the session changes. The view writes
nothing and reports a move, which the pane runs as `set_luminaire` with the new `x` and `z` (one undo step);
the fields of *Lighting data* write when they are let go, with `set_room_lighting` and `set_luminaire`.
`ToolPane::ALL` is 46 (master added a pane meanwhile). The tab has *Calculate* (stops the running
calculation, starts the stopped rooms again), *Level*, *Fit level*, the three display switches and the panes.
Left for later commits: the polar diagram of the picked luminaire in *Lighting data* (the part editor shows
it), a chapter of its own in the tutorial (commit 9; `F1` opens the chapter of the panel layout until then).

#### Commit 6: Reflected light
`lighting/indirect` with partial results (the map refines on screen, the first caller of `Ctx::partial`), cancel
within a round. Tests: energy balance of a closed room (average indirect illuminance against the closed form),
the chosen reference cases ([decision 3](#decisions-for-the-maintainer)), the same numbers native and WASM, cancel
stops in a test. Measured: rooms of 20, 200 and 2,000 m², native and in the browser; a limit for the browser if
it blocks input before 1.6.

As built: the surfaces are cut into rectangles of about half a metre (a quarter in a small room, larger in a
hall: at most 2,400 patches), the walls split at the height of the working plane, inner walls with a face on
each side. The light of the luminaires lands on the patches first, the mean of four places of a patch, scaled
to the luminous flux a luminaire sends down and up, so a narrow beam or a luminaire flat on the ceiling loses
nothing. How much a patch sees of another is the configuration factor of a rectangle from the middle of the
receiving patch, exact at any distance (a point formula beyond six patch sizes), scaled so that a shot lands
whole; two places see each other when the line between them on the plan crosses no wall. The patch with the
most flux shoots first; light not shot yet is spread evenly with the closed form of a room of one reflectance,
so every state has the right flux. A result is given out before each of three rounds (all of the reflected
light spread evenly, then a quarter, then a twentieth; the end at 0.2 %): `calculate_with` takes a cancel
question and a callback and is the first caller of `Ctx::partial`; `Results` shows the newest round as the
room's result, marked as not finished. A point of the working plane gets what the patches above it send down.
The result also names the illuminance of ceiling, walls and floor on average.

Tests: the configuration factor against its closed forms (parallel and upright rectangle, a plane without
end), the flux of a luminaire on the patches, the energy balance of a closed room at every stage and the
average against Φ / (A · (1 − ρ)) for three reflectances (0.001 %), the reflected light on a floor two ways
(what its patches received and what its points see: 2 %), a wall across a room, a wall with a door, the far
leg of an L-shaped room, cancel inside a round, the same numbers from two runs. The analytical cases of
CIE 171 are not in: the report was not at hand, its case of the reflected light in a closed room is the
closed form used here. **Not tested**: the same numbers native and in the browser (the order of the work is
fixed and the sums are `f64`, but the functions `atan2` and `acos` are not the same code on both).

Measured (release build, a desktop with 32 threads, each room open and with five inner walls):

| Room | Patches | Luminaires | All cores | One core |
| --- | --- | --- | --- | --- |
| 20 m² | 478 to 956 | 2 | 21 to 29 ms | 26 to 103 ms |
| 200 m² | 1,768 to 1,948 | 18 | 58 to 71 ms | 0.17 to 0.34 s |
| 2,000 m² | 1,854 to 1,912 | 200 | 78 to 91 ms | 0.42 to 0.67 s |

One core stands for the browser, which calculates in its one thread: it was not measured there. No limit was
set: a hall stays under a second, and the first result is there after a third of the time.

#### Commit 7: Levels side by side and 3D
The view shows several levels beside each other, and the rooms in 3D with the illuminance of their surfaces as
colours (results of commit 6), with the same legend. First: whether the scene and camera of the layout space
serve a second view; if not, the 3D part moves behind commit 10 and this commit keeps the levels. Tests: the
colours of a surface follow its values, the legend is the same in 2D and 3D.

**As built.** They serve: a scene of nothing but faces is drawn by both renderers of the layout space (the
graphics card and the processor) in the colours given, since neither shades a face by its normal.
`panel_ui::faces3d` is the way in for another view (`Faces`, `Space`: fit, orbit, pan, zoom by the gestures
of the layout space, the face under the pointer); the scene, the camera and the renderers stay private to
`panel_ui`. A result carries the pieces of the surfaces (`Calculation::patches`: corners, normal into the
room, maintained illuminance; the patches of the radiosity, up to 2,400 a room),
`render::lighting_plan::faces` puts them into the plant in the colour of their band, and the view makes its
scene again only when a value or a place changed. A face is seen from the room only, so the walls towards
the eye and the ceiling from above are open. Luminaires are dots; they are picked, not moved, in 3D.
*Level › All levels* lays the levels out from the left to the right under their names (from above), or shows
them as they stand (3D). The bands of the map are now cut finer than the grid (up to 6 × 6 boxes per point,
about 24,000 boxes a room at most before neighbours of a band are joined), each in the band of the value
between the points at its middle. **Not done**: a piece of a surface has one colour, without a blend
towards its neighbours; the patches are 0.25 to 0.5 m, in a hall larger.

#### Commit 8: Estimate and arrange
`estimate_luminaires` and `arrange_luminaires` (a regular field for a required illuminance, written as items),
the Arrange button. Test: the arranged room reaches its requirement in the calculation.

**As built.** `lighting::arrange`: `field` tries fields of rows and columns of one part on the ceiling with
the calculation itself (no table of utilisation factors): a first guess from half the luminous flux on the
working plane, the number scaled by what the guess gave, then field by field to the smallest one whose
average is bright enough; when the room also asks for a uniformity that field misses, up to three larger
ones are tried, and if none reaches it the field says so (`reached`). The fields are rows × columns that
come nearest to squares, half a spacing from the sides of the box around the room; places beside the floor
plan (an L-shaped room) or in an inner wall are left out; at most 400 luminaires. The luminaire tried is what
placing the part makes of it (placed once in a room of its own), so the arranged room gives the numbers the
field promised: `apply` places the items and moves each exactly to its place (placing snaps to the grid of
the ceiling). Luminaires on the ceiling make way for the field unless they are kept; those on walls always
stay and count. `estimate_luminaires` (reads) and `arrange_luminaires` share their parameters (`room`,
`part`, `required`, `keep`). In the editor the pane *Lighting data* has the section *Field of luminaires* for
a room (the luminaires for the ceiling of the project, the generic and the bundled catalogs that have a
light; keep; *Arrange*), and the tab has *Luminaires › Arrange*, enabled with a room picked; both run the
command, one undo step. A try takes as long as a few calculations of the room (commit 6: tens of
milliseconds each on a desktop), on the thread of the window. **Not done**: the luminaires all have the turn
of placing (a long luminaire is not turned along its row), the field is not offset for a room that is not a
box, and no estimate is shown before *Arrange* is pressed (undo takes a field back).

#### Commit 9: Report, example, documentation
Report `lighting`, exporter of the lighting report (each room: plan with the map, table, inputs, the note that it
is an estimate) to PDF and SVG, an example project "Office lighting" (next level of `EXAMPLES`, README row, its
test is the roadmap's done-when), `docs/features/lighting.md` in four languages (`DOCUMENTS` 24), plugins and
command-line documents, README, the fragment of the changelog.

**As built.** `lighting::report` says what is written of a room in one place: the verdict (`Verdict`: no
light, nothing required, reached, not reached; the results pane takes it from there), the table of the
rooms, the lists of inputs and results, the luminaires part by part and the notes, the last of them always
that this is a planning aid for the empty room. Three deviations from the plan above. The table is a
built-in report kind (`ReportKind::Lighting`, name `lighting`, reads the layout and the parts), not a report
of the plugin: only a kind can be a report page of a project that every front end opens the same, and the
example has such a page. The exporters are entries of the built-in lists and not of the plugin, because the
PDF needs `openecraft-pdf`, which the API crate does not have: `lighting_report` (core, SVG: the sheets
below each other) and `lighting_report_pdf` (`openecraft-formats`, a page per sheet), both with the option
`room`; a project without lighting gives one sheet that says so, so the export never fails on a project.
For the PDF, `openecraft_pdf::pdf::drawings` writes free drawings (a title, a size, a closure that draws
through `Draw`) as pages with bookmarks; the pages of a project and these share `assemble`. A sheet
(`render::lighting_report`, A4 upright) has the floor plan of the room with the map, the values at its
points and the legend at a scale that fits (`fit_scale` of the installation plan), the results beside the
basis of the calculation, the luminaires by part (eight rows, then "and n more parts"; a text too long for
its column is cut, within a word too) and the notes. An empty sum of flux or power was -0 and printed as
"-0": fixed in `result`.

The example `office_lighting` (level 19): an office building with one level and three rooms wall to wall, an
open-plan office (500 lx, 4 × 3 LED panels of the project with a light distribution in the part), a corridor
(100 lx, 4 downlights of the catalog) and a meeting room (500 lx, 3 × 2 panels; 2 × 2 since commit 12 gave the
panels a tighter beam), windows and doors, the
installation plan of the level and the report as pages. The fields are written into the example as numbers
of columns and rows (`arrange::places`, `arrange::put`), so building it calculates nothing; its test proves
that `arrange::field` finds exactly these fields and that every room reaches its requirement. The done-when
of the roadmap is two references in that test: no light is lost (what ceiling, walls and floor take up,
area × illuminance × (1 − reflectance) over the patches, is the luminous flux times the maintenance factor,
within 3 %), and with black surfaces every point of the working plane of the office has the sum of the
inverse square law over its twelve panels (within 3 %, the average within 1 %).

Tried with the command line on the example: the commands of the document (`docs/features/lighting.md`) run
as written; the PDF of the office, the corridor and a room with an uneven map were looked at.

#### Commit 10: Hand-over to DIALux and Relux
Exporter of rooms (outline, height, name, doors, windows) and luminaire positions (article, light distribution).
STF first, IFC with storeys and `IfcSpace` second ([decision 5](#decisions-for-the-maintainer)). Done only when the
files were opened in DIALux evo and ReluxDesktop and the rooms and luminaires stood where they stand here.
Found so far, not tried: DIALux evo reads IFC 2x3 and takes its spaces, luminaires in IFC are limited; STF is
documented for DIALux; ReluxDesktop reads IFC since 2024 without luminaires, and gbXML.

**As built.** Two exports, *Rooms and luminaires for DIALux and Relux*, both over `lighting::handover`, which
says once where things stand in such a file (the site plan with y to the rear, angles counter-clockwise, the
corners of a room counter-clockwise, doors and windows by the middle of their foot on the wall) and what a kind of
luminaire is (manufacturer, name, order number, body, power, flux, lamps).

- `lighting_stf` (core, `lighting::stf`, option `room`): STF 1.0.5 in metres. The format has no public
  description (DIAL sends it on request; it was not asked for). The writer holds what three open exporters write
  ([kmorin/STF-Exporter](https://github.com/kmorin/STF-Exporter), its fork
  [pichugin-m/STF-Exporter](https://github.com/pichugin-m/STF-Exporter), the
  [DIALux toolkit of BHoM](https://github.com/BHoM/DIALux_Toolkit)) and no key none of them writes: version and
  project, a section per room (name, description, height, working plane, corners, `R_Ceiling`, luminaires with
  `Pos` and `Rot`, doors and windows as `door` / `win` with `Ref`, `Rot`, `Pos`, `Size`) and a section per kind of
  luminaire (`Manufacturer`, `Name`, `OrderNr`, `Box`, `Shape`, `Load`, `Flux`, `NrLamps`, `MountingType`).
  Guessed, because those writers write constants there: the turn about the vertical as the third value of `Rot`,
  for luminaires and for openings. Not in the format as they write it: the reflectances of walls and floor, the
  maintenance factor, the suspension as such (the height is in `Pos`), a light distribution.
- `lighting_ifc` (formats, `export3d::ifc_rooms`): IFC 2x3, the version DIALux evo reads, beside the IFC4 of the
  panel layout, with which it shares the entity writer and its ids. Project, site, a building per building with
  a storey per level that has rooms (rooms on no level: a building of their own), an `IfcSpace` per room (the
  floor plan extruded to the height of the room, `Pset_SpaceLightingRequirements` with the illuminance asked for)
  and in it the luminaires as `IfcFlowTerminal` of an `IfcLightFixtureType` (IFC 2x3 has no `IfcLightFixture`)
  with `Pset_LightFixtureTypeCommon`, `Pset_ManufacturerTypeInformation` and the luminous flux. Walls, doors and
  windows are not written: the rooms are spaces, not a building model.

Neither file carries the light distribution; the luminaire is found there by manufacturer and order number.

**Not reached: the done-when.** DIALux evo and ReluxDesktop are not on the machine this was built on, so neither
file was opened in them. What was done instead: the IFC of the example was read with ifcopenshell 0.8.4 of
FreeCAD 1.1 (schema check without errors; the building, its storey, the three spaces with their boxes and
required illuminance, the 22 luminaires under the ceilings of their rooms, the two types with their values) and
imported with FreeCAD's native IFC importer (the same objects); the STF was compared by eye with the files the
three writers produce. Open until someone opens both files in both programs: whether `Rot` turns as guessed,
whether the openings land on their walls, whether DIALux takes the luminaires of the IFC.

### Stage 2: furniture, glare, emergency lighting, daylight factor

Every commit from here on extends the report, the example "Office lighting" and the documents with its part.

#### Commit 11: Furniture and task areas
`Enclosure.obstructions` and `task_areas`, their commands, drawing and moving them in the view (2D and 3D),
`lighting/visibility` used by `direct` and `indirect`, furniture as patches, results and requirement per task
area. Tests: the shadow of a box under a point source against the closed form, the energy balance of a room with
a box, a task area under a shelf, a standing cabinet counted once. Measured again: a room of 200 m² with 50
boxes; this is where reflected light gets expensive, and where a limit or a coarser mesh is set if needed.

**As built.** `Enclosure.obstructions` (`Obstruction`: name, place, turn, size, height of the lower edge,
reflectance) and `Enclosure.task_areas` (`TaskArea`: name, place, turn, size, height, a use or typed values);
`lighting::furniture` holds the four kinds to start from (desk, shelf, partition, machine), the checks, what
adds, changes and removes them and the free place a new piece goes to. The scene has them as `Solid` (a box
over a turned rectangle between two heights) and `Task`; the cabinets that stand in a room are solids too, once
each, from `panel::cabinets_in` and `panel::footprint`. `lighting::visibility::sees` is the one test of two
points in space: the walls on the plan as before, each box by a slab test with a skin of a micrometre, so that
what touches a box is not behind it. `direct` and `indirect` both ask it; the luminaires reach the points
through it, the patches each other. Furniture is meshed into patches (`Surface::Furniture`: sides, top below
the ceiling, underside above the floor); the floor under a standing box and the ceiling over one that reaches
it are no patches. A point of the working plane inside a box that stands through the plane is no part of it.
A task area is calculated at points of its own (at most 40 along a side, by the grid rule) and at the points
of the band of 500 mm around it that lie in the room, in no wall and in no box; `TaskResult` has the
average, smallest and largest value, the uniformity, the band's average and uniformity and what is asked:
the task area's typed values, else its use, else its room, and for the band the next lower step
(750 → 500 → 300 → 200 → 150 lx, below that the same) with a uniformity of 0.4. A task area on a piece of
furniture moves, turns and rises with it (`furniture::lies_on`, in `set_obstruction`).

Commands of the plugin `lighting`: `add_furniture`, `set_furniture`, `delete_furniture`, `add_task_area`,
`set_task_area`, `delete_task_area` (the plan named them `add_obstruction` …; "furniture" is what the user
calls it); `list_lighting` lists both, `calculate_lighting` gives the task areas' results. The check names
furniture and task areas outside their room. In the view both are drawn on the plan (furniture as its outline,
crossed out where it stands through the working plane; a task area dashed with its average illuminance),
picked (what lies on top first; a click on what is picked picks what lies below it) and dragged; in 3D the
furniture is its lit patches and a task area a dashed outline, both picked by a click. *Lighting data* has a
form for each and lists them under their room, *Lighting results* a row per task area, the ribbon *Furniture*
and *Task area*, and Delete takes what is picked. The report table has a row per task area below its room,
the sheet of a room a list of them (the floor plan gives its lines), the notes name those that fall short.
The example has desks, a shelf and a table, each desk and the table a task area that reaches 500 lx.

**Measured** (release, desktop): a room of 200 m² with 18 luminaires, empty: 1768 patches,
78 ms; with 50 desks and 50 task areas: 1188 patches, 168 ms, the first partial result after 29 ms. No limit,
no coarser mesh and no grid over the boxes was needed: every visibility test runs over all boxes with a
reject by height first. The mesh is not finer for furniture, so fewer patches are left of the floor under it.

**Not in this commit.** Furniture is not moved in 3D (nothing is). Boxes that touch or overlap keep the
patches of the faces between them; they get no light and cost a little time. The shadow a box throws on a
patch is taken at the patch's middle, as for walls.

#### Commit 12: Glare
`lighting/glare`, `Enclosure.observers` and their commands, seats in the view, the map "Glare" (the value at each
seat, worst direction), UGR and its limit per room in the results, the report and the requirements table. Tests:
one luminaire and one seat calculated by hand in the test, a seat that turns away, a luminaire outside the range
"not rated", a luminaire hidden by a shelf does not glare.

**As built.** `lighting::glare` rates a scene once its reflected light is known (`glare::rate`, called at the
end of `calculate_with`; partial results carry no rating): UGR = 8 · log10(0.25 / Lb · Σ L² ω / p²). Per
luminaire and seat: L is the intensity towards the eye (as new, without the maintenance factor) over the
luminous area seen from there, ω that area over the square of the distance, p Guth's position index as a
formula of the angles beside and above the line of sight. A luminaire is taken part by part (`direct::pieces`),
a part the eye does not see (`visibility`) does not count, and only parts ahead of and above the eye count,
as far to the side and upwards as the position index goes (above ≤ 1.9 × ahead, beside ≤ 3 × ahead). Lb is
the reflected illuminance at the eye on a plane facing the view (`Radiosity::facing`) over π. A room is
rated at its observers (`Enclosure.observers`: place, height of the eyes, direction of view; 1200 mm seated,
1700 mm standing), each looking its way; without any at assumed seats on a grid of at least 1.5 m, 0.4 m off
the walls, at most 64, seated, that look along both axes of the room, each counted the way it is worst. The
room's rating is the worst seat (`Glare::worst`). The limit is `RoomLighting.glare` (10 to 40), else that of
the use (`glare_limit`); rating and limit are compared as written, to one decimal, and a rating below 10 is
written "< 10". `Calculation::meets` stays illuminance and uniformity (the search of *Arrange* uses it: more
luminaires do not mend glare); `meets_glare` is the verdict on the limit, and `report::Verdict` holds both.

Commands of the plugin `lighting`: `add_observer`, `set_observer`, `delete_observer`, `ugr_limit` of
`set_room_lighting`; `list_lighting` lists the observers and the limit, `calculate_lighting` gives `glare`
(rating, limit, reached, why not rated, the worst seat, every observer). The check names observers outside
their room. In the view an observer is a circle with a tip the way it looks and its rating below it, picked
(on top of task areas and furniture), dragged and deleted like furniture; in 3D a line from the floor to the
eyes and one the way it looks. *Lighting › Glare* (the map "Glare" of the plan) draws the assumed seats with
their ratings, each looking its worst way. *Lighting data* has a form for an observer (name, place, height of
the eyes with *Seated* and *Standing*, direction of view) with its rating, the limit and the luminance of the
background, the limit of the room among its inputs and the rating among its results; *Lighting results* has
a column *UGR* and a row per observer. The report table has the column *UGR* and the limit with what is
asked ("500 lx, uniformity 0.6, UGR at most 19"), the sheet of a room the rating and its limit in its lists,
the observers on its plan and notes for a rating above the limit, assumed seats and "not rated". The example
has an observer at every desk of the office; its panels got a beam that falls with the square of the cosine
(a cover of prisms) instead of a matt cover, which brings the office from UGR 21 to 15.7 at the desks and
lets the meeting room do with 2 × 2 panels (UGR 15.4 at assumed seats; the corridor 23.0 of 28). With the dark
panes of the larger windows of commit 14 the ratings are 16.2 and 16.0, with the window in the side wall of
the office of commit 15 16.3 and 16.0.

**Differs from the plan.**
- The range the rating is made for is checked per luminaire by its luminous area, 0.005 to 1.5 m² (the range
  CIE 147 names), not by the solid angle at each seat: a room is rated or not, whatever the seat.
- A luminous area below the range is "not rated". CIE 147 has a formula for small sources; it could not be
  checked against a public source, so it is not built.
- "Not rated" also for: a luminaire without a light distribution or a luminous area (estimated from its
  flux, dark, or on a wall, which is a point in the calculation), a luminaire with less than a tenth of its
  light downwards, and a room where no light is reflected to the eyes.
- The luminance of a luminaire is the same over its luminous area (intensity over projected area); a
  manufacturer's UGR table is not read.

**Measured** (release, desktop): the room of 200 m² with 18 panels of 0.6 m is rated at 55 assumed seats
(220 directions) in under 1 ms empty (57.6 ms in all, 57.1 ms unrated) and in about 5 ms with 50 desks
(139 ms in all, 134 ms unrated).

**Not in this commit.** An observer is not turned by dragging (the direction is a field of *Lighting data*).
The 16 further languages of the new texts wait for the last stage, as the other commits' do.

#### Commit 13: Emergency lighting
`Level.escape_routes`, open areas, high-risk task areas, the emergency flux of parts and placed luminaires, the
scene Emergency, `lighting/emergency`, routes drawn in the view, check `emergency_lighting` with declared reads
(too dark, too uneven, no luminaire at an exit or bend), rows of the results and the report. The required values
are data rows like the uses ([decision 9](#decisions-for-the-maintainer)). Tests: a row of points under one
luminaire against the closed form, a route through two rooms, an open area with its border, a normal luminaire
does not count.

**As built.** `lighting::emergency` holds what is asked for as data rows (`ROUTE` 1 lx and at most 40 : 1,
`OPEN` 0.5 lx and at most 40 : 1, `RISK` 15 lx with a uniformity of 0.1; the middle band of a route half of its
centre line, a high-risk task area a tenth of the illuminance of its use): commonly published values, named as
a planning aid. A luminaire shines in emergency operation with the flux its part states (`Emergency luminous
flux: 250 lm` or `10 %` in the technical data) or with that of an emergency unit of its own
(`Enclosure.emergency_units`, 0 to the flux of the luminaire). An emergency luminaire – a light whose plan
symbol is the emergency light – is `standby`: dark in the usual scene, left alone by *Arrange*. The emergency
scene (`scene::emergency`) is the scene of the room with `direct_only`: the plane 20 mm above the floor, a
border of 500 mm, no reflected light, no glare, only the high-risk task areas, every luminaire dimmed to its
emergency flux; `Calculation.emergency` says so, and the map has limits of its own (`isolines::EMERGENCY`,
0.2 to 100 lx).

An escape route (`Level.escape_routes`: name, width of 500 to 2000 mm, the points of its centre line in the
floor plan of the building) is sampled every 250 mm, room by room with the emergency scene of the room it is
in, on the centre line and on both edges of its middle band (half its width). `RouteResult` has the smallest
and the largest value, the darkest point, the smallest of the band, what lies outside the rooms or in
furniture, and the places where a luminaire has to hang within 2 m: the exit (the last point), bends of more
than 20° and doors (where the route changes rooms). `emergency::problems` is the check `emergency_lighting`
(declared reads: layout and parts): a route too dark on its centre line or band, too uneven, outside its rooms
for more than 1 m, places without a luminaire, an open area too dark or too uneven, a high-risk task area
below its illuminance or its uniformity.

Commands of the plugin `lighting`: `add_escape_route` (points in the floor plan of the room, without them from
the middle of the room to its door), `set_escape_route` (name, width, all points, or one point moved, added
or taken out), `delete_escape_route`, `calculate_emergency_lighting` (what is asked for, the routes and the
rooms with their light); `open_area` of `set_room_lighting`, `high_risk` of the task areas, `emergency` of
`set_luminaire`. In the view a route lies over the rooms of its level (`lighting_plan::draw_routes`: a dashed
line with an arrow at the exit, its name with the smallest value and the largest over the smallest, the
darkest point and the places without a luminaire marked); a click picks it, its points are dragged, a double
click adds one, *Delete* removes it. *Lighting › Escape route* adds one to the room picked, *Lighting ›
Emergency* is the scene Emergency: the rooms shown come from results of their own
(`Results::update_emergency`), with the legend and the value under the pointer in the emergency scale.
*Lighting data* has a form for a route (name, width, points, its values and what is missing), *Open area*
among the inputs of a room with what its floor keeps, *High-risk task area* in the form of a task area, and
for a luminaire what it gives in emergency operation and the *Emergency unit*; *Lighting results* lists
routes, open areas and high-risk task areas below the rooms, as the report table does, and the sheet of a
room says in its notes what it keeps. The emergency light of the catalog states 250 lm; the example has
emergency units in every second panel of the office (300 lm) and in the downlights of the corridor (150 lm),
the office as an open area and a route from the office through its door and along the corridor to the
entrance (1 lx and 40 : 1 kept, a luminaire at its door, its bends and its exit). Its luminaires are devices
of their rooms now (`+OF1-EA1` …) and its ids are synced like those of the other examples: without a named
device and with structure rows without ids it failed the tests of all examples that only the full run has.

**Differs from the plan.**
- A luminaire of the usual lighting counts in emergency operation when it has an emergency unit; the plan had
  only the emergency flux of parts. Without it a converted panel, the common case in offices, could not be
  planned.
- The scene Emergency is a switch of the view (*Lighting › Emergency*), not an entry of a list of scenes: the
  list comes with the daylight scenes of commit 14.
- A route is checked on the edges of its middle band too, not only on its centre line.
- Routes are not drawn in 3D and not on the sheet of a room; the sheet has notes for an open area and for
  high-risk task areas.
- "Too far from a luminaire" is tested at the exit, at bends and at doors of the route; signs, first-aid
  points and fire-fighting equipment are not in the model and are not tested.

**Not in this commit.** The duration of the emergency lighting, the time until it is on, and batteries are
not planned. An escape route is not drawn on the installation plan. The 16 further languages of the new texts
wait for the last stage, as the other commits' do.

#### Commit 14: Daylight factor
Glazing data of windows and roof windows with `set_glazing`, `lighting/daylight` with the overcast sky, the scene
Daylight factor with average, median and the share of the room above a target, the target per use. Tests: a point
under the open sky has 100 %, a rectangular opening under an even sky against the closed form of its
configuration factor, a roof window and a wall window of the reference cases
([decision 3](#decisions-for-the-maintainer)), a darker glazing lowers every value by its factor.

**As built.** `lighting::daylight` has the sky (`Sky::Overcast`, the CIE overcast sky, three times as bright
at the zenith as at the horizon, and `Sky::Even` for the tests), scaled so that a plane under the open sky
gets 100: every value of the scene is the daylight factor in percent. Below the horizon a point sees the
ground, which reflects 0.2 of what the sky gives it. A window (`scene::Window`: four corners, the normal into
the room, what passes, whether it looks at the sky) is cut into cells, finer where the point is close (a cell
at most 0.35 of its distance, down to 20 mm) and along the horizon of the point; each cell gives its
configuration factor times the brightness of the sky in its direction, if the point sees it past the
furniture. The surfaces of the room get the same light as the first light of the radiosity of commit 6,
scaled per window so that what lands is what comes in; the rounds, the partial results and the map are those
of the artificial light. The windows are in every scene now: glass reflects 0.1 instead of what its wall
does, so the rooms are a little darker under the luminaires too.

What passes a window is the light transmittance of its glass (0.7 without a value) less the share of its
frame (0.3) and the dirt on the glass of the room (0.9, `RoomLighting.glass_dirt`). Glass and frame come from
the technical data of the part of the window (`Light transmittance: 80 %`, `Frame share: 20 %`) or are typed
for the window: `Enclosure.glazings` for windows in walls, `RoofWindow.transmittance` and `.frame` for roof
windows; `daylight::set_glazing` writes both. `daylight::panes` finds the windows of a room: those in its
outer walls (a window in a wall behind which another room of the same level lies is no window to the sky)
and the roof windows above it.

A room asks for the daylight factor of its use (`Use.daylight`: 2 % where people work, 1.5 % living, 1 %
bedroom, none elsewhere) or for a typed one (`RoomLighting.daylight`), and has it when half of its working
plane reaches it (`Calculation.median`, `daylight::share_above`, `daylight::meets`). The scenes are a kind
now (`scene::Kind`: normal, emergency, daylight factor, each with its unit, its scale and its way to write a
value; `Calculation.kind`, `isolines::DAYLIGHT` 0.2 to 20 %), and `Show.scene` of the plan drawing replaces
the emergency flag. *Lighting › Daylight factor* shows the rooms by day from results of their own
(`Results::update_daylight`); *Lighting data* has the daylight factor and the dirt on the glass among the
inputs of a room, its daylight figures and its windows with glass and frame; *Lighting results*, the report
table and the notes of the sheet of a room have a row for every room that asks for a daylight factor.
Commands: `calculate_daylight`, `set_glazing`, `daylight_factor` and `glass_dirt` of `set_room_lighting`,
the windows in `list_lighting`; the check `daylight` warns for a room with a typed daylight factor that has
no window to the sky or does not reach it. The example got bands of windows (3 × 2.4 × 1.7 m in the office,
3.0 × 1.7 m in the meeting room): half of the working planes has 2.4 % and 3.3 %.

**Differs from the plan.**
- The reference cases of CIE 171 are not compared: their numbers were not at hand. The tests hold the cells
  of a window against the closed form of the configuration factor under an even sky (to 1e-9) and, for the
  overcast sky, against an independent sum over the directions a point looks in (a wall window, a flat roof
  window and one in a slope, on the working plane, on the floor, on the ceiling and on a wall; within 1 %),
  the sky against its closed forms (100 on a plane under it, 39.6 on a wall) and what lands in the room
  against what comes in through the windows.
- The scenes are still switches of the view (*Emergency*, *Daylight factor*), each putting the other back,
  not a list.
- A use that asks for daylight makes a row in the report, but the check only warns for a typed daylight
  factor: the values of the uses are guide values.

**Not in this commit.** The wall a window sits in has no thickness, and nothing outside shades: other
buildings, the own roof and the ground they shade come with commit 15. The glass lets the same share through
at every angle. The daylight factors of the uses are commonly published guide values, not read from EN 17037
or a workplace rule. A window in an inner wall of a room is ignored. The 16 further languages wait for the
last stage.

#### Commit 15: Daylight from outside in, and both lights together
The other buildings of the plot and the own roof as what hides and reflects the sky; the scene "Normal with
daylight" at a typed illuminance outside; in the results, per room, the daylight factor against a target derived
from a typed median illuminance outside (from commit 18 on taken from the weather file when there is one). Tests:
a wall in front of a window against the closed form, the sum of both scenes, a room without windows has zero.

**As built.** `lighting::outside` holds what stands around a room by day. `surroundings` makes faces
(`scene::Shade`: corners, the normal they look along, a reflectance of 0.3) of the plot in the room's own
coordinates: the outer walls of every room (none where another room of the level lies behind it, the fronts
of rooms in a row reaching over the wall between them, up to the ceiling a roof cuts), the tops of the rooms
nothing stands on and the faces of the roofs with their overhangs, the room's own building included; and the
height of the ground below the floor. `Outside` gives every face the light at its middle, from the sky and
the ground it sees, and the ground a map of cells of 2 m within 20 m with what the faces leave it of the
sky and send back to it; both are scaled so that a face and a ground nothing shades have their closed forms.
A line of sight through a window ends at the sky, at a face or on the ground (`Outside::beyond`). Only the
faces a window can look at are kept, so a room nothing stands before is calculated as in commit 14.

The opening of a window is deep (`scene::Window.depth`): as deep as the outer walls of its room are thick
(`RoomLighting.reveal`, 300 mm; the walls of a room are drawn 10 mm thin, so the thickness is an input of
its own), a roof window as deep as its roof. A point sees the part of the window that lies before the outer
end of the opening, cut exactly; the reveals are dark. Where a cell of the window sees something else at a
corner than at its middle, it is cut in four, up to four times, so the edge of a building is followed. What
comes in through a window (`daylight::entering`) is summed over the directions at places of the opening, and
the first light of the surfaces is scaled to it as before.

The plot has its daylight (`Layout.daylight`: `outside`, the illuminance under the open, overcast sky the
rooms are shown at with their luminaires, 10 000 lx; `median`, what half of the daylight hours of a year
reach). With a median, a room whose use asks for daylight asks for the daylight factor that gives 300 lx at
it (`daylight::of_place`, `daylight::target`); the report says so with the target ("2.2 % on half of the
working plane: 300 lx at 13900 lx outside"). The scene *With daylight* (`Kind::WithDaylight`, lx, the scale
of the artificial light) is no calculation of its own: `result::with_daylight` adds the daylight factors of a
room, taken at the illuminance outside, to its result under the luminaires, point by point and patch by
patch. `Both` of the session keeps the sums and makes one anew when a result or the illuminance outside
changes; *Lighting › With daylight* shows them. *Lighting data* has the thickness of the outer walls among
the inputs of a room and, with nothing picked, the daylight of the plot. Commands: `set_daylight`,
`calculate_with_daylight`, `wall_thickness` of `set_room_lighting`; `calculate_daylight` says where the
target comes from (`required_by`) and whether something stands before the windows (`shaded`). The example
has 13 900 lx as its median (2.2 %); its office got a window in its side wall, since 300 mm of wall take a
fifth of the daylight: half of the working planes has 3.1 % and 2.5 %.

**Differs from the plan.**
- The thickness of the walls was not in the plan of this commit; without it a wall before a window would
  have been the only thing that hides the sky, and the daylight factors of commit 14 were too high.
- The scene with both lights has no glare rating and no values of the task areas: those are of the
  luminaires alone.
- The results list no row for the scene with both lights; `calculate_with_daylight` gives its figures.

**Not in this commit.** Trees, buildings beyond the plot and the land around it. The faces outside reflect
0.3 whatever they are made of, and light is reflected between them once only (a face takes what the faces it
sees would have unshaded). The reveals of a window send no light on. The median illuminance outside is typed;
commit 18 takes it from the weather file. The 16 further languages wait for the last stage.

### Stage 3: sun, skies, a year of weather, glare from windows, blinds

#### Commit 16: Sun and skies at a moment
`lighting/sun` and `lighting/sky` with the standard skies, the time zone, the sun as a beam in `daylight` with
the glass passing less at flat angles, the scene "Daylight at a moment" with date, time and sky in the ribbon,
the slider for the time of day, patches of sunlight in 2D and 3D, hours of sun of a room on a day, `sun_position`,
the check for a missing place. Tests: the sun at noon on the equator at an equinox, its height at both solstices
for a known latitude, sunrise due east at an equinox, north of the plot turns the patches; the luminance of each
sky summed over the dome against its closed form (overcast) and against the diffuse light it was made for; a
patch of sunlight on the floor against the geometry of window and sun; a point in the open at noon against the
light of sun plus sky.

**As built.** `lighting::sun` places the sun: the day of the year, the equation of time and the declination
(the series of NOAA's "General Solar Position Calculations"), the height and the direction at a place and a
clock time, sunrise and sunset (the upper edge at the horizon with refraction, 90.833°). The place is the
latitude and the longitude of the reference point of the plot (`sun::place`), its north turns the sun into
the axes of a room (`sun::in_room`). The clocks run in the time zone of the longitude (15° an hour) unless
one is typed, summer time counted in. `lighting::sky` holds the skies: clear, partly cloudy and overcast
(`Weather`), the CIE standard general skies 12 and 7 and the traditional overcast sky as distributions of
luminance, scaled so that the dome gives the diffuse illuminance of the IES daylight availability for the
height of the sun (`sky::Standard`); the sun gives its beam after the extinction of the same source.
`daylight::Sky` got the variant `At(Standard)` and takes a direction: where the sky is uneven a cell of a
window is split when its corners differ by more than a quarter. The sun is no part of the sky: it is a beam
(`sun::shines`: through the opening as deep as the wall, past the faces outside, times the glass), added to
the points of the grid at 4 × 4 places of a cell, to the patches of the room as first light (scaled to what
enters through each window, `daylight::sun_entering`) and to the unshaded ground and faces outside. Glass
passes less at flat angles (`daylight::at_angle`: a single pane by Fresnel, relative to the light straight
through). The plot has its moment (`Daylight.moment`: month, day, hour, zone, sky; 21 March at noon under a
clear sky), the scene is `Kind::Moment` (lx, a scale of its own to 50 000 lx, `isolines::MOMENT`), the
patches of sunlight on floor and walls are part of the result (`Calculation.sunlit`, `sun::patches`) and
drawn as outlines on the plan and in 3D. *Lighting › At a moment* shows the scene from results of their own
(`Results::update_moment`), *Lighting › Moment* is a menu with month, day, a slider for the time, the sky
and the time zone, and says where the sun stands and when it rises and sets; it writes when a field is let
go. *Lighting data* has the figures of the room picked with its hours of sun (`sun::hours`: the sun at the
middle of the inner side of a window, in steps of five minutes); the sheet of a room has a note once the
moment was set (`report::moment_notes`). Commands: the moment in `set_daylight`, `sun_position`,
`calculate_daylight_at_moment`; the check `daylight` warns for a moment without a place. The example
stands in Berlin with the office to the south, shown on 21 March at 10:00 under a clear sky: 7100 lx on
average in the office with six patches of sunlight, 460 lx in the meeting room on the north side.

**Differs from the plan.**
- The date is a month and a day as two numbers, not a date field: the catalog has no names of months.
- The slider writes when it is let go; the map follows then, not while it is dragged.
- The patches are outlined as the windows cast them on the floor and the walls of the room as a box:
  furniture and the corners of a room that is no rectangle do not cut the outline (the values of the grid
  are shaded by both).
- The hours of sun are those of the middle of the inner side of each window, not of the working plane.

**Not in this commit.** The constants of the IES daylight availability are taken from a paper that quotes
them (the handbook itself was not at hand), the partly cloudy sky is CIE type 7 by choice, and the air mass
is 1 / sin h; the turbidity of a place is not asked for. The glass is one pane whatever the window has.
The year of the moment is not asked for (a year of 365 days). Blinds come with commit 17, the weather of a
year with commit 18, the glare of the windows with commit 19. The 16 further languages wait for the last
stage.

#### Commit 17: Blinds
`shade` on windows and roof windows with `set_shade` and presets, `lighting/shade`, blinds drawn in the view and
set in the right pane, used by the scenes of daylight (the daylight factor stays without blinds, as it is
defined). Tests: a fabric lowers every value by what it passes, and its openings still pass a sunbeam; slats
below their cut-off angle pass the sun, above it none; flat open slats against the closed form of two parallel
strips; closed slats pass only what they scatter; a blind half lowered shades the upper half of the window.

**As built.** The model has `Blind` (`BlindKind::Fabric` with transmittance and openness, `BlindKind::Slats`
with width, distance, tilt and reflectance; `lowered` 0 to 1 from the upper edge), kept by the room for the
windows in its walls (`Enclosure.blinds`, by the item of the window) and by a roof window itself
(`RoofWindow.blind`). `lighting::blind` holds what a blind does to light (`Screen::passed`: the share that
goes straight on and the shares scattered up and down, by the slope of the light across the slats) and the
blinds of the project (`set`, `remove`, `of_window`, `checked`, `PRESETS`: screen fabric, translucent roller
blind, blackout blind, venetian blind of 25 mm, louvre blind of 80 mm). Slats are two flat strips: light
between them passes straight (the share `1 − w·|sin β + cos β·slope| / s`), what lands on a slat is
reflected diffusely and exchanged between the two slats that face each other (view factors by crossed
strings, `blind::views`; the radiosity of the pair solved in closed form), and leaves through the inner
opening up (from the tops) or down (from the undersides). A fabric passes its openness straight and
scatters the rest of its transmittance, half up and half down. In `daylight` the covered part of a window
(`Window.screen`) passes the sky and the sun by the straight share and is a source of its own for the
scattered light: what lands on it from the dome and the sun is gathered once per window (`daylight::glow`),
and a point above it gets the upward share, a point below the downward one, each spread as a diffuse
half-space would. `entering` and `sun_entering` count all a blind passes, so the first light on the room's
patches still sums to what comes in. `sun::shines` is the beam times the straight share, `sun::patches`
end at the lower edge of a blind that lets no sun through. Only the scene of a moment has blinds
(`daylight::windows(prj, room, blinds)`); they are part of its key, and the result names the covered parts
(`Calculation.blinds`), drawn as a line along the window on the plan and as a hatched quad in 3D. Command
`set_blind` (a window by id or every window of a room to the sky; preset, kind, values, `lowered`,
`remove`), the blind of each window in `list_lighting`. *Lighting data* has the section *Blinds* with a
choice of common blinds and the values per window (written when a field is let go), *Lighting › Blinds* a
menu for all windows of the room picked. The sheet of a room notes at how many of its windows blinds are
lowered. The office of the example has venetian blinds half lowered at its three windows to the south.

**Differs from the plan.**
- The module and the command are `blind` and `set_blind`, not `shade` and `set_shade`: `scene::Shade`
  already is a face outside that shades.
- One command sets and removes a blind; the values are fields of the blind, not a part of the project.
- A blind lies in the inner side of its window whatever side of the glass it is on: what it absorbs and
  gives off as heat, and the glass behind an outer blind, are not told apart.
- The hours of sun, the daylight factor and "With daylight" are those of the windows without blinds.

**Not in this commit.** The common blinds are typical values typed here, not those of products or of a
standard. Slats are flat, diffuse and opaque (no curved, perforated or specular ones); light that passes
between them is not bent, and a fabric scatters evenly whatever the angle. The rule that lowers a blind
over the year comes with commit 18, the glare a blind takes away with commit 19. The 16 further languages
wait for the last stage.

#### Commit 18: A year of weather
The EPW reader and `Layout.weather` with `set_weather` and a tool of the command line that takes the file, the
Perez sky and its luminous efficacy in `lighting/sky`, `lighting/year` with daylight coefficients and the rule
of the blinds, `calculate_daylight_year`, the hours of use per use, the scene Year with the maps (daylight
autonomy, hours of sun), `ToolPane::LightingYear` (`ToolPane::ALL` 46), the yearly rows of the results and the
report. A job with progress, partial results by month and Cancel; its result is kept by input hash and survives
changes to the luminaires. Tests: a weather file written for the test (none from a third party in the
repository; the example builds a year from the clear sky and a pattern of clouds); a point in the open reaches
exactly the share of hours the file itself gives; the sum of the Perez sky over the dome is the diffuse light of
the hour; one hour through the coefficients equals the same hour calculated directly (commit 16); the blind rule
lowers the hours too bright. Measured: the year of a room of 20 and of 200 m², native and in the browser, and
what the cache has to hold.

**As built.** The model has `WeatherYear` (`Layout.weather`: place, latitude, longitude, time zone and the
8760 hours as a file of five bytes each – the radiation of the sun on a plane that faces it and of the sky on
a plane under it, W/m², and the dew point) and `RoomLighting.blinds_fixed`. `lighting::weather` reads an EPW
file (`read_epw`: the place of its first line, the hours of its data lines whatever their year, a leap day
left out, a number the file does not know as no radiation), makes a year up of the clear, partly cloudy and overcast skies of `sky`
in a fixed order of days (`synthetic`), sums a year (`summary`: hours of sunshine above 120 W/m², global
radiation on the ground, the EN 17037 median of the diffuse illuminance over the 4380 brightest hours) and
sets it (`set_weather`, which writes that median as the median illuminance outside of the plot).
`lighting::perez` is the sky of an hour: the all-weather model of Perez with its clearness and brightness and
the luminous efficacies of the sun and of the sky; its tables are typed from the sources of the Radiance
programs `gendaymtx` and `gendaylit`, with the limits those keep. `lighting::dome` cuts the
sky into the 145 patches of Tregenza. `lighting::year` calculates a room once for each patch (`Sky::Patch`:
that patch alone shines, the ground with what it gets of it) and keeps two sets of coefficients per point:
the sky seen straight through the windows, from one traversal with fine cells (`daylight::sky_seen`), and the
rest – ground, what stands outside, what the blinds scatter and what the room reflects
(`daylight::beside_the_sky_in`, `first_light_in`, the radiosity of the room with its rows worked out once:
`Radiosity::connect`, `relight`, `gather`). An hour is the sum over the patches with the radiance of the
Perez sky in them (four directions a patch, scaled so that the sky gives the diffuse illuminance of the hour),
the sun exact at the points (`daylight::sun_share`) and spread over its patch for what the room sends on,
through the glass at the angle of the sun (`glass_for_sun`, on the share that comes straight from the sky).
`Year` holds the daylight autonomy (on average and the share of the plane with at least half), the shares of
the hours of use too dark (below 100 lx), useful and too bright (above 3000 lx), the hours of sun on average
and at the point with the most, the hours with the blinds as set, the mean illuminance of each of the 8760
hours and two maps of the scene kinds `Autonomy` (percent) and `SunHours` (hours). The hours of use follow
the use (`year::times`: offices 8 to 18 o'clock on five days, classrooms 8 to 16, sales 9 to 20 on six,
kitchens and dwellings on seven). `year::Run` does the work in steps – one for the room, one per patch and
state of the blinds, one for the hours – with a key of all that goes in (`Run::key`). The session keeps the
years (`Years`): a job beside the window with its progress and Cancel where there are threads, a step with
each frame in the browser, kept by key, so a change to the luminaires costs nothing. Commands `set_weather`
(the text of a file, a made-up year, remove) and `calculate_daylight_year`, `blinds_fixed` on
`set_room_lighting`, the tool `import_weather` of the command line. In the editor: the group *Year* of the tab
with the scenes *Daylight autonomy* and *Hours of sun*, the menu *Weather* and the pane *Daylight over the
year* (`ToolPane::LightingYear`): the weather of the plot, the rooms with their figures, and every hour of
the year of the room picked as a picture of 365 × 24 cells. The example has a year made up for Berlin.

**Differs from the plan.**
- The Perez sky is a module of its own (`lighting::perez`), and the scene kinds are two, `Autonomy` and
  `SunHours`, not one scene Year: each is a map with its own unit and legend.
- The job reports its progress by patch of the sky; there are no partial results by month, as a year is put
  together from the patches only at its end.
- The rule of the blinds: as set in the hours of use with more than 120 W/m² of direct sun and the sun on a
  point of the working plane through the bare windows, raised otherwise – or as set all year. It lowers the
  hours of sun on the desks, not "the hours too bright": no threshold of illuminance is typed.
- The hours of sun are those of the bare windows, whatever the blinds.
- The EN 17037 median of the weather replaces what was typed as the median illuminance outside when a year is
  set with `set_weather`; the example keeps its typed median, as its year is made up.
- The report has no rows of the year: a year is too slow to be calculated while a report is made, and
  nothing of it is stored in the project. `calculate_daylight_year` and the pane give the figures.
- `ToolPane::ALL` is 47.

**Measured** (release build, a desktop with the other cores busy): the year of the meeting room of the example
(20 m², 48 points, 470 surfaces, one window) 3.5 s, of the office (72 m², 60 points, 1181 surfaces, four
windows, with and without blinds: 290 patches) 25 s, of the corridor without a window 1.4 s. Nearly all of it
is the patches of the sky; the 8760 hours take under a second. A year holds 8760 means, two maps and, while
it is calculated, 2 × 145 coefficients a point and state of the blinds: some hundred kilobytes a room. In the
browser a patch of the office holds the window for a frame of a few hundred milliseconds; not measured there.

**Not in this commit.** One traversal for all patches of the sky – each line through a window noted with the
patch, the cell of the ground or the face it ends at – and one solve of the room per point instead of one
per patch would bring the office down to a few seconds; today the room is traversed once per patch. The
spectrum, the turbidity of a place beyond what its file holds, snow on the ground and the shading of trees
through the year are not modelled. The glare over the year comes with commit 19, the 16 further languages
with the last stage.

#### Commit 19: Glare from windows
`lighting/window_glare`, daylight glare probability and its class at the seats for the scene "Daylight at a
moment" (map "Glare"), over the year the share of the hours of use above the threshold per seat, in the results,
the year pane and the report; blinds lower it. Tests: one window and one seat calculated by hand in the test, a
seat that turns its back to the window, the sun in the field of view is intolerable, a lowered blind takes the
class down, the yearly share of a seat against a count over the hours of a small weather file.

**As built.** `lighting::window_glare` rates the daylight glare probability of Wienold and Christoffersen at the
seats of `glare::seats` – the observers, or the assumed seats looking along both axes both ways – and the worst
direction of view of each counts. Its constants are those of `evalglare` 3.06, the program of Radiance their
author keeps (`5.87e-5 · Ev + 0.092 · log10(1 + Σ L²ω / (Ev^1.87 P²)) + 0.159`, at most 1; Guth's position index
above the line of sight, Iwata's below, at most 16; the correction for little light left out, as it is by
default there). The classes are those of Wienold 2009: imperceptible up to 0.35, perceptible up to 0.40,
disturbing up to 0.45, intolerable above. The glare sources are the pieces of the windows seen from the eyes –
cut to at most 0.005 sr, each as bright as what lies behind it (sky, ground, outside surfaces) through the glass
and the blind, plus what the blind scatters (`daylight::window_pieces`) – and the sun where it is seen, as a
disc of 0.27° radius. Ev is what the windows, the sun and the reflected light of the room (`Radiosity::facing`)
give the eyes, as new. A calculation of a moment carries it (`Calculation::window_glare`); a moment scene now
keeps the observers of its room.

Over the year the eyes of the seats join the points of the working plane under the 145 patches of the sky
(`daylight::sky_seen_at`, `beside_the_sky_at`, `Radiosity::gather_at`), so the light at the eyes of every hour
comes from the same sum as that of the plane, with the blinds of that hour. The probability of an hour is the
simplified one of the same paper, `6.22e-5 · Ev + 0.184`, or – where the sun is seen through the windows from
the eyes – the full one with the sun as its only glare source, whichever is larger (`window_glare::of_hour`).
`Year::glare` gives each seat the share of its hours of use above 0.40. Shown: the figures of the moment and
of the year of a room and of an observer in *Lighting data*, a column *Glare* in the pane of the year, the
probability below each observer (and at the assumed seats) in the lighting view at the moment, a note on the
sheet of the room in the report, and `glare` in the answers of `calculate_daylight_at_moment` and
`calculate_daylight_year`.

**Differs from the plan.**
- No map *Glare* over the working plane: the glare is a matter of eyes that look somewhere, so it is rated at
  the seats, as the UGR of the luminaires is; the lighting view writes it at them.
- The year uses the simplified probability, which holds only while no sun is seen; where the sun is seen the
  full one with the sun alone. The pieces of the windows of a sky of an hour are not glare sources of their
  own over the year: their share is in Ev, as the simplified form takes it.
- The share over the year counts the worst direction of each seat in every hour, as the moment does.
- The report has no rows of the year (as with commit 18); the moment has a note.

**Measured** (release build): the moment of the office of the example (four observers) 0.4 s with the glare,
of the meeting room (nine assumed seats) 0.2 s; the year of the office 12.5 s, of the meeting room 5.8 s. At
the moment (21 March, 10:00, clear, blinds half down) the worst desk of the office has DGP 0.31,
imperceptible; over the year the worst desk has disturbing glare in 4 % of the hours of use, the assumed seat
of the meeting room nearest its window and looking at it in 16 %. A test counts the hours of a desk hour by
hour from the sky of each hour: 231 against 229 from the patches.

**Not in this commit.** The correction of `evalglare` for little light at the eyes, glare from specular
reflections, a probability that holds the view outside as worth something, and the choice of a direction of
view by a person who turns away from the window; the 16 further languages with the last stage.

Order and dependencies: 1 to 4 need no view; 13 needs only 4 and 5; 12 and 14 need 6 and are better after 11;
16 needs 14; 17 needs 16; 18 needs 16 and 17; 19 needs 12 (seats) and 18.

## Decided (2026-12-06)

1. **Centre view: a view of its own** (`Pane::LightingView`), with levels side by side and colours in 3D, not a
   layer on the installation-plan page. It costs commit 7 and the room drawing without a page.
7. **Furniture, glare, emergency lighting and daylight are part of 6.5.** The item grows from L to XL.
8. **Daylight in full:** the daylight factor, then sun, clear skies, a year of weather, glare from windows and
   blinds (stage 3).
16. **One pull request, one commit per step.** The stages are where it could be cut into three pull requests
    without rework, should the review ask for it.
17. **Against `master`, not `develop`:** the branch starts from `master` and the pull request goes into it.
18. **The full tests wait for the last stage.** Until then a commit is tested with the crates it touches. The
    rules that only the full run checks (catalogs, glyphs, conventions, layers, the samples) can break unnoticed
    in between and are repaired at the end.

## Decisions for the maintainer

2. **Requirements table.** EN 12464-1 is a paid standard. Recommended: a short list of commonly published values
   (office 500 lx and UGR 19, corridor 100 lx, …), every value editable per room, the standard named, not
   reproduced.
3. **Reference of the done-when.** Recommended: closed forms as the gate in CI, plus the analytical cases of
   CIE 171:2006 for artificial light and daylight (paid report, no official errata, Table 19 known wrong;
   **Assumption**: its daylight cases cover roof and wall openings with and without glazing). A DIALux run of the
   example recorded once in the pull request as a comparison; the reporter of #278 could run it.
4. **Verdict as a check.** The checks run after every edit, so the check reads inputs only and the verdict
   ("310 lx of 500") is in the pane and the report. If commit 6 shows a quick calculation fits the speed budget,
   the check gives the verdict too. Emergency lighting is direct light only and gives its verdict as a check from
   the start.
5. **Hand-over format.** STF carries luminaire positions and is made for this hand-over; IFC is the newer way but
   neither tool takes luminaires from it reliably. Recommended: STF first.
6. **Photometry embedded in the part** (recommended, as the 3D model) or only an attachment on the server, which
   would leave a project without its data when the server is away.
9. **Values of emergency lighting.** EN 1838 is a paid standard with a newer edition; which edition's values ship
   as defaults has to be read from the standard, not from memory. Recommended as with decision 2: commonly
   published values (1 lx on the centre line of a route, 0.5 lx in open areas, 40 : 1) as editable data rows.
10. **Furniture as boxes** (recommended) or with the 3D models of parts. Boxes are enough for shadows and keep
    the reflected light fast; a part's model can give its box.
11. **Seats for glare.** Recommended: assumed seats on a grid when none is placed, so every room has a value
    without work; placed seats replace them. The alternative, the table method per luminaire in a standard room,
    rates the product, not the room.
12. **Sky of an hour of weather.** Recommended: the Perez all-weather model, the one the common daylight tools
    use, so results can be compared with them. Its table of coefficients comes from a published paper and has to
    be typed from the source, not from memory.
13. **Weather files.** Recommended: the user picks an EPW file (free ones exist for most places, among them from
    the PVGIS service of the European Commission); none is shipped, because their licences differ. The reduced
    year is kept in the project so that it opens elsewhere with the same results.
14. **Blinds over the year.** Recommended: all blinds of a room move together, lowered while the sun reaches the
    working plane, which doubles the cost of the year instead of multiplying it per window. Alternative: blinds
    only as set by hand, which makes the year say too much glare and too much light.
15. **Measure of glare from windows.** Recommended: the daylight glare probability, which the daylight standard
    (EN 17037) uses, in full for a moment and in its simple form over the year. Its constants come from the
    published papers and have to be typed from the source. The values of the thresholds are data rows like the
    other requirements.

## Risks

- **One large pull request:** it lives for months beside `master`. The shell tables, the catalogs and the
  conventions lists (`legacy_writes.txt`, `panes_on_app.txt`, counts of `ALL`) are where it will meet other work;
  weekly merges keep the conflicts small. With the full tests only at the end ([decided 18](#decided-2026-12-06))
  the last stage carries the repairs of all three, and a cut at a stage border needs the full run first. The review is by commit; the description says what each one tested.
- **Browser:** without worker threads the calculation blocks the page; commit 6 measures and limits it, commit 11
  again. The year (commit 18) may be too slow there before 1.6 and is then offered on the desktop only, with a
  message in the web editor.
- **Furniture and speed:** every visibility test meets every box; the grid over the room and a coarser mesh for
  reflected light keep it bounded, measured in commit 11 before glare and daylight build on it.
- **The year and memory:** one channel per patch of the sky multiplies the memory of the reflected light by the
  number of sky patches, twice with blinds; commit 18 measures it and coarsens the sky or the mesh if needed.
- **Rooms today:** right angles only, walls without thickness; sloped ceilings are calculated flat at the room
  height until a later step. Without wall thickness a window has no reveal, so daylight and sun near windows come
  out a little high until 6.20, which changes the scene builder and nothing else.
- **Glare outside its range:** UGR is defined for a range of luminous areas; small spots and large luminous
  ceilings are "not rated" rather than wrong numbers. Glare from windows is calculated from diffuse surfaces:
  a reflection of the sun on a desk or a façade opposite is not found.
- **References for stage 3** are thinner than for artificial light: sun and skies have closed forms, the year
  and the glare are checked against themselves (an hour through the coefficients against the same hour directly)
  and by hand. A comparison with a daylight tool on the example, recorded once, is the outside check.
- **Standards:** the required values of four paid standards are data the user can change; the software names the
  standards and does not claim conformity.
- **Files of manufacturers and weather files** vary (broken headers, both IES versions, absolute photometry of
  LED luminaires, missing hours): the readers are tolerant and tested with written cases; real files are tried by
  hand, not committed.
- **Speed tests:** the checks and the report declare their reads; the 1,000-page benchmark has no rooms to slow.

## Later

Mirror-like reflections, fixed shading parts of a façade (overhangs, fins), light control that follows daylight
and its energy over the year, the supply of emergency luminaires (battery times, central systems), safety signs
and their viewing distances, free aiming and tilt of spots, sloped ceilings, light through open doors, exterior
lighting, positions read back from DIALux or Relux, the map as a layer of the installation-plan pages, a demo on
the website, results cache (2.11), jobs in a worker in the browser (1.6), requirements as rule-set files (6.3).
