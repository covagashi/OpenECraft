//! Import of EPLAN project exports (`.epj`): the PXF export of a whole project, an XML
//! file whose root `EplanPxfRoot` is of the type `Project` (the window macros `.ema`
//! share the format, `symlib::ema`). Step one reads the pages: every schematic page
//! becomes a page with the drawing and the devices on it, drawn with the symbols the
//! export itself defines (`symlib::ema::definitions`); step two reads the parts the project
//! uses (`O117`) and gives each device the parts its functions name. One way only; the
//! terminals of a terminal strip arrive as the terminals of their strips, ordered by their
//! designation, the cable definition lines become cables of the wires they cross, while
//! potentials and the panel layout come in later steps. Every
//! function placement is a symbol of its own, tagged by its designation (the same tag on two pages
//! of the same page structure is one device; a tag reused under another structure is left
//! untagged, as the export does not name the structure texts); the wires are the automatic
//! connections.
//!
//! Exports are large (hundreds of MB), so there is no DOM of the file: the pages are
//! found as `O4` blocks and only schematic ones are parsed, the symbol definitions
//! are read one `O20` record at a time, and the header (symbol library table, layers)
//! is the text before the first library. Peak memory is the file's text plus the
//! pages and the definitions wanted.
//!
//! What the file's records mean was read from exports made for this purpose:
//!
//! | Record | Attribute | Meaning |
//! | --- | --- | --- |
//! | `O4` | `A47` | page type: 1 schematic (multi-line); 3 overview and 21 cable overview (generated); 8 panel layout and 40 model view (later steps); others left out |
//! | `O4` | `A1101` | page identifier, `<structure>:<number>`; `A1102` the sub-page |
//! | `O4/P11` | `P11011` | page description (language texts) |
//! | `O4/P11` | `P11016` | name of the page's form (plot frame); `P11048` the drawing scale: the sheet is the form's size times the scale |
//! | `O21` | `A902` | form record, named; `P11` `P12033` width, `P12034` height in mm |
//! | `O117/P11` | `P22001`, `P22002`, `P22007` … | part record: the properties of the part by number (`P22001` the part number, `P22002` the type number, `P22007` the manufacturer, …) |
//! | `O117/S99x5` | `A1381`, `A1382`, `A1383`; `P11` `P21000_n`, `P21007_n`, `P20030` | the function templates of the part: the function definition (category, group, id) and its connection point (designations, description, plug), read as the `functiontemplate` elements of the parts XML; one without connection designations is a main function and gives no template |
//! | `O17` | `A1381`, `A1382`, `A1383` | the function definition of the placement: the category (`A1381`) 100 is a terminal, the group and the id name it within its category |
//! | `O17/P11` | `P20030` | the designation a terminal has on its strip: the label of its symbol; the terminals of a strip stay ordered by it |
//! | `O17/P150` | `P20013`, `P20014` | letter code and counter of the designation of the function's device (`P144` likewise) |
//! | `O17` | `A1261`, `A1262` 4; `S31x5` `A531`, `A532` | cable definition line: a SPECIAL/4 function with a line across wires; it becomes a cable definition and the wires it crosses the cores of its cable, which its `P150` names; the cable takes the structure texts of the box its line lies in, as a device does |
//! | `O117/S99x5` | `A1381` 4; `P11` `P21000_1` | a core of a cable part: its number or colour; a cable gets the cores of its part that no wire uses as spare ones |
//! | `O17/P11` | `P20043` | cross-section of the cores of a cable definition line; its first part (`P20100_1`) is the part of the cable |
//! | `O59/P11` | `P31004` | connection definition point where a cable definition line crosses a wire: the number or colour of the core |
//! | `O4`, `O17` | `A1` | the object ID in EPLAN: a page, a placement and a cable definition line keep it as a foreign key of the system `eplan` |
//! | `O17/P11` | `P20100_1`, `P20101_1` … | the parts the function names: the part number and the count of each (`_2`, `_3` … the further ones); a device gets the parts of all its functions |
//! | root | `Name` | project name |

use crate::cabledef;
use crate::frame::{self, Paper, PlotFrame};
use crate::geom::p;
use crate::macros;
use crate::model::Project;
use crate::parts::{self, PartsDb};
use crate::routing;
use crate::symlib::ema::{self, definitions, Source, Which};
use crate::symlib::UserSymbol;
use openecraft_i18n::{tr, tr_fmt};
use openecraft_parts::xml::{self, Element};
use openecraft_parts::{from_project_properties, function_templates_from_export, Part, PartRef};
use std::collections::{BTreeMap, BTreeSet};

/// A project read from an export.
#[derive(Clone, Debug, PartialEq)]
pub struct Import {
    pub project: Project,
    /// What the export holds and the project does not: one sentence each, for the user.
    pub left_out: Vec<String>,
}

/// The sheet of the default frame (A3 landscape): pages whose form is not known start
/// here.
const A3: (f32, f32) = (420.0, 297.0);

/// The system of the foreign keys: the object IDs of EPLAN.
const SYSTEM: &str = "eplan";

/// The pages of the export by what is done with them.
#[derive(Default)]
struct Pages {
    schematic: Vec<Element>,
    left_out: LeftOut,
}

/// The pages of the export that are not read, by the reason.
#[derive(Default)]
struct LeftOut {
    /// Overview and cable overview pages: the export holds only their settings, no drawing.
    generated: usize,
    /// Panel layout and model view pages: a later step.
    layout: usize,
    other: usize,
    /// Schematic page records that could not be read.
    unreadable: usize,
    /// Schematic pages whose records could not be drawn.
    undrawable: usize,
}

/// What [`read`] takes from an export, in the terms of the export: no project yet, so
/// that only [`apply`] depends on how a project stores it.
struct Export {
    name: String,
    /// The parts of the project (`O117` records), one per part number.
    parts: Vec<Part>,
    /// The cores of the cables among the parts, by part number.
    cores: BTreeMap<String, Vec<String>>,
    pages: Vec<ExportPage>,
    left_out: LeftOut,
    /// What could not be read besides pages, for the user.
    notes: Vec<String>,
}

/// A schematic page of the export.
struct ExportPage {
    /// The object ID of the page record.
    object: String,
    /// The page number with its sub-page ([`page_number`]).
    number: String,
    /// The structure of the page ([`structure_key`]).
    structure: String,
    variant: ema::Variant,
    sheet: (f32, f32),
    /// The export names no form with a size for the page.
    guessed: bool,
    /// The page names its form and has a drawing scale.
    scaled: bool,
}

pub fn import(bytes: &[u8]) -> Result<Import, String> {
    Ok(apply(read(bytes)?))
}

/// Reads the records of an export into an [`Export`].
fn read(bytes: &[u8]) -> Result<Export, String> {
    let text = match std::str::from_utf8(bytes) {
        Ok(text) => std::borrow::Cow::Borrowed(text),
        Err(_) => String::from_utf8_lossy(bytes),
    };
    let text = text.trim_start_matches('\u{feff}');
    if !definitions::is_project_export(text) {
        return Err(tr("Not an EPLAN project export (the root of the file is not of the type Project)").into());
    }
    let header = header(text)?;
    let name = root_name(text);
    let Pages { schematic, mut left_out } = pages(text);
    if schematic.is_empty() && left_out.unreadable == 0 {
        return Err(tr("The export holds no schematic pages").into());
    }
    let forms = forms(text);
    let libraries: BTreeMap<&str, &str> = header.all("ESymLib").filter_map(|e| Some((e.attribute("ID")?, e.attribute("Name")?))).collect();
    let layers: BTreeMap<&str, &Element> = header.all("O76").filter_map(|e| Some((e.attribute("A1426")?, e))).collect();
    let decode = |page: &Element, n: usize, height: f32, mappings: &[UserSymbol]| {
        let source = Source { name: &name, identity: "epj", mappings, single_measurement: false, per_function: true, libraries: libraries.clone(), layers: layers.clone() };
        ema::decode_variant(page, &source, Which { function_type: 1, variant_id: n as u32, origin: p(0., height), description: description(page) })
    };
    // The first pass names the symbols the placements need; the definitions are read
    // for those only, then the pages are read again with them. A page that cannot be
    // read is left out, not the whole import.
    let mut decoded: Vec<Option<ExportPage>> = schematic
        .iter()
        .enumerate()
        .map(|(n, page)| {
            let form = sheet(page, &forms);
            let size = form.unwrap_or(A3);
            let variant = decode(page, n, size.1, &[]).ok()?;
            Some(ExportPage {
                object: page.attribute("A1").unwrap_or_default().to_string(),
                number: page_number(page),
                structure: structure_key(page),
                variant,
                sheet: size,
                guessed: form.is_none(),
                // The scale only sizes the sheet of a page that names its form.
                scaled: form.is_some() && scale(page) != 1.0,
            })
        })
        .collect();
    let mut notes = Vec::new();
    let wanted = wanted(decoded.iter().flatten().map(|d| &d.variant));
    let mut found = Vec::new();
    if !wanted.is_empty() && text.contains("<O46") {
        match definitions::read(text, &wanted) {
            Ok((symbols, _)) => found = symbols,
            Err(reason) => notes.push(tr_fmt!("The symbol definitions of the export could not be read, so devices are not drawn: {}", reason)),
        }
    }
    for (n, (page, slot)) in schematic.iter().zip(&mut decoded).enumerate() {
        let Some(d) = slot else { continue };
        let mut size = d.sheet;
        if !found.is_empty() {
            if let Ok(variant) = decode(page, n, size.1, &found) {
                d.variant = variant;
            }
        }
        // No form with a size: the smallest standard sheet that holds the content.
        if d.guessed {
            let bounds = extent(&d.variant);
            if bounds.is_valid() {
                let (right, top) = (bounds.max.x, size.1 - bounds.min.y);
                size = standard_sheets().into_iter().find(|s| right <= s.0 && top <= s.1).unwrap_or_else(|| standard_sheets().pop().unwrap_or(A3));
                if size != d.sheet {
                    if let Ok(variant) = decode(page, n, size.1, &found) {
                        d.variant = variant;
                    }
                    d.sheet = size;
                }
            }
        }
    }
    left_out.undrawable = decoded.iter().filter(|d| d.is_none()).count();
    let pages: Vec<ExportPage> = decoded.into_iter().flatten().collect();
    if pages.is_empty() {
        return Err(tr("None of the schematic pages of the export could be read").into());
    }
    let (parts, cores) = parts(text);
    Ok(Export { name: name.trim().to_string(), parts, cores, pages, left_out, notes })
}

/// Makes a project of an [`Export`].
fn apply(export: Export) -> Import {
    let Export { name, parts, cores: part_cores, pages, left_out: not_read, notes: mut left_out } = export;
    let mut project = Project::default();
    project.pages.clear();
    project.info.name = name;
    project.parts = parts;
    let parts_added = project.parts.len();
    let mut used = BTreeSet::new();
    let (mut renamed, mut scaled, mut guessed, mut structured, mut wires) = (0, 0, 0, 0, 0);
    // The cables of the export by their tags (one cable can be drawn on several pages).
    let mut cables: BTreeSet<String> = BTreeSet::new();
    // The connection definition points that name a core, by page and index.
    let mut naming: BTreeSet<(usize, usize)> = BTreeSet::new();
    let mut unnamed = Vec::new();
    let mut owners: BTreeMap<String, String> = BTreeMap::new();
    let mut clashes: BTreeSet<(String, String)> = BTreeSet::new();
    let mut undrawn = Vec::new();
    let mut warnings = BTreeSet::new();
    let (mut markers, mut placeholders, mut transfers, mut unresolved) = (0, 0, 0, 0);
    for d in &pages {
        let v = &d.variant;
        let key = d.structure.as_str();
        // A break point is used (it stops the wires), so it is no unreadable record.
        warnings.extend(v.warnings.iter().filter(|w| !w.starts_with(ema::BREAK_POINT)).cloned());
        (markers, placeholders, transfers, unresolved) = (markers + v.connection_markers.iter().filter(|m| m.kind != ema::BREAK_POINT).count(), placeholders + v.placeholders.len(), transfers + v.transfers.len(), unresolved + v.unresolved.len());
        scaled += usize::from(d.scaled);
        guessed += usize::from(d.guessed);
        structured += usize::from(!key.is_empty());
        let after = project.pages.len().saturating_sub(1);
        let at = insert_page(&mut project, after, v, key, &mut owners, &mut clashes, &mut undrawn);
        let (page_name, taken) = page_name(&d.number, &mut used);
        renamed += usize::from(taken);
        project.pages[at].name = page_name;
        project.pages[at].frame = frame_of(&mut project, d.sheet);
        let ids: BTreeSet<u64> = crate::ops::all_ids(&project.pages[at]).into_iter().collect();
        let added = connect(&mut project, at, &ids);
        // Autoconnect does not connect across the break points the export places.
        let breaks: Vec<crate::geom::P> = v.connection_markers.iter().filter(|m| m.kind == ema::BREAK_POINT).map(|m| m.position).collect();
        let before = project.pages[at].wires.len();
        project.pages[at].wires.retain(|w| !added.contains(&w.id) || !breaks.iter().any(|q| touches(w.a, w.b, *q)));
        wires += added.len() - (before - project.pages[at].wires.len());
        // A cable definition line becomes a cable: the wires it crosses are its cores.
        for line in v.cable_lines.iter().filter(|l| !l.cable.is_empty()) {
            let used = add_cable_line(&mut project, at, line, key, v, &mut owners, &mut clashes, &mut cables);
            naming.extend(used.into_iter().map(|i| (at, i)));
        }
        unnamed.extend(v.cable_lines.iter().filter(|l| l.cable.is_empty()).map(|l| (at, l, d)));
        let page = project.pages[at].id;
        keep_object_id(&mut project, &d.object, page);
    }
    // A cable the export does not designate gets the next free tag, so it comes after the
    // others: one of them could have that tag on a later page and would be the same cable.
    for (at, line, d) in unnamed {
        let used = add_cable_line(&mut project, at, line, &d.structure, &d.variant, &mut owners, &mut clashes, &mut cables);
        naming.extend(used.into_iter().map(|i| (at, i)));
    }
    // The points that name cores are used, so they are no markers left out.
    markers -= naming.len();
    let cores = project.pages.iter().flat_map(|p| &p.wires).filter(|w| !w.cable.is_empty()).count();
    // A placement the export draws no symbol for still names parts of its device, when the
    // device is in the project through its other placements.
    for (tag, key, parts) in undrawn {
        if owners.get(&tag) == Some(&key) {
            add_parts(&mut project, &tag, &parts);
        }
    }
    add_spare_cores(&mut project, &part_cores);
    one_main_function(&mut project);
    project.sync_device_ids();
    let linked = project.devices.values().filter(|d| !d.parts.is_empty()).count();
    let terminals = project.symbols.iter().filter(|d| d.func == crate::symbols::Func::Terminal).count();
    left_out.extend(summary(&Summary { pages: &not_read, parts: parts_added, linked, terminals, renamed, scaled, guessed, structured, clashes: clashes.len(), wires, warnings: warnings.len(), markers, placeholders, transfers, unresolved }));
    if !cables.is_empty() {
        left_out.push(tr_fmt!("{} cables are defined by the cable definition lines; {} wires are their cores", cables.len(), cores));
    }
    left_out.push(tr("Potentials and the panel layout of the export were not imported yet").into());
    Import { project, left_out }
}

/// Keeps the object ID a record has in EPLAN as the foreign key of what it became.
fn keep_object_id(project: &mut Project, foreign: &str, object: u64) {
    if !foreign.is_empty() {
        project.foreign_keys.put(SYSTEM, foreign, Some(object));
    }
}

/// Draws the automatic connections of a page. EPLAN's run through a box to the connection
/// points on its outline and inside it, so the symbols without connection points are no
/// obstacles here.
fn connect(project: &mut Project, at: usize, ids: &BTreeSet<u64>) -> Vec<u64> {
    let all = std::mem::take(&mut project.pages[at].symbols);
    project.pages[at].symbols = all.iter().filter(|s| project.symbol(&s.sym).is_none_or(|d| !d.pins.is_empty())).cloned().collect();
    let added = routing::apply_autoconnect_to(project, at, ids, Some(ids));
    project.pages[at].symbols = all;
    added
}

/// Draws a cable definition line on page `at`: the wires it crosses become cores of its
/// cable. Returns the connection definition points that name one, by their index.
#[allow(clippy::too_many_arguments)]
fn add_cable_line(project: &mut Project, at: usize, line: &ema::CableLine, key: &str, v: &ema::Variant, owners: &mut BTreeMap<String, String>, clashes: &mut BTreeSet<(String, String)>, cables: &mut BTreeSet<String>) -> Vec<usize> {
    // The cable has the structure texts of the box its line lies in, as a device has; the
    // same designation under another structure is another cable.
    let mid = (line.a + line.b) * 0.5;
    let tag = if line.cable.is_empty() { String::new() } else { crate::structure::complete_at(&project.pages[at], mid, &line.cable) };
    // A cable the export names twice under another structure is a second cable the import
    // cannot tell apart: the first keeps the tag, this line is left out.
    if !tag.is_empty() && *owners.entry(tag.clone()).or_insert_with(|| key.to_string()) != key {
        clashes.insert((key.to_string(), tag));
        return Vec::new();
    }
    // A cable drawn on a further page is the cable of the first one, whose cores are
    // already numbered: the line gets as many cores as it has wires left. Where another
    // cable has one of its wires it gets none of them, so no core is added either.
    if !tag.is_empty() && project.cable(&tag).is_some() {
        let plan = cabledef::plan(project, at, line.a, line.b, &tag);
        if plan.conflicts.is_empty() {
            add_cores(project, &tag, plan.missing.len());
        }
    }
    let known = project.cables.len();
    let id = cabledef::add(project, at, line.a, line.b, &tag);
    // The crossed wires already belong to another cable, so no cable is created for the
    // line: no definition stays behind.
    let named = project.pages[at].cable_defs.iter().find(|d| d.id == id).filter(|d| project.cable(&d.cable).is_some()).map(|d| d.cable.clone());
    let Some(cable) = named else {
        project.pages[at].cable_defs.retain(|d| d.id != id);
        return Vec::new();
    };
    let used = name_cores(project, at, line, &cable, &v.connection_markers);
    let new = project.cables.len() > known;
    take_cable_data(project, &cable, line, new);
    cables.insert(cable);
    keep_object_id(project, &line.object, id);
    used
}

/// Adds the cores of its part that no wire uses to a cable, after the ones in use; only
/// where the part knows every core in use, as a number would stand for one of them.
fn add_spare_cores(project: &mut Project, part_cores: &BTreeMap<String, Vec<String>>) {
    for cable in &mut project.cables {
        let Some(names) = part_cores.get(&cable.part) else { continue };
        let mut list = cable.core_list();
        if list.iter().all(|c| names.contains(c)) {
            for name in names {
                if !list.contains(name) {
                    list.push(name.clone());
                }
            }
            cable.cores = list.join(" ");
        }
    }
}

/// Takes the part and the cross-section the export gives a cable, the part as the command
/// `apply_cable_part` does it. A cable made for the line (`new`) gets no cross-section when
/// the export names none.
fn take_cable_data(project: &mut Project, tag: &str, line: &ema::CableLine, new: bool) {
    let Some(index) = project.cables.iter().position(|c| c.tag == tag) else { return };
    if new {
        project.cables[index].cross_section.clear();
    }
    if let Some(named) = line.parts.first().filter(|_| project.cables[index].part.is_empty()) {
        let known = project.parts.iter().find(|p| p.number == named.number).cloned();
        match known {
            Some(part) => {
                crate::ops::apply_project_cable_part(project, index, &part);
            }
            None => project.cables[index].part = named.number.clone(),
        }
    }
    let cable = &mut project.cables[index];
    if cable.cross_section.is_empty() && !line.cross_section.is_empty() {
        let number = line.cross_section.replace(',', ".").parse::<f32>().is_ok();
        cable.cross_section = if number { format!("{} mm²", line.cross_section) } else { line.cross_section.clone() };
    }
}

/// A wire a cable definition line crosses, with the core it has and the point that names
/// it (its index and the name).
struct Crossed {
    wire: u64,
    core: String,
    named: Option<(usize, String)>,
}

/// Gives the cores of a cable definition line the names the export has for them: a
/// connection definition point where the line crosses a wire names its core by a number
/// or a colour. A core without one, or with a name the cable has already, keeps a number.
/// Returns the points that named one, by their index.
fn name_cores(project: &mut Project, at: usize, line: &ema::CableLine, tag: &str, points: &[ema::ConnectionMarker]) -> Vec<usize> {
    const NEAR: f32 = 0.5;
    let name_at = |q: crate::geom::P| {
        points.iter().enumerate().filter(|(_, m)| m.kind != ema::BREAK_POINT && m.position.dist(q) <= NEAR).find_map(|(i, m)| {
            // Blanks separate the cores of a cable, so a name has none.
            let name: String = m.properties.get("P31004")?.split_whitespace().collect();
            (!name.is_empty()).then_some((i, name))
        })
    };
    let page = &project.pages[at];
    let crossed: Vec<Crossed> = cabledef::crossed_wires(page, line.a, line.b)
        .into_iter()
        .filter_map(|id| page.wires.iter().find(|w| w.id == id && w.cable == tag))
        .map(|w| Crossed { wire: w.id, core: w.core.clone(), named: cabledef::wire_crossing(w, line.a, line.b).and_then(|(t, _)| name_at(line.a + (line.b - line.a) * t)) })
        .collect();
    if crossed.iter().all(|c| c.named.is_none()) {
        return Vec::new();
    }
    let Some(cable) = project.cables.iter_mut().find(|c| c.tag == tag) else { return Vec::new() };
    let mut list: Vec<String> = cable.core_list().into_iter().filter(|c| !crossed.iter().any(|x| x.core == *c)).collect();
    let mut given: BTreeMap<u64, String> = BTreeMap::new();
    let mut used = Vec::new();
    for c in &crossed {
        if let Some((point, name)) = c.named.as_ref().filter(|(_, n)| !list.contains(n) && !given.values().any(|g| g == n)) {
            given.insert(c.wire, name.clone());
            used.push(*point);
        }
    }
    for Crossed { wire, core, .. } in &crossed {
        if !given.contains_key(wire) {
            let free = |c: &String| !list.contains(c) && !given.values().any(|g| g == c);
            let number = std::iter::once(core.clone()).chain((1..).map(|n: usize| n.to_string())).find(|c| free(c)).unwrap_or_default();
            given.insert(*wire, number);
        }
    }
    list.extend(crossed.iter().map(|c| given[&c.wire].clone()));
    cable.cores = list.join(" ");
    for w in &mut project.pages[at].wires {
        if let Some(core) = given.remove(&w.id) {
            w.core = core;
        }
    }
    used
}

/// Inserts the drawing of a page after page `after`. Devices keep their tags on every
/// page: the same tag on two pages is one device (a paste would number the second
/// one anew), so the tags are set once the items are on the page. The parts named by the
/// placements nothing is drawn for go to `undrawn`, with the tag and the structure key.
fn insert_page(project: &mut Project, after: usize, variant: &ema::Variant, key: &str, owners: &mut BTreeMap<String, String>, clashes: &mut BTreeSet<(String, String)>, undrawn: &mut Vec<(String, String, Vec<PartRef>)>) -> usize {
    let mut page = macros::eplan_page(variant);
    let devices: BTreeMap<&str, &ema::Device> = variant.devices.iter().map(|d| (d.symbol.key.as_str(), d)).collect();
    let mut placed = Vec::new();
    let mut objects = Vec::new();
    for symbol in &mut page.clip.symbols {
        let device = devices.get(symbol.sym.as_str());
        // A terminal keeps the designation it has on its strip as its label.
        let label = device.filter(|d| d.symbol.func == crate::symbols::Func::Terminal).map_or("", |d| d.symbol.default_label.as_str()).to_string();
        placed.push((symbol.tag.clone(), label, device.map(|d| d.parts.clone()).unwrap_or_default()));
        objects.push(device.map_or("", |d| d.object.as_str()));
        symbol.set_tag("");
    }
    let at = macros::insert_page(project, after, &page, &BTreeMap::new());
    // The tag of a function has the structure texts of the box its place lies in (the
    // page itself names none), then its designation.
    let page = &mut project.pages[at];
    let first = page.symbols.len().saturating_sub(placed.len());
    let objects: Vec<(&str, u64)> = objects.into_iter().zip(page.symbols[first..].iter().map(|s| s.id)).collect();
    let full: Vec<(usize, String, String, Vec<PartRef>)> = placed
        .into_iter()
        .enumerate()
        .filter(|(_, (tag, _, _))| !tag.is_empty())
        .map(|(i, (tag, label, parts))| (first + i, crate::structure::complete_at(page, page.symbols[first + i].pos, &tag), label, parts))
        .collect();
    let mut linked = Vec::new();
    for (i, tag, label, parts) in full {
        // The same tag under another structure key is another device the import cannot
        // tell apart: the first keeps the tag, the later ones are left without.
        if owners.entry(tag.clone()).or_insert_with(|| key.to_string()) == key {
            page.symbols[i].set_tag(tag.clone());
            if !label.is_empty() {
                page.symbols[i].label = label;
            }
            if !parts.is_empty() {
                linked.push((tag, parts));
            }
        } else {
            clashes.insert((key.to_string(), tag));
        }
    }
    for d in variant.devices.iter().filter(|d| !d.tag.is_empty() && !d.parts.is_empty() && d.symbol.prims.is_empty() && d.symbol.pins.is_empty()) {
        undrawn.push((crate::structure::complete_at(page, d.position, &d.tag), key.to_string(), d.parts.clone()));
    }
    for (tag, parts) in linked {
        add_parts(project, &tag, &parts);
    }
    for (foreign, symbol) in objects {
        keep_object_id(project, foreign, symbol);
    }
    at
}

/// Numbers as many further cores of a cable as `n` wires still need: a cable drawn on a
/// further page keeps the cores its wires already have, so the new ones follow them.
fn add_cores(project: &mut Project, tag: &str, n: usize) {
    let Some(cable) = project.cables.iter_mut().find(|c| c.tag == tag) else { return };
    let mut cores = cable.core_list();
    let want = cores.len() + n;
    let mut i = 1;
    while cores.len() < want {
        let name = i.to_string();
        i += 1;
        if !cores.contains(&name) {
            cores.push(name);
        }
    }
    cable.cores = cores.join(" ");
}

/// The parts of a device's functions are the parts of the device, each part once. They are
/// assigned as the command `assign_part` does it; a part the export names without a record
/// comes from the built-in catalog, if it has it.
fn add_parts(project: &mut Project, tag: &str, named: &[PartRef]) {
    // Empty: `add_to_device` falls back to the built-in catalog by itself.
    let db = PartsDb { parts: Vec::new() };
    for part in named {
        if !project.devices.get(tag).is_some_and(|d| d.parts.iter().any(|p| p.number == part.number)) {
            parts::add_to_device(project, &db, tag, &part.number, part.count);
        }
    }
}

/// The first function placement of a device, in page order, is its main function; its
/// further ones are auxiliary functions (a coil and its contacts). Every function has a
/// definition of its own, so turning one into an auxiliary function changes no other.
fn one_main_function(project: &mut Project) {
    let mut seen = BTreeSet::new();
    let mut auxiliary = BTreeSet::new();
    for s in project.pages.iter().flat_map(|p| &p.symbols) {
        let key = crate::symlib::scale_of(&s.sym).0;
        if !s.tag.is_empty() && key.contains(":device:") && !seen.insert(s.tag.clone()) {
            auxiliary.insert(key.to_string());
        }
    }
    for definition in project.symbols.iter_mut().filter(|d| auxiliary.contains(&d.key)) {
        if matches!(definition.func, crate::symbols::Func::Main { .. }) {
            definition.func = crate::symbols::Func::Auxiliary;
            ema::restamp(definition);
        }
    }
}

/// Whether the segment `a` – `b` passes through `q` between its ends: a break point at
/// a connection point stops no wire that ends there, only the wires that cross it.
fn touches(a: crate::geom::P, b: crate::geom::P, q: crate::geom::P) -> bool {
    const NEAR: f32 = 0.5;
    crate::geom::dist_to_segment(q, a, b) <= NEAR && q.dist(a) > NEAR && q.dist(b) > NEAR
}

/// The structure of a page as an opaque key: the numbers in front of the page number of
/// its identifier (`<first> <second>:<number>`). The export does not link them to the
/// structure texts, so they only tell whether two pages are in the same structure.
fn structure_key(page: &Element) -> String {
    let id = page.attribute("A1101").unwrap_or_default();
    id.rsplit_once(':').map_or("", |(structure, _)| structure).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The frame of a sheet: the built-in one of that size, else one of its own.
fn frame_of(project: &mut Project, (w, h): (f32, f32)) -> String {
    let same = |f: &PlotFrame| (f.width() - w).abs() < 0.5 && (f.height() - h).abs() < 0.5;
    if let Some(f) = frame::builtin().into_iter().find(same) {
        return f.name;
    }
    let name = format!("{} x {} mm", w, h);
    // A project being read has no standards: nothing shadows the frame.
    let _ = frame::set(project, PlotFrame { name: name.clone(), paper: Paper::Custom, landscape: true, custom: [w, h], ..Default::default() });
    name
}

/// The built-in landscape sheets from A3 up, smallest first.
fn standard_sheets() -> Vec<(f32, f32)> {
    let mut sheets: Vec<(f32, f32)> = frame::builtin().into_iter().filter(|f| f.landscape && f.name.starts_with('A')).map(|f| f.size()).filter(|s| s.0 >= A3.0).collect();
    sheets.sort_by(|a, b| (a.0 * a.1).total_cmp(&(b.0 * b.1)));
    sheets
}

/// The extent of everything a page draws: the graphics and connection points of the
/// page and of every function, not only where they are inserted.
fn extent(v: &ema::Variant) -> crate::geom::R {
    let mut all = crate::geom::R::nothing();
    let mut add = |symbol: &UserSymbol, at: crate::geom::P| {
        let r = crate::symbols::bounds_of(&symbol.prims, symbol.pins.iter().map(|pin| pin.pos));
        if symbol.prims.iter().any(|p| !matches!(p, crate::symbols::Prim::Text { .. } | crate::symbols::Prim::Field { .. } | crate::symbols::Prim::PropertyBlock(_))) || !symbol.pins.is_empty() {
            all.extend(r.min + at);
            all.extend(r.max + at);
        }
        for prim in &symbol.prims {
            if let crate::symbols::Prim::Text { pos, .. } = prim {
                all.extend(*pos + at);
            }
        }
    };
    add(&v.symbol, crate::geom::P::default());
    for d in &v.devices {
        add(&d.symbol, d.position);
    }
    for q in v.connections.junctions.iter().map(|j| j.pos).chain(v.connections.conn_defs.iter().map(|c| c.pos)) {
        all.extend(q);
    }
    all
}

/// The sheet of a page: the size of its form times the page's drawing scale.
fn sheet(page: &Element, forms: &BTreeMap<String, (f32, f32)>) -> Option<(f32, f32)> {
    let form = page.child("P11")?.attribute("P11016")?;
    let (w, h) = *forms.get(form)?;
    let scale = scale(page);
    let round = |x: f32| (x * scale * 10.0).round() / 10.0;
    Some((round(w), round(h)))
}

fn scale(page: &Element) -> f32 {
    page.child("P11").and_then(|p| p.attribute("P11048")).and_then(|s| s.trim().parse::<f32>().ok()).filter(|s| s.is_finite() && *s > 0.0 && *s <= 20.0).unwrap_or(1.0)
}

/// The sizes in mm of the forms (`O21` records) by their name: width `P12033`, height
/// `P12034`.
fn forms(text: &str) -> BTreeMap<String, (f32, f32)> {
    let number = |segment: &str, name: &str| -> Option<f32> {
        let key = format!("{name}=\"");
        let at = segment.find(&key)? + key.len();
        segment[at..].split('"').next()?.trim().parse().ok().filter(|n: &f32| n.is_finite() && *n >= 10.0 && *n <= 20_000.0)
    };
    let mut out = BTreeMap::new();
    let mut at = 0;
    while let Some(start) = text[at..].find("<O21 ").map(|i| at + i) {
        let Some(head) = text[start..].find('>').map(|i| start + i) else { break };
        at = head + 1;
        if text[..head].ends_with('/') {
            continue;
        }
        let end = text[at..].find("</O21>").map_or(text.len(), |i| at + i);
        let Ok(tag) = xml::parse(&format!("{}/>", text[start..head].trim_end_matches('/'))) else { continue };
        if let (Some(name), Some(w), Some(h)) = (tag.attribute("A902"), number(&text[at..end], "P12033"), number(&text[at..end], "P12034")) {
            out.entry(name.to_string()).or_insert((w, h));
        }
        at = end;
    }
    out
}

/// The parts the project uses (`O117` records): the attributes of each record's first
/// `P11` child by number and its `S99x5` function templates, read into a part. Two
/// records of the same part number give one part. Also the cores of the cables among them
/// ([`cores_of`]) by part number.
fn parts(text: &str) -> (Vec<Part>, BTreeMap<String, Vec<String>>) {
    let mut out: Vec<Part> = Vec::new();
    let mut cores = BTreeMap::new();
    let mut numbers = BTreeSet::new();
    let mut at = 0;
    while let Some(start) = text[at..].find("<O117 ").map(|i| at + i) {
        let Some(head) = text[start..].find('>').map(|i| start + i) else { break };
        at = head + 1;
        if text[..head].ends_with('/') {
            continue;
        }
        let end = text[at..].find("</O117>").map_or(text.len(), |i| at + i);
        if let Ok(el) = xml::parse(&format!("<O117>{}</O117>", &text[at..end])) {
            if let Some(p11) = el.child("P11") {
                let props: BTreeMap<String, String> = p11.attributes.iter().cloned().collect();
                let templates = function_templates_from_export(&el);
                if let Some(part) = from_project_properties(&props, &templates) {
                    if numbers.insert(part.number.clone()) {
                        let names = cores_of(&el);
                        if !names.is_empty() {
                            cores.insert(part.number.clone(), names);
                        }
                        out.push(part);
                    }
                }
            }
        }
        at = end;
    }
    (out, cores)
}

/// The cores of a cable part: the numbers or colours of its function templates of the
/// connection category (`A1381` 4), without blanks, as a core has none.
fn cores_of(part: &Element) -> Vec<String> {
    part.all("S99x5")
        .filter(|t| t.attribute("A1381").is_some_and(|c| c.trim() == "4"))
        .filter_map(|t| t.child("P11")?.attribute("P21000_1"))
        .map(|name| name.split_whitespace().collect::<String>())
        .filter(|name| !name.is_empty())
        .collect()
}

/// The text between the root tag and the first record that is not a table of the
/// header, as one element: the symbol library table `ESymLib` and the layers `O76`.
fn header(text: &str) -> Result<Element, String> {
    let root = text.find("<EplanPxfRoot").ok_or_else(|| tr("Not an EPLAN project export (the root of the file is not of the type Project)"))?;
    let start = root + text[root..].find('>').ok_or_else(|| tr("Not an EPLAN project export (the root of the file is not of the type Project)"))? + 1;
    let mut end = text.len();
    for stop in ["<O14", "<O46", "<O4"] {
        let mut from = start;
        while let Some(i) = text[from..end].find(stop).map(|i| from + i) {
            // `<O4` is also the start of `<O46`, `<O45` ...: the name must end here.
            if text[i + stop.len()..].starts_with([' ', '>', '/', '\n', '\r', '\t']) {
                end = i;
                break;
            }
            from = i + stop.len();
        }
    }
    xml::parse(&format!("<Header>{}</Header>", &text[start..end]))
}

fn root_name(text: &str) -> String {
    let tag = text.find("<EplanPxfRoot").and_then(|at| text[at..].split('>').next()).unwrap_or_default();
    xml::parse(&format!("{}/>", tag.trim_end_matches('/'))).ok().and_then(|e| e.attribute("Name").map(str::to_string)).unwrap_or_default()
}

/// The `O4` page records: schematic pages parsed, the others only counted by type.
/// A schematic page record that cannot be parsed is counted and skipped.
fn pages(text: &str) -> Pages {
    let mut out = Pages::default();
    let mut at = 0;
    while let Some(start) = text[at..].find("<O4 ").map(|i| at + i) {
        let Some(head) = text[start..].find('>').map(|i| start + i) else {
            out.left_out.unreadable += 1;
            break;
        };
        at = head + 1;
        let empty = text[..head].ends_with('/');
        let Ok(tag) = xml::parse(&format!("{}/>", text[start..head].trim_end_matches('/'))) else {
            out.left_out.unreadable += 1;
            continue;
        };
        match tag.attribute("A47") {
            Some("1") => {
                let end = if empty { Some(at) } else { text[at..].find("</O4>").map(|i| at + i + "</O4>".len()) };
                let Some(end) = end else {
                    out.left_out.unreadable += 1;
                    break;
                };
                match xml::parse(&text[start..end]) {
                    Ok(page) => out.schematic.push(page),
                    Err(_) => out.left_out.unreadable += 1,
                }
                at = end;
            }
            Some("3" | "21") => out.left_out.generated += 1,
            Some("8" | "40") => out.left_out.layout += 1,
            _ => out.left_out.other += 1,
        }
    }
    out
}

/// The symbols the placements of the pages could not map: `library/number/variant`.
fn wanted<'a>(variants: impl Iterator<Item = &'a ema::Variant>) -> Vec<definitions::Wanted> {
    let all: BTreeSet<definitions::Wanted> = variants
        .flat_map(|v| &v.unresolved)
        .filter_map(|u| {
            let mut master = u.master.rsplitn(3, '/');
            let (variant, number, library) = (master.next()?.parse().ok()?, master.next()?, master.next()?);
            (!library.is_empty() && !number.is_empty()).then(|| (library.to_string(), number.to_string(), Some(variant)))
        })
        .collect();
    all.into_iter().collect()
}

/// The page description: the language texts of `P11011`.
fn description(page: &Element) -> String {
    openecraft_parts::language_text(page.child("P11").and_then(|p| p.attribute("P11011")).unwrap_or_default())
}

/// The page number with its sub-page (`3`, `3.a`).
fn page_number(page: &Element) -> String {
    let id = page.attribute("A1101").unwrap_or_default();
    let number = id.rsplit_once(':').map_or(id, |(_, n)| n).trim();
    let sub = page.attribute("A1102").unwrap_or_default().trim();
    match (number, sub) {
        ("", _) => "1".to_string(),
        (n, "") => n.to_string(),
        (n, s) => format!("{n}.{s}"),
    }
}

/// The name of the page with the number `base`: one that is taken already in the project
/// gets `_2`, `_3` ... Also whether it was taken.
fn page_name(base: &str, used: &mut BTreeSet<String>) -> (String, bool) {
    let mut name = base.to_string();
    let mut n = 2;
    while !used.insert(name.clone()) {
        name = format!("{base}_{n}");
        n += 1;
    }
    let taken = name != base;
    (name, taken)
}

struct Summary<'a> {
    pages: &'a LeftOut,
    parts: usize,
    linked: usize,
    terminals: usize,
    renamed: usize,
    scaled: usize,
    guessed: usize,
    structured: usize,
    clashes: usize,
    wires: usize,
    warnings: usize,
    markers: usize,
    placeholders: usize,
    transfers: usize,
    unresolved: usize,
}

/// What the project lacks of the export, in sentences.
fn summary(s: &Summary) -> Vec<String> {
    let pages = s.pages;
    let mut out = Vec::new();
    if pages.unreadable > 0 {
        out.push(tr_fmt!("{} schematic pages could not be read and were left out", pages.unreadable));
    }
    if pages.undrawable > 0 {
        out.push(tr_fmt!("{} schematic pages could not be drawn and were left out", pages.undrawable));
    }
    if pages.generated > 0 {
        out.push(tr_fmt!("{} overview pages were left out; the export holds no drawing for them, they are generated from the project", pages.generated));
    }
    if pages.layout > 0 {
        out.push(tr_fmt!("{} panel layout and model view pages were left out; the panel layout is not imported yet", pages.layout));
    }
    if pages.other > 0 {
        out.push(tr_fmt!("{} pages of other types were left out", pages.other));
    }
    if s.scaled > 0 {
        out.push(tr_fmt!("{} pages have a drawing scale: their sheet is the size of the form times the scale", s.scaled));
    }
    if s.guessed > 0 {
        out.push(tr_fmt!("{} pages name no form with a size: they got the smallest standard sheet from A3 up that holds their content", s.guessed));
    }
    if s.renamed > 0 {
        out.push(tr_fmt!("{} pages have the number of another page and got a number added", s.renamed));
    }
    if s.structured > 0 {
        out.push(tr_fmt!("{} pages have structure numbers in their identifier; the export does not link them to the structure texts, so only structure boxes give tags their = and + texts", s.structured));
    }
    if s.clashes > 0 {
        out.push(tr_fmt!("{} devices or cables have the tag of a device or cable in another structure and were left without a tag", s.clashes));
    }
    if s.unresolved > 0 {
        out.push(tr_fmt!("{} placements on the schematic pages were left out: the export holds no symbol definition OpenECraft can draw for them", s.unresolved));
    }
    if s.markers + s.placeholders + s.transfers > 0 {
        out.push(tr_fmt!("{} connection markers, {} placeholders and {} transfers on the schematic pages were left out", s.markers, s.placeholders, s.transfers));
    }
    if s.warnings > 0 {
        out.push(tr_fmt!("{} kinds of records or drawings on the schematic pages could not be read (missing drawings, unknown records)", s.warnings));
    }
    out.push(tr_fmt!("{} wires were drawn between the connection points that meet; the wires and wire numbers of the export were not read", s.wires));
    if s.parts > 0 {
        out.push(tr_fmt!("{} parts of the project were imported with their function templates", s.parts));
    }
    if s.linked > 0 {
        out.push(tr_fmt!("{} devices were linked to their parts", s.linked));
    }
    if s.terminals > 0 {
        out.push(tr_fmt!("{} terminals were imported; their order on the strip comes from their designations, as the strip data of the export was not read", s.terminals));
    }
    out
}

#[cfg(test)]
mod tests;
