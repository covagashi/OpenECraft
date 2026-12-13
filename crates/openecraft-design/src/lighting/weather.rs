//! A year of weather for the daylight of the rooms: what the sun and the sky send in
//! each of its 8760 hours, read from a weather file (EPW, the format of EnergyPlus that
//! the weather services and the collections of typical years publish) and kept in the
//! project ([`WeatherYear`]).
//!
//! Of a file the place, its time zone and three columns are taken: the radiation of the
//! sun on a plane that faces it (direct normal), that of the sky on a plane under it
//! (diffuse horizontal), W/m², and the dew point. An hour of the file is the hour that
//! ends at its time on the clocks of the place without summer time; the sun of that
//! hour is the one of its middle. A day the file has beside the 365 of a year (the
//! 29th of February) is left out.
//!
//! [`synthetic`] makes a year without a file: the clear, the partly cloudy and the
//! overcast sky of [`super::sky`] in a fixed order of days. It stands in where no file
//! of the place is at hand – in the example projects and the tests – and is no weather
//! of any place.

use super::perez;
use super::sky;
use super::sun::{self, Place, Position};
use crate::model::document::Document;
use crate::model::lighting::{Weather, WeatherYear};
use crate::model::Project;
use openecraft_i18n::{tr, tr_fmt};
use std::f64::consts::PI;

/// The hours of a year.
pub const HOURS: usize = 8760;

/// The sun counts as shining in an hour in which it sends a plane that faces it at
/// least this, W/m² (the threshold of the sunshine duration of the weather services).
pub const SUNSHINE: f32 = 120.0;

/// The daylight hours of a year: the half of its hours with the most light of the sky.
pub const DAYLIGHT_HOURS: usize = HOURS / 2;

/// What the sun and the sky send in an hour.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hour {
    /// The radiation of the sun on a plane that faces it, W/m².
    pub direct: f32,
    /// The radiation of the sky on a plane under it, W/m².
    pub diffuse: f32,
    /// The dew point, °C.
    pub dew: f32,
}

/// The hours as the project keeps them: five bytes each.
pub fn pack(hours: &[Hour]) -> Vec<u8> {
    let whole = |v: f32| (v.round().clamp(0.0, 65_535.0) as u16).to_le_bytes();
    hours.iter().flat_map(|h| [whole(h.direct)[0], whole(h.direct)[1], whole(h.diffuse)[0], whole(h.diffuse)[1], (h.dew.round().clamp(-128.0, 127.0) as i8) as u8]).collect()
}

/// The hours of a year of weather; `None`: it does not hold a year.
pub fn hours(w: &WeatherYear) -> Option<Vec<Hour>> {
    let bytes = w.hours.bytes().ok().filter(|b| b.len() == HOURS * 5)?;
    Some(bytes.as_chunks::<5>().0.iter().map(|b| Hour { direct: f32::from(u16::from_le_bytes([b[0], b[1]])), diffuse: f32::from(u16::from_le_bytes([b[2], b[3]])), dew: f32::from(b[4] as i8) }).collect())
}

/// A year of weather at a place (`at`: latitude, longitude and time zone) from its hours.
pub fn year(place: &str, at: [f32; 3], file: &str, hours: &[Hour]) -> WeatherYear {
    WeatherYear { place: place.to_string(), latitude: at[0], longitude: at[1], zone: at[2], hours: Document::new(file, &pack(hours)) }
}

/// Where the weather is of.
pub fn place(w: &WeatherYear) -> Place {
    Place { latitude: f64::from(w.latitude), longitude: f64::from(w.longitude), zone: f64::from(w.zone) }
}

/// The day of the year (from 1) and the hour of that day (from 0) of hour `h` of a year.
pub fn day_and_hour(h: usize) -> (u32, usize) {
    ((h / 24) as u32 + 1, h % 24)
}

/// Where the sun stands in the middle of hour `h` of the year over `place`.
pub fn sun_at(place: &Place, h: usize) -> Position {
    let (day, hour) = day_and_hour(h);
    sun::position(place, day, hour as f64 + 0.5)
}

/// Reads a weather file (EPW) with the name `file`.
pub fn read_epw(file: &str, text: &str) -> Result<WeatherYear, String> {
    let mut lines = text.lines();
    let first: Vec<&str> = lines.next().unwrap_or("").split(',').map(str::trim).collect();
    if !first[0].eq_ignore_ascii_case("LOCATION") {
        return Err(tr("The file is no weather file (EPW): its first line does not start with LOCATION").to_string());
    }
    let number = |i: usize| first.get(i).and_then(|t| t.parse::<f32>().ok()).filter(|v| v.is_finite());
    let (Some(latitude), Some(longitude)) = (number(6).filter(|v| v.abs() <= 90.0), number(7).filter(|v| v.abs() <= 180.0)) else {
        return Err(tr("The weather file states no latitude and longitude").to_string());
    };
    let zone = number(8).filter(|v| v.abs() <= 14.0).unwrap_or_else(|| sun::zone_of(f64::from(longitude)) as f32);
    let mut found: Vec<Option<Hour>> = vec![None; HOURS];
    for line in lines {
        let f: Vec<&str> = line.split(',').map(str::trim).collect();
        if f.len() < 16 || f[0].parse::<i32>().is_err() {
            continue;
        }
        let whole = |i: usize| f[i].parse::<u32>().ok();
        let (Some(month), Some(day), Some(hour)) = (whole(1), whole(2), whole(3).filter(|h| (1..=24).contains(h))) else { continue };
        // A day beside the 365 of a year has no place in it.
        let Some(of_year) = sun::day_of_year(month.min(255) as u8, day.min(255) as u8) else { continue };
        // A number a file does not know is written as 9999 or more.
        let radiation = |i: usize| f[i].parse::<f32>().ok().filter(|v| v.is_finite() && *v < 9999.0).map_or(0.0, |v| v.max(0.0));
        let dew = f[7].parse::<f32>().ok().filter(|v| v.is_finite() && *v < 99.0).unwrap_or(perez::DEW as f32);
        found[(of_year as usize - 1) * 24 + hour as usize - 1] = Some(Hour { direct: radiation(14), diffuse: radiation(15), dew });
    }
    let all: Vec<Hour> = found.iter().flatten().copied().collect();
    if all.len() != HOURS {
        return Err(tr_fmt!("The weather file has {} of the 8760 hours of a year", all.len()));
    }
    let name = [first.get(1), first.get(3)].into_iter().flatten().filter(|t| !t.is_empty()).copied().collect::<Vec<_>>().join(", ");
    Ok(year(&name, [latitude, longitude, zone], file, &all))
}

/// What a year of weather comes to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Summary {
    /// The hours in which the sun shines ([`SUNSHINE`]).
    pub sunshine: u32,
    /// What the sun and the sky send a plane on the ground over the year, kWh/m².
    pub global: f64,
    /// The illuminance of the sky that half of the daylight hours reach, lx.
    pub median: f32,
}

/// The sum of a year of weather; `None`: it does not hold a year.
pub fn summary(w: &WeatherYear) -> Option<Summary> {
    let (hours, place) = (hours(w)?, place(w));
    let (mut sunshine, mut global, mut of_sky) = (0, 0.0, Vec::with_capacity(HOURS));
    for (h, hour) in hours.iter().enumerate() {
        let (day, _) = day_and_hour(h);
        let up = sun_at(&place, h).altitude.to_radians().sin();
        if up <= 0.0 {
            of_sky.push(0.0);
            continue;
        }
        sunshine += u32::from(hour.direct >= SUNSHINE);
        global += f64::from(hour.diffuse) + f64::from(hour.direct) * up;
        of_sky.push(perez::light(f64::from(hour.direct), f64::from(hour.diffuse), up.min(1.0).acos(), day, f64::from(hour.dew))[1]);
    }
    // Half of the daylight hours reach the middle one of them.
    of_sky.sort_by(|a, b| b.total_cmp(a));
    let median = (of_sky[DAYLIGHT_HOURS / 2 - 1] + of_sky[DAYLIGHT_HOURS / 2]) / 2.0;
    Some(Summary { sunshine, global: global / 1000.0, median: median as f32 })
}

/// How the days of the year without a file follow each other: of seven days two are
/// clear, three partly cloudy and two overcast.
fn of_day(day: u32) -> Weather {
    match (day * 5 + day / 9) % 7 {
        0 | 3 => Weather::Clear,
        1 | 4 | 6 => Weather::PartlyCloudy,
        _ => Weather::Overcast,
    }
}

/// A year without a weather file at a latitude and a longitude: the skies of
/// [`super::sky`] in a fixed order of days. No weather of any place.
pub fn synthetic(name: &str, latitude: f32, longitude: f32) -> WeatherYear {
    // What a watt of the sun and of the sky gives of light, lm/W: taken back out of
    // the light of those skies.
    const OF_SUN: f64 = 100.0;
    const OF_SKY: f64 = 120.0;
    let zone = sun::zone_of(f64::from(longitude)) as f32;
    let at = Place { latitude: f64::from(latitude), longitude: f64::from(longitude), zone: f64::from(zone) };
    let hours: Vec<Hour> = (0..HOURS)
        .map(|h| {
            let (day, _) = day_and_hour(h);
            let up = sun_at(&at, h).altitude.to_radians().sin();
            let dew = (8.0 - 6.0 * (2.0 * PI * (f64::from(day) - 20.0) / 365.0).cos()) as f32;
            if up <= 0.0 {
                return Hour { direct: 0.0, diffuse: 0.0, dew };
            }
            let weather = of_day(day);
            Hour { direct: (sky::beam(weather, day, up) / OF_SUN) as f32, diffuse: (sky::diffuse(weather, up) / OF_SKY) as f32, dew }
        })
        .collect();
    year(name, [latitude, longitude, zone], "", &hours)
}

/// Gives the plot of a project a year of weather, or takes it away. With a year the
/// illuminance that half of its daylight hours reach becomes that of the plot.
pub fn set_weather(prj: &mut Project, weather: Option<WeatherYear>) -> Result<(), String> {
    if let Some(w) = &weather {
        let sum = summary(w).ok_or_else(|| tr("The year of weather does not hold the 8760 hours of a year").to_string())?;
        prj.layout.daylight.median = sum.median.round();
    }
    prj.layout.weather = weather;
    Ok(())
}

#[cfg(test)]
mod tests;
