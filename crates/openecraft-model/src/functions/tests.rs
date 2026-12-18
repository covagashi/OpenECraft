use super::*;

#[test]
fn every_library_symbol_has_a_definition() {
    let prj = Project::default();
    for sym in symbols::library() {
        let d = default_for_symbol(&prj, sym.key);
        assert!(!d.title().is_empty());
        // Symbols of a known function kind get a definition of that kind.
        if let Some(kind) = crate::parts::kind_of_symbol(sym.key) {
            assert_eq!(d.kind, kind, "{}", sym.key);
        }
    }
    assert_eq!(default_for_symbol(&prj, "pot_l1").key, "fn.potential");
    assert_eq!(default_for_symbol(&prj, "box2").key, "fn.black_box");
    assert_eq!(default_for_symbol(&prj, "no-such-symbol").key, "fn.generic");
}

#[test]
fn builtin_definitions_are_consistent() {
    let mut keys = std::collections::HashSet::new();
    for d in builtin() {
        assert!(keys.insert(d.key.as_str()), "duplicate {}", d.key);
        assert!(d.symbol.is_empty() || crate::symbols::builtin(&d.symbol).is_some(), "{}", d.key);
    }
    for c in FnCategory::ALL {
        assert!(!c.title().is_empty());
        assert!(!c.groups().is_empty());
    }
}

#[test]
fn project_definitions_are_assigned_to_symbols() {
    let mut prj = Project::default();
    prj.pages[0].symbols.push(SymbolInst { id: 7, sym: "coil".into(), tag: "-K1".into(), pins: vec!["A1".into(), "A2".into()], ..Default::default() });
    let mut d = derive(&prj, builtin_def("fn.coil").unwrap());
    assert_eq!(d.key, "user.coil");
    d.name = "Coupling relay 24 V".into();
    d.pins = "X1 X2".into();
    d.scheme = "Part data".into();
    d.defaults.insert("device.coil_voltage".into(), "24".into());
    define(&mut prj, d.clone()).unwrap();
    assert_eq!(derive(&prj, &d).key, "user.coil_2");
    assert!(define(&mut prj, FunctionDef { key: "fn.coil".into(), ..d.clone() }).is_err());
    assert!(define(&mut prj, FunctionDef { symbol: "nope".into(), ..d.clone() }).is_err());
    let mut bad = d.clone();
    bad.defaults.insert("no.such".into(), "1".into());
    assert!(define(&mut prj, bad).is_err());

    assign(&mut prj, 7, "user.coil").unwrap();
    let s = &prj.pages[0].symbols[0];
    assert_eq!(s.function_def, "user.coil");
    assert_eq!(s.pins, vec!["X1", "X2"]);
    assert_eq!(s.scheme, "Part data");
    assert_eq!(s.props.len(), 3);
    assert_eq!(of_symbol(&prj, s).unwrap().title(), "Coupling relay 24 V");
    assert!(fitting(&prj, s).iter().any(|f| f.key == "fn.timer_on"));
    assert!(!fitting(&prj, s).iter().any(|f| f.key == "fn.motor3"));
    assert_eq!(usage(&prj)["user.coil"], 1);

    // The symbol's own built-in definition is stored as none.
    assign(&mut prj, 7, "fn.coil").unwrap();
    assert!(prj.pages[0].symbols[0].function_def.is_empty());
    assign(&mut prj, 7, "user.coil").unwrap();
    assert_eq!(remove(&mut prj, "user.coil"), 1);
    assert_eq!(of_symbol(&prj, &prj.pages[0].symbols[0]).unwrap().key, "fn.coil");
    assert!(assign(&mut prj, 7, "user.coil").is_err());
    assert!(assign(&mut prj, 99, "fn.coil").is_err());
}

#[test]
fn a_user_symbol_can_take_every_device_function() {
    let mut prj = Project::default();
    let fuse = crate::symlib::from_def(&prj.symbol("fuse").unwrap(), &prj.symbols);
    let contact = crate::symlib::from_def(&prj.symbol("no").unwrap(), &prj.symbols);
    let (fuse_key, contact_key) = (fuse.key.clone(), contact.key.clone());
    prj.symbols.extend([fuse, contact]);
    prj.pages[0].symbols.push(SymbolInst { id: 7, sym: fuse_key.clone(), tag: "-F1".into(), ..Default::default() });
    prj.pages[0].symbols.push(SymbolInst { id: 8, sym: contact_key, tag: "-K1".into(), ..Default::default() });
    let keys = |prj: &Project, i: usize| fitting(prj, &prj.pages[0].symbols[i]).into_iter().map(|d| d.key.clone()).collect::<Vec<_>>();

    // A copy of the fuse has no known kind: every device function, no connection point.
    assert_eq!(default_for_symbol(&prj, &fuse_key).key, "fn.generic");
    let device = keys(&prj, 0);
    for key in ["fn.generic", "fn.fuse", "fn.main_switch", "fn.coil", "fn.motor3", "fn.no", "fn.plc_card"] {
        assert!(device.contains(&key.to_string()), "{key}");
    }
    for key in ["fn.terminal", "fn.plug_pair", "fn.plc_di", "fn.potential"] {
        assert!(!device.contains(&key.to_string()), "{key}");
    }
    // A contact symbol of its own takes the contacts.
    let contacts = keys(&prj, 1);
    assert!(contacts.contains(&"fn.no".to_string()) && contacts.contains(&"fn.main3".to_string()));
    assert!(!contacts.contains(&"fn.fuse".to_string()));

    // Project definitions go by their kind, whatever category they are filed under.
    let def = |key: &str, category: FnCategory, kind: FnKind| FunctionDef { key: key.into(), name: key.into(), category, kind, ..Default::default() };
    define(&mut prj, def("user.strip", FnCategory::General, FnKind::Terminal)).unwrap();
    define(&mut prj, def("user.pin", FnCategory::General, FnKind::PlugPin)).unwrap();
    define(&mut prj, def("user.aux", FnCategory::Relays, FnKind::No)).unwrap();
    let device = keys(&prj, 0);
    assert!(!device.contains(&"user.strip".to_string()) && !device.contains(&"user.pin".to_string()));
    assert!(device.contains(&"user.aux".to_string()));
    assert!(keys(&prj, 1).contains(&"user.aux".to_string()));

    assign(&mut prj, 7, "fn.fuse").unwrap();
    assert_eq!(of_symbol(&prj, &prj.pages[0].symbols[0]).unwrap().kind, FnKind::Fuse);
    // A built-in symbol of a known kind keeps its own list.
    prj.pages[0].symbols[0].sym = "fuse".into();
    assert!(!keys(&prj, 0).contains(&"fn.coil".to_string()));
}

#[test]
fn semiconductor_definitions_are_not_passive_components() {
    let category = |key: &str| builtin_def(key).unwrap().category;
    for key in ["fn.diode", "fn.led", "fn.zener_diode", "fn.photodiode", "fn.transistor", "fn.thyristor", "fn.optocoupler", "fn.bridge_rectifier"] {
        assert_eq!(category(key), FnCategory::Semiconductors, "{key}");
    }
    for key in ["fn.resistor", "fn.capacitor", "fn.inductor", "fn.varistor", "fn.ntc"] {
        assert_eq!(category(key), FnCategory::Passive, "{key}");
    }
}

#[test]
fn a_function_default_at_a_level_the_property_does_not_allow_is_refused() {
    let mut prj = Project::default();
    let d = crate::properties::PropDef { key: "custom.zone".into(), name: "Zone".into(), class: crate::properties::ObjectClass::Device, override_levels: vec!["object".into()], ..Default::default() };
    crate::properties::define(&mut prj, d).unwrap();
    let mut f = derive(&prj, builtin_def("fn.motor3").unwrap());
    f.defaults.insert("custom.zone".into(), "B".into());
    assert!(define(&mut prj, f.clone()).is_err());
    f.defaults.clear();
    define(&mut prj, f).unwrap();
    let mut lib = prj.property_db.clone();
    lib.functions[0].defaults.insert("custom.zone".into(), "B".into());
    crate::properties::merge_library(&mut prj, lib);
    assert!(prj.property_db.functions[0].defaults.is_empty());
}

#[test]
fn a_direct_energy_meter_declares_the_pairs_the_current_passes_a_transformer_operated_one_none() {
    let prj = Project::default();
    let direct = default_for_symbol(&prj, "kwh3");
    assert_eq!(direct.key, "fn.energy_meter");
    let pairs: Vec<(&str, &str)> = direct.through_pairs("kwh3").collect();
    assert_eq!(pairs, [("1", "2"), ("3", "4"), ("5", "6"), ("N", "N'")]);
    let pins: Vec<&str> = crate::symbols::builtin("kwh3").unwrap().pins.iter().map(|p| p.label).collect();
    assert!(pairs.iter().all(|(a, b)| pins.contains(a) && pins.contains(b)), "{pins:?}");
    let ct = default_for_symbol(&prj, "kwh3_ct");
    assert_eq!((ct.key.as_str(), ct.kind, ct.through_effective().0), ("fn.energy_meter_ct", FnKind::Meter, ""));
    // The other built-in definitions declare none of their own: placed on a symbol, they take
    // those of its built-in definition, a measuring instrument on a kwh3 too (#644).
    assert_eq!(ct.through.as_deref(), Some(""));
    assert!(builtin().iter().filter(|d| !d.key.starts_with("fn.energy_meter")).all(|d| d.through.is_none() && (d.through_effective().0.is_empty() || !passes_through(d.kind))));
    let meter = builtin_def("fn.meter").unwrap();
    assert_eq!((meter.through_pairs("kwh3").count(), meter.through_effective()), (4, ("", true)));
    assert_eq!(ct.through_pairs("kwh3").count(), 0);
    // The two-pin IEC watt-hour meter is a direct one too: of its pairs those it has, 1 to 2;
    // the single-line meter has no designations to name.
    assert_eq!((builtin_through("wh_meter"), builtin_through("sl_meter")), ("1:2", ""));
    assert_eq!(default_for_symbol(&prj, "wh_meter").key, "fn.energy_meter");
}

#[test]
fn definitions_stored_before_the_pairs_load_without_them() {
    // A project definition of an older file: no `through`.
    let old = r#"{"key":"user.meter","name":"Meter","category":"Measuring","kind":"Meter","letter":"P","symbol":"kwh3"}"#;
    let d: FunctionDef = serde_json::from_str(old).unwrap();
    assert_eq!((d.key.as_str(), d.through.as_deref()), ("user.meter", None));
    assert!(!serde_json::to_string(&d).unwrap().contains("through"), "an empty value is not written");
    // A project of an older file: the built-in definitions are not stored, a meter gets the pairs.
    let mut prj = Project::default();
    prj.pages[0].symbols.push(SymbolInst { id: 7, sym: "kwh3".into(), tag: "-P1".into(), ..Default::default() });
    let text = serde_json::to_string(&prj).unwrap();
    assert!(!text.contains("through"));
    let loaded: Project = serde_json::from_str(&text).unwrap();
    assert_eq!(of_symbol(&loaded, &loaded.pages[0].symbols[0]).unwrap().through_effective().0, "1:2 3:4 5:6 N:N'");
    // A definition derived from the meter before the pairs: on a kwh3 those of the built-in one.
    let pairs: Vec<(&str, &str)> = d.through_pairs("kwh3").collect();
    assert_eq!(pairs, [("1", "2"), ("3", "4"), ("5", "6"), ("N", "N'")]);
    assert_eq!(d.through_pairs("kwh3_ct").count(), 0);
    // Cleared: none.
    assert_eq!(FunctionDef { through: Some(String::new()), ..d.clone() }.through_pairs("kwh3").count(), 0);
    // Without a symbol of its own: shown as inherited, the pairs of the symbol it is placed on apply.
    let bare = FunctionDef { symbol: String::new(), ..d };
    assert_eq!((bare.through_pairs("kwh3").count(), bare.through_effective()), (4, ("", true)));
}

#[test]
fn copies_keep_the_pairs_of_their_base_and_follow_a_new_symbol_with_built_in_ones() {
    let prj = Project::default();
    // A copy of a definition without pairs of its own inherits them as the original does.
    let copy = derive(&prj, builtin_def("fn.meter").unwrap());
    assert_eq!((copy.through.as_deref(), copy.through_pairs("kwh3").count()), (None, 4));
    // Inherited pairs stay inherited when its symbol or connection points change.
    let mut moved = FunctionDef { pins: "1 2".into(), ..copy.clone() };
    follow_through(&copy, &mut moved);
    assert_eq!((moved.through.as_deref(), moved.through_pairs("kwh3").count()), (None, 4));
    // Pairs of the built-in definition of its symbol follow another symbol, fitted to it.
    let direct = derive(&prj, builtin_def("fn.energy_meter").unwrap());
    assert_eq!(direct.through.as_deref(), Some("1:2 3:4 5:6 N:N'"));
    let mut wh = FunctionDef { symbol: "wh_meter".into(), ..direct.clone() };
    follow_through(&direct, &mut wh);
    assert_eq!(wh.through.as_deref(), Some("1:2"));
    let mut own = FunctionDef { through: Some("1:2".into()), ..direct.clone() };
    let base = own.clone();
    own.symbol = "kwh3_ct".into();
    follow_through(&base, &mut own);
    assert_eq!(own.through.as_deref(), Some("1:2"));
    // None declared on a symbol without built-in pairs stays none on a meter symbol.
    let none = FunctionDef { symbol: "ammeter".into(), through: Some(String::new()), ..derive(&prj, builtin_def("fn.meter").unwrap()) };
    let mut on_kwh3 = FunctionDef { symbol: "kwh3".into(), ..none.clone() };
    follow_through(&none, &mut on_kwh3);
    assert_eq!(on_kwh3.through.as_deref(), Some(""));
}

#[test]
fn stored_pairs_that_no_longer_fit_are_kept_by_define_and_derive() {
    let mut prj = Project::default();
    let d = FunctionDef { pins: "L1 L1' N N'".into(), ..derive(&prj, builtin_def("fn.energy_meter").unwrap()) };
    define(&mut prj, d.clone()).unwrap();
    assert_eq!(get(&prj, &d.key).unwrap().through.as_deref(), Some("1:2 3:4 5:6 N:N'"));
    let copy = derive(&prj, get(&prj, &d.key).unwrap());
    define(&mut prj, copy.clone()).unwrap();
    assert_eq!(get(&prj, &copy.key).unwrap().through.as_deref(), Some("1:2 3:4 5:6 N:N'"));
    let e = refit_through(&copy, &through_points(&prj, &copy)).unwrap_err();
    assert!(e.contains("passes through") && e.contains('1'), "{e}");
}

#[test]
fn pairs_that_are_not_written_as_two_designations_are_refused() {
    let mut prj = Project::default();
    let d = derive(&prj, builtin_def("fn.energy_meter").unwrap());
    let points = through_points(&prj, &d);
    for bad in ["1-2", "1:2 3", ":2", "1:", "1:2:3", "1:2, 3"] {
        assert!(check_through(bad, &points).is_err(), "{bad}");
    }
    // Connection points the symbol does not have, a pair of one point, a point in two pairs.
    let unknown = check_through("1:2 7:8", &points).unwrap_err();
    assert!(unknown.contains('7'), "{unknown}");
    assert!(check_through("1:1", &points).unwrap_err().contains("itself"));
    assert!(check_through("1:2 2:3", &points).unwrap_err().contains("more than one pair"));
    define(&mut prj, FunctionDef { through: Some(" 1:2,N:N' ; 3:4 ".into()), ..d.clone() }).unwrap();
    assert_eq!(get(&prj, &d.key).unwrap().through_effective().0, "1:2 N:N' 3:4");
    define(&mut prj, FunctionDef { through: Some(String::new()), ..d.clone() }).unwrap();
    assert_eq!(get(&prj, &d.key).unwrap().through.as_deref(), Some(""));
}

#[test]
fn pairs_are_read_split_by_blanks_commas_and_semicolons() {
    let points: Vec<String> = ["1", "2", "3", "4", "5", "6", "N", "N'"].map(String::from).to_vec();
    assert_eq!(check_through("1:2, 3:4;5:6  N:N'", &points).as_deref(), Ok("1:2 3:4 5:6 N:N'"));
    assert_eq!(check_through("  ", &[]).as_deref(), Ok(""));
    for bad in ["1:2:3", "1", "1:", ":2", "1:2 x"] {
        assert!(check_through(bad, &points).is_err(), "{bad}");
    }
    // A definition with designations of its own: the pairs name those.
    let prj = Project::default();
    let own = FunctionDef { pins: "L1 L1' N N'".into(), ..derive(&prj, builtin_def("fn.energy_meter").unwrap()) };
    assert_eq!(through_points(&prj, &own), ["L1", "L1'", "N", "N'"]);
    assert!(check_through("L1:L1' N:N'", &through_points(&prj, &own)).is_ok() && check_through("1:2", &through_points(&prj, &own)).is_err());
}

#[test]
fn imported_pairs_are_normalised_and_invalid_ones_kept_as_written() {
    let mut prj = Project::default();
    let d = derive(&prj, builtin_def("fn.energy_meter").unwrap());
    let mut lib = crate::properties::Library::default();
    lib.functions.push(FunctionDef { through: Some("1:2,N:N'".into()), ..d.clone() });
    lib.functions.push(FunctionDef { key: "user.bad".into(), through: Some("1:9".into()), ..d.clone() });
    crate::properties::merge_library(&mut prj, lib);
    assert_eq!(get(&prj, &d.key).unwrap().through.as_deref(), Some("1:2 N:N'"));
    // Invalid pairs stay as written, where the pane marks them; the point that is missing joins nothing.
    let bad = get(&prj, "user.bad").unwrap();
    assert_eq!(bad.through.as_deref(), Some("1:9"));
    assert!(refit_through(bad, &through_points(&prj, bad)).is_err());
}

#[test]
fn the_current_follows_the_pairs_of_meters_and_generic_functions_only() {
    let mut prj = Project::default();
    let breaker = derive(&prj, builtin_def("fn.cb3").unwrap());
    // Pairs of a kind that does not pass the current (its kind changed) stay, unused, and
    // apply again when the kind passes it again.
    let heater = FunctionDef { kind: FnKind::Heater, ..derive(&prj, builtin_def("fn.energy_meter").unwrap()) };
    define(&mut prj, heater.clone()).unwrap();
    let stored = get(&prj, &heater.key).unwrap();
    assert_eq!((stored.through.as_deref(), stored.through_effective(), stored.through_pairs("kwh3").count()), (Some("1:2 3:4 5:6 N:N'"), ("", false), 0));
    let back = FunctionDef { kind: FnKind::Meter, ..stored.clone() };
    assert_eq!(back.through_pairs("kwh3").count(), 4);
    // Those of a breaker are its poles: the potential follows them, the calculations do not.
    assert_eq!((breaker.through_pairs("cb3").count(), breaker.through_effective()), (3, ("1:2 3:4 5:6", true)));
    let own = FunctionDef { through: Some("1:2".into()), ..breaker };
    assert_eq!((own.through_pairs("cb3").count(), own.through_effective()), (1, ("1:2", false)));
    let key = own.key.clone();
    define(&mut prj, own).unwrap();
    let pins = ["1", "3", "5", "2", "4", "6"].map(String::from).to_vec();
    let s = SymbolInst { id: 7, sym: "cb3".into(), tag: "-Q1".into(), function_def: key, pins, ..Default::default() };
    let d = of_symbol(&prj, &s).unwrap();
    let partners = |of: &dyn Fn(usize) -> Option<usize>| (0..6).filter(|&i| of(i).is_some()).count();
    assert_eq!((partners(&|i| pair_partner(&prj, &s, d, i)), partners(&|i| declared_partner(&prj, &s, i))), (2, 0));
    assert!(passes_through(FnKind::Meter) && passes_through(FnKind::Generic) && !passes_through(FnKind::Heater));
}

#[test]
fn unlabelled_connection_points_take_no_pairs_until_the_definition_names_them() {
    let prj = Project::default();
    let d = derive(&prj, default_for_symbol(&prj, "sl_meter"));
    assert_eq!((d.key.as_str(), d.symbol.as_str()), ("user.energy_meter", "kwh3"));
    let d = FunctionDef { symbol: "sl_meter".into(), ..d };
    assert!(through_points(&prj, &d).is_empty());
    assert!(check_through("1:2", &through_points(&prj, &d)).unwrap_err().contains("connection point 1"));
    let named = FunctionDef { pins: "1 2".into(), ..d };
    assert_eq!(check_through("1:2", &through_points(&prj, &named)).as_deref(), Ok("1:2"));
}

#[test]
fn the_symbols_of_protective_devices_have_the_pole_pairs_of_their_definition() {
    let prj = Project::default();
    for sym in symbols::library().iter().filter(|s| s.category != symbols::Category::SingleLine) {
        let d = default_for_symbol(&prj, sym.key);
        if !passes_potential_by_default(d.kind) || passes_through(d.kind) || d.kind == FnKind::CurrentTransformer {
            continue;
        }
        let paired: Vec<&str> = d.through_pairs(sym.key).flat_map(|(a, b)| [a, b]).collect();
        assert!(sym.pins.iter().all(|p| paired.contains(&p.label)), "{}: {paired:?}", sym.key);
    }
    assert_eq!(builtin_def("fn.rcd").unwrap().through_effective(), ("1:2 3:4 5:6 N:N'", true));
    assert_eq!(builtin_def("fn.coil").unwrap().through_effective(), ("", false));
}
