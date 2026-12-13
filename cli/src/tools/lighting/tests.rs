use super::*;
use crate::testing::*;
use serde_json::json;

#[test]
fn a_light_distribution_read_from_a_file_is_one_named_step() {
    assert!(TOOLS.iter().all(|t| t.needs_project));
    let mut s = session();
    run(&mut s, "new_project", json!({ "name": "Light" })).unwrap();
    let dir = temp_dir("photometry-step");
    let file = dir.join("Downlight 7W.IES");
    std::fs::write(&file, "IESNA:LM-63-2002\n[LUMINAIRE] Test downlight\nTILT=NONE\n1 1000 1 3 1 1 2 0.1 0.1 0\n1 1 10\n0 45 90\n0\n300 200 0\n").unwrap();
    let path = file.to_str().unwrap();
    let r = one_step(&mut s, "import_photometry", json!({ "path": path, "part": "GEN.LAMP-DOWNLIGHT-LED" }), "import_photometry");
    assert_eq!((r["part"].as_str(), r["light"].as_str(), r["photometry"]["name"].as_str(), r["photometry"]["peak"].as_f64()), (Some("GEN.LAMP-DOWNLIGHT-LED"), Some("file"), Some("Test downlight"), Some(300.0)));
    let part = s.project().unwrap().parts.iter().find(|p| p.number == "GEN.LAMP-DOWNLIGHT-LED").unwrap();
    assert_eq!(part.photometry.as_ref().map(|p| p.max_intensity()), Some(300.0));
    // An unknown part, a missing file, a file that is no light distribution.
    refused(&mut s, "import_photometry", json!({ "path": path, "part": "NO.SUCH-PART" }));
    refused(&mut s, "import_photometry", json!({ "path": dir.join("none.ies").to_str().unwrap(), "part": "GEN.LAMP-DOWNLIGHT-LED" }));
    let text = dir.join("notes.txt");
    std::fs::write(&text, "no light").unwrap();
    refused(&mut s, "import_photometry", json!({ "path": text.to_str().unwrap(), "part": "GEN.LAMP-DOWNLIGHT-LED" }));
    // The commands of the plugin see it.
    let taken = run(&mut s, "set_part_photometry", json!({ "part": "GEN.LAMP-DOWNLIGHT-LED", "remove": true })).unwrap();
    assert_eq!((taken["light"].as_str(), taken["flux"].as_f64()), (Some("flux"), Some(600.0)));
}

#[test]
fn the_year_of_weather_of_a_file_becomes_that_of_the_plot() {
    let mut s = session();
    run(&mut s, "new_project", json!({ "name": "Weather" })).unwrap();
    let dir = temp_dir("weather-file");
    let file = dir.join("Somewhere.epw");
    let mut text = String::from("LOCATION,Somewhere,,XYZ,Test,0,47.00,8.50,1.0,400.0\nDESIGN CONDITIONS,0\nTYPICAL/EXTREME PERIODS,0\nGROUND TEMPERATURES,0\nHOLIDAYS/DAYLIGHT SAVINGS,No,0,0,0\nCOMMENTS 1,\nCOMMENTS 2,\nDATA PERIODS,1,1,Data,Sunday, 1/ 1,12/31\n");
    for (month, days) in [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31].into_iter().enumerate() {
        for day in 1..=days {
            for hour in 1..=24 {
                let (direct, diffuse) = if (11..=14).contains(&hour) { (400, 120) } else { (0, 0) };
                text += &format!("2001,{},{day},{hour},0,?9,8.0,4.0,75,101000,0,0,300,0,{direct},{diffuse},0,0,0,0,180,2.0,5,5,20.0,77777,9,999999999,150,0.1,0,88,0.2,0.0,1.0\n", month + 1);
            }
        }
    }
    std::fs::write(&file, &text).unwrap();
    // One step, named as the command of the plugin that does it.
    let r = one_step(&mut s, "import_weather", json!({ "path": file.to_str().unwrap() }), "set_weather");
    let w = &r["weather"];
    assert_eq!((w["place"].as_str(), w["file"].as_str(), w["zone"].as_f64(), w["hours_of_sunshine"].as_u64()), (Some("Somewhere, XYZ"), Some("Somewhere.epw"), Some(1.0), Some(365 * 4)), "{r}");
    assert_eq!(s.project().unwrap().layout.weather.as_ref().map(|w| w.latitude), Some(47.0));
    // Four hours of light a day are fewer than the daylight hours of a year: half of those are dark.
    assert!(r["median"].is_null() && w["global_horizontal"].as_f64().unwrap() > 300.0, "{r}");
    // A missing file and a file that is no weather file change nothing.
    refused(&mut s, "import_weather", json!({ "path": dir.join("none.epw").to_str().unwrap() }));
    let other = dir.join("notes.epw");
    std::fs::write(&other, "no weather").unwrap();
    refused(&mut s, "import_weather", json!({ "path": other.to_str().unwrap() }));
    assert_eq!(s.project().unwrap().layout.weather.as_ref().map(|w| w.hours.name.as_str()), Some("Somewhere.epw"));
}
