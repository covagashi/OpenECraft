use super::*;

/// A weather file of a place at 48° north, 11° east, an hour ahead of UTC: every hour
/// with `direct` and `diffuse` of its number in the year; `skip` leaves hours out.
fn file(direct: impl Fn(usize) -> f32, diffuse: impl Fn(usize) -> f32, skip: impl Fn(usize) -> bool) -> String {
    let mut text = String::from("LOCATION,Testhausen,BY,DEU,Test,123456,48.10,11.50,1.0,520.0\n");
    for head in ["DESIGN CONDITIONS,0", "TYPICAL/EXTREME PERIODS,0", "GROUND TEMPERATURES,0", "HOLIDAYS/DAYLIGHT SAVINGS,No,0,0,0", "COMMENTS 1,a test", "COMMENTS 2,", "DATA PERIODS,1,1,Data,Sunday, 1/ 1,12/31"] {
        text += head;
        text.push('\n');
    }
    let mut h = 0;
    for (month, days) in sun::DAYS.into_iter().enumerate() {
        for day in 1..=days {
            for hour in 1..=24 {
                if !skip(h) {
                    let global = direct(h) * 0.5 + diffuse(h);
                    text += &format!("1999,{},{day},{hour},0,?9?9,5.0,{:.1},80,96000,0,0,300,{global:.0},{:.0},{:.0},0,0,0,0,180,2.0,5,5,20.0,77777,9,999999999,150,0.1,0,88,0.2,0.0,1.0\n", month + 1, (h % 20) as f32 - 5.0, direct(h), diffuse(h));
                }
                h += 1;
            }
        }
    }
    text
}

#[test]
fn a_weather_file_gives_the_hours_of_its_year() {
    let text = file(|h| (h % 900) as f32, |h| (h % 400) as f32 + 0.4, |_| false);
    let year = read_epw("test.epw", &text).unwrap();
    assert_eq!((year.place.as_str(), year.latitude, year.longitude, year.zone, year.hours.name.as_str()), ("Testhausen, DEU", 48.1, 11.5, 1.0, "test.epw"));
    let all = hours(&year).unwrap();
    assert_eq!(all.len(), HOURS);
    // Whole watts and whole degrees are kept.
    for h in [0, 1, 23, 24, 1416, 4000, 8759] {
        assert_eq!(all[h], Hour { direct: (h % 900) as f32, diffuse: (h % 400) as f32, dew: (h % 20) as f32 - 5.0 }, "hour {h}");
    }
    assert_eq!((year.hours.bytes().unwrap().len(), pack(&all) == year.hours.bytes().unwrap()), (HOURS * 5, true));
    assert_eq!((place(&year).latitude as f32, place(&year).zone), (48.1, 1.0));
    assert_eq!((day_and_hour(0), day_and_hour(47), day_and_hour(8759)), ((1, 0), (2, 23), (365, 23)));
    // The 29th of February of a leap year has no place among the 365 days; a number
    // the file does not know counts as no radiation and the usual dew point.
    let leap = text.replacen("1999,3,1,1,", "1999,2,29,7,0,?9,5.0,3.0,80,96000,0,0,300,500,700,300,0\n1999,3,1,1,", 1).replacen(",-5.0,80,96000,0,0,300,0,0,0,", ",99.9,80,96000,0,0,300,9999,9999,9999,", 1);
    let with = hours(&read_epw("leap.epw", &leap).unwrap()).unwrap();
    assert_eq!(with[0], Hour { direct: 0.0, diffuse: 0.0, dew: perez::DEW as f32 });
    assert_eq!(with[1..], all[1..]);
    // Not a weather file, no place, hours missing.
    assert!(read_epw("x.csv", "Date,Value\n1,2\n").unwrap_err().contains("LOCATION"));
    assert!(read_epw("x.epw", &text.replacen("48.10,11.50", ",", 1)).unwrap_err().contains("latitude"));
    let short = read_epw("short.epw", &file(|_| 0.0, |_| 0.0, |h| h >= 8000)).unwrap_err();
    assert!(short.contains("8000"), "{short}");
    // A file that states no zone gets that of its longitude.
    assert_eq!(read_epw("x.epw", &text.replacen("11.50,1.0,", "30.00,,", 1)).unwrap().zone, 2.0);
}

#[test]
fn a_year_without_a_file_has_days_of_every_sky() {
    let year = synthetic("Nowhere", 48.0, 11.0);
    let all = hours(&year).unwrap();
    assert_eq!((all.len(), year.zone, year.place.as_str()), (HOURS, 1.0, "Nowhere"));
    // Nights are dark, noons are not; the sun of a clear noon in June is stronger than
    // that of one in December, and overcast days have no sun at all.
    assert!((0..365).all(|d| all[d * 24].diffuse == 0.0 && all[d * 24 + 12].diffuse > 20.0));
    let noons = |from: usize, to: usize| (from..to).map(|d| all[d * 24 + 12].direct).fold(0.0, f32::max);
    assert!(noons(160, 180) > 800.0 && noons(340, 360) > 300.0 && noons(160, 180) > noons(340, 360) + 100.0, "{} {}", noons(160, 180), noons(340, 360));
    let days = |weather: Weather| (1..=365).filter(|d| of_day(*d) == weather).count();
    assert!(days(Weather::Clear) > 90 && days(Weather::PartlyCloudy) > 140 && days(Weather::Overcast) > 90, "{} {} {}", days(Weather::Clear), days(Weather::PartlyCloudy), days(Weather::Overcast));
    assert!((1..=365).filter(|d| of_day(*d) == Weather::Overcast).all(|d| (0..24).all(|h| all[(d as usize - 1) * 24 + h].direct == 0.0)));
    assert!(all.iter().all(|h| h.dew >= 1.0 && h.dew <= 15.0));
    // What it comes to: as a year of the middle of Europe does.
    let sum = summary(&year).unwrap();
    assert!((1200..2600).contains(&sum.sunshine) && sum.global > 800.0 && sum.global < 1500.0 && sum.median > 8000.0 && sum.median < 25_000.0, "{sum:?}");
    // By hand: the hours of sunshine are those with a sun of 120 W/m² above the horizon.
    let by_hand = (0..HOURS).filter(|&h| all[h].direct >= SUNSHINE && sun_at(&place(&year), h).altitude > 0.0).count();
    assert_eq!(sum.sunshine as usize, by_hand);
}

#[test]
fn the_weather_of_the_plot_says_how_bright_its_days_are() {
    let mut prj = Project::default();
    assert!(prj.layout.weather.is_none() && prj.layout.daylight.median == 0.0);
    let year = synthetic("Nowhere", 48.0, 11.0);
    set_weather(&mut prj, Some(year.clone())).unwrap();
    assert_eq!(prj.layout.weather.as_ref(), Some(&year));
    assert_eq!(prj.layout.daylight.median, summary(&year).unwrap().median.round());
    // The year is stored with the project and read back as it was.
    let back: Project = serde_json::from_str(&serde_json::to_string(&prj).unwrap()).unwrap();
    assert!(back.layout.weather == prj.layout.weather && back.layout.same(&prj.layout));
    // A year that holds no hours is not taken; taking the year away leaves what was typed.
    let empty = WeatherYear { hours: Document::new("x", &[1, 2, 3]), ..year };
    assert!(set_weather(&mut prj, Some(empty)).is_err() && prj.layout.weather.is_some());
    set_weather(&mut prj, None).unwrap();
    assert!(prj.layout.weather.is_none() && prj.layout.daylight.median > 0.0);
    assert!(!serde_json::to_string(&prj).unwrap().contains("weather"));
}
