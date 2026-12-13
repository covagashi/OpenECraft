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
