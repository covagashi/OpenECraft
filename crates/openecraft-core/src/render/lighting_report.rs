//! The lighting report of a room as a sheet (A4 upright): its floor plan with the map of
//! the illuminance and the legend, what the calculation found and what it started from,
//! its task areas, the luminaires part by part and the notes, the last one saying that it is a planning
//! aid. Drawn through [`Draw`], so an SVG and a PDF show the same sheet.

use super::installation_plan::{fit_scale, room_description, Map};
use super::lighting_plan::{self, RoomMap, Show};
use super::*;
use crate::lighting::report::{self, Line};
use crate::lighting::Calculation;

/// Width and height of a sheet, mm.
pub const SHEET: (f32, f32) = (210.0, 297.0);
const MARGIN: f32 = 15.0;
/// The space of the floor plan on a sheet, mm.
const PLAN: (f32, f32) = (152.0, 104.0);
/// Height of a band of the legend, mm.
const BAND: f32 = 4.0;
const TITLE: f32 = 5.0;
const HEAD: f32 = 3.2;
const TEXT: f32 = 2.6;
/// Distance of the lines of a list, mm.
const ROW: f32 = 4.3;
const THIN: f32 = 0.18;
/// The parts a sheet lists at most.
const PARTS: usize = 8;
/// The task areas a sheet lists at most: the floor plan gives them its space.
const TASKS: usize = 5;

/// The sheet of a room: the room and what its calculation found.
pub struct Sheet {
    pub room: usize,
    pub result: Calculation,
}

/// The sheets of the rooms a lighting report lists ([`report::rooms`]), or that of room
/// `only`.
pub fn sheets(prj: &Project, only: Option<usize>) -> Vec<Sheet> {
    let rooms = only.map_or_else(|| report::rooms(prj), |ri| vec![ri]);
    rooms.into_iter().filter_map(|room| crate::lighting::calculate(prj, room).map(|result| Sheet { room, result })).collect()
}

/// The sheets of the room named `room`, otherwise of all rooms a lighting report lists
/// (none when no room has luminaires or asks for light).
pub fn sheets_of(prj: &Project, room: Option<&str>) -> Result<Vec<Sheet>, String> {
    let Some(name) = room.map(str::trim).filter(|r| !r.is_empty()) else { return Ok(sheets(prj, None)) };
    let ri = panel::rooms(&prj.layout).into_iter().find(|&ri| prj.layout.enclosures[ri].name == name).ok_or_else(|| tr_fmt!("No room named {}", name))?;
    Ok(sheets(prj, Some(ri)))
}

/// The titles of the pages of a report of `sheets`: one per sheet, or the one page that
/// says there is nothing to report.
pub fn page_titles(prj: &Project, sheets: &[Sheet]) -> Vec<String> {
    if sheets.is_empty() {
        return vec![tr("Lighting").to_string()];
    }
    sheets.iter().map(|s| title(prj, s)).collect()
}

/// Draws page `k` of a report of `sheets` with its corner at the origin.
pub fn draw_page(d: &mut dyn Draw, prj: &Project, sheets: &[Sheet], k: usize) {
    draw_page_at(d, prj, sheets, k, p(0.0, 0.0));
}

fn draw_page_at(d: &mut dyn Draw, prj: &Project, sheets: &[Sheet], k: usize, at: P) {
    match sheets.get(k) {
        Some(sheet) => draw(d, prj, sheet, at),
        None if sheets.is_empty() && k == 0 => {
            let (left, top) = (at.x + MARGIN, at.y + MARGIN);
            d.text(p(left, top), tr("Lighting"), TITLE, Anchor::Left, VAnchor::Top, Ink::Text);
            d.text(p(at.x + SHEET.0 - MARGIN, top + TITLE - TEXT), &prj.info.name, TEXT, Anchor::Right, VAnchor::Top, Ink::Text);
            d.line(p(left, top + TITLE * 1.4), p(at.x + SHEET.0 - MARGIN, top + TITLE * 1.4), THIN * 2.0, Ink::Line, false);
            d.text(p(left, top + TITLE * 1.4 + 3.0), tr("No room has luminaires or asks for light"), TEXT, Anchor::Left, VAnchor::Top, Ink::Text);
        }
        None => {}
    }
}

/// The title of a sheet.
pub fn title(prj: &Project, sheet: &Sheet) -> String {
    tr_fmt!("Lighting of {}", prj.layout.enclosures[sheet.room].name)
}

/// The lines of a list from `y` down between `left` and `right`: names left, values
/// right. Returns the y below the last line.
fn list(d: &mut dyn Draw, lines: &[Line], left: f32, right: f32, mut y: f32) -> f32 {
    for (name, value) in lines {
        d.text(p(left, y), name, TEXT, Anchor::Left, VAnchor::Top, Ink::Text);
        d.text(p(right, y), value, TEXT, Anchor::Right, VAnchor::Top, Ink::Text);
        y += ROW;
    }
    y
}

fn heading(d: &mut dyn Draw, text: &str, left: f32, right: f32, y: f32) -> f32 {
    d.text(p(left, y), text, HEAD, Anchor::Left, VAnchor::Top, Ink::Text);
    d.line(p(left, y + HEAD * 1.35), p(right, y + HEAD * 1.35), THIN, Ink::Line, false);
    y + HEAD * 1.35 + 1.4
}

/// The first line of `text` that fits into `width`, with an ellipsis if it was cut: at
/// a space, or within a word that is too long on its own (a part number).
fn fitted(text: &str, width: f32) -> String {
    let lines = crate::text::wrap(text, TEXT, width);
    let Some(first) = lines.first() else { return String::new() };
    if crate::text::est_width(first, TEXT) <= width {
        return if lines.len() > 1 { format!("{} …", first.trim_end()) } else { first.clone() };
    }
    let mut cut = String::new();
    for c in first.chars() {
        if crate::text::est_width(&format!("{cut}{c}…"), TEXT) > width {
            break;
        }
        cut.push(c);
    }
    format!("{cut}…")
}

/// Draws the sheet of a room with its corner (smallest x and y) at `at`.
pub fn draw(d: &mut dyn Draw, prj: &Project, sheet: &Sheet, at: P) {
    let Some(e) = prj.layout.enclosures.get(sheet.room) else { return };
    let c = &sheet.result;
    let (left, right) = (at.x + MARGIN, at.x + SHEET.0 - MARGIN);
    let mut y = at.y + MARGIN;
    d.text(p(left, y), &title(prj, sheet), TITLE, Anchor::Left, VAnchor::Top, Ink::Text);
    d.text(p(right, y + TITLE - TEXT), &prj.info.name, TEXT, Anchor::Right, VAnchor::Top, Ink::Text);
    y += TITLE * 1.4;
    if let Some(description) = room_description(prj, sheet.room).filter(|t| !t.is_empty()) {
        d.text(p(left, y), description, TEXT, Anchor::Left, VAnchor::Top, Ink::Text);
        y += ROW;
    }
    d.line(p(left, y), p(right, y), THIN * 2.0, Ink::Line, false);
    y += 3.0;

    // The floor plan with the map in the middle of its space, the legend beside it; the
    // list of the task areas takes its lines from that space.
    let tasks = report::task_rows(c);
    let listed = tasks.len().min(TASKS) + usize::from(tasks.len() > TASKS);
    let space = if tasks.is_empty() { PLAN } else { (PLAN.0, PLAN.1 - (HEAD * 1.35 + 1.4 + ROW * (listed + 1) as f32 + 3.0)) };
    if let Some((lo, hi)) = lighting_plan::extent(prj, &[sheet.room]) {
        let real = (hi[0] - lo[0], hi[1] - lo[1]);
        let n = fit_scale(real, space);
        let origin = p(left + (space.0 - real.0 / n) / 2.0, y + (space.1 - real.1 / n) / 2.0);
        let map = Map::new(lo, origin, n);
        let maps = [RoomMap { room: sheet.room, result: c, current: true }];
        // On paper the values stand at the points, as many as have room.
        lighting_plan::draw(d, prj, &[sheet.room], &maps, &map, Show { values: true, ..Show::default() }, None);
        d.text(p(left, y + space.1 + 1.0), &format!("1 : {n:.0}"), TEXT, Anchor::Left, VAnchor::Top, Ink::Text);
    }
    lighting_plan::legend(d, p(right - lighting_plan::legend_size(BAND).0, y), BAND, c.kind);
    y += space.1 + 1.0 + ROW + 2.0;

    // What was found on the left, what it started from on the right.
    let middle = (left + right) / 2.0;
    let found = heading(d, tr("Results"), left, middle - 4.0, y);
    let asked = heading(d, tr("Basis of the calculation"), middle + 4.0, right, y);
    y = list(d, &report::results(c), left, middle - 4.0, found).max(list(d, &report::inputs(e), middle + 4.0, right, asked)) + 3.0;

    // The task areas, each with what it asks for and what it gets.
    if !tasks.is_empty() {
        y = heading(d, tr("Task areas"), left, right, y);
        let columns = [(tr("Task area"), 0.0, Anchor::Left), (tr("Required"), 46.0, Anchor::Left), (tr("Average (lx)"), 108.0, Anchor::Right), (tr("Smallest (lx)"), 126.0, Anchor::Right), (tr("Uniformity"), 144.0, Anchor::Right), (tr("Surroundings (lx)"), 164.0, Anchor::Right), (tr("Result"), right - left, Anchor::Right)];
        for (name, x, anchor) in columns {
            d.text(p(left + x, y), name, TEXT, anchor, VAnchor::Top, Ink::Text);
        }
        y += ROW;
        for row in tasks.iter().take(TASKS) {
            for (k, (text, (_, x, anchor))) in row.iter().zip(columns).enumerate() {
                let text = if k < 2 { fitted(text, 44.0) } else { text.clone() };
                d.text(p(left + x, y), &text, TEXT, anchor, VAnchor::Top, Ink::Text);
            }
            y += ROW;
        }
        if tasks.len() > TASKS {
            d.text(p(left, y), &tr_fmt!("and {} more task areas", tasks.len() - TASKS), TEXT, Anchor::Left, VAnchor::Top, Ink::Text);
            y += ROW;
        }
        y += 3.0;
    }

    // The luminaires part by part.
    y = heading(d, tr("Luminaires"), left, right, y);
    let columns = [(tr("Part"), 0.0, Anchor::Left), (tr("Description"), 52.0, Anchor::Left), (tr("Count"), 112.0, Anchor::Right), (tr("Luminous flux"), 136.0, Anchor::Right), (tr("Power"), 152.0, Anchor::Right), (tr("Light distribution"), 180.0, Anchor::Right)];
    for (name, x, anchor) in columns {
        d.text(p(left + x, y), name, TEXT, anchor, VAnchor::Top, Ink::Text);
    }
    y += ROW;
    let parts = report::fittings(prj, sheet.room);
    for f in parts.iter().take(PARTS) {
        let power = if f.power > 0.0 { format!("{:.0} W", f.power) } else { String::new() };
        let cells = [fitted(&f.part, 50.0), fitted(&f.description, 48.0), f.count.to_string(), format!("{:.0} lm", f.flux), power, f.light().to_string()];
        for (text, (_, x, anchor)) in cells.iter().zip(columns) {
            d.text(p(left + x, y), text, TEXT, anchor, VAnchor::Top, Ink::Text);
        }
        y += ROW;
    }
    if parts.len() > PARTS {
        d.text(p(left, y), &tr_fmt!("and {} more parts", parts.len() - PARTS), TEXT, Anchor::Left, VAnchor::Top, Ink::Text);
        y += ROW;
    }
    if parts.is_empty() {
        d.text(p(left, y), tr("No luminaires"), TEXT, Anchor::Left, VAnchor::Top, Ink::Text);
        y += ROW;
    }
    y += 3.0;

    // The notes, each on as many lines as it needs.
    d.line(p(left, y), p(right, y), THIN, Ink::Line, false);
    y += 2.0;
    // What is to be said of the emergency lighting and of the daylight stands before the last note.
    let mut notes = report::notes(&e.lighting, c);
    let last = notes.pop();
    notes.extend(report::emergency_notes(prj, sheet.room));
    notes.extend(report::daylight_notes(prj, sheet.room));
    notes.extend(report::moment_notes(prj, sheet.room));
    notes.extend(last);
    for note in notes {
        for text in crate::text::wrap(&note, TEXT, right - left) {
            d.text(p(left, y), &text, TEXT, Anchor::Left, VAnchor::Top, Ink::Text);
            y += TEXT * 1.4;
        }
        y += 1.0;
    }
}

/// Width and height of the pages of a report of `sheets` below each other as one drawing.
pub fn stacked(sheets: &[Sheet]) -> (f32, f32) {
    (SHEET.0, SHEET.1 * sheets.len().max(1) as f32)
}

/// Draws the pages of a report of `sheets` below each other, a line between two.
pub fn draw_stacked(d: &mut dyn Draw, prj: &Project, sheets: &[Sheet]) {
    for k in 0..sheets.len().max(1) {
        let top = SHEET.1 * k as f32;
        if k > 0 {
            d.line(p(0.0, top), p(SHEET.0, top), THIN, Ink::Line, true);
        }
        draw_page_at(d, prj, sheets, k, p(0.0, top));
    }
}

#[cfg(test)]
mod tests;
