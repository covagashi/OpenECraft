use super::*;

#[test]
fn the_stamp_follows_the_values_of_the_levels_and_the_level_they_are_at() {
    let one = |value: &str| Values::from([(UNDO_STEPS.to_string(), value.to_string())]);
    let of = |levels: Levels| with_levels(levels, stamp);
    let user = of(Levels { user: one("50"), ..Default::default() });
    assert_eq!(user, of(Levels { user: one("50"), ..Default::default() }));
    assert_ne!(user, of(Levels { user: one("60"), ..Default::default() }));
    assert_ne!(user, of(Levels { company: one("50"), ..Default::default() }));
    assert_ne!(user, of(Levels::default()));
}

fn values(pairs: &[(&str, &str)]) -> Values {
    pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

fn levels(company: &str, workstation: &str, user: &str) -> Levels {
    let at = |v: &str| if v.is_empty() { Values::new() } else { values(&[(WARN_MOVED, v)]) };
    Levels { company: at(company), workstation: at(workstation), user: at(user) }
}

#[test]
fn a_setting_resolves_project_then_user_then_workstation_then_company_then_default() {
    let mut prj = Project::default();
    assert_eq!(resolve(&prj, WARN_MOVED), (String::new(), SettingLevel::Default));
    with_levels(levels("true", "", ""), || assert_eq!(resolve(&prj, WARN_MOVED), ("true".into(), SettingLevel::Company)));
    with_levels(levels("true", "false", ""), || assert_eq!(resolve(&prj, WARN_MOVED), ("false".into(), SettingLevel::Workstation)));
    with_levels(levels("true", "false", "true"), || assert_eq!(resolve(&prj, WARN_MOVED), ("true".into(), SettingLevel::User)));
    set(&mut prj, "warn_moved", "no").unwrap();
    with_levels(levels("true", "true", "true"), || {
        assert_eq!(resolve(&prj, WARN_MOVED), ("false".into(), SettingLevel::Project));
        assert!(!get_bool(&prj, WARN_MOVED));
    });
}

#[test]
fn origin_names_the_level_a_setting_comes_from() {
    let prj = Project::default();
    let origin = || properties::origin(&prj, &Object::Project, WARN_MOVED);
    with_levels(levels("true", "", ""), || assert_eq!(origin(), Origin::Company));
    with_levels(levels("", "true", ""), || assert_eq!(origin(), Origin::Workstation));
    with_levels(levels("", "", "true"), || assert_eq!(origin(), Origin::User));
    assert_eq!(origin(), Origin::None);
    // Another thread sees the installed levels, not those of with_levels.
    with_levels(levels("", "", "true"), || assert_eq!(std::thread::spawn(|| outer(WARN_MOVED)).join().unwrap(), None));
}

fn user(pairs: &[(&str, &str)]) -> Levels {
    Levels { user: values(pairs), ..Levels::default() }
}

#[test]
fn who_signs_is_a_name_the_server_knows_then_the_identity_then_the_fallback() {
    assert_eq!(identity_or(" jdoe "), "jdoe");
    assert_eq!(signer(&[], "jdoe"), "jdoe");
    with_levels(user(&[(IDENTITY, "J. Doe")]), || {
        assert_eq!(signer(&[], "jdoe"), "J. Doe");
        // The caller the server names, the signed-in user, the typed sign-in name.
        assert_eq!(signer(&["anna@example.com", "bob", "typed"], "jdoe"), "anna@example.com");
        assert_eq!(signer(&["", "bob", "typed"], "jdoe"), "bob");
        assert_eq!(signer(&[" ", "typed"], "jdoe"), "typed");
    });
}

#[test]
fn a_new_project_is_signed_by_the_same_order_and_keeps_its_creator() {
    let mut prj = Project::default();
    with_levels(user(&[(IDENTITY, "J. Doe")]), || sign_new(&mut prj, &[]));
    assert_eq!(prj.info.creator, "J. Doe");
    // A project that names its creator keeps it.
    with_levels(user(&[(IDENTITY, "Someone else")]), || sign_new(&mut prj, &["bob"]));
    assert_eq!(prj.info.creator, "J. Doe");
    let mut served = Project::default();
    with_levels(user(&[(IDENTITY, "J. Doe")]), || sign_new(&mut served, &["bob"]));
    assert_eq!(served.info.creator, "bob");
    let mut fresh = Project::default();
    sign_new(&mut fresh, &[]);
    assert_eq!(fresh.info.creator, account_name().trim(), "without an identity: the account name");
}

#[test]
fn the_identity_is_read_from_the_file_of_the_user_alone() {
    let shared = Levels { company: values(&[(IDENTITY, "Engineering")]), workstation: values(&[(IDENTITY, "Desk 4")]), ..Levels::default() };
    with_levels(shared.clone(), || {
        assert_eq!(identity(), None);
        assert_eq!(outer(IDENTITY), None);
        assert_eq!(signer(&[], "jdoe"), "jdoe");
    });
    let mut both = shared;
    both.user = values(&[(IDENTITY, "J. Doe")]);
    with_levels(both, || assert_eq!(outer(IDENTITY), Some(("J. Doe".to_string(), SettingLevel::User))));
    for level in [SettingLevel::Company, SettingLevel::Workstation] {
        let (read, notes) = parse(r#"{ "project.identity": "Engineering", "undo_steps": 50 }"#, level).unwrap();
        assert!(!read.contains_key(IDENTITY), "{level:?}");
        assert_eq!(read.get(UNDO_STEPS).map(String::as_str), Some("50"));
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(check_level(level, "identity", "X").is_err());
        assert!(check_level(level, IDENTITY, "").is_ok(), "removing passes");
    }
    assert!(check_level(SettingLevel::User, IDENTITY, "X").is_ok());
}

#[test]
fn the_settings_of_this_computer_take_no_project_value() {
    let mut prj = Project::default();
    for key in [IDENTITY, RECENT_PROJECTS] {
        assert!(machine_only(key));
        let e = set(&mut prj, key, "3").unwrap_err();
        assert!(e.contains("set_setting_level"), "{e}");
        assert!(properties::set_project_default(&mut prj, key, "3").is_err());
        assert!(properties::keys_of(&prj, &Object::Project, false, false).iter().all(|(k, _)| k.as_str() != key), "{key} is no property of the project");
    }
    assert!(!machine_only(UNDO_STEPS) && !machine_only(WARN_MOVED));
    // A value stored by hand in a project file is neither read nor resolved.
    prj.property_db.project_defaults.insert(IDENTITY.into(), "From the file".into());
    prj.info.properties.insert(IDENTITY.into(), "From the file".into());
    assert_eq!(project_value(&prj, IDENTITY), None);
    with_levels(user(&[(IDENTITY, "J. Doe")]), || {
        assert_eq!(resolve(&prj, IDENTITY), ("J. Doe".into(), SettingLevel::User));
        assert_eq!(identity_or("jdoe"), "J. Doe");
        assert_eq!(default_names().first().map(String::as_str), Some("J. Doe"));
    });
    assert_eq!(identity(), None);
    assert_eq!(with_levels(user(&[(IDENTITY, " ")]), default_names), with_levels(Levels::default(), default_names), "a blank identity is no name");
    assert!(default_names().iter().all(|n| !n.is_empty() && n.trim() == n));
}

/// A history of `prj` keeping `steps` undo steps, after the names `names`.
/// One undo step of what `prj` changed since the last one.
fn commit(h: &mut crate::history::History, prj: &Project) -> bool {
    let ops = crate::engine::diff(h.committed(), prj).into_iter().map(crate::engine::Op::Typed).collect();
    h.track_ops(prj, ops, "")
}

fn history_after(prj: &mut Project, steps: usize, names: &[&str]) -> crate::history::History {
    let mut h = crate::history::History::new(prj);
    h.set_limit(steps);
    for name in names {
        prj.info.name = (*name).into();
        commit(&mut h, prj);
    }
    h
}

#[test]
fn the_undo_steps_limit_the_history() {
    let mut prj = Project::default();
    assert_eq!(undo_steps(&prj), crate::history::MAX_STEPS);
    let steps = with_levels(user(&[(UNDO_STEPS, "3")]), || undo_steps(&prj));
    let mut h = history_after(&mut prj, steps, &["A", "B", "C", "D", "E"]);
    assert_eq!((h.limit(), h.undo_steps()), (3, 3));
    while h.can_undo() {
        h.undo(&mut prj);
    }
    assert_eq!(prj.info.name, "B");
    // Fewer steps drop the oldest at once; a project's own value wins over the user's.
    for name in ["F", "G", "H"] {
        prj.info.name = name.into();
        commit(&mut h, &prj);
    }
    h.set_limit(2);
    assert_eq!(h.undo_steps(), 2);
    h.undo(&mut prj);
    h.undo(&mut prj);
    assert!(!h.can_undo());
    assert_eq!(prj.info.name, "F");
    set(&mut prj, UNDO_STEPS, "7").unwrap();
    with_levels(user(&[(UNDO_STEPS, "3")]), || assert_eq!(undo_steps(&prj), 7));
}

#[test]
fn undoing_back_past_a_raise_of_the_undo_steps_keeps_every_redo_step() {
    let mut prj = Project::default();
    set(&mut prj, UNDO_STEPS, "5").unwrap();
    let mut h = crate::history::History::new(&prj);
    h.limit_by(undo_steps);
    assert_eq!(h.limit(), 5);
    // The step that raises the limit loses no step before it.
    for name in ["A1", "A2", "A3", "A4", "A5"] {
        prj.info.name = name.into();
        commit(&mut h, &prj);
    }
    set(&mut prj, UNDO_STEPS, "100").unwrap();
    commit(&mut h, &prj);
    assert_eq!((h.limit(), h.undo_steps()), (100, 6));
    for i in 0..20 {
        prj.info.name = format!("E{i}");
        commit(&mut h, &prj);
    }
    for _ in 0..21 {
        h.undo(&mut prj);
    }
    assert_eq!((undo_steps(&prj), h.redo_steps()), (5, 21));
    while h.can_redo() {
        h.redo(&mut prj);
    }
    assert_eq!(prj.info.name, "E19", "every edit is redone");
    assert_eq!(h.undo_steps(), 26);
}

#[test]
fn a_lower_limit_drops_the_oldest_undo_steps_and_leaves_the_redo_steps_to_the_next_change() {
    let mut prj = Project::default();
    let names: Vec<String> = (0..20).map(|i| format!("N{i}")).collect();
    let mut h = history_after(&mut prj, 200, &names.iter().map(String::as_str).collect::<Vec<_>>());
    for _ in 0..10 {
        h.undo(&mut prj);
    }
    h.set_limit(5);
    assert_eq!((h.undo_steps(), h.redo_steps()), (5, 10));
    while h.can_redo() {
        h.redo(&mut prj);
    }
    assert_eq!(prj.info.name, "N19");
    prj.info.name = "Later".into();
    commit(&mut h, &prj);
    assert_eq!((h.undo_steps(), h.redo_steps()), (5, 0));
    // The states follow the steps: undoing all of them and redoing them again is no change.
    let saved = h.state();
    while h.can_undo() {
        h.undo(&mut prj);
    }
    while h.can_redo() {
        h.redo(&mut prj);
    }
    assert_eq!((h.state(), prj.info.name.as_str()), (saved, "Later"));
}

#[test]
fn one_undo_step_keeps_an_amended_change_together() {
    let mut prj = Project::default();
    prj.info.name = "Before".into();
    let mut h = history_after(&mut prj, 1, &["Start"]);
    // A joined step joins the step before it, also at a limit of one.
    let before = (prj.info.description.clone(), prj.info.revision.clone());
    prj.info.description = "edit".into();
    commit(&mut h, &prj);
    let edited = h.state();
    prj.info.revision = "follows".into();
    commit(&mut h, &prj);
    h.join_last();
    assert_eq!(h.undo_steps(), 1);
    h.undo(&mut prj);
    assert_eq!((prj.info.description.clone(), prj.info.revision.clone()), before);
    assert_ne!(h.state(), edited);
    assert!(!h.can_undo());
}

#[test]
fn counts_of_settings_stay_in_their_range() {
    let mut prj = Project::default();
    for bad in ["0", "10001", "-3"] {
        let e = set(&mut prj, UNDO_STEPS, bad).unwrap_err();
        assert!(e.contains("10000"), "{e}");
    }
    assert!(set(&mut prj, UNDO_STEPS, "many").is_err());
    let mut level = Values::new();
    assert!(set_in(&mut level, RECENT_PROJECTS, "101").is_err());
    assert!(set_in(&mut level, RECENT_PROJECTS, "0").is_ok());
    // A value stored before the range was checked is kept in it when read, before any
    // cast (a 32-bit build must not wrap 2^32 to 0).
    prj.info.properties.insert(UNDO_STEPS.into(), "4294967296".into());
    assert_eq!(undo_steps(&prj), 10_000);
    prj.info.properties.insert(UNDO_STEPS.into(), "0".into());
    assert_eq!(undo_steps(&prj), 1);
    assert_eq!(recent_projects(), RECENT_PROJECTS_DEFAULT);
    with_levels(user(&[(RECENT_PROJECTS, "4")]), || assert_eq!(recent_projects(), 4));
    with_levels(user(&[(RECENT_PROJECTS, "-2")]), || assert_eq!(recent_projects(), 0));
    with_levels(user(&[(RECENT_PROJECTS, "9999999999")]), || assert_eq!(recent_projects(), 100));
}

#[test]
fn the_settings_of_the_user_are_read_from_their_file() {
    let (values, notes) = parse(r#"{ "identity": "J. Doe", "undo_steps": 50, "recent_projects": "5" }"#, SettingLevel::User).unwrap();
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(values.get(IDENTITY).map(String::as_str), Some("J. Doe"));
    assert_eq!(values.get(UNDO_STEPS).map(String::as_str), Some("50"));
    assert_eq!(values.get(RECENT_PROJECTS).map(String::as_str), Some("5"));
}

#[test]
fn null_in_a_settings_file_is_no_value_and_lists_are_refused() {
    let (values, notes) = parse(r#"{ "identity": null, "undo_steps": 0 }"#, SettingLevel::User).unwrap();
    assert_eq!(values.get(UNDO_STEPS).map(String::as_str), Some("1"), "kept in the range");
    assert_eq!(notes.len(), 1, "the undo steps are out of range: {notes:?}");
    for text in [r#"{ "identity": ["J", "Doe"] }"#, r#"{ "warn_moved": [true] }"#, r#"{ "identity": {} }"#] {
        let (values, notes) = parse(text, SettingLevel::User).unwrap();
        assert!(values.is_empty(), "{text}");
        assert_eq!(notes.len(), 1, "{text}");
        assert!(!notes[0].contains("number"), "{}", notes[0]);
    }
}

#[test]
fn counts_of_a_level_file_are_kept_in_their_range_and_whole_floats_are_read() {
    let (values, notes) = parse(r#"{ "undo_steps": 20000, "recent_projects": 50.0 }"#, SettingLevel::Company).unwrap();
    assert_eq!(values.get(UNDO_STEPS).map(String::as_str), Some("10000"));
    assert_eq!(values.get(RECENT_PROJECTS).map(String::as_str), Some("50"));
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].contains("20000") && notes[0].contains("10000"), "{}", notes[0]);
    let (values, notes) = parse(r#"{ "recent_projects": 2.5 }"#, SettingLevel::User).unwrap();
    assert!(values.is_empty() && notes.len() == 1, "{values:?} {notes:?}");
}

#[test]
fn reset_falls_back_to_the_level_above() {
    let mut prj = Project::default();
    with_levels(levels("", "", "true"), || {
        set(&mut prj, WARN_MOVED, "false").unwrap();
        assert_eq!(resolve(&prj, WARN_MOVED).1, SettingLevel::Project);
        reset(&mut prj, WARN_MOVED).unwrap();
        assert_eq!(resolve(&prj, WARN_MOVED), ("true".into(), SettingLevel::User));
        let at = at_levels(&prj, WARN_MOVED);
        assert_eq!(at.iter().find(|(l, _)| *l == SettingLevel::User).map(|(_, v)| v.as_str()), Some("true"));
        assert_eq!(at.iter().find(|(l, _)| *l == SettingLevel::Project).map(|(_, v)| v.as_str()), Some(""));
    });
    assert!(set(&mut prj, "no_such_setting", "1").is_err());
    assert!(set(&mut prj, WARN_MOVED, "maybe").is_err());
}

#[test]
fn the_legacy_warn_moved_field_is_read_and_cleared_on_set() {
    let mut prj = Project::default();
    prj.wire_settings.warn_moved = true;
    with_levels(levels("", "", "false"), || assert_eq!(resolve(&prj, WARN_MOVED), ("true".into(), SettingLevel::Project)));
    assert_eq!(project_values(&prj), values(&[(WARN_MOVED, "true")]));
    set(&mut prj, WARN_MOVED, "false").unwrap();
    assert!(!prj.wire_settings.warn_moved);
    assert_eq!(resolve(&prj, WARN_MOVED), ("false".into(), SettingLevel::Project));
    // A write through the property clears it too, so a reset does not bring the old value back.
    prj.wire_settings.warn_moved = true;
    properties::set(&mut prj, &Object::Project, WARN_MOVED, "").unwrap();
    assert!(!prj.wire_settings.warn_moved);
    assert_eq!(resolve(&prj, WARN_MOVED), (String::new(), SettingLevel::Default));
}

#[test]
fn levels_round_trip_through_json_and_ignore_unknown_keys() {
    let (read, notes) = parse(r#"{ "project.warn_moved": true, "setting.unknown": "x" }"#, SettingLevel::User).unwrap();
    assert_eq!(read, values(&[(WARN_MOVED, "true")]));
    assert_eq!(notes.len(), 1);
    assert_eq!(parse(r#"{ "warn_moved": "maybe" }"#, SettingLevel::User).unwrap().1.len(), 1);
    assert!(parse("[1]", SettingLevel::User).is_err());
    let mut v = Values::new();
    assert_eq!(set_in(&mut v, "warn_moved", "yes"), Ok(WARN_MOVED));
    assert_eq!(v, values(&[(WARN_MOVED, "true")]));
    set_in(&mut v, WARN_MOVED, "").unwrap();
    assert!(v.is_empty());
    assert_eq!(SettingLevel::parse("workstation"), Ok(SettingLevel::Workstation));
    assert!(SettingLevel::parse("page").is_err());
}

#[test]
fn a_project_without_its_own_value_follows_the_user_level() {
    let prj = Project::default();
    with_levels(levels("", "", "true"), || {
        assert!(get_bool(&prj, WARN_MOVED));
        assert_eq!(properties::get(&prj, &Object::Project, WARN_MOVED), "true");
    });
    assert!(!get_bool(&prj, WARN_MOVED));
}

#[test]
fn the_project_file_holds_only_the_project_level() {
    let mut prj = Project::default();
    with_levels(levels("true", "true", "true"), || {
        let json = serde_json::to_string(&prj).unwrap();
        assert!(!json.contains(WARN_MOVED), "outer levels are not saved");
        set(&mut prj, WARN_MOVED, "true").unwrap();
    });
    assert_eq!(prj.info.properties.get(WARN_MOVED).map(String::as_str), Some("true"));
    let json = serde_json::to_string(&prj).unwrap();
    assert!(json.contains(WARN_MOVED) && !json.contains("\"warn_moved\""));
}

#[test]
fn a_level_file_with_a_byte_order_mark_is_read() {
    let (read, notes) = parse("\u{feff}{ \"project.warn_moved\": \"true\" }", SettingLevel::User).unwrap();
    assert_eq!((read, notes), (values(&[(WARN_MOVED, "true")]), Vec::new()));
}

#[test]
fn the_full_key_wins_over_the_short_name_with_a_note() {
    // The short name sorts after the full key, so the order of the file must not decide.
    let (read, notes) = parse(r#"{ "warn_moved": true, "project.warn_moved": "false" }"#, SettingLevel::User).unwrap();
    assert_eq!(read, values(&[(WARN_MOVED, "false")]));
    assert_eq!(notes.len(), 1);
}

#[test]
fn the_start_settings_are_read_from_a_level_file() {
    let (read, notes) = parse(r#"{ "reopen_last_project": true, "project.reopen_last_page": "yes" }"#, SettingLevel::User).unwrap();
    assert_eq!(read, values(&[(REOPEN_PAGE, "true"), (REOPEN_PROJECT, "true")]));
    assert!(notes.is_empty(), "{notes:?}");
    let user = Levels { user: read, ..Default::default() };
    with_levels(user, || {
        assert_eq!(outer(REOPEN_PROJECT), Some(("true".to_string(), SettingLevel::User)));
        assert_eq!(outer(REOPEN_PAGE).map(|v| v.1), Some(SettingLevel::User));
    });
    assert_eq!(parse(r#"{ "reopen_last_page": "maybe" }"#, SettingLevel::User).unwrap().1.len(), 1);
}

#[test]
fn the_start_settings_are_refused_at_the_project_level() {
    let mut prj = Project::default();
    for key in [REOPEN_PROJECT, "reopen_last_page"] {
        let e = set(&mut prj, key, "true").unwrap_err();
        assert!(e.contains("set_setting_level") && e.contains("settings dialog"), "{e}");
    }
    // The Properties pane, key pickers and placeholders do not offer them for the project.
    let keys = crate::properties::keys_of(&prj, &Object::Project, false, false);
    assert!(!keys.iter().any(|(k, _)| machine_only(k)), "machine-only keys listed");
    assert!(keys.iter().any(|(k, _)| k == WARN_MOVED), "the other settings stay");
    // Removing is no value either way; the project lists none of them.
    assert!(reset(&mut prj, REOPEN_PROJECT).is_ok());
    assert!(!project_values(&prj).contains_key(REOPEN_PROJECT));
    // Only the levels of this computer give them a value.
    let user = Levels { user: values(&[(REOPEN_PROJECT, "true")]), ..Default::default() };
    with_levels(user, || {
        assert_eq!(resolve(&prj, REOPEN_PROJECT), ("true".to_string(), SettingLevel::User));
        assert!(machine_only(REOPEN_PAGE) && machine_only(REOPEN_DIALOGS) && !machine_only(WARN_MOVED));
    });
}

#[test]
fn the_environment_of_the_user_resolves_from_the_levels_of_this_computer() {
    assert_eq!((handle_size(), key_point_radius(), key_point_time()), (7.0, 10.0, 0.0));
    assert_eq!(color(SELECTION_COLOR), None);
    assert!(axis_triad());
    let levels = Levels { company: values(&[(SELECTION_COLOR, "#102030")]), ..user(&[(HANDLE_SIZE, "12"), (KEY_POINT_RADIUS, "20"), (KEY_POINT_TIME, "1500"), (HIGHLIGHT_COLOR, "#A0b0C0"), (HIDE_AXIS_TRIAD, "true")]) };
    with_levels(levels, || {
        assert_eq!((handle_size(), key_point_radius(), key_point_time()), (12.0, 20.0, 1.5));
        assert_eq!(color(SELECTION_COLOR), Some([0x10, 0x20, 0x30]), "a company colour");
        assert_eq!(color(HIGHLIGHT_COLOR), Some([0xa0, 0xb0, 0xc0]));
        assert_eq!(color(NEW_OBJECT_COLOR), None);
        assert!(!axis_triad());
    });
    // A value stored out of range by hand is kept within it.
    with_levels(user(&[(HANDLE_SIZE, "500")]), || assert_eq!(handle_size(), 30.0));
}

#[test]
fn the_environment_takes_colours_and_numbers_in_range_and_no_project_value() {
    let mut values = Values::new();
    assert_eq!(set_in(&mut values, "selection_color", "#ff8000"), Ok(SELECTION_COLOR));
    assert!(set_in(&mut values, SELECTION_COLOR, "orange").is_err());
    assert!(set_in(&mut values, HIGHLIGHT_COLOR, "#12345").is_err());
    assert!(set_in(&mut values, HANDLE_SIZE, "2").is_err());
    assert!(set_in(&mut values, KEY_POINT_TIME, "10000").is_ok());
    assert_eq!(color_text([255, 128, 0]), "#ff8000");
    assert_eq!(parse_color(&color_text([1, 2, 3])), Some([1, 2, 3]));
    let (read, notes) = parse(r#"{"project.new_object_color":"blue","project.handle_size":2}"#, SettingLevel::User).unwrap();
    assert_eq!(read.get(HANDLE_SIZE).map(String::as_str), Some("3"));
    assert!(!read.contains_key(NEW_OBJECT_COLOR));
    assert_eq!(notes.len(), 2, "{notes:?}");
    let mut prj = Project::default();
    for key in ENVIRONMENT {
        assert!(machine_only(key), "{key}");
        let valid = if COLORS.contains(&key) { "#000000" } else if key == HIDE_AXIS_TRIAD { "true" } else { "10" };
        assert!(set_in(&mut Values::new(), key, valid).is_ok(), "{key}");
        assert!(set(&mut prj, key, valid).is_err(), "{key} is refused for the project");
    }
}

#[test]
fn the_paths_the_category_tree_and_the_backup_resolve_from_the_levels_of_this_computer() {
    assert_eq!((folder(PROJECTS_FOLDER), part_categories(), auto_backup()), (None, String::new(), false));
    let levels = Levels { company: values(&[(LIBRARIES_FOLDER, "//server/libraries")]), ..user(&[(PROJECTS_FOLDER, " C:/Projects "), (TEMPLATES_FOLDER, " "), (PART_CATEGORIES, "Mechanics;Relays"), (AUTO_BACKUP, "true")]) };
    with_levels(levels, || {
        assert_eq!(folder(PROJECTS_FOLDER).as_deref(), Some("C:/Projects"));
        assert_eq!(folder(TEMPLATES_FOLDER), None, "a blank folder is none");
        assert_eq!(folder(LIBRARIES_FOLDER).as_deref(), Some("//server/libraries"), "a company folder");
        assert_eq!(part_categories(), "Mechanics;Relays");
        assert!(auto_backup());
    });
    let mut prj = Project::default();
    for key in PATHS {
        assert!(machine_only(key), "{key}");
        let valid = if key == AUTO_BACKUP { "true" } else { "x" };
        assert!(set_in(&mut Values::new(), key, valid).is_ok(), "{key}");
        assert!(set(&mut prj, key, valid).is_err(), "{key} is refused for the project");
    }
    assert_eq!(set_in(&mut Values::new(), "part_categories", "Mechanics"), Ok(PART_CATEGORIES));
}

#[test]
fn the_import_of_3d_data_resolves_from_the_levels_of_this_computer_and_takes_its_choices() {
    use openecraft_parts::import3d::{Bodies, ImportOptions, ModelUnit, Tessellation, UpAxis};
    assert_eq!(import_options(), ImportOptions::default());
    let levels = Levels { company: values(&[(IMPORT_UNIT, "in")]), ..user(&[(IMPORT_TESSELLATION, "fine"), (IMPORT_BODIES, "largest"), (IMPORT_UP_AXIS, "y")]) };
    let options = with_levels(levels, import_options);
    assert_eq!(options, ImportOptions { tessellation: Tessellation::Fine, unit: ModelUnit::Inch, bodies: Bodies::Largest, up: UpAxis::Y });
    let mut prj = Project::default();
    for key in IMPORT {
        assert!(machine_only(key), "{key}");
        assert!(set(&mut prj, key, def(key).unwrap().choices[0].as_str()).is_err(), "{key} is refused for the project");
    }
    assert_eq!(set_in(&mut Values::new(), "import_tessellation", "FINE"), Ok(IMPORT_TESSELLATION));
    assert!(set_in(&mut Values::new(), IMPORT_UNIT, "ft").is_err(), "a unit that is no choice");
}
