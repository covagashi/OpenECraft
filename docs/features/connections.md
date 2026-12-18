# Wires, cables, potentials and numbering

How connections get their cable, colour, cross-section and number, and how devices, pages and wires are numbered.

## Potential definitions

**Potential definitions** (*Connections › Potentials…*): kind (L, N, PE, DC +/−, signal),
voltage, wire colour (IEC 60757 codes) and cross-section per potential; presets
IEC 60204-1 (machinery, new projects) and IEC 60445 (phase colours). Wires without
their own colour / cross-section take them from a wire drawn joined to them (or
continued through an interruption point), else from the potential of their connection
(also behind terminals), otherwise from the project default for connections without
a defined potential; cable cores keep the cable's values.
A connection without a potential of its own takes the one before the poles of a device (never a protective conductor)
whose function definition passes it on (*Potential continues through the poles*: circuit
breakers, fuses, residual current devices, motor protection switches, overload relays,
main switches and main contacts by default, a meter through the pairs the current passes
through), so the wire after a circuit breaker is still L1; values set by hand there are
the branch's own and are not reported as differences.
The function definition says which connection points are a pole (*Current passes through*):
the built-in ones pair `1:2 3:4 5:6 7:8 N:N'`, `L1:T1`, `1/L1:2/T1` and the like of their
symbol, whatever designations the placed symbol has; a definition of the project for a
symbol with other names declares its own pairs. The check reports a protective device whose
definition has no pair that fits.
The wire properties show
the automatic value and where it comes from; the wire lists, panel wiring, duct fill,
ferrules, harnesses and marking use it. The check reports GNYE outside protective
conductors and PE in other colours, manual values that differ from the definition
and potentials without definition. *View › Wire colours* (saved with the project)
draws the wires in their colour on the schematic and in PDF / SVG export; two-colour
wires such as GNYE are drawn dashed in their second colour.
*Colour codes of the project* (in the same window, or `set_wire_color_code`) add codes
beside those of IEC 60757, each with its name and the colour it is drawn in, such as
`LBU` light blue for the neutral and `DBU` dark blue for DC control circuits; they are
accepted wherever a wire colour is (wires, potentials, the default, two colours such
as `WH/LBU`) and the wire lists, wire labels and marking show them as written. A code
that wires or potentials use cannot be deleted.

## Connection classes

**Connection classes** (*Connections › Connection classes*) give wires that are
electrically separate but follow one standard – control 24 V, safety, analog signals –
a shared colour, cross-section and wire type, without joining their nets. The pane
lists the classes with the number of wires of each; a class is renamed in its field
(Escape keeps the old name) and its wires follow. A wire, several wires or a
connection definition point pick their class in the field *Connection class* of the
properties; a definition point gives its class to the wires of its connection.
A wire takes a colour or cross-section set on it or on a wire drawn joined to it, else
that of its class or of the class of a wire joined to it, else that of its potential,
otherwise the project default: changing a class changes every wire of it that has no
value of its own. Removing a class gives its wires the values of their potential back;
renaming or removing a class whose wires lie on released pages asks for the next
revision. Pages copied into another project bring the classes the target lacks. The
check names wires of a class the project does not have.

## Cables

Cable definitions (tag, type, cores, cross-section, length, part from the
product group *Cables*). Wires are assigned to cores (several wires at once get the free
cores in order, the wires of one connection share a core; *Move up* and *Move down* of the cable
navigator, or `move_cable_core`, change the order of the cores, and so which free core the
next wire gets, while the wires keep theirs); cores and the cable tag are
shown on the schematic, with a stroke across the wire where a cable definition line of
the cable crosses it (else at 30 % of the wire). The core designation and the cable tag
of a selected wire can be dragged into place and keep their offset from there; *Reset*
in the wire properties (or `update_wire` with an empty `core_offset` / `cable_offset`)
places them automatically again. Cable overview and
cable diagram reports, cables in the BOM by length, checks for unknown cables, cores
used twice or not in the cable.

## Connection and cable definitions

Cable core labels keep clear of the definition line and their wire automatically.
Layout checks estimated text areas, other cable labels, wires, nearby symbol
graphics, pin/property/tag texts and free texts. It tries a bounded set of nearby
positions in a deterministic order; it does not guarantee that every crowded
drawing has a free place. Remaining conflicts have a red outline in the editor.
Existing manual offsets retain their original meaning and are never silently reset.

This rendering change also applies to automatic labels in existing projects,
including released pages and PDF/SVG exports. Releasing a page protects its data
from edits; it does not freeze the renderer. Manual offsets keep their positions.
For an unchanged record of an earlier release, keep the PDF exported at release.
The editor calculates one page layout per frame and uses the actual drawn text
areas for both selection and dragging. Multi-page exports reuse their project index.

Hover a core text or the cable tag beside a wire to see its drag target. Drag it
directly to move only the text, without first selecting the wire; this also works
with a previous multiple selection. Wire ends remain separate geometry handles.
Released pages and projects opened read-only cannot be changed this way.

Select a cable definition and choose **Align core labels…** in its context menu,
the Connections ribbon or its properties. Choose above/left or below/right and a
minimum clearance. The page shows a preview; nothing changes until **Apply**.
The crossed core labels of that cable on this page are aligned together, using a
common clearance increased when needed to avoid obstacles. Applying deliberately
replaces their manual positions in one undo step. Cable tag positions, wire
geometry, cable/core assignments and other pages stay unchanged. If no clear
placement is found, change the options or place the texts individually. Stored
positions survive save/reopen and use the same rendering path for SVG/PDF export.

To rename a cable, right-click its definition line or label and choose **Rename
cable…**. The same action is in the cable navigator and in the properties opened
with F2 or a double-click. The dialog selects the full tag: type the new tag and
press Enter, or press Escape to cancel. References on all pages follow the rename,
which can be undone in one step. Duplicate tags and changes to released pages are
rejected. Shared projects acquire the project and affected page locks before
applying the change. Cancelling releases only the locks newly requested by the
dialog, after their request finishes; locks protecting other local edits remain.
The action is also in *Connections › Cables*. Automation can use `rename_cable`
with `cable` (current full tag) and `tag` (new full tag).
Older project servers are supported: if the session snapshot endpoint is absent,
the editor combines the older snapshot with the session's lock status at the same
revision. A newer revision during loading is retried instead of mixing states.

Drawing a cable definition previews the crossed wires and free cores. Its
properties show assigned/unassigned counts and the assignment order, starting at
the first point of the line. Reversing the line reverses the order for free cores;
existing assignments keep their core. Cores already used elsewhere in the project
are unavailable. The cable label (for example `4x1.5`) describes the entered cable,
not the number of crossings.

If there are too few free cores or a crossed wire already has a conflicting
assignment, **none of the pending wires is assigned**. The line remains in the
plan with a check warning and a correction hint in its properties. Edit the core
list or select another cable, then choose **Assign crossed wires**. Existing
assignments must be changed explicitly in the wire properties; another cable is
never overwritten silently. The physical cable/core list is never enlarged
automatically to make a mismatch disappear.

When creating a new cable is blocked by a conflicting assignment, only the
definition line is kept: no unused cable is created. Select a cable in its
properties after correcting the conflict. An imported core designation without
a cable is also a conflict; clear or change it explicitly in the wire properties.
The disabled **Assign crossed wires** button explains shortages and conflicts
when hovered. Interactive previews reuse the session's assignment index; applying
always checks the current project again.

Automation uses `preview_cable_definition` with `page`, two `points` and an
optional `cable` for a read-only preview. `apply_cable_definition` takes `page` and
the definition `id`, and reports `changed` plus its resulting `assignment`.
`add_cable_definition` keeps its existing response fields and adds `assignment`,
including counts, free cores, conflicts and ordered wire/core candidates.

A connection definition point on a wire sets
number, colour and cross-section of the whole connection and the core of its wire; a
cable definition line drawn across wires makes them cores of a cable (new cable with
numbered cores, or a chosen one). A point stays on its piece of the wire when the wire
is moved, stretched, bent, rerouted, split by an inserted symbol or joined with a wire in line.
The number is read from the point, so it holds through these edits; a number typed for
the connection is the point's too, and automatic numbers written over those set by hand
take them off the points. Wires carry no number: numbering a connection without a
point places one for its number, drawn only as the wire number and moved with its wire, and
the wire numbers of an older project move onto such points when it is opened. When two
points of one connection give different values, as after joining two wires, the point
nearer the source of the connection counts; the check *Definition points that contradict
each other* (`conflicting_definition_points`) reports the connection once. The wire
properties show where the number and the values of
the points come from. A point placed on no line by the command
`place_definition_point` plans a connection between two connection points before it is
drawn; the command `list_connections` lists it with the values of the point. Once the connection is drawn, the check reports
the planned point, which it no longer reads. The check reports
lines of unknown cables; the check *Definition points on no line*
(`orphan_definition_point`) reports points beside wires.

## Connection symbols: T-junctions, corners, crossings and bridges

Three devices on one potential can be wired as A–B and A–C or as A–B and B–C; the
netlist alone cannot tell them apart. A **T-junction** (*Insert › Connections ›
T-junction*, placed where three wires meet) stores this choice with the project, in the
spirit of the connection symbols of EPLAN: its three ports are the stem (the direction
of the junction: left, right, up or down) and the two arms of the bar across it. Four
variants per direction name the *source* port and the order of the two *targets*:

| Variant | Source | First target | Second target |
| --- | --- | --- | --- |
| 1 | left / upper arm | the other arm (straight on) | the stem |
| 2 | right / lower arm | the other arm (straight on) | the stem |
| 3 | stem | left / upper arm | right / lower arm |
| 4 | stem | right / lower arm | left / upper arm |

The two physical wires of the connection run from the device at the source to the
device at the first target and to the device at the second target. The device of a
port is the first connection point along its wire, also across interruption points;
where the wire reaches another T-junction it hands on its targets (when the wire comes
in at its source) or its source. The connection list, the connection diagrams, the
panel wiring, the harnesses and every other consumer of the connections use this
result. Connections without a T-junction keep the schematic order as before, and a
junction that does not fit its wires (not three wires, not one in its direction, a
connection point on the spot) is ignored and reported by the check *Connection
symbols*, as are two symbols on one point and a connection whose symbols wire it in a
loop (more wires than its devices need, e.g. the sources of two T-junctions facing each
other across a wire).

The symbol is a short diagonal from the source to the second target (the first target
lies straight on): the wire to the second target bends into the diagonal instead of
starting at the junction's point, in its own colour, so the branch reads at a glance;
*Representation › Dot* draws the usual connection dot instead and
keeps the routing. The properties pane shows the four variants as previews with the
targets numbered, the direction, and the wires of the connection. Rotating or mirroring
the drawing turns the junction with its wires. Connection symbols follow their wires:
when a device or a drop moves along the rail, the T-junction slides with the drop; when
the rail moves, its drops stretch and the junction stays on it; when the whole node
moves the junction moves with it.

While a connection symbol tool is active, the Properties pane (shown again by the tool
when it was closed) holds the routings of the next symbol to pick from, Tab cycles them and R (Rotate) turns the symbol. A symbol just
placed is not selected, so these choices only affect the symbols still to place; a
placed one is changed by selecting it. A T-junction or a corner turns to the wires
already at its point (on a wire running through it, across that wire) and, with
*Auto-connect* on, to the most connection points facing it; the preview shows the wires
it will get. The chosen routing stays, and where several directions do as well, the
direction of R.

A **corner** (*Insert › Connections › Corner*) is the second connection symbol: two
wires meeting at a right angle, with four orientations (Tab or R picks the next one while
placing). It
changes no routing; its use is automatic wiring: with *Auto-connect* on, placing a
corner (or a T-junction) draws wires from connection points that face its free arms
straight on (also from a T-junction on a wire running through it), and a symbol placed
or moved so that a connection point faces a free arm is wired to it. So a corner at the meeting point of two connections wires both of them
in. A corner that fits its wires is drawn as nothing but the bend; one without its two
wires shows its arms in the error colour and is reported by the check.

A **crossing** (*Insert › Connections › Crossing*) connects the two wires crossing at
its point, which stay unconnected without one. It is two T-junctions joined: each end of
its straight line (vertical or horizontal) is wired straight on to the other end first
and across to one arm second; the two variants decide which end takes the left / upper
arm. In EPLAN's example, a vertical crossing of variant 2 leads a connection from above
to the bottom first and to the left second, and one from below to the top first and to
the right second. A **bridge** (*Insert › Connections › Bridge*) has four wires as well
and is a star from the side the connection comes from to the three others: the opposite
side first, then the left or upper, then the right or lower. Both can be drawn as a
dot, keep their routing then, and turn with the drawing. Every symbol is a list of
links between its arms; where a wire reaches another symbol, that symbol hands on the
devices of the arms linked with the one the wire comes in at.

Commands: `add_t_junction` (direction from the wires there when not given), `add_corner`
(arms from the wires there, e.g. `down left`), `add_crossing` (`line` vertical or
horizontal, `variant` 1 or 2), `add_bridge` (`direction` the connection comes from), all
with `autoconnect` to draw the wires to facing connection points, `update_connection_symbol`,
`list_connection_symbols` (kind, routing, links and the wires of each). `autoconnect`
takes the ids of connection symbols too.

## Source and target

Every connection runs from a source to a target: the *From* and *To* of the
connection list, the production wire list with its terminations of both ends, and
`list_connections`. The first rule that decides wins:

1. **Exchange:** *Exchange source and target* on a wire (its context menu or
   *Connections › Source and target*, `exchange_connection_ends --from -K1:13 --to -X1:3`)
   turns that one connection round in one undo step. The terminations and the other data
   of each end stay at their connection point, so they change columns with it.
2. **Preset:** a connection point of a placed function can be set as *Source* or *Target*
   (*Source or target* in its properties, `set_connection_point_end`); two ends with the
   same preset leave the decision to the next rule.
3. **The drawing:** directed T-junctions, drawn wire targets and the cables of a page with
   a cable per connection name their source.
4. **Project option** (*Connections › Wire crossings…*, *Source and target of
   connections*, `wire_settings --source_by`): *By placement* (the default, the end placed
   first: page, then left to right, top to bottom) or *By tag order* (the end whose device
   tag with its structure identifiers comes first, then the connection point, so that two
   functions give the same source wherever and whenever they are drawn). Ends without a tag
   keep the placement.

## Wire numbers

One number per connection (all its wire segments; the two sides of a
terminal are separate connections). Automatic numbering: sequential, page/column
(`3.4.1`) or by potential name (`L1`, `+24V`), with prefix and start value; manually
set numbers are kept. Shown on the schematic, in the connection list and the panel
wire list; checks for conflicting and duplicate numbers. A project with connection numbers
is written in file format 11, which version 0.1.6 and older refuse to open.

For pre-cut wires the project can number every wire instead (*One number per wire*
in the wire numbering, `set_wire_numbering --per wire`): a connection is split into
its wires as drawn between device connection points, so a connection looped from A
over B to C gets two numbers, one for A–B and one for B–C. Corners and T-junctions
do not split a wire, nor do interruption points (the wire goes on on another page).
The wire list takes the number of the wire between its two connection points, and a
number typed into a wire's properties or set by a connection definition point holds
for that wire alone.

## Numbering

**Numbering** (in the spirit of EPLAN's offline numbering): *Devices › Device
numbering…* renumbers device tags per structure and identifying letter in schematic
order (page, column, top to bottom) after a format: `{letter}{n}` (`-K1`),
`{letter}{page}.{n}` (`-K3.1`), `{letter}{page}{column}` (`-K34`) or NFPA style
`{page}{column}{letter}` (`-34K`), with start value, step, letters and scope, and a
preview of the new tags; everything that refers to a tag follows (parts, strips,
plugs, PLC data, panel layout, harnesses); tags of devices that are not placed
(device list, panel layout) are not given to others. *Home › Renumber pages…* numbers pages
with start and step, restarting per structure and keeping sub-pages (`3.a`; *Home › New page › New
sub-page* inserts `3.1`, `3.2`, … after the current page). Page sections hold pages
and subsections like directories (*Home › New section*, drag pages onto them in the
*Pages* navigator); the page names carry the section numbers (`2.3.1`), follow when a
section is renumbered or moved, and renumbering counts per section. *Section properties* sets what stands between the section and the page number in the names of all sections: `.` (`C.1`, the default), nothing (`C1`) or another character (`C-1`); a page moved to another section keeps its number (`C3` becomes `D3`; `set_section_separator`). The wire
numbering gets a *Format* scheme with placeholders (`{page}`, `{column}`, `{row}`,
`{potential}`, `{kind}`, `{color}`, `{cross_section}`, counter `{n}` counted per
value of the rest), counter digits and step, and potential kinds that get no number
(e.g. PE). Commands: `renumber_devices`, `renumber_pages`, `set_wire_numbering`.

**Tags of new devices**: *Devices › Device tags…* sets how a device gets its tag when
it is placed. By default it gets its identifying letters and the next number of its
structure (`-K1`, `-K2`). With *Tag new devices by format* the tag follows a format
that may name where the device is placed: `{letter}{page:2}.{column}{row}` gives
`-Q09.2B` to a breaker on page 9 in column 2, row B (`{page:2}` writes at least two
digits; `{column}` is the column the strip shows, continued over the project or the
structure when the plot frame numbers its columns so). A format can be set per identifying letter, a second device in the same
place gets `.2`, and with `{n}` the counter counts per place. Contacts and other
functions of a device keep its tag; moving a device never changes it, *Device
numbering…* starts from the same format and brings the tags in line with their places
again. Numbers once given are not given again unless *Fill the gaps of deleted devices*
is chosen; every tag given automatically is marked in the history. Commands:
`device_tags`, `next_device_tag`.
