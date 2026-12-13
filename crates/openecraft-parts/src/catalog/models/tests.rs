use super::*;
use crate::{default_catalog, FnKind, FunctionTemplate};

fn part(group: &str, subgroup: &str, dims: (f32, f32, f32)) -> Part {
    Part { group: group.into(), subgroup: subgroup.into(), width: dims.0, height: dims.1, depth: dims.2, ..Default::default() }
}

fn floor(mut p: Part) -> Part {
    p.mounting_data.floor_mount = true;
    p
}

#[test]
fn floor_standing_parts_are_modelled_upright() {
    // A vessel: a round body as tall as the part, its top above the middle of its
    // footprint.
    let tank = floor(part("Fluid power components", "Vessel", (800.0, 1750.0, 800.0)));
    let (front, mesh) = model(&tank).unwrap();
    assert_eq!(mesh.size(), [800.0, 1750.0, 800.0]);
    assert_eq!((front.width, front.height), (800.0, 1750.0));
    let top = mesh.vertices.iter().copied().fold([0.0f32; 3], |a, v| if v[1] > a[1] { v } else { a });
    assert!((top[0] - 400.0).abs() < 60.0 && (top[2] - 400.0).abs() < 60.0, "{top:?}");
    // The same part on a wall is no vessel model.
    assert!(model(&part("Fluid power components", "Vessel", (800.0, 1750.0, 800.0))).is_none());
}

#[test]
fn models_are_painted_and_fill_the_part() {
    let mut pump = floor(part("Fluid power components", "Pump", (260.0, 720.0, 360.0)));
    pump.functions = vec![FunctionTemplate { kind: FnKind::Pump, ..Default::default() }];
    let mut valve = part("Fluid power components", "Shut-off valve", (180.0, 130.0, 150.0));
    valve.description = "Motorised ball valve with actuator".into();
    let mut fuse_base = part("Safety devices", "Fuse base", (270.0, 270.0, 150.0));
    fuse_base.functions = vec![FunctionTemplate::new(FnKind::Fuse3, "1 3 5 2 4 6")];
    let earthing = [part("Terminals", "PEN terminal block", (140.0, 60.0, 70.0)), part("Terminals", "Main earthing busbar", (300.0, 80.0, 70.0)), part("Terminals", "Earth electrode", (60.0, 480.0, 70.0))];
    for p in [pump, valve, part("Safety devices", "Fuse switch disconnector", (106.0, 210.0, 115.0)), part("Fluid power components", "Service unit", (80.0, 220.0, 90.0)), fuse_base].into_iter().chain(earthing) {
        let (_, mesh) = model(&p).unwrap_or_else(|| panic!("{}", p.subgroup));
        assert_eq!(mesh.colors.len(), mesh.triangles.len(), "{}", p.subgroup);
        assert!(mesh.colors.iter().any(|c| *c != mesh.colors[0]), "{} has details in other colours", p.subgroup);
        let (lo, hi) = mesh.bounds();
        assert_eq!((lo, hi), ([0.0; 3], [p.width, p.height, p.depth]), "{} fills its box", p.subgroup);
    }
}

#[test]
fn lights_and_heating_elements_get_their_models() {
    let parts = default_catalog();
    let get = |n: &str| parts.iter().find(|p| p.number == n).unwrap_or_else(|| panic!("{n}"));
    for n in ["GEN.LAMP-CEILING-LED", "GEN.LAMP-DOWNLIGHT-LED", "GEN.LAMP-WALL-LED", "GEN.LIGHT-EM-3W", "GEN.HEATER-PANEL-1000", "GEN.HEATER-PANEL-2000", "GEN.HEATER-TOWEL-500", "GEN.HEATER-IR-600"] {
        let p = get(n);
        let (_, mesh) = model(p).unwrap_or_else(|| panic!("{n}"));
        assert_eq!(mesh.colors.len(), mesh.triangles.len(), "{n}");
        let (lo, hi) = mesh.bounds();
        assert_eq!((lo, hi), ([0.0; 3], [p.width, p.height, p.depth]), "{n} fills its box");
        assert!(p.model_3d.is_some(), "{n}");
    }
    // A round ceiling light and a recessed downlight show their diffuser; the
    // emergency light its green sign.
    assert_eq!(kind_of(get("GEN.LAMP-CEILING-LED")), Some(Kind::Light { round: true, recessed: false, emergency: false }));
    assert_eq!(kind_of(get("GEN.LAMP-DOWNLIGHT-LED")), Some(Kind::Light { round: true, recessed: true, emergency: false }));
    assert!(model(get("GEN.LIGHT-EM-3W")).unwrap().1.colors.contains(&LED));
    assert!(model(get("GEN.LAMP-CEILING-LED")).unwrap().1.colors.contains(&OPAL));
    assert_eq!(kind_of(get("GEN.HEATER-TOWEL-500")), Some(Kind::Heater(Heater::Towel)));
    assert_eq!(kind_of(get("GEN.HEATER-100W")), Some(Kind::CabinetHeater { fan: true }));
}

#[test]
fn boxes_alarms_and_three_phase_devices_of_rooms_get_their_models() {
    let parts = default_catalog();
    let get = |n: &str| parts.iter().find(|p| p.number == n).unwrap_or_else(|| panic!("{n}"));
    for (n, kind) in [
        ("GEN.SOCKET-CEE-16-5P", Kind::Cee),
        ("GEN.SOCKET-CEE-32-5P", Kind::Cee),
        ("GEN.JBOX-UP", Kind::FlushLid),
        ("GEN.JBOX-5-UP", Kind::FlushLid),
        ("GEN.CONN-BOX-UP", Kind::Outlet(Outlet::Cover)),
        ("GEN.CONN-BOX-COOKER-UP", Kind::Outlet(Outlet::Cover)),
        ("GEN.SMOKE-ALARM", Kind::Smoke),
        ("GEN.HEATER-SAUNA-9000", Kind::Heater(Heater::Sauna)),
    ] {
        let p = get(n);
        assert_eq!(kind_of(p), Some(kind), "{n}");
        let (_, mesh) = model(p).unwrap();
        assert_eq!(mesh.colors.len(), mesh.triangles.len(), "{n}");
        assert_eq!(mesh.bounds(), ([0.0; 3], [p.width, p.height, p.depth]), "{n} fills its box");
        assert!(p.model_3d.is_some(), "{n}");
    }
    // A CEE socket outlet of 400 V is red, the smoke alarm shows its red light; a
    // house connection box stays a housing on the wall.
    assert!(model(get("GEN.SOCKET-CEE-16-5P")).unwrap().1.colors.contains(&RED));
    assert!(model(get("GEN.SMOKE-ALARM")).unwrap().1.colors.contains(&RED));
    assert!(parts.iter().filter(|p| p.subgroup == "House connection box").all(|p| kind_of(p) == Some(Kind::Housing)));
    // The splicing connectors of WAGO: a lever per conductor.
    let wago = crate::bundled::load("wago").unwrap();
    let c = wago.parts.iter().find(|p| p.number == "WAGO.221-415").unwrap();
    assert_eq!(kind_of(c), Some(Kind::Splice { conductors: 5, lever: true }));
    let (_, mesh) = model(c).unwrap();
    assert_eq!(mesh.bounds(), ([0.0; 3], [c.width, c.height, c.depth]));
    assert!(c.model_3d.as_ref().is_some_and(|m| !m.colors.is_empty()));
}

#[test]
fn round_bodies_face_outwards() {
    let mut m = Mesh3d::default();
    m.add_cylinder([0.0, 0.0, 0.0], 2, 10.0, 20.0, 12, BODY);
    // Every triangle's normal points away from the middle of the cylinder.
    for t in &m.triangles {
        let [a, b, c] = t.map(|i| m.vertices[i as usize]);
        let n = crate::vec3::cross(crate::vec3::sub(b, a), crate::vec3::sub(c, a));
        let centre = [(a[0] + b[0] + c[0]) / 3.0, (a[1] + b[1] + c[1]) / 3.0, (a[2] + b[2] + c[2]) / 3.0];
        let out = [centre[0], centre[1], centre[2] - 10.0];
        assert!(crate::vec3::dot(n, out) > 0.0, "{t:?}");
    }
}

#[test]
fn catalog_devices_get_their_models() {
    let parts = default_catalog();
    let get = |n: &str| parts.iter().find(|p| p.number == n).unwrap_or_else(|| panic!("{n}"));
    for n in ["GEN.PUMP-BOOST-DN32", "GEN.TANK-1000L", "GEN.HP-AW-12KW", "GEN.COMP-PISTON-450", "GEN.VLV-BALL-DN32", "GEN.FR-G38-WALL", "GEN.MANIFOLD-DN32-4", "GEN.NH2-BASE-3P-400A", "GEN.TB-PEN-240-V", "GEN.MET-BAR-10", "GEN.FE-LUG-V4A-10"] {
        let p = get(n);
        assert!(kind_of(p).is_some(), "{n}");
        assert!(p.model_3d.as_ref().is_some_and(|m| !m.colors.is_empty()), "{n}");
    }
    // DIN rail devices keep their shape, painted.
    // The fuse base: a fuse link between the jaws of each of its three poles.
    let base = model(get("GEN.NH2-BASE-3P-400A")).unwrap().1;
    assert_eq!(base.colors.iter().filter(|c| **c == CERAMIC).count(), 3 * 12, "three fuse links");
    let din = parts.iter().find(|p| p.subgroup == "Circuit breaker").unwrap();
    assert!(kind_of(din).is_none() && din.model_3d.as_ref().is_some_and(|m| m.colors.len() == m.triangles.len()));
}

#[test]
fn devices_of_the_bundled_catalogs_look_like_their_photos() {
    let parts = crate::bundled::default_parts();
    let get = |n: &str| parts.iter().find(|p| p.number == n).unwrap_or_else(|| panic!("{n}"));
    for (n, brand) in [
        ("VIC.PMP482505010", brands::Brand::MultiPlus),
        ("VIC.PIN482601000", brands::Brand::InverterRs),
        ("PYL.US5000", brands::Brand::Pylontech),
        ("HAG.LT253", brands::Brand::HagerNh),
        ("HAG.ECR380D", brands::Brand::HagerMeter),
        ("DEH.952405", brands::Brand::Dehn(4)),
        ("BECK.EL1008", brands::Brand::BeckhoffIo),
        ("PXC.2904601", brands::Brand::PhoenixPsu),
    ] {
        let p = get(n);
        assert_eq!(brands::brand_of(p), Some(brand), "{n}");
        let m = p.model_3d.as_ref().unwrap();
        assert_eq!(m.bounds(), ([0.0; 3], [p.width, p.height, p.depth]), "{n} fills its box");
        assert_eq!(m.colors.len(), m.triangles.len(), "{n}");
        let front = p.model_2d.as_ref().unwrap();
        assert!(front.prims.len() > 3, "{n} shows its front details");
    }
    // Victron's blue and the orange band, the black front of the battery.
    let colors = |n: &str| get(n).model_3d.as_ref().unwrap().colors.clone();
    assert!(colors("VIC.PMP482505010").contains(&VICTRON) && colors("VIC.PMP482505010").contains(&[232, 122, 40]));
    assert!(colors("PYL.US5000").contains(&BLACK));
    // Every device of the bundled catalogs with dimensions has a model.
    for p in parts.iter().filter(|p| p.width > 0.0 && p.height > 0.0 && p.depth > 0.0) {
        assert!(p.model_3d.is_some(), "{}", p.number);
    }
}

#[test]
fn battery_connection_points_are_on_the_modelled_terminals() {
    let parts = crate::bundled::default_parts();
    for n in ["PYL.US5000", "PYL.US3000C"] {
        let p = parts.iter().find(|p| p.number == n).unwrap();
        let m = p.model_3d.as_ref().unwrap();
        // Whether a front face of colour `c` lies under the connection point, at most
        // 10 mm behind it (the terminal's housing behind its bolt).
        let on = |pin: &str, c: [u8; 3]| {
            let cp = p.connection_points.iter().find(|cp| cp.pin == pin).unwrap_or_else(|| panic!("{n} {pin}"));
            assert_eq!(cp.exit, crate::Exit::Front, "{n} {pin}");
            let (x, y, z) = (cp.pos[0], p.height - cp.pos[1], cp.pos[2]);
            m.triangles.iter().zip(&m.colors).any(|(t, col)| {
                let v = t.map(|i| m.vertices[i as usize]);
                let within = |k: usize, q: f32| v.iter().any(|a| a[k] <= q) && v.iter().any(|a| a[k] >= q);
                *col == c && v.iter().all(|a| a[2] == v[0][2]) && v[0][2] <= z + 0.01 && v[0][2] >= z - 10.0 && within(0, x) && within(1, y)
            })
        };
        assert!(on("+", [232, 122, 40]), "{n}: + on an orange terminal");
        assert!(on("-", BLACK), "{n}: - on a black terminal");
        for port in ["CAN", "RS485", "Link0", "Link1"] {
            assert!(on(port, WHITE), "{n}: {port} on its port");
        }
    }
}

#[test]
fn own_connection_points_are_on_the_models() {
    use crate::vec3::{cross, dot, sub};
    // Whether `q` lies on a triangle of the mesh (within half a millimetre).
    let on_surface = |m: &Mesh3d, q: [f32; 3]| {
        m.triangles.iter().any(|t| {
            let [a, b, c] = t.map(|i| m.vertices[i as usize]);
            let (u, v, w) = (sub(b, a), sub(c, a), sub(q, a));
            let n = cross(u, v);
            let nn = dot(n, n);
            if nn <= 0.0 || dot(n, w).abs() / nn.sqrt() > 0.5 {
                return false;
            }
            let (s, t) = (dot(cross(w, v), n) / nn, dot(cross(u, w), n) / nn);
            s >= -0.01 && t >= -0.01 && s + t <= 1.01
        })
    };
    let mut parts = default_catalog();
    parts.extend(crate::bundled::default_parts());
    let mut checked = 0;
    for p in parts.iter().filter(|p| !p.connection_points.is_empty() && model(p).is_some()) {
        let m = p.model_3d.as_ref().unwrap();
        for c in &p.connection_points {
            assert!(on_surface(m, [c.pos[0], p.height - c.pos[1], c.pos[2]]), "{} {} at {:?} is on the model", p.number, c.pin, c.pos);
        }
        checked += 1;
    }
    assert!(checked >= 27, "{checked} parts with own points");
}

/// The boxes of the dark insides of the openings (wire entries) of a model.
fn entries(m: &Mesh3d) -> Vec<([f32; 3], [f32; 3])> {
    (m.triangles.iter().zip(&m.colors))
        .filter(|(_, c)| **c == super::super::DARK_INSIDE)
        .map(|(t, _)| {
            let v = t.map(|i| m.vertices[i as usize]);
            ([0, 1, 2].map(|k| v.iter().map(|a| a[k]).fold(f32::MAX, f32::min)), [0, 1, 2].map(|k| v.iter().map(|a| a[k]).fold(f32::MIN, f32::max)))
        })
        .collect()
}

/// Whether one of `entries` of the model of `p` is in the end face the connection point
/// `c` leaves through, around it.
fn entered(p: &Part, entries: &[([f32; 3], [f32; 3])], c: &crate::ConnectionPoint) -> bool {
    let y = if c.exit == crate::Exit::Up { p.height } else { 0.0 };
    entries.iter().any(|(lo, hi)| lo[0] <= c.pos[0] && c.pos[0] <= hi[0] && lo[2] <= c.pos[2] && c.pos[2] <= hi[2] && (lo[1] - y).abs().min((hi[1] - y).abs()) < 0.5)
}

#[test]
fn din_rail_devices_have_a_wire_entry_in_the_end_face_at_every_connection_point() {
    // Screw terminals are entered from the end faces, below the screws on the steps
    // (a third to two fifths of the depth above the rail), not from the front.
    let mut parts = default_catalog();
    parts.extend(crate::bundled::default_parts());
    let mut checked = 0;
    for p in parts.iter().filter(|p| p.connection_points.is_empty() && p.top_group == crate::TopGroup::Electrical && p.mounting.starts_with("Mounting rail") && p.model_3d.is_some()) {
        let points = p.connection_points_or_default().0;
        let entries = entries(p.model_3d.as_ref().unwrap());
        if entries.is_empty() || p.subgroup.ends_with("terminal") {
            continue;
        }
        for c in points.iter().filter(|c| matches!(c.exit, crate::Exit::Up | crate::Exit::Down)) {
            assert!((c.pos[2] - 0.4 * p.depth).abs() < 0.01, "{} {}: wire entry at {:?}", p.number, c.pin, c.pos);
            assert!(entered(p, &entries, c), "{}: no wire entry for {} at {:?}", p.number, c.pin, c.pos);
        }
        checked += 1;
    }
    assert!(checked > 50, "{checked} devices");
}

#[test]
fn fuse_switch_disconnectors_on_busbars_are_entered_from_their_terminal_compartments() {
    // NH fuse switch disconnectors (60 mm busbars) and strips (185 mm): the clamps in the
    // terminal compartments at their ends, entered from the end faces below the screws,
    // not in front of the terminal covers.
    let mut parts = default_catalog();
    parts.extend(crate::bundled::default_parts());
    let mut checked = Vec::new();
    for p in parts.iter().filter(|p| p.subgroup == "Fuse switch disconnector" && p.mounting.starts_with("Busbar") && p.model_3d.is_some()) {
        let entries = entries(p.model_3d.as_ref().unwrap());
        for c in &p.connection_points_or_default().0 {
            assert!((c.pos[2] - 0.575 * p.depth).abs() < 0.01, "{} {}: clamp at {:?}", p.number, c.pin, c.pos);
            assert!(entered(p, &entries, c), "{}: no wire entry for {} at {:?}", p.number, c.pin, c.pos);
        }
        checked.push(p.number.as_str());
    }
    for n in ["HAG.LT253", "HAG.LT056", "HAG.LT0057", "HAG.LVSG1CPX", "HAG.LVSG00RPX"] {
        assert!(checked.contains(&n), "{n} in {checked:?}");
    }
    // The strips have their fuses one above the other, the connection compartment at
    // the bottom.
    let brand = |n: &str| parts.iter().find(|p| p.number == n).and_then(brands::brand_of);
    assert_eq!((brand("HAG.LVSG00RPX"), brand("HAG.LVSG1CPX"), brand("HAG.LT253")), (Some(brands::Brand::HagerStrip), Some(brands::Brand::HagerStrip), Some(brands::Brand::HagerNh)));
}

#[test]
fn din_rail_devices_have_a_screw_at_every_connection_point() {
    let mut parts = default_catalog();
    parts.extend(crate::bundled::default_parts());
    let mut checked = 0;
    for p in parts.iter().filter(|p| p.connection_points.is_empty() && p.top_group == crate::TopGroup::Electrical && p.mounting.starts_with("Mounting rail") && p.model_3d.is_some()) {
        let m = p.model_3d.as_ref().unwrap();
        let screws: Vec<([f32; 3], [f32; 3])> = (m.triangles.iter().zip(&m.colors))
            .filter(|(_, c)| **c == DARK)
            .map(|(t, _)| {
                let v = t.map(|i| m.vertices[i as usize]);
                let lo = [0, 1, 2].map(|k| v.iter().map(|a| a[k]).fold(f32::MAX, f32::min));
                let hi = [0, 1, 2].map(|k| v.iter().map(|a| a[k]).fold(f32::MIN, f32::max));
                (lo, hi)
            })
            .collect();
        if screws.is_empty() {
            continue;
        }
        for c in p.connection_points_or_default().0.iter().filter(|c| matches!(c.exit, crate::Exit::Up | crate::Exit::Down)) {
            // In the upper or lower quarter of the device (the mesh has y up).
            let upper = c.exit == crate::Exit::Up;
            let found = screws.iter().any(|(lo, hi)| lo[0] <= c.pos[0] && c.pos[0] <= hi[0] && if upper { lo[1] > 0.75 * p.height } else { hi[1] < 0.25 * p.height });
            assert!(found, "{}: screw under {} at x {}", p.number, c.pin, c.pos[0]);
        }
        checked += 1;
    }
    assert!(checked > 50, "{checked} devices");
}

#[test]
fn motors_and_machines_without_a_motor_have_a_shaft_end() {
    let parts = default_catalog();
    let get = |n: &str| parts.iter().find(|p| p.number == n).unwrap_or_else(|| panic!("{n}"));
    // On the floor the shaft comes out of the front (z = depth), below the top.
    for n in ["GEN.MOT-2.2KW", "GEN.PUMP-CENT-DN25", "GEN.PUMP-BOOST-DN32", "GEN.COMP-PISTON-450"] {
        let p = get(n);
        let s = shaft(p).unwrap_or_else(|| panic!("{n}"));
        assert_eq!(s.dir, [0.0, 0.0, 1.0], "{n}");
        assert!((s.at[2] - p.depth).abs() < 0.01 && s.at[1] > 0.0 && s.at[1] < 0.8 * p.height, "{n}: {:?}", s.at);
    }
    // Machines with their own motor have none.
    let mut own = get("GEN.COMP-PISTON-450").clone();
    own.description = "Piston compressor 10 bar on its receiver".into();
    assert!(shaft(&own).is_none() && shaft(get("GEN.PUMP-CIRC-DN25")).is_none());
}

#[test]
fn fluid_devices_have_a_nozzle_per_connection_point() {
    let parts = default_catalog();
    let get = |n: &str| parts.iter().find(|p| p.number == n).unwrap_or_else(|| panic!("{n}"));
    for (n, pins) in [("GEN.PUMP-CENT-DN25", &["S", "P"][..]), ("GEN.TANK-200L", &["N1", "N2"]), ("GEN.TANK-BUFFER-500L", &["N1", "N2", "N3", "N4"]), ("GEN.VLV-BALL-DN25", &["1", "2"]), ("GEN.MANIFOLD-DN32-4", &["IN", "OUT1", "OUT2", "OUT3", "OUT4"])] {
        let p = get(n);
        let nozzles = nozzles(p);
        assert_eq!(nozzles.iter().map(|z| z.pin.as_str()).collect::<Vec<_>>(), pins, "{n}");
        // On the side of the part's box they point out of.
        let size = [p.width, p.height, p.depth];
        for z in &nozzles {
            let k = (0..3).find(|&k| z.dir[k].abs() > 0.99).unwrap_or_else(|| panic!("{n} {}: {:?}", z.pin, z.dir));
            let side = if z.dir[k] > 0.0 { size[k] } else { 0.0 };
            assert!((z.at[k] - side).abs() < 0.01, "{n} {}: {:?} {:?}", z.pin, z.at, z.dir);
        }
    }
    // The pump on the floor: the pressure nozzle on top, the suction nozzle at the end.
    let pump = nozzles(get("GEN.PUMP-CENT-DN25"));
    assert_eq!(pump[1].dir, [0.0, 1.0, 0.0]);
    assert_eq!(pump[0].dir[1], 0.0);
    // Motors have none.
    assert!(nozzles(get("GEN.MOT-2.2KW")).is_empty());
}

#[test]
fn enclosure_heater_thermostat_and_rail_socket_get_their_models() {
    let parts = default_catalog();
    let get = |n: &str| parts.iter().find(|p| p.number == n).unwrap_or_else(|| panic!("{n}"));
    for (n, kind, detail) in [
        ("GEN.HEATER-100W", Kind::CabinetHeater { fan: true }, HEAT_SINK),
        ("GEN.TEMP-SW-60C", Kind::RailThermostat { cooling: false }, RED),
        ("GEN.SOCKET-DIN-16A", Kind::RailSocket, STEEL),
        ("GEN.SOCKET-DIN-T13", Kind::RailSocket, STEEL),
        ("GEN.SOCKET-DIN-T23", Kind::RailSocket, STEEL),
    ] {
        let p = get(n);
        assert_eq!(kind_of(p), Some(kind), "{n}");
        let (front, mesh) = model(p).unwrap();
        assert_eq!(mesh.colors.len(), mesh.triangles.len(), "{n}");
        assert_eq!(mesh.bounds(), ([0.0; 3], [p.width, p.height, p.depth]), "{n} fills its box");
        assert!(mesh.colors.contains(&detail), "{n}: {detail:?}");
        assert!(front.prims.len() > 3, "{n}: its front view");
        // The catalog part carries this model, with a wire entry at every terminal.
        assert_eq!(p.model_3d.as_ref().map(|m| m.triangles.len()), Some(mesh.triangles.len()), "{n}");
        let entries = entries(&mesh);
        for c in p.connection_points_or_default().0.iter().filter(|c| matches!(c.exit, crate::Exit::Up | crate::Exit::Down)) {
            assert!(entered(p, &entries, c), "{n}: no wire entry for {} at {:?}", c.pin, c.pos);
        }
    }
    // The fins of the heater stand out of its front; a heater without a fan has no grille.
    let heater = model(get("GEN.HEATER-100W")).unwrap().1;
    let front_fins = heater.triangles.iter().zip(&heater.colors).filter(|(t, c)| **c == HEAT_SINK && t.iter().all(|&i| heater.vertices[i as usize][2] == 70.0)).count();
    assert!(front_fins >= 2 * 6, "{front_fins} fin faces in front");
    let mut plain = get("GEN.HEATER-100W").clone();
    plain.description = "Enclosure heater 50 W, 230 V AC".into();
    assert_eq!(kind_of(&plain), Some(Kind::CabinetHeater { fan: false }));
    assert!(!model(&plain).unwrap().1.colors.contains(&GRILLE));
    // A thermostat with a closing contact (cooling, a fan) has a blue dial.
    let mut cooling = get("GEN.TEMP-SW-60C").clone();
    cooling.functions = vec![FunctionTemplate::new(FnKind::Sensor, "13 14")];
    assert!(model(&cooling).unwrap().1.colors.contains(&BLUE_CAP));
    // Room socket outlets keep their frames.
    assert_eq!(kind_of(get("GEN.SOCKET-F-UP")), Some(Kind::Outlet(Outlet::Socket { gangs: 1, lid: false, usb: false })));
    // So do the Swiss ones, also the three-phase types 15 and 25.
    for n in ["GEN.SOCKET-T13-UP", "GEN.SOCKET-T13-3X-UP", "GEN.SOCKET-T23-UP", "GEN.SOCKET-T15-5P-UP", "GEN.SOCKET-T25-5P-UP"] {
        assert_eq!(kind_of(get(n)), Some(Kind::Outlet(Outlet::Socket { gangs: 1, lid: false, usb: false })), "{n}");
        assert!(get(n).model_3d.is_some(), "{n}");
    }
}

#[test]
fn door_devices_and_meters_get_their_models() {
    let parts = default_catalog();
    let get = |n: &str| parts.iter().find(|p| p.number == n).unwrap_or_else(|| panic!("{n}"));
    for (n, kind, detail) in [
        ("GEN.LMP-RD-24", Kind::Door22(Door22::Lamp([204, 38, 34])), CHROME),
        ("GEN.LMP-GN-24", Kind::Door22(Door22::Lamp([36, 160, 70])), CHROME),
        ("GEN.PB-GN-1NO", Kind::Door22(Door22::Button([36, 160, 70])), CHROME),
        ("GEN.ESTOP-1NC", Kind::Door22(Door22::Mushroom), [204, 38, 34]),
        ("GEN.SEL-2POS-1NO", Kind::Door22(Door22::Selector), BLACK),
        ("GEN.KEY-2POS-1NO", Kind::Door22(Door22::Key), BRASS),
        ("GEN.HORN-24", Kind::Door22(Door22::Buzzer), BLACK),
        ("GEN.AMM-100-5A", Kind::Meter { digital: false, volts: false }, [244, 244, 238]),
        ("GEN.AMM-72-5A", Kind::Meter { digital: false, volts: false }, [244, 244, 238]),
        ("GEN.VOLT-96-500V", Kind::Meter { digital: false, volts: true }, [244, 244, 238]),
        ("GEN.DAM-72-5A", Kind::Meter { digital: true, volts: false }, [255, 64, 40]),
        ("GEN.DVM-72-600V", Kind::Meter { digital: true, volts: true }, [255, 64, 40]),
    ] {
        let p = get(n);
        assert_eq!(kind_of(p), Some(kind), "{n}");
        let (_, mesh) = model(p).unwrap();
        assert_eq!(mesh.colors.len(), mesh.triangles.len(), "{n}");
        assert_eq!(mesh.bounds(), ([0.0; 3], [p.width, p.height, p.depth]), "{n} fills its box");
        assert!(mesh.colors.contains(&detail), "{n}: {detail:?}");
        assert!(mesh.triangles.len() <= 2000, "{n}: {} triangles", mesh.triangles.len());
        // How far it stands out of the door, in its part data; its front (the bezel or
        // frame) as wide as the part in front of the door.
        let out = p.dimension_mm("Outside").unwrap_or_else(|| panic!("{n}: Outside"));
        assert!(out > 0.0 && out < 0.6 * p.depth, "{n}: {out}");
        let front: Vec<[f32; 3]> = mesh.vertices.iter().copied().filter(|v| v[2] >= p.depth - out - 0.01).collect();
        let span = front.iter().map(|v| v[0]).fold(f32::MIN, f32::max) - front.iter().map(|v| v[0]).fold(f32::MAX, f32::min);
        assert!(span > 0.95 * p.width, "{n}: front {span} wide");
    }
    // The digital meters show their digits, the voltmeters a V: 230.4 V has more lit
    // segments than 86.4 A (no first digit).
    let lit = |n: &str| model(get(n)).unwrap().1.colors.iter().filter(|c| **c == [255, 64, 40]).count();
    assert!(lit("GEN.DVM-72-600V") > lit("GEN.DAM-72-5A"));
    // Modular indicator lamps on the rail are no door devices.
    assert_ne!(kind_of(get("GEN.LMP-DIN-RD-230")).map(|k| matches!(k, Kind::Door22(_))), Some(true));
}
