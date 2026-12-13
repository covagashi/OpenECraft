# Changelog

The notable changes of each OpenECraft release. The section of a version is the text of
its GitHub release ([docs/releasing.md](docs/releasing.md)).

## [0.1.6] - 2026-12-13

- **Batches for scripts and agents:** the tool `batch` of the command line, the MCP server,
  the editor's MCP server and its AI assistant runs commands one after another as one change
  (`--steps '[{"command": "set_page", "args": {"page": "1", "description": "Power"}}, …]'`): one undo step, and
  the analysis, the report pages that follow the project and the files of a project folder
  are brought up to date once, after the last command, instead of after every one. When a
  command fails, the whole batch is taken back and the error names the step. Its steps
  are commands of the plugins, not tools of the session such as `undo` or `save_project`;
  allowing a batch in the editor allows the commands in it, not every later batch.
- **Light distributions of luminaires:** a part takes the light distribution its
  manufacturer publishes (EULUMDAT `.ldt`, IESNA LM-63 `.ies`) in the tab *Graphics*
  of the part editor and shows it as a polar diagram with its luminous flux. It is
  stored with the part in the project and on the parts server, which also takes such
  files as attachments of their own kind; the generic lamps of the catalog have one.
- **Lighting of rooms, the inputs:** a room has a use (office, corridor, living room,
  …) with the illuminance it asks for, a working plane, reflectances and a
  maintenance factor; a luminaire on the ceiling can hang below it and turn. They are
  set and listed from the command line, the MCP server and the Plugins tab
  (`list_lighting`, `list_lighting_uses`, `set_room_lighting`, `set_luminaire`,
  `set_part_photometry`, and `import_photometry` for an LDT or IES file). Once a room
  is set up, the check *Lighting: rooms and luminaires* names luminaires without a
  light distribution or outside their room.
- **Lighting of rooms, the calculation:** `calculate_lighting` gives the maintained
  illuminance on the working plane of a room – on average, at the darkest and at the
  brightest point – with its uniformity, whether the room reaches what its use asks
  for, the power per area and, if asked, the value at every point of the grid. The
  light of each luminaire is calculated point by point from its light distribution,
  walls shade it. The light that ceiling, walls and floor send on is calculated too,
  patch by patch, and an inner wall keeps it on its side; the result names the
  illuminance of the walls and of the ceiling as well.
- **Lighting, an area of its own:** *Tools › Lighting* opens the workspace *Lighting*
  with its own tab. The lighting view shows the rooms of a level with their luminaires
  and the illuminance on the working plane as bands of colour, isolines and values,
  with a legend and the value under the pointer. A luminaire on the ceiling is dragged
  to its new place and the map follows; the rooms are calculated in the background,
  the earlier result staying until the new one is there. The pane *Lighting data*
  holds the use, the required values and the reflectances of the room picked or the
  place, suspension and turn of the luminaire; *Lighting results* lists the rooms with
  what is required and reached. `set_luminaire` also moves a luminaire (`x`, `z`).
- **Lighting, all levels and 3D:** *Lighting › Level › All levels* shows the levels of
  the project beside each other, each under its name. *Lighting › 3D* shows the rooms
  in 3D with the illuminance of their ceilings, walls and floors in the colours of the
  same legend; the view orbits, pans and zooms like the layout space, a click picks a
  room or a luminaire and the pointer reads the surface under it. The bands of colour
  on the map follow the light between the points of the calculation instead of the
  squares around them.
- **Lighting, a field of luminaires:** with a room picked, the pane *Lighting data*
  offers the luminaires for the ceiling, and *Arrange* (also in the tab *Lighting*)
  puts the smallest regular field of the chosen one that reaches the required
  illuminance on the ceiling, in one undo step; the luminaires that hang there make way
  for it or stay and count. The number is found by calculating fields of rows and
  columns, not from a table. `estimate_luminaires` gives such a field with what the
  room gets from it and changes nothing, `arrange_luminaires` places it.
- **Lighting, report and example:** the report *Lighting of the rooms (illuminance)*
  lists every room with what it asks for, the average and the smallest illuminance, the
  uniformity, its luminaires, luminous flux and power and whether it reaches what it
  asks for; it can be a report page. The export *Lighting report* writes a sheet per
  room, as PDF pages or below each other as SVG: the floor plan with the map, its values
  and its legend, the results, the basis of the calculation, the luminaires with their
  parts and the note that it is a planning aid (`lighting_report_pdf`,
  `lighting_report`, option `room`). The example project *19 · Office lighting* shows
  an office floor whose rooms reach what their uses ask for, and the document
  *Lighting calculation* describes the area.
- **Lighting, hand-over to DIALux and Relux:** the exports *Rooms and luminaires for
  DIALux and Relux* write the rooms and their luminaires for another lighting program:
  as an STF file (`lighting_stf`, option `room`) with the outline, height, working
  plane, doors and windows of every room, its luminaires at their places and a section
  per kind of luminaire (manufacturer, order number, size, power, luminous flux), and
  as IFC 2x3 (`lighting_ifc`) with the buildings, a storey per level, a space per room
  with the illuminance it asks for and the luminaires with their type. The files name
  no light distribution, and they have not been opened in DIALux evo or ReluxDesktop
  yet.
- **Lighting, furniture and task areas:** a room takes furniture for the lighting
  calculation: desks, shelves, partitions and machines as boxes that shade the light
  and reflect it (*Lighting › Furniture*); the cabinets that stand in a room count
  without being drawn again. A task area (*Lighting › Task area*) is a rectangle where
  the light is calculated on its own: it has to reach the illuminance and uniformity of
  its use, the band of 500 mm around it the next lower step. On a piece of furniture it
  lies on its top and moves with it. Both are drawn in the lighting view, from above and
  in 3D, picked, dragged and set in *Lighting data*; *Lighting results*, the report and
  the sheet of a room list the task areas with what they ask for and reach. From the
  command line: `add_furniture`, `set_furniture`, `delete_furniture`, `add_task_area`,
  `set_task_area`, `delete_task_area`. The example *Office lighting* is furnished.
- **Lighting, glare:** the lighting calculation rates the glare of the luminaires with the
  unified glare rating (UGR): at observers (*Lighting › Observer*: a place, the height of
  the eyes, a direction of view) or, in a room without any, at assumed seats on a grid,
  which *Lighting › Glare* shows. The rating of a room is that of its worst seat and has
  to keep to the limit of its use (an office 19, a corridor 28) or to a limit typed for
  the room; a room above it does not reach what it asks for. Luminaires hidden by
  furniture do not glare; a room whose luminaires have no light distribution or a
  luminous area outside 0.005 to 1.5 m², or that is lit by way of the ceiling, is named
  as not rated. The lighting view draws the observers with their rating, *Lighting
  data*, *Lighting results*, the report (column *UGR*) and the sheet of a room have it.
  From the command line: `add_observer`, `set_observer`, `delete_observer`,
  `set_room_lighting --ugr_limit`, and `calculate_lighting` gives the rating. The
  panels of the example *Office lighting* got a low-glare cover, an observer sits at
  every desk, and its meeting room does with four panels.
- **Lighting, emergency lighting:** the lighting calculation knows the rooms in emergency
  operation, with only the luminaires that shine when the mains fail: a part says so in
  its technical data (`Emergency luminous flux: 250 lm` or `10 %`, the emergency light of
  the catalog has it), or a luminaire gets an *Emergency unit* in *Lighting data*.
  *Lighting › Escape route* adds a route to the level of the room picked; its points are
  dragged in the lighting view, a double click adds one. A route has to keep 1 lx on its
  centre line and half of it on its middle band, its brightest point at most 40 times
  its darkest, with an emergency luminaire within 2 m of its exit, its bends and the
  doors it passes; a room marked *Open area* 0.5 lx on its floor, a *High-risk task
  area* a tenth of its illuminance, at least 15 lx. *Lighting › Emergency* shows the
  rooms in emergency operation on a scale of its own, *Lighting results* and the report
  list routes, open areas and high-risk task areas, and the new check *Emergency
  lighting* names what does not reach its values. The values are commonly published
  ones: a planning aid, not a verification according to a standard. From the command
  line: `add_escape_route`, `set_escape_route`, `delete_escape_route`,
  `calculate_emergency_lighting`, `set_room_lighting --open_area`, `--high_risk` of the
  task areas and `set_luminaire --emergency`. The example *Office lighting* got
  emergency units, an open area and an escape route to its entrance.
- **Lighting, daylight factor:** the lighting calculation knows the rooms by day: the
  daylight factor on the working plane, the light an overcast sky gives through the
  windows in the outer walls and the roof windows, in percent of the light outside,
  with the light the surfaces of the room reflect and the shade of the furniture. A
  window lets through what its glass does (0.7, or `Light transmittance` in the
  technical data of its part, or a value typed in *Lighting data*) less its frame
  (0.3, `Frame share`) and the dirt on the glass. A room asks for the daylight factor
  of its use (2 % where people work) or for one typed among its inputs and has it when
  half of its working plane reaches it. *Lighting › Daylight factor* shows the rooms by
  day on a scale of its own, *Lighting results* and the report list the daylight of
  the rooms that ask for one, and the new check *Daylight* names a room with a typed
  daylight factor it does not reach. Glass reflects less than its wall under the
  luminaires too. The values asked for are commonly published guide values: a planning
  aid, not a verification according to a standard. From the command line:
  `calculate_daylight`, `set_glazing`, `set_room_lighting --daylight_factor` and
  `--glass_dirt`. The example *Office lighting* got bands of windows that give its
  office and its meeting room their daylight.
- **Lighting, daylight from outside in:** by day the buildings of the plot stand around
  a room: the outer walls and tops of the other rooms and the roofs with their
  overhangs hide the sky, send back part of their light and shade the ground. The
  opening of a window is as deep as the outer walls of its room are thick (*Outer
  walls* in *Lighting data*, 300 mm, `set_room_lighting --wall_thickness`; a roof window
  as deep as its roof), which hides part of the sky from the points beside it: the
  daylight factors are lower than before. With nothing picked, *Lighting data* holds
  the daylight of the plot. With its *Median illuminance outside* – what half of the
  daylight hours of a year reach at the place – a room whose use asks for daylight asks
  for the daylight factor that gives 300 lx at it. *Lighting › With daylight* shows the
  rooms with their luminaires and the daylight together at the *Illuminance outside* of
  the plot (10 000 lx under an overcast sky). From the command line: `set_daylight`,
  `calculate_with_daylight`. The office of the example *Office lighting* got a window
  in its side wall and the example a median illuminance outside of 13 900 lx.
- **Lighting, sun and skies at a moment:** *Lighting › At a moment* shows the rooms by
  day at one moment, in lux: under the sun where it stands on that day at that time,
  and under a clear, a partly cloudy or an overcast sky. The sun shines through the
  windows as a beam; the patches of sunlight on floors and walls are outlined on the
  plan and in 3D, shaded by the sides of the openings, the buildings and the roofs of
  the plot, and glass lets less light through the flatter it comes in. *Lighting ›
  Moment* sets the month, the day, the time with a slider through the day, the sky and
  the time zone, and says how high the sun stands and when it rises and sets. The
  place is the latitude, the longitude and the north of the reference point of the
  plot. *Lighting data* says of the room picked what it has at the moment and for how
  many hours of the day the sun shines into it; the report of a room has a note of it.
  The check *Daylight* warns when a moment is set and the plot has no place. From the
  command line: `set_daylight --month --day --time --sky --zone`, `sun_position`,
  `calculate_daylight_at_moment`. The example *Office lighting* stands in Berlin with
  the windows of its office to the south, shown on a clear morning in March.
- **Lighting, blinds:** a window that looks to the sky can have a blind for the daylight
  at a moment: a fabric with its transmittance and the share that is openings, or
  slats with their width, distance, tilt and reflectance, lowered from the upper edge
  of the window as far as it is. The part a blind covers lets the sun and the sky
  through only as the blind does – between flat slats of 25 mm at 20 mm the sun passes
  below 39° – and scatters the rest of what it passes up and down into the room; the
  patches of sunlight end where a blind that lets no sun through begins. *Lighting
  data* lists the windows of the room picked under *Blinds* with common blinds to
  choose and their values, *Lighting › Blinds* sets them for all windows of the room,
  and the blinds that are lowered are drawn on the plan and in 3D. The daylight factor
  is calculated without blinds. From the command line: `set_blind`. The office of the
  example *Office lighting* has venetian blinds half lowered at its windows to the
  south.
- **Lighting, a year of weather:** the daylight of the rooms over a year. *Lighting ›
  Weather* reads a weather file (EPW) of the place or makes a year up of typical days,
  and the rooms are calculated for every hour of it: the sky of each hour by the
  all-weather model of Perez, the room once for each of 145 patches of the sky.
  *Lighting › Daylight autonomy* shows at each point of the working planes the share of
  the hours of use in which the daylight alone reaches the required illuminance,
  *Lighting › Hours of sun* the hours of the year the sun shines on it. The pane
  *Daylight over the year* lists the rooms with their daylight autonomy, their hours
  too dark (below 100 lx) and too bright (above 3000 lx), their hours of sun and the
  hours their blinds are down, and shows every hour of the year of the room picked. The
  blinds of a room are as set in the hours in which the sun shines on its working
  plane and raised in the others, or stay as set all year; the hours of use follow the
  use of the room. A year is calculated in the background and kept until the room by
  day or the weather change. From the command line: `import_weather`, `set_weather`,
  `calculate_daylight_year`. The example *Office lighting* has a year of typical days.
- **Lighting, glare from the windows:** the daylight glare probability (DGP) at the
  observers of a room, or at assumed seats, for the daylight at a moment – from the light
  at the eyes and the windows, the blinds and the sun seen from there – with its class,
  imperceptible, perceptible, disturbing or intolerable, in *Lighting data*, in the
  lighting view below each observer and on the sheet of the room in the report. Over a
  year of weather each seat gets the share of its hours of use with disturbing glare, in
  the pane *Daylight over the year* and in *Lighting data*. Lowered blinds lower it. From
  the command line: `glare` in the answers of `calculate_daylight_at_moment` and
  `calculate_daylight_year`.
- **Export profiles:** an export can be kept with its settings for one target as a profile of the project: the export, the language, its parameters and the characters the target accepts in names, such as PLC tags of at most 24 characters for STEP 7. File › Export lists the profiles of the project; `export` takes `profile`, and `set_export_profile`, `list_export_profiles` and `remove_export_profile` keep them. The PLC exports write their tags in the characters of the profile and list the names they changed.
- **Foreign keys:** a project remembers the ID another system (EPLAN, an ERP, a PLC exchange format) gave each of its objects, so that a later import can find the object again. The command line and MCP list, set and remove them (`list_foreign_keys`, `set_foreign_key`, `remove_foreign_key`), every change can be undone, and the check *Foreign keys* lists keys whose object was deleted.
- **Import into the open project:** `import_into` (command line and MCP) reads a file of another system, such as a device list as CSV, into the open project. It matches each record by its foreign key, else by the device tag, lists what would be added and changed (old and new value) and what cannot be matched for sure, and changes nothing until it is run with `dry_run` false; then the whole import is one undo step and the new devices remember their ID. Plugins can add such imports (`Registry::merger`, request `merge`).
- **Import preview in the editor:** File › Import › *Import into open project* reads a file of another system, such as a device list, and shows row by row what it would add and change, with old and new values and the rows that cannot be matched for sure. New and changed rows are ticked; only the ticked ones are imported, as one step that can be undone. The preview is made again when the project changes while it is open. `import_into` takes `only` with the device tags to import.
- **Import schemes:** a file of another system whose columns have other names, such as an ERP list with *Kennzeichen* and *Materialnr*, is read with an import scheme of the project: which column holds the device tag, the ID and each field, each with a conversion (such as adding a `-` in front or upper case), and what happens to a device of that system the file no longer names (leave it, list it, or propose to delete it; a deletion is done only when its row is ticked). The import preview chooses and edits schemes and shows which columns were found; `import_into` takes `scheme`, and `set_import_scheme`, `list_import_schemes` and `remove_import_scheme` keep them.
- **ERP/PLM and AutomationML imports with foreign IDs:** an AutomationML file of the PLC hardware opens in the import preview first and shows the stations, bus systems and modules it adds or changes, then *Import all* makes it one undo step; each module remembers its AutomationML ID, so a card whose device tag changed here is found again instead of added twice (`import_automationml` takes `dry_run`). The ERP, PDM and PLM import answers with the same rows (`rows`) and remembers the document numbers of the pages as foreign keys, so a page renamed or moved since is still found by its number.
- **Stable IDs in exchange files:** every new project gets an ID of its own, and the objects of a project keep the same GUID in exchange files, also when they are renamed. The new export *Device list (CSV)* writes the devices with these IDs, so a list edited elsewhere comes back through the device list import and changes the right devices; a device deleted since is reported. The AutomationML export gives each module the GUID of its device, and an import finds a renamed card by it.
- **Settings levels:** a setting now comes from the program default, the company, the
  workstation, the user or the project, and the most specific level wins. The first one
  is the warning per line for moved devices (*Settings › Wire crossings*): it shows the level its
  value comes from, *Reset to level above* removes the project's value and *Use as my
  default* keeps it as the default for every project on this computer that has no value
  of its own. Commands: `list_settings`,
  `get_setting`, `set_setting`, `reset_setting` and `set_setting_level`; the company file
  is named by `OPENECRAFT_COMPANY_SETTINGS`. Projects saved before keep their warning
  setting ([#600](https://github.com/nilres/OpenECraft/issues/600)).
- **Readable tags on mounting pages:** the tags of the devices on a mounting page are
  printed without the location of the enclosure (`-ADI1` for `+1E62-ADI1`), at least
  2 mm high on paper. A tag that still does not fit the width of its device, such as
  those of a row of 15 mm modules at 1:10, is replaced by a number on the device, and
  a legend beside the views lists the numbers (the numbers of neighbouring devices
  take turns on three heights). The layout view of the editor is unchanged
  ([#343](https://github.com/nilres/OpenECraft/issues/343)).
- **Links of parts and catalogs:** a part has a list of links to the manufacturer's
  pages and files besides its datasheet (new tab *Links* of the part editor): product
  page, manual, certificate, drawing, 3D model, EPLAN data (EDZ), device description
  (GSD, ESI), download page. The files stay on the manufacturer's site and are always
  current; the part details, the data portal and the parts server's web page open them
  in the browser. Catalogs of the parts server have links too (the manufacturer's
  download pages), edited in the parts manager and on the web page. The bundled
  catalogs link their parts to the manufacturer's product pages. Links are exchanged as
  the CSV column `Links`, BMEcat documents and EPLAN's external documents (#393).
- **Second page:** *View › Second page on the right*, *Second page below* and *Second
  page in new window* (also in the menu of a page tab) show a second page of the project
  beside the page or on another monitor, with its own page tabs, zoom and selection. The
  page clicked last is the one the ribbon, the keys and the properties work on; the
  other one marks the symbols of the devices selected in it, so the coil on one page
  shows its contacts on the other. Copy on one page, paste on the other. *Freeze page*
  (the pin beside the page tabs) keeps a page where it is: cross references and jumps
  from the navigators then open their target in the second page (#397).
- **Wires into the cable ducts in the 3D view:** where wires laid side by side along
  the mounting plate ran higher than routed (several from one row of connection points,
  or two on one terminal) while the way down to a cable duct moved nearer to it, a
  wire came down through the edge of the duct's cover instead of through its slots.
  Each lane is now checked as far as it runs with the lanes before and after it, and
  the cover of a duct is in the way like what is above it. A duct too full for its
  wires draws their rows closer together inside it instead of stacking them out through
  the cover; its fill tells that it is over-full.
- **EPLAN project export import (.epj):** *File › Import › Import project of another program…*
  (in the editor also *File › Open*) and `import_project` read a project export of EPLAN as a
  project of its own: its schematic pages in order, each on the sheet of its form and scale,
  with the devices drawn with the symbols the export defines, the drawn lines, circles and
  texts, and the automatic wires. Devices are tagged by their designation, with the `=` and
  `+` texts of the structure box they lie in. The page structure is not imported, as the
  export does not link its numbers to the structure texts: the same tag under the same page
  structure is one device (its first function the main function, the others auxiliary), a
  tag reused under another structure is left untagged and counted.
  One broken page does not stop the import; what is left out is named (#403).
- **Highlight device:** selecting a device highlights all its functions on every page:
  select a contactor coil and its auxiliary contacts are drawn highlighted wherever they
  are, also on the pages opened afterwards. Selecting another device moves the
  highlight; selecting it in the panel layout, the 3D view, the bill of materials or the
  PLC overview does too. *View › Highlight device* switches it off and on (#422).
- **Cross references of PLC cards (#424):** PLC inputs and outputs refer to the main
  function of their card (a PLC box or black box with the same tag, such as an own
  symbol of the whole card) and that main function lists them in its tag block, as a
  main function lists its contacts; the references are links to their pages and are
  also in `list_cross_references`. Points of a card without such a symbol refer to
  nothing, as before.
- **Function texts of PLC inputs and outputs (#424):** the PLC inputs and outputs of the
  library show their function text, which they did not draw before. It is in their tag
  block, left of an upright point, placed like that of the other symbols: clear of the
  neighbouring symbols, dragged by hand, and with *Property placement* in the properties
  for further texts such as the symbolic address. The card tag and the address stay in
  their fields where they were. A symbol that writes the device tag in a field of its
  own no longer repeats it in its tag block.
- **Replacing a placed symbol (#424):** `update_symbol` with `symbol` draws a placed
  symbol with another symbol of the library, for example a PLC input of the library
  with one of your own. Its device tag, designation (PLC address, terminal number),
  function text, connection point designations, placed properties and parts stay, and
  the wires at its connection points follow those of the new symbol in their order;
  connection points it does not have leave their wires open. A library symbol keeps
  the scale of the old one. A function definition that does not fit the new symbol is
  cleared. Potentials, interruption points, junctions and graphics are only exchanged
  with their own kind; device boxes and symbols whose library symbol is missing are
  not exchanged. In the editor the command is in the *Plugin commands* pane.
- **Wire list (panel routing) shows every wire number**
  ([#465](https://github.com/nilres/OpenECraft/issues/465)): the connections not routed
  (device not placed, no way into the other enclosure) kept an empty *Wire no.* column.
- **Closing a pane's window closes its panes:** the close button of a window opened
  with *Open in new window* put its panes (the symbol editor, say) back into the main
  window as tabs. They now close, like with the close buttons of their tabs; the page
  still goes back into the main window (#469).
- **The editor asks before it upgrades an older project:** opening a project of an older file format (File › Open, recent projects, the project database, a project window, the vault, a project folder or split project) asks first; Cancel keeps the open project as it was. On the desktop, Upgrade keeps the original as `<file>.format<N>.bak` (a project folder or split project as a copy of its folder; `<file>.format<N>.<k>.bak` when that name holds another original) and opens the project; if the original cannot be kept, the project is not opened. An archive or a vault file stays as it is, and in the web editor the question says when saving writes over the original. At start-up, the recovery copy of the last session asks the same before it stays attached to a file or folder of an older format. The project database tells when a project file cannot be read ([#512](https://github.com/nilres/OpenECraft/issues/512)).
- **Several views on a model view page:** a model view page now holds several views of
  the enclosure side by side at one scale, such as a front view with its overall
  dimensions and an isometric view on one A3 sheet, so the printed documentation shows
  the built panel. Each view looks from the front, the rear, the left or right side, the
  top or isometrically, shows the doors closed or leaves them out, can dimension the
  overall width and height and can be placed at a point of the page. The page takes its
  scale from the page properties (or fits the views), and *Whole line-up* draws the
  enclosures bayed with the enclosure beside it. Commands: `set_model_view` and
  `set_page --lineup` ([#535](https://github.com/nilres/OpenECraft/issues/535)).
- **Reference drawings:** the DXF or DWG of another trade – the architect's floor plan,
  the HVAC layout – lies faintly under a page or a building level (*Insert › Reference
  drawing…*), linked to its file and kept as an embedded copy, placed by its origin at
  the page's scale; its layers are shown, hidden and printed on their own. The editor
  notes when the file changed, *Reload* reads the new revision and keeps the placement.
  The DXF / DWG export writes a page in the coordinates of its reference drawing for the
  other trade (option `reference`, with the drawing itself: `with_reference`); the
  command line and MCP server have `add_reference_drawing`, `reload_reference_drawings`
  and the commands of the Sheets plugin (#562).
- **Thick wires beside cable ducts in the 3D view:** where a wire from a terminal just
  beside a cable duct had no room for its ferrule and its bend before the duct, the
  corner behind the ferrule was moved on through the duct's slotted wall into the duct,
  and the wire stood up there through the wires laid along that wall. That corner now
  moves on only where it also keeps out of the inside and the slotted walls of the
  cable ducts; otherwise its bend is tightened
  ([#584](https://github.com/nilres/OpenECraft/issues/584)).
- **Project maintenance:** `compress_project` lists and, with `dry_run` false, removes in
  one undo step what the project no longer uses (parts nothing names, unused structure
  identifiers, translations, property arrangements and unknown property values); what a
  revision shows stays. `remove_resolved_state` drops accepted check messages no finding
  matches any more, and `reorganize_project` rewrites a project folder in the current
  layout after keeping a copy beside it. The editor offers the first two under Project
  data › Project maintenance ([#600](https://github.com/nilres/OpenECraft/issues/600)).
- **Fixed:** removing the unused parts of the project (Parts, and `compress_project`)
  kept only the parts of devices and removed those of enclosures, mounting rails, ducts,
  cable glands and cables; it now keeps every part the project names.
- **Numbers that are not finite are refused:** a value of a number or quantity property that is no finite number (`NaN`, `inf`, a number too large) is refused, and so are such bounds of a property; the text offsets (`dx`, `dy`) of `place_property`, `arrange_symbol_text` and `edit_property_schemes` must lie between -1,000,000 and 1,000,000 mm
  ([#602](https://github.com/nilres/OpenECraft/issues/602)).
- **Simulation, manufacturing and grid commands as one undo step each:** the commands that set simulation scenarios, motions, the PLC program and its options and the one that generates a meter cabinet project are each one named undo step that keeps the ids of what they change. `grid_operators`, `grid_requirements`, `export_grid_profiles`, `module_fill`, `plan_meter_cabinet`, `cnc_program`, `copper_bar_program` and `export_enclosure_configuration` are offered as reads that change nothing. A number too large to be kept (such as `1e39`) is refused with "is too large" in the answers of the meter cabinet wizard (also of `new_project`) and in the number parameters with a range, such as the start of `place_copper_bar`; a tool size of `set_cnc_machine` that is no finite number (`NaN`, `inf`) is refused, and in production feedback and enclosure configurations such a value is not taken as a number. `generate_meter_cabinet` refuses to replace an open project whose objects repeat an id and says to repair it first (Verify project, `check_project_data` with `repair`)
  ([#606](https://github.com/nilres/OpenECraft/issues/606)).
- **Changes of other programs found more reliably** ([#609](https://github.com/nilres/OpenECraft/issues/609)):
  a split project (`.oecp`) now also notices an edit of the same size made in the same
  time step as its own save, and a linked file whose target changed or is gone; its
  saves write into the target of a linked file instead of replacing the link. Its stamps
  of an older version are compared once at the first save, and an older version reading
  the stamps of this one compares every file instead of trusting them. A project folder
  records BLAKE3 hashes in `journal/folded.json` beside the SHA-256 ones, so an older
  version still sees only the files really changed, and keeps links when it saves;
  reading a project writes nothing into its folder.
- **Function definitions for user symbols:** a user symbol, or a copy of a built-in one, now offers every device function definition (fuse, circuit breaker, main switch, contactor coil, motor, …) in its properties instead of only the generic function, a user contact symbol every contact; the one picked says what the symbol does, so a user fuse switches in the simulation (#639).
- **Symbol editor resizes:** the drawing area takes all the room the window gives it
  instead of staying small, and the boundary between it and the Properties column can be
  dragged (the width is remembered). The zoom to fit a symbol uses the size of the
  drawing area.
- **Project folders open faster the second time** ([#658](https://github.com/nilres/OpenECraft/issues/658)):
  after opening a project folder to edit it, or writing it whole (`save_project` of the
  command line, a conversion in place), the published builds (built with a build ID) keep
  the project they read in `.cache/` inside the folder. The next open takes the project
  from there when no file changed since, instead of reading and converting every file; a
  file changed by git, another program, another user or an edit in the editor, a cache of
  another version or build, a copied or damaged cache are all noticed, and the files are
  read as before. A change made in the editor does not update the cache yet, so the first
  open after a change reads the files and keeps them again. An older format and a tool
  that only reads a folder (a comparison, a project template, a subproject, a conversion
  into another file) keep no cache. The cache can always be deleted, is ignored by git
  (`.cache/` holds a `.gitignore` of its own; no tracked file is changed for it), keeps a
  file per user, so users of a folder on a share do not write over each other's, removes
  the files of other users not written for 30 days, and never goes into an archive or
  backup. *Help › About OpenECraft* shows
  the build of the program (the commit for the published builds).
- **Parts search index:** a project folder keeps a search index of its parts in `.cache/parts-index.json`, written when its parts are first searched (also by `parts_search`, which otherwise changes nothing); it is rebuilt when missing or damaged, and only new or changed part files are read again. The `parts_search` of the command line and MCP without a parts server (or with `--local`) and the text filter of the project's parts in the parts pane use it, with the same hits. `.cache/` ignores itself in git (its own `.gitignore`).
- **Check for part numbers that differ only in case:** the new check `part_number_case` warns about part numbers of the project such as `SIE.3RT2015` and `Sie.3rt2015`.
- **Standards in order:** a project lists its standards in order (`set_standards --order
  "acme, nfpa"`), and its plot frames, 3D macros, page templates and plot style table are
  looked up in the first standard that has their key, down to General; a kind can have a
  list of its own. `copy_library_item` and `remove_library_item` put items into a standard
  of the list or take them out, `pin_library_item` keeps an item with a standard of its
  list whatever stands in front of it, `resolve_library_item` shows where an item comes
  from and `list_standards` shows the lists, the pins and how many items each standard
  holds. An item a standard shadows is not edited in the project, an import of company
  forms or page templates leaves such items out and names them, and a change of the list
  that would leave pages without their plot frame is refused, naming the pages. Comparing
  two projects shows a difference of their standards, which can be taken over. A new check
  lists the used plot frames taken from a standard further down the list than the first
  that has their kind. A project without a list is General alone and behaves as before;
  one whose standards hold items is written in file format 9, which older versions
  refuse; a shared project changes to it only while no one else has it open.
- **Copy pages and objects between projects:** *Home › Copy to project* copies the selection of the page, or the current page without one, into another project open in a window of its own (the selection onto the page shown in that project's window, where it was on its own page); right click on a page in the page list › *Copy to project* copies that page; a page dragged from the page list onto the window of another project, where that window lies on top, is copied there. The copies get new IDs and are drawn in the target's standard: its own symbols, parts, plot frames, title blocks, report schemes and layers of the same name are used, only what it lacks comes along; device, strip, plug and cable tags taken in the target get the next free ones, the same for all copied pages, and the note names the one that changed or counts them; wires keep only their fixed numbers, the others stay empty until *Number wires* is run in the target; content of project options stays in its option, a PLC card joins no other station of the same name in the target (its station comes along with its bus system and controller), and the property definitions the copies use come along; the source stays as it is. Not for pages of the panel layout and of buildings, and no drag while the page list is grouped by structure. The command line copies pages from another project file with `copy_pages_from_project`.
- **Verify › Repair and Insert subproject:** *Repair* now gives reference drawings that share an ID new ones (before, it reported them renumbered and left them); inserting a subproject gives its reference drawings new IDs and counts the cables named on connection definitions among its tags, so that none of them takes a tag of the project.
- **Project creation, opening and copying (F01.5):** a project file or folder dropped onto
  a window replaces the project of that window (after the questions about unsaved changes
  and an older format; the file of another program an importer reads too). In the browser
  only files can be dropped and *Save* downloads a dropped project again; on Linux dropping
  needs X11 or XWayland until the window library supports it under Wayland (start the
  program with `WAYLAND_DISPLAY` unset, the Flatpak with `flatpak run --nosocket=wayland
  --socket=x11 io.github.nilres.OpenECraft`). *File › Copy project…* saves a copy under
  another name holding the whole project, the project without reports, the header data
  only or the header data with the interactive pages; the project database copies the
  selected projects into a folder with the same choice, and `copy_project` does both on
  the command line. The copy of a project folder keeps its models (an entire copy its
  history too); the copy of an archive is dated the day of the copy and its comment says
  whose copy it is. Files and folders named after a project (*Save as*, exports, the
  vault, subprojects, new project folders and copies) are now named after it with `_`
  only in place of the characters file systems refuse and of `;`
  (`\ / : * ? " < > | ;`), without dots or spaces at the start or end: `Line 1 (A&B)` is
  saved as `Line 1 (A&B).oec`, no longer as `Line_1__A_B_.oec`, and a dot in a name is no
  extension (`Line 4.2` becomes `Line 4.2.oecproj`). A name given to a copy on the command
  line is refused with a list of such characters. The recent projects show the day they
  were last opened and how they are stored, and can be pinned to the top of the list. A
  project started from a template asks for its creator and date (filled with the
  template's creator, otherwise the user's name, and today; left blank, the template's
  creator and today), and the templates used lately come first; `new_project` takes
  `--creator` and `--date` (#696).
- **View back and forward:** *View › History › View back* (`Alt+Left`) returns the page
  editor to the view before the last fit, jump to another page, found item or cross
  reference, or before the last zoom or pan (one step for every pause);
  *View forward* (`Alt+Right`) goes the other way. Going back to a view of another page
  shows that page again. After a frozen page sent a jump to the second page, they step
  through the views of the second page until another page pane is worked in. The last
  50 views are kept while the project is open; they are not saved and not undone
  ([#740](https://github.com/nilres/OpenECraft/issues/740)).
- **Text fields keep their editing keys:** while a text field has the keyboard, the
  keys it edits with (`Ctrl+Delete`, `Ctrl+Backspace`, `Alt` or `Ctrl` with an arrow,
  `Home` or `End`) stay with it, whatever command they are bound to: `Ctrl+Delete` no
  longer runs *Delete completely* on the selected devices there.
- **Device tags by place:** new devices can get their tag from where they are placed, e.g.
  `-Q09.2B` for a breaker on page 9, column 2, row B (*Devices › Device tags…*, commands
  `device_tags` and `next_device_tag`). The format can differ per identifying letter, can pad
  the page with zeros (`{page:2}`), and a second device in the same place gets `.2`; contacts
  keep the tag of their device, and moving a device never renames it. Existing projects keep
  their letters and counter until the format is switched on.
- **Counters of automatic numbers:** the numbers given to new devices and cables are counted in
  the project, so a deleted device's number is not given again unless *Fill the gaps of deleted
  devices* is chosen; undo takes a number back, and every tag given automatically is marked in
  the history. Device numbering formats accept a least width too (`{page:2}`).
- **Designation side of a connection point:** a symbol of your own can name the side its connection point designations are tried on first (symbol editor, *Designation side*; command `set_pin_designation_side`), so 1, 3, 5 and 7 of a four-pole breaker stay in one row. The side turns and mirrors with the symbol, a side chosen on a placed symbol comes first, and other texts or wires in the way still push a designation aside (#744).
- **Breakers, RCBOs and switches for distribution boards:** the IEC symbol library has a
  4-pole thermal-magnetic circuit breaker, RCBOs 1P+N, 2P, 3P+N and 4P (the switched
  neutral drawn without the breaker cross, its pins N / N'), 4-pole disconnectors and
  switch-disconnectors (also lockable) and rotary operated switch-disconnectors with 1 to 4
  poles. An RCBO is the residual current device of its own circuit in the circuit lists,
  the inspection report and the distribution board overview.
- **Swiss terminals and socket outlets:** a symbol set *CH (Switzerland)* draws the
  terminal, the PE and N terminals and the terminal with four connection points with a
  square outline; they work like the IEC terminals in terminal strips, numbering and
  reports. The generic catalog has the Swiss socket outlets of SN 441011 (types 13, 23,
  15 and 25, flush-mounted) and the service outlets T13 and T23 for the mounting rail,
  on the generic socket outlet symbols (#747).
- **Sector shape:** *Insert › Graphics › Sector* draws the pie of a circle from its
  centre, start point and end point, closed by the two radii. It can be filled, its
  grips move the start and the end, its radius and angle are typed in its properties
  (arcs take a typed radius too), and it looks the same on screen and in the PDF, SVG
  and DXF export (filled as triangles in DXF). A sector is stored as an arc: versions
  before this one show it as its arc and turn it into an arc for good when they save.
  Shapes now keep fields of newer versions when they are saved (#768).
- **Mirrored arcs:** arcs in a macro placed mirrored now run the mirrored way round;
  they were drawn on the wrong side before (#768).
- **Part details no longer push their window off the screen:** long values, accessory
  descriptions and file names in the details of a part (data portal, EPLAN Data Portal,
  part selection), in the file list of the part editor's Data portal tab and in the
  files of a part in the parts manager wrap or are shortened, so the window keeps its
  size and its close button stays on the screen; the buttons beside a file stay in the
  row. The part selection is bounded to the screen like the floating panes
  ([#774](https://github.com/nilres/OpenECraft/issues/774)).
- **Protected pages, functions and devices:** the command `set_protection` protects a page,
  a function or a device. A change to a protected page or function, or deleting it, is taken
  back with the reason; a protected device keeps its parts and its functions. A protection
  set by an automatic change never lifts one you set yourself.
- **Property validation:** a value outside the bounds of its property or not matching its
  pattern is refused with the limit it breaks, in the properties panel, the command line
  and MCP; a property can be protected (*Read only*: only imports, scripts and plugins
  change it; *Locked*: nothing does) in its definition (roadmap 2.36).
- **Undo after a new section:** undoing *New section* (or anything else that removed the page on screen) from the ribbon no longer crashes the editor; the page shown moves to the last page that is left.
- **Connection point designations on terminals:** the *Connection points* field of the
  properties is shown for terminals too, so their clamps can be named `a`, `b`, `c`,
  `d` as in other tools; the designations are drawn at the ends of the terminal's
  leads like those of contacts (#796).
- **Wiring and mounting workbench:** the current wire or item, its details and its buttons are written in the text sizes of the other panes instead of extra large print.
- **Short circuits in the simulation:** a path without resistance between two potentials of different voltage, or across a power supply or a transformer, is told as a short circuit with the devices that make it (a push button between two phases, a contact from +24V to 0V, a device with a fault), and these devices are shown in magenta while it lasts; the command line lists them in the state of `simulate` (#812).
- **Names of turned potentials:** the name of a potential symbol turned on its side now starts beside the symbol and runs away from it instead of being centred across its triangle and conductor; other centred texts above or below a symbol do the same (#818).
- **Interruption points incoming or outgoing in a chain:** with the cross references of
  interruption points running from page to page (chain), a point can be made incoming or
  outgoing whatever its arrow (*Direction in a chain* in its properties, or the property
  `function.interruption_direction` from the command line), so rows drawn with every arrow
  pointing in the direction of the flow refer only to the point they continue at.
- **Potential through protective devices:** the wire after a circuit breaker, fuse, residual current device, motor protection switch, overload relay, main switch or main contacts takes the potential before it (L1 stays L1), with its wire colour and cross-section, when it has no potential of its own; a function definition can switch this off or on (*Potential continues through the poles*, `define_function pass_potential`), and values set by hand on such a branch are not reported as differing from the potential (#822).
- **Short tags take the page's structure on the command line:** a tag like `-F2` given to `place_symbol`, `place_part` or `update_symbol` is completed with the location and function of the page or of the structure box at the point (`+MP-F2` on a page at `+MP`), like an automatic tag, a device box's tag and a tag typed in the editor; two `-K1` on pages with different locations no longer merge into one device.
- **Colours of cable cores:** a wire that becomes a core of a cable keeps the colour of its potential when the cable names no colours for its cores, takes the colour of its core when it does (`BN`, `GNYE`, …) and the cross-section of its cable; the other wires of the same potential keep their own colour and cross-section. Before, all of them lost both.
- **A wire keeps its own colour and cross-section:** a value set on a wire wins for that wire. A value set on another wire applies only to the wires drawn joined to it or continued through interruption points. It no longer reaches wires of the same potential that start at another potential symbol, on the same page or on another page. Those wires take the potential's value. The wire lists and the other connection reports take a connection's values from the wires at its ends. The check reports a value that differs from the potential definition on every branch, not just the first one (#825).
- **Page names without a dot after the section:** the section properties set what stands between the section and the page number for all sections: `.` (`C.1`, as before), nothing (`C1`) or another character (`C-1`); the pages are renamed at once, and new, moved and renumbered pages keep the form. A top-level page whose name already starts with a section's prefix keeps its name when it moves into that section (`C3` into section C no longer gives `C.C3`). Command `set_section_separator` (#829).
- **Section of a report block:** a report block can name the section of its pages
  (*Section* in the report blocks window, `section` of `set_report_block`); without one
  its pages stay in the section of its first page. The pages of a block stay together:
  a first page moved into another section takes the others with it at the next
  *Generate*, and when fewer pages are needed the first page stays instead of the
  block falling back into the section it came from (#831).
- **Templates keep their revision and date:** a project saved as a template keeps the
  revision it started at (`0` in drawing sets that count 0, 1, 2) and its date. A new
  project from the template starts at that revision, dated today, and its first release
  takes that name; the template opened to be changed keeps its own date
  ([#832](https://github.com/nilres/OpenECraft/issues/832)).
- **Sum of the prices in the parts list:** the form or a scheme of the bill of materials switches the sum of the prices off (*Master data › Forms* › *Sum of the prices*, or `hide_sums` with `set_report_scheme`); a form sums the prices per currency in its total row together with its `totals` instead of adding a separate "Sum" row, also in the `report` command with a scheme. Totals add up values of different units and currencies apart and keep values not known as `+ ?` (#833).
- **Parts placed with your own symbol:** `place_part` takes as `variant` any symbol of the project, such as one imported from KiCad, whose connection points are those of a function of the part. A symbol that does not fit is refused with its connection points and those of the part, an unknown key with its name, instead of "Part … has no function with a symbol".
- **Part data in the bill of materials:** the form or a scheme of the bill of materials chooses further columns from the data of the parts (identifier, order number, supplier, note, weight, …), in *Master data › Forms* or with `set_report_scheme` by the field (`identifier`), its property key (`part.identifier`) or its name in any language (`Bestellnummer`); the standard form keeps its columns. `set_report_scheme` and `report` warn of column names the report does not have instead of dropping them silently (#845).
- **KiCad symbols keep their line styles:** dashed and coloured lines and coloured texts of a KiCad symbol library stay dashed and coloured when it is imported; line patterns the symbols do not have (dotted, dash dot) are drawn dashed and listed under the problems of `import_kicad_symbols`, whose result also names the scale it used (#859).
- **Report pages that follow the project in the history log:** the pages that report blocks add or remove after a
  change in the editor are now logged as `follow_report_blocks` within the undo step of that change. A change in the
  editor that cannot be made an undo step (it touches an object holding a value that is no number) is taken back and
  told, as on the command line, instead of being kept without a step
  ([#886](https://github.com/nilres/OpenECraft/issues/886)).
- **Wire colour codes of the project:** beside those of IEC 60757 a project can define
  its own codes, such as `LBU` light blue for the neutral and `DBU` dark blue for DC
  control circuits, each with a name and the colour it is drawn in (*Connections ›
  Potentials*, or `set_wire_color_code` / `delete_wire_color_code`). They are accepted
  wherever a wire colour is, also in two colours such as `WH/LBU`, and the wire lists and
  marking show them, so the two blues no longer both read BU (#889).
- **Device reference rules:** a main function lists its auxiliary contacts, and its
  contact image shows them, in the order of the device definition (the function
  templates of its parts), then by connection point designation, numeric ones first;
  so far they came in schematic order. *Show only the first cross reference to each
  representation type* shortens the lists to the first main function and device box. A
  function outside the plot frame is referred to by its page alone (`/3`). A function
  or a whole device can show its cross references automatically, never or always
  (property *Cross reference display*). Commands: `set_cross_references --first_only`,
  `set_properties` ([#937](https://github.com/nilres/OpenECraft/issues/937)).
- **Scoped check runs:** *Check part of the project* in the Messages pane checks the entire
  project again, and while the messages are of an earlier state (the check was cancelled or
  still runs) also this page, the selection or only the accepted messages, leaving the other
  messages as they were. The tool `check` (command line and MCP) takes the same scope
  (`pages`, `structure`, `device`, `ids`), `entire_project`, `completed_only` (lists the
  accepted messages of the scope no longer found as `resolved`) and a check `scheme` for this
  run only. A local check with an entry for some pages, such as *Readability of the pages*, is
  computed only for the pages of the scope; plugins give the entry with `check_pages` or
  `"pages": true` ([#938](https://github.com/nilres/OpenECraft/issues/938)).
- **Error codes and a log file for automation:** a command that fails names the kind of
  its error (`locked`, `name_conflict`, `not_found`, `refused`, `out_of_range`,
  `needs_upgrade`, `cancelled`, else `failed`): the command line ends with an exit status
  per kind, the MCP server gives the `code` in the structured content of the failed call,
  and plugins may send one with their error. `OPENECRAFT_LOG` writes failed commands and
  panics to a log file, `OPENECRAFT_TRACE` adds the traces of chosen modules
  ([#942](https://github.com/nilres/OpenECraft/issues/942)).
- **Workspace management:** a saved workspace has a description and *View › Workspaces ›
  Manage workspaces…* copies it, exports it alone, deletes it or overwrites it from a
  built-in workspace as a template. *Export workspaces…* writes the saved workspaces to
  a file that *Import workspaces…* adds on another computer, a name in use getting a
  number. The editor's command line runs `workspace_open` and `workspace_save` (the
  former ids `saved_workspaces` and `save_workspace` of shortcuts and ribbon
  customisations still work), and the command line and the MCP server work on
  workspace files: `list_workspaces`, `workspace_save`, `copy_workspace`,
  `delete_workspace`, `import_workspaces`, `export_workspaces` and `workspace_open`, which
  hands a workspace to the editor to open at its next start
  ([#946](https://github.com/nilres/OpenECraft/issues/946)).
- **Editor steering and previews for AI agents:** an agent working on the project open in
  the editor (its MCP server or the built-in *AI assistant*) can open a page by name, by
  device or by position (`open_page`), select items or a device there (`set_selection`) and
  get a page as SVG as its preview shows it (`preview`, also on the command line: in colour
  and the whole page by default, with options for black and white, centred on the
  selection, with the items of layers that are not printed and without cross references). *Home › Bring to front* and *Send to back* draw the selected
  symbols, texts, pictures and shapes over or under the others of their kind, also as the
  commands `bring_to_front` and `send_to_back` (#948).
- **Total weight of an enclosure:** the enclosure properties show the weight of the enclosure and everything mounted in it, in kg from the part data, with terminal strips counted per terminal as in the bill of materials, and list the parts without a weight and the items without a part (counted as 0 kg). It is worked out again when a part changes; the command `enclosure_weight` gives the same figure (#953).
- **Keyboard operation of the backstage, the trees and the dialogs:** every entry of File shows its access character, which opens it (alone, or with Alt); Up and Down move through the entries and Enter opens one. In the trees of the navigators `+` and `-` of the numeric keypad open and close the node clicked last and `*` opens everything below it (a node reached by Tab also answers Right and Left). Tab reaches the dialog in front and goes round its fields, Shift+Tab backwards; Ctrl+Tab switches the tabs of Settings, Format and Properties.
- **Plot frame column numbering and special texts:** a plot frame can start its columns again on every page, continue them over the pages of the project, or continue them over the pages of the same structure (*Column numbering*: the pages of `=A1` count on together and `=A2` starts at 1 again). Cross references, interruption point texts, wire numbers by page and column, device tags with `{column}`, the editor's status line and the properties panel name the column the strip shows. Title blocks and the texts of a frame drawing get the frame's special texts (`{frame}`, `{frame.paper}`, `{frame.columns}`, `{frame.column.first}` …), and the texts of a frame drawing fill the project and page placeholders and show the column and row they stand in (`{frame.column}`, `{frame.row}`).
- **Unattended runs over several projects:** the tool `run_script` of the command line and
  the MCP server runs the same steps, commands and tools such as `check`, `export` and
  `save_project`, on a list of project files or all projects of a folder, one after the
  other, each in a session of its own. The steps come as `--steps` or from a script file
  (`--script`, JSON); `{project}` in a value is the file name of the project without its
  extension. The answer has a
  result and a log for each project (`--output` also writes the logs as files); a failed
  project stops the run, or with `--on_error continue` the run goes on, and the command
  line ends with a non-zero exit status.
- **Readable project files:** the JSON files of a project folder and a split project are written with one property per line, indented by two spaces, a point and a list of numbers on one line, the ID of a record first and its name or tag second, whole numbers without `.0`, and values at their default left out, so moving a symbol or changing a value of a device is a one-line diff in git. The library files of a folder are written the same way; a single project file (`.oec`) keeps writing every value. Folders and split projects of earlier versions are read as before; the first save or commit of this version writes every file of them in the new form. Project folders, split projects and archives (`.oecz`, also those of a single project file) written by this version need this version.
- **Daily backup and a check on open for project folders:** a project folder `Name.oecproj` gets one backup of its project files a day, `backup.oecz` in the folder (left out of git, also by a `.gitignore` an older version wrote), taken before the first change of the day and replaced at the first change of a later day; the backup taken when another version (an upgrade or a step back) or the first version with backups changes the project is kept for seven days, and a folder larger than 1 GB gets none. Opening a project folder names a file that a git merge left with both versions in it or that is no valid JSON, and the folder keeps its backup then. When files changed since the app last wrote them (a merge, a pull), the editor runs the data check of `check_project_data` (ids, references) and warns of errors; the command line's `open_project`, a `save_project` that read such files in and a command run with `--project` list the files and answer with the same check, without writing anything ([#277](https://github.com/nilres/OpenECraft/issues/277)).
- **The server's answer instead of "Broken pipe":** when the parts server refused
  a large upload (a wrong or missing access token, or a body larger than it takes),
  the command line and the editor reported "connection failed: Broken pipe" instead of
  the server's message, because the server answered before the body was sent and the
  client went on writing it. Requests with a body of 64 KB and more now wait for the
  server's go-ahead (`Expect: 100-continue`), and the parts server and the project
  server refuse a body that is announced too large before reading it, so the user sees
  "missing or wrong access token" or the size limit.
- **Clashing client numbers resolved before a merge:** when two copies of a project folder or split project in git took the same client number before either pushed, the merge driver fails on the client file, names both computers and `resolve_client_clash` (command line and MCP; it runs the plugin command `renumber_working_copy`, which takes both sides as JSON). Run in a copy of one of the two branches after `git fetch`, it gives the local copy a new number and renumbers its objects and custom properties that were not pushed, with every reference to them (texts and property values stay as they are), and lists the ids that changed; then merge with `git pull --no-rebase`. Open editor and MCP sessions of a project folder stop saving under the number given up (not those of split projects). Limits: update every program on the computer first, run it with the computer record the copy was edited with, and other clones on the computer take a number of their own. A client file merged as text without the driver now names the command too. Pages added on two branches of a project folder no longer conflict in `project.json`.
- **Client numbers for copies of a project folder:** each computer that edits a project folder or split project takes a client number of its own (one of 1 to 63), registered in `data/clients/<n>.json`, and creates its objects under it, so two git clones that add objects apart merge without an ID used twice unless both picked the same number before either pushed (about 1 in 63, resolved with `resolve_client_clash` before the merge); a reclone on the same computer finds its number again. A working copy no longer writes the counter of new IDs into the project (a `data/next_id.json` written before stays as it is; projects of client 0 and subprojects still keep theirs there) but in `computer.json` in the computer's local data folder (`%LOCALAPPDATA%` on Windows), which the editor and the command line share, so an ID is not given twice after a branch switch or an undo either. Two copies of one project edited at the same time on one computer still share its number and can give the same IDs: run `check_project_data --repair` after merging them. Project folders, split projects and archives (`.oecz`, also those of a single project file) written by this version need this version ([#481](https://github.com/nilres/OpenECraft/issues/481)).
- **Contact image as a cross:** *Connections › Cross references…* draws the contact image of coils either as
  before (a row per contact with its connection points) or as the classic cross: a normally open and a normally
  closed contact above a line, the main contacts left of them, and the cross references of the contacts below in
  their columns (issue #426). Command: `set_cross_references --contact_image_form cross`.
- **Slow checks stay while you edit something else:** the checks of twin ferrules, structure identifiers, devices and connection points and single-line / multi-line are no longer run again after a change of the project that they do not read (project info, revisions, report blocks; the twin ferrules also pages whose wire ends stay the same) and their issues are kept; on a project of 2,000 pages they took 0.2 to 0.6 seconds each. The checks that declare their reads now run at the same time as the others. A plugin can declare what its checks read the same way: a Rust plugin with `reg.check(…).check_reads(…)`, an external one with `reads` in the description of its check (`docs/plugins.md`).
- **Slow reports stay while you edit something else:** the terminal diagram, the terminal strip overview, the device connections and the five simulation reports (voltages and currents, assumed values, scenarios, voltage drop, pressures and flows) are no longer made again after every change of the project that they do not read (project info, revisions, report blocks) or after an analysis of an unchanged project; on a project of 2,000 pages each of them took 10 to 38 seconds. A plugin can declare what its reports read the same way: a Rust plugin with `reg.report(…).reads(…)`, an external one with `reads` in the description of its report (`docs/plugins.md`).
- **Wires, cable symbols, connection definitions and cable definitions name their cable by its hidden id:** the cable a wire, a connection definition, a cable definition or a cable symbol (its tag and its cable value) shows now follows the cable, so a renamed cable shows its new tag on every page without a text edit, a tag typed into a wire that names a cable joins that cable, and a device and a cable that share one tag stay apart. Files and exchange formats are unchanged.
- **Project check and repair for cable references:** the check warns when a wire, cable symbol, connection definition or cable definition shows a tag other than the name of its cable, and the repair binds it to the cable of its tag.
- **PLC tag names in the characters of each tool:** the PLC exports (TIA Portal, Studio 5000, STEP 7 classic, TwinCAT, Control Expert, PLCnext and the IEC lists) declare which characters and how many their tool accepts, write `ä` as `ae` instead of `_`, cut a name that is too long without making two tags alike (STEP 7 cut every symbol at 24 characters, so two long names could end up the same), and list every symbolic name they had to change: the editor after the export, `export` of the command line and MCP under `changed`. Plugins declare the characters of their exports too (`accepts`; roadmap 4.16).
- **Start and exit:** *Reopen last project* in *Settings › On startup* is now also the
  setting `project.reopen_last_project` of the settings levels: the user's value counts
  first, then the choice made in Settings, then a workstation or company file, which
  counts while the user never chose there. *Show the page that was open last in the reopened
  project* (`project.reopen_last_page`) opens the page shown when the editor ended, also
  for a server project and after a format upgrade (desktop only). A project file, folder
  or split project of the last session that is gone is told and let go of (unsaved
  changes stay open, detached from it); only a file missing from a folder that is there
  and holds something counts, so a drive or share that is not there, an empty folder (a
  mount point that is not mounted) and a mount point keep the project. A file `installation.json` (macOS: `/Library/Application
  Support/OpenECraft`, elsewhere beside the program or the `.AppImage`, Linux also
  `/etc/openecraft`; UTF-8, or UTF-16 with a byte order mark) switches the update check at start off or on for every user of the installation
  ([#765](https://github.com/nilres/OpenECraft/issues/765)).
- **Adding pages:** adding a page or the installation plan pages of a building now has
  a name in the undo history ([#737](https://github.com/nilres/OpenECraft/issues/737)).
- **AI assistant:** every change the assistant makes is now an undo step of its own, instead of one step per request; *Restore* still goes back to before a request.
- **DXF and DWG import:** values that are no finite number (`nan`, `inf`) are read as missing, as text that is no number, instead of putting such coordinates on the page.
- **Device links in the bill of materials and the device list:** every device tag of
  the bill of materials and of the device list leads to the main function of its
  device: in the exported PDF to its place in the schematic, on report pages in the
  editor with Ctrl + click or a double-click on the tag to its page. In the device list
  only the tag leads there now, no longer the whole row; a row whose device has no main
  function (a terminal, a plug) still leads to its page as a whole
  ([#846](https://github.com/nilres/OpenECraft/issues/846)).
- **Buildings pane as operations:** typing or dragging in a field of the buildings pane (levels, rooms, roofs, PV arrays, earthing, floor plans) is one undo step when the gesture ends, and every click is an undo step named after its action in the project's history log. *New building*, also in the Spaces navigator, runs the buildings plugin's `add_building` command; with that plugin switched off the pane and the properties of roofs, PV arrays and earthing are greyed out, saying why. A click that cannot be made (a shaft, roof window or PV array that could not be added, an entry gone meanwhile) is now reported instead of being dropped, and a value that is not a number (`nan`) anywhere in the layout no longer stops the edits of the pane. Putting a floor plan under one level no longer drops the choice of a page still waiting for another, and *Set scale* ends the measuring also when the scale stays the same.
- **Undo in the cables pane:** typing in a field of the cable table is one undo step when the typing ends instead of one per keystroke, and picking a cable part (its type, cores and cross-section, the wires moved to the new cores and the part brought into the project) is one undo step instead of several. Deleting a cable or picking a part acts on the row clicked also where cables share an id, and a cable length that is not a number no longer stops the edits; the properties refuse such numbers (`nan`, `inf`).
- **Wire numbering as operations:** *Number wires* runs the wiring plugin's `renumber_wires` command and is greyed out, saying why, when that plugin is switched off; changing a numbering setting, numbering the wires and removing the numbers are each one undo step, and a setting still being typed is committed first.
- **Messages pane and check settings through the plugin commands:** accepting a message or taking its acceptance back, changing the level of a kind of message and switching checks on or off now run the commands `accept_message`, `set_message_level` and `set_check` of the Check settings plugin, and are unavailable (greyed out, saying why) when that plugin is switched off. Switching off a check from the Messages pane no longer lists it twice, and the list of switched off checks is kept sorted. Removing an entry from the lists of changed levels and accepted messages in the check settings, and *Import check scheme…*, are one undo step each and also work on entries a scheme file or an old project holds with codes the commands would refuse.
- **Checks of page names and interruption points:** the new check *Page numbers used
  more than once* warns about a page whose full name (designation and number) another
  page has; it takes over that warning from the verification, which no longer reports it.
  *Directions of interruption points* warns, when interruption points run from page to
  page, about a point set to incoming on the first page of its name or to outgoing on the
  last, and about one whose next or previous page has no point running the other way.
  Both run in the editor, on the command line and in the MCP server like every other
  check.
- **Configuration tools in the history log:** the undo step of `import_settings`, `import_plot_styles`, `import_check_scheme`, `update_macro_boxes`, `insert_library_macro`, `import_preplanning`, `generate_preplanning_pages` and `generate_pages` now carries the name of the tool in the project's history log and is recorded as made by the command line or the MCP server
  ([#657](https://github.com/nilres/OpenECraft/issues/657)).
- **Subprojects, copied pages and plugin commands in the history log:** `extract_subproject`, `insert_subproject` and `copy_pages_from_project` are each one undo step named after the tool, made by the command line or the MCP server; an `extract_subproject` whose step is refused (a protected page) fails and writes no file. Commands of external plugins and plain commands of plugins are one step of typed changes too; a command whose change cannot be made an undo step is taken back and refused. A tool that fails after it made a step takes that step back, and a project folder that becomes a working copy on a save keeps its client number out of the undo steps. In the editor a plugin command commits an edit written but not committed yet first, as a step of its own
  ([#838](https://github.com/nilres/OpenECraft/issues/838)).
- **Command line session and parts tools in the history log:** the undo step of `add_page`, `parts_company_forms`, `parts_check_updates` with `apply` and `import_eplan_symbols` now carries the name of the tool in the project's history log and is recorded as made by the command line or the MCP server. The report pages that follow a plugin command are logged as `follow_report_blocks` within the command's undo step, and a follow that fails is named as a `warning` in the answer. The hidden device ids a save gives the project are an undo step of their own named `sync_device_ids`: `undo` right after `save_project` takes back only those ids
  ([#726](https://github.com/nilres/OpenECraft/issues/726)).
- **Import files with `nan` or `inf`:** a quantity that is not a finite number in the bill of materials of an EPLAN package counts as 1. A project holding such a number in a part no longer stops the command line or MCP server: a change that cannot be recorded is refused, and a save, export or report whose file was written answers with a `warning` instead of an error
  ([#726](https://github.com/nilres/OpenECraft/issues/726)).
- **Command line tools in the history log:** the undo step of `add_document_page`, `add_title_block_image`, `set_report_block`, `set_report_scheme`, `generate_report_blocks`, `set_project_info`, `apply_structure_template`, `integration_export`, `integration_import`, `import_kicad`, `vault_upload`, `vault_sync_items`, `import_dxf`, `import_dwg`, `import_pdf_comments`, `table_import`, `import_property_library`, `import_floor_plan`, `import_dictionary` and `assign_part` now carries the name of the tool in the project's history log and is recorded as made by the command line or the MCP server
  ([#693](https://github.com/nilres/OpenECraft/issues/693)).
- **Table import with `nan` or `inf`:** a number that is not finite in a CSV file of `table_import` (such as a price in the parts table) is reported as a problem and not stored; before, such a value could stop the command line or MCP server
  ([#693](https://github.com/nilres/OpenECraft/issues/693)).
- **Ribbon commands as operations:** the commands of the ribbon that change the project (new sub-page, move and sort pages, delete page, rotate, mirror, join wire pieces, draw connections automatically, apply connection definitions, wire colours, section and explosion of a model view, cut in the panel layout, new room, plastic covers) and the menus of the layout space (3D macros, installation, earthing and lightning protection, 19-inch parts, mounting planes) are one named undo step each, and one that fails changes nothing and says why. Wire colours and plastic covers run the commands `set_wire_colors` and `set_covers`, as the command line does, and are refused, saying why, when their plugin is switched off.
- **Connection classes:** wires that are electrically separate but follow one standard
  (control 24 V, safety, analog signals …) share a connection class with a colour, a
  cross-section and a wire type. *Connections › Connection classes* lists the classes
  with their number of wires; a wire or a connection definition point picks its class in
  the properties. A wire takes the values of its class unless they are set on it or on its
  connection definition point, and before those of its potential and of the project, so
  changing the class changes all its wires; the class never joins their nets. A value set
  on a wire joined to it comes before any class, on the page and in the wire list alike.
  A connection definition point shows its class in its label and the check compares it
  with the class of its wires; the check also names wires of a class the project does not
  have, and the wire colour check takes the wires of each class apart. Removing a class
  takes it off its wires and gives them the values of their potential back; renaming or
  removing a class used on released pages asks for the next revision. Copied pages and
  objects bring the classes the target project lacks. From the command line:
  `list_connection_classes`, `set_connection_class`, `remove_connection_class` and
  `class` of `update_wire` and `add_connection_definition`
  ([#643](https://github.com/nilres/OpenECraft/issues/643)).
- **Source and target of a connection:** a connection runs from its source to its
  target in the connection list, the production wire list and `list_connections`. The
  project option *Connections › Wire crossings… › Source and target of connections*
  chooses by placement (the default, as before) or by tag order (the end whose device
  tag with its structure identifiers comes first, whichever function was drawn first).
  A connection point of a placed function can preset source or target, which wins over
  the option, and *Exchange source and target* on a wire turns one connection round in
  one undo step; the terminations of each end stay at their connection point. Commands
  `exchange_connection_ends`, `set_connection_point_end` and `wire_settings --source_by`
  ([#918](https://github.com/nilres/OpenECraft/issues/918)).
- **Faster analysis after edits:** an analysis no longer copies every connection of the
  project, and while the terminal diagram, the device connection diagram or another
  report or check that reads the connections is in use, an edit that leaves the
  connections as they were no longer compares them either; on large projects this
  saves seconds per edit ([#715](https://github.com/nilres/OpenECraft/issues/715)).
- **Coordinate entry and base point:** *Edit › Coordinates › Enter coordinates…* (F8)
  types the point a placing or drawing tool waits for, in mm: `x y` from the base point,
  `@dx dy` or `@length<angle` from the last point, `!x y` on the page. *Set base point*
  makes the status bar show the cursor relative to a point of the page (marked Δ),
  *Coordinates in grid units* counts in steps of the grid, and *Increment* sets the step
  of the arrow keys that move the selection (the grid size by default).
- **Grid size per page:** a schematic, overview or graphics page can keep a grid size of its
  own (1, 2, 4, 8 or 16 mm), as in EPLAN: *Grid size* › *Keep on this page* or the *Grid* row
  of the page properties stores it, the editor snaps to it on that page and goes back to your
  grid size on the others, and page templates keep it. On such a page the *Grid size* menu
  changes the page's size: an edit that *Undo* takes back and that a released page refuses. Command: `set_page --grid` (0 takes it
  away); `list_pages` shows it. Projects saved before have no grid size on their pages
  ([#740](https://github.com/nilres/OpenECraft/issues/740)).
- **More reports and checks stay while you edit something else:** the electro-fluid cross reference, the potential overview and the terminal line-up are no longer made again, and the fluid power and process check is no longer run again (its issues are kept), after a change of the project that they do not read (project info, revisions, report blocks) or after an analysis of an unchanged project.
- **More checks stay while you edit something else:** the checks of cables and wire numbers, terminal strips and PLC addresses and the letter codes of the device tags are no longer made again after a change they do not read (project info, revisions, report blocks) ([#710](https://github.com/nilres/OpenECraft/issues/710)).
- **Cycle through every pane:** `Ctrl+F6` (*View › Panes › Next open pane*, back with `Ctrl+Shift+F6`) goes to the next of all open panes, also tabs behind others, floating panes, panes in windows of their own and panes hidden to an edge, and brings their window to the front; `F6` still moves between the panes shown in the main window.
- **Tab keys:** `Ctrl+PageDown` and `Ctrl+PageUp` (*Next tab*, *Previous tab*) switch to the next or previous tab of the tabs the pane in use is one of, in the main window and in windows of panes; `Alt+PageDown` and `Alt+PageUp` do the same, also in the browser, which keeps the Ctrl keys for its own tabs.
- **Main working window:** *View › Windows › Main working window* marks the window in use (the main window or a window of panes) as the one pages go to: a page opened from a navigator or by a cross reference lands there, while turning pages leaves the page where it is. With a window of panes marked, *Page in new window* puts the page there too. The mark is kept with the workspace.
- **Panes hidden to an edge:** *View › Panes › Hide pane to edge* (or the pane menu) puts a side pane as a tab on the edge of the window it sits at. Hovering the tab shows the pane over the workspace; it stays while the pointer is over it and hides when the pointer leaves, and a click on the tab or into the pane keeps it until a click elsewhere or Esc. *Dock pane* (the button in the pane's header, the right-click menu of its tab, or *View › Panes*) puts it back where it was.
- **Layers pane no longer changes the project when it opens:** the layers only items name are listed as before, but get their definition (and an undo step) only when one of the layers is edited, not when the pane is drawn.
- **Commands of the plugins in the drawing properties:** *New cable*, *Place connection definition point*, *Assign crossed wires*, the side and turning of the texts of interruption points, *Rename* of a device and saving, applying or making default a property scheme run the commands `add_cable`, `add_connection_definition`, `apply_cable_definition`, `place_interruption_texts`, `rename_device`, `save_property_scheme`, `apply_property_scheme` and `set_default_property_scheme`. A refused one (a generated or locked page, a tag in use) shows why and changes nothing, a rename that fails keeps its dialog open, and the controls are greyed out, saying why, when their plugin is switched off.
- **More tools for AI agents in the editor:** the built-in *AI assistant* and an agent
  working on the open project through the editor's MCP server can now take back and
  bring again their own steps (`undo`, `redo`, in the editor's history; a step of the
  user or an edit still open is left alone), assign parts (`assign_part`, from the project and the built-in catalog),
  read the tables (`table_get`), read and change the project properties (`project_info`,
  `set_project_info`) and put the project logo into a title block
  (`add_title_block_image`); each change shows at once and is one undo step. The
  editor reads and writes no files for agents. The tools
  of the headless server the editor leaves out (opening and saving files, the parts
  server, Autodesk Vault) are named by `find_tools` and `describe_tool` with why,
  instead of "unknown tool" (#890).
- **Undo in the electrical pane:** every change in the pane Electrical calculations is one
  undo step: typing or dragging in a field until the end of the gesture, and each
  action (an entry of a coordination table, a safety function or subsystem, a rule
  library or customer rule set switched on or off, a customer rule set, a check or
  condition of it, an import of rule sets) with the name of the command that does the
  same. A blank typed in the device lists of a subsystem now stays while typing, and
  showing a rule set no longer clears a limit an imported rule set switched off
  ([#556](https://github.com/nilres/OpenECraft/issues/556)).
- **Undo of a value still being typed:** in a project with no undo step yet, Undo is
  now offered while a value is being typed or dragged and takes it back;
  before, it stayed greyed out and the value was kept.
- **Engineering panes as operations:** in the Terminal strips pane *Renumber 1 … n*, *Automatic accessories*, *PE over the mounting rail* and the kind of a jumper run the terminal strip commands, as the command line does, and *Readdress card* in the PLC overview runs `set_plc_card`; the choice, removal and settings of a labeling scheme in the marking settings run `set_marking_scheme`. These controls are greyed out, saying why, when their plugin is switched off. Every click in the macro, terminal strip, marking and PLC panes is one undo step; typing and dragging there become one step when the gesture ends, and a level, key or macro box that is no longer as the pane showed it is refused and changes nothing. The terminal strip commands, `set_marking_scheme` and `move_marking_column` now also find a strip or scheme whose stored name has blanks around it.
- **Less memory in long sessions:** the netlist, index and 3D routing caches let go of pages and routing components that were removed, instead of holding them until the project is closed.
- **Field wiring as operations:** drawing a node, a segment or an outline on the plan, placing a tag at a node, removing rows of the tables, a route definition, a bonding conductor, an accessory and *Take over cut lengths* run the commands of the field wiring plugin and are greyed out, saying why, when that plugin is switched off. A new outline no longer takes the name of one that is there.
- **Check of hand-edited project files:** the command line and the MCP server have a tool
  `check_files` that checks the files of a project folder or split project and names
  each problem with its file and line: files that do not parse or hold both sides of a
  merge conflict, a project that does not open from them, keys written more than once,
  IDs that are malformed or used twice, references to objects the files do not have, IDs of a client number without its file in `data/clients/` and records in
  another file than the one their key or ID names, also as JSON for scripts and agents
  (part of #525).
- **File imports as operations:** every file imported into the open project (title blocks, symbol libraries, dictionaries, page templates, change requests, PDF comments, settings schemes, PLC symbol tables, plot style tables, DXF / DWG drawings, KiCad boards, parts and part models) is one named undo step, and an import that fails changes nothing; parts the project refuses stay out of the parts database too, and the import dialog says so. KiCad symbol libraries and EPLAN window macros (.ema) run the commands `import_kicad_symbols` and `import_ema`, as the command line does; they and KiCad boards are refused, naming the plugin, when the Integration or the Drawing plugin is switched off.
- **Renaming in the forms pane:** fixed typing a new name for a report scheme (the
  field went back to the old name with every key). A title block or scheme is renamed
  once its name field is left, and before the project is saved; a refused name, empty
  or taken, is told then instead of being dropped. Renaming or deleting a title block,
  in the pane or with the commands `rename_title_block` (new) and `delete_title_block`,
  also follows the plot frames, page templates, parked pages and title blocks by page
  type that chose it. Deleting a report scheme gives the report blocks and pages that
  chose it the report's form, and renaming one also follows parked pages.
- **Deleting a page with reference drawings asks first:** the confirmation before a page
  is deleted counts the page's reference drawings among its items, so a page that holds
  only reference drawings is no longer deleted without asking.
- **Harness commands in the pane:** *Store for editing*, *Derive again*, adding a protection or a fixing and removing one run the harness plugin's commands and are greyed out, saying why, when that plugin is switched off; a harness that shares its tag with another one, or whose tag has blanks around it, cannot be stored or dropped from the pane any more (the commands find a harness by its tag) and the pane says why and changes nothing.
- **Harnesses with a value that is not a number:** a harness length, topology position, bend radius, segment length, protection range, fixing location or strip length that is not a number no longer makes every edit and command of the project fail.
- **Insert center and macro list:** inserting a page macro takes the property definitions it brings along over in the same undo step as the new page, whichever way the project setting takes them (always, or after the question); before, they were a step of their own.
- **Integration pane:** *Add profile for this connector* runs the command `set_integration_profile` of the integration plugin; with that plugin switched off the button is disabled and says why. Exporting a file (also the upload of a connector file to Vault), taking over the changes of an import and adding or removing a profile are named steps in the undo history.
- **Structured item numbers:** every shipped library item has an item number by the numbering scheme of its kind: symbols and function definitions by trade, area, category, group, connection points and definition (the NO contact is `1.10.20.10.2.0.1.A`), plot frames by paper size and orientation, report forms by their report, parts by their product groups and part number, macros by their category path (levels separated by ` / `). The Insert center shows the symbols per symbol set (the standard symbols open, the single-line symbols, NFPA and the national sets closed beside them; a search that finds one set shows its trades at the top) as a tree of trade, area and category with the number of each symbol beside it, the user's libraries first, and the macros as a tree of their categories; the search also finds the titles of the tree and the categories of the symbols, and a number is one word of the search (`1.10.20 nc`, `1.10.*`). The *Macros* pane now shows the macros in the same category tree (levels separated by ` / `) instead of one flat node per category, and its filter is the search of the Insert center. `list_numbering_schemes` and `library_items` show the schemes and the numbered items on the command line and to AI agents, also without an open project; `list_macros` gives the numbers of the macros of a library file. The numbers are derived, so project files do not change.
- **Languages pane:** typing in the dictionary is one undo step when the typing ends instead of one step per keystroke. **Compare pane:** the ticks of the differences follow the difference, not its row, when the project changes.
- **Drawing shapes from the command line and MCP:** the new commands `add_shape` and
  `update_shape` draw and change lines, rectangles, circles, ellipses, arcs, sectors,
  polylines and polygons with their line type, width, colour, fill and layer, for
  example a dashed mechanical link between two symbols or a frame around a group of
  devices ([#860](https://github.com/nilres/OpenECraft/issues/860)).
- **Undo in the mounting and wiring assistants:** each click that changes the project
  is one undo step. Marking an item as mounted, as a problem or as open again runs the
  command `mark_mounted`, and *Remove old marks* of the mounting assistant runs the new
  command `remove_old_mounting_marks` (also on the command line and for AI agents).
  Marking a wire as wired, as a problem or as open again is the step `set_wire_mark`,
  and *Remove old marks* of the wiring assistant the step `remove_stale_wire_marks`;
  they use the wires the editor already shows, so a click stays instant. An item or
  wire that is gone by the time the click is run is refused with a message instead of
  being marked, and the assistant goes on with the next item or wire only after the
  mark was made. `mark_wire` now also finds a wire whose ends have blanks around them
  ([#733](https://github.com/nilres/OpenECraft/issues/733)).
- **Copy and paste pages:** in the page list `Ctrl`+click and `Shift`+click mark several
  pages; `Ctrl+C` and `Ctrl+V` there (also *Home › Copy pages* / *Paste pages* and the
  right-click menu) copy them and insert them after the current page, also into another
  open project, where the links of reference drawings follow its folder as with *Copy to
  project*; *Home › Duplicate page* copies them at once. The copies get free page names
  and their devices new tags by the project's numbering, so their cross references stay
  among the copies; parts and properties come along. The command `duplicate_pages` does
  the same on the command line and for AI agents
  ([#851](https://github.com/nilres/OpenECraft/issues/851)).
- **Plot frames with a measure that is not a number:** the plot frame tab and the forms pane (title blocks, report schemes) no longer refuse their edits in a project whose plot frame holds a measure that is not a number (`nan`), and such a frame no longer makes an empty undo step. A click of the plot frame or page template tab that cannot be made is now reported as an error, and its undo step carries the name of the action in the project's history log.
- **Dropping a part onto a page:** a part that could not be placed no longer leaves its symbol in the project's library.
- **Parts CSV:** a price, size or weight of `NaN` or `inf` reads as 0 instead of making later edits fail.
- **EPLAN part data (EDZ):** a price, size or weight of `NaN` or `inf` reads as 0 instead of making later edits fail.
- **Placing a symbol:** a part or PLC card that cannot be assigned to the placed symbol is told; the symbol stays placed.
- **Placed property texts can be removed and listed through the command line and MCP:** the new command `remove_placed_property` (`id`, `key`) removes the text of a property placed beside a symbol (every copy of the key, as files of older versions may have), `get_page` lists the `placed_properties` of each symbol with their key, offsets, size, visibility and docking, and `place_property` ignores blanks around the key, so that it changes the text placed instead of refusing the key (#861).
- **AutomationML import as a command:** `import_automationml` imports PLC hardware from AutomationML text as one undoable step in the Plugins tab, the command line and MCP; the `import_aml` tool now runs it on its file and no longer takes `text` (pass the text to `import_automationml` instead). `set_bus_system` refuses an empty name.
- **Pre-planning pane as operations:** the buttons of the pre-planning pane run the commands of the pre-planning plugin, as the command line and the MCP server do (with the plugin switched off they say so), and generating pages and importing a CSV / Excel file are one undo step each; typing in a segment or device field is one undo step per field. Saving a template now reports why it failed, new segments and devices get the first free name, and a segment or device that is not unique (an old project file) is refused with a message instead of changing the wrong one.
- **Process pane as operations:** *Synchronize* runs the process plugin's `sync_electro_fluid` command and says so when that plugin is switched off; every edit of the pane is one undo step.
- **Project management pane through the plugin commands:** discarding a subproject and adding, removing, assigning, taking out, switching and applying the conditions of model options and *Repair* in the verification now run the commands of the Project management plugin, and are unavailable (greyed out, saying why) when that plugin is switched off; the description and condition of an option are then read only. *Add* with the name of an option that exists no longer clears its description and condition. Changing the project properties of the open project, taking out and inserting a subproject are each one undo step with the name of the action in the project's history log; an insert or a repair that cannot be made changes nothing and leaves the findings shown as they were.
- **Properties window:** Delete property, Delete function definition and Place again at all symbols run the commands of the properties plugin and are greyed out, saying why, when that plugin is switched off. A function definition or placement scheme that cannot be made is not selected and shows why, and a placement that is not a number no longer stops the edits of the property library.
- **Properties pane as operations:** *Rename device* (*Rename cable* for a cable) and the choice of a function definition in the Properties pane run the commands `rename_symbol_device` and `assign_function_definition`, as the command line does, and are greyed out, saying why, when the Devices or the Properties plugin is switched off. Adding an accessory that does not fit now says why instead of doing nothing, and a refused change of a device box (role, outline, connection points shown) or of the device box of a connection point is reported as a message.
- **Project and page properties as operations:** typing in the project properties and the page properties is one undo step when you leave the field, and every button or choice there (logo, cover logo place, title block, grid connection, page type, title block and plot frame of the page, scale, structure, page aspects, report page options) is one undo step of its own; groups ticked or typed on a page of a report block are one step with the block. A project property renamed to a name that is taken now says why instead of doing nothing.
- **Readability check:** the new check *Readability of the pages* draws the schematic, overview and graphics pages as they are printed and warns where a text of one item overlaps a text of another (two tag blocks on each other), or lies on a wire, a line or the graphics of another symbol. The message names the item and what it runs into (a text, a symbol, a wire by its number or a line by where it is) and selects the item; the texts of one item never count against it. Functions of one device right beside each other (the poles of a surge arrester) now show their cross references once, at the first, like their tag, as far as the first shows the same; the texts of interruption points turned along a vertical conductor now run right of it, opposite its wire number; the example projects were tidied so that none of them has a warning, and the projects of the project wizard and of the project templates are laid out so that their texts no longer overlap.
- **Regions:** outlines of any shape on a page give the devices inside them structure identifiers, like structure boxes, and give property values to user properties of devices, functions, terminals and PLC points defined with `inherit_from_region` that allow a value per object; moving a device into or out of a region changes its structure in the same undo step, and regions are copied, pasted and kept in page macros and page templates. Commands `add_region`, `update_region`, `delete_region`, `list_regions` and `get_regions_at` on the command line, over MCP and in the Plugins tab; the check *Structure identifiers* reports outlines that are no region (fewer than three or more than 1000 corners, a corner that is no number or lies more than 1000000 mm from the origin, no area, edges that cross, touch or run over each other), overlapping regions of one type or that give one aspect or property, regions overlapping a structure box when both give one aspect, devices on the common edge of two regions that give them different values for one aspect or property and devices inside a region whose tag has another structure. A project with regions is written in file format 10, which older versions refuse to open instead of dropping the identifiers of its regions; projects without regions stay in the format they had before (8, or 9 for standards that hold items). The region type only groups regions for the overlap check for now. Regions cannot be clicked in the editor yet (a selection window across their outline selects them); drawing, clicking and reshaping them follows.
- **Project server pane:** an edit the server refused (its target is locked by another user) is taken out of the undo steps, so Undo no longer makes it again only to have it refused once more; *Take over again* and *Release without saving* are named in the project's history log. *Take over again* brings back a page another user removed, with your changes, instead of saying the project already has your version. A cable length, a frame or stamp measure or a report text size that is not a number no longer counts as a change: it asks for no lock and leaves nothing to take over again.
- **Report blocks by structure level:** the *Report blocks* pane shows the blocks as a tree by function and location, with the frozen pages output from another project counted, and each level generates its blocks again or deletes them with their pages, while the blocks of other levels keep theirs. The commands `list_report_tree`, `update_report_level` and `delete_report_level` do the same on the command line and in the MCP server; each is one undo step.
- **Undo in the change requests and report blocks panes:** typing in a request's fields or a report block's settings is one undo step when the typing ends instead of one per keystroke. Renaming a report block to an empty or taken name, or a click on a page, request or block that is gone, is now refused with a message, and the Name and Devices fields show what is stored after an undo.
- **Review pane:** changing a comment's status or change request, replying, deleting, and marking a markup as taken over act on the comment or markup that was clicked even in old project files where entries share an id. When the entry has gone meanwhile (for instance deleted by another user of a shared project) the click is refused with a message and changes nothing, and a reply typed for it stays in its field but is not offered to another comment. The selected comment and the typed reply belong to the project window, not to all windows. Review comments and markups with a position that is not a number (from a PDF with such coordinates) no longer block every edit of the review, and the PDF comment import ignores such coordinates.
- **Revisions pane:** the note of a refused decision stays in its field for another try; a value still being typed (approvers, approvals needed) when a revision button is clicked becomes an undo step of its own, so undoing the revision action no longer takes it back.
- **Move selection by and Multiple copy refuse bad distances:** a distance that is not a finite number is refused with a message, the distance fields take at most 1,000,000 mm, and a failed Generate schematic or Generate single-line diagram leaves the project unchanged
  ([#662](https://github.com/nilres/OpenECraft/issues/662)).
- **Undo in the potentials pane:** typing in a field of the potentials (name, type, voltage, colour, cross-section, description, the wire colours and the defaults of connections without a potential) is one undo step when the typing ends instead of one per keystroke.
- **Stale rows in the potentials and template panes:** a delete of a potential, template parameter or formula whose row no longer holds what was shown (after an undo or a merge) is refused with *The list changed since it was shown; nothing was changed.*, which stays on top of the pane until the next click or edit, instead of removing whatever row sits there now. Adding or removing a template parameter or formula is one undo step of its own, a text still being typed committed first.
- **Undo in the inspection pane:** every change of the report (a result, the report data, the signature) is one named undo step, and a change that is refused leaves the others of the same frame in place.
- **Property definitions of macros as a command:** the choice *Ask*, *Take over* or *Do not take over* in the project tools of the settings runs the project management plugin's `set_accept_properties_from_macros` command and is greyed out, saying why, when that plugin is switched off.
- **Rename cable, sections and report blocks as operations:** the *Rename cable* dialog and command run the Properties plugin's `rename_cable` command and are greyed out, saying why, when that plugin is switched off; of cables that share a tag (old files) each can be renamed, as `rename_cable` now takes the cable's `id`. The section actions of the Pages navigator and the section properties and *Update report blocks* now each make one named undo step; *Update report blocks* changes nothing when one block cannot be generated (a page of it is locked) instead of keeping the blocks generated before it. *Replace* and *Fill* of the table window are logged as `replace_in_table`.
- **Panel layout, parts and copies as operations:** what is changed in the views of the panel layout (spaces, properties, 2D and 3D view, their dialogs) and in the parts management is an edit that becomes one undo step when the gesture ends. Adding a part in the part selection is the step `assign_part` of the command line, refused with a message when the device is gone. Copying pages or objects into another open project is one undo step there (`copy_pages_from_project`, `copy_objects_to_project`), and a copy that fails leaves that project as it was. A 2D or 3D model of a project part taken from Autodesk Vault is the undo step `assign_model`, and starting the next revision for released pages is one undo step named after the change it takes; either changes nothing when it fails.
- **Small panes as operations:** *Number devices* and *Renumber pages* run the commands `renumber_devices` and `renumber_pages`, the entries *Align* and *Distribute* of the command search and of the Align and Distribute menus of the ribbon the commands `align_items` and `distribute_items`, and adding and removing a rule in the Configurator the commands `add_rule` and `delete_rule`. With the plugin of one of them switched off its control is greyed out and says so (the whole Configurator pane is read only then). A device numbering format with a placeholder it does not know is refused with a message instead of numbering, and the preview of the dialog shows the tags a blank format gives, the default one. Align, Distribute and the numbering of the devices of the current page are refused, saying so, for a page that cannot be told apart by its name (blank, with a comma, or the same as another page's), and Align or Distribute of items the page no longer has is refused too. The undo steps of the numbering dialogs, the Configurator (adding and removing an option or rule, *Generate pages*) and *Import CSV* of the tables pane carry the name of what they did in the history log; changing the settings of a PLC card by dragging is one undo step, also in the PLC signals view.
- **Undo in the structure pane:** typing a description, a classification, or a work area's name or filter is one undo step when the typing ends instead of one per keystroke, and every click of the pane (define, remove, move, aspects, page tree, template, *Load template…*, letter codes, work areas) is one named undo step, a text still being typed committed first. Opening the pane no longer switches on the document kind of pages that use one; defining, removing and moving identifiers and codes, the aspects, the page tree, a new work area, *Define all used*, *Remove unused* and a code of a letter-code class run the structure plugin's commands (`define_structure`, `remove_structure`, `move_structure`, `set_structure_aspects`, `set_page_tree`, `set_work_area`, `tidy_structure`, `set_letter_code`), so they are refused alike while that plugin is switched off.
- **Symbol editor:** New, Copy built-in, Duplicate and Delete are each one named undo step now;
  Delete refuses a symbol still placed in the project, and a symbol or part picture that is
  gone from the list meanwhile is refused with a message
  ([#728](https://github.com/nilres/OpenECraft/issues/728)).
- **Faster moves of symbols in large projects:** moving, turning or mirroring symbols
  no longer checks the device identifiers of the whole project, so the step takes
  well under a millisecond on 2,000 pages instead of about 170 ms. Report blocks that
  follow the project are only copied when they get new pages, in the editor and on the
  command line.
- **Undo of the page and the symbol editor:** a change made by drawing on a page or in the symbol editor, and a newer state taken from the project server, now go through the operation engine: a drawing gesture is one undo step that undoes and redoes exactly, a frame in which nothing is edited copies nothing, and the state of the server is no undo step. On the website, the panel layout writes the same way and Delete completely in it is an undo step too.
- **Placed wire labels with the resulting colour and cross-section:** a `Color` label
  shows the colour the wire is made with, the `resulting_color` of `get_page` and the
  wire list: the wire's own, else one set on another wire of its run, else a cable
  core's, else its potential's, else the wire defaults (PE never takes the default
  colour, and a defined potential without a colour does not fall back to the
  defaults). So a wire that takes its colour from its potential is labelled too. The
  new kind `CrossSection` shows the resulting cross-section the same way, in the
  editor's placed wire labels and through `update_wire` `labels`; plugins see it as
  the project feature `wire_cross_section_labels`. Builds up to 0.1.5 cannot open a
  project with a cross-section wire label; later unknown label kinds load and draw
  nothing (#888).
- **File tools for hand-edited project files:** the command line and the MCP server
  have three tools for the files of a project folder or split project. `fmt` writes
  files edited by hand or by an agent in the form the editor writes them (one property
  per line; keys in the writer's order and defaults left out in the files the merge
  driver reads by their type: pages, devices, cables, ...) without changing what they
  hold; `fmt --check` lists the files that are not in this form and fails. `show_file`
  prints a file with the name after every object ID, and `find_device` finds the file
  and line of a device by its full tag (`=PLANT+CAB1-K1`) or its name (`-K1`).
- **Simulation not started at startup:** the editor opened in the Simulation workspace
  of the last session no longer starts the simulation by itself; Run or choosing the
  workspace starts it (#713).
- **Energy meters pass the current on:** short-circuit, breaker and circuit lists follow a directly connected energy meter, and the simulation, which already passed a `kwh3`, now follows the others too (`kwh3` and the two-pin IEC watt-hour meter `wh_meter`, which now has the function definition *Energy meter* instead of *Measuring instrument*; not the single-line meter `sl_meter`, whose connection points have no designations to name, nor the four-pin watt-hour meter variants) through the pairs its function definition declares (the new field *Current passes through*, `through` of `define_function`; 1:2 3:4 5:6 N:N', on `wh_meter` 1:2), so the devices behind it are calculated and simulated; only definitions of meters and generic functions declare such pairs, and the calculations and the simulation follow the pairs of the definition a symbol has, whatever symbol it is; a built-in meter or generic definition other than *Energy meter*, and a copy of one, takes those of the symbol it is placed on, named by that symbol's labels whatever designations the definition has (a kwh3 given *Measuring instrument* or a copy of it still passes the current); a transformer-operated meter (`kwh3_ct`) has a built-in definition of its own, `fn.energy_meter_ct`, and still stops the trace ([#644](https://github.com/nilres/OpenECraft/issues/644)).
- **Pairs that do not fit:** the check *Short circuit and disconnection* warns at a meter or generic function whose function definition has pairs of its own that no longer fit its connection points (after its symbol or designations changed); the calculations stop there. The circuit lists of the building installation now follow the primaries of current transformers too, as the other calculations do.
- **Feeder load per phase:** the load of a protective device is the current of its most loaded phase, each phase with the diversity factor of its own loads; a load between two phases counts on both, at the line-to-line voltage, also in the phase currents and the unbalance.
- **Power supplies rated in VA:** a power supply whose rated output is given in VA ("5000 VA") draws its apparent power, as a transformer does.
- **Meter cabinet wizard by breaking capacity:** the meter cabinet wizard takes the circuit breakers of the chosen manufacturer that break the short-circuit current of the supply (the breakers of the circuits; the selective main circuit breaker is not checked yet); where the manufacturer has none, the wizard keeps that manufacturer's breaker and the check reports it; a part stating several breaking capacities counts with the smallest, in the wizard and the check alike.
- **Hager NBN110 and the building services example:** the catalog has the Hager NBN110 (B10, 10 kA); the automation cabinet of the building services example uses 10 kA breakers, and the battery storage inverters are fed through NH00 fuses instead of C50 breakers.
- **One undo step per edit in a window of its own:** typing in a field or dragging a
  value in a pane opened in a window of its own (the pane menu (`⋯`) › *Open in new
  window*) or in the window of another project is one undo step again, not one per frame
  ([#628](https://github.com/nilres/OpenECraft/issues/628)).
- **Copied symbols keep their parts:** Ctrl + C, Ctrl + X, Multiple copy (also `copy_items` of the command line and MCP) and page templates now carry the device data of the selection, as Home › Copy did already: parts, cables, terminal strips and PLC cards. The pasted device gets the same parts, also in another project that lacks them; pasted onto a device that is there already, the parts of that device stay, and a contact copied without its coil brings no parts. Cut and paste in one project moves the device and the cable instead of copying them (#850).
- **Names of turned potential arrows:** the name of a potential arrow no longer runs into the arrow when it is turned. It stays horizontal and keeps the gap it has when the arrow points down: below the arrow when it points up, above the conductor beyond the tip of the arrow when it runs sideways, so that the names of rails fed from the edge of the page stay inside the frame and clear of a rail 4 mm away.
- **Turning a symbol back straightens its wires:** a symbol turned by 90° and back (or by 270° and back, also while it is dragged) gets its straight wires back instead of keeping a detour: a corner whose wire shrinks to nothing when the wires are squared is dropped and the wire joins the one in line after it, taking its labels and connection definition points; a corner with other wire properties or crossed by a cable definition line stays. A turn of 270° is squared once, as one quarter turn back ([#826](https://github.com/nilres/OpenECraft/issues/826)).
- **Sections moved with their numbers:** `set_section` with `before` moves the section together with its number, description and pages: sections added as A, B, C, F, E become A, B, C, E, F with "E before F", and no page is renamed. Renumbering stays with `move` (up or down, which swaps place and number) and `renumber_pages` with `sections`; dragging a section in the editor's page list still renumbers as before ([#830](https://github.com/nilres/OpenECraft/issues/830)).
- **Address functions in formats:** `address_byte`, `address_bit`, `address_add`, `address_byte_add`,
  `address_word_add` and `address_next_even_byte` step PLC addresses written `byte.bit`, also after their
  operand (`I0.6`, `%IX1.7`), for example `address_add("I0.6", 3)` gives `I1.1`; with a start bit and a bit width
  per byte the unused bits are skipped.
- **error() in formats:** `error("text")` ends a format with an error value; the property shows `#ERR` with the
  text as its tooltip (and as `error` in `get_properties`), and `on_error` catches it.
- **Freeze to a value:** the command `freeze_property` (command line, MCP and the Plugins tab) and a freeze button in
  the property panel turn the value a format computes into the object's own value in one undo step, where the
  property allows a value of its own at an object and no value already wins over the format; resetting the value
  lets the format apply again.
- **Format dialog:** the format of a block property is edited in a dialog (**Format…** in the
  property database, its draft editor, the attribute block rows of the symbol editor and the
  Master data ribbon) as text or as a list of its elements: parts and variables with move,
  delete and add (property, text, function, condition, separator, variable). Errors and the
  estimated steps are shown as it changes; saving is one undo step. Moving an
  element rewrites its list (variables or result) without the comments between its elements;
  other edits keep the text around the elements as it was.
- **No repeated IDs from repairs, comparisons and subprojects:** the repair of the
  project check now also gives new IDs to repeated reference drawings, and inserting
  a subproject renumbers its reference drawings too. A page taken over from another
  project gives its dimensions, pictures, connection and cable definitions,
  T-junctions and structure boxes new IDs where they clash, and uses an ID it repeats
  only once. A symbol, wire, text, shape or reference drawing taken back from a
  baseline keeps its ID instead of getting a new one, so the difference is gone. The
  comparison with a revision names changed reference drawings of a page.
- **Cables and harnesses grouped in the project files:** a project folder or split project keeps its cables and harnesses in files by ranges of 16 IDs (`data/cables/0.16-31.json`, a cable larger than 64 KB in a file of its own) instead of one file each; as every kind of object takes its IDs from one counter, a file holds few cables for now, with their order in `data/cables/order.json`. The merge driver merges such a file cable by cable, so two branches that change different cables of one file merge without a conflict, and the editor merges a file the command line changed meanwhile the same way. Folders and split projects of earlier versions are read as before; the first save or commit writes them in the new form, and earlier versions cannot open the result.
- **Harnesses and cable accessories name their devices by hidden id:** the connectors at the nodes of a harness, its end treatments, the devices of its connection points and the end of a field cable accessory now follow the device, so a renamed device shows its new tag there without a text edit (a connection keeps its pin), and a tag entered there that names a device joins it. Files and exchange formats are unchanged.
- **Project check and repair for harnesses and cable accessories:** the check warns when one shows a tag other than the name of its device, and the repair binds it to the device of its tag.
- **Equipotential bonds keep their ends when a device is renamed:** the ends of a bond name bonding points, not devices, so renaming a device with the same text no longer changes them.
- **A device tag can no longer hold a colon:** a `:` separates the pin of a connection point (`-K1:13`), so a tag such as `-A1:B` would name the wrong device in a harness.
- **Git files in a new project folder:** a new project folder `Name.oecproj` gets a `.gitignore` that leaves out `/journal/`, `/.cache/`, `/.session/`, `/.save/`, `.lock`, `*.tmp`, `/output/` and `/backup.oecz` (`history/` is committed) and a `.gitattributes` that keeps the line ends of `history/` and of `*.jsonl` files unchanged.
- **Library item hashes:** the new command `list_library_items` lists the library items of
  a project (parts, symbols, title blocks, macros and the other kinds) with their kind, key,
  ID and content hash, which changes with every change of an item, a rename included where the
  item holds its name; an entry that has an empty key, shares its key with another entry, or
  has a key that gives the file name of another entry is named under `skipped`
  ([#663](https://github.com/nilres/OpenECraft/issues/663)).
- **More library items as files:** in a project folder, the forms of the report kinds, the rule sets, the plot style table and the dictionary are now files of their own in `library/general/<kind>/`, with a hidden ID each, like the other library items. A report form is named by its report, the plot style table and the dictionary are one file each; the dictionary gets the merge driver, so two branches that translate different texts merge without a conflict, and the first save of an existing folder adds its line to the `.gitattributes`. Folders of earlier versions open as before and their first save moves these items into the new files; items that a merge with a branch of an earlier version left in the older place are kept and moved too. Earlier versions refuse the folder and its archives instead of opening them without these items. A new rule set gets the first free name, so that every rule set keeps a file of its own.
- **Labeling schemes as library files:** in a project folder, the labeling schemes of the marking export are now files of their own in `library/general/labeling_scheme/`, with a hidden ID each that follows a rename, like the other library items; the other marking settings stay in `project.json`. Folders of earlier versions open as before and their first save moves the schemes into the new files; schemes that a merge with a branch of an earlier version left in `project.json` are kept and moved too, and an item that such a merge left in both places with different content (a scheme, a rule set or a report form both branches added under one name) stops the open with a message naming both files instead of being dropped. The order files of the library kinds now get the merge driver, so two branches that each add a scheme merge without a conflict; the first save of an existing folder adds the line to its `.gitattributes`. Earlier versions refuse the folder and its archives (archive version 6) instead of opening them without the schemes.
- **Library items with their own ID:** in a project folder, property arrangements, function definitions, property definitions, global replacement tables, page templates and layers are now files of their own in `library/general/<kind>/`, like parts, symbols, title blocks, plot frames, report schemes and macros. Every item file names a hidden ID (a UUIDv7) that stays with the item when it is renamed. Folders of earlier versions open as before, their items keep the IDs their files name, and the next save writes them in the new form; earlier versions refuse a folder or an archive written by this one instead of opening it with items missing.
- **Marking columns, report columns and favorites keep the order you give them:** the columns of an own labeling scheme move with *Move left* and *Move right* (new command `move_marking_column`, also on the command line and over MCP; a built-in scheme stays as it is: copy it to change it; `set_marking_scheme` now refuses a column listed twice). In a report form, *Move up* and *Move down* move only the shown columns, so a move is never lost behind a hidden column; for the built-in reports this is the new command `move_report_column`. Known limit: the command does not reach the columns of a report of a plugin, which the editor still moves. The favorites of the Insert center move with *Move up* and *Move down* in their context menu, over the favorites shown there, and the favorite plugin commands with the arrows beside them in the Plugin commands pane; this order is that of the Plugins tab, and favorites stay per user. The project files stay as they are.
- **Layers and cable cores are moved by commands:** *Move up* and *Move down* in the Layers pane change the order of the layer list (command `move_layer`; it is for display only and does not change what draws on top), and renaming and deleting a layer there run the new commands `rename_layer` and `remove_layer` (also on the command line and over MCP). The cable navigator lists the cores of a cable in their order, each with its wires, and moves them up and down (command `move_cable_core`; a core whose designation the cable has twice is not moved); wires keep their cores, and the next wire assigned to the cable takes the first free core in the new order. The project files stay as they are. Known limit: when two branches each change the layer list, or each move a core of the same cable, merging their project folders reports a conflict.
- **Terminals and plug pins are moved by commands, and new ones take their place by designation:** the commands `move_terminal` (a terminal before another of its strip, by designation or by its key such as `3@2`; in a strip with levels on its symbols its whole block moves) and `move_plug_pin` and `sort_plug_pins` (the pins of a plug) do what *Move up*, *Move down* and *Sort by designation* do in the terminal strip window and the plug window, now as typed undo steps; nothing is renumbered, and an empty `order` of `set_strip` sorts a strip by designation again. A terminal or pin that is not in the stored order of its strip or plug, such as one drawn after the order was changed, no longer goes to the end: it takes its place among its neighbours by designation (stored 1, 2, 3, 7, 8 and a new 5 shows 1, 2, 3, 5, 7, 8); one of a kind the order does not list, such as PE among numbers, still goes last. This changes what existing projects with a manual order show where such terminals or pins exist; the project files stay as they are. Known limit: when two branches each move a terminal of the same strip, or a pin of the same plug, merging their project folders reports a conflict in the file of that strip or plug.
- **Structure identifiers keep the order you give them:** *Move up* and *Move down* in the structure management move an identifier among the identifiers of its level (also the command `move_structure`, which moves codes of a page aspect too). The order is stored in the project; the device navigator, the structure overview report and structure templates follow it at once, the pages (and with them the page tree) at *Sort pages by designation*. It stays after a save, a rename within the level and a merge; nothing is renumbered. Identifiers in a level you never reordered stay sorted by text; in a reordered level, a new identifier goes to the end of the level, and one renamed onto another level loses its place there. Identifiers taken from a structure file into a level the project already has go to its end by text. A project you do not reorder is saved as before. An older version reading a reordered project shows the identifiers by text again and drops the order when it saves. Known limit: when two branches each reorder the same level for the first time and hold different identifiers in it, merging their project folders reports a conflict in the structure file.
- **Supplier STEP models:** models with elliptical or polyline edges import, and keep
  their surface colours; so do Rittal's enclosures, whose blends lie on self-intersecting
  tori.
- **Drawings apart in the project files:** a page of a project folder or split project is two files: `pages/<id>.json` with everything checks, reports and connections read (symbols, wires, definition points, texts, page properties) and, only when the page has any, `pages/<id>.graphics.json` with its lines and shapes, dimensions, pictures and the document of a document page. Changing a drawing changes only the graphics file, and two branches that change the drawing and the engineering of one page merge without a conflict. Folders and split projects of earlier versions are read as before; the first save or commit writes them in the new form. Project folders, split projects and archives (`.oecz`, also those of a single project file) written by this version cannot be opened by earlier versions.
- **New terminal strips and spare terminals:** New terminal strip… (Devices › Terminals,
  the strip list of the terminal strip window and the button of the Strips / plugs
  navigator) makes a strip without terminals; Add a spare terminal in the menu of a strip
  in the navigator adds one at its end, to be dragged into a page. The command line and
  MCP have them as `add_strip` and `add_spare_terminal`.
- **Panel layout pages grouped by panel:** the Pages navigator shows the mounting layout,
  drilling pattern and model view pages under Panel layout, one group per enclosure.
- **Page tabs in page order:** the page tabs, Ctrl+Tab and the tab shown after closing
  one follow the order of the pages (Move page up / down) instead of the order they were
  opened in.
- **Schematic page icon:** schematic pages have an icon of their own in the Pages
  navigator and on New schematic page.
- **Enclosures and panel items name their devices by hidden id:** the device of a panel item, the device an enclosure is the article of and the owners of both now follow the device, so a renamed device shows its new tag in the cabinet layout without a text edit, and a tag entered there that names a device joins it. Files and exchange formats are unchanged.
- **Project check and repair for the cabinet layout:** the check warns when an enclosure or panel item shows a tag other than the name of its device, and the repair binds it to the device of its tag.
- **One file per part, named by its number:** a project folder or split project keeps each part in a file named after its part number, in a folder per manufacturer prefix (`library/general/part/SIE/3RT2015-1BB41.json` in a project folder, `data/parts/SIE/3RT2015-1BB41.json` in a split project). The file holds the exact number; characters a file system or the browser could change or refuse, all characters beyond ASCII and reserved names of Windows are escaped, and a number with lower-case letters gets a short hash in its name, so two numbers that differ only in case never share a file. The merge driver merges a part file field by field, and two branches that change different parts merge without a conflict; the first save of an existing project folder adds the lines for the part files to its `.gitattributes` and keeps the others. Folders and split projects of earlier versions are read as before; the first save or commit writes the new names and removes the old ones, and earlier versions cannot open the result.
- **Parts server imports large catalogs faster:** the check for part numbers that
  differ only in case uses an index instead of reading every part, so importing a
  large manufacturer catalog (tested with 357,000 parts of an EPLAN export) no longer
  slows down as the database grows. The first start with an existing database builds
  the index once, which takes a moment on a large one.
- **More search filters in the data portal:** facets list up to 150 values, the most frequent ones where there are more (were 50 in alphabetical order, so on a large server manufacturers late in the alphabet could not be picked). The technical data offer *Series*, the product series from the type number (`3RT2015-1BB41` → `3RT20`; a part's own *Series* line wins), and *3D model*, *2D view*, *Datasheet* and *EPLAN macro* (`yes` for the parts that have one), in the editor's part browser and on the web page. Technical values without content (`-`, `?`, file paths an import put in the wrong field) are no longer offered, and HTML entities of imported texts (`&le;`) are shown as characters.
- **Parts server on large catalogs:** lists, searches, the dashboard and the accessories of a part are computed from a slim copy of the parts kept in memory, and only the parts shown are read in full: with 357,000 parts (about 90 GB) they answer in under a second instead of tens of seconds, and the dashboard no longer loads every part with its models. The index takes about 1.5 to 2 kB a part; on a host with little memory `search_index = false` (`--search-index false`, `OPENECRAFT_SEARCH_INDEX`) builds it for each request instead.
- **Parts server starts faster:** the clean-up of unused files at startup is skipped while nothing changed since the last one, and where it runs it reads the parts on all processor cores (on 357,000 parts: 600 s → 144 s).
- **Smaller PDF exports:** an image shown on several pages, such as the logo of a
  title block, is written into the PDF once and shared by the pages, and images and
  attached files are ASCII85 encoded instead of hex (1.25 instead of 2 characters a
  byte). A project of eight pages with a logo in its title block shrinks from 8.2 MB
  to 0.5 MB; the pages look the same.
- **Project IDs of copies:** a project folder written by *File › Save as…* (and `save_project --path` of the command line) starts as client 0: its new objects get a client number registered with its own project ID instead of going on with the client number and counter of the working copy it was saved from. A project folder copied by hand is recognised when it is opened while the folder this computer opened first with the same project ID is still there: the editor asks whether it gets a new project ID (*Give new ID*) or keeps it (*Keep*), and *File › Project information › New project ID* gives one later; the command line's `open_project` names the original in `copy_of`, `new_project_id` gives the folder an ID of its own and `new_project_id --keep` keeps it. A moved folder goes on as the same project, and no folder inside a git work tree is ever asked about, since a copy there cannot be told from a clone. Folders of earlier versions open as before.
- **Projects of a newer format are not opened:** the editor, the command line, the MCP
  tools, the project server and the git merge driver refuse a project written in a
  newer file format, name the format and the newest this version opens, and tell you
  to update OpenECraft ([#512](https://github.com/nilres/OpenECraft/issues/512)).
- **Imported single-line macros carry one conductor per pole:** an EPLAN single-line macro is now a single-line symbol of its device, so the single-line / multi-line check and the device status of the single-line diagram see it. A single-line wire between two points with stacked poles (`1/3/5`, `2/4/6`) stands for one conductor per pole, and the check reports a pole the schematic does not connect, such as `-Q1:6 – -Q2:5` (#418).
- **Symbols dropped onto a wire are inserted into it:** a symbol placed or moved onto a
  straight wire so that two of its connection points sit on it and face along it cuts
  the wire there; the pieces end at the connection points and the piece across the
  symbol goes. Before, the wire ran on across the symbol and left it unconnected.
  The command line's `place_symbol` and `place_part` report the wires cut.
- **Text contrast:** a slider next to the theme and the UI scale (*View › Appearance*, *File › Settings › Appearance*) makes the text of the user interface lighter in the dark theme and darker in the light one, up to about 10 : 1; at its left end the colours stay as before.
- **Older projects are written over on the command line only when you agree:** a project of an older file format opens and is read as before, converted in memory, and nothing is written. `open_project --upgrade` or `save_project --upgrade` agrees: the first write keeps the original as `<file>.format<N>.bak` (a project folder or split project as a copy of its whole folder, without `.git`) and then writes the current format; until then `open_project` and a change of a project folder say that nothing is written. `--project` reads such a project but refuses to write it and names `convert_project`, which now also converts a project folder in place. `vault_open --path` asks for `upgrade` before it writes over a local project of an older format. The batch of project properties, on the command line and in the editor's project management, skips such a file with an error instead of rewriting it (a dry run still lists its changes) ([#512](https://github.com/nilres/OpenECraft/issues/512)).
- **Checks in a worker of the web page:** in the web editor the project check runs in a
  worker beside the page after a project was opened, after an edit and after a change of
  the language, so the page keeps answering while it runs, and *Cancel* beside
  *Checking the project* in the status bar stops it at once; the results shown stay
  those of the state before until the next change; after pages, devices or wires were
  added or deleted, messages that point at a place are hidden until the project is
  checked again; after *Cancel* the counts of the status bar are marked as those of an
  earlier state, with *Check again* beside them, as are the title of *Messages*, the
  pane itself, whose CSV export waits for the next check, the counts of the backstage
  and of the assistant, and the messages the assistant sends along
  ([#771](https://github.com/nilres/OpenECraft/issues/771)).
- **Accepted messages while checking:** while the project is being checked or after a
  check was cancelled (on every platform), *Check settings* neither offers to remove
  accepted messages that the results of the earlier state lack nor shows them as still
  reported.
- **Check again:** *Project data › Check › Check again* (command `check_again`) checks
  the project as it is now, on every platform.
- **Translated status of the check:** *Checking the project* in the status bar and its
  tooltip are translated into the further languages.
- **The editor no longer freezes while it analyses an edit:** after an edit the netlists, wiring and device index of the project are built on a thread beside the window, and an edit during the build stops it and starts it again for the newest state. Until it is done the views show the analysis before (after a move or a text edit), or stay empty where pages, devices or wires were added or deleted; the status bar shows "Checking the project" meanwhile. Report tables are made beside the window too. Commands that write from the analysis (number wires, import a table, take over cable lengths, connection definitions, integration exports and imports) build it first.
- **The editor no longer freezes while checking:** after an edit the project check runs on a thread beside the window and the status bar shows "Checking the project" until it ends; the list of messages keeps the earlier results meanwhile. A new edit stops a check that is still running and starts it again for the newest state.
- **Block properties:** a property definition can have a format (the format language) that computes its value
  for every object. Names in the format are bound to the properties' ids when the definition is saved, so a
  renamed property keeps the same value and only its name changes in the format text (comments and layout stay).
  A name is read by the property it is bound to, whatever the text says now; a rename that the text cannot
  write (a key with a `-`, a word of the language) is refused, and a merge or a macro keeps every binding
  right when the ids change (a macro also brings the properties its formats read). A computed value is
  checked against the type of its property (a quantity keeps its full precision).
  Formats that read each other share one budget of 10,000 steps (the steps of the properties a format reads
  count in it) and nest at most 16 deep and 64 levels of syntax in all; a format that is
  over budget, reads itself in a cycle or reads a removed property shows `#ERR` with the reason instead of a
  value, and the other block properties are still computed. A value set at an override level the definition
  allows wins over the format; where no level is allowed, setting a value is refused. `define_property` takes
  `format`, and the new command `eval_format` shows the value, the steps and the properties a format reads
  (command line, MCP and the editor's plugins).
- **Names of devices, cables and harnesses saved as rows:** project files now keep the own part of each tag (`-K1`) once, beside the ids of its structure levels, so a renamed level changes one row and no tag; older files are upgraded when opened.
- **Check for irregular tags:** the project check lists device, cable and harness tags that cannot be built from structure and name (an aspect twice, the aspects in another order, blanks around the tag); they are kept as written.
- **Symbols name their device by its hidden id:** the tag a device symbol shows now follows the device, so a renamed device shows its new tag on every symbol of every page, and a tag typed into a symbol that exists joins that device. Files and exchange formats are unchanged.
- **Compiled formats:** every format of a block property now runs as a compiled program (constant work is
  folded and a `let` value is computed once), kept by the bound text so it is compiled once and again only
  when the format changes. The estimated cost of a format, the steps of its longest way through the program
  (what a set it reads may weigh in the project is counted), is shown in the property definition editor, and
  the new check "Expensive formats" warns about a format estimated at more than 2000 steps (a fifth of its
  budget). The new command `check_format` (command line, MCP and the editor's plugins) checks the text of a
  format without evaluating it: its syntax, the properties its names stand for and its estimated steps. The
  star-delta example has a block property, the drive label, computed from the drive power.
- **One expression language under the template formulas:** the formulas of project templates are now read by
  the new format language core (units, `let`, `match`, a step budget and a limit on the size of texts and
  lists; the base of the block properties of roadmap 2.7). Formulas written as before give the same values and
  the same messages; the one difference is that a formula nested more than 80 levels deep (a sum of more than
  80 terms, more than 80 `if` calls inside one another) is refused with "The formula is nested too deeply".
- **Function library of the format language:** a format of a block property can now call more than sixty functions, the
  same in the editor, in the command line and on the web. Text: `upper`, `lower`, `title`, `trim`, `part`, `left`,
  `right`, `pad`, `pad_left`, `pad_right`, `repeat`, `length`, `starts_with`, `ends_with`, `contains`, `index_of`,
  `count_of`, `split`, `like` and `ilike` (wildcards `*` and `?`), `digits`, `lang` (one language of a multilingual
  text) and `format(value, pattern)` for numbers (`#,##0.00`), dates (`dd.MM.yyyy`) and quantities (`0.0 mA`).
  Mathematics: `exp`, `ln`, `log`, the trigonometric functions (they take radians or an angle such as `90 deg`),
  `deg`, `rad`, `trunc`, `round_even` (half to even), `round_to` (to a step such as 0.5), `clamp`, `gcd`, `lcm`,
  equality within a tolerance (`near`, `near_percent`) and the logic functions `nand`, `nor`, `xnor` and `implies`.
  Also `lookup` in a list of pairs, `on_error(value, fallback)`, the units `convert`, `unit_of` and `value_of`, and
  dates (`date`, `year`, `month`, `day`, `weekday`, `day_of_year`, `days_between`, `add_days`, `add_months`,
  `add_years`), which only know the dates they are given and never read the clock. The mathematics comes from one
  portable library, so a result has the same last digit on every platform. Every call counts in the step budget by
  what it does and by the size of the texts it looks at, and a call with constant numbers or dates is computed when
  the format is compiled. The formulas of project templates keep the functions they had.
- **Regular expressions in formats:** the format language of block properties has `regex_match`, `regex_find`,
  `regex_find_all`, `regex_replace` (with `$1` and `${name}` for the groups), `regex_split` and `regex_captures`.
  Patterns have Unicode classes, named groups, the flags `i`, `m`, `s` and `x`, and also backreferences and
  look-arounds. A pattern that backtracks past the steps a format has left gives an error value instead of
  freezing the editor, the same on every computer. A pattern written in the format is checked when the format is
  saved.
- **Replacement tables:** `replace(value, "colours")` maps a value to another text, for example `PE` to
  `green-yellow`, from a table of the project or of the property library; a table written in the format
  (`replace(value, [["PE", "gn-ye"]], "colours")`) is asked first and may fall back to a stored one, and a table of the
  project may fall back to the global one of the same name. A value no table lists stays as it is. The commands
  `define_replacement_table` and `remove_replacement_table` (command line, MCP and the Plugins tab) keep the
  tables; the global ones travel with the exported property library. A table that a format uses cannot be removed.
- **Sets, filters and aggregates in formats:** a format of a block property can now read sets of objects and
  calculate with them. A path leads through the functions of a device (`device_functions`), the connection points of a
  function or a device (`connection_points`), what a connection point is wired to (`target`, through the points
  where wires meet), and to the page and the project, so that `sum(connection_points.target.cross_section)` adds
  the cross-sections of everything a device is wired to. A condition in square brackets filters a set
  (`connection_points[kind = "PE"]`), and `filter`, `map`, `sort`, `distinct`, `first`, `last`, `nth`, `any`, `all`
  and `none` work on sets and on lists, with the names of the element read first inside them. The aggregates
  `count`, `sum`, `avg`, `min`, `max`, `median`, `mode`, `stddev` and `distinct_count` take a set or a list; of an
  empty set they give 0 for `count`, `sum` and `distinct_count` and an empty value for the others, never an
  error. A set is read as one read and every element costs one step of the budget, so the estimated cost of a
  format grows with the sets it reads in the project. The editor, the command line and the web run the same code
  on the tree and on the compiled program, with equal results.
- **Exports can be cancelled:** an export that runs beside the window now shows how far it is in the status bar, with a Cancel button that stops it at its next step. The layout of the 3D view runs on the same cancellable jobs; imports of large files still run to the end, without a Cancel button.
- Internal: the find, potentials, languages, inspection, tables and compare panes work on the open project (session) and their own state instead of the whole editor, and change the project through edits of the session.
- Internal: the requests, revisions, report blocks and cables panes work on the open project (session) and their own state instead of the whole editor, and change the project through edits of the session.
- Internal: the pre-planning, process, harness and project template panes work on the open project (session) and their own state instead of the whole editor.
- **Property arrangements as library items:** a placement scheme is a library item of the project folder (`library/general/property_scheme/`) and goes through property library files with its new entries and defaults. A scheme can name a default for each symbol variant (`set_default_property_scheme`; a function definition has its scheme already): a symbol placed without a scheme gets it. Schemes have entries for the connection point designations and the contact image of a coil (text settings, height, angle and shift; the contact image stays upright), drawn on screen, in SVG, PDF and DXF; `arrange_symbol_text` sets them at a symbol and a scheme keeps them.
- **Editing and finding arrangements:** `edit_property_schemes` changes a setting of many schemes at once and places them again at their symbols, the editor applies the settings of a placed property to all schemes, `list_unused_property_schemes` and the check "Property arrangements" find schemes nothing uses, and the editor lists and removes them.
- **Property arrangements with every placement setting:** a placed property text has the settings of an
  arrangement, grouped as text (font, width factor, bold, italic, underline, colour, layer, visible, name),
  format (12 alignment positions, angle, line spacing, languages stacked, side by side, one or neutral),
  text box (frame, fill, leader line), alignment box (fixed width and height, line breaks removed, no
  hyphenation, shrink to fit), value and unit (display unit, decimal places, zero as blank, date format)
  and position (docked to another text above, below, left or right so that docked texts move together
  and never overlap, centring, base point, X and Y from the page path). Every setting is drawn on screen,
  in SVG, PDF and DXF, kept by schemes and set with the existing command `place_property`; the editor shows
  them under each placed property. Files without the settings load and draw as before.
- **Faster after an edit:** the editor now reads only the pages and enclosures an edit changed into its analysis (netlists, device index, panel wiring) instead of comparing every page of the project again; a language switch compares none.
- **Changing released pages through the next revision:** an edit that would change released pages (renaming a device, cable or structure identifier, a table cell, a symbol on a page, the letter codes) is no longer just refused. The editor names the released pages and offers to start the next revision, which keeps what they look like, unlocks only those pages and makes the change as one undo step; release it again afterwards. On the command line and in MCP every command that changes the project takes the parameter `start_revision` for that yes. Pages that a subproject holds stay locked.
- **Report blocks and pre-planning follow a renamed structure level too:** the project file (format 7) names the structure identifiers of report blocks and pre-planning segments by the id of their row as well, so renaming a level changes one row and none of their texts (fewer changes for version control, project folders and the project server). Files of the formats 0 to 6 open as before (converted when opened); an older version of OpenECraft cannot read a format 7 file, so open it with this version.
- **Renaming a structure level no longer rewrites page files:** the project file (format 6) names the structure identifiers of pages and structure boxes by the hidden id of their row instead of by text, so renaming a level changes one row of the structure data and none of the structure fields of any page file (pages with device tags of that level still change until the tags follow, a later step; fewer changes for version control, project folders and the project server). Files of the formats 0 to 5 open as before (converted when opened); an older version of OpenECraft cannot read a format 6 file, so open it with this version.
- **Structure identifiers in the file format 5:** every level of a structure identifier (`A1` and `A1.P2` of `=A1.P2`) has a permanent hidden id, and the project file holds one row per level with its own text. Renaming a level changes one row and keeps its id, also across undo, save and reload. Files of the formats 0 to 4 convert when they are opened (a copy stays as `<file>.format<N>.bak`); older versions open a file of the new format read only. Structure template files keep their form.
- **Renaming a device follows it everywhere:** after a rename of a device or of a structure level, these still named the old tag and now take the new one: wiring marks, frozen routes, control points and the laying of wires, tubes and cables, inspection results and sources, solar arrays on the plot and on roofs (device, earthing, combiner, inverters of the strings), the busbar of earth electrodes, the motor that drives a pump or compressor, the source and target of cables, and the connectors and end treatments of harnesses.
- **Renaming a structure level** also changes the report blocks and the pre-planning segments that use it.
- **Tags with the aspect `#`:** a device tag such as `#S1-K1` and a page designation such as `#S1` are accepted.
- An edit of the editor (a move, a drag, a command on one page) now costs time in proportion to the pages it changed instead of comparing and copying the whole project; a frame without an edit compares nothing.
- **3D routing follows the edits it depends on:** the routes of cabinets, rooms and line-ups that share no space are searched in groups; moving a part in one cabinet routes only its group again, the others keep their routes.
- **Overrides per property:** a property definition names the levels at which a value may
  be set (project, function definition, single object; all by default, so no existing
  property changes). A value set for the whole project (`set_project_defaults`) applies
  to every object of the property's kinds below the function definition and the object's
  own value; a value overridden on one object stays when the project default changes. The
  properties panel marks an overridden value and offers Reset to inherited
  (`reset_property`); the definition editor has a check box per level. Formats follow
  with roadmap 2.7.

- **Faster 3D view without a graphics card:** the painting order of the equipment only
  compares boxes that overlap on the screen (zoomed out on 10,000 boxes about 11 ms
  instead of 420 ms).
- **Report tables are kept between edits:** the rack elevation and the PV strings report are computed again only when the panel layout, the parts or the language changed; the other reports are computed again after every change, as before.
- **Defined properties in the editor and the tables:** the property definition editor sets
  the object classes a property applies to, a quantity with its unit group and display
  unit, bounds and a pattern; the value of a quantity is typed as `5.5 kW` or as a number
  with a unit chosen in a list. The tables of devices, cables and pages get a column for
  every property defined by the project, in the unit asked for (`table_get` takes
  `units`), edited, filled and exported as CSV like the others. The star-delta example
  gains a drive power in kW on its motor.
  A number typed into such a column is read in the unit the column shows, a CSV names the
  column by its property key, and the device list report gets the same columns.
- **Search and filters read defined properties:** Find has a kind "Properties" that matches
  the values of the properties the project defines, and the `find` command takes `property`
  (key, short name or title) and `compare` (`> 2 kW` matches 5500 W, in any unit of the
  property); the table filter accepts `power > 2 kW` as well as text, in the editor,
  `table_get`, `table_replace` and the command line. An unknown property or a unit of
  another group is refused with a message. `{prop:...}` in forms also takes short names.
- **Property values resolve through one chain:** a property without an own value takes the
  default of the function definition, then part data, then the definition default, in an
  order fixed in code; the properties panel and `get_properties` now name part data as
  its own origin (`part`) instead of `default`.
- **Forward-only file versions:** fields of a project file this version does not know
  (from a newer version or a plugin) are kept when the file is saved, at the project, its
  pages, symbols, wires and texts, devices, cables and property definitions, also in split
  projects and archives. Older files are converted when opened, with a backup of the
  original, and `convert_project` converts them without opening the editor.
- **Faster clicks in large 3D layouts:** a click in the 3D view finds the device under the
  pointer through the tree of the boxes instead of projecting the whole scene (about a
  microsecond on 10,000 boxes).
- **Smoother large 3D layouts on the graphics card:** the 3D view draws only the equipment in view
  (about a fifth to half of the vertices of a 10,000 box field, for a few tens of microseconds on
  the processor), the picture stays the same.
- **Checks say what they read:** a check of a plugin can say `"scope": "local"` or `"global"` in its answer to `describe` (default `global`), and a check in Rust can declare the part of the project it reads and then runs again only when that part changes ([plugins](docs/plugins.md)).
- **Library items are files:** a project folder holds the parts the project uses, its user
  symbols, title blocks, plot frames, macros and report schemes as readable files, one per item,
  in `library/general/<kind>/` (pretty JSON, the same bytes under every save, so they
  merge as text in git). A save rewrites only the items that changed, keeps an item file
  another program changed, and moves the items of a folder written before out of its
  `data/` files. A project archive (`.oecz`) carries the `library/` files.
- **Property paths and queries:** `query_property` finds the objects of a class whose property has a value or satisfies a comparison such as `> 5 kW` (paths like `device.rated_power`, `rated_power` or `device.part.manufacturer`; quantities are compared in SI). `define_property` takes `id`, `kinds`, `unit_group`, `bounds` and `pattern` and the type `quantity`, `list_property_definitions` shows id, kinds and unit group, and `rename_property` gives a user property a new key and keeps its id and values.
- **Commands are recorded:** a command of the Plugins tab, the command line, the MCP
  server and the website demos runs as one transaction of the project's operation log,
  named after the command and the front end. A command that fails changes nothing; the
  devices following structure boxes and the cable glands added after it are undone
  with it. Opening or replacing a project starts the log anew.
- **Property values as rows:** the values of custom and unit properties are stored as
  property rows (file format 4, converted when a file is opened) and merge per object and
  property in shared projects. Values of properties this version does not know, for example
  from a newer file, are no longer lost when the project is saved: they are kept, and
  Project information and `project_info` show their number. Redefining a custom property
  with another unit group (or a quantity as another type) is refused while it has values,
  also by a property library import, and saving a quantity property again no longer
  multiplies its default. Inserting a subproject brings the custom values edited in it,
  and revisions and project comparisons see changes of custom values.
- **Macros carry their property definitions:** a saved macro keeps the user defined
  property definitions its values use. When it is inserted into a project that lacks
  them, the project setting *Property definitions of inserted macros* (Settings ›
  Further project settings: ask, take over, do not take over) decides; the editor asks
  with a dialog, the command line and MCP take them over unless the setting is
  "never". Older macro files load as before.
- **Property catalog on the website:** `reference/properties/` lists every built-in property by object
  class and category, and a page for every property (`reference/property-<key>/`, in English,
  German, French and Spanish) gives its key, permanent id, object classes, data type, unit,
  selection list and whether it is read only; a new property gets its page with the next
  build, a test fails otherwise.
- **Polish texts of copper bars and drilling patterns:** the checks of copper bars and
  busbars, the drilling pattern report (holes, slotted holes, threads, holes and
  cutouts) and the bill of materials options of assigned parts are translated into
  Polish.
- **Title blocks from DXF and DWG drawings** (#420): `title_block_from_dxf` (a command
  of the sheets plugin, with the `content` of a DXF file; `title_block_from_file` reads
  a DXF or DWG file on the command line) makes a title block of the project from a
  block of a DXF drawing (or the drawing itself) inside a rectangle (`area`, else its
  extents): lines cut at its edges, with their weights (own, by layer, by block or the
  constant width of a polyline), polylines (their bulges as arcs of lines), circles and
  arcs as lines, texts with their alignment, height and width factor (also that of
  their text style; multiline texts on their attachment point), attributes and
  attribute definitions as the placeholders given for their tags or texts (`map`:
  `DRAWINGTITLE1={page.description};JOBNO={project}`), aligned and fitted texts fitted
  into their length, nested blocks exploded (on layer 0 their elements take the layer
  of the block reference), layers that are not plotted (off, frozen, not to plot,
  `Defpoints`) and invisible attributes left out. A rectangle lower or narrower than
  the title block area sits in its bottom right corner; a higher one needs its height
  as the frame's `title_height`. It goes in through `set_title_block` and answers its
  size and the attributes without a placeholder.
- **Copper bars in the panel layout** (#421): `place_copper_bar` places a copper bar in
  its enclosure: the middle of its start on a face (`x`, `y`, `z`) or at a connection
  point of a device (`to=-Q1:2`), the direction of its first segment (`along`) and of
  its width (`across`, by default the one for which a bend up turns the bar into the
  enclosure), the offset between the equal bars of its count (`pitch`, by default side
  by side across the bar, the busbar distance of the class rules apart; at most 16 are
  placed) and what its ends are joined to (`start_joint`, `end_joint`; `to` joins the
  start to its device); `clear` takes the place away, and a bar made anew with
  `add_copper_bar` keeps it. The bar's profile is swept along its segments and bends as
  a solid: the 3D view and the 3D exports (glTF, STEP, IFC, …) show it bent as it is
  made, and the mounting layout draws the bars placed on its face. The panel checks take
  the bars as items of the collision class *Busbar system*: collisions with the items
  (with the 3D models of devices that have one) and with the other bars, between the
  equal bars of a count, with the walls, the door clearance, the mounting plate and the
  sheets of the mounting planes, the distances of the class rules, and the ventilation
  clearances and the service space of the devices; a joined end is not checked against
  what it is joined to over its joint (as far as its end holes reach), nor the bar
  against the clearances and the class distances of what it is joined to. `copper_bars`
  lists the place of each bar.
- **Drawing of the copper bars** (#421): the new report *Copper bars* (`copper_bars`)
  lists the copper bars with profile, count, developed length, bends, holes, slotted
  holes and problems. On a report page it is drawn for the workshop, two bars a page:
  the flat pattern of each bar with its outline, bend lines, holes and slots with their
  sizes, dimensioned from the start of the bar and from its lower edge, the bent shape
  with the outer length of each segment, and the bends with angle, direction, radius and
  place in their bending order; a report form without `graphic` shows the list. Like
  every report page it is in the PDF and DXF exports; a page output to another project
  draws the bars of the project it comes from.
- **EPLAN symbol definitions from a project export** (#398): given an EPLAN project
  export (PXF, known by its content whatever its extension), `import_eplan_symbols
  --path <export.epj>` reads the symbols of the symbol libraries it carries and adds
  them as the definitions `user:eplan-lib:LIBRARY:NUMBER:VARIANT` that give the
  placements of window macros their connection points: the connection points with
  their directions and the graphics of each variant, Y down. `--symbols` names the
  symbols (`IEC_symbol/20/0`, `SPECIAL/70` for all variants); without it the tool reads
  the masters its parts' macros could not map that the project has no definition of,
  so definitions drawn by hand stay, and with `--refresh` also the project's
  definitions. A definition of the same key is replaced, so a changed library symbol
  is refreshed (the command `merge_symbol_definitions` adds it under a new key
  instead), and the result names the replaced keys. The drawing plugin's command
  `import_eplan_symbol_definitions` does the same with the text of the export, so the
  editor and other plugin hosts can run it. Only the symbols asked for are parsed: a
  project export of 400 MB is read without a tree of the whole file.
- **Every drilling pattern of an EPLAN part, front cutouts of plate devices** (#417):
  the EPLAN parts reader took only the part's own drilling pattern. It now reads every
  `constructionPosition` with its offset: the first further pattern of cutouts only is
  the part's front cutout (`front_cutouts`, part data `Front cutout`), the others (rear
  connection, turned by 90°, further cutouts) are kept in its mounting data
  (`patterns`), also when their definitions are in files of their own beside the parts
  XML. A device on the mounting plate whose part has a front cutout gets it in the door
  in front of it, so `drilling_pattern`, `machining_plan --face door` and `cnc_program`
  of the door include the front of a circuit breaker on the plate (not for an assembly,
  which has no door), and the manufacturing checks cover them also in a door with
  nothing mounted in it; a part's door cutout stays its cutout when it is mounted in the
  door. The part editor draws the front cutouts in its preview and has a table of them.
- **A device fitted with a further drilling pattern of its part** (#417): a device or
  accessory takes one of the further drilling patterns of its part instead of the
  part's own (*Drilling pattern* in its properties, `pattern` of `set_panel_item`, the
  item lists the `patterns` of its part): a circuit breaker for rear connection gets the
  holes and the stud cutouts of that pattern in the plate, its hole size where the
  pattern has none. A device in the door keeps its door cutout when the pattern has no
  cutouts. A part that does not have the pattern (anymore) is drilled with its own, and
  the manufacturing checks warn about it; changing the part of the item drops a pattern
  the new part lacks.
- **EPLAN connection symbols in window macros** (#419): T-nodes, angles and double
  junctions of an EPLAN window macro become T-junctions, corners and crossings of the
  page, interruption points the interruption point symbol with their name (turned
  towards the connection point in line with them), connection definition points without
  graphic connection definition points and structure boxes structure boxes with their
  aspects, instead of unresolved placements. The arms of a connection symbol come from
  the connection points of its definition `user:eplan-lib:SPECIAL:NUMBER:VARIANT` and the
  placement's rotation, the source and targets of a T-junction from their order; without
  the definition it stays unresolved. A macro with such objects is a window macro also
  with a single device, also untagged, and inserting it (`insert_macro`, `place_part`,
  the editor) draws the automatic connections between its items, so its wires appear;
  they belong to its macro box, so updating and saving the box keep them. `place_part`
  turns and mirrors its connection symbols with the devices. With *Auto-connect* on, the
  editor also connects the connection points still free with the page.
- **Project description on several lines** (#420): `{project.description}` joined the
  lines of the project description into one, while `{page.description}` and
  `{prop:project.description}` kept them. It now keeps them too, so a job title of
  site, board and tag stands on three lines in a title block, a drawn form or a
  special text. A cell sized for one line takes the new `{project.description.line}`,
  which joins the lines as `{project.description}` did before: change own title
  blocks whose description cell has room for one line only.
- **Copper bars with hole patterns and slots** (#421): a hole of a copper bar has a place
  across the bar as well as along its segment, and may be a slot, so bolted joints with
  two or four holes across a wide bar and slots for adjustment can be entered
  (`add_copper_bar --holes "0:40:13.5 a-25; 0:40:13.5 a25; 1:200:11 s30"`: `a` the
  distance from the middle across the bar, `s` the length of the slot). The checks keep
  a web to the edges and between the holes and slots (the new rule `min_web` of
  `copper_bar_rules`, a multiple of the thickness: 0.5, at least 1 mm), and keep slots
  out of the bending zones over their whole length;
  `copper_bars` lists `across` and `slot`; the busbar machine program punches each hole
  where it is across the bar (new last column `Across`, mm from the middle of the bar,
  only when a hole is off the middle, so programs handed off before stay the same)
  and a slot with a
  punch of its size, otherwise with hits of the round punch of its width at most half
  of it apart.
- **Texts of DWG drawings keep their characters**: a DWG drawing imported as a page
  lost every character beyond ASCII (`mm²` became `mm�`), because its texts, written in
  the drawing's code page, were read as UTF-8. They are now read in the code page the
  drawing names (`$DWGCODEPAGE`), characters beyond it included.
- **DXF and DWG sheets** (#401): the DXF and DWG exports take the option *Sheets*
  (`sheets`): every page becomes a paper space layout of its own, named after the
  page, with its paper size and on the layers of the export, in a DXF or DWG of
  AutoCAD 2004 (AC1018) in millimetres that opens on the first page; model space stays
  empty. Texts keep characters beyond ASCII (`mm²`). Without it the pages stand side by
  side in model space as before. In the editor the export asks for both: a
  page left empty exports every page.
- **Symbols as blocks in DXF and DWG** (#401): the DXF and DWG exports write every placed
  symbol as a block reference, so a device is picked as one object in AutoCAD. Its
  device tag, function text, connection point designations, label and placed
  properties are attributes (`TAG`, `FUNCTION_TEXT`, `PIN_1` …) that can be read and
  edited as data, with the full device tag and the symbol as hidden attributes
  (`OEC_TAG`, `OEC_SYMBOL`). Equal symbols share a block named after its content, the
  same in every export; on sheets the blocks are defined once for all layouts. The
  option *Explode* (`explode`) writes single lines and texts as before. The DXF import
  leaves hidden attributes out.
- **DXF of AutoCAD 2004** (#401): the DXF export is a drawing of AutoCAD 2004 (AC1018)
  instead of R12, like the DWG export, in millimetres and ASCII (characters beyond it as
  `\U+XXXX`), with OpenECraft's layers by kind, its solid and dashed line types and
  the text style `OEC` (Arial) that every text and attribute uses, also on sheets.
  drawing names (`$DWGCODEPAGE`), characters beyond it included. The same holds for
  DXF files of AutoCAD 2004 and older that are not UTF-8, and the DXF file the website
  converts a DWG drawing to keeps its texts in the code page it declares.
- **Symbols from a picture** (#423): *From image…* in the symbol editor makes a user
  symbol of a PNG or JPEG picture, or of the lines, shapes and texts of an SVG drawing,
  40 mm wide with its top left corner as the insertion point; its connection points are
  then set in the editor. The command `create_symbol_from_image` (command line, MCP)
  does the same with a width and height in mm, named connection points
  (`VIN:0,8;GND:40,8`) and a library.
- **Plot frames with strips on all sides** (#420): a plot frame can repeat its row
  labels right of the drawing area and its column labels below it, above the title
  block (*Row labels also on the right*, *Column labels also at the bottom*), and keep
  its own distance of the border from the top and bottom paper edges (a 400 x 280 mm
  border on A3: 10 mm left and right, 8.5 mm top and bottom). Columns and rows, and with
  them the cross references, divide the drawing area between the strips; older frames
  stay as they were. `set_frame` takes `margin_y`, `right_strip` and `bottom_strip`.
- **Narrow lettering in title blocks** (#420): texts of title blocks and drawn report
  forms have a width factor like the texts of the pages (0.8: the narrow lettering of
  CAD title blocks), drawn so on screen and in the SVG, PDF and DXF / DWG exports, in
  the form editor's *Width factor* and as `width_factor` of `set_title_block`. The
  maximum width of a text measured its value with an estimate narrower than the
  letters the exports draw (`DRAWING SCALE` at 1.5 mm: 12.1 mm estimated, 15.7 mm
  drawn), so capitals ran over their field; it now takes the widths of the letters as
  the PDF and SVG exports draw them (Helvetica-Bold for bold texts), with the width
  factor. Title blocks imported from EPR files no longer keep a tenth of a field free
  for the old estimate.
- **Plain holes are through holes in the drilling pattern** (#417): a hole of a plain
  diameter (`Mounting holes: Ø6: …`, an EPLAN drilling position of type 1) where the
  plate takes tapped holes was listed as *Tapped hole* with an empty thread, and as
  `Drill + tap` in the NC data (CSV), although it is only drilled. The drilling pattern
  report and page now call it *Through hole*, the NC data `Drill` and the enclosure
  configurator export `through`.
- **Paste on another page at the same place** (#413): elements copied or cut on one
  page and pasted on another went to the pointer or the last point clicked, so a
  circuit moved to another page lost its place in the columns and rows. On another
  page Paste now puts them at the coordinates they had, as long as they and the
  graphics of their symbols lie in the drawing area of the page; on their own page, on
  a page that already holds them at that place, or when they do not fit, they go to
  the pointer as before.
- **Maker's enclosure models with fixing lugs** (#405): the 3D model of a maker's
  enclosure part was used only when it had the enclosure's size within 2 %, so a
  wall-mounted enclosure whose model includes its fixing lugs, hinges or lock showed
  plain walls. A model larger than the enclosure is now used when its body (found by its
  outer walls) has the enclosure's size: moved so that the body lines up with the
  enclosure, never scaled. A model of another size is still not used: the check
  *Maker's enclosure models* warns, and the answer of `add_enclosure` / `set_enclosure`
  says so (`model_not_used`: both sizes).
- **Parts files stay off the public parts server** (#402): the command line and the MCP
  server read the public parts server when no server is given, but no longer send
  changes there. `parts_import`, `parts_save`, `parts_attach`, the catalog, user and
  access tools and the other writing parts tools need a server named with `--server`,
  `OPENECRAFT_SERVER` or `parts_connect --url`; without one they stop before anything
  is sent and say so. Sign-in data (`--token`, `parts_connect` with a user and password
  or a token) are not sent to the preset server either.
- **Fuse disconnection times within their curves** (#400): far beyond its band a gG
  or aM fuse got an extrapolated disconnection time of nanoseconds (2.7e-9 s for a
  10 A gG fuse at 4 kA). The bands of the fuses now end at 4 ms, the time the
  let-through energy already took there, and a manufacturer's curve at its last time:
  a fault current beyond them is shown as `< 0.004` in *Short circuit and
  disconnection* and as `disconnection_below_curve` by `short_circuit`, and the
  disconnection and withstand checks compare that shortest time. Selectivity by the
  time-current bands no longer counts on times below it.
- **DXF / DWG import keeps curves and layers** (#399): circles, arcs and ellipses of
  an imported drawing became runs of short lines, a polyline separate lines, and the
  drawing's layers were dropped. Circles, arcs and full ellipses now stay such shapes
  (also in blocks turned, mirrored or scaled alike in x and y), a polyline one
  polyline with its bulges as arcs, a spline a polyline along its curve (from its
  control points, knots and weights) and a part of an ellipse a polyline along it. The
  layers of the drawing become layers of the project with their state (off or frozen:
  hidden, locked, not plotted) and colour; layer 0 is the page's default layer, and
  elements on layer 0 of a block take the layer of the block reference. A layer of the
  project of the same name in another case takes the elements of a drawing's layer; a
  drawing exported by OpenECraft brings its elements back to the layers they came from
  (white layers keep the default colour). The import tells
  the drawing elements and the layers (`shapes`, `layers` of `import_dxf` /
  `import_dwg`).
- **Missing 3D macros are reported** (#398): a 3D macro a part of an EPLAN parts XML
  file names (`P_ARTICLE_MACRO`) that is not found next to the file, or that has a name
  found more than once, is reported in the part's EPLAN diagnostics (import dialog,
  `import_eplan_symbols`, `parts_import`) like a missing 2D macro, instead of being
  skipped without a word. A note on the 3D macro of a part with a 2D macro is no longer
  lost when the 2D macro is read. Such a note alone does not replace the representations
  of the project's copy of the part, nor list the part among the devices of the Insert
  center.
- **A folder of EPLAN macros into the symbol library** (#398): `import_eplan_symbols
  --path <folder>` without `--part` imports every window macro (`.ema`) below the folder
  into the project's symbol library, with one report per file (symbols added, the
  report of each representation, or why the file was not read). The symbol library holds
  no 3D models: a 3D window macro imported on its own gives its model to the project
  part named with `--part` (`import_eplan_symbols --path relay_3D.ema --part ACME.RELAY`);
  without one its size and triangles are reported.
- **Workspaces per monitor setup:** the places of the main window, the windows of panes
  and the windows of projects (position, size, maximized) and the arrangement of the
  panes are kept in one JSON file per setup of the monitors (`workspaces` folder of the
  data of the app), as you move them. When a monitor is unplugged or plugged in again,
  the file of the new setup comes back by itself, with its windows brought onto a monitor
  that exists; the workspace, the ribbon and the navigator tab stay as they are.
  Desktop only, and only where the system lists its monitors (Windows so far); the
  places of dialogs are not kept.
- **Several projects open at once:** *File › Open › Open project in new window…* and
  *View › New project in new window* open a project in a window of its own beside the
  open ones; each window names its project (and marks unsaved changes with a star), the
  page of the first project stays in the main window. The panes without a project of
  their own (navigator, properties, tools) show the project of the window in front, a
  pane moved into a project's window belongs to it. Closing a window closes its project;
  with unsaved changes the window stays and says so. Desktop only: the browser has one
  window and keeps one project.
- **Project folder (`.oecproj`):** a project can live in a folder with `Name.oecproj` (name,
  file format, project ID, standards), `project.json`, `pages/`, `data/`, `documents/` (embedded
  files by their hash), `models/` and `library/` (see *Library items are files*). `convert_project` (command line, MCP) turns `.oec`, `.oecp`
  and `.oecz` files into one (a backup of a converted original stays beside it) and a folder
  exports to `.oec` (library). The editor (Save As with a `.oecproj` name), the command line, MCP
  and the project list open and save `.oecproj` files; a save keeps files that another program
  (a pull) changed meanwhile and tells so; old files open unchanged.
- **Archive of a project folder (`.oecz`, version 3):** the archive of a project opened from a
  `.oecproj` folder holds the files of the folder (`Name.oecproj` with its project ID and standards,
  `project.json`, `pages/`, `data/`, `documents/`, `models/` and `library/`, never locks, temporary
  files, journals, `.cache/`, `output/` or `history/`), written by the editor and by `archive_project`
  and `convert_project`. Opening it as a project folder (`ProjectFolder::import`) unpacks it into a
  new or empty folder and keeps the project ID; names that leave the folder are refused. Archives of
  version 1 and 2 and of projects without a folder are read and written as before.
- **Saved per operation (project folders):** a project opened from or saved to a `.oecproj` folder
  writes every finished change (also undo and redo) to the folder at once, only the files that
  changed, so Save is no longer needed and nothing is lost when the program stops. A failed write
  leaves the project marked unsaved and says so; files another program changed are kept. The
  command line and MCP write after every command. On the desktop a new project is saved as a
  project folder by default (Save and `new_project` with a path without extension); other project
  files are saved by Save as before, and the web editor keeps its single file. Limit: the files
  of one save are written one after the other and not journaled across files yet (unlike a
  split project), so a crash in the middle of a save can leave a mix of old and new files.
- **Model view pages with section, exploded view and hand dimensions:** *Layout
  space › Production › New model view page* adds a page with a parallel projection of
  the enclosure and everything in it (front, right side, top or isometric). The page
  properties cut it open at a plane (*Section*, any axis, either side), move the parts
  apart along an axis (*Exploded view*) and carry hand dimensions between two points of
  the model, measured in mm; *Section view on or off* and *Exploded view on or off*
  switch the first two on the page at hand. The settings are kept with the page
  (older files open unchanged). Commands: `add_page --kind model_view --enclosure`,
  `set_page --view --section_axis --section_at --section_flip --explode --explode_axis
  --dimension`.

- **Plot style tables and output modes:** File › Import › *Import plot styles…* reads an
  AutoCAD plot style table, colour-dependent (`.ctb`) or named (`.stb`), and keeps it in
  the project. The PDF and SVG exports print through it: the table changes the colour,
  screening and line weight of the lines (named styles follow the plot style of a layer).
  The new export option `output` prints in `colour`, `grey` or `bw` (black and white),
  also for the HTML print document; the tool `import_plot_styles` reads a table from the
  command line and MCP. Light fills of plates and panels follow the output mode alone.
- **Start page in File › Home:** the Home page of the File tab lists the recent projects
  and the example projects together; a click opens one.
- **DXF / DWG import as symbols:** `import_dxf` and `import_dwg` with `symbols` turn the
  blocks of a drawing into user symbols (library DXF), their references into placed
  symbols and their attributes into the device tag, function text, label, article and
  properties of the device (`TAG` and `NAME` set the tag by default; `attributes` chooses
  the mapping, e.g. `NAME=tag,RATING=device.technical`). Scaled or mirrored references
  stay graphics.
- **PDF/A and PDF layers:** the PDF export (File > Export, `export pdf`) has two new
  options. *PDF/A-3b* embeds every font, writes XMP metadata, the file identifier and an
  sRGB output intent (an ICC profile written by the program from the sRGB primaries, no
  third-party profile); part 3 is used because the files of document pages are attached.
  *Layers* put the drawing into optional content groups a viewer can switch, one per
  layer of the drawing and per kind of line (wires, texts, frame, cross references …).
  Stream lengths of all PDF files are now exact. To check a file with veraPDF:
  `verapdf --flavour 3b file.pdf` (`cargo test -p openecraft-core -- --ignored pdfa_passes_verapdf`).
- **Warnings instead of reconnecting moved devices:** the new wire setting "List a
  warning per line instead of reconnecting moved devices" (wire settings, command
  `wire_settings`, `warn_moved`) leaves the lines of a moved device where they are.
  The check "Lines left by a move" lists a warning for each one that still ends open.
  Off (the default), moving reconnects the lines with corners as before.
- **Layer manager:** a layer sets the line type (solid, dashed, dash-dot), line weight,
  text height, bold and italic, transparency and plot style name of its items, besides
  colour, visibility, locking and printing. Screen, SVG, PDF and DXF draw the same
  (transparency mixes the colour with the paper; in DXF the settings are on the layer
  itself). An item keeps a weight or dashing of its own. *New items go onto these layers*
  chooses the default layer of shapes, texts, dimensions and images; the layer chosen in
  the editor wins. Older projects open with the settings unchanged.
- **Cross-probing reaches the bill of materials and the PLC overview** (#266): clicking a part
  number in the bill of materials or a card in the PLC points selects its device on the page, in
  the panel layout and in the 3D view, and what is selected in the schematic or the layout marks
  the device's lines in the bill of materials and its card in the PLC points. The probed device is
  one shared state of the session (`openecraft_core::cross_select::probe`).
- **Page in a window of its own:** *View › Page in new window* (or the pane menu of the
  page tab) shows the page in a window with its own ribbon, to move to another monitor;
  every command works there and edits stay in step with the main window, which keeps
  the start page when the page was its only document. *Page back to main window* (or
  closing the window) puts it back. Dragging a tab out of the window is not done yet.
- **Wires between two points of one device** (#404): a wire from one connection point
  of a device to another of the same device (a link between two auxiliary contacts of a
  contactor, `-K1:53` – `-K1:83`) was left out of the panel wiring. It is now routed
  like any other wire, with its length, in the panel wiring report, the wiring
  checklist and the wire list (once, also where the schematic runs from the one point
  to the other and back); the 3D routing leaves it out and the 3D views draw it only
  when it is selected. Wires between two devices on one item (the coils of a valve
  terminal) are still laid and drawn in 3D. Only the same point drawn twice and points
  bridged inside the symbol stay without a wire.
- **Multi-pole single-line EPLAN macros** (#418): a single-line placement names one
  connection designation per pole and side (`1;2;3;4;5;6` for three poles) on the two
  points its symbol draws. With a definition `user:eplan-lib:LIBRARY:NUMBER:VARIANT` of
  the two points it is no longer refused for a different pin count: every point gets one
  pin per pole in the order of the designations (`1` top, `2` bottom, `3` top, …), so
  one definition serves every pole count. The designations of the pins on one point are
  written once, as `1/3/5`, instead of on top of each other (on every symbol), and are
  placed together (Property placement shows one row for them).
- **Connection point fields wide enough** (#409): the *Connection points* of the
  Properties pane showed every designation in a field two characters wide, so `X4.24V`
  or `X2:15` were cut off. A symbol with one connection point (a device connection
  point) gets a field as wide as the other fields, wider for a longer designation;
  with several, each column of the rows of four is as wide as its longest designation,
  also with the larger spacing of tablet mode.
- **Plug tag once per row** (#410): plug pins and sockets of one plug placed side by
  side in a row (same tag, at most 20 mm apart) show the plug tag only at the first of
  them, like the terminals of a strip; before, every pin and socket wrote it and the tags
  ran into each other.
- **Wire processing machine formats:** the wire processing list of a harness is also
  exported for Komax (`wire_komax`, CSV), Schleuniger (`wire_schleuniger`, XML) and
  Rittal Wire Terminal (`wire_rittal`, CSV): one wire per row in processing order with
  cut length, colour, cross-section, stripping lengths, terminals and seals; every row
  names its harness and both ends, so wires that share a number stay apart. The vendors
  publish no complete file specifications, so the column names are the commonly
  documented shape and may need mapping in the machine's import profile.
- **Faster import of EPLAN catalogs whose parts share macros**: `parts_import` reads and
  decodes a macro shared by a family of parts once for all of them, and the files of
  the parts no longer make it send the parts a few at a time. Each folder of a catalog
  is listed once when looking for the macros and pictures of its parts, which makes an
  import from a network share or a mounted folder several times faster.
- **Faster 3D view of large layouts:** both the processor and the graphics card draw
  only the equipment in view, and a click searches only it for what it picks; zoomed out
  on 10,000 boxes the processor drawing takes about 11 ms instead of 420 ms. Nothing
  looks different.
- **PLCnext export:** *File › Export* writes the PLC points as global variables of a
  PLCopen XML file (IEC 61131-10) with their `%IX` / `%QX` addresses, which Phoenix
  Contact PLCnext Engineer imports (exporter `plc_plcnext`); analog points have their
  data type, an elementary one of PLCopen or else a derived type of that name.
- **Object snaps and a spatial index per page:** *Edit > Object snap* snaps the pointer to
  endpoints, midpoints, intersections, perpendicular feet, tangent points and centres of
  wires, lines, polylines, circles, arcs and the connection points of symbols, with a marker
  and the name of the snap at the pointer (perpendicular and tangent start from the last
  point of the wire or graphic being drawn). Selecting and snapping look only at the items
  near the pointer through an R-tree of the page, so both stay under 1 ms on a page of
  50,000 objects.
- **Hidden object ids and file format 3:** every object of a project carries a
  permanent hidden id of a client number and a counter (the devices too: by tag, so a
  rename keeps it), and the project holds the table of its clients. A local install is
  client 0 with the ids 1, 2, 3 and so on; copies and pasted objects get new ids.
  Projects are written in format 3 only; files of the formats 1 and 2 are converted when
  opened and the original is kept beside them as `<file>.format<N>.bak`.
  Older versions open format 3 files and warn that saving loses data.
- **Units module:** `openecraft_core::units` knows the units of 15 groups (length, power,
  temperature, pressure, flow, ...), converts between them, reads typed values such as
  `1,5 kW` or `20 °C` (decimal point or comma, grouped thousands) and shows a value in a
  unit. It has no user interface yet; later features use it for properties.
- **PLCnext export:** *File › Export* writes the PLC points as global variables of a
  PLCopen XML file (IEC 61131-10) with their `%IX` / `%QX` addresses, which Phoenix
  Contact PLCnext Engineer imports (exporter `plc_plcnext`).
- **Wire processing machine formats:** the wire processing list of a harness is also
  exported for Komax (`wire_komax`, CSV), Schleuniger (`wire_schleuniger`, XML) and
  Rittal Wire Terminal (`wire_rittal`, CSV): one wire per row in processing order with
  cut length, colour, cross-section, stripping lengths, terminals and seals. The vendors
  publish no complete file specifications, so the column names are the commonly
  documented shape and may need mapping in the machine's import profile.
- **Arrow keys in the ribbon:** with the key tips on (Alt or F10), the left and right
  arrow keys move through every ribbon tab, wrapping around at the ends.
- **Command line (roadmap 1.17):** the status bar has a command line (Ctrl+Shift+K or
  Home › Find › Command line). Type the name of any command of the editor or of a plugin
  (`save_as`, `zoom in`, `align_items`) or a short alias (`l` line, `rec` rectangle, `c` circle, `m` move, `sa`
  save, `u` undo, and more) or a word of its title in your language, and press Enter;
  the best match is shown while you type, Esc clears. Typed points of the status bar
  also take a length and an angle: `@50<30` is 50 mm from the last point at 30 degrees,
  counter-clockwise from the right. Window selection (drag from left to right: items
  inside) and crossing selection (from right to left: items touched) were already in the
  page editor and are covered by more tests. Still open: dynamic input at the cursor.
- **Faster 3D view when zoomed in on a large panel layout:** the processor drawing of the
  3D view and the picking of a click leave out the equipment outside the view, found with
  a bounding volume tree over the boxes (`openecraft_parts::bvh`). In a field of 10 000
  boxes, a view of a part of it takes 19 ms and the whole field 420 ms. The whole field
  is still slow (ordering all pairs of boxes), and the graphics card drawing is unchanged. Nothing looks different.
- **Add pane in the pane menu:** the three-dot menu of a pane lists the closed panes
  (tools, navigators, Insert center, properties, layout panes), by area as in
  *View › Panes*, and adds the one picked as a tab beside the pane.
- **The parts server's dashboard no longer runs out of memory:** opening the web page
  read every part with its 2D and 3D models into memory to draw the dashboard, which a
  database with large models could not afford; the server was stopped by the system
  and the page answered with an error. The dashboard now counts the parts one at a
  time.
- **Internal separation of assemblies** (#416): partitions and the new **barriers**
  (covers of insulating material; *Layout space › Draw › Barrier*, `add_mounting_plane
  kind=barrier`) divide a cabinet into compartments, drawn edge on as solid strips in
  the front views and a barrier in amber in the 3D view. Each cabinet takes a form of
  internal separation to IEC 61439-2, 8.101 (1, 2a, 2b, 3a, 3b, 4a, 4b; the section
  *Mounting planes* of its properties, `set_enclosure separation=2b`), and the check
  *Internal separation* reports busbar systems, devices of functional units and
  terminals in a compartment the form does not allow; the functional units come from
  the main circuits of the schematic at the busbar systems. `list_compartments` lists
  the compartments with what is in them. A device on a busbar system may reach through
  a partition or a barrier. The industrial main distribution example declares form 2b
  for its distribution cabinet.
- **Busbar ratings** (#416): the check *Busbar ratings* compares each busbar system of
  the panel layout with the short-circuit currents at its bars: the rated short-time
  withstand current (`Rated short-time withstand current: 25 kA 1 s`, `Icw`; above it
  the energy the protective device upstream lets through counts) and the rated peak
  withstand current (`Rated peak withstand current: 52.5 kA`, `Ipk`), and the rated
  currents of the devices it feeds with the diversity factor with its rated current.
  The busbar systems of the catalog have the data. The climate panel of an enclosure
  is called *Cooling estimate (IEC 60890)*: it sizes the cooling and is not the
  temperature-rise verification of IEC 61439-1. A load calculation without loads no
  longer shows `-0.00`.
- **Assembly ratings** (#416): an enclosure, or the left enclosure of a line-up for the
  whole line-up, holds the ratings of its assembly (IEC 61439): rated current InA,
  rated diversity factor, Icw with its time, Ipk, Icc with the largest protective device
  it holds for, degree of protection and form of separation, in the panel *Assembly
  ratings (IEC 61439)* of its properties and with the command `assembly_ratings`. The
  check of the same name compares InA with the incoming protective devices, the current
  that can flow in (through them, the devices upstream or from the supply) and the
  outgoing circuits with the rated diversity factor (IEC 61439-2, table 101), and Icw
  (or the energy the protective device before the incoming terminals lets through),
  Ipk and Icc with the short-circuit currents at the incoming terminals and on the
  busbars; Icc needs a protective device at or upstream of them, not larger than the
  one it holds for. The new report *Assembly ratings (IEC 61439)* lists them for each
  assembly like a rating plate, with what it is built into. The project template
  *Distribution board (IEC 61439)* now starts with a small board: the enclosure +DB1
  with its ratings and mounting layout, the supply, an incoming fuse and three outgoing
  circuits, and the assembly ratings report.
- **Temperature-rise verification** (#416): the report and the check *Temperature-rise
  verification (IEC 61439-1)* verify every enclosure by calculation (10.10.4), with
  every circuit at 80 % of the rated current of its devices: a single compartment up to
  630 A within the permissible power loss of its enclosure part (`Permissible power
  loss: 250 W`, `Power loss at 20 K: 87.2 W`), otherwise up to 1600 A by the method of
  IEC/TR 60890, the air temperature rise at mid-height and at the top from the effective
  cooling surface, the ventilation openings and the horizontal partitions, compared at
  every device with the highest ambient temperature of its part (or the limit of the
  layout checks for devices without data). The enclosure
  panel *Temperature-rise verification (IEC 61439-1)* takes the partitions and openings
  and shows the result, the command `temperature_rise` the factors; the template
  *Distribution board (IEC 61439)* lists the report.
- **Short circuits through fuse switches and current transformers** (#416): the
  short-circuit, selectivity and load calculations follow the mains through fuse switch
  disconnectors, fuse disconnectors and the primaries of current transformers, so the
  devices behind a metering get their currents through the supply cable and their
  device upstream (the short-circuit report of the industrial main distribution lists
  every strip and breaker). A conductor ending at a smaller protective device, a tap
  from a busbar, is protected against overload by it (IEC 60364-4-43, 433.2.2). New
  catalog parts: Hager NCN miniature circuit breakers of 10 kA (the examples use them
  where 6 kA are too little) and NH1 solid links (the isolation before the generation
  meter of the metering example, whose conductors behind the 160 A coupling switch are
  now 70 mm²). The wires to the incoming fuse switch of the pump cabinet in the
  building example are 16 mm², the switch turned over beneath a higher duct.
- **Devices fed at their even connection points** (#416): the short-circuit,
  selectivity, overload and busbar calculations and the distribution board reports
  find the line side of a device from the supply instead of its designations, so a
  fuse switch or a switch turned over (fed at 2, 4, 6) protects and feeds what lies
  behind its odd connection points. The distribution busbar, the coupling switch and
  the busbar of the inverters of the metering example get their currents through the
  supply cable; its feeder of the general consumers has 63 A fuses, selective to the
  125 A fuses before the meter, and the message that its coupling switch is not
  selective to them is accepted with the reason. Accepted selectivity messages stay
  accepted when the language changes, and the commands that check a project on their
  own (harnesses, wiring, project figures) apply its check settings like the editor;
  the summary of a project on the command line counts only the open messages.
- **T-junctions turn to their wires when placed** (#395): a T-junction placed on a
  straight wire kept the direction of the tool (stem down), so a connection point
  above a horizontal wire got no wire, and on a vertical wire the T did not fit the
  wire through it. The T-junction and corner tools now turn the symbol so that its arms
  take the wires already there and, with Auto-connect on, the most connection points
  facing it (the tool's own direction where several turns do as well); the preview
  shows the wires Auto-connect will draw. Without anything to connect, the message
  says that Auto-connect found nothing instead of asking for the three wires by hand,
  and "1 connection drawn automatically" is translated into all languages.
- **Updates on macOS that cannot replace the app** (#506): an app the editor cannot
  write (started from the disk image, from the read-only copy macOS starts of an app
  not moved to Applications with the Finder, or in an Applications folder of a
  standard user) is only told of a new release instead of failing to replace it. When
  macOS refuses the replacement, the downloaded disk image is kept: *Install OpenECraft
  … by hand* in the status bar opens it to drag the new app into Applications, the
  message names the setting that allows it (System Settings › Privacy & Security ›
  App Management) and *Install update* tries again without downloading it again.
- **Windows updates with OpenECraft programs still running** (#509): the silent setup
  of an update could not close a program of the installation that went on running (the
  command line or an MCP server of an AI client, another OpenECraft window asking about
  unsaved changes), so it rolled back and the editor stayed at its version without a
  word. The setup now moves the running programs aside first: they keep running until
  they end, the new version is installed, and the next setup removes the old files. It
  writes its log to `%TEMP%\openecraft-update\setup.log`.

## [0.1.5] - 2026-12-04

- **Circuit simulation** (#263): the circuits of a project are simulated. Push buttons,
  switches and protective devices are operated, relays pick up and drop out after their
  times, on- and off-delay contacts follow, lamps light, motors run, power supplies and
  transformers feed their circuits; every potential has its voltage and every device its
  current and power (direct, single- and three-phase circuits). Values the project has no
  data for are assumed and listed (report *Simulation: assumed values*). A project keeps
  **scenarios**: steps that operate devices, let time pass and say what is expected
  (`press -S1; wait 0.2; release -S1; expect -K1 on; expect -P1 current > 0.05`); the
  check *Simulation scenarios* plays them and reports what they did not expect, the
  reports *Simulation: voltages and currents* and *Simulation: scenarios* list the
  results. Command line and MCP: `simulate`, `list_simulation_devices`,
  `set_simulation_scenario`, `list_simulation_scenarios`, `delete_simulation_scenario`
  and, step by step, `simulation_step`, `get_simulation_state`, `stop_simulation`.
  Plugins add **device models** that tell the simulation what a symbol is in the circuit
  (`Registry::device_model`, `device_models` of external plugins). The editor has a
  **Simulation workspace** (Tools › Simulation, F5 runs and ends it): the page shows the
  running simulation, live wires red, the return path blue, dead wires grey, working
  loads orange and actuated contacts green with the paths they close. A click on a push
  button presses it for a moment (Shift+click keeps it pressed), a click on a switch, a
  protective device or a sensor changes it over. The time can be paused, stepped by
  10 ms, reset and slowed down to 1/100; the pane *Simulation control* lists the devices
  with their state, voltage and current and the scenarios of the project, which are
  written, played and checked there. While the simulation runs the pages cannot be
  edited; a changed project starts at rest again. The pointer over a wire or a symbol
  reads **voltage, current and power** there, beads run along the wires in the
  direction of the current, and the pane *Timing diagram* shows the states of the
  devices over the time; Alt+click on a wire or a symbol adds its voltage or current as
  a probe. Export saves the page or all pages in the simulated state (SVG, PDF), the
  timing diagram (SVG) and the recorded values (CSV); the same are the exports
  `simulation_svg`, `simulation_pdf`, `simulation_timing` and `simulation_traces` of
  the command line, after a scenario or steps. The **PLC runs a program in Structured
  Text** (IEC 61131-3: assignments, IF, CASE, FOR, WHILE, REPEAT, the timers TON, TOF
  and TP, the counters CTU and CTD, the edges R_TRIG and F_TRIG, SR and RS) cycle by
  cycle: its inputs read the voltages of the circuit, its outputs feed it. The pane
  *PLC program* holds the program and its cycle time and lists the inputs, outputs and
  variables to watch and to set by hand; a click on an input or output on the page
  sets it too. Scenarios set and expect variables of the PLC (`set Reset on`,
  `expect Count = 3`), the project check reports a program that cannot be read, and
  the commands `get_plc_program` and `set_plc_program` read and write it from the
  command line and for AI agents. **Protective devices trip**: a circuit breaker, a
  fuse or a motor protection switch with a part carries an overload for the time of
  its characteristic and opens a short circuit at once; the short-circuit current of
  the supply point limits what the mains deliver. **Faults** are put into a device
  with the right mouse button in the pane *Simulation control* or by the steps of a
  scenario (`fault -M1 short`, `fault -K1 open`, `fault -P1 earth`, `repair -M1`): a
  short circuit, an interruption or an earth fault. **Diodes and LEDs** conduct in one
  direction only, and a motor that runs shows whether it turns forward or in reverse
  (`expect -M1 forward`). **Motions**: what the circuit moves takes its time and
  actuates its position switches. A cylinder of the fluid plan extends while the coil
  of its valve is on and goes back by its spring or by the second coil; the position
  switches linked to it are actuated at the ends of its way. A project adds motions of
  its own (a slide, a part on a conveyor, a level: pane *Simulation control* ›
  *Motions*, commands `set_simulation_motion`, `list_simulation_motions`,
  `delete_simulation_motion`) with the devices that move them, the time for the way
  and the part of the way each position switch is actuated on. The pane shows where a
  motion is and puts it there by hand, the timing diagram draws its way, and scenarios
  put and expect it (`set -MM1 100`, `expect -MM1 on`, `expect Slide > 50`). A position
  switch put by hand stays until its motion passes it.
  **Cables lose voltage**: a core of a cable with a length and a cross-section has the
  resistance of its conductor, what it feeds gets less voltage and a relay behind too
  long a cable does not pick up; the pointer reads the loss in volts and percent, and
  the report *Simulation: voltage drop of the cables* lists it. **Motors start**: a
  motor takes its starting current (property *Starting current ratio* or `Locked rotor
  current` of its part, otherwise 5 times the rated one) until it has come to its speed
  in its *Run-up time*, and a motor that is **blocked** (`fault -M1 blocked`) keeps it
  until its protective device trips. **Contacts bounce** with the option *Contacts
  bounce when they close* (pane *Simulation control*, command `set_simulation_options`):
  a contact that closes opens and closes twice more within the *Bounce time* of its
  device. **Pressures and flows**: the fluid power plans are calculated with the
  circuit. Sources, pumps and compressors feed their lines, 3/2, 4/2 and 5/2 valves
  follow their coils, non-return valves, flow control valves and pressure regulators do
  their work, and a cylinder moves by the pressures on its piston as fast as its valves
  and hoses let it (properties *Piston diameter*, *Piston rod diameter*, *Stroke*, *Flow
  rate*, *Operating pressure*). Hoses under pressure are red and vented ones blue, the
  pointer reads pressure, flow and the speed of a piston, Alt+click records the pressure
  of a hose, and the report *Simulation: pressures and flows* lists them. The symbol of
  the 5/2 directional valve shows its positions by its port numbers (1 to 2 at rest).
  The **demo project** (example
  *4 · Conveyor with PLC and control cabinet*) has a PLC program, a part that travels
  on the conveyor past the proximity switch and four scenarios; the **website** runs
  the simulation live (*Simulate* in the schematic demo: click the push buttons on the
  page, read voltages and currents under the pointer, play the scenarios). The
  documentation has a chapter [Circuit simulation](docs/features/simulation.md), and
  the texts of the simulation are translated into all 20 languages.
- **AI subscriptions in the assistant**: the AI assistant of the desktop editor also
  works with a Claude, ChatGPT or Gemini subscription instead of an API key. *Settings ›
  AI assistant › Add an AI service* offers *Claude subscription (Claude Code)*,
  *ChatGPT subscription (Codex)* and *Gemini subscription (Gemini CLI)*: the editor runs
  the agent program installed and signed in on this computer for each request, so it
  never sees the account. The program reaches the open project only through the tools of
  the editor (an MCP endpoint of its own), its changes wait for approval like those of
  the assistant, each request stays one undo step, and a chat goes on with the session
  of the program.
- **Split projects in the web editor**: opening the index file (`.oecp`) of a split
  project asks for its folder, and the browser reads the files of the project from it
  (other files and hidden folders such as `.git` are not read); a browser that cannot
  hand over folders says so as before.
- **Saving back in the web editor**: in Chromium browsers (Chrome, Edge) *Save* writes a
  project opened in the browser back where it came from: a project file (`.oec`), an
  archive (`.oecz`, written anew) or the folder of a split project, where only the
  changed files are written and those of deleted pages and records removed. The
  browser asks for the right to write at the first save. A save into a folder is
  refused when another program (git) changed a file it would write or remove since
  the project was opened, and a folder with a stopped save of the desktop program is
  not opened. After *Save as*, *Save* no longer writes to the file opened before.
  Other browsers download a project file.
- **Macros of EPLAN catalogs in folders below**: a parts XML file that lists the
  parts of several folders (such as a vendor's catalog of a product family next to the
  folders of its products) finds the macros and pictures it names in those folders by
  their path. Before, only the files next to it were found and the parts got the error
  "Missing EMA" instead of their macro. Only files below the folder of the XML file
  are taken, and macros of the same name in different folders stay apart.
- **Large EPLAN catalogs import with little memory** (#408): `parts_import` of an EPLAN
  parts XML file reads the macros, pictures and 3D models of a few parts at a time,
  merges them and uploads them before it reads the next ones, in requests of at most
  8 MB (also from the parts manager). A catalog of 132 parts with 139 macros took 2 GB
  of memory and now takes about 140 MB, the parts server about 120 MB instead of
  460 MB; the parts, files and renames on the server are the same. The parts server
  needs less time for an import:
  it reads only the file lists of a part and its history to see which files are left,
  searches the database for unused files only when a change drops a file, and reads
  and writes the models of a part at once (the same import now takes 15 s of its
  processor time instead of 31 s, importing it again 24 s instead of 119 s).
- **Faster start of the parts server**: on start the server deletes files no part
  refers to. On SQLite it now finds the files still in use in one pass over the parts
  and their history instead of one pass per file, so a server with thousands of
  attachments (macros of a vendor package) starts in seconds instead of not coming up
  for many minutes.
  Imports get faster for the same reason: a change of many parts with attachments
  makes one pass instead of one per file.
- **3D macros of current EPLAN versions** (#398): the meshes of EPLAN 3D macros with
  normals, as most macros saved by EPLAN 2026 and 2027 have, are read. Their parts got
  no 3D model before, and the import said their bodies had no mesh this version reads.
- **History retention of the parts server**: how much history each part keeps is a
  setting now, `--history-keep` (default 20, as before) and `--history-max-age-days`
  (no limit by default), also as `OPENECRAFT_HISTORY_KEEP` /
  `OPENECRAFT_HISTORY_MAX_AGE_DAYS` and `history_keep` / `history_max_age_days` in the
  configuration file. The newest entry of a part always stays; lowering the limits trims
  the history at the next start. Administrators trim it and compact the database at
  once with *Compact database* on the web page (*Export and backup*) or in the parts
  manager (*Users*), the command line tool
  `parts_compact` (optionally with lower limits) or `POST /api/v1/compact`; files only
  the removed versions used are deleted, and SQLite makes the compacted copy while the
  server goes on serving, so that large EPLAN imports no longer leave gigabytes of old
  versions behind.
- **Compressed parts database**: the SQLite storage of the parts server keeps the part
  data, models and macros, the history and the files (EPLAN macros, XML, text; images
  and archives as they are) compressed with zstd. Databases of earlier versions are read
  as they are; *Compact database* compresses their rows. **This is one way:** a server of
  an earlier version cannot read a database (or a `GET /backup` file) this version wrote,
  and would hand out compressed bytes as files, so take a backup before updating if you
  may need to go back to an earlier version.
- **SolidCraft designs** (#387): the native files of the parametric CAD SolidCraft
  (`.sc`) are read and written wherever 3D files are. A part takes a design as its 3D
  model (part editor, parts manager, Autodesk Vault): the bodies of the model SolidCraft
  keeps with the design, placed by its components, B-rep faces tessellated from their
  exact NURBS form, mesh bodies as they are. The panel layout and the harnesses are
  exported as designs (*Panel layout in 3D (SolidCraft)*, *Harnesses in 3D
  (SolidCraft)*; exports `solidcraft` and `harness_solidcraft`): a component per
  enclosure or harness with a coloured mesh body per item, z up. The data portal files
  `.sc` files as 3D models.
- **Readable T-junctions**: the wire to the second target of a directed T-junction now
  bends into the junction's diagonal instead of starting at its point, so the branch
  leaves the through wire at an angle and no longer looks like a small triangle. The
  diagonal takes the wire's colour (wire colours by potential, two-colour wires) and
  its selection; a wire between two T-junctions on neighbouring grid points bends at
  both ends. The variants in the Properties pane and the T-junction tool show the same.
  Crossings and bridges are drawn as before.
- **Contact images that can be placed** (#386): the contact image of a thermal overload
  relay no longer lies on the conductor of its third pole: coils and overload relays draw
  it right of all their connection points. Dragging the contact image of a selected
  symbol places it by hand, *Reset* in *Property placement* puts it back.
  *Connections › Cross references…* draws contact images below the symbol or at the
  bottom of the page (a symbol can have its own place), and *Also for other devices with
  auxiliary contacts* gives motor protection switches, circuit breakers and the other
  main functions a contact image of their contacts too. Commands `place_contact_image`,
  `set_cross_references --contact_image_place --contact_image_devices`.
- **Order data in the device list** (#363): the device list and the panel legend show
  the manufacturer, type number and order number of a device's parts (columns
  *Manufacturer*, *Type number*, *Order number*, shown when a listed part has a value;
  in report forms and drawn forms as `{Manufacturer}` …). A device with several parts
  has one row per part, its own values in the first row and its tag in every row; the
  form option *Leave repeated values of the first column blank* shows the tag once.
- **Structure overview, cable totals and duct and rail totals** (#354): three new
  reports. *Structure overview* lists every structure identifier and page aspect code
  (`=POWER`, `+CAB1`, `&EFS` …) with its description and the number of pages and
  devices that use it, in the order of the page tree: the legend at the front of the
  documentation. *Cable totals per type* sums the cable lengths per part, or per type,
  cores and cross-section, for ordering from drums. *Duct and rail totals (stock bars)*
  sums the cut lengths of the wiring ducts and mounting rails per part and gives the
  bars to order: of the part's `Stock length`, of the length of a part sold by the piece
  or of the panel rule *Stock length*; the panel rule *Busbar systems in the duct and
  rail totals* (`panel_rules --busbars_in_totals`) lists the busbar systems in it too.
  The check of profiles longer than the stock takes
  the length of a part sold by the piece too. Report names `structure_overview`,
  `cable_totals`, `ducts_rails_totals`.
- **Copied PLC symbols stay analog** (#388): a copy of the PLC analog input or output
  made in the symbol editor kept its drawing but became a PLC digital input, with bit
  addresses (`I0.0`) instead of words (`IW64`). A PLC connection point now carries its
  signal type (digital or analog input or output), which a copy keeps and the symbol
  editor sets for a symbol of the function *PLC connection point*. Copies made before
  get theirs back there.
- **Parts server behind Cloudflare Access**: with `cloudflare_access` in the access
  settings the parts server signs users in with the token of a Cloudflare Access
  application (Entra ID or another identity provider): it checks the signature with
  the team's keys, creates the account of the user at the first request and takes its
  groups from the token; the users list shows when Access last signed each one in.
  `--trusted-proxy` (`trusted_proxies`) counts failed sign-ins
  for the client a reverse proxy such as cloudflared names. See
  [docs/access-control.md](docs/access-control.md). The project server takes the same
  setting and `--trusted-proxy`: its web page and a web editor on the same host sign in
  through Access, and the desktop editor signs in with *Sign in with Cloudflare Access*
  in the project server settings; a user the server knows needs no user name for
  locks. The servers fetch the keys of Access at the start, refuse changes that
  pages of other sites send with the cookie of Access (behind a trusted proxy that
  rewrites `Host`, its `X-Forwarded-Host` names the host asked for), and keep email
  addresses for the users of Access when users register themselves.
- **Remembered parts-server sign-ins**: the editor and the parts manager save the sign-in
  of a parts server in Windows Credential Manager (*Remember sign-in*, removed by
  *Sign out*); the command line and the MCP server use it when no token is given.
- **Sign-in with Cloudflare Access** (managed OAuth): the editor and the parts manager
  show *Sign in with Cloudflare Access* when Access in front of the parts server asks for
  a sign-in (in the data portal and in the server settings of the parts management,
  which also gained the user name and password of the data portal); the web browser
  opens the sign-in of the identity provider (e.g. Entra ID),
  and the sign-in is kept in Windows Credential Manager and renewed, one program at a
  time. *Cancel* ends the wait for the web browser, and the other functions stay usable
  meanwhile. The saved sign-in comes before a token typed in, as Access lets no other
  token through. The command line and MCP sign in with `parts_sign_in_access`
  (`parts_sign_out_access`) and use it for every request, also when a token of the
  server is given (`OPENECRAFT_TOKEN`); a refusal of Access says to sign in. The sign-in pages must be
  https, and a sign-in is never sent to another server when its address is edited.
- **Servers and web editor under a path**: `--base-path /parts` (`base_path`) lets the
  parts server and the project server answer under a path, for a reverse proxy that sends
  the whole address on (one Cloudflare Tunnel hostname for all of them), and still at the
  root. Their web pages and the web builds of the editor and the parts manager use
  relative addresses; the editor's Docker image takes `OPENECRAFT_BASE_PATH`.
- **Server pages behind caches**: the web pages of both servers name their scripts,
  styles and logo with the hash of their content (`common.js?v=…`), so browsers and a
  cache in front such as Cloudflare keep them for a year and never mix a new page with
  old scripts; a version that is not the one of the file served is not kept. Behind Cloudflare Access the page shows the user Access signed in
  instead of its sign-in form; *Sign out* ends the sign-in of Access.
- **Servers of a hosted web editor**: `partsServer` and `projectServer` in `config.js`
  beside the page (`OPENECRAFT_PARTS_SERVER_URL`, `OPENECRAFT_PROJECT_SERVER_URL` in the
  Docker image) are the servers the web editor and the web parts manager start with,
  e.g. `/parts` for a parts server on the same host. A server address the user never
  changed gives way to them, and the requests of the web builds send the cookies of
  their own site, so servers behind the same Cloudflare Access as the page work with
  its sign-in.
- **Part pictures in symbols** (#367): the symbol editor's tool *Part picture* draws a
  placeholder for the product picture of a part of the device, as fields are for texts:
  the picture of its main part, of the part at a position of its parts list or of the
  part assigned to the function, fitted into the placeholder keeping its aspect ratio,
  centred and upright. One symbol so shows the picture of any part on overview, network
  or bus pages; a part without a picture shows a fallback image of the symbol, or
  nothing. Drawn on the page and in PDF and SVG exports (DXF: its frame); a changed
  picture of the part shows up at once.
- **Cross references of interruption points with the device they land on** (#364):
  *Connections › Cross references…* sets the text of the cross reference of
  interruption points as a pattern with placeholders: `{ref}` (the reference as before,
  the default), `{page}`, `{column}`, `{label}`, `{device}` and `{device.short}` (the
  device the conductor reaches first from the counterpart: a terminal, plug pin or
  device connection point) and `{pin}` (its connection point, `1:a`, `3@2`), so that
  `{device.short}:{pin} {ref}` shows `-XD1:1:a /3.2`. A placeholder without value drops
  its separator; a point can have its own text in its property *Cross reference text*.
  Command `set_cross_references --interruption_text`.
- **PDM document links stay with their page:** the document number, revision and state
  a PDM system gives a page belong to the page itself, no longer to its name, so pages
  of different structures with the same name (`=A1/1`, `=A2/1`) each keep their own and
  a page keeps its link when it is renamed or moved to another structure or document
  kind. Report and configurator pages generated again keep the links of the pages they
  replace. Exchange files name pages by their full name; an import also finds a page
  renamed or moved since the export. A link of an older file belongs to the one page
  with its name and moves to it when an import changes it; links no page or several
  pages have are kept and the check names them. Projects with links by page are saved
  in file format 3.
- **Letter codes of the project's own** (#358): *Structure management › Letter codes ›
  Codes of the classes* lists every letter-code class with the letters of its symbols
  and its code, and the codes can be changed there (`-QA1` for a contactor, `-SJ1` for a
  push button): the scheme becomes the project's own, starting with the codes of the one
  chosen before, and a project template passes it on to the projects created from it.
  Commands `list_letter_codes` and `set_letter_code`; `renumber_devices --letter_codes`
  first gives the devices whose letters do not fit the code of their class.
- **Macros from the command line and MCP** (#360): `save_macro` saves items of a page
  or a whole page as a macro, or a further variant of one, in a macro library file with
  the project data it uses, as the editor does; `list_macros` and `delete_macro` show
  and remove the macros and variants of the file; `insert_library_macro` inserts one of
  its macros in a variant. `insert_macro` takes a library too, with the macro's name and
  variant; both place a window macro as a macro box, as the editor does, and insert a
  page macro as a new page. `make_macro` returns a macro as JSON.
- **Macros keep their strip, plug and PLC data** (#361): a copied selection or window
  macro carries the order, jumpers and levels of its terminals, the pin order of its
  plugs and the PLC cards of its points with their stations. Inserted terminals and
  pins take the next free numbers in that order, with the jumpers under new numbers and
  the spare terminals on a new strip; a jumper to a terminal outside the macro is left
  out. A plug the project has already gets a new tag, like a device, instead of growing
  past the pins of its part; PLC points on a card the project has take its next free
  addresses, and a card the project lacks is added with its station.
- **Report pages of plugins in exports** (#366): the rows of a plugin's report may say
  which page they lead to (`targets` of the answer to `report`), so a table of contents
  built by a plugin is clickable in the PDF like the built-in one. A frozen table keeps
  where its rows lead (`links`, page ids). The PDF of a project archive now has the
  report pages of the loaded plugins too; a report page whose plugin is not loaded and
  that has no frozen table says so instead of staying empty. Every request to an
  external plugin names the language the texts are generated in (`lang`).
- **Meter cabinet wizard and the rules of the grid operators** (#265): *File › New ›
  Meter cabinet wizard…* plans a meter cabinet and its distribution from a few answers
  (site and grid operator, building, units, general supply, heat pump, charging points,
  PV) and creates the project: single-line diagram, main supply with the meters,
  circuit pages, the cabinets with their panels and devices, bill of materials. It works
  out the meter places, selective main circuit breakers, main switches, circuits and
  module spaces without a manufacturer, then takes the parts of the manufacturer chosen
  for each role (cabinet system, selective main circuit breakers, protective devices,
  surge arrester), generic ones where it has none. Grid operator profiles (national
  rules of Germany after VDE-AR-N 4100 and the TAB 2026 with the additions of seven grid
  operators, national entries for Austria, Switzerland, the Netherlands, France and
  Spain, the areas of 93 German, 14 Austrian and 17 Swiss grid operators by postcode,
  town or region) are
  JSON data with their documents and the day they were checked; a postcode or a town
  suggests the operator, else the one serving most of the postcode's region, and an
  operator missing from the list is entered by name (a profile of the project's own with
  the national rules). The wizard reminds that the user answers for the correctness of
  the rules and the part data. The new check *Grid operator rules* compares any project's
  meter cabinets with them. Meter cabinets, panels and device roles are read typed from
  the part data; generic meter cabinets after DIN VDE 0603-1 and the selective main
  circuit breakers of Hager, Siemens and ABB join the catalogs, as do Hager's univers Z meter
  cabinets with their meter, distribution, APZ and media panels. Meter panels carry a
  mounting rail in the connection room after the meter, where the main switches go. Commands:
  `grid_settings`, `grid_operators`, `grid_requirements`, `import_grid_profiles`,
  `export_grid_profiles`, `module_fill`, `parts_company_forms --library grid_operators`, `plan_meter_cabinet`,
  `generate_meter_cabinet`, `new_project --wizard`
  ([panel layout](docs/features/panel-layout.md#meter-cabinets-the-wizard-and-the-rules-of-the-grid-operators)).
- **AI assistant** (#337): *Plugins › AI assistant* (Ctrl+Alt+I) opens a chat beside
  the page with the AI service of your choice and your own key: Anthropic (Claude),
  OpenAI, Google Gemini, Mistral, OpenRouter, Ollama and LM Studio on this computer, or
  any service with the OpenAI interface. In *Ask* mode it reads the project and answers,
  in *Agent* mode it changes it with the commands of the plugins, the project check,
  reports and exports; every change waits for your approval (once, for the chat or
  always), every request is one undo step and *Restore* goes back to before it. The
  page shown, the selection and the messages of the check go along when you choose,
  `#` names a page or device, `/` starts a prompt, chats are kept per project, and a
  message of the check or the selection can be handed to it from their menus. Keys are
  kept in the credential store of Windows, elsewhere for the session only. Agents on
  this computer (Claude Code, VS Code, Cursor, Claude Desktop with
  `openecraft-cli mcp --attach`) can use the project open in the editor through its
  MCP endpoint. Plugins add prompts, tasks for AI assistants (`Registry::prompt`,
  `prompt` of the external protocol), offered as MCP prompts and by `list_prompts` /
  `get_prompt`; the built-in ones review the project, fix its errors, explain a page,
  draw a circuit and suggest parts
  ([user interface](docs/user-interface.md#ai-assistant),
  [command line](docs/command-line.md)).
- **The editor starts on File › Start** (#260): the start page became the first page of
  the File tab and the title screen of the editor. Every start shows it without opening
  the last project (unsaved work of the last session stays open behind it; *Settings ›
  On startup › Reopen last project* brings the old behaviour back), and so does *File ›
  Close project*. The projects opened last are listed beside the demo and the example
  projects. While no project is open, the tools that need none (parts management, data
  portal, project management, project server, Vault, plugins, help) open as windows over
  it, also when they are docked in the workspace; before, they did not show. What needs
  a project is greyed out until one is open: besides the ribbon also the commands of the
  plugins (Plugins tab, *Find a command*), the project pages of *Settings* and the
  project parts of *Parts management*.
- **Cross references name the page within its section:** *Cross references › Page of
  the target* can name a target page in the section of the page the reference is on by
  its number within the section (`/19.4` instead of `/1.4.19.4` on page `1.4.14`);
  targets in other sections keep the full name, as do
  short names that are also the full name of another page and lists of locations
  (reports, PLC overview, terminal strips, position properties). *Default for new
  projects* sets it for projects created with *New project* (user setting). Command:
  `set_cross_references --page local`
  ([schematic](docs/features/schematic.md#live-cross-references)).
- **Interruption points in a chain:** the new mode *Chain* of *Interruption points
  refer to* links a potential such as `+24V` from page to page: an outgoing point
  (arrow right or down) refers to the incoming points of the next page with the name,
  an incoming point to the outgoing points of the previous page, instead of every
  other page in a long list. Command: `set_cross_references --interruptions chain`.
- **Mounting planes in the cabinet** (#297): beside its mounting plate, its door and its
  walls a cabinet takes plates on stand-offs, partitions and swing frames
  (*Layout space › View › Mounting planes*, `add_mounting_plane`). Both sides of such a
  plane carry devices, mounting rails, cable ducts and cutouts in views of their own;
  the sheet is in the 3D view, the 3D exports, the drilling pattern and the NC data, the
  stand-offs in the bill of materials (M6 stand-offs of 10 to 200 mm are in the
  catalog). Wires and cables to a device on a plane are routed in 3D round its sheet or
  through a cutout in it and through the cable ducts of the plane, so their lengths are
  those of the real way; a wire from the door runs along the door and over its hinge,
  then through the space to the plane. Cable ducts on the walls of a cabinet are ways
  of the 3D routing too. A swing frame is checked for the room it needs to swing out,
  what leaves it is led past its hinge with a loop, and *Layout space › Show › Swing
  frames out* swings it out in the 3D view with what is mounted on it. The tools
  *Layout space › Draw › Plate on stand-offs*, *Partition* and *Swing frame* place a
  plane with a click on a face of the cabinet in the 3D view; the plane selected there
  is moved, set to its distance and resized by its grips. 19-inch parts
  are mounted from the rear of a rack on its rear rails (`mount_in_rack` with `side`
  `rear`, or *Insert › 19-inch part* with the rear wall shown). The new example
  *Cabinet with a plate on stand-offs* shows it. A project that uses mounting planes is
  written in the newest file format; older versions cannot open it, and from this
  version on a file of a newer format that cannot be read says so
  ([panel layout](docs/features/panel-layout.md#mounting-planes)).
- **Wiring follows the mounting plate where it is:** in an enclosure whose mounting
  plate is not at the usual place (a maker's enclosure with its own mounting origin, an
  open assembly), the wires along the plate, the ways of the door wires, routing paths
  and reservations drawn over the plate and the heights above the floor were measured
  from the usual place of a plate. They now take the plate where it is.
- **Letters in PDF bookmarks:** the bookmarks of a PDF export, its document title and
  the names of embedded files keep letters outside Western European scripts (`ł`, `ő`,
  `ч`, `Ω`, CJK) and dashes, which readers showed as `?` or other letters; the text
  on the pages was right already.
- **Document kind of a page (`&`, IEC 61355):** a page can carry a document kind as
  the fourth part of its designation (`=F1+MC&EFS/3`). Its codes are project data in
  the structure management, in the order of the pages: DCC of IEC 61355-1 (a template
  with examples), ICC of IEC/ISO 81355-1 or a customer list. It names the page in cross
  references, PDF bookmarks, page selections (`&EFS`), title blocks
  (`{page.document}`, `{page.document.description}`, `{page.designation}`) and the
  table of contents; devices do not inherit it. The new *Page tree* chooses the levels
  of the pages grouped by structure (e.g. `=` → `+` → `&`) in the navigator, on the web
  page of the project server, in the PDF bookmarks and the table of contents; page
  numbers can count per designation (`&EFS/1` and `&EMA/1`), and *Sort pages by
  designation* orders the pages. Projects without a document kind keep file format 2;
  older versions open the others and warn that saving loses it. Commands:
  `set_page --document`, `add_page --document`, `define_structure` with aspect
  `document`, `set_page_tree`, `sort_pages`
  ([schematic](docs/features/schematic.md#structure-identifiers-iec-81346)).
- **Letter codes of the device tags (IEC 81346-2):** *Structure management › Letter
  codes* chooses how the letters of the tags are written: IEC 81346-2:2009 with one
  letter (`-Q1` contactor) or two (`-QA1`), IEC 81346-2:2019 (`-SJ1` push button) or the
  older DIN 40719-2 (`-H1` signal lamp). New devices and cables get the code of their
  class, the check *Letter codes of the device tags* reports tags that do not fit, and
  *Rename devices* renames them with all their functions. A device has its class from
  its property *Letter-code class*, else from its symbol (user symbols get a class in
  the symbol editor), else from the product group of its part, so black boxes and
  devices of the panel layout are checked too. Plugins add schemes of their own, also
  with classes of their own (`Registry::letter_scheme`, `letter_schemes` of external
  plugins). Commands `letter_schemes`, `list_letter_classes`. The symbols give the letters of the edition of 2009 instead of the
  older ones (diode `-R`, solenoid `-M`, valve coil `-QM`, brake and thyristor `-Q`,
  inductor `-R`, optocoupler and transistor `-K`); the contactor of the pump station
  example is `-Q2`
  ([schematic](docs/features/schematic.md#structure-identifiers-iec-81346)).
- **More aspects, levels and types:** pages, structure boxes and tags carry a
  functional assignment (`==`) and another aspect (`#`) too. Identifiers with levels
  (`=A1.P2`) are a tree in the structure management and in the device navigator, and
  renaming a level renames the levels below. The device navigator groups the devices
  by their type (`%`, the type aspect of IEC 81346-1:2022; `list_type_designations`):
  the type set in the device's property *Type designation (%)*, else the type number
  of its part. A device can carry further reference designations, one in each other
  structure it belongs to (*Further reference designations*, `=B2-K5`): the device
  navigator shows it there too, and the device list shows them and the own types.
  Projects that use the new aspects or letter codes are written in file format 3. New
  structure templates for a manufacturing line, a power supply system and a building.
  The website explains reference designations and the letters of the edition of 2019.
- **Auto-connect wires every pole** (#338): placing or moving a multi-pole symbol
  such as a 3- or 4-pole main contact under another one drew a wire for the middle pole
  only, because the outer poles of the wide symbol were taken to face sideways. The
  connection points on the top and bottom edge of a symbol now face up and down
  however wide it is, so every pole is connected.
- **The editor keeps the values it shows** (#365): a number field with limits put a
  value outside them back into the limits as soon as it was shown. Selecting an element
  of a title block moved it into the 400 × 32 mm area, so a cover page built as a title
  block reaching above its area lost its pictures (an image got a height of 0); opening
  an imported plot frame with a wider margin or more columns than the fields offer
  changed the frame. Positions in forms are no longer limited to the area, and no field
  of the editor, the panel layout or the part editor changes a value until it is edited;
  the limits apply to what is typed or dragged.
- **Large pictures no longer end the program:** a logo, a page image or a part picture
  larger than the graphics card takes as a texture (8192 or even 4096 pixels on old
  drivers) ended the editor, also on every start while the last project was reopened.
  Such pictures are now shrunk for the screen; prints and exports keep the file.
- **A wire from a connection point is not joined to a wire running across it** (#317):
  where terminals are staggered by one grid step, the wire from the side of one terminal
  runs across a connection point of the next. A wire drawn from that point used to
  branch off the passing wire, so both potentials became one and a connection dot
  appeared. A wire ending on the connection point of a device now belongs to that point
  only; a wire that runs across it is connected there only by a connection symbol. A
  wire end on a wire elsewhere still makes a T-connection.
- **Every cable definition line gets its own cable** (#373): after a line was drawn,
  the cable definition tool kept its cable, so the next lines across other wires were
  tagged with the same `-W` number, found no free core and renaming one of them renamed
  them all. The next line now continues the cable only while it has free cores (a cable
  chosen with *Draw another line for this cable* that is not full yet); otherwise it
  makes a new cable with the next free tag.
- **A wire number for every wire:** for pre-cut wires the wire numbering can give
  every wire between two device connection points its own number instead of one
  number per connection (*One number per wire* in the wire numbering,
  `set_wire_numbering --per wire`): a connection looped from A over B to C gets two
  numbers. The schematic, the connection list, the wire list, the checks, connection
  definition points and the number in a wire's properties follow the setting
  ([connections](docs/features/connections.md#wire-numbers)).
- **Page names several pages share:** pages of different structures may have the same
  name (`=A1/1`, `=A2/1`). A command, an export (`--page`, `--pages`), a property object
  (`page:1`) or a subproject that is given such a name refuses it and lists the full
  names, instead of taking the first of the pages; a full name several pages have (merged
  projects) is refused too. The full name of a page names it as before, and commands such
  as `set_page` now take full names too. An import of change requests (CSV or JSON) that
  gives such a name in *Pages* is refused before it changes anything.
- **Title bar of the system:** *Settings › Appearance › Use the title bar of the system*
  gives the main window on Windows and Linux the title bar of the system back. Some
  graphics drivers draw a window without it shifted, with a black edge at the top and
  left and clicks that land below the mouse pointer
  ([#339](https://github.com/nilres/OpenECraft/issues/339)). Started with
  `--system-title-bar`, the editor opens with the title bar of the system and turns the
  setting on, for a window whose clicks miss. With an Intel graphics driver up to build
  20.19 (HD Graphics 4400, 4600 and the other chips of 2013 to 2015) the main window keeps
  the title bar of the system without asking, as these drivers are known to draw it
  shifted otherwise.
- **Updates when you want them:** *Settings › Updates* chooses between *Install updates
  automatically* (as before), *Tell me of new releases, install them when I say so* (the
  status bar offers *Install update*) and *Do not look for updates* (only *File › Help ›
  Check for updates* looks). *Skip this version* passes a release over until a newer one
  is out, *Not this time* keeps a downloaded Windows setup from running when the editor
  is closed ([docs](docs/installation.md#updates)).
- **Bug reports name the system and the graphics:** the technical details give the
  version of the operating system (the build of Windows), the graphics card with the
  version of its driver and OpenGL, and which title bar the main window has.
- **Open a server project from a link:** the web editor at `…/#server=<address>&open=<project>`
  opens that project on that project server as a shared project, also with `#wiring`
  for a tablet in the workshop (`#wiring&server=/projects&open=1E62`). The address is a
  path of the editor's own site, never another server. If the project does not open,
  the dialog offers to try again, and asks for a user name when the browser has none yet.
- **Copyright notice of the symbol drawings:** the picture data of the page of a
  symbol names the copyright of its drawing (`copyrightNotice`, the line of
  `LICENSE-MIT`) beside its license; Google Search Console reported the field as
  missing ([website](docs/website.md#search-engines-and-link-previews)).
- **Distribution board overview, terminal diagram with the wiring:** the report *Distribution
  board overview* (`board_overview`) lists board by board (the cabinet a device is
  placed in, else the location of its tag) every protective device of the mains, every
  residual current and surge protective device and the main switches and switches on
  the mains as a tree – every device below the one it is fed from, so that it shows what
  a residual current device cuts off – with kind (circuit breaker, fuse, RCBO, arc fault
  detection device by the tech data `Arc fault detection: yes` of its part, …),
  type (`B 16 A`, `40 A RCD 30 mA`), phases, the residual current device protecting it,
  function text, *Spare* or what it feeds, the rooms of its circuit, its outgoing
  cables and where it is drawn; what it lists the part decides (its tech data
  `Distribution board overview: Show | Hide`, else its functions), the new device
  property *Distribution board overview* (tab *Device*) overrides it. The terminal diagram also names the devices wired directly to each
  terminal with cable and core (by default only those; a page can name all devices of
  the potential), its conductor – the outer conductor of the circuit breaker's pole a
  terminal is wired from, every N of a residual current device by its own potential –
  and the kind of its jumper, the devices as links to their page in the blue of cross
  references; a page can hide the numbers of the jumpers (`set_report_page
  jumper_numbers`) and draw the conductors in the colours of IEC 60445
  (black as printed without, the conductor written at every terminal), the jumpers lie
  on the terminals, every kind by its shape, with a legend. The new jumper kind *Busbar
  bridge* (`busbar`) is the N or PE busbar terminals sit on (PE terminals allowed, no
  jumper part); an interrupted N busbar is one busbar per section, a busbar passing a
  terminal not on it is reported, and the bill of materials counts busbars by their
  length (tech data `Busbar` of the terminal part, new part `GEN.TB-BUSBAR-10X3`).
  *Renumber jumpers 1 … n* (`renumber_jumpers`) numbers the jumpers of a strip in its order. The strip option *PE over the mounting rail* (`set_strip pe_rail`)
  connects the PE terminals of such strips of a board (the cabinet they are placed in, else
  their tags without the last product aspect); the check *Wires at terminal
  clamps* gives a hint where more wires end at one clamp of a terminal than it takes;
  the new symbol *Terminal with four connection points* (`term_4`) takes two wires a side.
  The import of Elektroplanung makes its fuse overview sheets pages of the distribution
  board overview, which replaces the report *Fuse overview* of the import (pages of it
  in saved projects open as the overview) ([#277](https://github.com/nilres/OpenECraft/issues/277)).
- **Translations of terminal texts:** "Strip" is the terminal strip, not the stripping of
  a wire, "Level" of a terminal no fill level (the measured variable of process
  engineering has a text of its own) and the saddle jumper no plug-in jumper in German,
  French, Spanish and further languages.
- **Report pages show what is wanted:** the page properties of a report page choose the
  groups shown (boards, strips … ticked one by one or as a pattern), the columns (a
  tick each; with the graphical form, chosen first, those the graphic can leave out), the
  aspects of the device tags, the tree of a report that has one and the graphical form
  or the table (`set_report_page`), each page its own; a tree is drawn with lines from
  branch to branch, texts too long for their column are wrapped (long words between
  their syllables with a hyphen, by the rules of the language). The rows of the
  distribution board overview link to their device by its cell only, in the blue of
  cross references. The page properties open as a tab beside the properties at the
  right and show the page chosen.
  *Continue on following pages* (`continue_report_page`) adds pages for the rows that do
  not fit and removes them when the rows shrink, optionally every group on pages of its
  own; a page after the first is named after it (`S3`, `S3.1`, `S3.2` …). Report blocks can follow the project the same way (*Follows the project*): they
  are generated again after every change that changes their pages, in the undo step of
  that change, and their pages stay where the user moved them.
- **The start page after discarded changes:** with *Settings › On startup › Show the start
  page* the editor no longer opens the project of the last session behind File › Start
  when its changes were discarded on closing. Unsaved work the editor kept (the window
  was not closed through the dialog) still stays behind it.

## [0.1.4] - 2026-11-29

- **Lower title blocks:** a plot frame sets the height it keeps for its title block
  (*Title block height* in the frame dialog, `set_frame --title_height`; 0 keeps the
  standard 32 mm). A one-row title block of 16 mm sits on the bottom border and the
  drawing area reaches down to it, instead of floating 16 mm higher. The check *Title
  blocks and plot frames* warns when a title block is taller than its frame keeps, and
  `list_title_blocks` gives the height of every title block and the height every frame
  keeps.
- **Installation plan pages of existing buildings from the page view:** *Start › New
  page › New installation plan page* lists the levels of the buildings that have rooms
  and adds the page of one of them, or with *All levels of …* a page for every level
  that has none yet (command `add_installation_plan_pages`)
  ([panel layout](docs/features/panel-layout.md#installation-outlets-switches-lights-and-their-circuits)).
- **Installation plan pages are edited by dragging:** with the select tool a device is
  dragged along the walls of its room or across its ceiling, a door or window along its
  wall and a wall of a room across itself, on the page itself. A door is grabbed at its
  gap, leaf or swing, and the walls of rooms that share a wall move together. What lies
  under the pointer and what was clicked is marked. The change is made in the layout, so
  the floor plan and the 3D view follow
  ([panel layout](docs/features/panel-layout.md#installation-outlets-switches-lights-and-their-circuits)).
- **Projects of Elektroplanung:** projects of the freeware program *Elektroplanung*
  (`.epr`) are opened as a project (*File › Import › Import project of another
  program…*, *File › Open*, `import_project`): the plants as functions, the sheets as
  pages, the symbols of the file as project symbols with their drawing and connection
  points, wires, busbars, terminals with their levels, references, drawings, texts and
  pictures. The title block of the file is the title block of the pages; the cross
  references and the fuse overview are report pages (device list and the new report
  *Fuse overview*). Contacts with the tag of a coil become its auxiliary functions,
  wires are joined exactly where the file names a connection, and a wire that ends on a
  reference goes on at the reference of the other sheet that points back. Sheets larger
  than their page are scaled down on request (`fit=true`): the dialog of the import says
  how many sheets do not fit and by how many percent each reaches over its drawing area
  (`import_project --inspect` on the command line). On request (`rooms=true`) the
  floor plans among the sheets become a building of the layout: a level with the
  rooms, doors and devices of each sheet, whose page is then the installation plan of
  that level and follows what is moved in the layout; the import window says how many
  rooms, doors and devices each floor plan holds. A message lists what the file
  holds and the project does not. Plugins can add importers of further project files
  (`Registry::importer`, with parameters `Registry::importer_with`, with what to know
  about a file before the import `Registry::notes`; requests `import` and `import_notes`
  of external plugins)
  ([#277](https://github.com/nilres/OpenECraft/issues/277),
  [data exchange](docs/features/data-exchange.md#projects-of-elektroplanung),
  [file format](docs/epr-format.md), [plugins](docs/plugins.md)).
- **Grips in the symbol editor:** a selected element of a symbol shows grips like the
  shapes of a page: rectangles are resized at their corners and edge middles, images at
  their corners (keeping their aspect ratio), lines and polylines move their points,
  circles change their radius. A round handle turns the element in steps of 15° (1°
  with Alt held), and the properties take the width and height of rectangles and
  images and the length of lines
  ([#329](https://github.com/nilres/OpenECraft/issues/329)).
- **Grips in the other drawing views:** the title block editor and drawn report forms
  resize rectangles, images and QR codes at their grips, lines at their ends, and turn
  lines and texts with a round handle; their properties take width, height and length.
  An outline of the field wiring is selected at its edge, moved, reshaped at its corners
  and turned. In the panel layout a selected cutout or opening, and a routing path or
  reservation selected in its list, is changed at its grips; in a room's floor plan the
  corners of the room are dragged (both walls follow) and the selected inner wall at its
  ends.
- **A dialog after every import of parts:** importing a parts file (CSV, JSON, BMEcat,
  EPLAN XML, EDZ, the ZIP package of an enclosure configurator) ends in a dialog
  instead of a box that disappears. It lists the parts and, for each of them, what it
  got: function templates, connection points, drilling pattern, picture, 2D front
  view, 3D model and the representations of its EPLAN macro, and what could not be
  read (a 3D macro without a mesh, connections missing in the symbols of a macro, a
  macro the file lacks). *Show in parts management* opens the part there. A failed
  import says why, and *Report a bug…* opens the bug report filled in with what the
  import knows about the file: its kind, the files of an archive, the versions of
  its macros and the parts with their problems; the file itself is not sent
  ([#280](https://github.com/nilres/OpenECraft/issues/280)).
- **Part models from EDZ, STEP and SVG files:** an EDZ file whose 3D macro was written
  by EPLAN 2.7 or 2.8 gave its part no 3D model; its mesh is read now. Where a part has
  no 2D front view of its own, the *Graphics* tab, the connection points and the data
  portal show the one of its EPLAN macro, as the panel layout draws it. STEP assemblies
  written by SolidWorks place their parts where they belong (they were placed the
  other way round and came out scattered). An SVG file imported as 2D front view is
  read with the transforms of its elements and groups and with its Bézier curves, and
  the view is the drawing instead of the page it lies on, so that a view exported from
  FreeCAD's TechDraw fits the part
  ([#280](https://github.com/nilres/OpenECraft/issues/280)).
- **Share links:** *File › Copy share link* copies an address of the web editor that
  holds the whole project (`…#project=…`, compressed): whoever opens it sees the
  project in the browser, with nothing uploaded, as the part of an address after `#`
  stays in the browser. The desktop editor opens such a link given as its argument;
  the command `share_link` writes one on the command line and for MCP clients
  ([user interface](docs/user-interface.md)).
- **More on the website:** common control circuits explained with the sheets of the
  example projects (self-holding circuit, direct on line and star-delta starters,
  frequency converter, electro-pneumatic control), each opening in the live demo;
  reference tables of the trip curves of circuit breakers, the utilisation categories
  of IEC 60947, cable designations after HD 361, ferrule colours after DIN 46228-4 and
  AWG to mm²; comparisons with KiCad, SOLIDWORKS Electrical and ProfiCAD; exercises for
  schools with questions, answers and solutions. Every symbol of the library can be
  downloaded for KiCad, the whole library as one KiCad symbol library, and releases
  pack it for KiCad's Plugin and Content Manager ([releasing](docs/releasing.md#kicad-packages)).
- **Parts without function templates protect:** a part from the EPLAN Data Portal
  comes without function templates, so a circuit breaker or motor protection switch with
  such a part had no rated current for the sizing of its wires, the protection and the
  check. When no part of a device has a protective template, its main part (the first
  that is no accessory) now takes the protective function of the symbol the device is
  drawn with, if it has no function templates at all; accessories and a part whose
  templates name other functions do not protect, and a fuse base without templates is
  left to its links.
- **Rated voltage and current in the parts table:** the parts table of a project has
  the columns *Voltage* and *Current*, editable there, with `table_import` and as the
  properties *Voltage* and *Current* of the part. A part from a portal without technical
  data, such as the EPLAN Data Portal, gets the rating the sizing of wires and the
  protection read from it (`16 A`, `400 V AC`); a value they cannot read (`16`) is
  refused (`400/690 V` is read), and applying a portal update keeps a rating the new
  revision does not carry.
- **PLC overview:** every input and output has a row of its own again (the rows of
  several points ended up side by side in one row), an address used more than once is
  shown in red with the cause, and a new start byte or slot of a card readdresses it at
  once. Analog inputs and outputs get word addresses (`IW0`, `IW2`, …) instead of bit
  addresses, continue the prefix and size of the card's own (`AIW0` → `AIW2`, `AID0` →
  `AID4`), are typed *Int* / *DInt*, readdressed on cards without digital points of the
  same direction, converted with the address scheme of the station and exported with
  their direct addresses (`%IW64`). A new card starts after the bytes the other cards
  use instead of at `I0.0` / `Q0.0`, and an address used twice on one card is reported
  by the check ([#311](https://github.com/nilres/OpenECraft/issues/311)).
- **Upright texts at interruption points:** the name and the cross reference of an
  interruption point can be turned, so that those at the ends of vertical conductors
  read from bottom to top along the conductor. *Turn along a vertical conductor* does it
  in the automatic placement, `place_interruption_texts` takes `along`, `label_angle`
  and `xref_angle` for a text of its own angle. The PDF, SVG and DXF exports and the
  editor draw them turned, the cross reference stays a link to its page, and projects
  without angles load as before
  ([#315](https://github.com/nilres/OpenECraft/issues/315)).
- **Terminals with one designation on several levels:** the level of a multi-level
  terminal can be set on the terminal symbol (`set_terminal` with `id` and `level`, a
  terminal number typed as `3@2`, the new field *Terminal level* of the properties,
  `level` in the project file), so that terminals with the same designation on several
  levels of a block stay separate: each is a terminal of its own in the netlist under
  its key `3@2`, the strip lists it on the block of its designation, and the references,
  the terminal connection diagram, the KiCad netlist, the search and the terminals table
  call it `-X1:3@2`. Jumpers belong to the key of a terminal, where the last symbol with
  the designation used to win, and follow it to another level. A designation takes its
  levels from the strip or from its symbols, not both; the check reports mixed levels, a
  block with two terminals on one level and levels in the file that are not 1 to 9 (they
  count as no level, as 0 does; one that is no whole number up to 255 is left out when the project
  is saved). The terminals table, `set_properties` and the properties show the key of a
  terminal and take what is written there as its key, so a bare number takes a level of
  its own back to 1; the designation of a terminal keeps a level of its own. A
  placed terminal strip takes the length of its blocks after a change of level (also
  from the terminals table), after
  `set_strip` with `order` or `spares` and `renumber_strip`, and after a new designation, a
  number of spare terminals, moving, sorting and
  renumbering in the terminal strip window, instead of spreading them over the old
  length; accessories leave it as it is, and `set_strip` with an
  order it refuses changes nothing. `symbol_json` (the answers
  of `place_symbol`, `update_symbol` and the like) always has `level`.
  For projects without levels on their symbols, reading and renaming stay as they were;
  what changes: typed input such as a terminal number ending in `@1` to `@9` right after
  a designation is a number with a level (`@1` takes a level of its own back to 1), and
  in the terminal strip window and the properties it is taken with Enter or when the
  field is left; the level field of the terminal strip window offers levels up to 9 (it stopped at 4) and
  hands its level over when dragging stops or the field is left; and the check warns
  about a block with two terminals on one level, also when the levels come from the
  strip.
- **Cross-select between the schematic and the panel layout:** *View › Cross-select
  mode* (`Ctrl+Shift+X`) keeps the selections of the page, the panel layout and its 3D
  view in step, both ways and across the windows of panes, for devices, terminals,
  wires and cables. *Show in schematic* (`Ctrl+Shift+E`, in *Layout space › View* and
  the right-click menu of the layout) goes from the layout or the 3D view to the main
  function of a device, the wires of a connection or the cores of a cable; *Show in 3D
  view* (`Ctrl+Shift+D`) and *Show in panel layout* take cables and wires too. Ctrl +
  click on a cross reference of a coil or a contact selects the contact or the coil it
  names, and a double-click on a cross reference follows it. *Settings › Keys and
  gestures › Mouse* chooses what a double-click on a device does: open its properties
  or show it in the other view. What one view deletes is no longer selected in the
  others; *Delete completely* (`Ctrl+Delete`, also in the right-click menus of the
  layout and the 3D view) deletes a device from the whole project: its functions on
  all pages, its places in the layout and its device data (command `delete_device`)
  ([#266](https://github.com/nilres/OpenECraft/issues/266),
  [user interface](docs/user-interface.md)).
- **Exchange with KiCad and FreeCAD:** a board designed in KiCad becomes a device of
  the project from its netlist (*File › Import › Import KiCad board as device…*,
  `import_kicad`): a device box with a connection point for every pin of its
  connectors, the nets of the board written at the pins, and a part with the size of
  the board. The devices and potentials of a project are written as a KiCad netlist
  for the PCB editor, the symbols as a KiCad symbol library, and KiCad symbol
  libraries (`.kicad_sym`) are read as user symbols. The panel layout is written as a
  FreeCAD macro that builds it with a named solid per device; devices moved in FreeCAD
  come back from the saved document (`.FCStd`). Both tools have a connector in the
  enterprise integration, with the review of changes and the conflict detection of
  the others ([#264](https://github.com/nilres/OpenECraft/issues/264)).
- **Several monitors:** pane menu › *Open in new window* shows a pane in a window of
  its own that moves to another monitor, maximizes and goes full screen (`F11`,
  *View › Full screen*); a window holds several panes as tabs or side by side, *Move to
  window* and *Back to main window* move them on, closing a window puts its panes back.
  *View › 3D view in new window* does it for the 3D view, *Page beside the 3D view*
  shows the page and the 3D view side by side on one monitor, *Split right* /
  *Split down* in the pane menu put any tab beside its tabs. The windows belong to their
  workspace and open where they were, also in saved workspaces and when the app starts
  again: on the same monitor with their size, maximized or full screen as they were,
  also on monitors of another scale (an upright monitor at 100 % beside a 4K monitor at
  150 %); the main window no longer opens off screen or tiny after the app was closed
  while minimized. *View › Gather windows* brings them back after a monitor was
  disconnected. The keys of the commands work in every window, *Show in 3D view* goes
  to the 3D view where it is
  ([#268](https://github.com/nilres/OpenECraft/issues/268), [user interface](docs/user-interface.md)).
- **One title bar:** on Windows and Linux the main window no longer has the title bar
  of the system above the quick access row: the row is its title bar. Dragging it moves
  the window, a double click maximizes it, *Minimize*, *Maximize* and *Close* are at its
  right end and the edges of the window resize it. The windows of panes keep the title
  bar of the system ([user interface](docs/user-interface.md)).
- **More room for the 3D view:** the door is opened with *Door open* in the row of
  buttons of the 3D view (and *Layout space › Show*), its angle is in the menu of a
  right click; the title of the panel layout's 3D view (`+CAB1 · 3D`) is drawn over the
  view and explains itself in a tooltip; the details of the current wire or item in
  the wiring and mounting assistants can be hidden
  ([#268](https://github.com/nilres/OpenECraft/issues/268)).
- **The website is easier to find:** its pages tell search engines the way to them
  (main page, section, page), the page of a symbol names its drawing as a picture that
  is free to use, and the main page names the site, the project and its screenshots,
  in the language of the page. A link to the page of a symbol, a symbol category or
  an example project shows a picture of its own in chats and social media: the
  symbol, or the first schematic page. The sitemap names the day a page last changed,
  and with a key (`OPENECRAFT_INDEXNOW_KEY`) the Docker image tells Bing, Yandex and
  other search engines of changed pages at once (IndexNow). `llms.txt` lists the pages for
  language models, an address without a page gets one that leads on, in the language
  of the browser, and the site and the web editor have a `favicon.ico`. The web editor
  has a title and a preview of its own for search results and links, a `robots.txt`
  and, with `OPENECRAFT_SITE_URL` of its Docker image, its canonical address
  ([website](docs/website.md#search-engines-and-link-previews)).
- **Cross references are followed in the editor:** Ctrl + click on a cross reference
  (the key that opens links) opens the page it names; the reference of an interruption
  point selects and centres its counterpart. While the key is held, the pointer is a
  hand over a cross reference. Until now only the PDF export linked them.
- **Ferrules for AWG wires and more colour codes:** a wire end gets the smallest
  ferrule that takes its cross-section instead of none where the size is not one of
  the catalog: 14 AWG or 2.08 mm² the ferrule of 2.5 mm², 18 AWG the one of 0.75 mm².
  Cross-sections are read in AWG (`14 AWG`, `AWG 2/0`) and kcmil too; before, `14 AWG`
  was read as 14 mm². The ferrules go from 0.14 to 50 mm² and come in the colour codes
  DIN 46228-4 (the colours of UL 486F), NF C 63-023 (French) and the special colour
  series (*Ferrule colour code* in the panel layout settings,
  `set_ferrules --color_code`). The new check *Ferrule sizes* names the wire ends no
  ferrule fits, which were left out of the bill of materials without a word; an end
  chosen *Bare conductor* is not reported. The examples keep their conductors above
  16 mm² bare, as they were
  ([#288](https://github.com/nilres/OpenECraft/issues/288)).
- **Undo no longer crashes the Buildings pane:** undoing or redoing the placing of an
  installation device while the tab *Electrical installation* was open crashed the
  editor, because the pane read the circuits of the netlist of the state before. The
  project is now analysed again right after *Undo* and *Redo*.
- **Discord server:** the community of OpenECraft meets on its Discord server
  ([discord.gg/hC4FRJt2fk](https://discord.gg/hC4FRJt2fk)) to ask questions, show projects and talk with
  the developers. The README, the issue chooser of GitHub and the website link it:
  a card on the main page and *Chat on Discord* in every footer, set by `community`
  of `config.js` (`OPENECRAFT_COMMUNITY_URL` of the Docker image; empty hides the
  links) ([website](docs/website.md)). New releases and videos are announced in its
  `#announcements` channel ([releasing](docs/releasing.md)). The editor has a
  Discord button beside *Report a bug*; its cross hides it, *Show the button of the
  Discord server* in the settings shows it again.
- **Own end brackets on terminal strips:** an end bracket part in the parts list of a
  terminal strip (product group `End bracket`) is the one the strip's automatic end
  brackets use, with its width and 3D model, in the panel layout, the glTF export and
  the bill of materials. Fixed: they always took `GEN.EB-35` from the tech data of the
  terminal parts ([#291](https://github.com/nilres/OpenECraft/issues/291)).
- **Bill of materials sums each currency:** when the parts of a project are priced in
  several currencies, the bill of materials ends with one sum per currency, each
  naming its currency (`8.86 EUR`, `10.00 USD`), in every format of the report. Fixed:
  all totals were added up into one sum without a currency
  ([#287](https://github.com/nilres/OpenECraft/issues/287)).
- **DXF downloads out of the search index:** the Docker image of the website sends
  the DXF drawings of the symbols with `X-Robots-Tag: noindex`; a search engine
  fetched each one and listed it as a page it does not index
  ([website](docs/website.md#docker-image)).
- **Insert center finds abbreviations:** the search also finds symbols, macros, devices
  and unplaced functions by common abbreviations and synonyms of their names, such as
  `RCD`, `RCCB` or `FI` for the residual current device, `MCB` or `LS` for the circuit
  breaker, `SPD`, `PSU`, `PLC` or `VFD`, also in translated names and part descriptions
  (*Fehlerstromschutzschalter*); the tooltip of an entry lists its keywords
  ([#273](https://github.com/nilres/OpenECraft/issues/273)).
- **Devices on the door shown in 3D:** *Show in 3D view* centres the view on a device
  on the door where the opened door holds it, also in the mounting assistant. Fixed:
  the door opened, but the view was centred on where the device is with the door closed.
- **Colours of part models in the glTF export:** a part's 3D model painted in several
  colours keeps them in the glTF file, a primitive with its material per colour,
  instead of one colour for the whole device; the drives of machines keep theirs too
  ([#290](https://github.com/nilres/OpenECraft/issues/290)).
- **Thermal simulation of an open mounting assembly:** an assembly without enclosure
  walls is no longer calculated as a closed box. Its plate stands in the room air: the
  heat map has only the plumes rising above the devices, no warmer inside air and no
  stratification, the climate calculation asks for neither cooling nor heating, and
  the hot spot of the checks is told against the room air. `panel_thermal` gives the
  model it used (`enclosure` or `open_assembly`), `climate` gives `open_assembly`
  ([#289](https://github.com/nilres/OpenECraft/issues/289)).
- **Close project:** *File › Close project* (Ctrl+Shift+F4) closes the open project,
  asks to save unsaved changes first, releases the pages of a project of the project
  server and closes its schematic pages, panel layouts and tool windows: the start page
  is left alone, and the commands that need a project wait until one is opened or
  started ([tutorial](docs/tutorial.md#1-a-new-project)).
- **Door opening angle and orbit direction of the 3D view:** the door of an enclosure
  opens as far as chosen, from 90° to 180°, beside *Open door* / *Close door* and in
  *File › Settings › Appearance*, so that it no longer blocks the view onto the
  mounting plate. The settings also invert the direction a drag orbits the 3D view,
  to the side and up or down. Both are kept like the other user settings
  ([user interface](docs/user-interface.md)).
- **Buttons for the view settings in the 3D view:** a row of buttons at the top of the
  3D view switches the settings of *Layout space › Show* at a click: wires, duct fill,
  heat map, open cable ducts, walls in front, line-up and all enclosures, for a room
  also the ceiling, open walls, installation zones, PV modules and the whole building.
  *File › Settings › Appearance › View buttons* hides the row. The *Show* group folded
  in a narrow ribbon has an eye as its icon instead of the wire symbol of *Wires*.
- **Typing the length of a rail or duct:** the length of a mounting rail or cable duct
  and of a wall in the panel layout is applied when the field is left or Enter is
  pressed, no longer at every key, and a length below the cross-section no longer turns
  the rail or duct round (typing `100` gave 10 mm, [#259](https://github.com/nilres/OpenECraft/issues/259)).
- **Semiconductor components:** diodes, LEDs, transistors, thyristors, triacs, optocouplers
  and the bridge rectifier have a category of their own in the Insert center and the
  function definitions instead of being listed under *Passive components*; the diode of
  the shipped catalog is in the product group *Semiconductors*.
- **Wires and cables without cable ducts are tied into bundles:** in a cabinet without
  cable ducts on its mounting plate, and in a room without cable trays, the 3D routing
  lays thin wires and cables that go the same way together, as a bundle held by cable
  ties, instead of each on a way of its own a cell beside the next, and keeps them to
  the mounting plate (the back) and the side walls of the cabinet where it can.
  Clearances and bend radii are kept as before; conductors thicker than a quarter of a
  cell of the routing grid keep a way of their own. The 3D view draws the bundles with
  their cable ties, the bundle list and `list_routing` count them. Cabinets and rooms
  with cable ducts are routed as before
  ([panel layout](docs/features/panel-layout.md#3d-routing)).
- **Drag and drop from the Insert center:** a symbol, device or unplaced function
  dragged from the Insert center or the navigator onto a schematic page is placed there
  once, and the tool in use stays (a click still starts a place tool). Symbols can also
  be dragged from the tile view. Fixed: dropping a symbol placed nothing.
- **Installation plan pages:** a new page type prints the installation of one level of
  a building, or of some of its rooms, with the column and row strips of the frame: the
  walls of its rooms with doors and windows, the room names, the cabinets
  and distribution boards standing in the rooms (distribution board symbol with their
  name), the devices
  with their installation symbols (turned towards their wall) and tags, the connections
  of the circuits and a legend of the circuits in their colours, at the scale of the page
  (cut off at the edge of the drawing area) or fitted onto it; in the PDF a symbol links
  to the installation page of its circuit.
  *New installation plan page* in the tab *Electrical installation* of the *Buildings*
  pane, the page type in the *Page properties*, `add_page kind=installation_plan` and the
  options `tags`, `circuit_colors`, `connections`, `room_names`, `rooms` and `tag_parts`
  (the aspects of the device tags shown, e.g. only `-X1.6` of `=SD1+F1-X1.6`), `legend`,
  `legend_at`, `room_descriptions`, `tag_size`, `room_size`, `legend_size` (font sizes in pt),
  `symbol_scale` and `cabinet_scale` (symbol sizes in %) of `set_page` (only on
  installation plan pages, rooms only of the page's level, all options checked before
  any is set);
  rooms show the description of their location identifier (*Description* in the room's
  properties); long legend texts are wrapped inside their column (a word too wide by
  characters) so that they stay inside the frame, a legend above or below the plan takes
  at most half of the page and notes the circuits that do not fit; devices of circuits
  the legend does not list stay black; the caption writes the scale as the page
  properties do (`1 : 50`)
  ([panel layout](docs/features/panel-layout.md)).
- **Plan symbols from the symbol library:** installation plan pages and the site plan draw
  every device with a symbol of the library (IEC 60617-11), turned towards its wall: the
  plan symbol of its part (*Plan symbol* in the part's mounting data, `set_plan_symbol`,
  `plan_symbols`) or the one of its kind and subgroup, chosen by whole words of its
  subgroup, number and description (two-way, intermediate and blind
  switches, dimmers, double socket outlets, wall and recessed lights …). 23 new
  installation symbols: single, triple, switched, splash-proof and CEE socket outlets,
  intermediate, series and blind switches, wall, recessed, spot and emergency lights,
  device connection, data and antenna outlets, heating element, room thermostat, motor,
  fan, door intercom, bell, smoke alarm and window contact
  ([symbols](docs/features/symbols.md)).
- **What's new and version history:** at the first start after an update the editor
  shows the new features of the versions since the one used last in the window *What's
  new in OpenECraft*. *File › Help › Version history* (also on the Help tab) shows the
  changes of every version again in the Help pane: one page per version, grouped by
  series, with an overview of all of them ([user interface](docs/user-interface.md)).
- **MCP tools say what they do:** every tool of the MCP server has a title and the
  annotations `readOnlyHint`, `destructiveHint` and `openWorldHint`, so that a client
  knows which tools only read (`list_…`, `get_…`, `check`, `parts_search` and others),
  which may change or remove what is there and which reach the parts server, Autodesk
  Vault or an external plugin, and asks its user accordingly. An external plugin says it of a
  command with `effect` (`read`, `add` or `change`) in its answer to `describe`
  ([plugins](docs/plugins.md)).
- **Searching enclosures:** the *New enclosure* dialog searches the enclosures of the
  parts database, the project and the shipped catalogs by text, enclosure system,
  manufacturer, wall or floor mounting, width, height and depth, and the field widths
  and rows of meter and distribution cabinets, sorted by part number or size; a double
  click creates the enclosure. The navigator *Enclosures and rooms* opens it from its
  context menu, on a room for an enclosure standing in it.
- **Enclosures dragged into the navigator:** an enclosure dragged from the parts
  management or the data portal into *Enclosures and rooms* is created at once, in the
  room it is dropped onto; one only on the parts server is imported first.
- **Accessories dragged into an enclosure:** an accessory dragged from the parts
  management over the 2D or 3D view of an enclosure highlights where it fits: the free
  fields of a meter cabinet for its distribution panels (such as the Striebel & John
  FV17), the faces for other accessories of the enclosure, the placed devices for an
  accessory of their part. Dropped there it is placed, or added to the device. New
  command `fitting_places`. A distribution panel comes with a mounting rail for each of
  its rows, so devices can be placed in it.
- **Imports merge into known parts:** an EDZ file of the EPLAN Data Portal (or an EPLAN
  parts XML, an enclosure package) whose part is already in the database, on the parts
  server or in a shipped catalog is merged into it instead of replacing it, found by
  its number or its order number: the import's values win, the catalog's part data
  such as fields and rows stay.
- **ABB's EDZ files:** EDZ files packed as ZIP archives (as ABB publishes its EPLAN
  data, such as the Striebel & John ComfortLine cabinets and panels) are read; large
  imports go to the parts server in several requests, files larger than it takes are
  left out and named. The distribution panels of the Striebel & John catalog have
  their number of device rows and the row spacing of ABB's data sheets.
- **Enclosures of any maker:** parts of EPLAN's product group *Enclosure* are
  enclosures of the panel layout, such as ABB's cabinets missing from the catalog;
  enclosures of the EPLAN Data Portal get their size, enclosure system and a missing
  mounting plate from their description (tested with Rittal VX25, TS 8, AX and KX).
- **STEP models of CADENAS:** STEP files that give a part its solids through a further
  representation, such as the CAD models of Rittal's enclosures, are assembled as
  they are meant to be instead of each solid at its own origin.
- **Accessories of the EPLAN Data Portal:** a part of the portal lists its accessories,
  and its details show them with their description, maker and product group.
- **Double doors:** an enclosure's door can have two leaves, each hinged at its outer
  edge; the devices on the door open with their leaf in the 3D view and their wires run
  over its hinge, a rail or duct over the joint (and a maker's door in one piece) cut
  there. Each leaf is drilled as a sheet of its own: the drilling pattern, the
  NC data and the CNC programs take it from its own corner, a straight cutout over the
  joint is cut on both leaves, and the configuration for the enclosure maker lists the
  leaves and the leaf of everything on the door. The ComfortLine A cabinets of
  Striebel & John with three to five field widths and the univers cabinet FR25S2 of
  Hager have theirs.
- **Order of the navigator:** the rooms, enclosures and buildings of the navigator are
  dragged to change their order; a bayed enclosure moves within its line-up (bayed
  again) or with it, a room onto the level of the room it is dropped next to.
- **Panels of meter cabinets as they are built:** a distribution panel such as the FV17
  is a frame on brackets with its rails behind a plastic cover with a slot for each row,
  the other panels of the field grid too; the cover can be taken off, also of all panels
  of an enclosure or of the project at once (*Layout space › Show › Plastic covers off*).
- **Joining frames in their openings:** the insulating frame CZ3 that joins two
  Striebel & John cabinets goes only into the openings of their side walls made for it;
  it is drawn with its flange and collar (a busbar connector with its busbars), and an
  enclosure is attached at it from its context menu.
- **Mounting plate from its model:** the part editor reads the separate model of an
  enclosure's mounting plate (such as Rittal's `CAD_MPL` files) and gives the enclosure
  a plate of its size, centred.
- **Project templates with parameters:** *New project from template* lists the bundled
  templates beside those of the user, which *Save as project template…* now keeps in a
  templates folder shared with the command line (in the browser in the editor's
  storage); a template of the user with the name of a bundled one takes its place, and
  *Edit template* opens one to change it. A template can ask for parameters and work
  out further values with formulas, which fill `{NAME}` placeholders in the project,
  and leave out pages by a condition (pane *Master data › Template parameters*). New
  bundled templates: *Motor starter direct on line*, *star-delta* and *reversing*,
  sized from the motor power (7.5 kW: 14.6 A, motor protection switch 10 - 16 A,
  contactor, cross-section, catalog parts) with optional report pages. Command line and
  MCP: `list_project_templates`, `template_values`, `new_project --values`,
  `save_project_template`, `delete_project_template`, `--templates`
  ([project templates](docs/features/schematic.md#project-templates)).
- **Plugins build report pages and reuse the start page:** the plugin documentation shows
  how a page kind is written in a project (`{"Report": "terminal_diagram"}` for a report
  page), and a project a plugin or a file gets wrong is refused with the place of the
  mistake (`pages[2].kind.Report: …`). A command that builds a set of pages fills the
  empty start page of a new project instead of adding a second page `1`
  ([plugins](docs/plugins.md)).
- **Wires to the door stay while it turns:** opening or closing the enclosure door in the
  3D view keeps the wires laid out side by side; the part on the door turns with it,
  the part inside the enclosure stays and the short piece over the hinge bends between
  them. Before, the wires in the ducts fell onto one line during the turn, so that some
  of them seemed to disappear (#270).
- **Wires stay on mirrored and turned devices:** mirroring a symbol in the schematic
  (key M, *Mirror*) takes the wires at its connection points along and keeps them
  square, as rotating did; where the mirrored symbol still has a connection point, the
  wire stays. *Rotate left*, *Rotate right* and *Mirror* in the properties of a symbol
  and `update_symbol rotation=… mirror=…` move the wires too, instead of leaving them
  where the connection points were.
- **A straightened wire is one wire:** when moving wires, symbols or a wire end makes
  a step of a wire disappear, the pieces in a line are joined where nothing else
  connects and pieces of no length are removed, so the wire has one segment and moves
  as one again (editor, arrow keys, *Move by*, `move_items`, `move_wire_end`). A wire
  drawn in line with another, continuing it, joins it the same way (wire tool,
  `add_wire`, `connect`, `route`). Pieces in a line the edit did not change stay
  apart; *Join collinear wires* joins those.
- **Checksums as `SHA256SUMS.txt`:** a release carries the checksums of its files as
  `SHA256SUMS.txt` too, the name launchers of other projects ask for; `SHA256SUMS`
  stays ([releasing](docs/releasing.md)).
- **Command parameters named like an option:** on the command line, a parameter of the
  command after its name is no longer taken as the option of the same name:
  `parts_connect --kind Eplan --token <token>` connects with that token instead of
  answering "access denied", and `vault_download --version <id>` passes the version
  instead of showing the program's version. Before the command, `--token` and
  `--version` stay the options they were.
- **Contact images of 3-pole main contacts:** below a coil, the contact image moves
  right far enough for its widest designations, so that `1 3 5` of a main contact no
  longer runs over the wire leaving the coil.

## [0.1.3] - 2026-11-23

- **Mounting rails in 3D:** a rail of the panel layout shows its real profile instead of
  a flat box: a top-hat rail its flanges, walls and web, perforated with a slot every
  25 mm along its whole length; a G rail its high and low side. 3D exports carry the
  profile too.
- **Rails screwed or riveted:** a mounting rail is always fixed to its face, chosen in
  its properties (*Fastening*: tapped hole, through hole with nut, rivet nut, the new
  *Blind rivet* or weld stud; `set_panel_item fastening=rivet`), never clipped or glued.
  Its fixing points lie in the slots of a perforated rail, the 3D view shows the screw
  or rivet heads, and the bill of materials lists the screws or blind rivets.
- **Drilling pattern:** the report *Drilling pattern* lists every hole and cutout of
  every face with its letter, its dimensions from the bottom left corner of the face (as
  the NC data), size, thread and operation. A *Drilling pattern* page of an enclosure
  (*New drilling pattern page*, `add_page kind=drilling enclosure=+CAB1`, also
  `kind=mounting`) draws its faces with ordinate dimensions and the legend of the kinds.
- **Door devices in 3D:** indicator lamps, pushbuttons, the emergency stop, selector and
  key switches and the buzzer show their bezel, lens, button, mushroom, knob, key or
  dome in front of the door (part data `Outside`: how far they stand out of it), their
  holder and contact or lamp block behind it.
- **Switchboard meters:** analog ammeters and voltmeters (72 and 96 mm, dial with scale
  and pointer) and digital ones (LED display) with their models; the doors of the pump
  station cabinets show the supply voltage and the currents of both pumps.
- **Heater, thermostat and rail socket in 3D:** the enclosure heater shows its finned
  heat sink and the fan behind its grille, the enclosure thermostat its red (heating) or
  blue (cooling) dial with its scale, the socket outlet for mounting rails the round
  type F socket in its front.
- **MCP server without an installation:** every release has the MCP server as an MCP
  bundle per platform (`OpenECraft-MCP-<version>-windows-x86_64.mcpb`,
  `-linux-x86_64.mcpb`, `-macos-universal.mcpb`), which Claude Desktop and other clients
  install with a double click; it asks for the project folder and the tools to offer.
  A published release enters the bundles in the official MCP Registry as
  `io.github.nilres/openecraft`, from where other directories and clients list the
  server ([command line](docs/command-line.md)).
- **Wall cabinets of Striebel & John with their panels and accessories:** the catalog
  `striebel_john` has the ComfortLine A wall cabinets of 5 to 9 rows and 1 to 5 field
  widths (A15 to A59, among them the A37, 2CPX052032R9999) and 380 parts that fit them;
  a cabinet lists the panels of its height that are not wider than it is: distribution,
  media, meter, blind and mounting plate panels, among them the complete, wired meter
  panels for electronic meters (BKE-I) and for 3-point mounting with 1 to 6 meter
  places on 1 to 3 field widths, conversion kits and combination sets, EDF
  profile rails, doors, locks and handles, flanges, joining sets, the trim frame for
  flush mounting, N/PE terminals, busbar connectors and feed-in housings, with their
  EAN and list prices.
- Sheet wires can be bent between fixed terminals, reshaped with a midpoint handle, printed and straightened again. The CLI and MCP expose the curve through the wire properties.
- **Zooming in 3D stops at what is under the pointer:** the wheel, a pinch and the key
  for closer zoom in on the solid face under the pointer (a device, the mounting plate,
  the back of the enclosure, a wall of a room), coming ever closer to it but no longer
  through it; walls seen through and hidden walls in front are zoomed through as before.
- **Control points of wires, cables and tubes:** right-click a route over the mounting
  plate, on a wall of a room or in the 3D view and *Add control point*, then drag the
  point; the route is searched again through its control points, keeping its bend
  radius and clear of everything (a wire with control points is routed in 3D instead of
  in the cable ducts). A point the route cannot be led through (in a device, outside
  the enclosure, too tight for the bend radius) is an error, drawn in red, and the route
  is laid without its control points; the status line tells the result. Only the
  route whose control points changed is searched again at once (an arc runs round the
  point meanwhile), the whole routing follows in the background. The front view of a
  room now shows the routed wires, cables and tubes seen from the face. Commands `add_control_point`,
  `move_control_point`, `remove_control_point`
  ([3D routing](docs/features/panel-layout.md#3d-routing)).
- **Resize on the page:** a selected rectangle, ellipse, image, structure box or device
  box shows grips at its corners and edges, dragged on the grid to change its size
  (images keep their aspect ratio, the connection points on a moved edge of a device box
  go with it); lines, polylines, polygons and dimensions show grips at their points,
  circles at their radius, arcs at both ends
  ([schematic graphics](docs/features/schematic.md#schematic-graphics), #217).
- **Turn to any angle:** a selected shape, image or text shows a round handle above it,
  dragged to turn it about its middle in steps of 15° (1° with Alt), with the angle
  shown beside the pointer; rectangles, ellipses and images keep an angle (*Rotation*
  in their properties) and their grips follow it. A quarter turn (*Rotate*) keeps the
  size of an image instead of stretching it.
- **Sizes and a drawing scale:** the properties of a shape show its width and height,
  length or radius, typed to change it; a page has a scale (*Page properties › Scale*,
  `set_page scale`, 1 : 50), in which the sizes of its shapes are shown and its new
  dimensions measure.
- **Layers for other projects:** the Layers pane exports the layers with their settings
  (visible, locked, printed, colour) and imports them into another project; settings
  schemes (*Export settings…*, `export_settings`) carry them too.
- **Devices that fit their busbar system:** the check *Busbar systems* warns about a
  device made for another centre distance than the bars it sits on (mounting
  `Busbar 60 mm`) and about one that does not reach all of them. The 3-pole busbar
  systems of the catalog are wide enough for their 60 mm centre distance (150 mm), and
  example 11 has its NH fuse switch disconnectors on a 60 mm system, the supply
  terminals one on each bar. The Hager NH fuse switch disconnectors (LT) and strips
  (LVSG) and the busbar terminal KS30C have the sizes of their data sheets
  ([panel layout](docs/features/panel-layout.md)).
- **Videos on the website:** the new page `videos/` lists the videos of the project's
  YouTube channel with their pictures, and the start page and every footer link it and
  the channel. The server of the site fetches the list and the pictures four times a
  day (`installer/docker/website-videos.sh`, `OPENECRAFT_VIDEOS_CHANNEL`,
  `OPENECRAFT_VIDEOS_INTERVAL`); a visitor's browser reaches YouTube only by following
  a link ([website](docs/website.md#videos)).
- **More of the website to find:** every symbol of the library has a page of its own
  (`symbols/no-contact/`, …) with its drawing to download as SVG and DXF, its data and
  the other symbols of its category, in English, German, French and Spanish. The
  documentation of the site (tutorial, installation, features, command line, plugins,
  servers) is translated into German, French and Spanish (`docs/de/`, `docs/fr/`,
  `docs/es/`). New reference tables: the letter codes of IEC 81346-2, the wire colours
  of IEC 60204-1 and IEC 60445 and the IP ratings of IEC 60529. New tools that run in
  the browser with the calculations of the editor: cable size, short-circuit current
  and the fill of wiring ducts and conduits, and the DXF and DWG viewer as converter
  pages (DWG to PDF, DXF to SVG, DWG to DXF)
  ([website](docs/website.md#pages-the-build-writes)).
- **The installation in the schematic:** a socket outlet, switch, light or heating
  element put into a room of the floor plan for a protective device goes into the
  schematic: a device with its part on the installation page of the circuit, drawn
  with a cable from the device before it. The circuits in the *Buildings* pane are read
  from the schematic, with the devices behind each protective device (through switches,
  contacts and terminals), their connections and cables; the lengths are those of the
  3D routing (estimated until routed). Devices drawn in the schematic by hand are placed
  with a click, or take an outlet, switch or light placed before. Heating elements
  (panel heaters, towel radiators, infrared ceiling panels) are put in like the other
  devices. They are also placed with a click on a wall or the ceiling in the 3D view
  (*Insert › Outlets, switches, heating*, with the protective device chosen at the top
  of the menu, whose list now fills its height). In a net with several cables each
  connection now takes the cable of the
  wires at its connection points. Commands `place_installation`, `list_circuits`,
  `place_circuit_device`, `write_circuit_cables`
  ([installation](docs/features/panel-layout.md#installation-outlets-switches-lights-and-their-circuits)).
- **Installation of a house:** circuits branch at junction boxes (each device's cable
  comes from the device chosen, *Cable from*, `from`; the cable keeps its source and
  target, which its connections and 3D route follow), three-pole protective devices
  feed CEE socket outlets, cooker connection boxes and three-phase heaters, data and
  antenna outlets and smoke alarms are placed without a circuit, a point outside a room
  puts the device on the outside of its wall, and `place_installation` takes the device
  tag, mounting height and the cable's tag, type, part, cores, cross-section and a known
  length. `place_cabinet_device` puts a device into a distribution board with the size of
  its part. CEE socket outlets, junction box lids, device connection boxes, smoke
  alarms and sauna heaters have their own 3D models. After placing, the status says
  whether the device went into the schematic and with which cable; one placed without a
  protective device goes in later with *Put into the schematic* in its properties. Fixed: with two or more devices on a breaker the first cable was missing
  from the circuit and its cores were counted on the next one; a residual current
  device behind a feeder counted as protecting the feeder and all its other circuits;
  a two-way switch was drawn as an auxiliary contact without a main function (now a
  manually operated changeover switch, symbol `co_man`); `tag` was ignored without
  `breaker` and the mounting height on the outside of a wall; a junction box counted as
  a load of 16 A in the cable sizing (now it passes on the loads of the cables leaving
  it). A two-way switch fed from another one makes a two-way circuit, with intermediate
  switches (`GEN.SW-INTER-UP`, symbol `co_inter`) between them for more switching
  points: the installation page joins their travellers, and a light without `from`
  hangs on the last switch, which also takes the lights placed before it (other devices
  stay where they are fed from; a switch after a closed pair starts a circuit of its
  own). The cables
  between the switches have four cores and carry the neutral and the protective
  conductor on to the lights; the next switch is drawn on the page of the one before.
  A blind switch is no two-way switch. The spare traveller of a two-way switch working
  alone is left free on purpose: connection points named in the new function property
  *Unused connection points* (`function.unused_pins`) are not reported as open; those of
  an intermediate switch without a last switch stay open. A junction box passes on only
  the loads behind it (cables starting there, known by their source); a single-phase
  load behind a box on a five-core feeder is computed single-phase.
- **Placing in the 3D view:** a click on a wall or the ceiling of a room places the
  part there, also outside the installation zones: near its mounting height it goes at
  that height, farther off at the height clicked. While placing, the part is shown
  see-through where it would go. Delete removes what is selected in the 3D view; a right
  click opens a menu with *Delete* and *Properties*. While the 3D routing is searched
  again after a change, the 3D view says so. A full installation page is continued on
  a new page after it (from the twelfth single-phase device of a circuit the devices
  were left out of the schematic before).
- **CEE sockets of Mennekes and a cooker connection box of Merten:** the catalogs
  `mennekes` (CEE wall sockets 27005, 5515 and 7233 with circuit breaker and RCD; 16 A
  and 32 A, 5 poles) and `merten` (cooker connection box 520427 for flush mounting), in
  the installation menu for three-phase circuits.
- **Junction boxes of Spelsberg with WAGO connectors:** the catalogs `spelsberg`
  (junction boxes Abox 025-L to 350-L) and `wago` (splicing connectors 221 and 2273). A
  Spelsberg box placed on a wall hangs there as an enclosure of the room, opened and
  routed into like any enclosure, with a WAGO 221-415 inside that is its device (a
  connector per conductor in its parts).
- **Cable glands for new cables:** a cable that leaves a cabinet and finds no free
  cable gland gets one of its size (*Add cable glands for new cables* in the enclosure
  properties, `set_auto_glands`; on by default): in the roof for a device in the room
  the cabinet stands in, in the bottom for one in the field or of a cabinet hanging on
  the wall; where that face is full, in the next face the cable can leave through
  (bottom or roof, then the sides and the rear; not a side against the next cabinet of
  the line-up nor the sides of one less than 150 mm deep, not the rear of one hanging
  on the wall or standing against it, its bottom only for a place below it, measured as
  the routing heads for it: in the room or in a cabinet there, or the wall penetration
  to another room). A cable that finds no free place is
  reported with its cabinet and why (`glands_missing`, `missing`). *Add the missing
  ones* (`add_cable_glands`) adds them for all cables at once.
- **Smaller rooms from floor plans on paper:** *Smallest room* (`min_room`) sets the
  smallest room kept by the detection (1 m² before: a WC or a closet was lost).
- **Narrow lettering:** texts have a width factor, drawn so on screen and in the SVG,
  PDF and DXF / DWG exports (`add_text`, `update_text` with `width_factor`).
- **Coloured frame artwork:** a coloured logo in the artwork of a plot frame keeps its
  colours.
- **Lights and heaters in 3D:** ceiling lights, downlights, wall, panel and emergency
  lights, panel heaters, towel radiators and infrared heating panels get generated 3D
  models instead of plain boxes.
- **Floor plan on paper in the room's floor plan:** the scan or drawing under a level
  is drawn under the floor plan of each of its rooms too (*Show › Floor plan on
  paper*).
- **Buildings pane in tabs:** *Site*, *Building*, *Roofs*, *Earthing*, *Floor plan on
  paper* and *Electrical installation*, each with the site plan.
- **A website with more to find:** the build of the website now writes a page for
  every category of the symbol library with the drawings of its symbols, a page for
  every example project with its sheets, its PDF and a link into the live demo, the
  documentation (tutorial, installation, features, command line, plugins, servers)
  and the release notes with an Atom feed (`news/feed.xml`), beside new pages with
  questions and answers, guides (terminal diagram, wire list, bill of materials, DXF
  and DWG export) and comparisons with single products. Three tools run in the
  browser with the code of the editor, nothing is uploaded: a voltage drop
  calculator, a DXF and DWG viewer and converter (SVG, PDF, DXF, DWG) and a viewer
  for EDZ and other parts files (CSV, JSON). *Copy link* in the demos writes an
  address that opens an example at a page, a place of the panel or a report
  (`?example=conveyor&page=3#studio`), and the first screen shows a screen recording of the
  demos when the build is given one, and the stars and contributors of the repository,
  which the Docker image of the website asks GitHub for every hour. New crate `openecraft-site`
  ([website](docs/website.md#pages-the-build-writes)).
- **Less for a search engine to complain about:** the Docker images of the website
  and the web editor send the license files with `X-Robots-Tag: noindex`, the page of
  the web editor has a description, and the documentation says how the reverse proxy
  redirects `www.` to the address of the site
  ([website](docs/website.md#docker-image)).
- **The public parts server is preset:** the editor's data portal, the parts manager
  and the command line connect to
  [parts-server.openecraft.org](https://parts-server.openecraft.org) until another
  server is entered (before: `http://127.0.0.1:8090`); the privacy notices name it
  ([public parts server](docs/parts-server.md#public-parts-server)).
- **Reports found by their standards:** the filter of the *Reports* pane (and of the
  website, `list_reports` with `search`) also finds a report by the standards it
  follows, ignoring spaces and dashes: `VDE 0100 600` or `IEC 60364-6` find the
  inspection and test report, `ISO 13849` the safety functions. Plugins give their
  reports search terms with `keywords`.
- **Installation plans:** socket outlets, switches and lights (new generic ceiling
  lights, downlights and wall lights, in the schematic with the new symbol *Luminaire*:
  L, N and PE) are put into the rooms with a click on the floor plan of a level
  (*Buildings* pane) and drawn there with the symbols of installation plans. The cable
  lengths and the voltage drop from the supply (feeder cables to the board, cable
  reactance) of the final circuits are worked out, checked against the rule sets and
  written into the cable list. Report *Installation circuits*, check *Installation
  circuits*, plugin `installation` (`list_breakers`)
  ([installation](docs/features/panel-layout.md#installation-outlets-switches-lights-and-their-circuits)).
- **Floor plans on paper under the levels of a building:** a scan or drawing (PDF,
  PNG, JPEG, TIFF, …) goes under a level in the *Buildings* pane, to scale (measured on
  a dimension of the drawing) and in place; *Find rooms* finds the walls, doors,
  windows and rooms in it and *Make rooms* makes them rooms of the level with their
  doors and windows. Commands `import_floor_plan`, `set_floor_plan`,
  `calibrate_floor_plan`, `detect_floor_plan`, `trace_floor_plan`
  ([floor plans on paper](docs/features/panel-layout.md#floor-plans-on-paper)).
- **Inspection and test report (IEC 60364-6 / DIN VDE 0100-600):** a report of the
  initial verification of the installation, filled in from the schematic: every
  protective device fed from the mains is a circuit, with its description, cables,
  cross-section, tripping characteristic and rated current, the residual current
  device protecting it (type, selective or not, rated residual current) and the
  highest loop impedance that passes (TN: U0 / Ia or U0 / IΔn; TT: 50 V / IΔn; IT:
  the second fault). What the project does not give is marked *missing*, not
  assumed. The results measured on site (protective conductor, insulation with its
  test voltage, loop impedance, voltage drop, RCD tripping current, tripping times at
  IΔn and 5 × IΔn, contact voltage, polarity, phase sequence, function test, tester,
  date, instrument, remark) are checked against the limits. The power supplies and
  transformers are the sources of SELV, PELV and separated circuits, with their
  insulation and the highest voltage of SELV and PELV. The report adds its data
  (client, site, installer, reason, inspector, instruments, Ze, prospective fault
  current, earth electrode resistance, main bonding, insulating floors and walls, in
  IT systems the insulation monitoring device and the first fault current, next
  inspection), the visual inspection of 6.4.2 with own items, an overall verdict
  (*Passed*, *Not passed*, *Incomplete*, *Not tested*) and a signature that any later
  change takes away. Insulation is recorded L–PE, N–PE and L–N; the protective
  conductor is shown against its resistance calculated from the cables; the fault
  current measured at the origin is checked against the breaking capacities. Every
  limit is a setting of the report with its default and source, for the edition the
  installation is verified against. Entered in the editor's pane *Tools › Inspection
  and test report* (without a project server), in *Edit in table*, with the command
  `inspection_report` and **on a
  tablet or a phone** on the web page of the project server, where reviewers and
  editors save each card without opening the project and without a lock. The report
  exports as an Excel workbook ([#215](https://github.com/nilres/OpenECraft/issues/215)).
- **Website and public servers:** the website [openecraft.org](https://openecraft.org)
  with its live demos, the web editor at
  [editor.openecraft.org](https://editor.openecraft.org), a public parts server at
  [parts-server.openecraft.org](https://parts-server.openecraft.org) (the bundled
  manufacturer catalogs, readable without an account) and a public project server at
  [project-server.openecraft.org](https://project-server.openecraft.org) (with an
  account). The packages name the website as their homepage.
- **Pages of the website for comparing and for each kind of work:** OpenECraft beside
  EPLAN Electric P8, AutoCAD Electrical and QElectroTech (`/compare/`), and pages for
  panel builders, electricians and schools (`/panel-builders/`, `/electricians/`,
  `/education/`), readable without WebAssembly and in the languages of the website.
- **MCP server for agents:** it lists the about 50 tools for schematics (about 30 kB
  instead of 260 kB for all 446) and reaches the others through `find_tools`,
  `describe_tool` and `call_tool` (`OPENECRAFT_MCP_TOOLS=*` lists all of them as
  before). Relative paths are in `OPENECRAFT_MCP_ROOT`, also when a client such as
  Claude Desktop starts the server in a folder of its own; the instructions name the
  folder, and messages show Windows paths without `\\?\`. Cables: commands
  `add_cable`, `set_cable` (type, cores, cross-section, length, description) and
  `list_cables`; `add_cable_definition` creates the cable it names; a cable part with
  other core designations (`apply_cable_part`, also in the editor's *Cables* pane)
  moves the wires to the new cores instead of leaving "core 1 is not a core of the
  cable". Without a parts server `parts_search` and `parts_get` use the project and the
  built-in catalog, and `assign_part` names similar parts for an unknown number.
- **Contributing and AI agents:** a contributing guide, issue forms for bugs, features
  and parts, and a guide with a reproducible demo for using the MCP server with Claude
  Code, Claude Desktop, Cursor or VS Code ([AI agents](docs/launch/ai/README.md)); the
  store listing of the Linux packages has screenshots.
- **Legal notice, disclaimer and privacy notice in the editor and on the servers:**
  *Help › Legal and privacy* of the editor and *Legal and privacy* of the parts manager
  show the disclaimer of OpenECraft and a privacy notice (what the application stores
  and which servers it talks to); the web pages
  of the parts server and the project server have the links *Privacy* and *Legal
  notice* and the disclaimers below the page. The operator of a web editor or a server
  sets the legal notice (*Impressum*) and an addition to the privacy notice with the
  fields of the website: `legal` of the `config.js` of a web editor or a web parts manager, `[legal]` of a
  server's configuration file, or the variables `OPENECRAFT_LEGAL_…` of the Docker
  images ([web editor](docs/installation.md#legal-notice-of-a-web-editor),
  [parts server](docs/parts-server.md#legal-notice-disclaimer-and-privacy-notice),
  [project server](docs/project-server.md#legal-notice-disclaimer-and-privacy-notice)).
- **Smaller download of the web editor:** the Docker image of the web editor
  compressed the 61 MB WebAssembly anew for every visitor, quickly and therefore to
  24 MB. The build of the image now compresses it once and nginx sends that copy:
  12 MB with Brotli to browsers that ask for it (over HTTPS), 21 MB with gzip
  otherwise. The image of the website sends Brotli copies of its module and of its web
  editor as well. `worker.js` of the web editor, which has no hash in its name, is no
  longer cached for a year, so a new image is not run with the worker of the old one
  ([web editor](docs/installation.md#docker-image-of-the-web-editor)).
- **Faster start of the web editor:** the page shows the progress of its download
  instead of a text alone. It no longer carries the texts of all twenty languages:
  those of English, German, French and Spanish are built in, the file of another
  language is fetched when the language is used (`i18n/` beside the page). The
  settings of the editor are stored as JSON, which leaves the code for a second format
  out of the page; the desktop still reads the settings stored before, the web editor
  starts once with its default settings and an empty macro library (the open project
  and the parts database are kept). A release build of the page is optimised for size
  (cargo profile `web`), which makes a search of the 3D routing 7 % slower. Together
  the WebAssembly shrinks from 61 MB to 32 MB: 8 MB with Brotli, 12 MB with gzip.
  The web builds of the parts manager (28 MB to 23 MB) and of the website's module
  (40 MB to 28 MB) are optimised for size as well; the desktop programs stay
  optimised for speed.
- **Light theme on Linux:** with the theme *System* the editor and the parts manager
  started dark on Linux, where the window system does not report the desktop's theme.
  They now take the colour scheme of the desktop from the settings portal (GNOME, KDE
  and others, also in Flatpak and snap) or a dark GTK theme (`GTK_THEME`), follow a
  change of it while running and are light without either. A theme chosen in the
  settings stays as it is.
- **AppImage updates with AppImageUpdate:** the AppImage carries update information
  (`gh-releases-zsync`) and each release has its `.zsync` file, so AppImageUpdate,
  Gear Lever and similar tools update it from the latest release, downloading only the
  changed parts. The editor's own update keeps working.
- **Report a bug from the editor:** a *Report a bug* button at the right of the quick
  access row (also Help › Report a bug… and File › Help) opens a form for what
  happened, the steps and the expected result, with a screenshot of the window and
  the technical details (version, system, language, workspace, counts of the open
  project, the last messages; no project contents), all reviewable and editable.
  *Open GitHub issue form* opens a new issue on GitHub with the report filled in and
  copies it; nothing is sent from the editor. The screenshot is copied or saved as PNG
  to attach it there.
- **Logo in the editor:** the quick access row at the top of the editor (desktop and
  web) starts with the OpenECraft logo and name, as the website and the servers' web
  pages do; clicking them shows *About OpenECraft*. The web editor's browser tab shows
  the logo too.
- **Icons without stray lines:** the icons with an ellipse (Report a bug, language,
  cable, ellipse, database) drew a thin line through themselves and their
  surroundings, and the filled ones (select, star, theme) had faint spikes at their
  points. They are now drawn cleanly in the light and the dark theme.
- **Loading screen in the web editor:** opening a large project in the browser, such as
  example 11, froze the page for up to half a minute (Firefox reported the page as not
  responding). The web editor now shows the *Opening the project* screen, as the desktop
  app does, and searches the 3D routing of the cables, which took nearly all of that
  time, in a worker of the page (`worker.js`, a second instance of the module), so the
  page stays responsive meanwhile. So it does after an edit that changes the wiring
  and after a change of the language: the analysis follows at once, the routes once
  the worker found them, as on the desktop. The examples' routings come with the page
  (`routing/`, as on the website), so an example opens in about a second.
- **Website on phones and tablets:** the console section made the page several
  screens wide and the bar was cut off on a phone. The sections now fit the screen,
  the links of the bar are a menu on narrow screens, the demos follow the width of the
  screen and say how to use them with fingers, and buttons and list rows are larger
  on touch screens. With the browser's data saver the 40 MB module is loaded with the
  first tap, not while scrolling.
- **Website in all 20 languages:** the texts of the website were translated into
  English, German, French and Spanish only; the 16 further languages now have them
  too.
- **Compressed downloads behind a reverse proxy:** the website and web editor images
  sent the WebAssembly (40 MB instead of 15 MB for the website), the scripts and the
  style sheet uncompressed when a reverse proxy spoke HTTP/1.0 to them, as nginx's
  `proxy_pass` does by default. They now compress for HTTP/1.0 too and answer with
  `Vary: Accept-Encoding`, so that caches keep the compressed and plain files apart.

## [0.1.2] - 2026-11-15

- **Website with live demos:** `website/` is a page that presents the project and
  runs it: the schematic editor and the panel in 3D as canvases, the project check,
  the reports, a console with the commands of the command line and the exports, all
  on one example project in the browser, in the 20 languages of the editor. It is
  deployed as static files (`cd website && trunk build --release`) or with the Docker
  image `ghcr.io/nilres/openecraft-website`, which serves the web editor at `/editor/`
  as well ([website](docs/website.md)); where the links of the page lead (web editor,
  repository, downloads, documentation, issues) is set in `config.js` or with
  environment variables of the image (`OPENECRAFT_EDITOR_URL`, …). The 3D routing
  of the examples comes with the page; that of a changed project is searched in a
  worker, so the page stays usable meanwhile. The demos are the editor's own code: its
  shell tables, document state and drawing views moved into the library crates
  `openecraft-shell`, `openecraft-session` and `openecraft-canvas`.
- **Legal notice on the website:** the operator of a site sets a legal notice
  (*Impressum*: name, address, email, phone, representative, register entry, VAT ID,
  responsible person, further text) in `legal` of `config.js` or with the variables
  `OPENECRAFT_LEGAL_…` of the Docker image; the footer then links to it, labelled in
  the language of the page ([website](docs/website.md#legal-notice)). The image
  writes `config.js` with a start script, so any character is allowed in a setting.
- **Privacy notice, licenses and disclaimers on the website:** the footer links a
  privacy notice (what the page does: no cookies, no tracking, nothing sent; the
  operator adds the hosting and the server logs with `legal.privacy` /
  `OPENECRAFT_LEGAL_PRIVACY`) and the license files of OpenECraft, its fonts and its
  libraries, and says that OpenECraft is not affiliated with the owners of the
  product names it mentions and comes without warranty. The page has a Content
  Security Policy that keeps it to its own address, the Docker image sends
  `Referrer-Policy` and `X-Frame-Options`
  ([website](docs/website.md#privacy-notice-licenses-and-disclaimers)). The image
  sends the WebAssembly compressed by its build instead of compressing it for every
  visitor, and the page has an icon for the home screen of iPhones.
- **Website shown before its demos are loaded, and in every language for search
  engines:** the page shows a picture of the first sheet and loads the 40 MB module
  afterwards (at the first scroll, click or key, or when the browser has time). The
  build writes the page in every language beside the English one (`de.html`, …) with
  translated title and description; with the public address the pages name each
  other (`hreflang`) and the sitemap lists them. The image logs visits without whole
  IP addresses, and links to the page are previewed with the name and a screenshot
  ([website](docs/website.md#search-engines-and-link-previews)).
- **Website for search engines and link previews:** the page has Open Graph and
  Twitter card tags, structured data (`SoftwareApplication`), a translated title,
  texts for the pictures of the gallery, which are WebP files of a fourteenth of the
  size of the screenshots, and headings in order. With its public address
  (`OPENECRAFT_SITE_URL` of the Docker image, or `installer/docker/website-site.sh`
  on a page deployed by hand) it gets a canonical address, a preview image for links,
  a sitemap and a robots.txt naming it
  ([website](docs/website.md#search-engines-and-link-previews)).
- **Automatic saving of shared projects**: a project opened from the project server
  is saved to it by itself, 30 seconds after a change and every 30 seconds while the
  work goes on (*Settings › Servers* or the *Project server* pane: on / off, 10 to
  600 s). Unfinished drags and text inputs are not sent, saves run one at a time and
  release no locks; `Ctrl+S` still saves at once. The status bar and the pane show
  *Saved*, *Not saved yet*, *Saving…*, *Waiting for the server*, *Save failed* and
  *Partly saved* apart, with the time of the last save the server confirmed. During
  an outage the changes wait, the local recovery copy is written at once (and named
  only once it is written) and the save follows when the session goes on
  ([project server](docs/project-server.md)).
- **Properties and copies of server projects** (#186): the project list of the
  *Project server* pane selects a project; *Properties…* shows its properties as
  saved on the server and changes them without opening the project (for who may
  change the project data, while nobody has locked it; only the properties are
  written, never the whole project). *Copy project…* shows the properties of the copy
  at once: a free name on the server and the title, description, company, author,
  date, revision and project properties of the original to adjust; *Create and open*
  creates the copy from the saved state and opens it, *Cancel* leaves nothing on the
  server. The original, its sessions, locks and access rights stay untouched; the
  copy belongs to who created it and starts without the original's review records,
  released revisions and baselines unless asked for. Unsaved changes of the open
  project are asked about first; a project changed on the server meanwhile is
  reported before the copy is made. The server records the project and revision a copy
  was made from. Needs the updated project server.
- **View cube in the 3D views**: the 3D view of the panel layout shows a view cube
  in its top right corner and an axis triad (x red, y green, z blue) bottom left. A
  click on a face, edge or corner of the cube turns the camera to look from there
  (26 views, the corners isometric), a drag on it orbits; its buttons turn the view
  by 90°, go back to the starting view or show everything. It replaces the buttons
  of the standard views. The 3D previews of parts (part editor, data portal,
  installation) have a small cube without labels and glide to the view clicked.
- **Who created and last changed a shared project**: the project list of the
  *Project server* pane and of the server's web page shows *Created by*, *Last
  changed by* and *Last changed* for each project (`created_by`, `created_at`,
  `changed_by`, `changed_at` of `GET /api/v1/projects`). The project server records
  the signed-in user of the creation and of every save that changes the project;
  opening, keeping a session alive and saving unchanged content do not count.
  Projects of earlier versions show *Unknown* until their next change.
- **Docker image of the web editor:** `ghcr.io/nilres/openecraft-web` serves the
  web editor with nginx on port 8080, built by `installer/docker/Dockerfile`
  (target `editor-web`) and published with the server images;
  `installer/docker/compose.yaml` starts it with both servers
  ([installation](docs/installation.md#docker-image-of-the-web-editor)).
- **Web page of the project server**: started with `--web` (or
  `OPENECRAFT_PROJECT_WEB=true`, `web = true` in its configuration file), the project
  server serves a web page with the projects the user may see and a read-only view of
  each: the pages by section or by structure, the devices with their places and the
  pages drawn as on paper, with the locks of the users working on them. Project
  managers edit the permissions of their projects; administrators get an
  administration area for the users, the access rights (access without sign-in,
  roles, grants) and the directories (Active Directory, LDAP, with a test), and a
  view of the open sessions (user, project, saves, locked pages) with the history of
  the ended ones, which the server keeps in `sessions.jsonl` of its data directory. The
  server also offers the directories over its API (`/api/v1/directories`) and tells
  the caller's user and rights in `/api/v1/info`. The page shares its sign-in, access
  administration and styles with the parts server's data portal (new crate
  `openecraft-web`), and its project views with the editor's navigator (new crate
  `openecraft-view`).
- **Shared projects recover expired sessions** (#183): the editor tells a server
  that does not answer, an ended project session (expired, or the server restarted)
  and an invalid sign-in apart. An ended session opens the project again with the
  existing sign-in, without asking for the password; your unsaved changes are put
  onto the server's current project and lock again, while changes another user
  made meanwhile (or pages they removed) win and your version is kept in
  *Project server › Kept changes*. After an invalid sign-in, signing in again in the
  Project server pane continues the project. A failed save now shows the lost
  connection at once; the pane and the status bar show the connection apart from
  whether your changes are saved on the server, and a restored connection clears the
  old connection error but not an unsaved failed save. *Keep working on a local
  copy* ends the shared session and keeps the project with your changes locally.
- **Freestanding PV arrays:** ground-mounted PV arrays on the plot, added in the
  Buildings pane (*Freestanding PV arrays*) or clicked into the site plan: rows of
  tilted tables with modules on top of each other, on rails over table beams on rammed
  posts (generic `GEN.PV-POST-RAM` and `GEN.PV-TABLE-BEAM`), free of shade in winter.
  Their modules and mounting go into the bill of materials, they have strings like the
  arrays on the roofs, their leads run through a cable trench to the devices, and the
  site plan and the 3D view draw them. Checked for arrays on each other, on a room and
  outside the plot boundary. Commands `add_pv_array` / `set_pv_array` without building
  and roof, with `stack` and `clearance`
  ([panel layout](docs/features/panel-layout.md#buildings-levels-and-shafts)).
- **Roofs picked in 3D:** a click on a roof in the 3D view shows it in the Layout
  properties, where a PV array or a roof window is added at the point clicked. The
  PV array window adds a string to the array with *+ String* beside its strings.
- **Shared saves one at a time** (#182): a save to the project server waits for
  the answer to the one before it (Save or Ctrl+S again sends the project as it is
  then), and an answer marks only what its request sent as saved: edits or Undo
  made while saving stay unsaved. Save and release keeps a page edited again
  while saving and requests its lock again. Answers that arrive out of order no
  longer take the project back to an older revision, a failed save sends and
  releases nothing more, and closing or replacing a shared project ends its
  session only after the save under way. The live project server tests run with
  `scripts/test-project-server-live.ps1` (formerly `test-cable-rename.ps1`).
- **Keep me signed in** (#184): optional project-server sign-in persistence on
  Windows using Credential Manager, separately for each server and account. The
  editor validates the saved session and reads current account rights before
  using it. Sign out preserves open work as a local recovery copy, removes the
  remembered credential and ends the account session after pending project closes.
  Change user keeps the remembered sign-in for switching back. Reauthentication
  retains pending save confirmations; stale windows cannot delete newer tokens.
  Browser, macOS and
  Linux sign-ins remain in memory only; remembering does not extend server expiry.
  Remembered sign-in requires the updated project server; older servers still
  support manual sign-in.
- **Shared saves keep conflicting local edits** (#181): when the project server
  leaves changes out of a save (locked or changed by another user), when a lock
  is refused or lost, or when another user changed a target first, the editor
  keeps your version before it shows the server's. *Project server › Kept changes*
  lists these copies to compare with the open project, take over again as an
  undoable edit (not while another user holds the lock), export as a project file
  or discard; they are stored and survive closing the app or reopening the
  project. A partial save is reported as such and never marks the project as
  saved; the unsaved-changes question mentions the kept copies. Changes still
  waiting for their lock are no longer replaced by a refresh.
- **Cable core labels** (#172): automatic text clearance from definition lines,
  wires, nearby symbols and labels; direct text dragging without selecting the
  wire first, with a hover target. Align the crossed core labels of a definition
  with a page preview, common side and clearance. Applying replaces only those
  label positions in one undo step; manual offsets retain their original meaning.
  Unresolved placement conflicts are outlined in the editor and block alignment.
  The same positions are used by screen, SVG and PDF, and by the registered
  `preview_core_labels` / `align_core_labels` commands.
  **Rendering change for existing projects:** automatic labels without manual
  offsets use the new layout, including on released pages and in PDF/SVG exports.
  Release protection prevents edits; it does not select the previous renderer.
  Saved manual offsets retain their positions. Page drawing reuses the caller's
  index and the editor shares one label layout for drawing and pointer targets.
- **Quick cable rename** (#174): select a cable definition or its label and use
  *Rename cable…* in the context menu, the properties or the cable navigator.
  The dialog selects the complete tag, validates it before applying and updates
  references across pages in one undo step. Shared projects acquire all affected
  locks first. Also available as the `rename_cable` CLI/MCP/plugin command.
  Canvas context menus stay open during a left-button press so their commands
  actually run on release.
  Session-bound snapshots keep own locks identifiable when loading concurrent
  page changes. Older servers use their GET snapshot and an authenticated status
  at the same revision, preserving own locks without guessing from user names.
  Cancelling an in-flight rename releases its new locks after the request has
  finished; existing locks and locks protecting other local edits are kept.
- **Cable core assignment** (#173): preview crossed wires, free cores and the
  assignment order from the line start. Insufficient cores or conflicting wire
  assignments leave all pending assignments unchanged and show a persistent
  check warning. Correct the cable/core list before assigning again. Existing
  assignments and cores used on other pages are preserved. CLI/MCP can inspect
  `preview_cable_definition` and explicitly `apply_cable_definition`.
  Rejected new definitions do not create unused cables. Imported core names
  without a cable are preserved as conflicts; disabled assignment buttons explain
  the reason. Interactive previews reuse the session index.
- **PV arrays in 3D:** a click on an array opens its properties (modules and their
  data, peak power, mounting and material, earthing, strings with their values and the
  lengths of their leads, problems, and its settings). The cabling of the strings is
  drawn from module to module and down to the generator junction box (`combiner`) with
  the DC main cable on to the inverter: every module's plus lead (red) meets the next
  module's minus lead (black) at a connector; *Show › See-through PV modules* shows it
  under the modules. The mounting gets roof hooks
  and an earthing point with its clamp on each rail or row of mounting bases, bonded by
  the earthing conductor to an earthing busbar (`set_pv_array` `earthing`). *Show ›
  Hide PV modules* shows the mounting. A room under the roof shown alone shows the
  arrays and the roof windows over it; roof windows are no longer covered by the roof
  seen through from outside. Example 16 places the inverter and the bonding busbar in
  the attic ([panel layout](docs/features/panel-layout.md#buildings-levels-and-shafts)).
- **Earthing and lightning protection:** buildings get earth electrodes (foundation
  earth electrode in meshes, ring earth electrode, earth rods; connected to a main
  earthing busbar) and a lightning protection system of class I - IV (air-termination
  conductors on ridges and hips or as a mesh on flat roofs, air-termination rods, down
  conductors with test joints into the electrodes), added in *Site › Earthing and
  lightning protection* (rods clicked into the site plan), with their material,
  diameter and mounting hardware (conductor holders, rod holders or concrete bases),
  selected by a click in 3D or the site plan and set in their properties, drawn in 3D and in the site plan,
  their material in the bill of materials, checked (down conductors per class, PV
  arrays in the protection angle). Commands: `add_earth_electrode`,
  `set_earth_electrode`, `set_lightning_protection`, `add_air_rod`, `set_air_rod`
  ([panel layout](docs/features/panel-layout.md#buildings-levels-and-shafts)).
- **Moving buildings:** *Site › Move buildings* is an edit mode of the site plan in which
  buildings are dragged to their places and turned by 90°, with the rooms standing in
  them.
- **Outlets, switches and heating:** the menu has tabs, a search, filters by maker and
  type and a 3D preview of the part picked; outlets and switches are drawn with their
  models in the 3D view (frames, sockets with earthing clips, tilted rockers).
- **Split projects for version control.** A project can be stored as
  a folder of small files instead of one `.oec` file: the index `<name>.oecp`, one file
  per page, one per device, part, cable and other record of the project-wide data, and
  the embedded documents and images as plain files named by their hash. Every JSON
  file is one line and depends only on the content, so a change touches only the files
  it concerns and two people editing different pages do not conflict. `convert_project
  --format oec|oecp|oecz` converts between the project file, the split project and the
  archive; `--project <name>.oecp`, `open_project`, `save_project`, templates,
  subprojects, the project index and batch changes read and write split projects. In
  the desktop editor *File › Save as split project…* writes one (into a folder of its
  own when the chosen folder holds other files), *Open*, the recent files, templates,
  the comparison, subprojects and the project database read them, *Save* rewrites only
  the changed files, and the installers open `.oecp` files with the editor. The web
  version cannot open folders and keeps `.oec` and `.oecz`. **Archives (`.oecz`) are
  written in version 2**: they hold the files of a split project instead of one
  `project.oec`, so an embedded file used several times is stored once; the manifest
  names the version (`version`), archives of version 1 are still read, and versions
  of OpenECraft before this one cannot read the new archives. The **project server
  stores its projects as split projects** (`<name>/<name>.oecp` in the data
  directory) and writes only the files a save changed; project files of earlier
  versions are converted at the first start and kept as `<name>.oec.bak`. For **git**,
  saving writes a `.gitattributes` that keeps the files unconverted, and the merge
  driver `merge_project_file` merges the JSON files record by record (fields of a
  record, records by their id, the order of pages and records, the id counter);
  `check_project_data --repair` renumbers ids two branches gave twice
  (`docs/command-line.md`). Copies of a split project start the ids of their new
  objects at different random places, so that this is rare. A save writes only the
  files this side changed: what another program changed in the folder meanwhile (a
  `git pull`) is kept and read in, and a file changed by both is not overwritten.
  A file git merged as text is named when the project is opened. Large split
  projects stay fast: the records of a kind are spread over 16 folders, a save
  writes only the pages and data that changed, the folder is read once on all
  threads, and a save is one step that a crash either leaves undone or the next
  access finishes (journal `.oecp-save`). The `.oec` file stays the default (#149).
- **Parts server: groups, catalog permissions, directories and a dashboard.** Users
  are gathered in **groups** of the server (*Administration › Groups*, `/api/v1/groups`;
  the groups of local accounts become such groups at startup), and grants to a group
  apply to its members, local or from a directory. Each catalog gets **permissions**
  of users and groups (*Catalogs › Permissions*, grants on `catalog:<id>`), which
  apply to the catalog and its parts whatever their manufacturer. Users who may change
  parts create them on the web page (*New part*) and edit or delete those they may
  change. The **Active Directory / LDAP** connections are set up and tested in
  *Administration › Directories*. A **dashboard** shows graphs of the parts (per
  manufacturer, group, catalog, lifecycle, changes per month, completeness);
  administrators hide it on the web page, with `--dashboard false`,
  `OPENECRAFT_DASHBOARD` or `dashboard` in the configuration file. **Exports carry the
  version of the server** (`export` in `export.json`, which is now an object with
  `parts`, a first line in `export.csv`, the `meta` table of backups, the header
  `X-OpenECraft-Server-Version`). The web page shows the OpenECraft logo, its title
  leads back to the start page and the list shows 10 to 200 parts per page.
  **Catalogs have company logos** (*Administration › Catalogs › Edit*,
  `/api/v1/catalogs/{id}/logo`), shown on the catalog cards and on their parts; the
  bundled catalogs bring the manufacturers' logos (from Wikimedia Commons, name badges
  for COSMO, Janitza, MDT and Pylontech). The editor's *Data portal* shows the logo of a
  part's catalog and the parts manager the logos of its catalogs, where they are also
  changed or removed; *Settings › Appearance › Data portal* (editor) and *Logos* (parts
  manager) hide them ([parts server](docs/parts-server.md), [access control](docs/access-control.md)).
- **Enclosure packages of configurators** (#176): *Import parts* (editor, Parts
  Manager, `parts_import`) reads the ZIP archive of the Rittal configurator: the parts
  of its bill of materials, the configured enclosure with size, GTIN, configuration id,
  the preview of its EPLAN macro as picture, the bodies of the EPLAN Pro Panel macro
  (or else the STEP model) as 3D model, the place of its mounting plate (part data
  `Mounting origin`, used by new enclosures of the part) and its restricted areas, and
  the macro, EPLAN project, STEP file and PDFs as attachments
  ([parts](docs/features/parts.md)). **Restricted areas** of enclosure parts (mounting
  data, on the faces of the enclosure) are drawn hatched in the panel layout, which
  reports devices in a placing area and cutouts and holes in a cut-out area
  ([panel layout](docs/features/panel-layout.md#restricted-areas)), shown in the 3D view
  and edited in a table of the part editor. An enclosure of a maker's part that names
  its system keeps that part instead of the catalog's body (also in the bill of
  materials), and the **3D view and 3D exports show the maker's model** of the
  enclosure. Mounting plates that are not centred get their size (`Mounting size`,
  `mounting_size`). Importing a part again refreshes the project's copy with what the
  import brings (models, mounting data, technical data). Unpacked EDZ files and vendor
  folders take 3D models from their 3D macros, and macros with bodies in a form not
  read are reported. The 3D macros of EDZ files give their parts a 3D
  model. *Import parts* tells its result in a box at the bottom right. Cabinet doors
  can be hinged on the right (*Door hinge*, `door_hinge`, part data `Door hinge`; the
  Rittal import finds it from the hinge blocks): the door view, the 3D view and the
  door wiring follow it. STEP files whose arcs are given by their vertices
  only (as Open CASCADE writes them) are read now, and a body STEP cannot convert no
  longer fails the whole model.
- **Logos in title blocks** (#165): title blocks and drawn report forms get image
  elements (*➕ Image*), with a picture of their own (e.g. the company logo, kept in the
  title block and its file) or the new project logo of *Project properties › Logo*
  (e.g. the customer's), fitted with its aspect ratio; the cover page shows the project
  logo above the project name or at a place and size of its own (`set_cover_logo`). Texts of forms can be bold, italic and rotated, and new placeholders show the
  previous and next page (`{page.previous}`, `{page.next}`) and revision tables
  (`{rev.1.name}`, `{rev.2.date}` …). Commands: `list_title_blocks`, `set_title_block`,
  `delete_title_block`, `set_default_title_block`, `set_page` (`title_block`),
  `add_title_block_image`, `set_project_info` (`logo`)
  ([reports and checks](docs/features/reports-and-checks.md#forms)).
- **Customised forms and drawings:** elements of title blocks and drawn forms can be
  limited to page types or to a filled placeholder (revision tables), get their own
  colour and dashes, and QR codes encode texts with placeholders. Title blocks follow
  the page type and the plot frame (*Title block by page type*, frame property). A
  **stamp** across every page follows the revision workflow (DRAFT, FOR APPROVAL,
  nothing or AS BUILT when released) and `{rev.status}`, `{rev.approved_by}`,
  `{rev.approved_date}` show who approved. Report forms get total rows, shaded rows
  and column alignment. The **company library** on the parts server shares title
  blocks, report schemes and plot frames between projects (`GET` / `PUT
  /api/v1/libraries/forms`). Commands: `set_stamp`, `set_default_title_block`
  (`page_type`), `set_frame` (`title_block`), `parts_company_forms`
  (`publish`)
  ([reports and checks](docs/features/reports-and-checks.md#forms)).
- **More data from EDZ files** (#162): connection points keep the wires their clamps
  take (smallest and largest cross-section, most wires), and the new check *Wires at
  connection points* warns about more wires than that or wires too thin or too thick.
  Drilling patterns tell tapped from through holes and give the cutout of a part (an
  HMI panel's `197 x 141` instead of a Ø141 hole); EPLAN's rail data or a text naming
  the rail make a part one for a mounting rail of that size. The product picture is
  kept with the part and shown in the part details with its mounting and wiring data,
  and the part XML of an unpacked EDZ file is read with its connection points, drilling
  pattern, macros and picture ([parts](docs/features/parts.md)).
- **Placed cutouts** (#162): a part has any number of cutouts and door cutouts, each with
  its centre, turn and corner radius (table and preview in the *Mounting* tab of the part
  editor, text `197 x 141 @ 0/-6.5 R3 15°`, read from EDZ drilling patterns). The
  openings sit there and turn with the device, the NC data carry turn and radius, and
  the manufacturing check reports cutouts beyond the device front or in the free edge
  of the door and the walls ([panel layout](docs/features/panel-layout.md)).
- **Scaled symbols** (#162): *Scale* in the properties of a placed library symbol (or
  `update_symbol` with `scale`) draws an imported symbol larger or smaller, its texts
  at their size and its wires following ([symbols](docs/features/symbols.md)).
- **Administration of the parts server on its web page:** *Administration* shows an
  overview of the server and manages the users (create, change, delete, last sign-in,
  sign out everywhere), the access rights (sign-in for reading, roles, grants), the
  catalogs (also installing the bundled ones), the import of parts, and exports and
  backups: the parts as CSV or JSON, catalogs, users, access settings (also restored)
  and the whole database as one SQLite file. On a new server an administrator signs in
  with the access token. New API: `GET /export.json`, `GET /backup`, `GET /bundled`,
  `POST /bundled/{id}`, `DELETE /users/{name}/sessions`; `GET /users` also returns the
  open sessions and the last sign-in ([parts server](docs/parts-server.md)).
- **Registration on the parts server:** users can create an account themselves
  (*Register* next to the sign-in) and become readers, when it is switched on in
  *Administration › Access rights* or with `--registration`, `OPENECRAFT_REGISTRATION`
  or `registration` in the configuration file; it is closed by default. New accounts
  wait for the approval of an administrator (*Administration › Users*: approve or
  reject) unless approval is switched off. Registrations are throttled per client,
  names that grants refer to cannot be taken. Command line / MCP:
  `parts_registration` (`enabled`, `approval`), `parts_user_approve`. New API:
  `POST /register`, `GET|PUT /registration`, `POST /users/{name}/approval`; `/info`
  tells whether the registration is open.
- **EPLAN Data Portal downloads:** DXF and commercial-data downloads use the current
  POST API, and the connection test checks the protected file-provider service without
  downloading commercial data. On Windows, an explicit Remember token option lets
  a verified PAT be shared securely between the editor and CLI/MCP through
  Credential Manager ([parts server](docs/parts-server.md#shared-data-portal-pat-on-windows)). The first
  GUI request loads the saved PAT in the background automatically, without requiring
  a connection test. Concurrent requests share the lookup.
- **Straight ferrules and terminals:** a wire or cable core with a ferrule or a crimped
  terminal runs straight out of its connection point for the length of it (with its
  collar or insulated sleeve) and bends only behind it, in the 3D routing and in the 3D
  view, instead of bending the ferrule where it goes into the device
  ([panel layout](docs/features/panel-layout.md)).
- **Keys and gestures:** *File › Settings › Keys and gestures* configures every key,
  modifier and gesture in one place: the keyboard shortcuts (now also the keys that
  move through the 3D view, and the panel layout follows the keys of Rotate, Delete and
  Fit), the modifier keys (adding to the selection, opening links, a single item of an
  assembly, *Keep connections* reversed for a move, rotating back, moving faster in 3D,
  the wheel turned sideways or zooming),
  the mouse buttons that pan, orbit, cancel, rotate while moving and the double-clicks,
  and what the wheel does, two fingers (pan and zoom together, zoom only or pan only)
  and three fingers on a touch screen. It replaces the *Navigation* and
  *Keyboard shortcuts* settings ([user interface](docs/user-interface.md)).
- **Moved wires stay connected** (#133): a wire moved on its own no longer leaves the
  connection points it ends at; it gets a new leg from the point, or slides along the
  rail it ends on. *Edit › Keep connections* (on by default) switches this and the
  stretching of attached wires off, so the selection moves alone; Alt held at the
  start of a drag reverses it for that drag. Dragging the square handle at an end of a
  selected wire moves only that end, to disconnect it or connect it elsewhere. Commands:
  `move_items` (`keep_connections`), `move_wire_end`
  ([schematic](docs/features/schematic.md#editing)).
- **Server administrator from the environment:** `OPENECRAFT_ADMIN_USER` (parts server)
  and `OPENECRAFT_PROJECT_ADMIN_USER` (project server) name the administrator account
  created at startup, as `--admin-user` does, so a Docker container gets its first user
  from environment variables alone ([installation](docs/installation.md#docker-images-of-the-servers)).
- **Full-canvas schematic crosshair:** *File › Settings › Appearance* can extend the
  placement crosshair to the edges of the schematic canvas, following the snapped
  working point.
- **AppImage on more systems:** the AppImage carries the keyboard and cursor libraries
  of X11 (xkbcommon, Xcursor, Xi), so the editor and the parts manager start on systems
  without them instead of quitting with *Library libxkbcommon-x11.so could not be
  loaded*.
- **Invisible grid lines:** connection points and wire ends off the drawing grid, as in
  imported drawings or on device boxes of any size, add invisible grid lines through
  them. The pointer snaps to them where they are nearer than the grid, so wires can be
  drawn from such points and things connected to such wires. A symbol being placed or
  moved snaps from its own connection points, so they land on such lines and
  auto-connect joins them ([schematic](docs/features/schematic.md)).
- **Auto-connect hints:** while a symbol is placed or moved with the mouse, faint
  dotted lines show the wires auto-connect would draw
  ([schematic](docs/features/schematic.md#routing)).
- **Cut, copy and paste in the panel layout** (#153): right click an item in the front
  view for *Cut*, *Copy*, *Paste*, *Properties* and *Remove* (devices go back to the
  devices to place), or use `Ctrl+X` / `Ctrl+C` / `Ctrl+V`. Rails, ducts and the other
  items are copied with what is mounted on them, without devices; cut devices go back
  to the devices to place. The copy follows the pointer until a click places it
  ([panel layout](docs/features/panel-layout.md#enclosures-and-devices)). New command
  `copy_panel_items`.
- **Profile sizes on mounting layouts** (#152): cable ducts, mounting rails and busbar
  systems are labelled with their cross-section and cut length
  (*60 × 100 mm, L = 940 mm*) on mounting layout pages and in the panel layout, on the
  longest stretch no device covers (only the length where the whole label does not
  fit), beside the end of a full one. The panel legend lists them after the devices with part number, cross-section
  (width × height) and cut length; the bill of materials lists the pieces to cut below
  each of their parts (*2 pcs, Cut length 550 mm, +CAB1*).
- **Panel layout profile sizing** (#135): select a mounting rail or cable duct and drag
  either end to change its length while the opposite end stays put.
- **Connection symbols** (#96): Auto-connect wires the branch of a T-junction that sits
  on one continuous wire, as it does on a wire split at the junction. While a connection
  symbol tool is active, Tab (*Next routing of the connection symbol to place*) cycles
  the routing or orientation of the next symbol, Rotate turns it, and the Properties
  pane shows its routings to pick from; a placed symbol is no longer selected, so these
  changes never alter it; the tools show the Properties pane again when it was closed.
  A T-junction placed where three wires meet keeps the chosen routing. Connection
  symbols follow their wires when wires or devices move, also in fast drags, sliding
  along the rail with their drop, and wires branching off a moved wire stretch with it.
- **Trackpads and touch screens** (#134): every 2D and 3D view (schematic, front,
  floor and site plan, 3D view, field plan, symbol editor) zooms with a pinch and pans
  with two fingers, both in one movement; on a touch screen the first finger no longer
  selects, moves or orbits while two are down. The horizontal mouse wheel and
  `Shift`+wheel pan sideways. *Settings › Keys and gestures › Wheel and touch* chooses what scrolling does:
  *Automatic* (trackpads pan, mouse wheels zoom, told apart on macOS), *Zooms (mouse
  wheel)* or *Pans (trackpad)*, and can invert the direction of panning by scrolling.
  The symbol editor's canvas pans too (also with the middle mouse button).
- **Settings after an update check:** checking for updates no longer collapses Settings
  into an unusable title bar. Dialogs already stuck this way recover their contents.
- **Wire jumps** (#132): wires that cross without a connection can jump over each other
  with an arc, a square bridge or a gap, besides the plain crossing of before; the
  vertical or the horizontal wire jumps. T-connections show a dot, a large dot or no
  dot (a plain T); connections of four or more wires always keep their dot. Set in
  *Connections › Wire crossings…* (Settings › Wire crossings) with a preview, saved
  with the project and in settings schemes, drawn alike on screen and in PDF, SVG and
  DXF. Command `wire_settings`.
- **Rerouting moved connections** (#132, off by default): with *Route the connections
  of moved items anew* a wire left diagonal by a move is routed again together with
  the corners after it, up to the next connection point, junction or branch: the
  way of the least weight, its length in grid steps plus 1.2 per bend and 1.5 per
  wire crossed. Labels and connection definition points come along; without a way the
  wire is squared as before.
- **Startup and the source of the project** (#129): *File › Settings › On startup*
  chooses what opens when the editor starts: the start page with the local files and
  the projects of the project server (*Show project manager*), the last project from
  where it came – a server project is opened on the project server again, asking for a
  sign-in if needed (*Reopen last project*, the default), the project list of the
  project server without the last project (*Open project server*) or always the same
  local file or server project. A project file opened from the file manager still
  opens instead. The status bar always says where the project is saved: *Local file:
  …*, *Project server: … / Project: …* (with *connection lost* while the server does
  not answer) or *Local recovery copy of server project: …* – a project restored from
  the last session or closed on the server is never shown as the shared project, and
  the tooltip of *Save* names the destination. If the project server of the start is
  not available, a dialog offers *Retry connection*, *Sign in…*, *Choose another
  project* and *Open local recovery copy*; unsaved changes of the copy are saved or
  discarded on purpose before the shared project replaces them.
- **EDZ parts without a usable macro** (#131): a part whose first function is a
  generic one (the connection points of a drive or an HMI) is placed as a black box
  with room for its connection points instead of an earth electrode. Elliptic arcs of
  EPLAN macros keep the ratio of their axes and start and end where the macro says (the
  S7-1200 CPU 6ES7212-1HG50-0XB0 had a half circle of 400 mm across the page), and
  texts keep their justification (table labels stood on their lines, right-aligned
  texts ran into their neighbours). Open polylines of EPLAN macros stay open (each edge
  of the CPU was closed back to its start), and the schematic no longer draws spikes
  where a line turns back on itself. The part selection of *Add part…* no longer grows
  to the height of the screen.
- **Wire ends in 3D:** the 3D view of the panel layout shows the end of each wire and
  cable core at its connection point: the ferrule (metal sleeve and collar in its
  DIN 46228-4 colour) where *Wire ends with ferrules* is set, otherwise the bare copper
  conductor as long as it is stripped.
- **Terminations per wire end:** each end of a wire or cable core gets its own
  termination: bare conductor, ferrule, twin ferrule, ring, fork or pin terminal, flat
  plug or flat receptacle (insulated in red, blue or yellow by the cross-section,
  uninsulated tubular cable lugs from 10 mm²). It is chosen in the properties of a
  wire (*Wire ends*) or a cable (*Cable ends*, for all cores at one device), or with
  the command `set_termination` for a connection point, a device or one wire;
  `terminations` lists them. Ends without one keep the ferrule setting of the layout.
  The 3D view draws every termination (rings round the connection point, flat plugs,
  forks, pins and insulated sleeves in their colour, each cable core with its own
  cross-section); the production wire list shows the termination and parts of both
  ends, and the wiring assistant, the machine exports, the harness data and the bill of
  materials (with the new catalog parts) take them too.
- **Twin ferrules for two wires:** a twin ferrule belongs to the two wires ending at
  one connection point. Chosen for one of them it is chosen for the other one too
  (offered only where exactly two wires end), it is shown once in 3D, counted once in
  the bill of materials, named with the other wire in the production wire list and the
  wiring assistant (which puts the two wires one after the other, to be crimped
  together) and carried by the first of them in the machine exports (new fields *Twin
  ferrule with (from)* / *(to)*). Two cross-sections get the ferrule for the larger
  one. The check *Twin ferrules* warns about one with a single wire, at a point with
  more than two wires or for two cross-sections. New layout setting *Twin ferrules where
  two wires share a connection point* (command `set_ferrules`).
- **Workspaces show their view again:** a workspace chosen in the title bar shows its
  main view (the panel layout, the workbench, …) even where the page was left in front
  of it, and the commands of the layout view (3D view, floor plan, mounting plate,
  tools, …) bring it to the front instead of changing it unseen behind the page.
- **Rotate while moving a selection:** right-click during a drag to rotate its electrical
  components 90° clockwise; `Shift`+right-click turns them counter-clockwise. The
  selection stays attached to the pointer, in both schematic editing and panel layout.
- **3D routing keeps a route apart from itself:** a cable, wire or pipe whose ends lie
  too close for its bend radius no longer runs back across or alongside its own way
  (the supply cable `=GRID-W1` of the example `building_services` crossed itself below
  the house connection box); it takes a loop that keeps its thickness from itself, its
  bends and the nozzle it comes out of, and is reported as not routable where there is
  none. Cables and pipes through one wall penetration pass it side by side instead of
  through one point. The example `building_services` has its cable entry lower in the
  wall, the water service sleeve in front of its building entry and the couplings of
  the compressed air outlets beside their units, so that every line has room for its
  bends.
- **One cable per cable gland:** a cable gland takes one cable (the free one whose
  clamping range fits, nearest to where the cable heads); a cable that finds every
  gland of its cabinet taken is not routed and reported as an error that names the
  cabinet, instead of being drawn through a gland with another cable. Cable entry
  flanges still take several cables side by side. Cable glands are drawn with a model
  of their own in the colour of their material: outside the hexagon body, neck and
  dome on the outer surface of their wall (they floated a centimetre above it), inside
  the locknut and the end of the thread, which other routes keep clear of; and the
  generic catalog gains them in brass nickel-plated (`GEN.GLAND-M16-MS` …
  `-M63-MS`), as EMC glands with a contact spring for the shield braid
  (`GEN.GLAND-M16-EMC` … `-M40-EMC`) and two LAPP SKINTOP glands (ST-M and MS-M
  20x1.5) as manufacturer parts. The example `building_services` has a gland for every
  cable, sized to it, and the conveyor (`conveyor`, `engineering_workflow`) one for its
  motor cable, which came in through the middle of the bottom.
- **Connection point designations** (#116): each designation of a selected symbol can
  be dragged on its own, put left, right, above or below its connection point or reset
  to automatic placement (Properties › *Property placement*); the placement is stored
  with the symbol and turns and mirrors with it, without changing the connection point.
  Placed automatically, a designation follows the lead of its connection point and
  moves along it, to the other side or out beside the wire to keep clear of the
  symbol's graphics, wires, nearby symbols and its other texts (the surge protective
  device's PE no longer runs into its arrow). Command `place_pin_label`.
- **Interruption points:** the name and the cross reference no longer crowd the arrow:
  horizontal points show the name above and the cross reference below the conductor,
  inside the page, vertical ones beside the arrow. Both can be put above, below, left
  or right of the arrow for
  all selected points at once, or dragged on their own without moving the symbol, and
  reset to the automatic placement; the places are saved and exported, the cross
  reference keeps its link. Command `place_interruption_texts`
  ([schematic](docs/features/schematic.md)).
- CAD drawing imports return original geometry bounds and their page origin, so
  external importers can recover drawing coordinates without changing page placement.
- **Device boxes with device connection points:** a dashed box of any size drawn on
  the schematic is a device of its own (power supply, measuring instrument, control
  module) without a library symbol; device connection points placed on its outline
  belong to its device, lead away from its edge and are numbered on. Each point is a
  separate connection (`-A1:L`, `-A1:+24V`) in the connection reports; designations,
  directions, the box of a point and the place and alignment of its designation are
  editable, resizing a box takes the points on a moved edge and their wires along, and
  moving, copying, deleting and macros take a box with its points. Commands
  `add_device_box`, `update_device_box`, `add_device_connections`,
  `update_device_connection`, `list_device_boxes`
  ([schematic](docs/features/schematic.md)).
- **Device box roles:** a device box with the tag of a device placed elsewhere can add
  connection points to it (*Extension*) or show only selected connection points of it
  on another page (*Pin view*). Wires at a view belong to the point it shows, reports
  list that connection once, and neither role counts as a second main function. Role
  on `add_device_box` and `update_device_box`, command `show_device_pins`
  ([schematic](docs/features/schematic.md)).
- **Cable cores at the cable definition line:** the stroke, core designation and cable
  tag of each core sit where a cable definition line of its cable crosses the wire, so
  they line up on wires of different lengths (30 % of the wire without a line). The core
  designation and the cable tag of a selected wire can be dragged into place; they keep
  their offset when the line moves, *Reset* in the wire properties places them
  automatically again. `update_wire` takes `core_offset` and `cable_offset`
  ([connections](docs/features/connections.md)).
- **Plot boundary:** the boundary of the plot is drawn in the site plan corner by corner
  and its corners are dragged afterwards; all buildings have to stay inside it, the check
  reports rooms, roofs and cabinets outside it and the site plan draws them red.
  Commands `plot`, `set_plot` ([panel layout](docs/features/panel-layout.md)).
- **Georeferenced reference point:** a point of the plant with its easting, northing,
  height and coordinate reference system and the direction of grid north; the site plan
  shows the coordinates under the pointer and a north arrow, `list_buildings` the
  coordinates of the buildings, IFC exports the plot's name, latitude and longitude.
  *Site › Measure* measures distance and direction between two points. Commands
  `set_reference_point`, `locate`, `measure`.
- **A level in 3D:** a level clicked in the navigator while the 3D view is shown shows
  all rooms of that level side by side at their places, with their cabinets, floor
  slabs and stairs.
- **Project properties:** the name and value fields of the custom properties use the
  width of the dialog instead of shrinking to a few characters; the dialog can be
  resized, and a long list of properties scrolls. A renamed property is applied when
  its name field loses focus (Esc keeps the old name), so the text cursor no longer
  jumps to another property while typing.
- **Wires in 3D:** a wire starts in the opening of its connection point and leaves it
  along the direction the point opens in (up or down out of the upper or lower edge of
  a device) before it comes down to the cable duct, instead of running straight back
  along the device to the mounting plate. The generated connection points of DIN rail
  devices lie in their end faces below the screws (40 % of the depth above the rail
  instead of 75 %, in front of the screws), and the generated models of DIN rail devices
  and contactors show these wire entries. NH fuse switch disconnectors on busbars are
  wired into the clamps in their terminal compartments (57.5 % of the depth, entered
  from the end faces below the screws) instead of in front of their terminal covers,
  and the strips for 185 mm busbars are drawn with their fuses one above the other and
  the connection compartment at the bottom. Devices drawn as boxes (parts without a 3D
  model) show the openings of their connection points.
- **Structure boxes:** *Insert › Structure box* draws a rectangle whose devices take other
  function (`=`) or location (`+`) identifiers than the page (also installation site and
  product); only the aspects set on the box override the page, nested boxes resolve to
  the innermost. Devices follow when their main function moves into or out of a box or
  the box is moved, resized or changed (in one undo step); aspects set on a device stay,
  and a tag that exists already is refused instead of merging two devices. Tags on the
  page omit what the box shows; the symbol properties show where each aspect comes from;
  the structure check reports overlapping boxes and devices inside a box with another
  structure. Commands `add_structure_box`,
  `update_structure_box`, `list_structure_boxes`
  ([schematic](docs/features/schematic.md#structure-identifiers-iec-81346)).
- **Tag blocks clear of neighbouring symbols:** a tag block placed automatically that
  would run into a neighbouring symbol goes on the other side of its symbol, above or
  below, whichever is clear of symbols and wires; the tag of functions of one device
  side by side in a row is shown once, at the first of them (the surge protective
  devices `-F1` of the transformer metering examples no longer overlap). Tag blocks
  placed by hand stay where they are.
- Preserve imported plot-frame artwork and live page fields as reusable frames, separate from selectable page content, including canvas, frame preview and exports.
- PLC addresses that are not byte.bit addresses, such as imported card positions like `A1.3.1`, are compared as whole texts, so different addresses are no longer reported as duplicates.
- Keep the closing window responsive while preparing recovery data, with progress for the previous autosave, project, parts database and macro library.
- Reuse Insert center symbol groups and search results while scrolling, refreshing them when definitions, parts, search text or language change.
- Keep the Insert center responsive while scrolling large libraries by drawing only visible list rows and previews and reusing unplaced-function results until the project or catalog changes.
- Add live function cross-reference fields with native page links, multiline attribute flow and a shared reference query. Authored tag fields can retain reference placement without freezing sheet names.
- Expose native symbol definition reconciliation to importers, preserving local revisions and reusing equal definitions.
- Continue new page numbering after imported alphabetic subpages such as 20a and 20.a, within each section.
- Preserve explicit cabinet rotations through front artwork, meshes, pins, wire exits and drilling; expose orientation editing through the editor and plugin commands.
- Distinguish plugin defaults from explicit false for optional boolean form fields.
- Renaming a placed cable marker follows its explicit cable reference and keeps
  ordinary devices with a shared tag independent. Unambiguous cable material-owner
  references follow renames and are cleared when the cable is removed.
- Placed wire labels read live core, cable, wire number or colour values, retain
  their layout through routing splits, joins, rotation and portable copy/paste,
  and can be edited in wire properties or the shared `update_wire` command.
- Cable properties in symbol attribute blocks and placed annotations follow the
  linked inventory entry, including custom marker captions. Placed part properties
  show the selected article consistently with attribute blocks and exports.
- Cable tag entry commits on Enter or leaving the field; empty, duplicate and
  invalid tags leave the inventory and drawing references intact. The editor and
  table command share validation, including released drawings.
- Explicit cable markers follow the current cable article through property,
  table and catalog edits, including when their displayed caption is customized.
- Cable renames keep explicitly linked drawing markers, connection definitions,
  cable definition lines and inactive options synchronized; shared ordinary
  device tags stay separate. Portable copies retain the cable association.
- Keep frame references to the previous, next and last sheet current within their section, including schemes whose numbering starts above one.
- Keep page and project property blocks live in drawing graphics, expose local sheet numbers and section page counts, and retain editable page defaults in reusable page templates. Offer page and project fields in the symbol editor's property picker.
- Advertise parallel cable-core support to external importers so a newer verification CLI cannot mask an older running editor.
- Resolve portable macro parameters in symbol graphics, pin labels and library defaults as well as placed instance data.
- Keep imported cable symbol article references current when choosing or typing a new cable part, while preserving ordinary device selections.
- Preserve explicit function article lookup when an ordinary device and a cable share an authored tag, without duplicating cable material.
- Retain distinct parallel cable cores between the same terminals in physical connections and regenerated cable reports.
- Preserve owned cable definitions, catalog parts and core assignments when copying circuits or inserting macros, with fresh consistent tags.
- Include imported project cable parts in the cable picker, preserve local catalog overrides, and expose the same available parts through the shared registry.
- Apply declared catalog cable diameters when selecting a part, return to the routing estimate when the new part has no valid diameter, and expose cable part application through the shared plugin command.
- Keep missing lengths of cable sold by metre as unknown material quantities and prices. Retain known partial totals and identify the cables that need a length through the shared project check.
- Preserve individual wire junction policies when inserting imported macros into existing drawings. Keep existing implicit contacts, trace imported physical routes, expose editable policies through the shared API and wire properties, and preserve different conductor properties during cleanup.
- Preserve device properties, material owners and literal extra quantities when inserting portable macros. Keep local counts when extending an existing device and reserve incoming tags before assigning collision replacements.
- Keep cabinet-only devices in the device and material lists independently of their extras. Count undrawn individual cabinet terminals once and keep their quantity stable when the corresponding schematic terminal is added.
- Preserve cabinet material ownership independently of mounting geometry. Exclude duplicate physical articles or whole devices from the BOM, retain editable material-only devices, and derive optional rail spacers from actual support height.
- Preserve literal additional-article quantities, including zero, without multiplying them by terminal positions. Keep primary material growth for newly drawn terminals, avoid counting physical cabinet articles twice and expose quantity modes and physical article bindings through the shared API.
- Retain explicit cabinet mounting origins and unnumbered single-part footprints without adding implicit plates, repeated terminal strips or accessory stacks. Keep open assembly routing free of invented walls and count explicit plate articles.
- Place individual terminals with their own parts and physical routing points while retaining whole-strip placement for existing projects.
- Represent open mounting assemblies and explicit mounting plates without invented enclosure geometry. Retain instance mounting datums, support vertical DIN rails, carry mounted descendants on moves and resize operations, and preserve mounting references in portable and pattern copies through the shared panel API.
- Convert every digital channel of complete PLC modules when changing the station address scheme, synchronizing linked views while retaining custom address text and signal names.
- Preserve PLC channel addresses when changing only hardware metadata. Offer explicit readdressing through the shared API and avoid inventing PROFINET ports for imported CPUs with no network data.
- Count every logical channel of complete PLC modules in part functions and reserve-function checks. Recognize analog part functions in hardware descriptions and exclude occupied module channels from the unplaced navigator even with custom addresses.
- Preserve card-relative PLC channel numbers across split electrical symbols and sheet reordering, including continued projects imported before explicit channel indices were stored.
- Link multiple PLC channel representations into one logical I/O entry, prefer electrical pins for navigation, and synchronize channel edits across views, including property edits and configuration import. Keep copies on other device tags independent.
- Edit the selected channel's address, signal name and comment in the PLC overview without overwriting its module or other channels. Keep row identity stable while addresses change and respect released pages.
- Preserve complete PLC module symbols with independent channels, physical pin mappings, editable addresses, signal names and comments. Configure and exchange their channels through the PLC table and shared API.
- Load external plugin folders from Manage plugins and remember them for later launches. Clear previous Find results after successful plugin commands.
- Clear cached Find results when opening or creating another project.
- Let wires and connection definitions be selected inside decorative symbol bounds.
- Trace conductor attributes through valid wire contacts and expose physical wire routes to plugins.
- Preserve editable conductor types in wire properties, connection tables, API and reports.
- Add editable, flowing symbol attribute blocks that resolve current function and part properties in drawings and exports, with library defaults for new placements.
- Select an assigned part independently for each device function, retain the selection when earlier parts are removed, and report removed selected parts. Expose live function manufacturers, selection text and batch attribute inspection to plugins.
- Keep explicitly placed function text linked to editable instance data, retain user-symbol function text defaults on placement, and avoid a duplicate automatic annotation.
- Preserve locally displayed product designation levels on imported symbols, and update them when the device is renamed. The symbol editor and plugins can choose the displayed level count.
- Keep directional imported ports and explicit wire junctions from shorting circuits at side crossings or attaching wires to intermediate device ports. Preserve authored wire endpoints and internal jumper rails, and use port directions when adding new automatic connections.
- Preserve physical wire targets through imported junction paths and drawn branches, and keep internal component bridges out of manufacturing connections. Junction paths remain editable in the symbol editor and through plugins; `list_connections` exposes the resulting pin-to-pin wiring.
- Let imported conductors retain separately placed annotations while keeping their editable wire and cable properties.
- Preserve editable fluid port functions on user symbols independently of their connection point numbers.
- Keep scoped interruption points electrically separate while preserving their displayed names and scoped cross references.
- Connect intermediate terminal attachments along continuous jumper rails, and expose their net membership to plugins.
- Keep decorative imported artwork and plot frames from blocking automatic connections and wire routing.
- Preserve device assignments and catalog parts in portable macros, and render their bundled symbol definitions in previews before insertion.
- Preserve transparent and palette PNG images in PDF output, and support source plot frames and component-name fields on imported pages.
- Keep custom symbol definitions with portable native macros, preserve local edits on insertion, and distinguish internal jumper attachments from physical terminals.
- Expose macro insertion and native net membership through plugins, and accept large CLI parameter objects from JSON files.
- Let imported parts select project symbol definitions across editor, CLI and MCP placement, and retain vendor source records with projects.
- Preserve embedded bitmaps in imported symbol libraries, including rotated and mirrored instances on the canvas and in SVG and PDF output.
- Preserve the connectivity domain of imported fluid and process symbols so their ports stay distinct from electrical connections.
- Keep imported property text angles and pin designation fields editable and linked to their placed symbol.
- Support imported secondary device functions and local junction paths without adding spurious main functions or device endpoints.
- **Accessories from macros:** a macro can list in `device_part_additions` the literal
  accessory articles of its devices to add when it extends an existing device; the other
  articles and the local quantities of that device stay as they are.
- **Reusing failed route searches:** with the routing rule `reuse_failed_searches` (off by
  default), a search that found no route is not repeated when later routes only fill the
  channels.

## [0.1.1] - 2026-11-08

- **PV arrays on roofs:** rows of solar modules on every roof shape, parallel to a slope
  on rails and roof hooks or on a flat roof tilted or east-west on ballasted mounting
  bases. The mounting material (rails, connectors, roof hooks, end and middle clamps,
  mounting bases, ballast, wind deflectors) follows from the modules and goes into the
  bill of materials with them; it comes from a mounting system of the parts database
  or from generic parts. New shipped catalogs `longi` and `jinko` with PV modules; the
  check reports arrays across a ridge or off the roof, over roof windows or each other.
  Commands `add_pv_array`, `set_pv_array` ([panel layout](docs/features/panel-layout.md)).
- **PV strings:** the modules of a PV array in series and in parallel as strings on the
  MPP trackers of inverters and charge controllers, with their highest, mean and lowest
  voltage, currents and power at the design cell temperatures; the report *PV strings*
  lists them, the check reports strings above the input voltage of their inverter or the
  system voltage of their modules, outside the MPP range, beyond the trackers or their
  currents. Commands `add_pv_string`, `set_pv_string`, `pv_strings`
  ([panel layout](docs/features/panel-layout.md)).
- **Doors and windows open either way or slide:** hinges at the left or right, opening
  into or out of the room, or a sliding leaf; drawn so in the floor plan and the wall
  view, the check keeps the way of sliding doors free. Command `set_wall_opening`,
  `opens` for `add_wall_opening`.
- **Site in the navigator:** the site at the root above the buildings shows the site
  plan of all buildings or the whole plant in 3D; a click on a room keeps the 3D view or
  shows its floor plan; new buildings and levels from the context menus.
- **Flush-mounted cables, wires and tubes in rooms:** each line is laid surface-mounted,
  flush-mounted in the walls or in the floor (a project default in the routing rules,
  set per line in its properties or with `set_laying`). Flush-mounted lines run in slots
  of a configurable depth along the installation zones, preset to those of DIN 18015-3
  and editable (`installation_zones`), or down into the floor and along its zone.
  *Show › Installation zones* shows the zones see-through, *Show › Open walls and
  floors* sees through walls and floor slabs to the lines in them
  ([panel layout](docs/features/panel-layout.md)).
- **Stairs and roofs of buildings:** stairs from level to level, straight, turned once
  or twice at quarter landings, with a half landing or spiral, their steps from the
  difference in height; flat, shed, gable, hip and pyramid roofs with roof windows. A
  roof lower than the ceilings below it slopes them, also on several levels: rooms get
  different heights at different places, their walls end under the slope, and the
  check reports cabinets and wall items above it. *Show › Whole building* shows a
  building in 3D with its floor slabs, stairs and roofs. Commands `add_stair`,
  `set_stair`, `add_roof`, `set_roof`, `add_roof_window`, `set_roof_window`
  ([panel layout](docs/features/panel-layout.md)).
- **Outlets, switches and heating circuit manifolds in rooms:** *Insert › Outlets,
  switches, heating* places socket outlets, data and antenna outlets, switches, push
  buttons and room thermostats at their mounting heights, heating circuit manifolds
  (2 - 12 circuits) and single-room control boxes; generic parts and the new shipped
  catalogs `gira` and `cosmo`, more KNX push buttons in `mdt`. Example 16
  (`office_building`) shows them with a stair and a roof.
- **Rooms onto levels in the navigator:** in *Enclosures and rooms* rooms are dragged
  onto a level of a building to stand on it; a selected level takes the rooms made with
  *New room*, and the context menu of a level offers *New room on this level*
  ([panel layout](docs/features/panel-layout.md)).
- **Updates in the editor:** when it starts, the editor looks for a new release on
  GitHub in the background, downloads it, checks it against `SHA256SUMS` and installs
  it: the Windows setup runs silently when the editor is closed (*Restart and update*
  in the status bar starts it again afterwards), an AppImage and the macOS apps are
  replaced at once; packages of a distribution are only told of the new version.
  Without a connection nothing waits. *File › Help › Check for updates* looks at any
  time; *Settings › Updates* and `OPENECRAFT_NO_UPDATE_CHECK` switch the check at start
  off ([installation](docs/installation.md#updates)).
- **Docker images of the servers:** the parts server and the project server are
  published as `ghcr.io/nilres/openecraft-parts-server` and
  `ghcr.io/nilres/openecraft-project-server` with every release (`<version>`, `latest`)
  and every push to master (`edge`); `installer/docker/compose.yaml` starts both
  ([installation](docs/installation.md)).
- **Directed T-junctions (target tracing):** *Insert › Connections › T-junction*
  places a junction where three wires meet that names the device the two wires of the
  connection start from and the order of their targets, with four directions and four
  variants each as in the connection symbols of EPLAN; the connection list, diagrams,
  panel wiring and harnesses follow it, connections without one keep the schematic
  order. The junction can be drawn as a dot without losing its routing, turns and
  mirrors with the drawing, is kept in the project file and the undo history, and is
  checked against its wires (*Connection symbols* check). Commands `add_t_junction`,
  `update_connection_symbol` and `list_connection_symbols` for the command line and the
  MCP server ([#96](https://github.com/nilres/OpenECraft/issues/96)).
- **Corners for automatic wiring:** *Insert › Connections › Corner* places a connection
  symbol with two arms at a right angle; with *Auto-connect* on, connection points that
  face the free arms of a corner or a T-junction are wired to it when the symbol or the
  device is placed or moved, so a corner at the meeting point of two connections wires
  both of them in. Command `add_corner` (with `autoconnect`), and `autoconnect` takes
  connection symbols too ([#96](https://github.com/nilres/OpenECraft/issues/96)).
- **Directed crossings and bridges:** *Insert › Connections › Crossing* connects the two
  wires crossing at its point (unconnected without one) and leads each end of its
  vertical or horizontal line straight on first and across second, in two variants;
  *Bridge* leads a connection from one side to the three others, the opposite side
  first. Both follow the connection symbols of EPLAN, can be drawn as a dot and keep
  their routing, and the check reports a connection its symbols wire in a loop. Commands
  `add_crossing` and `add_bridge` ([#96](https://github.com/nilres/OpenECraft/issues/96)).
- **Editor:** wires attached to moved items stay square: they slide along their rails,
  or get a jog where they cannot. Connection definition points and cable definition
  lines stay on their wires.
- **3D routing in cabinets without cable ducts:** their wires are no longer laid
  along the mounting plate (through the devices and each other) but routed in 3D from
  connection point to connection point, like the wires of a room: clear of everything
  by half their thickness, bent with their radius only, each on a way of its own. A
  wire that finds no such way is reported as an error instead of being drawn.
- **3D routing:** a route leaves a connection point that lies inside the box of its
  device straight through that box, never through another device to the room behind
  it; its last bend may lie where the straight way into
  its end begins; the straight way out of every connection point and cable entry stays
  free until its own route is laid; a cable between two cabinets that stand in no
  common room is routed to a cable entry in each of them; every cable takes an entry of
  its own; in the 3D view a cable passing from one cable duct into the next keeps under
  the cover of the first.
- **Bend radius in the 3D view:** ways laid side by side change lanes on a slanting
  piece of a stretch instead of a step at the corner (which was rounded with a radius
  of a millimetre or two); a route is drawn straight out of its connection points, its
  first corners moved onto that line, instead of with a kink onto the routing grid; a
  jog shorter than the bends of its corners is an S-curve of the bend radius also where
  the stretches before and after it lean; bends are drawn as fine arcs, so that ways
  round one corner are not pushed apart where only their drawn arcs met; a cable ends
  on its bend where its cores part right behind a corner.
- **3D routing, crossings:** routes that come together lie side by side, a route no
  longer runs across another one (only on its own way out of a connection point, or
  where it comes up to the device the other one ends at, and there it goes round the
  other one too where that costs little); the way out of a connection point is shared
  only by a route out of a point right beside it; of the wires of a cabinet as thick
  as each other the shortest is routed first, so that between two devices the inner
  conductors lie nearest to them and the outer ones go round them. Two wires that
  still cross right at a device are lifted over each other more sharply than their
  radius allows.
- **Cable entry flanges:** the cables through one flange go through its membrane side
  by side, each at a place of its own (the cable's thickness and a centimetre apart,
  the free place nearest to where the cable heads) instead of all through its middle;
  the cores of a cable part within the box of their ends, so that a core no longer
  swings out past its terminal into the bars it sits on.
- **Busbar holders in the 3D view:** drawn at the drilling positions of the plate (a
  holder 25 mm from each end and every 250 mm) instead of every 400 mm, and moved
  beside the devices that sit in the bars (current transformers the bars pass through)
  instead of through them. The bars, their holders and the boxes of busbar terminals
  and strip elements without a model were wound inside out: the view showed their
  far faces, which flickered against the holders behind the bars and the plate.
- **Messages of the 3D routing:** a message about a cable, hose or wire (not
  routable, bends too tight, frozen route lost, hose too short) points at a connection
  point of it: a double click in the messages pane jumps to the schematic. The 3D
  view marks a cable, tube or wire that could not be routed (and so is not drawn)
  with a red note at each of its ends, with the reason.
- **Busbar terminals in the 3D routing:** each terminal of a strip across the bars is
  a solid of its own: a wire to one of them goes round the others instead of through
  them (a cable whose cores end at several of them comes up through those). Terminals
  closer than 30 mm along the bars are entered from the front: their points facing a
  neighbour leave to the front, as a wire has no way out between them.
- **Cores at busbar terminals:** a cable ends clear of the device its cores go to,
  and the cores to terminals one above the other on the bars pass the lower terminals
  in front of them instead of through them. In example 13 the supply cable comes to
  its busbar terminals from below, through a gland in line with them, instead of
  looping round the field to come down onto them.
- **3D routing, ends:** a route comes into an end against the direction it leaves it
  in also where the way out is a single cell (it could run past the connection point
  and back into it); where the way straight out of an end is barred and the route
  starts from the cell beside it, the way out must be long enough for an S-bend of the
  bend radius onto that line; cable glands of the examples lie in line with the
  connection points they serve.
- **Busbar systems:** the systems of bayed enclosures that meet at their common side
  are one system (devices on it are connected by its bars in either enclosure); a
  section shorter than the system is wide lies along its bars; the connection points
  of repeated accessories (a current transformer behind each pole of a strip) are told
  apart by their number (`2S1`).
- **Parts:** current transformer sets with their connection points (primaries through
  from the bottom to the top, secondaries on a terminal block), the leads of the
  transformers behind NH strips.
- **Examples 13 and 14** rebuilt so that every conductor can be laid: power flows
  through the fields from one device into the next, busbar cross-sections run over
  bars (transformer sets in the busbars, the distribution busbar through both cabinets,
  coupling switches fed from busbar terminals), taps to small devices have their own
  cross-sections; the string fuses of the generator junction box of example 11 stand
  above their terminals.
- **Buildings:** buildings with levels and shafts in the plant; rooms stand on the
  levels and move with their building, shafts and links between buildings (cable
  trench, conduit, cable bridge between building entries) carry routes from room to
  room; devices go on the outside of the walls and on the roof; a Buildings pane with
  a site plan, the plugin `buildings` with its commands, a check and example 15.
- **Servers:** a very long project or manufacturer name no longer overflows the stack
  of the access check (wildcards of grants and report blocks are matched without
  recursion), and failed sign-ins with an empty user name are no longer counted twice
  against the client. Two sign-ins of one user at the same time on the parts server
  both keep their session, and a sign-in no longer brings back an account deleted or a
  password changed meanwhile. Replies to review comments on the project server keep
  the name of their author only while unchanged, so nobody writes under another name
  by putting a reply before theirs.
- **MCP server:** the project files of `batch_project_properties` (`files`) and the
  macro libraries of `generate_pages`, `update_macro_boxes` and
  `generate_preplanning_pages` (`macros`) must lie in `OPENECRAFT_MCP_ROOT` like all
  other files; folder ids of the vault tools are no longer taken for paths.
- **Parts server:** importing parts that exist already (CSV, BMEcat, EPLAN XML) keeps
  their data sheets, pictures and other files instead of removing them.
- **Project archives:** documents and images of the same name are numbered inside
  the `files` folder (`files/2 …`) instead of in a folder `2 files` of their own.
- Use the DIN-rail clip position from imported mounting data when placing cabinet devices. Matching Beckhoff terminal housings and the EK1100 use the documented 63.8 mm rail datum.
- Snap cabinet devices flush to a nearby neighbor on the mounting plate while placing or moving a single module. The placement preview shows the snapped position.
- Show imported EPLAN artwork on cabinet fronts. An assigned front view takes priority, followed by a mounting representation and then a fitted overview illustration.
- Place successive imported PLC channels from a single card entry in the Insert center; when a card fills up, placement continues on a new device.
- Link PLC channels placed from the symbol library to their uniquely matching catalog article, so the physical card appears once in the cabinet's devices-to-place list. Opening an existing project or reimporting the article also recovers unassigned cards.
- Import Beckhoff analog signal and reference terminals as one PLC channel with a symbolic name such as U1, keeping both wire endpoints and the source data type.
- Import single-channel EPLAN digital I/O representations as native PLC points with editable addresses, physical terminal designations, and one parts-list entry per card.
- Reuse unchanged symbol drawings during part dragging and schematic rendering, including large imported EPLAN libraries.
- Import embedded 2D graphics from EPLAN window macros into the project symbol library. EDZ parts carry their converted variants and per-variant diagnostics through the parts server.
- Import additional SPECIAL contact forms and verified reciprocal potential transfers. Report unresolved source objects and their terminal designations per representation. Explicit reimport preserves placed wire endpoints and instance pin labels when compatible contacts are added.

## [0.1.0] - 2026-11-04

The first release: an electrical CAE editor for Windows, Linux, macOS and the browser,
with a command line, an MCP server, a parts server and a project server.

- **Schematics:** device-oriented pages with live cross references and contact images,
  structure identifiers, page sections, macros with variants and a configurator;
  potentials, cables with cores and automatic wire, device and page numbering.
- **Symbols:** about 330 IEC 60617 symbols, NFPA / JIC, GB, GOST and JIS sets, fluid
  power (ISO 1219), P&ID, installation plans and single-line; a symbol editor.
- **Terminals, plugs, PLC:** multi-level terminals with accessories, plugs, PLC tag
  tables for TIA Portal, Studio 5000, TwinCAT, CODESYS and more, marker export.
- **Connectors:** the plug window shows the pin-out of a plug on the mating faces of
  both sides, coloured by the wires and cable cores at the pins (also as SVG export);
  connector parts for M5, M8, M12 (signal, fieldbus, Ethernet and power codings),
  M16, M23, M40, 7/8", GX aviation connectors, valve connectors, D-sub, DIN 41612,
  IDC, wire-to-board housings, pluggable terminal blocks, RJ11 / RJ12 / RJ45, BNC,
  heavy duty inserts, sealed connectors for mobile machines, CEE, appliance couplers,
  mains, installation, PV and battery connectors; pin layouts with inner rings,
  column numbering and free pin positions; ribbon and flat cables with a check of the
  cores on IDC connectors; example project 12 shows them.
- **Reports and checks:** live report pages, graphical terminal, cable and plug
  diagrams, drawn forms, a project check with message management and a check for
  open wire ends.
- **Editor:** an EPLAN-style ribbon that folds groups into menus when space is short,
  dockable panes per workspace with standard workspaces to return to their default
  arrangement, an Insert center, a properties pane, key tips,
  command search; unsaved changes are kept and asked for on every way out; released
  and locked pages are read only but selectable; crossing selection, zoom commands,
  contextual help (F1) and rebindable keys for every page action; pages and sections
  are dragged in the Pages navigator with a drop marker and the resulting name shown.
- **Panel layout:** devices at real size in 2D and 3D, virtual wiring with duct fill,
  drilling and NC data, enclosure climate, line-ups, rooms and 3D routing; wiring and
  mounting assistants for the workshop. In a room's floor plan cabinets turn in place,
  cabinets in a bad place are drawn in the warning colour with the reason on hover,
  inner walls end on the room walls, and the layout checks are shown below the view;
  rooms and enclosures with content are deleted only after a question. Opening a project
  analyses it in the background with a window showing the step and the route it is
  at; the 3D routing searches several times faster and is kept while an edit changes
  none of its routes; after an edit that does, it is searched in the background (the
  status bar shows it, the 3D view keeps the earlier routes until then), so editing
  a project with rooms no longer stalls the editor for seconds. Exports, reading 3D
  model and parts files (STEP, IGES, Parasolid, EDZ, …) and the autosave run on another
  thread too; the status bar shows what is running. Pipes and cables in a room keep to
  its walls and ceiling instead of crossing it, and their bends keep the bend radius
  apart. The 3D view is drawn by the graphics card (OpenGL 3 / WebGL 2, with a depth
  buffer and anti-aliasing; Settings › Appearance switches it off), and drawn by the
  processor it keeps what it shows between frames: large rooms turn smoothly. Moving in the
  3D view: the wheel zooms at the pointer and walks on into a room, Shift+drag pans as the
  right button does, a double-click turns the camera to what was clicked and closes in,
  W A S D / the arrow keys and Q E move through it (Shift: faster), and a bar in the view
  has the standard views (front, left, right, rear, top, isometric) and *Fit* (`Home`). Devices without a 3D
  model of their own get a detailed, coloured one by what they are (pumps, vessels,
  valves, heat pumps, inverters, rack batteries, …); devices of the bundled catalogs
  (Victron, Pylontech, Hager, DEHN, Beckhoff, Phoenix Contact, Siemens) are drawn after
  their product photos and wired to their real terminals: the Pylontech batteries
  to the power terminals and ports on their front, the Victron devices from below,
  the Cerbo GX at its row of connectors, Beckhoff terminals at their spring contacts,
  surge arresters with the earth at the bottom, 19-inch devices at the rear; DIN rail
  models have a screw at every connection point; terminal blocks are drawn slice by
  slice with their stepped profile, wire entries, pushers or screws and marker fields
  (generic terminals, end covers and end brackets sized after Phoenix Contact PT, PTPOWER,
  D-ST, D-PT and CLIPFIX), between end plates and end brackets at both ends of every strip, and cable ducts with slotted walls and their
  cover; cables in the 3D routing end at the
  connection points their cores land on and part into their cores there; routes leave the devices they end at
  instead of running through them; the routes of a class are searched on several threads
  at once (with the same result), a selected cable or tube shows its properties like a
  wire with its cores and the connection points they join (picked in the 3D view and on the plate); a cabinet opened from its room is fitted into the view. The 3D view hides the
  walls in front of the camera or the
  ceiling on request; the opacity of the walls is a setting. Wires are drawn in their
  colours and, like cables and tubes, in their real thickness as round tubes bent round
  their corners with their bend radius, from the plate up to their
  connection points; cable cores are drawn with their cable. Routes keep half their
  thickness from what is around them and turn where their bends have room, cables keep
  out of cable ducts too small for them; View › Open cable ducts leaves out the covers
  of the ducts. Wires, cables and tubes that run together lie side by side, each on a lane of its own
  (in a cable duct packed in rows from its base, never over its cover), and where wires and cables pass
  through the wall of a duct its fingers are left out; where they would still run inside or through each
  other they are pushed apart, one over the other where they cross, inside the walls of their cabinet and
  out of its devices. Wires on one terminal or on terminals closer than they are thick leave them
  straight, side by side, instead of hooking round each other where they come out of a duct. The 3D
  view lays them out on another thread, several times faster, with a progress box while it does (it
  shows them as routed until then). Cables and tubes keep apart from each other in free air already when they are
  routed. A cable duct too small for its wires to lie side by side is an error of the project check.
  The fill level of a cable duct counts the cables and tubes routed through it as well as its wires,
  against the cross section inside the duct, also for the ducts on the walls, ceiling and floor of a
  room; cables and tubes keep out of the stretches of a duct they would fill above the limit.
  A cable ends a little before the device and its cores part from there in smooth curves, each coming
  into its connection point from the side its wires leave it; cables and wires run on through the cable
  glands, wall penetrations and cable passages between cabinets and rooms in one piece, bent round
  there; pipes and hoses end at the nozzles of the devices' models (suction and pressure nozzle of a
  pump, the nozzles of a vessel, both ends of a valve), coming straight out of them; a valve, meter or
  check valve in a pipe is taken as mounted with its inlet towards the pipe that feeds it. Cables
  through one gland pass it side by side; the cores of a cable are as thick as its diameter tells and
  part from their places round its axis. Wires in a cabinet without cable ducts leave their devices
  in the direction of their connection points and run round the rows of devices instead of behind or
  through them; wires leave their own devices over them, not through them. Wires, cables and pipes
  laid side by side are pushed at most a few times their thickness from their routes.
  The 3D routing measures the room around a route from the devices, walls, mounting
  plate, door and room walls themselves (thin busbars and rails between the cells of its
  grid included), so cables and pipes keep half their thickness from all of them, and
  from each other, everywhere: a route that cannot is not routed, and the project check
  reports it as an error that says to move its ends or make room for it. A route leaves
  its device, cable gland, nozzle or wall penetration straight on for its bend radius,
  runs two radii between two bends (the arcs of both fit between), turns only where its
  arc keeps clear of everything too, changes lanes with an S-bend (checked and drawn as
  one), and near its ends converges with the routes to the same end; the thickest cables
  of a class are routed first. In a cabinet a cable enters and leaves a cable duct through
  the slots of its walls, never through its base or its cover, lies in a duct over the rim
  of its walls and under its cover, and keeps half its thickness off the ducts it runs
  along outside them; in a 19-inch rack cables run along the space beside the mounting
  rails and leave it for their devices; in a room, running through the open space costs
  the more the farther from its surfaces, so cables and pipes keep close to the ceiling
  and the walls. The 3D view holds wires and cables in that band of a duct where they
  cross its walls (and leaves out the fingers they pass), cuts a duct's walls where
  another duct joins it, and brings a wire down before the next duct instead of into it
  through its cover, down beside the hinge of the door before the duct along the plate's
  edge, and straight through a cable passage for its bend radius on both sides. A cable
  takes the nearest cable gland whose clamping range fits it and that no other cable
  took, the thickest cables first, and a route whose way into its end runs beside it
  changes lanes into it with an S-bend. A connection takes the cross-section of a wire
  drawn with one at its connection point (a tap off a busbar) rather than the busbar's.
  Every wire, cable and tube has a least bend radius, a multiple of its thickness from
  the routing rules (wires and cables four times it, as laid fixed; hoses five times it
  or their own; pipes one and a half times it, a long-radius elbow), shown in the route
  and wire properties: the 3D view bends every corner with it, and corners too close for
  separate arcs as one smooth curve no tighter than it where the stretches around
  allow; wires through one cable passage pass it side by side, and two wires on one
  terminal leave it side by side. The wires of a room are routed in 3D between the
  devices on its walls (a room has no mounting plate to route them along); wires routed
  in 3D keep apart from the cables and from each other like cables do, outside the ducts
  and routing paths; cables and tubes are routed before the wires of a class; and a
  route comes up to another near its end only where that route is near one of its ends
  too (cables converging on one gland or terminal), not across its run. The 3D view
  keeps the wires and cables out of the walls, bases and covers of the cable ducts
  (crossing the walls where they are held above the rim), lays the cores of a cable
  where they part as they are and the rest clear of them, joins the legs of a route at
  a cable gland with the corner before it in line instead of a slanted run, and lets
  the cables of a rack run behind its 19-inch panels. A test of the editor checks that
  nothing drawn in the 3D views of the example projects clips anything: other wires,
  cables and pipes (beyond the overlap the layout leaves where they are packed: a
  millimetre and a half between wires, two and a half millimetres where a cable or pipe
  is involved), the ducts with their covers, the devices, the walls, plates and doors of
  the cabinets and the walls, floors and ceilings of the rooms. In the building example
  the incoming terminals of the main distribution feed the busbar they are mounted on,
  its feeder ducts are deeper, and the shunt sits between the first two Lynx
  distributors on the technical room's wall. A device standing on the floor of a room
  without connection points of its own is connected on top, where its terminal box is.
  Devices mounted on a busbar system are connected by its bars instead of wires. The title bar can show
  the frame time and the frames per second (Settings › Appearance). A placed device is shown in the
  panel layout or the 3D view from its context menu in the schematic. Pumps, tanks
  and other parts marked for floor mounting stand on the floor of a room; a pump or
  compressor without its own motor names its motor (property "Driven by") and is drawn
  coupled to it: through a shaft coupling (or a gear unit) in line, through V-belts (or a
  gear case) side by side, the motor turned towards it and raised on a riser. Pipe runs
  go on its walls, ceiling and floor, and hoses, pipes and cables are routed in 3D
  through the room and from its cabinets through their cable glands. Wall
  penetrations join neighbouring rooms: routes run from room to room through them
  (also through the rooms between), and the floor plan shows the rooms around the one
  shown, opened with a double-click. **19-inch racks** (42 U in 2000 mm) have mounting
  rails instead of a plate; switches, patch panels, servers, UPS and blank panels snap
  onto whole rack units, with a rack elevation report and the commands `add_rack`,
  `mount_in_rack` and `list_racks`. **Building entries** in outer walls bring the
  supply cable and the water main into the building: cables and pipes to devices
  outside the building are routed to them. Of several wall penetrations into the same
  room a route takes the nearest; cables and pipes ending at the same device (a heat
  pump) may meet there, also when the device is in a cabinet standing in the room:
  the cable comes in through the building entry and on through the cabinet's gland.
  Cabinets hanging on a wall are entered through the glands in their bottom too: a
  shaft below each gland, open to the front, stays free for the routes. A new enclosure system for **house connection
  boxes** (glass-fibre reinforced polyester with a hinged cover); in the building
  example the house connection box is such an enclosure above the cable entry, with
  the NH fuse base of the utility (fed from below) and the PEN terminal block inside,
  and a main earthing busbar beside it joins the PE busbar of the main distribution
  (main bonding conductor) and the foundation earth electrode, whose stainless steel
  lug comes out of the wall below it; the earth electrode is a new symbol.
- **Engineering:** conductor sizing (`size_wires` gives the wires behind protective
  devices the cross-section they need; fuse switch disconnectors protect at the rating
  of their fuse links), short circuit and selectivity, load calculation,
  EMC, ISO 13849-1 safety functions; wire harnesses with KBL (their wires stay assigned when pages or symbols move), fluid
  power, pre-planning. Fluid power and P&ID symbols for air receivers, dryers,
  lubricators, quick couplings, heat pumps and buffer tanks, the media hot water and
  heating water; symbols for energy meters, PV generators, hybrid inverters, inverter /
  chargers, valve actuators and motor-operated valves. A device drawn pole by pole (fuse
  holders, surge arresters, fuse blocks) may have as many main functions as its parts
  provide. Symbols for the motor operator of a circuit breaker and the voltage and
  frequency relay of a grid and system protection (VDE-AR-N 4105). The voltage drop of
  a cable takes the rated current of the part providing the function it feeds (the
  motor operator, not the breaker it sits on). A fuse switch disconnector with solid
  links isolates only: no protection, no selectivity. Cable entry flanges are ways in
  for the 3D routing like cable glands. The check `busbars` finds busbar systems whose
  devices join more conductors than they have bars (a short circuit); the 3D view and
  the 3D exports draw each bar of a busbar system on its own, at the part's centre
  distance, on holders reaching just across the bars (their own solids in the 3D
  exports). A busbar terminal strip across the bars puts each terminal on its own bar.
- **Revisions and review:** released pages, approval workflow, baselines with compare
  and merge, comments and redlining.
- **Parts:** a parts database with mounting data and 3D models (STEP, IGES, Parasolid,
  JT, IFC), BMEcat, EPLAN XML and EDZ import; a parts server with a data portal that
  shows the 2D front view and the 3D model of a part; the example parts, mounting
  material included, come with both; the manufacturer catalogs of the parts server
  (ABB, Beckhoff, DEHN, Hager with NH fuse switch disconnectors and energy meters,
  MDT, Phoenix Contact, Pylontech, Siemens, Victron, Weidmüller) also feed the example
  projects. Parts are dragged from parts management or the
  data portal onto a schematic page, imported into the parts database on the way when
  needed, and placed as a device with the part. Accessories that only work with other
  parts (auxiliary and signal contacts, contact blocks) know the parts they fit from
  either side, so one accessory serves many parts (the Hager CZ001 signal contact fits
  the residual current devices CDA440D and CCA216D): the data portal and the parts
  server show both directions, the device's Parts tab, the command line and the MCP
  server offer the accessories that fit its parts, the project check reports an
  accessory without such a part, and the panel layout and the 3D view mount them
  beside or in front of their part with their own terminals. CSV, BMEcat and EPLAN XML
  carry them; the building services example signals a tripped residual current
  device through its CZ001. An accessory can also be a base the part stands on (the
  univers N component module under an NH fuse switch disconnector: the device gets
  its footprint and depth) or be built into the part (the undervoltage release and
  the auxiliary switch of a circuit breaker: their terminals are on the breaker, and
  their coils count as functions of the accessory, not as a second breaker). An
  enclosure part delivered with its plinth (`Plinth: 200`) gets it without a plinth
  part of its own. The Hager catalog adds the parts of a transformer-rated metering
  with PV: the univers cabinet FR25S2 with lifting eyes, component modules for the
  connection point zone, NH1 switches and transformers, LT153, HA354, SPA811Z, L73M,
  NBN116, MCN306, the h3+ breaker HNT161GR with motor operator, undervoltage release
  and auxiliary switch, the NA protection relay EU400, HTG911H, EZM100 and the meter
  cabinet FP62ZG2; example project 13 builds the distribution cabinet of an apartment
  building with them. Several of one base part lie side by side along the part (the
  current transformers clipped in behind the poles of an NH fuse switch disconnector
  strip). The Hager catalog adds the LVSG strips NH00 - NH3 for 185 mm busbar systems
  with the LVZW150 transformers and LVZVA-V aluminium terminals, the busbar terminal
  KS30C for Al cables, h3+ P630 HNW401DR with motor operator HXW042H, the residual
  current circuit breaker CDB640E (type B), the cabinet FR24H2 and the cable entry
  flange FZ402; new catalogs `janitza` (UMG 604-PRO) and `loxone` (energy meter for
  1 / 5 A transformers, Tree); example project 14 builds the main distribution of an
  industrial plant with them.
- **Data exchange:** PDF, DXF / DWG, SVG; the panel as glTF, STEP, IGES, IFC, JT and
  Parasolid; ERP / PDM / PLM connectors and Autodesk Vault.
- **Teams and automation:** a project server with page locks, roles and Active
  Directory / LDAP sign-in; a command line, an MCP server for AI agents and plugins.
- **Security:** the servers check the token before they read a request's body, send
  security headers with every answer, end sessions 30 days after the sign-in (sessions
  of earlier versions end at once), count failed sign-ins per name and client address
  so that nobody locks others out, and do not tell which user names exist. The data
  portal page runs only its own script: files that can run scripts (SVG, XML) are
  downloaded instead of shown and only web addresses become datasheet links. A
  manufacturer user can no longer put parts into the catalog of another manufacturer.
  Importing XML nested thousands of levels deep no longer crashes the parts server or
  the editor, and archives unpacking to more than 1 GB are refused. On a project
  server without token and accounts only its own machine creates users; reviewers
  approve and comment in their own name only; managers of a project cannot lift the
  denials of the administrators; anonymous callers cannot work under the name of an
  account. Links of texts are opened and exported only for web and e-mail addresses.
  The Vault and EPLAN clients send their token to their own server only, the MCP server
  keeps its files in one folder (`OPENECRAFT_MCP_ROOT`) and plugin programs are
  stopped after 5 minutes without answer.
- **Languages:** English, German, French, Spanish and 16 more.
- **Packages:** Windows setup, deb, rpm, AppImage, Flatpak, snap, tar.gz, macOS disk
  image and the web version. Every package, the web version included, carries the
  license texts of OpenECraft and of the libraries and fonts it contains
  (`THIRD-PARTY-LICENSES.html`); release files come with `SHA256SUMS`. The EPLAN Data
  Portal is read with the personal access token of the EPLAN account only.
