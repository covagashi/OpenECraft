use super::*;
use crate::testing::*;
use serde_json::json;

fn demo() -> Session {
    let mut s = session();
    run(&mut s, "new_project", json!({ "name": "Demo", "demo": true })).unwrap();
    s
}

#[test]
fn export_per_language_and_csv_round_trip() {
    let mut s = demo();
    run(&mut s, "set_translation", json!({ "text": "Power supply conveyor motor", "language": "de", "translation": "Einspeisung Förderbandmotor" })).unwrap();
    let page = s.project().unwrap().pages.iter().find(|p| p.description == "Power supply conveyor motor").unwrap().name.clone();
    let svg = run(&mut s, "export", json!({ "format": "svg", "page": page, "language": "de" })).unwrap();
    assert!(svg.as_str().unwrap().contains("Einspeisung Förderbandmotor"));
    assert!(run(&mut s, "export", json!({ "format": "pdf", "language": "it" })).unwrap_err().contains("not a language of the project"));
    let csv = run(&mut s, "export", json!({ "format": "dictionary" })).unwrap();
    assert!(csv.as_str().unwrap().starts_with("en;de\n"));
    let v = run(&mut s, "import_dictionary", json!({ "csv": "en;fr\nPower supply conveyor motor;Alimentation du moteur\n" })).unwrap();
    assert_eq!(v["imported"], 1);
    assert_eq!(v["targets"].as_array().unwrap().len(), 2);
    assert!(run(&mut s, "import_dictionary", json!({})).is_err());
}

#[test]
fn a_dictionary_import_is_one_named_step() {
    let mut s = demo();
    let v = one_step(&mut s, "import_dictionary", json!({ "csv": "en;fr\nPower supply conveyor motor;Alimentation du moteur\n" }), "import_dictionary");
    assert_eq!(v["imported"], 1);
    refused(&mut s, "import_dictionary", json!({}));
    refused(&mut s, "import_dictionary", json!({ "path": "no/such/file.csv" }));
}

#[test]
fn a_dictionary_is_imported_into_a_shared_file_and_shown() {
    let file = temp_dir("system-dictionary").join("company").join("dictionary.csv");
    let file = file.to_str().unwrap();
    let mut s = session();
    let v = run(&mut s, "import_system_dictionary", json!({ "csv": "en\tde_DE\tfr_FR\nMotor\tMotor\tMoteur\nPump\tPumpe\t\n", "file": file })).unwrap();
    assert_eq!((v["imported"].as_u64(), v["entries"].as_u64()), (Some(2), Some(2)));
    let v = run(&mut s, "import_system_dictionary", json!({ "csv": "en;de-de\nPump;Kreiselpumpe\nValve;Ventil\n", "file": file })).unwrap();
    assert_eq!((v["imported"].as_u64(), v["entries"].as_u64()), (Some(2), Some(3)), "a second import adds to the file and wins");
    let v = run(&mut s, "system_dictionary", json!({ "file": file })).unwrap();
    assert_eq!(v["languages"], json!(["de-de", "en", "fr-fr"]), "the language of the lines too");
    let dict = openecraft_client::places::read_dictionary(std::path::Path::new(file)).unwrap();
    assert_eq!(dict["Pump"]["de-de"], "Kreiselpumpe");
    assert!(run(&mut s, "import_system_dictionary", json!({ "file": file })).is_err());
}
