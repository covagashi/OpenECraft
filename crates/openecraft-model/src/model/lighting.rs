//! Data of `crate::lighting` that the project file holds (see `docs/architecture.md`).

use serde::{Deserialize, Serialize};

/// What the lighting calculation knows of a room beside its shape and its luminaires.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RoomLighting {
    /// What the room is used for: the key of a row of the requirements
    /// (`crate::lighting::USES`); empty: not said.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub usage: String,
    /// Required maintained illuminance, lx; 0: that of the use.
    #[serde(skip_serializing_if = "is_zero")]
    pub required: f32,
    /// Required uniformity (smallest over average illuminance); 0: that of the use.
    #[serde(skip_serializing_if = "is_zero")]
    pub uniformity: f32,
    /// Largest glare rating (UGR) allowed; 0: that of the use.
    #[serde(skip_serializing_if = "is_zero")]
    pub glare: f32,
    /// Height of the working plane above the floor, mm.
    pub plane: f32,
    /// Strip along the walls that is no part of the working plane, mm.
    pub wall_zone: f32,
    /// Reflectances of the ceiling, the walls and the floor, 0 to 1.
    pub ceiling: f32,
    pub walls: f32,
    pub floor: f32,
    /// Maintenance factor: the share of the light of the new installation that is left
    /// when lamps have aged and surfaces are dirty, 0 to 1.
    pub maintenance: f32,
    /// Distance of the points of the calculation, mm; 0: by the size of the room.
    #[serde(skip_serializing_if = "is_zero")]
    pub grid: f32,
    /// People cross the room without a marked route (an open area of the emergency
    /// lighting): its floor has to be lit in emergency operation.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub open_area: bool,
    /// Required daylight factor on half of the working plane, percent; 0: that of the use.
    #[serde(skip_serializing_if = "is_zero")]
    pub daylight: f32,
    /// What dirt on the glass of its windows leaves of the daylight, above 0 to 1.
    pub glass_dirt: f32,
    /// How thick its outer walls are, mm: the openings of its windows are as deep.
    pub reveal: f32,
    /// Over a year its blinds stay as they are set; otherwise they are lowered so in
    /// the hours in which the sun shines on its working plane, and raised in the others.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub blinds_fixed: bool,
}

fn is_zero(v: &f32) -> bool {
    *v == 0.0
}

impl Default for RoomLighting {
    fn default() -> Self {
        RoomLighting { usage: String::new(), required: 0.0, uniformity: 0.0, glare: 0.0, plane: 750.0, wall_zone: 500.0, ceiling: 0.7, walls: 0.5, floor: 0.2, maintenance: 0.8, grid: 0.0, open_area: false, daylight: 0.0, glass_dirt: 0.9, reveal: 300.0, blinds_fixed: false }
    }
}

impl RoomLighting {
    pub fn is_default(&self) -> bool {
        *self == RoomLighting::default()
    }
}

/// Furniture of a room for the lighting calculation: a box that shades and reflects
/// light (a desk, a shelf, a partition, a machine).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Obstruction {
    pub id: u64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// The middle of its footprint in the floor plan of the room, mm.
    pub x: f32,
    pub z: f32,
    /// Its turn about the vertical, degrees clockwise on the plan: its width runs along
    /// x at 0.
    #[serde(skip_serializing_if = "is_zero")]
    pub angle: f32,
    /// Its footprint (width and depth) and its height, mm.
    pub width: f32,
    pub depth: f32,
    pub height: f32,
    /// Height of its lower edge above the floor, mm (a shelf on a wall).
    #[serde(skip_serializing_if = "is_zero")]
    pub lift: f32,
    /// Reflectance of its surfaces, 0 to 1.
    pub reflectance: f32,
}

impl Default for Obstruction {
    fn default() -> Self {
        Obstruction { id: 0, name: String::new(), x: 0.0, z: 0.0, angle: 0.0, width: 1600.0, depth: 800.0, height: 750.0, lift: 0.0, reflectance: 0.5 }
    }
}

/// An area of a room where the light has to reach values of its own (a desk, a bench):
/// a rectangle at a height above the floor.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TaskArea {
    pub id: u64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Its middle in the floor plan of the room, mm.
    pub x: f32,
    pub z: f32,
    /// Its turn about the vertical, degrees clockwise on the plan.
    #[serde(skip_serializing_if = "is_zero")]
    pub angle: f32,
    /// Width and depth, mm.
    pub width: f32,
    pub depth: f32,
    /// Height above the floor, mm.
    pub height: f32,
    /// What is done there: the key of a row of the requirements; empty: as the room.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub usage: String,
    /// Required maintained illuminance, lx; 0: that of the use.
    #[serde(skip_serializing_if = "is_zero")]
    pub required: f32,
    /// Required uniformity; 0: that of the use.
    #[serde(skip_serializing_if = "is_zero")]
    pub uniformity: f32,
    /// Work that is dangerous in the dark is done there (a high-risk task area of the
    /// emergency lighting): it keeps a share of its light in emergency operation.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub high_risk: bool,
}

impl Default for TaskArea {
    fn default() -> Self {
        TaskArea { id: 0, name: String::new(), x: 0.0, z: 0.0, angle: 0.0, width: 1600.0, depth: 800.0, height: 750.0, usage: String::new(), required: 0.0, uniformity: 0.0, high_risk: false }
    }
}

/// Someone in a room whose glare is rated: where the eyes are and where they look.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Observer {
    pub id: u64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// The place in the floor plan of the room, mm.
    pub x: f32,
    pub z: f32,
    /// Height of the eyes above the floor, mm: 1200 seated, 1700 standing.
    pub eye: f32,
    /// The direction of view, degrees clockwise on the plan: along x at 0.
    #[serde(skip_serializing_if = "is_zero")]
    pub angle: f32,
}

impl Default for Observer {
    fn default() -> Self {
        Observer { id: 0, name: String::new(), x: 0.0, z: 0.0, eye: 1200.0, angle: 0.0 }
    }
}

/// An escape route on a level: the line people leave along, through rooms and doors.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EscapeRoute {
    pub id: u64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Its centre line from its start to the exit: points in the floor plan of the
    /// building (x, z), mm.
    pub points: Vec<[f32; 2]>,
    /// Its width, mm.
    pub width: f32,
}

impl Default for EscapeRoute {
    fn default() -> Self {
        EscapeRoute { id: 0, name: String::new(), points: Vec::new(), width: 1000.0 }
    }
}

/// How much cloud the sky of a moment has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Weather {
    /// No cloud: the sun shines, the sky is brightest around it.
    #[default]
    Clear,
    /// Some cloud: a weaker sun in a brighter sky.
    PartlyCloudy,
    /// All cloud: no sun, the sky brightest overhead.
    Overcast,
}

/// A moment of a year the daylight of the plot is shown at.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Moment {
    /// Month (1 to 12) and day of the month.
    pub month: u8,
    pub day: u8,
    /// Time on the clocks of the place, hours from midnight.
    pub hour: f32,
    /// What those clocks are ahead of UTC, hours (summer time counts in); `None`: the
    /// zone the longitude of the plot lies in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub zone: Option<f32>,
    pub sky: Weather,
}

impl Default for Moment {
    fn default() -> Self {
        Moment { month: 3, day: 21, hour: 12.0, zone: None, sky: Weather::Clear }
    }
}

impl Moment {
    pub fn is_default(&self) -> bool {
        *self == Moment::default()
    }
}

/// The daylight of the plot as the lighting calculation is told it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Daylight {
    /// The illuminance under the open, overcast sky the rooms are shown at when their
    /// luminaires and the daylight shine together, lx.
    pub outside: f32,
    /// The illuminance of the sky that half of the daylight hours of a year reach at
    /// the place, lx; 0: not known. The daylight factor a room asks for follows it.
    #[serde(skip_serializing_if = "is_zero")]
    pub median: f32,
    /// The moment the rooms are shown at under the sun and the sky of that hour.
    #[serde(skip_serializing_if = "Moment::is_default")]
    pub moment: Moment,
}

impl Default for Daylight {
    fn default() -> Self {
        Daylight { outside: 10_000.0, median: 0.0, moment: Moment::default() }
    }
}

impl Daylight {
    pub fn is_default(&self) -> bool {
        *self == Daylight::default()
    }
}

/// A year of weather at a place, hour by hour: for the daylight of the rooms over a
/// year (see `crate::lighting::weather`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherYear {
    /// The place the weather is of, as its file names it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub place: String,
    /// Degrees north of the equator and east of Greenwich.
    pub latitude: f32,
    pub longitude: f32,
    /// What the clocks of its hours are ahead of UTC, hours.
    pub zone: f32,
    /// Its hours, under the name of the file they were read from: five bytes for each
    /// of the 8760 hours of a year, from the first of January on – the radiation of
    /// the sun on a plane that faces it and that of the sky on a plane under it, W/m²
    /// (two bytes each, the low one first), and the dew point, °C (one byte with a sign).
    pub hours: super::document::Document,
}

/// What a blind is made of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlindKind {
    /// A fabric with small openings.
    #[default]
    Fabric,
    /// Flat slats one above the other, all tilted alike.
    Slats,
}

/// A blind at a window of a room or at a roof window, on its inner side: for the
/// daylight at a moment.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Blind {
    /// The item of the window; a roof window keeps its blind itself.
    pub item: u64,
    pub kind: BlindKind,
    /// How far it is lowered from the upper edge of the window: 0 up, 1 all the way down.
    pub lowered: f32,
    /// A fabric: the share of the light it lets through in all, 0 to 1, and the share
    /// of it that is openings, through which the light goes straight on.
    pub transmittance: f32,
    pub openness: f32,
    /// Slats: their width and their distance, mm, their tilt in degrees (0: flat, 90:
    /// closed, the outer edge down) and the share of the light they reflect.
    pub width: f32,
    pub spacing: f32,
    pub angle: f32,
    pub reflectance: f32,
}

impl Blind {
    /// A blind nothing is said of: a screen fabric all the way down, with the slats of
    /// a common blind should it become one.
    pub const USUAL: Blind = Blind { item: 0, kind: BlindKind::Fabric, lowered: 1.0, transmittance: 0.1, openness: 0.05, width: 25.0, spacing: 20.0, angle: 45.0, reflectance: 0.7 };
}

impl Default for Blind {
    fn default() -> Self {
        Blind::USUAL
    }
}

/// The glass of a window of a room where it is not what its part or the usual values
/// say: for the daylight that comes through it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Glazing {
    /// The item of the window.
    pub item: u64,
    /// Light transmittance of the glass, 0 to 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub transmittance: Option<f32>,
    /// Share of the opening that is frame and bars, 0 to 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frame: Option<f32>,
}

/// A luminaire of a room that is fitted with an emergency unit: what it gives in
/// emergency operation, whatever its part says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EmergencyUnit {
    /// The item of the luminaire.
    pub item: u64,
    /// Its luminous flux in emergency operation, lm.
    pub flux: f32,
}
