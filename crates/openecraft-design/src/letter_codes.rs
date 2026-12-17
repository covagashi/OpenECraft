//! Letter codes of device tags (IEC 81346-2): the letters of `-K1`, `-QA1` say what
//! the device is for. Devices are sorted into object classes ([`CLASSES`], and the
//! classes a scheme adds) by the class set for them, the symbol of their main function
//! or the product group of their part ([`device_classes`]); a scheme ([`LetterScheme`])
//! gives the code of every class. The project's scheme gives new devices their letters, the check compares
//! the tags with it and [`convert`] renames the devices of a project into another one.
//!
//! Built in are the main classes and the subclasses of IEC 81346-2:2009, the classes
//! of IEC 81346-2:2019 and the letters of DIN 40719-2 / IEC 61346-2 before them;
//! plugins add schemes of their own (`Registry::letter_schemes`).

use crate::issue::{Issue, Severity};
use crate::model::{Project, SymbolInst};
use crate::parts::FnKind;
use crate::structure::{letters_of, Dt};
use crate::symbols::{Category, ContactKind, Func, SymbolDef};
use openecraft_i18n::{tr, tr_const, tr_fmt};
use std::collections::{BTreeMap, BTreeSet};

pub use crate::model::structure::LetterScheme;

/// An object class: key, title, its codes in the four built-in schemes (IEC 81346-2:2009
/// one letter, two letters, IEC 81346-2:2019, DIN 40719-2); further accepted codes after `|`.
type Row = (&'static str, &'static str, &'static str, &'static str, &'static str, &'static str);

pub static CLASSES: &[Row] = &[
    ("relay", tr_const!("Relay, time relay, counter"), "K", "KF", "KF", "K"),
    ("contactor", tr_const!("Contactor"), "Q", "QA", "QA", "K"),
    ("circuit_breaker", tr_const!("Circuit breaker"), "Q|F", "QA|FC", "QA|FC", "Q|F"),
    ("miniature_circuit_breaker", tr_const!("Miniature circuit breaker"), "F|Q", "FC|QA", "FC|QA", "F|Q"),
    ("motor_protection", tr_const!("Motor protection switch"), "Q|F", "QA|FC", "QA|FC", "Q|F"),
    ("overload_relay", tr_const!("Overload relay"), "F", "FC", "FC", "F"),
    ("fuse", tr_const!("Fuse"), "F", "FC", "FC", "F"),
    ("residual_current_device", tr_const!("Residual current device"), "F", "FB", "FB", "F"),
    ("surge_protection", tr_const!("Surge protective device"), "F|R", "FA|RA", "FA|RA", "F|R"),
    ("disconnector", tr_const!("Disconnector, main switch"), "Q", "QB", "QB", "Q"),
    ("soft_starter", tr_const!("Soft starter"), "Q|T", "QA|TA", "QA|TA", "Q|U|A"),
    ("semiconductor_switch", tr_const!("Thyristor, triac, transistor"), "Q|K", "QA|KF", "QA|KF", "V"),
    ("diode", tr_const!("Diode"), "R|F", "RA|FA", "RA|FA", "V"),
    ("optocoupler", tr_const!("Optocoupler"), "K|T", "KF|TF", "KF|TF", "V|U"),
    ("manual_switch", tr_const!("Push button, switch"), "S", "SF", "SJ|SF|SG|SH|SK", "S"),
    ("position_switch", tr_const!("Position switch, proximity sensor"), "B", "BG", "BG", "S|B"),
    ("temperature_sensor", tr_const!("Temperature sensor"), "B", "BT", "BT", "B|S"),
    ("pressure_sensor", tr_const!("Pressure sensor"), "B", "BP", "BP", "B|S"),
    ("level_sensor", tr_const!("Level sensor"), "B", "BL", "BL", "B|S"),
    ("flow_sensor", tr_const!("Flow sensor"), "B", "BF", "BF", "B|S"),
    ("sensor", tr_const!("Sensor, measuring transducer"), "B", "B", "B", "B"),
    ("smoke_detector", tr_const!("Smoke detector"), "B", "BF|BQ|BR", "BQ|BR", "B"),
    ("signal_lamp", tr_const!("Signal lamp"), "P", "PF", "PF", "H"),
    ("acoustic_signal", tr_const!("Horn, buzzer, bell"), "P", "PJ", "PJ", "H"),
    ("meter", tr_const!("Meter"), "P", "PG", "PG", "P"),
    ("motor", tr_const!("Motor"), "M", "MA", "MA", "M"),
    ("linear_motor", tr_const!("Linear motor"), "M", "MA", "MB", "M"),
    ("fan", tr_const!("Fan"), "G|M", "GQ|MA", "GQ|MA", "M"),
    ("solenoid", tr_const!("Solenoid"), "M", "MB", "MB", "Y"),
    ("brake", tr_const!("Brake"), "Q|R", "QL|RL", "RL|QL", "Y"),
    ("clutch", tr_const!("Clutch"), "Q", "Q", "XP|Q", "Y"),
    ("valve", tr_const!("Valve, solenoid valve"), "Q", "QM", "QM", "Y"),
    ("transformer", tr_const!("Transformer"), "T", "TA", "TA", "T"),
    ("current_transformer", tr_const!("Current transformer"), "T|B", "TA|BE", "BC|TA", "T"),
    ("power_supply", tr_const!("Power supply unit"), "T|G", "TB|TA", "TC|TB", "G|T"),
    ("converter", tr_const!("Inverter, DC/DC converter, charge controller"), "T", "TB|TA", "TB|TA", "U|T"),
    ("frequency_converter", tr_const!("Frequency converter"), "T", "TA|TB", "TA|TB", "U|T"),
    ("rectifier", tr_const!("Rectifier"), "T", "TB", "TB", "V|T"),
    ("battery", tr_const!("Battery"), "G|C", "GB|CC", "GB|CC", "G"),
    ("pv_generator", tr_const!("PV generator"), "G", "GC", "GC", "G"),
    ("capacitor", tr_const!("Capacitor"), "C", "CA", "CA", "C"),
    ("inductor", tr_const!("Inductor, choke"), "R|C", "RA|CB", "RA|CB", "L"),
    ("resistor", tr_const!("Resistor"), "R", "RA", "RA", "R"),
    ("heater", tr_const!("Heater"), "E", "EB", "EB", "E"),
    ("luminaire", tr_const!("Luminaire"), "E", "EA", "EA", "E"),
    ("terminal", tr_const!("Terminal strip"), "X", "XD", "XD", "X"),
    ("plug", tr_const!("Plug, socket outlet"), "X", "XD", "XD", "X"),
    ("signal_outlet", tr_const!("Data or antenna outlet"), "X", "XF|XG", "XG|XF", "X"),
    ("plc", tr_const!("PLC"), "K|A", "KF|A", "KE|KF|A", "A|K"),
    ("cable", tr_const!("Cable"), "W", "WD|WG", "WD|WG", "W"),
];

/// The built-in schemes: name, title, description, column of [`CLASSES`], one letter.
pub static BUILTIN: &[(&str, &str, &str, usize, bool)] = &[
    (
        "iec_81346_2009",
        tr_const!("IEC 81346-2:2009, one letter"),
        tr_const!("Main classes of the edition of 2009, as most schematics use them: -K1 relay, -Q1 contactor, -S1 push button"),
        0,
        true,
    ),
    (
        "iec_81346_2009_two_letters",
        tr_const!("IEC 81346-2:2009, two letters"),
        tr_const!("Subclasses of the edition of 2009: -KF1 relay, -QA1 contactor, -SF1 push button"),
        1,
        false,
    ),
    (
        "iec_81346_2019",
        tr_const!("IEC 81346-2:2019"),
        tr_const!("Classes of the edition of 2019 after the inherent function: -KF1 relay, -QA1 contactor, -SJ1 push button"),
        2,
        false,
    ),
    (
        "din_40719",
        tr_const!("DIN 40719-2 / IEC 61346-2 (older schematics)"),
        tr_const!("Letters before IEC 81346: -K1 relay and contactor, -H1 signal lamp, -V1 diode, -Y1 solenoid valve"),
        3,
        true,
    ),
];

/// The symbols of each class (built-in symbol keys).
pub static SYMBOLS: &[(&str, &[&str])] = &[
    ("relay", &["coil", "coil_on", "coil_off", "coil_on_off", "coil_clock", "counter_preset", "counter_pulse", "counter_reset", "nfpa_coil", "nfpa_tr_coil", "relay_grid_protection", "temp_controller"]),
    ("contactor", &["sl_contactor"]),
    ("circuit_breaker", &["cb3", "cb4", "nfpa_cb1", "nfpa_cb3", "sl_cb", "coil_motor_operator"]),
    ("miniature_circuit_breaker", &["cb1", "cb2", "rcbo1n", "rcbo2", "rcbo3n", "rcbo4"]),
    ("motor_protection", &["mps3", "sl_mps"]),
    ("overload_relay", &["ol3", "sl_ol", "nfpa_ol"]),
    ("fuse", &["fuse", "fuse2", "fuse3", "nfpa_fuse", "sl_fuse"]),
    ("residual_current_device", &["rcd4"]),
    ("surge_protection", &["spd", "varistor"]),
    ("disconnector", &["disc3", "nfpa_disc3", "sl_disc", "sl_fuse_switch"]),
    ("soft_starter", &["softstarter"]),
    ("semiconductor_switch", &["thyristor", "triac", "nmos", "npn", "pnp"]),
    ("diode", &["diode", "zener"]),
    ("optocoupler", &["optocoupler"]),
    (
        "manual_switch",
        &[
            "pb_no", "pb_nc", "estop", "key_no", "sel", "sel_nc", "co_man", "co_inter", "nfpa_pb_no", "nfpa_pb_nc", "nfpa_estop", "nfpa_ss", "nfpa_foot_no", "inst_switch", "inst_switch2",
            "inst_switch_inter", "inst_switch_series", "inst_switch_blind", "inst_dimmer", "inst_push",
        ],
    ),
    ("position_switch", &["limit", "limit_nc", "prox", "nfpa_ls_no", "nfpa_ls_nc", "nfpa_prox_no", "photo_tx", "inst_contact", "inst_motion"]),
    ("temperature_sensor", &["temp_nc", "ptc", "nfpa_ts_no"]),
    ("pressure_sensor", &["pressure_no", "nfpa_ps_no"]),
    ("level_sensor", &["level_no", "nfpa_fs_no"]),
    ("flow_sensor", &["nfpa_flow_no"]),
    ("sensor", &["transmitter", "photodiode"]),
    ("smoke_detector", &["inst_smoke"]),
    ("signal_lamp", &["lamp", "lamp_flash", "lamp_trafo", "led", "nfpa_lamp", "beacon"]),
    ("acoustic_signal", &["horn", "buzzer", "siren", "nfpa_horn", "inst_bell"]),
    ("meter", &["ammeter", "voltmeter", "galvanometer", "wattmeter_rec", "watt_var_rec", "kwh3", "kwh3_ct", "sl_meter"]),
    (
        "motor",
        &["motor1", "motor1_2", "motor1_aux", "motor1_series", "motor3", "motor3_6", "motor3_series", "motor3_slip", "motor_dc", "motor_dc_shunt", "motor_ec", "nfpa_motor", "sl_motor", "actuator"],
    ),
    ("linear_motor", &["motor3_linear"]),
    ("fan", &["fan1", "fan3", "fan3_6", "inst_fan"]),
    ("solenoid", &["solenoid", "nfpa_sol"]),
    ("brake", &["brake"]),
    ("clutch", &["clutch"]),
    ("valve", &["valve"]),
    ("transformer", &["trafo", "trafo1_ct", "trafo1_screen", "trafo1_taps", "trafo1_var", "trafo3_bank", "trafo_3w", "nfpa_xfmr", "sl_trafo"]),
    ("current_transformer", &["ct"]),
    ("power_supply", &["psu"]),
    ("converter", &["psu_bidir", "psu_dcac", "psu_dcdc", "inverter_charger", "hybrid_inverter", "mppt", "sl_inverter"]),
    ("frequency_converter", &["vfd"]),
    ("rectifier", &["rect_b", "rect_bridge", "rect_c", "rect_d", "bridge_rect"]),
    ("battery", &["battery", "sl_battery"]),
    ("pv_generator", &["pv", "sl_pv"]),
    ("capacitor", &["cap", "cap_pol"]),
    ("inductor", &["inductor"]),
    ("resistor", &["res", "potentiometer", "ldr", "ntc"]),
    ("heater", &["heater", "heater3", "inst_heater"]),
    ("luminaire", &["luminaire", "inst_lamp", "inst_downlight", "inst_emergency", "inst_spot", "inst_wall_light", "inst_luminaire"]),
    ("terminal", &["term", "term_disc", "term_fuse", "term_n", "term_pe", "inst_junction", "inst_connection"]),
    (
        "plug",
        &["plug_f", "plug_m", "plug_pair", "socket", "socket3", "inst_socket", "inst_socket2", "inst_socket3", "inst_socket_cee", "inst_socket_ip44", "inst_socket_switched"],
    ),
    ("signal_outlet", &["inst_data", "inst_aerial"]),
    ("plc", &["plc_ai", "plc_ao", "plc_in", "plc_out", "plcbox_di8", "plcbox_do8"]),
];

/// The classes of parts by their product subgroup or group (the names of the parts
/// editor and of EPLAN), compared without case; groups that hold devices of several
/// classes (relays and contactors, signal devices) have none.
pub static PART_GROUPS: &[(&str, &str)] = &[
    ("Power contactor", "contactor"),
    ("Relay", "relay"),
    ("Timer relay", "relay"),
    ("Safety relay", "relay"),
    ("Motor protection switch", "motor_protection"),
    ("Circuit breaker", "circuit_breaker"),
    ("Residual current device", "residual_current_device"),
    ("Fuse", "fuse"),
    ("Overload relay", "overload_relay"),
    ("Main switch", "disconnector"),
    ("Surge protection", "surge_protection"),
    ("Pushbutton", "manual_switch"),
    ("Emergency stop", "manual_switch"),
    ("Selector switch", "manual_switch"),
    ("Key switch", "manual_switch"),
    ("Proximity sensor", "position_switch"),
    ("Position switch", "position_switch"),
    ("Pressure switch", "pressure_sensor"),
    ("Temperature switch", "temperature_sensor"),
    ("Level switch", "level_sensor"),
    ("Transmitter", "sensor"),
    ("Indicator lamp", "signal_lamp"),
    ("Horn", "acoustic_signal"),
    ("Ammeter", "meter"),
    ("Voltmeter", "meter"),
    ("Current transformer", "current_transformer"),
    ("Three-phase motor", "motor"),
    ("Single-phase motor", "motor"),
    ("Brake motor", "motor"),
    ("DC motor", "motor"),
    ("Frequency converter", "frequency_converter"),
    ("Soft starter", "soft_starter"),
    ("Power supply", "power_supply"),
    ("Control transformer", "transformer"),
    ("Battery", "battery"),
    ("DC-DC converter", "converter"),
    ("Inverter / charger", "converter"),
    ("Solar charge controller", "converter"),
    ("PV module", "pv_generator"),
    ("Socket outlet", "plug"),
    ("Enclosure heater", "heater"),
    ("Feed-through terminal", "terminal"),
    ("PE terminal", "terminal"),
    ("N terminal", "terminal"),
    ("Disconnect terminal", "terminal"),
    ("Fuse terminal", "terminal"),
    ("Plug connector", "plug"),
    ("Digital input module", "plc"),
    ("Digital output module", "plc"),
    ("Analog input module", "plc"),
    ("Analog output module", "plc"),
    ("CPU", "plc"),
    ("Bus coupler", "plc"),
    ("Solenoid valve", "valve"),
    ("Directional valve", "valve"),
    ("Resistor", "resistor"),
    ("Capacitor", "capacitor"),
    ("Varistor", "surge_protection"),
    ("Diode", "diode"),
    ("Power cable", "cable"),
    ("Control cable", "cable"),
    // Product groups
    ("Terminals", "terminal"),
    ("Plugs", "plug"),
    ("Connectors", "plug"),
    ("Motors", "motor"),
    ("Capacitors", "capacitor"),
    ("Resistors", "resistor"),
    ("Inductors", "inductor"),
    ("Transformers", "transformer"),
    ("PLC", "plc"),
    ("Cables", "cable"),
    ("Valves", "valve"),
    ("Brake", "brake"),
    ("Heating", "heater"),
    ("Light", "luminaire"),
    ("Rectifier", "rectifier"),
    ("Ventilator", "fan"),
];

/// The property of a device that sets its class.
pub const DEVICE_CLASS: &str = "device.letter_class";

/// Title of a built-in class in the current language (the key for another one).
pub fn class_title(class: &str) -> String {
    CLASSES.iter().find(|r| r.0 == class).map_or_else(|| class.to_string(), |r| tr(r.1).to_string())
}

/// Title of a class of the project: a built-in one or one of its scheme.
pub fn class_title_in(prj: &Project, class: &str) -> String {
    if CLASSES.iter().any(|r| r.0 == class) {
        return class_title(class);
    }
    scheme(prj).and_then(|s| s.classes.get(class).filter(|t| !t.is_empty()).cloned()).unwrap_or_else(|| class.to_string())
}

/// The classes a device of the project can have (key, title): the built-in ones and
/// the ones its scheme adds.
pub fn classes(prj: &Project) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = CLASSES.iter().map(|r| (r.0.to_string(), tr(r.1).to_string())).collect();
    if let Some(s) = scheme(prj) {
        for (key, title) in &s.classes {
            if !v.iter().any(|c| c.0 == *key) {
                v.push((key.clone(), if title.is_empty() { key.clone() } else { title.clone() }));
            }
        }
    }
    v
}

/// The class of a part by its product subgroup, else its product group.
pub fn class_of_part(part: &openecraft_parts::Part) -> Option<&'static str> {
    let find = |name: &str| PART_GROUPS.iter().find(|g| g.0.eq_ignore_ascii_case(name.trim())).map(|g| g.1);
    find(&part.subgroup).or_else(|| find(&part.group))
}

/// The class of the devices of a symbol: the one of a user symbol, else the built-in one.
pub fn symbol_class(prj: &Project, def: &SymbolDef) -> Option<String> {
    let own = prj.symbols.iter().find(|u| u.key == def.key).map(|u| u.class.trim()).filter(|c| !c.is_empty());
    own.map(str::to_string).or_else(|| class_of_symbol(def).map(str::to_string))
}

/// The built-in schemes with their codes.
pub fn builtin() -> Vec<LetterScheme> {
    BUILTIN.iter().map(|&(name, title, description, column, one_letter)| builtin_scheme(name, title, description, column, one_letter)).collect()
}

fn builtin_scheme(name: &str, title: &str, description: &str, column: usize, one_letter: bool) -> LetterScheme {
    let codes = CLASSES.iter().map(|r| (r.0.to_string(), [r.2, r.3, r.4, r.5][column].to_string())).collect();
    LetterScheme { name: name.into(), title: title.into(), description: description.into(), codes, classes: BTreeMap::new(), one_letter }
}

/// The scheme with its codes: a built-in one stored by its name is completed.
pub fn resolve(s: &LetterScheme) -> LetterScheme {
    if !s.codes.is_empty() {
        return s.clone();
    }
    BUILTIN.iter().find(|b| b.0 == s.name).map_or_else(|| s.clone(), |&(name, title, description, column, one)| builtin_scheme(name, title, description, column, one))
}

/// The scheme of the project with its codes; None without one.
pub fn scheme(prj: &Project) -> Option<LetterScheme> {
    prj.structures.letters.as_ref().map(resolve)
}

/// What the project stores of a scheme: a built-in one by its name.
pub fn stored(s: &LetterScheme) -> LetterScheme {
    if BUILTIN.iter().any(|b| b.0 == s.name) {
        LetterScheme { name: s.name.clone(), ..Default::default() }
    } else {
        s.clone()
    }
}

/// Title of a scheme in the current language.
pub fn title(s: &LetterScheme) -> String {
    match BUILTIN.iter().find(|b| b.0 == s.name) {
        Some(b) => tr(b.1).to_string(),
        None if s.title.is_empty() && s.name == OWN => tr("Letter codes of the project").to_string(),
        None if s.title.is_empty() => s.name.clone(),
        None => s.title.clone(),
    }
}

/// Description of a scheme in the current language.
pub fn description(s: &LetterScheme) -> String {
    match BUILTIN.iter().find(|b| b.0 == s.name) {
        Some(b) => tr(b.2).to_string(),
        None if s.description.is_empty() && s.name == OWN => tr("The codes set class by class for this project; a project template passes them on").to_string(),
        None => s.description.clone(),
    }
}

/// Name of the scheme a project has of its own, its codes set class by class ([`set_code`]).
pub const OWN: &str = "project";

/// A code as a scheme keeps it: letters A to Z, further accepted codes after `|` (a comma
/// is read as `|` too); empty for none.
pub fn check_code(code: &str) -> Result<String, String> {
    let codes: Vec<String> = code.split(['|', ',']).map(|c| c.trim().to_ascii_uppercase()).filter(|c| !c.is_empty()).collect();
    if let Some(bad) = codes.iter().find(|c| !c.chars().all(|ch| ch.is_ascii_uppercase())) {
        return Err(tr_fmt!("A letter code has the letters A to Z only: {}", bad));
    }
    Ok(codes.join("|"))
}

/// Sets the code of a class in the project's scheme, or clears it (`None` or empty: its
/// devices get the letters of their symbols). The scheme becomes the project's own
/// ([`OWN`]), starting with the codes of the one chosen before; without a code left the
/// project has no scheme. Devices keep their tags ([`convert`] renames them). Returns
/// the code set.
pub fn set_code(prj: &mut Project, class: &str, code: Option<&str>) -> Result<Option<String>, String> {
    let class = class.trim();
    if !classes(prj).iter().any(|c| c.0 == class) {
        return Err(tr_fmt!("Unknown letter-code class: {}", class));
    }
    let code = code.map(check_code).transpose()?.filter(|c| !c.is_empty());
    let current = scheme(prj);
    if current.as_ref().and_then(|s| s.codes.get(class)) == code.as_ref() {
        return Ok(code);
    }
    let mut s = match current {
        Some(s) if s.name == OWN => s,
        Some(s) => LetterScheme { name: OWN.into(), codes: s.codes, classes: s.classes, one_letter: s.one_letter, ..Default::default() },
        None => LetterScheme { name: OWN.into(), ..Default::default() },
    };
    match &code {
        Some(c) => s.codes.insert(class.to_string(), c.clone()),
        None => s.codes.remove(class),
    };
    prj.structures.letters = (!s.codes.is_empty() || !s.classes.is_empty()).then_some(s);
    Ok(code)
}

/// A class with the letters its built-in symbols have and its code in the project's scheme.
#[derive(Clone, Debug, PartialEq)]
pub struct CodeRow {
    pub class: String,
    pub title: String,
    /// Letters of the built-in symbols of the class, separated by `|`.
    pub symbols: String,
    /// Code in the project's scheme, further accepted ones after `|`.
    pub code: Option<String>,
}

/// The classes of the project with the letters of their symbols and their codes.
pub fn code_rows(prj: &Project) -> Vec<CodeRow> {
    static LETTERS: std::sync::OnceLock<BTreeMap<&'static str, String>> = std::sync::OnceLock::new();
    let letters = LETTERS.get_or_init(|| {
        SYMBOLS
            .iter()
            .map(|(class, keys)| {
                let mut v: Vec<&str> = Vec::new();
                for d in keys.iter().filter_map(|k| crate::symbols::builtin(k)) {
                    if !v.contains(&d.letter) {
                        v.push(d.letter);
                    }
                }
                (*class, v.join("|"))
            })
            .collect()
    });
    let s = scheme(prj);
    classes(prj)
        .into_iter()
        .map(|(class, title)| {
            let code = s.as_ref().and_then(|s| s.codes.get(&class)).cloned();
            CodeRow { symbols: letters.get(class.as_str()).cloned().unwrap_or_default(), code, class, title }
        })
        .collect()
}

/// The first code of a class in a scheme, the one new devices get.
pub fn code<'a>(s: &'a LetterScheme, class: &str) -> Option<&'a str> {
    s.codes.get(class).and_then(|c| c.split('|').map(str::trim).find(|c| !c.is_empty()))
}

/// The letters of a tag fit the codes of a class: equal to one of them, or a coarser
/// (`Q` for `QA`) or finer (`QAA` for `QA`) level of it.
pub fn fits(codes: &str, letters: &str) -> bool {
    !letters.is_empty() && codes.split('|').map(str::trim).filter(|c| !c.is_empty()).any(|c| c.starts_with(letters) || letters.starts_with(c))
}

/// Symbols of the national sets keep their national letters.
fn national(def: &SymbolDef) -> bool {
    matches!(def.category, Category::Gb | Category::Gost | Category::Jis)
}

/// The class of a symbol: by its key (the Swiss terminals by the IEC terminals they are
/// drawn like), otherwise by its function kind; None for symbols of no class (contacts,
/// graphics, fluid and process components, user symbols).
pub fn class_of_symbol(def: &SymbolDef) -> Option<&'static str> {
    if national(def) || !def.library.is_empty() {
        return None;
    }
    let key = crate::symbols::iec_equivalent(def.key).unwrap_or(def.key);
    if let Some((class, _)) = SYMBOLS.iter().find(|(_, keys)| keys.contains(&key)) {
        return Some(class);
    }
    let letter = def.letter;
    Some(match crate::parts::kind_of_symbol(def.key)? {
        FnKind::PushbuttonNo | FnKind::PushbuttonNc | FnKind::SwitchNo | FnKind::SwitchNc if letter.starts_with('S') => "manual_switch",
        FnKind::Sensor | FnKind::SensorNc | FnKind::Transmitter if letter.starts_with('B') => "sensor",
        FnKind::Coil if letter == "K" => "relay",
        FnKind::Fuse | FnKind::Fuse3 => "fuse",
        FnKind::Breaker1 | FnKind::Breaker2 => "miniature_circuit_breaker",
        FnKind::Breaker3 | FnKind::Breaker4 => "circuit_breaker",
        FnKind::ResidualCurrent => "residual_current_device",
        FnKind::SurgeProtection => "surge_protection",
        FnKind::MotorProtection => "motor_protection",
        FnKind::Overload => "overload_relay",
        FnKind::Disconnector3 => "disconnector",
        FnKind::Motor3 | FnKind::Motor1 | FnKind::MotorDc => "motor",
        FnKind::FrequencyConverter => "frequency_converter",
        FnKind::SoftStarter => "soft_starter",
        FnKind::Heater => "heater",
        FnKind::Meter => "meter",
        FnKind::Transformer => "transformer",
        FnKind::CurrentTransformer => "current_transformer",
        FnKind::Battery => "battery",
        FnKind::PvGenerator => "pv_generator",
        FnKind::Terminal => "terminal",
        FnKind::PlugPin | FnKind::SocketOutlet => "plug",
        FnKind::PlcInput | FnKind::PlcOutput | FnKind::PlcAnalogInput | FnKind::PlcAnalogOutput => "plc",
        _ => return None,
    })
}

/// The letters new devices of a class get: the code of the project's scheme, else
/// `fallback` (only its first letter in a scheme of one letter).
pub fn letter_for(prj: &Project, class: Option<&str>, fallback: &str) -> String {
    let Some(s) = scheme(prj) else { return fallback.to_string() };
    match class.and_then(|c| code(&s, c)) {
        Some(c) => c.to_string(),
        None if s.one_letter => fallback.chars().take(1).collect(),
        None => fallback.to_string(),
    }
}

/// The letters a new device of a symbol gets.
pub fn letter(prj: &Project, def: &SymbolDef) -> String {
    if national(def) {
        return def.letter.to_string();
    }
    letter_for(prj, symbol_class(prj, def).as_deref(), def.letter)
}

/// Where a device has its class from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// Set for the device ([`DEVICE_CLASS`]).
    Device,
    /// The symbol of its main function (a user symbol's class or a built-in one).
    Symbol,
    /// The product group of its part.
    Part,
    Cable,
}

impl Source {
    /// Name in commands.
    pub fn key(self) -> &'static str {
        match self {
            Source::Device => "device",
            Source::Symbol => "symbol",
            Source::Part => "part",
            Source::Cable => "cable",
        }
    }
}

/// A device with its class, where it comes from and the place of a symbol of the
/// device (page index, item id; none for a device without symbol).
#[derive(Clone, Debug, PartialEq)]
pub struct Classified {
    pub class: String,
    pub target: Option<(usize, u64)>,
    pub source: Source,
}

/// The class set for a device, if any.
pub fn device_class<'a>(prj: &'a Project, tag: &str) -> Option<&'a str> {
    prj.devices.get(tag)?.values.get(DEVICE_CLASS).map(|c| c.trim()).filter(|c| !c.is_empty())
}

/// The classes of the devices of the project, by tag: the class set for the device,
/// else the one of the symbol of its main function (else a PLC, terminal or plug
/// function, else an overview; a relay with main contacts is a contactor), else the one
/// of its part. Cables are of the class `cable`.
pub fn device_classes(prj: &Project) -> BTreeMap<String, Classified> {
    classify(prj, None)
}

/// The class of one device ([`device_classes`]).
pub fn class_of_device(prj: &Project, tag: &str) -> Option<Classified> {
    classify(prj, Some(tag)).remove(tag)
}

fn classify(prj: &Project, only: Option<&str>) -> BTreeMap<String, Classified> {
    let wanted = |tag: &str| !tag.is_empty() && only.is_none_or(|t| t == tag);
    let own: BTreeMap<&str, &str> = prj.symbols.iter().map(|u| (u.key.as_str(), u.class.trim())).filter(|u| !u.1.is_empty()).collect();
    let mut best: BTreeMap<String, (u8, Classified)> = BTreeMap::new();
    let mut first: BTreeMap<&str, (usize, u64)> = BTreeMap::new();
    let mut main_contacts: BTreeSet<&str> = BTreeSet::new();
    for (pi, pg) in prj.pages.iter().enumerate() {
        for s in pg.symbols.iter().filter(|s| wanted(&s.tag)) {
            first.entry(&s.tag).or_insert((pi, s.id));
            let Some(def) = prj.symbol(&s.sym) else { continue };
            if s.func(&def) == Func::Aux(ContactKind::MainNo) {
                main_contacts.insert(&s.tag);
            }
            let rank = match s.func(&def) {
                Func::Main { .. } => 0,
                Func::Plc | Func::Terminal | Func::Plug(_) => 1,
                Func::Overview => 2,
                _ => continue,
            };
            let Some(class) = own.get(def.key).copied().or_else(|| class_of_symbol(&def)) else { continue };
            if best.get(&s.tag).is_none_or(|(r, _)| rank < *r) {
                best.insert(s.tag.clone(), (rank, Classified { class: class.to_string(), target: Some((pi, s.id)), source: Source::Symbol }));
            }
        }
    }
    let mut out: BTreeMap<String, Classified> = best
        .into_iter()
        .map(|(tag, (_, mut c))| {
            if c.class == "relay" && main_contacts.contains(tag.as_str()) {
                c.class = "contactor".into();
            }
            (tag, c)
        })
        .collect();
    for (tag, d) in prj.devices.iter().filter(|(t, _)| wanted(t)) {
        let target = first.get(tag.as_str()).copied();
        if let Some(class) = device_class(prj, tag) {
            out.insert(tag.clone(), Classified { class: class.to_string(), target, source: Source::Device });
        } else if !out.contains_key(tag) {
            if let Some(class) = d.parts.iter().find_map(|r| crate::parts::lookup(prj, None, &r.number).and_then(class_of_part)) {
                out.insert(tag.clone(), Classified { class: class.to_string(), target, source: Source::Part });
            }
        }
    }
    for c in prj.cables.iter().filter(|c| wanted(&c.tag)) {
        out.entry(c.tag.clone()).or_insert(Classified { class: "cable".into(), target: None, source: Source::Cable });
    }
    out
}

/// Devices whose letters do not fit the project's scheme (none without a scheme) and
/// devices of a class the project does not know.
pub fn problems(prj: &Project) -> Vec<Issue> {
    let s = scheme(prj);
    let known: BTreeSet<String> = classes(prj).into_iter().map(|c| c.0).collect();
    let mut v = Vec::new();
    for (tag, c) in device_classes(prj) {
        if !known.contains(&c.class) {
            v.push(crate::issue!(Severity::Warning, c.target, "{}: there is no letter-code class {}", tag, c.class));
            continue;
        }
        let Some(s) = &s else { continue };
        let (Some(codes), Some(letters)) = (s.codes.get(&c.class), letters_of(&Dt::parse(&tag).name)) else { continue };
        if !fits(codes, &letters) {
            let want = code(s, &c.class).unwrap_or_default();
            v.push(crate::issue!(Severity::Warning, c.target, "{}: the class {} has the letter code {} in {}", tag, class_title_in(prj, &c.class), want, title(s)));
        }
    }
    v
}

/// The tag of a device with other letters: `-K1` → `-QA1`, `=A1-1K2` → `=A1-1QA2`.
pub fn with_letters(tag: &str, letters: &str) -> String {
    let mut dt = Dt::parse(tag);
    let Some(old) = letters_of(&dt.name) else { return tag.to_string() };
    let body = dt.name.trim_start_matches('-');
    let digits = body.len() - body.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let rest = &body[digits + old.len()..];
    dt.name = format!("-{}{letters}{rest}", &body[..digits]);
    dt.tag()
}

/// Renames the devices whose letters do not fit `to` into the codes of their class
/// there and makes `to` the scheme of the project. A tag that is taken gets the next
/// free number. Returns the renames (old, new tag).
pub fn convert(prj: &mut Project, to: &LetterScheme) -> Result<Vec<(String, String)>, String> {
    let to = resolve(to);
    if to.name.is_empty() {
        return Err(tr("The letter code scheme needs a name").into());
    }
    let plans: Vec<(String, String)> = device_classes(prj)
        .into_iter()
        .filter_map(|(tag, c)| {
            let (codes, want, letters) = (to.codes.get(&c.class)?, code(&to, &c.class)?, letters_of(&Dt::parse(&tag).name)?);
            (!fits(codes, &letters)).then(|| (tag, want.to_string()))
        })
        .collect();
    let leaving: BTreeSet<&str> = plans.iter().map(|(t, _)| t.as_str()).collect();
    let released = crate::model::released::Refusal::of(prj, prj.pages.iter().filter(|pg| pg.symbols.iter().any(|s: &SymbolInst| leaving.contains(s.tag.as_str()))).map(|pg| pg.id));
    if !released.is_empty() {
        return Err(released.refuse());
    }
    let existing = crate::structure::device_tags(prj);
    let mut taken: BTreeSet<String> = BTreeSet::new();
    let mut renames: Vec<(String, String)> = Vec::new();
    for (tag, want) in &plans {
        let mut new = with_letters(tag, want);
        if taken.contains(&new) || (existing.contains(&new) && !leaving.contains(new.as_str())) {
            let mut reserved = taken.clone();
            reserved.extend(existing.iter().cloned());
            new = prj.next_tag_reserved(&Dt::parse(tag).structure(), want, &reserved);
        }
        taken.insert(new.clone());
        renames.push((tag.clone(), new));
    }
    // Through names of their own first, so that renames into each other's tags do not merge devices.
    let tmp = |i: usize| format!("-~letter_codes~{i}");
    for (i, (from, _)) in renames.iter().enumerate() {
        crate::ops::rename_device(prj, from, &tmp(i));
    }
    for (i, (_, to)) in renames.iter().enumerate() {
        crate::ops::rename_device(prj, &tmp(i), to);
    }
    prj.structures.letters = Some(stored(&to));
    Ok(renames)
}
