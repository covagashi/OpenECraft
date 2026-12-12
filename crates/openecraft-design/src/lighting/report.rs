//! What a report says of the lighting of the rooms: the table of all rooms ([`table`])
//! and, for the sheet of one room, what was asked ([`inputs`]), what the calculation
//! found ([`results`]), with which luminaires ([`fittings`]) and what is to be said of
//! it ([`notes`]). The emergency lighting has rows of its own ([`emergency_rows`]): the
//! escape routes, the open areas and the high-risk task areas; so has the daylight of
//! the rooms that ask for a daylight factor ([`daylight_rows`]), and a plot that is
//! shown at a moment of its own has a note of it ([`moment_notes`]). The texts are in the
//! language of the moment they are made in.

use super::daylight;
use super::emergency::{self, RouteResult};
use super::glare;
use super::result::TaskResult;
use super::{sky, sun};
use super::{glare_limit, luminaires, target, use_of, Calculation, RoomLighting, Source, Target};
use crate::installation;
use crate::model::lighting::Daylight;
use crate::model::Project;
use crate::panel::{self, Enclosure};
use crate::table::Table;
use openecraft_i18n::{tr, tr_const, tr_fmt};

/// What a result says of what its room asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// No luminaire of the room shines.
    NoLight,
    /// The room has no use and no required illuminance.
    NothingRequired,
    Reached,
    NotReached,
}

impl Verdict {
    pub fn of(l: &RoomLighting, c: &Calculation) -> Verdict {
        match target(l) {
            _ if c.lights == 0 => Verdict::NoLight,
            None => Verdict::NothingRequired,
            Some(t) if c.meets(&t) && c.meets_glare() != Some(false) => Verdict::Reached,
            Some(_) => Verdict::NotReached,
        }
    }

    /// What the result of task area `t` says of what it asks for, in the room of `c`.
    pub fn of_task(c: &Calculation, t: &TaskResult) -> Verdict {
        match t.meets() {
            _ if c.lights == 0 => Verdict::NoLight,
            None => Verdict::NothingRequired,
            Some(true) => Verdict::Reached,
            Some(false) => Verdict::NotReached,
        }
    }

    /// English text, a catalog entry.
    pub fn text(self) -> &'static str {
        match self {
            Verdict::NoLight => tr_const!("No light"),
            Verdict::NothingRequired => tr_const!("Nothing required"),
            Verdict::Reached => tr_const!("Reached"),
            Verdict::NotReached => tr_const!("Not reached"),
        }
    }
}

/// The rooms a report lists: those with luminaires and those that ask for light.
pub fn rooms(prj: &Project) -> Vec<usize> {
    panel::rooms(&prj.layout).into_iter().filter(|&ri| target(&prj.layout.enclosures[ri].lighting).is_some() || !luminaires(prj, ri).is_empty()).collect()
}

/// What a room asks for in words ("500 lx, uniformity 0.6"); empty: nothing.
pub fn required(l: &RoomLighting) -> String {
    asked(target(l))
}

/// A target in words ("500 lx, uniformity 0.6, UGR at most 19"); empty: none.
pub fn asked(target: Option<Target>) -> String {
    match target {
        Some(t) if t.uniformity > 0.0 && t.ugr > 0.0 => tr_fmt!("{} lx, uniformity {}, UGR at most {}", t.lux, t.uniformity, t.ugr),
        Some(t) if t.uniformity > 0.0 => tr_fmt!("{} lx, uniformity {}", t.lux, t.uniformity),
        Some(t) if t.ugr > 0.0 => tr_fmt!("{} lx, UGR at most {}", t.lux, t.ugr),
        Some(t) => tr_fmt!("{} lx", t.lux),
        None => String::new(),
    }
}

/// The glare rating of a result in a word: its number, "Not rated", or nothing without
/// light and while the calculation has not come to it.
pub fn rating(c: &Calculation) -> String {
    match &c.glare {
        Some(g) if g.unrated != Some(glare::Unrated::NoLight) => g.ugr().map_or_else(|| tr("Not rated").to_string(), glare::written),
        _ => String::new(),
    }
}


/// The use of a room by its name; empty: not said.
fn use_name(l: &RoomLighting) -> String {
    use_of(&l.usage).map_or(String::new(), |u| tr(u.name).to_string())
}

/// The rooms of [`rooms`] with what they ask for and what the calculation finds.
pub fn table(prj: &Project) -> Table {
    let mut t = Table::with_widths(&[
        (tr_const!("Room"), 0.9),
        (tr_const!("Use"), 1.4),
        (tr_const!("Required"), 1.5),
        (tr_const!("Average (lx)"), 0.8),
        (tr_const!("Smallest (lx)"), 0.8),
        (tr_const!("Uniformity"), 0.9),
        (tr_const!("UGR"), 0.7),
        (tr_const!("Luminaires"), 0.8),
        (tr_const!("Luminous flux (lm)"), 0.9),
        (tr_const!("Power (W)"), 0.7),
        (tr_const!("Power per area (W/m²)"), 0.9),
        (tr_const!("Result"), 1.0),
    ]);
    for ri in rooms(prj) {
        let e = &prj.layout.enclosures[ri];
        let Some(c) = super::calculate(prj, ri) else { continue };
        t.push(
            vec![
                e.name.clone(),
                use_name(&e.lighting),
                required(&e.lighting),
                format!("{:.0}", c.average),
                format!("{:.0}", c.minimum),
                format!("{:.2}", c.uniformity),
                rating(&c),
                if c.dark > 0 { format!("{} + {}", c.lights, c.dark) } else { c.lights.to_string() },
                format!("{:.0}", c.flux),
                format!("{:.0}", c.power),
                format!("{:.1}", c.power_density()),
                tr(Verdict::of(&e.lighting, &c).text()).to_string(),
            ],
            None,
        );
        // Its task areas below it, each with what it asks for itself.
        for task in &c.tasks {
            let usage = e.task_areas.iter().find(|t| t.id == task.id).and_then(|t| use_of(&t.usage)).map_or(String::new(), |u| tr(u.name).to_string());
            let mut row = vec![tr_fmt!("{}: {}", e.name, task.name), usage, asked(task.target), format!("{:.0}", task.average), format!("{:.0}", task.minimum), format!("{:.2}", task.uniformity)];
            row.extend([String::new(), String::new(), String::new(), String::new(), String::new(), tr(Verdict::of_task(&c, task).text()).to_string()]);
            t.push(row, None);
        }
    }
    // The emergency lighting below the rooms: routes, open areas, high-risk task areas.
    for row in emergency_rows(prj) {
        let mut cells = vec![row.name, row.kind, row.required, row.average, row.smallest, row.evenness];
        cells.extend([String::new(), String::new(), String::new(), String::new(), String::new(), tr(row.verdict.text()).to_string()]);
        t.push(cells, None);
    }
    // The daylight of the rooms that ask for a daylight factor.
    for row in daylight_rows(prj) {
        let mut cells = vec![row.name, row.kind, row.required, tr_fmt!("{} %", row.average), tr_fmt!("{} %", row.smallest), tr_fmt!("Median {} %", row.median)];
        cells.extend([String::new(), String::new(), String::new(), String::new(), String::new(), tr(row.verdict.text()).to_string()]);
        t.push(cells, None);
    }
    t
}

/// What the daylight of a room does against the daylight factor it asks for.
#[derive(Clone, Debug, PartialEq)]
pub struct DaylightRow {
    pub name: String,
    /// What the row is, in the language of the moment.
    pub kind: String,
    /// What is asked for ("2 % on half of the working plane").
    pub required: String,
    /// The daylight factor on average, the one half of the working plane reaches and
    /// the smallest one, percent.
    pub average: String,
    pub median: String,
    pub smallest: String,
    /// The share of the working plane that has what is asked for, percent.
    pub share: String,
    pub verdict: Verdict,
}

/// The row of room `e`, `c` its result by day and `windows` how many of its windows
/// look at the sky; `day` is the daylight of the plot.
pub fn daylight_row(day: &Daylight, e: &Enclosure, c: &Calculation, windows: usize) -> DaylightRow {
    let asked = daylight::target(day, &e.lighting);
    // What the place asks for says what it stands for.
    let required = if e.lighting.daylight <= 0.0 && daylight::of_place(day).is_some() {
        tr_fmt!("{} % on half of the working plane: {} lx at {} lx outside", daylight::written(f64::from(asked)), format!("{:.0}", daylight::LEVEL), format!("{:.0}", day.median))
    } else {
        tr_fmt!("{} % on half of the working plane", daylight::written(f64::from(asked)))
    };
    DaylightRow {
        name: e.name.clone(),
        kind: tr("Daylight factor").to_string(),
        required,
        average: daylight::written(c.average),
        median: daylight::written(c.median),
        smallest: daylight::written(c.minimum),
        share: format!("{:.0}", 100.0 * daylight::share_above(c, f64::from(asked))),
        verdict: verdict(windows > 0, daylight::meets(c, asked)),
    }
}

/// The rows of the rooms a daylight factor is asked of.
pub fn daylight_rows(prj: &Project) -> Vec<DaylightRow> {
    daylight::rooms(prj)
        .into_iter()
        .filter_map(|ri| {
            let windows = daylight::panes(prj, ri).iter().filter(|p| p.open).count();
            daylight::calculate(prj, ri).map(|c| daylight_row(&prj.layout.daylight, &prj.layout.enclosures[ri], &c, windows))
        })
        .collect()
}

/// What the sheet of room `ri` says of its daylight; nothing where no daylight factor
/// is asked for.
pub fn daylight_notes(prj: &Project, ri: usize) -> Vec<String> {
    let Some(e) = prj.layout.enclosures.get(ri).filter(|e| e.is_room() && daylight::target(&prj.layout.daylight, &e.lighting) > 0.0) else { return Vec::new() };
    let windows = daylight::panes(prj, ri).iter().filter(|p| p.open).count();
    let Some(c) = daylight::calculate(prj, ri) else { return Vec::new() };
    let row = daylight_row(&prj.layout.daylight, e, &c, windows);
    if windows == 0 {
        return vec![tr_fmt!("Daylight: the room has no window to the sky, asked for {}", row.required)];
    }
    vec![tr_fmt!("Daylight factor under the overcast sky: {} % on average, {} % on half of the working plane, {} % of it reach what is asked for ({}): {}", row.average, row.median, row.share, row.required, tr(row.verdict.text()))]
}

/// What the sheet of room `ri` says of its daylight at the moment of the plot: nothing
/// while the plot keeps the usual moment or has no place for its sun.
pub fn moment_notes(prj: &Project, ri: usize) -> Vec<String> {
    let m = &prj.layout.daylight.moment;
    if m.is_default() {
        return Vec::new();
    }
    let Some(c) = daylight::calculate_at_moment(prj, ri) else { return Vec::new() };
    let [date, time] = sun::written(m);
    let hours = sun::hours(prj, ri, m.month, m.day).unwrap_or(0.0);
    let mut notes = vec![tr_fmt!(
        "Daylight on {} at {}, {}: {} lx on average and {} lx at the darkest point of the working plane; on that day the sun shines into the room for {} h",
        date,
        time,
        tr(sky::name(m.sky)),
        format!("{:.0}", c.average),
        format!("{:.0}", c.minimum),
        format!("{hours:.1}")
    )];
    if !c.blinds.is_empty() {
        notes.push(tr_fmt!("Blinds are lowered at {} of the {} windows to the sky", c.blinds.len(), daylight::panes(prj, ri).iter().filter(|p| p.open).count()));
    }
    if let Some(seat) = c.window_glare.as_ref().and_then(|g| g.worst()) {
        notes.push(tr_fmt!("The glare from the windows at the seat with the most: DGP {}, {}", format!("{:.2}", seat.dgp), tr(seat.class().name())));
    }
    notes
}

/// A row of the emergency lighting: an escape route, an open area or a high-risk task
/// area with what it asks for and what the calculation finds.
#[derive(Clone, Debug, PartialEq)]
pub struct EmergencyRow {
    pub name: String,
    /// What it is, in the language of the moment.
    pub kind: String,
    pub required: String,
    /// Average illuminance, lx; empty on an escape route, where the darkest point counts.
    pub average: String,
    /// The illuminance at the darkest point, lx.
    pub smallest: String,
    /// The largest over the smallest illuminance ("12 : 1"); the uniformity of a
    /// high-risk task area.
    pub evenness: String,
    pub verdict: Verdict,
}

/// What an escape route or an open area asks for, in words ("1 lx, at most 40 : 1").
fn asked_of(r: &emergency::Requirement) -> String {
    tr_fmt!("{} lx, at most {} : 1", r.lux, r.ratio)
}

/// The largest over the smallest illuminance in words; nothing without light.
fn evenness(minimum: f64, maximum: f64) -> String {
    if maximum > 0.0 { emergency::written_ratio(emergency::ratio(minimum, maximum)) } else { String::new() }
}

fn verdict(lit: bool, reached: bool) -> Verdict {
    match (lit, reached) {
        (false, _) => Verdict::NoLight,
        (true, true) => Verdict::Reached,
        (true, false) => Verdict::NotReached,
    }
}

/// The row of an escape route.
pub fn route_row(r: &RouteResult) -> EmergencyRow {
    EmergencyRow {
        name: r.name.clone(),
        kind: tr(emergency::ROUTE.name).to_string(),
        required: asked_of(&emergency::ROUTE),
        average: String::new(),
        smallest: emergency::written(r.minimum),
        evenness: evenness(r.minimum, r.maximum),
        verdict: verdict(r.maximum > 0.0, r.meets()),
    }
}

/// The row of room `e` as an open area, `c` its result in emergency operation.
pub fn open_row(e: &Enclosure, c: &Calculation) -> EmergencyRow {
    EmergencyRow {
        name: e.name.clone(),
        kind: tr(emergency::OPEN.name).to_string(),
        required: asked_of(&emergency::OPEN),
        average: emergency::written(c.average),
        smallest: emergency::written(c.minimum),
        evenness: evenness(c.minimum, c.maximum),
        verdict: verdict(c.lights > 0, emergency::open_meets(c)),
    }
}

/// The rows of the high-risk task areas of room `e`, `c` its result in emergency operation.
pub fn risk_rows(e: &Enclosure, c: &Calculation) -> Vec<EmergencyRow> {
    c.tasks
        .iter()
        .map(|t| EmergencyRow {
            name: tr_fmt!("{}: {}", e.name, t.name),
            kind: tr(emergency::RISK.name).to_string(),
            required: asked(t.target),
            average: emergency::written(t.average),
            smallest: emergency::written(t.minimum),
            evenness: format!("{:.2}", t.uniformity),
            verdict: verdict(c.lights > 0, t.meets() == Some(true)),
        })
        .collect()
}

/// The rows of room `e` in emergency operation: as an open area, then its high-risk
/// task areas.
pub fn room_rows(e: &Enclosure, c: &Calculation) -> Vec<EmergencyRow> {
    let mut out = Vec::new();
    if e.lighting.open_area {
        out.push(open_row(e, c));
    }
    out.extend(risk_rows(e, c));
    out
}

/// The emergency lighting of the project row by row: the escape routes, then the open
/// areas and the high-risk task areas room by room.
pub fn emergency_rows(prj: &Project) -> Vec<EmergencyRow> {
    let mut out: Vec<EmergencyRow> = emergency::routes(prj).iter().map(route_row).collect();
    for ri in emergency::rooms(prj) {
        if let Some(c) = emergency::calculate(prj, ri) {
            out.extend(room_rows(&prj.layout.enclosures[ri], &c));
        }
    }
    out
}

/// What is to be said of room `ri` in emergency operation on its sheet: nothing unless
/// it is an open area or has a high-risk task area.
pub fn emergency_notes(prj: &Project, ri: usize) -> Vec<String> {
    let Some(e) = prj.layout.enclosures.get(ri).filter(|e| emergency::asked(e)) else { return Vec::new() };
    let Some(c) = emergency::calculate(prj, ri) else { return Vec::new() };
    room_rows(e, &c)
        .into_iter()
        .map(|row| tr_fmt!("Emergency lighting, {} ({}): {} lx at the darkest point, asked for {}: {}", row.kind, row.name, row.smallest, row.required, tr(row.verdict.text())))
        .collect()
}

/// The task areas of a room on its sheet, a row each: name, what it asks for, the
/// illuminance on average and at its darkest point (lx), the uniformity, the average of
/// the band around it (lx) and whether it reaches what it asks for.
pub fn task_rows(c: &Calculation) -> Vec<[String; 7]> {
    c.tasks
        .iter()
        .map(|t| {
            let around = t.around.map_or(String::new(), |a| format!("{:.0}", a[0]));
            [t.name.clone(), asked(t.target), format!("{:.0}", t.average), format!("{:.0}", t.minimum), format!("{:.2}", t.uniformity), around, tr(Verdict::of_task(c, t).text()).to_string()]
        })
        .collect()
}

/// A line of the sheet of a room: what it is and its value.
pub type Line = (String, String);

fn line(name: &'static str, value: String) -> Line {
    (tr(name).to_string(), value)
}

/// What the calculation of a room starts from.
pub fn inputs(e: &Enclosure) -> Vec<Line> {
    let l = &e.lighting;
    let mut out = Vec::new();
    let usage = use_name(l);
    if !usage.is_empty() {
        out.push(line(tr_const!("Use"), usage));
    }
    if let Some(t) = target(l) {
        out.push(line(tr_const!("Required illuminance"), tr_fmt!("{} lx", t.lux)));
        if t.uniformity > 0.0 {
            out.push(line(tr_const!("Required uniformity"), format!("{:.2}", t.uniformity)));
        }
    }
    if glare_limit(l) > 0.0 {
        out.push(line(tr_const!("Limit of the glare rating"), tr_fmt!("UGR {}", glare_limit(l))));
    }
    out.push(line(tr_const!("Height of the room"), format!("{:.0} mm", e.height)));
    out.push(line(tr_const!("Working plane"), tr_fmt!("{} mm above the floor", format!("{:.0}", l.plane))));
    out.push(line(tr_const!("Wall zone"), format!("{:.0} mm", l.wall_zone)));
    out.push(line(tr_const!("Reflectance of the ceiling"), format!("{:.2}", l.ceiling)));
    out.push(line(tr_const!("Reflectance of the walls"), format!("{:.2}", l.walls)));
    out.push(line(tr_const!("Reflectance of the floor"), format!("{:.2}", l.floor)));
    out.push(line(tr_const!("Maintenance factor"), format!("{:.2}", l.maintenance)));
    out
}

/// What the calculation of a room found.
pub fn results(c: &Calculation) -> Vec<Line> {
    let lx = |v: f64| tr_fmt!("{} lx", format!("{v:.0}"));
    let points = c.grid.inside.iter().filter(|i| **i).count();
    let glare = match c.glare.as_ref().map(|g| (g.ugr(), g.assumed)) {
        Some((Some(ugr), true)) => Some(tr_fmt!("UGR {} at assumed seats", glare::written(ugr))),
        Some((Some(ugr), false)) => Some(tr_fmt!("UGR {}", glare::written(ugr))),
        Some((None, _)) => Some(tr("Not rated").to_string()),
        None => None,
    };
    let mut out = vec![
        line(tr_const!("Average illuminance"), lx(c.average)),
        line(tr_const!("Smallest illuminance"), lx(c.minimum)),
        line(tr_const!("Largest illuminance"), lx(c.maximum)),
        line(tr_const!("Uniformity"), format!("{:.2}", c.uniformity)),
    ];
    out.extend(glare.map(|g| line(tr_const!("Glare rating"), g)));
    out.extend([
        line(tr_const!("Reflected light in the average"), lx(c.reflected)),
        line(tr_const!("Illuminance of the walls"), lx(c.surfaces[1])),
        line(tr_const!("Illuminance of the ceiling"), lx(c.surfaces[0])),
        line(tr_const!("Luminous flux"), format!("{:.0} lm", c.flux)),
        line(tr_const!("Power"), format!("{:.0} W, {:.1} W/m²", c.power, c.power_density())),
        line(tr_const!("Floor area"), format!("{:.1} m²", c.area)),
        line(tr_const!("Points of the calculation"), tr_fmt!("{}, {} m apart", points, format!("{:.2}", c.grid.step[0].max(c.grid.step[1])))),
    ]);
    out
}

/// The luminaires of a room that are of one part.
#[derive(Clone, Debug, PartialEq)]
pub struct Fitting {
    /// Part number and description.
    pub part: String,
    pub description: String,
    pub count: usize,
    /// Luminous flux, lm, and power, W, of one.
    pub flux: f32,
    pub power: f32,
    pub source: Source,
}

impl Fitting {
    /// Where its light distribution comes from, in a word.
    pub fn light(&self) -> &'static str {
        match self.source {
            Source::File => tr("File"),
            Source::Flux => tr("Estimated"),
            Source::Unknown => tr("None"),
        }
    }
}

/// The luminaires of room `ri` part by part, in the order they first hang in.
pub fn fittings(prj: &Project, ri: usize) -> Vec<Fitting> {
    let mut out: Vec<Fitting> = Vec::new();
    for l in luminaires(prj, ri) {
        match out.iter_mut().find(|f| f.part == l.part) {
            Some(f) => f.count += 1,
            None => out.push(Fitting {
                description: installation::find_part(prj, &l.part).map_or(String::new(), |p| p.description.clone()),
                part: l.part,
                count: 1,
                flux: l.flux,
                power: l.power,
                source: l.source,
            }),
        }
    }
    out
}

/// What is to be said of the result of a room: whether it reaches what is asked, what
/// was left out or estimated, and that the calculation is a planning aid.
pub fn notes(l: &RoomLighting, c: &Calculation) -> Vec<String> {
    let mut out = Vec::new();
    match Verdict::of(l, c) {
        Verdict::Reached => out.push(tr("The required values are reached").to_string()),
        Verdict::NotReached => out.push(tr("The required values are not reached").to_string()),
        Verdict::NoLight => out.push(tr("No luminaire of the room shines").to_string()),
        Verdict::NothingRequired => {}
    }
    let short: Vec<&str> = c.tasks.iter().filter(|t| Verdict::of_task(c, t) == Verdict::NotReached).map(|t| t.name.as_str()).collect();
    if !short.is_empty() {
        out.push(tr_fmt!("Task areas that do not reach their values: {}", short.join(", ")));
    }
    if let Some(g) = &c.glare {
        if g.meets() == Some(false) {
            out.push(tr_fmt!("The glare rating UGR {} is above its limit of {}", glare::written(g.ugr().unwrap_or(0.0)), g.limit));
        }
        if let Some(why) = g.unrated.filter(|u| *u != glare::Unrated::NoLight) {
            out.push(tr(why.text()).to_string());
        } else if g.assumed && g.ugr().is_some() {
            out.push(tr("The glare is rated at assumed seats: on a grid, seated, looking along both axes of the room").to_string());
        }
    }
    if c.dark > 0 {
        out.push(tr_fmt!("Luminaires without a light distribution and without a luminous flux stay dark: {}", c.dark));
    }
    if c.estimated {
        out.push(tr("A luminaire is calculated from its luminous flux alone: give its part a light distribution").to_string());
    }
    out.push(tr("A planning aid, not a verification according to a standard: the maintained illuminance of the room from the light distributions of its luminaires and the light its surfaces and its furniture reflect, without daylight").to_string());
    out
}

#[cfg(test)]
mod tests;
