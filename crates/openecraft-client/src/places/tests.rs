use super::*;

#[test]
fn templates_are_in_the_data_folder_unless_the_variable_names_one() {
    let data = PathBuf::from("data");
    assert_eq!(templates_dir_from(None, Some(data.clone())), Some(data.join("templates")));
    assert_eq!(templates_dir_from(Some("ours".into()), Some(data)), Some(PathBuf::from("ours")));
    assert_eq!(templates_dir_from(None, None), None);
    assert!(data_dir("OpenECraft").is_none_or(|d| d.ends_with("OpenECraft/data")));
}

#[test]
fn what_belongs_to_the_computer_is_kept_out_of_the_roaming_profile() {
    let dir = machine_data_dir("OpenECraft");
    assert!(dir.as_ref().is_none_or(|d| d.ends_with("OpenECraft/data")));
    match env("LOCALAPPDATA") {
        Some(local) if cfg!(target_os = "windows") => assert!(dir.is_some_and(|d| d.starts_with(local))),
        _ if !cfg!(target_os = "windows") => assert_eq!(dir, data_dir("OpenECraft")),
        _ => {}
    }
}

#[test]
fn write_settings_file_keeps_unknown_keys_and_checks_values() {
    let dir = std::env::temp_dir().join(format!("oec-settings-{}", std::process::id()));
    let path = dir.join("settings").join("user.json");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, r#"{ "setting.from.newer": "kept" }"#).unwrap();
    let values = write_settings_file(&path, SettingLevel::User, "warn_moved", "yes").unwrap();
    assert_eq!(values.get(settings::WARN_MOVED).map(String::as_str), Some("true"));
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("setting.from.newer"), "keys of a newer version stay: {text}");
    assert!(write_settings_file(&path, SettingLevel::User, "warn_moved", "maybe").is_err());
    assert!(write_settings_file(&path, SettingLevel::User, "no_setting", "1").is_err());
    let e = write_settings_file(&path, SettingLevel::Company, "identity", "Engineering").unwrap_err();
    assert!(e.contains("project.identity"), "{e}");
    assert!(write_settings_file(&path, SettingLevel::User, "warn_moved", "").unwrap().is_empty());
    assert_eq!(settings_file(SettingLevel::Project), None);
    assert!(settings_file(SettingLevel::User).is_none_or(|p| p.ends_with("settings/user.json")));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_short_name_in_the_file_is_replaced_by_the_value_written() {
    let dir = std::env::temp_dir().join(format!("oec-settings-short-{}", std::process::id()));
    let path = dir.join("company.json");
    std::fs::create_dir_all(&dir).unwrap();
    // Written by PowerShell 5.1: a byte order mark first.
    std::fs::write(&path, "\u{feff}{ \"warn_moved\": true, \"setting.from.newer\": 1 }").unwrap();
    assert_eq!(write_settings_file(&path, SettingLevel::User, "warn_moved", "false").unwrap().get(settings::WARN_MOVED).map(String::as_str), Some("false"));
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(!text.contains("\"warn_moved\"") && text.contains("setting.from.newer"), "{text}");
    assert!(write_settings_file(&path, SettingLevel::User, "warn_moved", "").unwrap().is_empty());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_company_file_must_be_absolute_and_present() {
    let mut notes = Vec::new();
    assert_eq!(read_level(SettingLevel::Company, Path::new("settings/company.json"), &mut notes), None);
    assert_eq!(notes.len(), 1, "a relative path is refused");
    let missing = std::env::temp_dir().join(format!("oec-no-company-{}.json", std::process::id()));
    assert_eq!(read_level(SettingLevel::Company, &missing, &mut notes), None);
    assert_eq!(notes.len(), 2, "a missing company file is told");
    assert_eq!(read_level(SettingLevel::User, &missing, &mut notes), None);
    assert_eq!(notes.len(), 2, "a missing user file is not");
    assert!(usable(SettingLevel::User, Path::new("user.json")).is_ok());
}

#[test]
fn with_level_replaces_one_level_and_outer_reads_it() {
    let values: Values = [(settings::WARN_MOVED.to_string(), "true".to_string())].into();
    let levels = with_level(Levels::default(), SettingLevel::Workstation, values.clone());
    assert_eq!(levels.workstation, values);
    let found = settings::with_levels(levels, || settings::outer(settings::WARN_MOVED));
    assert_eq!(found, Some(("true".to_string(), SettingLevel::Workstation)));
}

#[test]
fn the_dictionary_is_written_whole_by_a_rename_and_its_variable_names_an_absolute_file() {
    let dir = std::env::temp_dir().join(format!("oec-dictionary-{}", std::process::id()));
    let path = dir.join("company").join("dictionary.csv");
    let dict = openecraft_core::translation::dictionary_from_csv("en;de\nMotor;Motor\n").unwrap();
    write_dictionary(&path, &dict).unwrap();
    let more = openecraft_core::translation::dictionary_from_csv("en;de\nMotor;Motor\nPump;Pumpe\n").unwrap();
    write_dictionary(&path, &more).unwrap();
    assert_eq!(read_dictionary(&path).unwrap(), more, "the second write replaces the file");
    let files: Vec<String> = std::fs::read_dir(path.parent().unwrap()).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(files, ["dictionary.csv"], "no temporary file is left beside it");
    assert!(absolute_dictionary(PathBuf::from("dictionary.csv")).unwrap_err().contains(DICTIONARY_VAR));
    assert_eq!(absolute_dictionary(path.clone()), Ok(path));
    let _ = std::fs::remove_dir_all(dir);
}
