use super::*;
use openecraft_core::model::panel::SitePlace;
use openecraft_core::sample::EXAMPLES;

/// The entities of a file by their number: name and arguments as written.
fn entities(ifc: &str) -> HashMap<usize, (String, String)> {
    ifc.lines()
        .filter_map(|l| {
            let (id, rest) = l.strip_prefix('#')?.split_once('=')?;
            let (name, args) = rest.trim_end_matches(';').split_once('(')?;
            Some((id.parse().ok()?, (name.to_string(), args.strip_suffix(')')?.to_string())))
        })
        .collect()
}

fn of<'a>(all: &'a HashMap<usize, (String, String)>, name: &str) -> Vec<(usize, &'a str)> {
    let mut found: Vec<(usize, &str)> = all.iter().filter(|(_, (n, _))| n == name).map(|(id, (_, a))| (*id, a.as_str())).collect();
    found.sort();
    found
}

/// The numbers `#n` an entity refers to.
fn refs(args: &str) -> Vec<usize> {
    args.split('#').skip(1).filter_map(|p| p.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()).collect()
}

fn office() -> Project {
    (EXAMPLES.iter().find(|e| e.key == "office_lighting").unwrap().build)()
}

#[test]
fn dates_become_seconds_without_a_clock() {
    assert_eq!([seconds("1970-01-01"), seconds("1970-01-02"), seconds("2000-03-01"), seconds("2026-12-10")], [0, 86_400, 951_868_800, 1_796_860_800]);
    assert_eq!([seconds(""), seconds("10.12.2026"), seconds("2026-13-01")], [0, 0, 0]);
    assert_eq!([optional(" "), optional(" Office ")], ["$", "'Office'"]);
}

#[test]
fn the_example_is_a_building_with_a_storey_three_spaces_and_their_luminaires() {
    let prj = office();
    let ifc = rooms_ifc(&prj, "office.ifc");
    assert!(ifc.starts_with("ISO-10303-21;\nHEADER;\n") && ifc.contains("FILE_SCHEMA(('IFC2X3'));") && ifc.ends_with("ENDSEC;\nEND-ISO-10303-21;\n"));
    assert!(ifc.is_ascii());
    let all = entities(&ifc);
    // Every reference leads to an entity, and every rooted entity has the owner history.
    let history = of(&all, "IFCOWNERHISTORY")[0].0;
    for (id, (name, args)) in &all {
        for r in refs(args) {
            assert!(all.contains_key(&r), "#{id} {name} refers to #{r}");
        }
        if args.starts_with('\'') && args.as_bytes().get(23) == Some(&b'\'') {
            assert!(args[24..].starts_with(&format!(",#{history},")), "#{id} {name} without owner history");
        }
    }
    let count = |name: &str| of(&all, name).len();
    assert_eq!([count("IFCPROJECT"), count("IFCSITE"), count("IFCBUILDING"), count("IFCBUILDINGSTOREY"), count("IFCSPACE")], [1, 1, 1, 1, 3]);
    assert_eq!([count("IFCFLOWTERMINAL"), count("IFCLIGHTFIXTURETYPE"), count("IFCRELDEFINESBYTYPE")], [20, 2, 2]);
    // The ids are unique and stay the same from run to run.
    let ids: Vec<&str> = all.values().filter(|(_, a)| a.starts_with('\'') && a.as_bytes().get(23) == Some(&b'\'')).map(|(_, a)| &a[1..23]).collect();
    assert_eq!(ids.iter().collect::<std::collections::HashSet<_>>().len(), ids.len());
    assert_eq!(ifc, rooms_ifc(&prj, "office.ifc"));

    // The building and its storey by name, the spaces by the names of the rooms.
    assert!(of(&all, "IFCBUILDING")[0].1.contains("'+B1'") && of(&all, "IFCBUILDING")[0].1.contains("'Office building'"));
    let spaces = of(&all, "IFCSPACE");
    assert_eq!(spaces.iter().map(|(_, a)| a.split(',').nth(2).unwrap()).collect::<Vec<_>>(), ["'+OF1'", "'+CO1'", "'+MR1'"]);
    assert!(spaces[0].1.contains("'Open-plan office',.ELEMENT.,.INTERNAL.,$"));
    // The office: 9 m by 6 m, extruded to the height of the room.
    let shape = refs(spaces[0].1)[2];
    let rep = refs(&all[&shape].1)[0];
    let solid = refs(&all[&rep].1)[1];
    let (kind, args) = &all[&solid];
    assert_eq!(kind, "IFCEXTRUDEDAREASOLID");
    assert!(args.ends_with(&format!(",{}", real(prj.layout.enclosures[0].height))), "{args}");
    let line = refs(&all[&refs(args)[0]].1)[0];
    let pts: Vec<[f64; 2]> = refs(&all[&line].1).iter().map(|p| { let v: Vec<f64> = all[p].1.trim_matches(|c| c == '(' || c == ')').split(',').map(|n| n.parse().unwrap()).collect(); [v[0], v[1]] }).collect();
    assert_eq!((pts.len(), pts.first()), (5, pts.last()), "a closed line");
    let area: f64 = (0..4).map(|i| pts[i][0] * pts[i + 1][1] - pts[i + 1][0] * pts[i][1]).sum::<f64>() / 2.0;
    assert_eq!(area, 9000.0 * 6000.0, "counter-clockwise");
    // What the rooms ask for.
    let asked: Vec<&str> = of(&all, "IFCPROPERTYSINGLEVALUE").into_iter().filter(|(_, a)| a.starts_with("'Illuminance'")).map(|(_, a)| a).collect();
    assert_eq!(asked, ["'Illuminance',$,IFCILLUMINANCEMEASURE(500.),$", "'Illuminance',$,IFCILLUMINANCEMEASURE(100.),$", "'Illuminance',$,IFCILLUMINANCEMEASURE(500.),$"]);

    // The luminaires are in their spaces, twelve panels in the office.
    let contained = of(&all, "IFCRELCONTAINEDINSPATIALSTRUCTURE");
    assert_eq!(contained.iter().map(|(_, a)| refs(a).len() - 2).collect::<Vec<_>>(), [12, 4, 4]);
    assert_eq!(*refs(contained[0].1).last().unwrap(), spaces[0].0);
    // The types say what the parts say.
    let types = of(&all, "IFCLIGHTFIXTURETYPE");
    assert!(types[0].1.contains("'PRJ.PANEL-LED-600'") && types[1].1.contains("'GEN.LAMP-DOWNLIGHT-LED'"));
    for value in ["'TotalWattage',$,IFCPOWERMEASURE(30.),$", "'LuminousFlux',$,IFCLUMINOUSFLUXMEASURE(3600.),$", "'ArticleNumber',$,IFCIDENTIFIER('PANEL-LED-600'),$", "'Manufacturer',$,IFCLABEL('Generic'),$"] {
        assert!(of(&all, "IFCPROPERTYSINGLEVALUE").iter().any(|(_, a)| *a == value), "{value}");
    }
    // A panel hangs under the ceiling: its box of 600 by 600 by 40 mm at its place.
    let lights = openecraft_core::lighting::luminaires(&prj, 0);
    let first = of(&all, "IFCFLOWTERMINAL")[0];
    let at = &all[&refs(&all[&refs(first.1)[1]].1)[1]];
    let point = &all[&refs(&at.1)[0]].1;
    assert_eq!(*point, format!("({},{},{})", real(lights[0].at[0]), real(-lights[0].at[1]), real(lights[0].height)));
    assert!(of(&all, "IFCRECTANGLEPROFILEDEF").iter().any(|(_, a)| a.ends_with(",600.,600.")));
}

#[test]
fn rooms_on_no_level_and_levels_above_each_other_get_their_storeys() {
    let mut prj = office();
    // A second level with a room, and a room that stands on no level.
    let id = openecraft_core::panel::buildings::add_level(&mut prj, 0, None, None, None).unwrap();
    let floor = prj.layout.buildings[0].levels.iter().find(|l| l.id == id).unwrap().elevation;
    assert!(floor > 0.0);
    openecraft_core::panel::buildings::add_room(&mut prj, "+UP1", Some(id)).unwrap();
    let mut shed = openecraft_core::panel::new_room(&mut prj, "+SHED", 3000.0, 2000.0, 2400.0);
    shed.site = Some(SitePlace { x: 20_000.0, z: 0.0, angle: 0.0 });
    prj.layout.enclosures.push(shed);
    let ifc = rooms_ifc(&prj, "rooms.ifc");
    let all = entities(&ifc);
    assert_eq!([of(&all, "IFCBUILDING").len(), of(&all, "IFCBUILDINGSTOREY").len(), of(&all, "IFCSPACE").len()], [2, 3, 5]);
    // The upper storey has its floor at the elevation of the level.
    let storeys = of(&all, "IFCBUILDINGSTOREY");
    assert!(storeys[1].1.ends_with(&format!(",.ELEMENT.,{}", real(floor))), "{}", storeys[1].1);
    let placed = &all[&refs(&all[&refs(storeys[1].1)[1]].1)[1]];
    assert!(all[&refs(&placed.1)[0]].1.ends_with(&format!(",{})", real(floor))));
    assert!(of(&all, "IFCSPACE").iter().any(|(_, a)| a.contains("'+UP1'")) && of(&all, "IFCSPACE").iter().any(|(_, a)| a.contains("'+SHED'")));
    assert!(of(&all, "IFCBUILDING")[1].1.contains("'Building'"));
    // A project without rooms is still a file with a building and a storey.
    let bare = Project::default();
    let all = entities(&rooms_ifc(&bare, "none.ifc"));
    assert_eq!([of(&all, "IFCBUILDING").len(), of(&all, "IFCBUILDINGSTOREY").len(), of(&all, "IFCSPACE").len()], [1, 1, 0]);
}
