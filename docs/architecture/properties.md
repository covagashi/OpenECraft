# Properties

How properties are defined, how block properties are computed by formats, how placed properties are arranged and how the catalog is published.

**In short:** every property, built-in or custom, is a definition in the schema registry. A property either holds a
value that people enter, or it is a **block property**: its value is computed by a **format** from other properties.
A custom property is a named property that a user or a company defines; it can be either kind, so a custom block
property is a named, reusable format. Where and how a property appears on a page is a separate **property
arrangement**.

## Property definitions

Built-in and custom properties have the same definition. Custom properties have the same powers as built-in ones.

| Field | Meaning |
| --- | --- |
| ID | Hidden and permanent, an ObjectId like every object's, written `"client.counter"` in files ([ids-and-names.md](ids-and-names.md)) |
| Name | Readable and namespaced with dots, for example `core.device.rated_voltage` or `acme.motor.duty_cycle`. The dots form the levels of the property tree. Editable, because references use the ID |
| Displayed name | Translatable |
| Description | Translatable; shown in selection dialogs and the property catalog |
| Object kinds | The kinds it applies to: project, page, device, function, terminal, connection, cable, PLC point, part, part reference, segment, interruption point and so on. A property on part references is also indexed on every object that can carry parts |
| Value type | Boolean, integer, decimal, date, date and time, single-language text, multilingual text, value with unit, link |
| Unit group | For values with unit: the quantity, such as power or length. Values are stored in SI units and shown in the unit the view asks for; lengths and angles are entered and shown in millimetres and degrees unless the view asks otherwise |
| Input | Free input, selection list, free input with selection list, self-extending selection list (new entries join the list), or block property (computed by a format) |
| Choices | The entries of a selection list, translatable, in a set order |
| Default | The value while none is set |
| Bounds | Lower and upper bound for numbers, values with unit, dates and indexes; checked on input and by a check ([Validation and protection](#validation-and-protection)) |
| Pattern | A regular expression the text must match, or a format expression that returns an error text; also per tag component |
| Protection | `none`, `ui` (write-protected in dialogs; operations from import, the API and scripts may still change it) or `locked` (no operation changes it without the right to override) |
| Inherit from region | Whether an object without its own value takes it from the region that contains it ([Regions](queries.md#regions)) |
| Index | Number of indexed values `[1]` to `[n]`; `[0]` addresses all of them |
| Category | The group the property is shown in |
| Read-only | Values that are computed or taken from the model |
| Translate | Multilingual values that the translation tools should translate |
| Override | The levels at which the value or the format may be changed, from the most general to the most specific: library, project, function category, symbol, single object. An override is marked where it is shown and can be reset to the inherited one |
| Deprecated | Hidden from new use; removed only once no object uses it |

Rules:

- **Where values live.** A value is written in the object's own record, keyed by the property's ID
  ([storage.md](storage.md#storage)); in memory an index by property serves tables, filters and reports. A property
  edit therefore changes the file of that object only.
- The value type and the object kinds change only through an upgrade step that converts the stored values (section
  [Schema evolution and versions](versions.md#schema-evolution-and-versions)).
- Custom properties travel with macros and library items. A project setting decides whether property definitions
  that arrive with a macro are accepted.
- Definitions are exported and imported as library items.
- **Formats refer to properties by ID.** A format is written with names, so it stays readable, but every name in
  it is bound to the hidden ID of its property when the format is saved: the file keeps the text and, beside it, the
  list of names with their IDs. When a property is renamed, the format still finds it by ID and its text is shown
  with the new name, also in master libraries and projects that are not open. The same holds for report
  definitions, filters and every other place that names a property, a function definition or a library item.
- **Order of resolution when read.** The first level that has a value wins; the result is resolved when read and
  never stored, so moving an object into or out of a region changes it without an edit of the object. This table is
  the one order; the code's `CHAIN` (`properties.rs`) follows it.

  | # | Level | Note |
  | --- | --- | --- |
  | 1 | Own | The object's own value |
  | 2 | Device | The device the object belongs to |
  | 3 | Region | The containing region, innermost first, only for properties that opt in (*Inherit from region*); placed by the user on this page, so it comes before symbol and part (`model::region`, roadmap 2.37) |
  | 4 | Symbol | The symbol's value |
  | 5 | Part | The part's value |
  | 6 | Page | The page's value |
  | 7 | Project | The project's value |
  | 8 | Outer | Settings only ([storage.md](storage.md#settings-and-maintenance)): the user's, the workstation's, then the company's value |
  | 9 | Default | The definition's default: the program default of a setting |

- **Short names.** A short name such as `rated_voltage` is found among the properties of the object's kind; the full
  name is needed only where two namespaces use the same short name.

## Block properties and formats

A block property's value is computed by its format. A format is one readable expression in a small format language,
the same language and paths the API, the command line and MCP use to read the project. The format dialog is a visual
editor of that expression, so users who prefer forms never have to type it, and both always show the same thing.

```text
join(" / ", target(2).name, function_text)
if(rated_current > 10 A, "high", "low")
sum(connection_points.target.cross_section)
pad(page.column, 2, "0")
```

Formats can be as small as one line or written out over several, with variables and nested conditions:

```text
let voltage = coalesce(rated_voltage, device.part.rated_voltage)
let kind = match voltage {
  < 50 V  => "SELV",
  < 400 V => "LV",
  _       => "MV",
}
if kind = "SELV" {
  join(" ", name, voltage)
} else {
  join(" ", name, voltage, if(phases = 3, "3~", "1~"), kind)
}
```

The result is one text, or one value with unit.

**Why expressions instead of a list of elements**

- They are readable, can be compared in git and reviewed in pull requests, agents write them through MCP, and the editor checks them while typing. A dialog list and an expression become the same parsed tree, so they are not slower.

**Navigation.** Paths step from the object to related objects. From a function, for example: its main function, its
device and the device's other functions, a superior or subordinate device, its other representations, the target
behind connection point *n*, the connection, the cable, the PLC card, a bus port, the pre-planning segment, the page
and the project.

```text
self.representation(multi_line).connection_point(2).connection.target.name
```

reads as "the name of whatever connection point 2 of my multi-line symbol is wired to". Paths support filters, such
as `connection_points[kind = "PE"]`, and aggregates, such as `sum(device_parts.quantity)` over the part references
of a device.

**The language.**

- **Variables:** `let` names a value once, for use anywhere later in the format.
- **Nesting:** every function and condition can be nested in any other, to any depth.
- **Conditions:** `if … else if … else`, `match` over values and ranges, and conditional expressions inside any
  function call.
- **Sets:** `filter`, `map`, `sort`, `distinct`, `first`, `last` and `nth` over navigated sets, such as all connection
  points of a device. Sets are bounded by the project, so there are no loops that can run away.
- **Separators with more control:** `join` drops separators next to hidden values; `sep(text, before: 2, after: 1)`
  shows a separator only when, for example, one of the two values before it and the value after it are shown.
- **Comments:** `--` to the end of the line.

**Text functions.** These cover everything a format element can do in EPLAN's list-based format ([E-11-041](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/11-properties.md) to [E-11-050](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/11-properties.md)), and more:

| Function | What it does |
| --- | --- |
| `join(separator, …)` | Joins the values that are shown, with the separator only between them; a line break is `"\n"` |
| `lang(value, language)` | One language of a multilingual value; also all displayed languages or language-neutral |
| `pad(value, digits, fill)` | Minimum number of digits with a fill character |
| `round(value, digits)`, `digits(value, n)` | Fixed decimal places, or at most *n* without padding |
| `text(value)` | A number or boolean shown as text |
| `replace(value, table)` | Maps values to other texts, from a global, project or local replacement table (below) |
| `hide_if(value, condition)` | Hides a value when it is empty, equals or differs from a value; `join` then drops its separator too |
| `function_text(page_column)` | The path function text of the page column the object stands in |
| `upper`, `lower`, `title`, `part`, `left`, `right`, `trim`, `pad_left`, `pad_right`, `repeat`, `length` | Case, parts, spacing and length |
| `starts_with`, `ends_with`, `contains`, `index_of`, `split`, `count_of` | Searching in a text |
| `format(value, pattern)` | Numbers, dates and units in a chosen form, such as `0.00` or thousands separators |
| `regex_match`, `regex_find`, `regex_find_all`, `regex_replace`, `regex_split`, `regex_captures` | Regular expressions (below) |

**Replacement tables.** A table maps values to other texts, such as `PE` to `green-yellow`. Tables exist at three
levels: global (a library item shared by every project that uses the library), project and local (written in the
format). The most specific one wins, and a table can fall back to the next level for values it does not list.
A local table is a list of pairs, `replace(core, [["PE", "gn-ye"]], "colours")`; the optional third value names the stored
table the local one falls back to. `replace(core, "colours")` asks the project's table of that name, then the global one
(a project table with `fallback` also asks it for the values it lacks). A value no table lists stays as it is and a blank
stays blank. The global tables are `Library.replacements` and travel with the property library file; the project's are
`Library.project_replacements` and stay out of it. A table that a format names cannot be removed while it is the last of
its name.

**Regular expressions.** Full regular expressions: character classes, Unicode categories, anchors, alternatives,
repetition with limits, groups, named groups, case-insensitive and multi-line flags, and replacements that use the
groups (`regex_replace(name, "^(\D+)(\d+)$", "$1-$2")`). Expressions are compiled once and run in linear time, so
no input can make them slow. Backreferences and look-arounds, which need backtracking, are allowed within the step
budget of the evaluation, never a time limit, so the result is the same on every computer: the backtrack limit of a
pattern is the steps left times 64 (rounded down to a power of two), and a pattern that exceeds it gives the error of a
format over its budget. A pattern written in the format is compiled when the format is parsed, so a bad one is an error of
the format; a text or a pattern that is blank gives a blank.

**Calculations**

| Kind | Operators and functions |
| --- | --- |
| Arithmetic | `+ - * / ^`, `mod`, `rem`, integer division and parentheses |
| Rounding and functions | `round` (half up, half even, to a step such as 0.5), `floor`, `ceil`, `trunc`, `clamp`, `abs`, `sqrt`, `exp`, `ln`, `log`, `min`, `max`, `gcd`, `lcm`, trigonometric functions, `deg`, `rad`; constants `pi`, `e` |
| Comparisons | `= <> < <= > >=`, `between`, equality within a tolerance, wildcard match (`*`, `?`), regular expressions, `in` a list |
| Logic | `and`, `or`, `xor`, `not`, `nand`, `nor`, `xnor`, `implies`; `any`, `all`, `none` over sets |
| Empty values | `is_empty`, `coalesce` (the first value that is set), `default(value, fallback)` |
| Aggregates | `count`, `sum`, `avg`, `min`, `max`, `median`, `mode`, `stddev`, `distinct_count` over indexed values and navigated sets |
| Conditions | `if`, `match`, and `on_error(value, fallback)` when a calculation fails |
| Lookups | `lookup(table, key)` in a table of values, `step(x, limit, value, …)` for the first band `x` falls in, such as a cable size for a current |
| Dates | Differences, adding days, months and years, parts of a date, formatting; from project and revision dates, never from the clock, so results stay cached and the same everywhere |
| Units | Values carry their unit (`10 A`, `2.5 mm²`); `convert(value, unit)`, `unit_of`, `value_of`; values are converted to SI before calculating and the result keeps its unit |
| Plugins | Plugins add functions through the registry, declaring that they are pure and how costly they are |

**Keeping it fast.** More power must not make block properties slow:

- The language has no loops and no access to files, the network or the clock, so every format ends and gives the
  same result on every platform. It is code, but not a general programming language.
- A format is compiled once to compact byte code, with constants folded and variables computed once.
- Every format gets a cost estimate when it is compiled, from its steps and the sizes of the sets it reads; the
  editor shows formats that are expensive, and CI checks the shipped ones.
- Every evaluation has a step budget; a format that exceeds it gives an error value instead of holding up the
  others.
- Only the paths a format really reads are recorded as its dependencies, so a large format does not get
  recomputed for edits it does not depend on.
- Mathematical functions come from one portable library, not from the platform, so `sin`, `exp` and the others give
  the same last digit natively, in the browser and on the server.
- The date of printing is not a block property; it is a placeholder filled when a page is output, so it never makes
  cached results stale.

**Where a format is defined.** In a library, in the project, per function category, on the symbol or on the object
itself; the most specific one wins, at the levels the property's override field allows. Defining a format once and
changing it for one object is therefore a normal edit, not a copy of the property. An object can carry several indexed block properties, each with its own
format.

**Evaluation.**

- A format is parsed once. It is recomputed only when something it read changes, and block properties it reads are
  computed first (section [Evaluating block properties](queries.md#evaluating-block-properties)).
- A cycle between block properties is reported as an error, not looped.
- Block properties are read-only where they are shown, unless the property allows an override at that object.
- Block properties also work on parts and part references, and a result can be multilingual (EPLAN's limits: [E-11-029](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/11-properties.md), [E-11-030](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/11-properties.md)).

The same formats drive symbol labels, report columns, filters, checks, numbering, labels for marking and exports.

## Formula additions

Resolves [AG-14](coverage.md#ag-14-formula-language-additions).

The language above is the one language for properties, reports, numbering and generation; what a generation needs
beyond properties is added as function groups through the registry, with the same rules (pure, costed, no loops).

### Address functions

PLC addresses are text of byte and bit (`2.3`), after the operand the project writes (`I0.6`, `E1.7`, `%IX1.7`,
`Q0.0`: an optional `%` and letters, kept in the result), and the function group `address` works on them. A number
is an address only when it is whole (a byte alone): `1.10` as a number would read as `1.1`. The rows name the
operations needed ([E-28-362](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/28b-engineering-configuration.md)); the group is:

| Function | Result |
| --- | --- |
| `address_byte(a)`, `address_bit(a)` | The byte part and the bit part |
| `address_add(a, bits)` | The address *bits* further on, bit by bit, 8 bits to a byte |
| `address_add(a, bits, startbit, bitsize)` | The same with only the bits `startbit` to `startbit + bitsize - 1` of every byte; without `bitsize` they run to the end of the byte |
| `address_byte_add(a, bytes)`, `address_word_add(a, bits)` | The same counting in bytes, or word by word |
| `address_next_even_byte(a)` | The address at the next even byte |

The rows leave open what happens on an address already at an even byte and how a word boundary is crossed; the
shipped definitions fix both (the next even byte is always a later one, `0.0` gives `2.0`; a word has 16 bits over
two bytes, so the bit runs to 15 and the byte keeps its parity), are written in the module documentation of
`functions/address.rs`, tested in `address/tests.rs` and do not change in a minor version. Addresses are text and
a result is an address again, so a counter of the numbering scheme ([operations.md](operations.md#allocation))
steps them with these functions.

### Errors, fixing a result, helpers

- `error(text)` ends the evaluation of that format with an error value that carries the text (an empty text gets a
  message of its own); the property shows `#ERR` with the text as its tooltip, and `get_properties` gives it as
  `error`. No check reports it. `on_error(value, fallback)` catches it, as for other
  failures ([E-28-366](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/28b-engineering-configuration.md)).
- **Freeze to literal** is the command `freeze_property(object, keys)` (keys separated by commas) and the freeze
  button of the property panel, both on `properties::freeze`: it writes the computed value as the object's own
  value, an override at the most specific level, and leaves the format where it was defined. References are link
  values (IDs), so nothing else is needed to keep them ([E-28-424](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/28b-engineering-configuration.md));
  *reset* removes the override and the format applies again. The value is written as the property stores it (a
  quantity in SI), not read again in the display unit. It is refused where a value of the object or the project
  already wins over the format, and where the definition allows no value at an object. The command is a legacy
  command that writes the project directly; its run is one undo step.
- Text helpers for generation are the text functions above. Picture helpers return a link to a library picture by key
  and hash, never a path.
- **Parameters of configuration objects** as formula inputs depend on
  [AG-06](coverage.md#ag-06-rule-based-configuration-component-classes-instances-generation-adr).

## Validation and protection

Resolves [AG-18](coverage.md#ag-18-property-definitions-validation-bounds-protection).

**Validation.** `validate(definition, value)` is one function: it checks the type, bounds (compared in SI units),
maximum index and pattern, and returns the value in its display form or an error text
([E-11-007](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/11-properties.md)). Tag syntax per component ([E-04-063](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/04-devices.md))
is a pattern per tag component, kept as project settings, and the name properties take theirs from there; the whole
full tag is checked, not only the changed part ([E-04-062](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/04-devices.md)).

- **On input.** The operation applier validates every property it writes. An operation carries a mode, `enforce` or
  `report`. The editor uses `enforce`: an invalid input is rejected and the user told, as for a rejected edit. Imports
  and plugins use `report` by default, so data is not lost: the value is stored and the check
  `property_validation` ([Checks](queries.md#checks)) gives a finding with the same text. Both modes call the same
  function.
- **Cost.** Compiled patterns and bounds are cached per definition; validating is a few comparisons per written
  value and does not enter the dependency graph.

**Protection.** Two kinds, both stored as flags and changed only by an operation.

- **Property protection** is the field in the definition: `ui` stops dialogs, not operations from import, API or
  scripts ([E-11-019](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/11-properties.md)); `locked` stops every operation without the right to
  override.
- **Object protection** is a flag on an object (a page, a function, a segment, a structure identifier):
  a protected object cannot be edited or deleted. **Device protection** is a second flag that stops changes to the
  parts and functions the device predefines and stops those functions from being deleted
  ([E-04-054](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/04-devices.md), [E-04-058](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/04-devices.md),
  [E-18-053](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/18-preplanning.md)). A protection has a source, `manual` or `automatic`, so a
  state change can set and clear its own and never the user's.
- **Checked where operations are applied**, with the other rejections, by an array lookup of the flag on each object
  the operation touches. An operation on a protected object is rejected with the reason and the owner of the flag;
  the operation `set_protection` itself and any operation by a client with the right `override_protection`
  ([collaboration.md](collaboration.md)) pass. Rights are per client, so an agent can be given or denied it.
- A project's pages under a released revision stay under their hard lock; protection is the user-level counterpart.

## Translation

Resolves [AG-17](coverage.md#ag-17-translation-dictionary-language-set-missing-words).

**The language set** is project properties: the source language, the translation languages (the languages stored in
the project), and the ordered display languages, each of which can be a fixed language or a variable one (dialog
language, display language *n*) ([E-22-014](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/22-translation.md)). The languages of
project-independent texts, such as parts, are a user setting. Output languages of PDF and reports are fields of the
export profile and the report definition, chosen from the translation languages
([E-21-050](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/21-import-export.md)).

**The dictionary** (library `dictionaries/`) holds entries, one text per language, with placeholders `%0` to `%99`
and number rules ([E-22-001](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/22-translation.md), [E-22-003](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/22-translation.md),
[E-22-005](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/22-translation.md)), and a do-not-translate list ([E-22-011](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/22-translation.md)).
The matching rules are fields of the item, so a dictionary behaves the same wherever it is used
([E-22-018](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/22-translation.md)): match case, overwrite existing translations, what to do with an
ambiguous term (`first`, `existing`, `ask` in the editor only), end mark removed, numbers as text, and decimal
numbers as one placeholder. Lookup is by the hash of the normalised source text (case, end mark and digits
normalised as the fields say), so a lookup is one hash probe.

**Missing words** are a query: over every value of a property with the *Translate* flag, and the free, path
function and hyperlink texts the project's extent setting includes ([E-22-022](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/22-translation.md)),
in a scope (the project, pages, a selection), for each target language, the segments (a sentence or the whole
entry) that have no entry in that language and no match in the dictionary. The result is the distinct segments with
their occurrences. It is an incremental query: editing one text re-examines that value only, through the reverse index
from value to result.

**Applying a dictionary** is a batch with a dry-run preview: for the scope and languages it writes the matches into
the multilingual values, honouring *overwrite*, as one undo step. **Translate on input** is a project setting the
operation applier reads: a Translate value being set gets the entries the dictionary has for the whole keyword and
stays language-neutral otherwise ([E-22-026](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/22-translation.md)); suggestions while typing are
the editor's, not the engine's. The **missing-word list** is the query's result written by an export profile (tab
separated text or XML; [E-22-030](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/22-translation.md)), and the translated file is imported
as an operation that adds entries to the dictionary ([storage.md](storage.md#interchange)).

## Property arrangements

A property arrangement ([E-04-040](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/04-devices.md)) says which properties a placed object shows and how each one is drawn. Every placed property
text has these settings:

| Group | Settings |
| --- | --- |
| Text | Font, size, width factor, bold, italic, underline, colour, layer, visible or hidden, property name shown or not |
| Format | Alignment in 12 positions (top, middle, baseline, bottom, each left, centre or right); angle; line spacing; spacing between docked texts; languages stacked or side by side, one language, or language-neutral |
| Text box | Size from the project setting or fitted to the text; frame and fill; leader line to the object |
| Alignment box | Fixed width, fixed height, line breaks removed, no hyphenation, text shrunk to fit |
| Value and unit | Displayed unit; decimal places; zero shown as blank; date and time format |
| Position | Docked to another text (above, below, left, right) so that docked texts move together and never overlap; centring of the first one, two or three docked texts; base point (insertion point, connection point and so on); X and Y offset; X or Y taken from the page path (column or row) |

**Width factor.** Every text, in arrangements, on pages, in symbols, forms and plot frames, has a width factor as in
AutoCAD: 1 is normal, 0.8 draws the text narrower, 1.2 wider. It is drawn through the `Draw` trait, so screen, SVG,
PDF (horizontal scaling) and DXF (the text's width factor) all show the same width.

Arrangements themselves:

- An arrangement has a name and belongs to a symbol variant, or to a function definition for 3D placements. One
  arrangement is the default of its variant.
- Each placed object chooses an arrangement or changes it for itself.
- Connection point designations and descriptions and the contact image have arrangement entries of their own.
- Several arrangements with the same settings can be edited together.
- Arrangements are library items: versioned, shared and updated like symbols. Unused ones can be found and removed.

## Property catalog

Every property, built-in and custom, is listed in the registry and published as a reference page with its ID, name,
displayed name, description, object kinds, value type, unit group, index count, category, read-only flag and, for
block properties, its format. The built-in properties are written from the standards and our own model, never
copied from a vendor's property list. A separate table maps them to EPLAN property numbers where import needs it ([property catalog](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/11-properties.md)),
built only from public sources.
