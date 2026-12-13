# Lighting calculation

Calculate the light of the luminaires in the rooms of a floor plan: the illuminance on the working plane as a map, the field of luminaires a room needs, and a report of what every room asks for and reaches.

## What is calculated

The calculation takes the rooms as the [layout](panel-layout.md) has them: their floor
plans, heights and inner walls, and the luminaires that are placed in them. Nothing is
drawn a second time.

- **Luminaires**: the items of a room whose part is a light of the building
  installation. One on the ceiling can hang below it and turn; the light it sends is
  the light distribution of its part ([light distributions](#light-distributions)).
- **Working plane**: the illuminance is calculated at the points of a grid on the
  working plane of the room, less a strip along the walls. The distance of the points
  follows the size of the room (0.2 m in a room of 1 m, 1 m in one of 10 m).
- **Direct light**: the light of every luminaire reaches every point by the inverse
  square law, with the intensity its light distribution has in that direction; walls
  shade it.
- **Reflected light**: ceiling, walls and floor are divided into patches that send on
  the light they get, by their reflectance, until nothing is left to send. An inner
  wall keeps the light on its side.
- **Furniture**: desks, shelves, partitions and machines are boxes that shade the
  light and reflect it; the cabinets that stand in a room are such boxes without being
  drawn again. A point of the working plane inside a box that stands through it is no
  part of the plane ([furniture and task areas](#furniture-and-task-areas)).
- **Task areas**: rectangles at a height where the light is calculated at points of
  their own and has to reach what is done there.
- **Glare**: the unified glare rating (UGR) of the luminaires, at the eyes of the
  observers of a room or at assumed seats ([glare](#glare)).
- **Daylight**: a scene of its own, the daylight factor: what an overcast sky gives the
  working plane through the windows, the luminaires off; and the rooms with their
  luminaires and the daylight together.
- **Sun and sky at a moment**: the daylight in lux on a day, at a time and under a
  clear, partly cloudy or overcast sky, with the sun where the place of the plot puts
  it and the patches of sunlight it casts.
- **Blinds**: a window has a blind of fabric or of slats, lowered as far as it is; at
  a moment it takes the sun and the sky off the part it covers and scatters what it
  lets through into the room.
- **A year of weather**: the daylight of a room in every hour of a year at its place:
  the daylight autonomy, the hours too dark and too bright and the hours of sun.
- **Result**: the maintained illuminance on average, at the darkest and at the
  brightest point, the uniformity (darkest over average), the illuminance of the walls
  and the ceiling, the luminous flux, the power and the power per area.

The result is a planning aid, not a verification according to a standard: the
maintained illuminance of the room with its furniture, without daylight.

## Light distributions

A part takes the light distribution its manufacturer publishes, as an EULUMDAT (`.ldt`)
or IES (`.ies`) file, in the tab *Graphics* of the [part editor](parts.md), which shows
it as a polar diagram with its luminous flux. It is stored with the part, in the
project and on the parts server. The generic luminaires of the catalog have one.

| The part has | The calculation uses |
| --- | --- |
| A light distribution | The intensities of the file, turned with the luminaire |
| Only a luminous flux (`Luminous flux: 3600 lm` in its technical data) | A matt surface shining downwards with this flux; the results name it as estimated |
| Neither | Nothing: the luminaire stays dark, and the check names it |

## The inputs of a room

| Input | Meaning | Default |
| --- | --- | --- |
| *Use* | What the room is for: office, meeting room, corridor, workshop, living room and others, each with the illuminance and the uniformity it asks for (`list_lighting_uses`) | None |
| *Required illuminance*, *Required uniformity* | Typed values go before those of the use | Those of the use |
| *Working plane* | Height above the floor | 750 mm |
| *Wall zone* | Strip along the walls that is no part of the working plane | 500 mm |
| Reflectances | Of the ceiling, the walls and the floor | 0.7, 0.5, 0.2 |
| *Maintenance factor* | The share of the light that is left with aged lamps and dirty surfaces | 0.8 |
| *Limit of the glare rating* | Largest glare rating (UGR) allowed, 10 to 40 | That of the use |

The values of the uses are those commonly published from EN 12464-1 for workplaces
(an office 500 lx with a uniformity of 0.6, a corridor 100 lx with 0.4) and usual guide
values for dwellings.

The uses of workplaces also name the largest glare rating allowed (an office UGR 19,
a corridor UGR 28).

## Furniture and task areas

*Lighting › Furniture* puts a piece of furniture into the room picked; *Lighting data*
offers the same under *Furniture and task areas*.

| Kind | Width × depth × height | Reflectance |
| --- | --- | --- |
| *Desk* (`desk`) | 1600 × 800 × 750 mm | 0.5 |
| *Shelf* (`shelf`) | 1000 × 400 × 2000 mm | 0.5 |
| *Partition* (`partition`) | 1600 × 60 × 1600 mm | 0.5 |
| *Machine* (`machine`) | 2000 × 1000 × 1800 mm | 0.3 |

A piece of furniture is a box. Its name, place, turn, size, height above the floor (a
shelf on a wall) and reflectance are set in *Lighting data*, and it is dragged to its
place in the lighting view. It shades the light of the luminaires and the light the
surfaces reflect, and its sides reflect light themselves.

*Lighting › Task area* adds a task area: a rectangle where the light is calculated at
points of its own. With a piece of furniture picked it lies on its top and moves,
turns and rises with it. A task area has to reach the illuminance and the uniformity
of its use, or typed values, or those of its room. The band of 500 mm around it has to
reach the next lower step, with a uniformity of 0.4.

| Task area | Band around it |
| --- | --- |
| 750 lx and more | 500 lx |
| 500 lx | 300 lx |
| 300 lx | 200 lx |
| 200 lx | 150 lx |
| Less | The same |

A click on what is picked picks what lies below it: the desk under its task area.
*Delete* takes the furniture or the task area picked out of its room.

## Glare

The glare of the luminaires is rated by the unified glare rating (UGR, CIE 117): the
luminance of every luminaire as an observer sees it, its size in the field of view and
how far it lies off the line of sight (Guth's position index), against the luminance
of the background that the reflected light of the room gives the eyes.

*Lighting › Observer* puts an observer into the room picked: a place, the height of
the eyes (1200 mm seated, 1700 mm standing) and the direction of view, set in
*Lighting data* and dragged in the lighting view, which writes the rating below each
observer. A room without observers is rated at assumed seats: on a grid of 1.5 m,
seated, looking along both axes of the room. *Lighting › Glare* shows them, each
looking the way the luminaires glare most. The rating of a room is that of its worst
seat; it has to keep to the limit of the use, or to the *Limit of the glare rating*
typed for the room.

| What | How it counts |
| --- | --- |
| Luminance of a luminaire | Its intensity towards the eyes over the luminous area seen from there, as new: without the maintenance factor |
| A long or a near luminaire | Part by part |
| A luminaire behind furniture or a wall | Not at all |
| Field of view | Luminaires ahead of and above the eyes, as far to the side and upwards as the position index goes |
| Background | The light the surfaces reflect to the eyes, facing the direction of view |

| A room is not rated when | Why |
| --- | --- |
| A luminaire has no light distribution or no luminous area: one calculated from its luminous flux, one that stays dark, one on a wall | Its luminance is not known |
| A luminous area is below 0.005 m² or above 1.5 m² | The rating is not made for such sources |
| A luminaire sends less than a tenth of its light downwards | Light by way of the ceiling is not rated this way |
| No light is reflected to the eyes | There is no background to hold the luminaires against |

The rating is a planning aid as the illuminance is: calculated for the places and
directions given, not taken from the table of a manufacturer.

## Emergency lighting

When the mains fail, only the luminaires that shine in emergency operation light the
rooms. The calculation takes what they give straight on the floor, 20 mm above it and
without the light the surfaces reflect, and holds it against what is asked for:

| Where | Asked for | Calculated at |
| --- | --- | --- |
| Escape route | 1 lx on its centre line and 0.5 lx on its middle band, half as wide as the route; the brightest point at most 40 times the darkest | Points every 250 mm along the route, room by room |
| Open area | 0.5 lx on the floor less a border of 500 mm; the brightest point at most 40 times the darkest | The points of the room |
| High-risk task area | A tenth of the illuminance of its use, at least 15 lx, with a uniformity of 0.1 | The points of the task area |

The values are commonly published ones. The result is a planning aid, not a
verification according to a standard.

| A luminaire shines in emergency operation when | With |
| --- | --- |
| Its part has `Emergency luminous flux: 250 lm` or `Emergency luminous flux: 10 %` in its technical data | That luminous flux, or that share of its own |
| It has an *Emergency unit* in *Lighting data* | The luminous flux typed there, whatever its part says |

An emergency luminaire, a light whose plan symbol is the emergency light, is dark while
the mains are there and does not count in the usual calculation. A luminaire with an
emergency unit counts in both.

*Lighting › Escape route* adds a route to the level of the room picked, from the middle
of the room to its door. Picked in the lighting view it shows its points: they are
dragged, a double click on the route adds one, and *Lighting data* has its name, its
width (500 to 2000 mm) and its points. A route leads through rooms and doors to its
exit, its last point. An emergency luminaire has to hang within 2 m of the exit, of
every bend and of every door the route passes; the view marks the places without one
and the darkest point of a route that does not reach what is asked for.

*Open area* among the inputs of a room and *High-risk task area* in the form of a task
area ask for their values. *Lighting › Emergency* shows the rooms in emergency
operation, on a scale of its own from 0.2 to 100 lx.

## Daylight

By day the rooms get their light through their windows. The scene *Daylight factor*
calculates what an overcast sky gives the working plane, the luminaires off, in percent
of the light on an open field under the same sky: the daylight factor. It does not
depend on the place, the time or the way the windows face.

- Daylight comes in through the windows in the outer walls of a room and through the
  roof windows above it. A window in a wall to another room of the same level lets
  none in.
- A point gets the light of the part of the sky it sees through each window, the light
  the ground outside sends back (it reflects 0.2 of what it gets) and the light the
  ceiling, the walls, the floor and the furniture reflect. Furniture shades the
  windows.
- Glass reflects less than the wall it lies in, by day and under the luminaires.
- The opening of a window is as deep as the outer walls of its room are thick, 300 mm
  without a value (*Outer walls* among the inputs of the room); a roof window lies as
  deep as its roof is thick. A deep opening hides part of the sky from the points
  beside it.
- The buildings of the plot stand around the room: the outer walls and the tops of the
  other rooms and the roofs with their overhangs, those of its own building too. They
  hide the sky and send back 0.3 of the light they get, and the ground at their foot
  is darker.

| A window lets through | From |
| --- | --- |
| The light transmittance of its glass, 0.7 without a value | *Lighting data* of its room, or `Light transmittance: 80 %` in the technical data of its part |
| Less the share of its frame and bars, 0.3 without a value | *Lighting data*, or `Frame share: 20 %` in the technical data of its part |
| Less the dirt on the glass, 0.9 without a value | *Dirt on the glass* among the inputs of the room |

A room asks for the daylight factor of its use – 2 % where people work, 1.5 % in a
living room, 1 % in a bedroom, none in corridors and stores – or for the one typed as
*Daylight factor* among its inputs. It has it when half of the working plane reaches
it: the median counts, not the average, which a bright strip at the windows raises.

The plot can say what the sky gives at its place: the *Median illuminance outside*,
the illuminance under the open sky that half of the daylight hours of a year reach,
from the climate data of the place. A room whose use asks for daylight then asks for
the daylight factor that gives 300 lx at it – 2.2 % at 13 900 lx – and a daylight
factor typed for the room stays.

Trees, the buildings beyond the plot and the land around it are no part of the
calculation. The values asked for are commonly published ones. The result is a
planning aid, not a verification according to a standard.

*Lighting › Daylight factor* shows the rooms by day, on a scale of its own from 0.2 to
20 %.

*Lighting › With daylight* shows the rooms with their luminaires and the daylight
together: the illuminance of the luminaires and, at every point, its daylight factor
of the *Illuminance outside* of the plot, 10 000 lx under an overcast sky without a
value. The glare rating and the task areas stay those of the luminaires alone and are
not shown in this scene.

*Lighting › At a moment* shows the rooms by day at one moment: a day of the year, a
time and a sky, in lux on a scale of its own up to 50 000 lx. The sun stands where the
place and the moment put it – the latitude, the longitude and the north of the
reference point of the plot (*Reference point*) – and shines through the windows as a
beam: the patches of sunlight on the floor and the walls are outlined on the plan and
in 3D, and the sides of the openings, the buildings and the roofs of the plot shade
them.

- *Lighting › Moment* sets the month, the day, the time – a slider through the day –
  and the sky, and says how high the sun stands, in which direction, and when it rises
  and sets. The clocks run in the time zone of the longitude; with *Typed* what they
  are ahead of UTC is typed, summer time counted in.
- The sky is clear, partly cloudy or overcast: the CIE standard general skies 12 and 7
  and the standard overcast sky, as bright as the IES daylight availability gives them
  for the height of the sun. A clear sky is brightest around the sun.
- Glass lets less light through the flatter it comes in; the ground and the faces
  outside send back what the sun and the sky give them.
- *Lighting data* says of the room picked what it has at the moment and for how many
  hours of that day the sun shines into it; the sheet of the room in the report has a
  note of it once the moment was set.

Without a latitude and a longitude the sun cannot be placed: the scene stays empty,
and the check *Daylight* says so once the moment was set. The patches are outlined as
the windows cast them: furniture in the room does not cut them. The haze of a place,
clouds that move and the weather of a year are no part of a moment.

A window that looks to the sky can have a **blind**: *Lighting data* lists the windows
of the room picked under *Blinds*, each with a common blind to choose – a screen
fabric, a translucent roller blind, a blackout blind, a venetian blind with slats of
25 mm, a louvre blind with slats of 80 mm – and its values, and *Lighting › Blinds*
gives all windows of the room one, lowers them all the way or half, raises them or
takes them away.

- A blind is lowered from the upper edge of its window by a share of its height; the
  part below it stays open.
- A *fabric* lets a share of the light through (*Transmittance*); the share that is
  *Openings* goes straight on, and the sun with it, the rest is scattered, half up and
  half down.
- *Slats* have a width, a distance, a *Tilt* – 0° flat, 90° closed with the outer edge
  down – and a *Reflectance*. Light that passes between two slats goes straight on:
  flat slats of 25 mm at 20 mm let the sun through below 39° and none above. What a
  slat stops it reflects, to the slat above or below and from there into the room:
  the sun from above goes up to the ceiling.
- The patches of sunlight end where a blind that lets no sun through begins, and the
  blinds that are lowered are drawn along their windows on the plan and before them in
  3D.

Blinds belong to the daylight at a moment and over a year: the daylight factor, the
rooms with their luminaires and the daylight together and the hours of sun are those of
the windows without them. A blind is taken as lying in the inner side of its window,
whatever side of the glass it is on, and curved or perforated slats are not told apart
from flat ones.

**Glare from the windows** is rated at the moment of the plot and over the year, at the
observers of a room or, without any, at its assumed seats – these look along both axes
of the room, both ways – and the worst direction of view counts. The measure is the
daylight glare probability (DGP) of Wienold and Christoffersen: the share of people
the view disturbs, from the illuminance at the eyes and from the luminance, the size
and the place in the field of view of every glare source – the pieces of the windows
with the sky, the ground and what stands outside behind them, a blind that covers
them, and the sun where it is seen.

- *Lighting data* gives the probability at the worst seat of the room at the moment,
  and that of an observer, with how it is felt: *imperceptible* up to 0.35,
  *perceptible* up to 0.40, *disturbing* up to 0.45, *intolerable* above. The lighting
  view writes it below each observer, and the sheet of the room in the report has a
  note of it.
- Over the year the share of the hours of use with disturbing glare – a probability
  above 0.40 – counts at each seat. The probability of an hour comes from the
  illuminance at the eyes alone (the simplified form of the same authors), or, where
  the sun is seen, with the sun as a glare source.
- A lowered blind lowers it: no sun is seen through a fabric without openings, and less
  light reaches the eyes.

As for the luminaires, the windows are as new, without the dirt on the glass; the
surfaces of the room count in the light at the eyes but are no glare sources.

A **year of weather** tells what the daylight gives a room over all its hours of use.
*Lighting › Weather* and the pane *Daylight over the year* read a weather file (EPW)
of the place – the radiation of the sun and of the sky in each of the 8760 hours of a
year – or, with *Typical days*, make a year up for the place of the plot out of clear,
partly cloudy and overcast days: enough to compare rooms and windows where no file is
at hand, not the weather of the place. The illuminance that half of the daylight hours
of the year reach becomes the *Median illuminance outside* of the plot.

- The sky of each hour follows the sun and the clouds of that hour (the all-weather
  sky of Perez). The room is calculated once for each of 145 patches of the sky, and
  every hour is put together from them, with the sun where it stands.
- *Daylight autonomy* is the share of the hours of use in which the daylight alone
  reaches the required illuminance: at each point of the working plane as a map
  (*Lighting › Daylight autonomy*), on average over the plane, and the share of the
  plane where it is at least half of the hours.
- The hours of use follow the use of the room: an office from 8 to 18 o'clock on five
  days a week, a classroom from 8 to 16 o'clock, a sales area from 9 to 20 o'clock on
  six days.
- *Too dark* and *Too bright* are the shares of the hours of use with less than 100 lx
  and with more than 3000 lx of daylight on the working plane.
- *Lighting › Hours of sun* shows the hours of the year in which the sun shines on
  each point of the working plane, the blinds raised.
- Over the year the blinds of a room are as they are set in the hours in which the sun
  shines on its working plane, and raised in the others; with *Blinds over the year ›
  As set all year* in *Lighting data* they stay as set.
- The pane *Daylight over the year* lists the rooms with these figures and shows every
  hour of the year of the room picked: the days from left to right, the hours of each
  from the bottom up, in the colours of the illuminance.
- *Glare* in that pane and *Hours with glare from the windows* in *Lighting data* give
  the share of the hours of use with disturbing glare at the seat with the most.

The year of a room takes some seconds. It is calculated in the background – in the
browser step by step, with its progress in the pane and in the status bar – and stays
until the room by day, its blinds, its use or the weather change; the luminaires do
not change it. The report has no rows of the year: `calculate_daylight_year` gives its
figures.

## The Lighting workspace

*Tools › Lighting* opens the workspace *Lighting* with its tab
([user interface](../user-interface.md)).

- The *Lighting view* shows the rooms of a level with their luminaires and the
  illuminance as bands of colour, isolines and values; *3D* shows the rooms with the
  illuminance of their ceilings, walls and floors. A luminaire on the ceiling is
  dragged to its new place and the map follows.
- *Lighting data* holds the inputs of the room picked, or the place, the suspension
  and the turn of the luminaire picked.
- *Lighting results* lists the rooms with what is required and reached.
- Furniture and task areas are drawn on the plan and in 3D and are picked and dragged
  like the luminaires; a task area shows its average illuminance, and *Lighting
  results* lists the task areas below their rooms.
- Observers are drawn on the plan with the way they look and their glare rating, and in
  3D at the height of their eyes; *Lighting results* has the rating of every room in the
  column *UGR* and lists the observers below their rooms.
- Escape routes lie over the rooms of their level with their name, the illuminance at
  their darkest point and the largest over the smallest; *Lighting results* lists the
  escape routes, the open areas and the high-risk task areas below the rooms.
- *Lighting data* lists the windows of the room picked with their glass and their
  frame; *Lighting results* lists the daylight factor of the rooms that ask for one
  below the emergency lighting. With nothing picked, *Lighting data* holds the
  daylight of the plot: the *Illuminance outside* and the *Median illuminance
  outside*.
- *Daylight over the year* holds the year of weather of the plot and lists the rooms
  with their daylight autonomy, their hours too dark and too bright and their hours of
  sun; the group *Year* of the tab shows the two maps of the year and opens the pane.

The rooms are calculated in the background whenever they change.

## A field of luminaires

With a room picked, *Lighting data* offers the luminaires for the ceiling under *Field
of luminaires*. *Arrange* puts the smallest regular field of the chosen luminaire that
reaches the required illuminance on the ceiling, in one undo step. The number is found
by calculating fields of rows and columns, not from a table. The luminaires that hang
there make way for the field, or stay and count with *Keep the luminaires on the
ceiling*.

## Report and export

| Output | Where | Content |
| --- | --- | --- |
| Report *Lighting of the rooms (illuminance)* (`lighting`) | Pane *Reports*, a report page, `report` | A row per room: use, required values, average and smallest illuminance, uniformity, luminaires, luminous flux, power, power per area and whether the room reaches what it asks for |
| Export *Lighting report* as PDF (`lighting_report_pdf`) | *File › Export*, `export` | A page per room: the floor plan with the map, its values and its legend, the results, the basis of the calculation, the luminaires with their parts, and the note that it is a planning aid |
| Export *Lighting report* as SVG (`lighting_report`) | *File › Export*, `export` | The same sheets below each other in one drawing |
| Export *Rooms and luminaires for DIALux and Relux* as STF (`lighting_stf`) | *File › Export*, `export` | The rooms with their outline, height, working plane, doors and windows and the luminaires at their places, turned as here; a section per kind of luminaire with manufacturer, order number, size, power and luminous flux |
| Export *Rooms and luminaires for DIALux and Relux* as IFC (`lighting_ifc`) | *File › Export*, `export` | IFC 2x3: the buildings with a storey per level, a space per room with the illuminance it asks for, and the luminaires in their rooms with their type (manufacturer, order number, power, luminous flux) |

Both exports of the report take the rooms that have luminaires or ask for light; the
option `room` gives the sheet of one room.

The two files for DIALux and Relux carry all rooms and their luminaires to another
lighting program, so that neither is drawn a second time there; `lighting_stf` takes
the option `room` too. They name no light distribution: the other program finds the
luminaire by manufacturer and order number, or its LDT or IES file is assigned there.
STF has no public description; the file holds what open exporters of it write. The
IFC file was read back with the IFC reader of FreeCAD. Neither file has been opened
in DIALux evo or ReluxDesktop yet.

The report lists the task areas of a room below it. The sheet of a room has them with
what they ask for, what they get, the average of the band around them and whether they
reach it.

The report has the glare rating of every room in the column *UGR*; a room above its
limit does not reach what it asks for. The sheet of a room names the rating and its
limit, shows the observers with theirs and says when the room is rated at assumed seats
or why it is not rated.

The report lists the escape routes, the open areas and the high-risk task areas below
the rooms, each with what it asks for, the illuminance at its darkest point and whether
it reaches it. The sheet of a room that is an open area or has a high-risk task area
says in its notes what it keeps in emergency operation.

The report lists the daylight factor of the rooms that ask for one below the emergency
lighting: on average, at the darkest point and on half of the working plane, and
whether the room reaches it. The sheet of such a room says it in its notes.

## Check

The check *Lighting: rooms and luminaires* of the project check names, once a room is
set up for the calculation: a use that is not in the table, a working plane that is not
below the ceiling, luminaires outside the floor plan of their room, luminaires that are
calculated from their luminous flux only and luminaires that stay dark.

The check also names furniture and task areas whose middle lies outside the floor plan
of their room.

The check also names observers who stand outside the floor plan of their room.

The check *Emergency lighting: escape routes, open areas and high-risk task areas* names
an escape route that is too dark on its centre line or its middle band or too uneven, a
route that runs outside the rooms of its level, an exit, a bend or a door without an
emergency luminaire within 2 m, an open area that is too dark or too uneven and a
high-risk task area that does not keep its light.

The check *Daylight: rooms that ask for a daylight factor* names a room with a
daylight factor typed among its inputs that has no window to the sky or does not reach
it on half of its working plane. What a use alone asks for raises no warning: the
report says whether it is reached.

## Command line

Everything the workspace does is a command of the [command line](../command-line.md)
and the MCP server:

```bash
openecraft-cli new_project --example office_lighting --path office.oec
openecraft-cli list_lighting_uses -p office.oec
openecraft-cli set_room_lighting -p office.oec --room +MR1 --use meeting --plane 750
openecraft-cli import_photometry -p office.oec --path panel.ldt --part PRJ.PANEL-LED-600
openecraft-cli estimate_luminaires -p office.oec --room +MR1 --part PRJ.PANEL-LED-600
openecraft-cli arrange_luminaires -p office.oec --room +MR1 --part PRJ.PANEL-LED-600
openecraft-cli add_furniture -p office.oec --room +MR1 --kind shelf --x 4700 --z 2000 --angle 90
openecraft-cli add_task_area -p office.oec --room +MR1 --x 1000 --z 1000 --use office
openecraft-cli add_observer -p office.oec --room +MR1 --x 1000 --z 2000 --angle 0
openecraft-cli add_escape_route -p office.oec --room +MR1 --points "2500,2000 1500,0"
openecraft-cli calculate_emergency_lighting -p office.oec
openecraft-cli set_glazing -p office.oec --id 57 --transmittance 0.8 --frame 0.2
openecraft-cli set_blind -p office.oec --id 57 --preset venetian_25 --lowered 0.5
openecraft-cli calculate_daylight -p office.oec --room +MR1
openecraft-cli set_daylight -p office.oec --outside 8000 --median 13900
openecraft-cli calculate_with_daylight -p office.oec --room +MR1
openecraft-cli set_daylight -p office.oec --month 6 --day 21 --time 14.5 --sky clear
openecraft-cli sun_position -p office.oec
openecraft-cli calculate_daylight_at_moment -p office.oec --room +MR1
openecraft-cli import_weather -p office.oec --path berlin.epw
openecraft-cli set_weather -p office.oec --synthetic
openecraft-cli calculate_daylight_year -p office.oec --room +MR1
openecraft-cli calculate_lighting -p office.oec --room +MR1
openecraft-cli report -p office.oec --kind lighting --format csv
openecraft-cli export -p office.oec --format lighting_report_pdf --path lighting.pdf
openecraft-cli export -p office.oec --format lighting_report --options room=+MR1 --path meeting.svg
openecraft-cli export -p office.oec --format lighting_stf --path office.stf
openecraft-cli export -p office.oec --format lighting_ifc --path office.ifc
```

`list_lighting` lists the rooms with their inputs and luminaires, `set_luminaire`
moves, hangs or turns a luminaire, and `calculate_lighting` with `--points` also gives
the value at every point of the grid.

`add_furniture`, `set_furniture` and `delete_furniture` put furniture into a room,
change it and take it out, `add_task_area`, `set_task_area` and `delete_task_area` do
the same for task areas, and `calculate_lighting` gives the values of every task area.

`add_observer`, `set_observer` and `delete_observer` put observers into a room, change
them and take them out, `set_room_lighting` with `--ugr_limit` sets the limit of the
room, and `calculate_lighting` gives the glare rating of the room with its limit, its
worst seat and every observer.

`add_escape_route`, `set_escape_route` and `delete_escape_route` add an escape route to
the level of a room, change it and take it off; `set_room_lighting` with `--open_area`,
`add_task_area` and `set_task_area` with `--high_risk` and `set_luminaire` with
`--emergency`, the luminous flux of an emergency unit, say what is asked for and what
shines; `calculate_emergency_lighting` gives the routes and the rooms with their light
in emergency operation.

`calculate_daylight` gives the daylight factor of a room or of every room with its
windows, with `--points` at every point of the grid; `set_glazing` sets the glass and
the frame of a window by the id `list_lighting` shows, and `set_room_lighting` with
`--daylight_factor`, `--glass_dirt` and `--wall_thickness` what the room asks for, the
dirt on its glass and how thick its outer walls are. `set_daylight` sets the
illuminance outside and the median illuminance outside of the plot, and
`calculate_with_daylight` gives the rooms with their luminaires and the daylight
together, with `--outside` at another illuminance outside.

`set_daylight` with `--month`, `--day`, `--time`, `--sky` and `--zone` (or
`--zone_of_longitude`) sets the moment of the plot. `sun_position` tells where the sun
stands then – or at a typed place, date and time – with sunrise and sunset, and
`calculate_daylight_at_moment` gives the rooms in lux under the sun and the sky of the
moment, with their patches of sunlight, the hours of sun of that day and the glare from the
windows (`glare`: the daylight glare probability and its class at the worst seat and
at every observer).

`set_blind` gives a window – by `--id` – or every window of a room that looks to the
sky – by `--room` – a blind: a common one by `--preset` (`screen`, `roller_blind`,
`blackout`, `venetian_25`, `louvres_80`) or one of `--kind fabric` with
`--transmittance` and `--openness` or of `--kind slats` with `--width`, `--spacing`,
`--angle` and `--reflectance`; `--lowered` says how far it is down, 0 to 1, and
`--remove` takes it away. `list_lighting` shows the blind of every window.

`import_weather` reads a weather file (EPW) as the year of weather of the plot;
`set_weather` takes its text (`--content`, `--file`), makes a year up with `--synthetic` –
at `--latitude` and `--longitude`, or at the place of the plot – or takes the year away
with `--remove`. `calculate_daylight_year` gives the daylight autonomy, the shares of
the hours too dark, useful and too bright, the hours of sun, the hours with the blinds
lowered, the average of each month and the share of the hours with glare from the
windows (`glare`) of a room or of every room, with `--points` at
every point of the grid; `set_room_lighting` with `--blinds_fixed` keeps the blinds of
a room as they are set all year.

## The example

The example project *19 · Office lighting* (`office_lighting`) has an open-plan
office, a corridor and a meeting room on one level: LED panels with a light
distribution of their own in the offices, downlights in the corridor, each room with
the field *Arrange* gives it, the installation plan of the level and the report of the
rooms as pages.

The office is furnished with two blocks of desks and a shelf, the meeting room with its
table; every desk and the table is a task area that reaches what its room asks for.

At every desk of the office sits an observer who looks across it. The panels have a
cover of prisms against glare: the rating stays below UGR 19 at the observers of the
office and at the assumed seats of the meeting room.

When the mains fail, emergency units keep every second panel of the office alight with
300 lm and the downlights of the corridor with 150 lm. The office is an open area, and
an escape route leads from it through its door and along the corridor to the entrance;
both reach what is asked for.

By day the windows of the office – a band in one wall and a window in the wall beside
it – and of the meeting room give half of their working planes more than the 2.2 % that
are 300 lx at the 13 900 lx typed as the median illuminance outside of the plot.

The building stands in Berlin, the windows of the office to the south. The moment of
the plot is 21 March at 10:00 under a clear sky: the sun shines into the office and
draws its patches on the floor, and not into the meeting room on the north side. The
three windows to the south have venetian blinds, half lowered: the patches come from
the lower halves of the windows alone, and the slats send some of the sun to the
ceiling.

The plot has a year made up of typical days at its place. Over it the daylight alone
gives the office the 500 lx it asks for in about 60 % of its hours of use, its blinds
down in the hours in which the sun shines on the desks; the meeting room on the north
side reaches them in about 40 %, and the sun hardly gets into it.

At the moment of the plot the glare from the windows stays imperceptible at the desks
of the office, the blinds half down. Over the year it disturbs at the worst desk in
about 4 % of the hours of use, the blinds down in the hours of sun; in the meeting room,
which has none, the assumed seat nearest the window looking at it has it in about 16 %.
