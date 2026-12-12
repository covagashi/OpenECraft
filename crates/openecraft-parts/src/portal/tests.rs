use super::*;
use crate::Mesh3d;

fn part(number: &str, manufacturer: &str, group: &str, tech: &str) -> Part {
    Part { number: number.into(), manufacturer: manufacturer.into(), group: group.into(), tech_data: tech.into(), ..Default::default() }
}

fn parts() -> Vec<Part> {
    vec![
        Part { voltage: "24 V DC".into(), catalog: "abb_2026".into(), ..part("ABB.K1", "ABB", "Relays, contactors", "Poles: 3") },
        Part { voltage: "230 V AC".into(), ..part("ABB.K2", "ABB", "Relays, contactors", "Poles: 4") },
        Part { voltage: "24 V DC".into(), ..part("SIE.K3", "Siemens", "Relays, contactors", "Poles: 3\nWidth class: 45 mm") },
        Part { lifecycle: Lifecycle::Discontinued, successor: "SIE.Q2".into(), ..part("SIE.Q1", "Siemens", "Protection devices", "") },
    ]
}

fn values(f: &Facet) -> Vec<(&str, usize)> {
    f.values.iter().map(|v| (v.value.as_str(), v.count)).collect()
}

#[test]
fn attributes_combine_fields_and_technical_data() {
    let p = Part { voltage: " 24 V ".into(), tech_data: "Poles: 3\nno value:\nVoltage: 48 V\nfree text".into(), ..Default::default() };
    assert_eq!(attributes(&p), vec![("Voltage".to_string(), "24 V".to_string()), ("Poles".to_string(), "3".to_string())]);
}

#[test]
fn mounting_numbers_have_their_units() {
    let mut p = Part::default();
    assert!(p.mounting_data.set("Power loss", "2.5 W") && p.mounting_data.set("Clearance top", "30"));
    let a = attributes(&p);
    assert!(a.contains(&("Power loss".to_string(), "2.5 W".to_string())), "{a:?}");
    assert!(a.contains(&("Clearance top".to_string(), "30 mm".to_string())), "{a:?}");
}

#[test]
fn bundled_cross_sections_are_written_alike() {
    for p in crate::default_catalog() {
        assert!(!p.tech_data.contains(".0 mm²") && !p.tech_data.contains(" mm2"), "{}: {}", p.number, p.tech_data);
    }
}

#[test]
fn every_word_of_the_text_must_occur() {
    let q = PartQuery { q: Some("siemens relays".into()), ..Default::default() };
    assert_eq!(q.apply(&parts()).1.iter().map(|p| p.number.as_str()).collect::<Vec<_>>(), ["SIE.K3"]);
    let q = PartQuery { q: Some("abb_2026".into()), ..Default::default() };
    assert_eq!(q.apply(&parts()).0, 1);
}

#[test]
fn facets_ignore_their_own_filter() {
    let q = PartQuery { manufacturer: Some("abb".into()), ..Default::default() };
    let r = q.search(&parts(), 7);
    assert_eq!((r.revision, r.total), (7, 2));
    // All manufacturers stay selectable …
    assert_eq!(values(r.facet("manufacturer").unwrap()), [("ABB", 2), ("Siemens", 2)]);
    // … the other facets count the ABB parts only.
    assert_eq!(values(r.facet("group").unwrap()), [("Relays, contactors", 2)]);
    assert_eq!(values(r.facet("Voltage").unwrap()), [("24 V DC", 1), ("230 V AC", 1)]);
    assert_eq!(values(r.facet("lifecycle").unwrap()), [("Active", 2)]);
}

#[test]
fn attribute_filters_and_facets() {
    let q = PartQuery { attributes: vec![("voltage".into(), "24 v dc".into()), ("Poles".into(), "3".into())], ..Default::default() };
    let r = q.search(&parts(), 1);
    assert_eq!(r.parts.iter().map(|p| p.number.as_str()).collect::<Vec<_>>(), ["ABB.K1", "SIE.K3"]);
    // Poles facet: all 24 V parts, whatever their poles.
    assert_eq!(values(r.facet("Poles").unwrap()), [("3", 2)]);
    assert_eq!(values(r.facet("Voltage").unwrap()), [("24 V DC", 2)]);
    // Most frequent attributes first.
    assert_eq!(r.attributes.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["Poles", "Voltage", "Width class"]);
}

#[test]
fn lifecycle_numbers_and_revision_filters() {
    let mut list = parts();
    list[1].revision = 5;
    let q = PartQuery { lifecycle: Some(Lifecycle::Discontinued), ..Default::default() };
    assert_eq!(q.apply(&list).1[0].number, "SIE.Q1");
    let q = PartQuery { numbers: vec!["ABB.K2".into(), "X".into()], ..Default::default() };
    assert_eq!(q.apply(&list).0, 1);
    let q = PartQuery { changed_since: Some(4), ..Default::default() };
    assert_eq!(q.apply(&list).1[0].number, "ABB.K2");
    let q = PartQuery { top_group: Some(TopGroup::Fluid), ..Default::default() };
    assert_eq!(q.apply(&list).0, 0);
}

#[test]
fn sorting_paging_and_brief_results() {
    let mut list = parts();
    list[0].price = 9.0;
    list[2].price = 1.0;
    list[0].model_3d = Some(Default::default());
    let q = PartQuery { sort: Sort::Price, descending: true, limit: Some(2), brief: true, ..Default::default() };
    let (total, page) = q.apply(&list);
    assert_eq!(total, 4);
    assert_eq!(page.iter().map(|p| p.number.as_str()).collect::<Vec<_>>(), ["ABB.K1", "SIE.K3"]);
    assert!(page[0].model_3d.is_none());
}

#[test]
fn update_check_finds_newer_and_discontinued_parts() {
    let mut local = parts();
    for p in &mut local {
        p.revision = 3;
    }
    local.push(part("OWN.X", "Own", "", ""));
    let mut remote = local.clone();
    remote[0].description = "new".into();
    remote[0].revision = 4;
    // Local change after the server version: kept.
    local[1].description = "mine".into();
    remote[3].lifecycle = Lifecycle::Discontinued;
    remote[3].revision = 4;
    local[3].lifecycle = Lifecycle::Active;
    remote.remove(2);
    remote.pop();
    let updates = check_updates(&local, &remote);
    let found: Vec<(&str, UpdateKind)> = updates.iter().map(|u| (u.number.as_str(), u.kind)).collect();
    assert_eq!(found, [("ABB.K1", UpdateKind::Changed), ("SIE.K3", UpdateKind::Removed), ("SIE.Q1", UpdateKind::Discontinued)]);
    assert_eq!(updates[2].successor, "SIE.Q2");
    assert_eq!(apply_updates(&mut local, &remote, &updates), 2);
    assert_eq!(local[0].description, "new");
    assert!(local.iter().any(|p| p.number == "SIE.K3"));
    assert!(check_updates(&local, &remote).iter().all(|u| u.kind == UpdateKind::Removed));
}

#[test]
fn an_update_without_a_rating_keeps_the_rating_entered_locally() {
    // A portal without technical data (the EPLAN Data Portal) publishes a new revision
    // without voltage and current: the rating typed into the parts table stays.
    let mut local = vec![Part { revision: 1, voltage: "400 V AC".into(), current: "16 A".into(), ..part("EPL.Q1", "Siemens", "", "") }];
    let mut remote = vec![Part { revision: 2, description: "new".into(), ..part("EPL.Q1", "Siemens", "", "") }];
    let updates = check_updates(&local, &remote);
    assert_eq!(apply_updates(&mut local, &remote, &updates), 1);
    assert_eq!((local[0].description.as_str(), local[0].voltage.as_str(), local[0].current.as_str()), ("new", "400 V AC", "16 A"));
    // A rating the server does publish wins.
    remote[0].revision = 3;
    remote[0].current = "20 A".into();
    let updates = check_updates(&local, &remote);
    assert_eq!(apply_updates(&mut local, &remote, &updates), 1);
    assert_eq!(local[0].current, "20 A");
}

#[test]
fn a_part_with_a_rating_entered_locally_is_not_newer_when_only_the_rating_differs() {
    // An EPLAN part without an update date has revision 0 on both sides: once the rating
    // typed into the parts table is the only difference, the update check stays silent.
    let local = vec![Part { voltage: "400 V AC".into(), current: "16 A".into(), ..part("EPL.Q1", "Siemens", "", "") }];
    let mut remote = vec![part("EPL.Q1", "Siemens", "", "")];
    assert!(check_updates(&local, &remote).is_empty());
    // Another difference still reports it, and applying it keeps the rating.
    remote[0].description = "new".into();
    let mut local = local;
    let updates = check_updates(&local, &remote);
    assert_eq!(updates.len(), 1);
    assert_eq!(apply_updates(&mut local, &remote, &updates), 1);
    assert_eq!((local[0].description.as_str(), local[0].current.as_str()), ("new", "16 A"));
    assert!(check_updates(&local, &remote).is_empty());
}

#[test]
fn manufacturers_edit_their_own_parts_only() {
    let user = |role, m: &str| User { name: "u".into(), role, manufacturer: m.into(), ..Default::default() };
    assert!(user(Role::Manufacturer, "ABB").may_edit("abb "));
    assert!(!user(Role::Manufacturer, "ABB").may_edit("Siemens"));
    assert!(!user(Role::Manufacturer, "").may_edit(""));
    assert!(user(Role::Editor, "").may_edit("Siemens"));
    assert!(!user(Role::Reader, "ABB").may_edit("ABB"));
    assert!(Role::Admin > Role::Editor && Role::Editor > Role::Manufacturer);
}

#[test]
fn roles_give_rights() {
    use crate::access::{Grant, Policy, Right, Subject, SERVER};
    let maker = User { name: "max".into(), role: Role::Manufacturer, manufacturer: "ABB".into(), groups: vec!["corp:Purchasing".into()], ..Default::default() };
    let access = maker.access();
    assert!(access.allows(SERVER, PartsRight::Read));
    assert!(access.allows("ABB", PartsRight::EditCatalogs));
    assert!(!access.allows("Siemens", PartsRight::DeleteParts));
    assert!(!access.allows(SERVER, PartsRight::Administer));
    let policy = Policy::<PartsRight> { grants: vec![Grant::new(Subject::Group("corp:Purchasing".into()), "editor", "Sie*")], ..Default::default() };
    assert!(policy.access(&maker.identity(), &maker.grants()).allows("Siemens", PartsRight::DeleteParts));
    for role in Role::ALL {
        assert_eq!(PartsRight::role(role.name()), Some(role.rights()));
    }
    assert_eq!(PartsRight::ROLES, Role::ALL.map(Role::name));
    let admin = User { role: Role::Admin, ..Default::default() };
    assert!(admin.access().allows(SERVER, PartsRight::Administer));
}

#[test]
fn attachment_kinds_and_media_types() {
    assert_eq!(AttachmentKind::guess("K1 datasheet.PDF"), AttachmentKind::Datasheet);
    assert_eq!(AttachmentKind::guess("manual_de.pdf"), AttachmentKind::Manual);
    assert_eq!(AttachmentKind::guess("model.stp"), AttachmentKind::Model3d);
    assert_eq!(AttachmentKind::guess("contactor.x_t"), AttachmentKind::Model3d);
    assert_eq!(AttachmentKind::guess("Contactor.SC"), AttachmentKind::Model3d);
    assert_eq!(AttachmentKind::guess("motor-macros.json"), AttachmentKind::Macro);
    assert_eq!(AttachmentKind::guess("photo.jpeg"), AttachmentKind::Image);
    assert_eq!(content_type("a.PDF"), "application/pdf");
    assert_eq!(content_type("noext"), "application/octet-stream");
}

#[test]
fn keys_and_catalog_ids() {
    for l in Lifecycle::ALL {
        assert_eq!(lifecycle_from_key(&format!("{l:?}")), Some(l));
    }
    assert_eq!(top_group_from_key("Process"), Some(TopGroup::Process));
    assert_eq!(catalog_id(" ABB Contactors 2026! "), "abb_contactors_2026");
}

#[test]
fn roles_and_file_kinds_are_read_in_either_case() {
    assert_eq!(serde_json::from_str::<Role>(r#""editor""#).unwrap(), Role::Editor);
    assert_eq!(serde_json::from_str::<Role>(r#""Editor""#).unwrap(), Role::Editor);
    assert_eq!(serde_json::from_str::<AttachmentKind>(r#""model3d""#).unwrap(), AttachmentKind::Model3d);
    assert_eq!(serde_json::to_string(&Role::Admin).unwrap(), r#""Admin""#);
}

/// The search as it was written before it read text and attributes once per part:
/// every facet filters all parts again. Must give the same result.
fn search_by_reference(q: &PartQuery, parts: &[Part], revision: u64) -> SearchResult {
    let mut hits: Vec<&Part> = parts.iter().filter(|p| q.matches(p)).collect();
    q.sort(&mut hits);
    let total = hits.len();
    let facets = FACETS
        .iter()
        .map(|name| Facet { name: name.to_string(), values: count(parts.iter().filter(|p| q.matches_except(p, Skip::Facet(name))).map(|p| facet_value(p, name))) })
        .collect();
    let mut frequency: BTreeMap<String, (String, usize)> = BTreeMap::new();
    for p in &hits {
        for (k, _) in search_attributes(p, Has::of(p)) {
            tally(&mut frequency, &k, 1);
        }
    }
    for (k, _) in &q.attributes {
        frequency.entry(k.to_lowercase()).or_insert((k.clone(), usize::MAX));
    }
    let mut names: Vec<(String, usize)> = frequency.into_values().collect();
    names.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let attributes = names
        .into_iter()
        .take(MAX_ATTRIBUTE_FACETS)
        .map(|(name, _)| {
            let values = count(parts.iter().filter(|p| q.matches_except(p, Skip::Attribute(&name))).filter_map(|p| {
                search_attributes(p, Has::of(p)).into_iter().find(|(k, _)| k.eq_ignore_ascii_case(&name)).map(|(_, v)| v)
            }));
            Facet { name, values }
        })
        .collect();
    SearchResult { revision, total, offset: q.offset.unwrap_or(0), parts: q.page(hits), facets, attributes }
}

#[test]
fn search_counts_like_the_reference() {
    let queries = [
        PartQuery::default(),
        PartQuery { q: Some("abb".into()), ..Default::default() },
        PartQuery { q: Some("relays 24".into()), ..Default::default() },
        PartQuery { manufacturer: Some("siemens".into()), ..Default::default() },
        PartQuery { group: Some("Relays, contactors".into()), attributes: vec![("Poles".into(), "3".into())], ..Default::default() },
        PartQuery { attributes: vec![("Voltage".into(), "24 V DC".into()), ("Poles".into(), "3".into())], ..Default::default() },
        PartQuery { lifecycle: Some(Lifecycle::Discontinued), ..Default::default() },
        PartQuery { numbers: vec!["ABB.K2".into(), "SIE.Q1".into()], ..Default::default() },
        PartQuery { changed_since: Some(0), sort: Sort::Manufacturer, descending: true, offset: Some(1), limit: Some(2), ..Default::default() },
        PartQuery { catalog: Some("ABB_2026".into()), brief: true, ..Default::default() },
    ];
    let parts: Vec<Part> = parts().into_iter().enumerate().map(|(i, p)| Part { revision: i as u64, ..p }).collect();
    for q in queries {
        assert_eq!(q.search(&parts, 3), search_by_reference(&q, &parts, 3), "{q:?}");
    }
}

#[test]
fn sorting_by_keys_orders_like_the_comparison() {
    let numbers = ["A-10", "A-9", "A-01", "A-1", "a-1", "B", "", "10", "9x", "x9", "-K2", "-K10", "A-1-2", "A-1-10", "\u{c4}-1", "18446744073709551616"];
    let mut parts: Vec<Part> = Vec::new();
    for (i, n) in numbers.iter().enumerate() {
        let price = [1.0, -0.0, 0.0, -2.5, f32::NAN, 1.0][i % 6];
        parts.push(Part { number: n.to_string(), manufacturer: ["Acme", "acme", "Beta"][i % 3].into(), description: ["relay", "Fuse", ""][i % 3].into(), price, modified: (i % 4) as u64, ..Default::default() });
    }
    for sort in [Sort::Number, Sort::Manufacturer, Sort::Description, Sort::Price, Sort::Modified] {
        for descending in [false, true] {
            let q = PartQuery { sort, descending, ..Default::default() };
            let mut by_keys: Vec<&Part> = parts.iter().collect();
            q.sort(&mut by_keys);
            let mut by_cmp: Vec<&Part> = parts.iter().collect();
            by_cmp.sort_by(|a, b| q.compare(a, b));
            if descending {
                by_cmp.reverse();
            }
            let n = |v: &[&Part]| v.iter().map(|p| p.number.clone()).collect::<Vec<_>>();
            assert_eq!(n(&by_keys), n(&by_cmp), "{sort:?} {descending}");
        }
    }
    for a in numbers {
        for b in numbers {
            assert_eq!(crate::text::NaturalKey::new(a).cmp(&crate::text::NaturalKey::new(b)), crate::text::natural_cmp(a, b), "{a} {b}");
        }
    }
}

#[test]
fn series_of_type_numbers() {
    let cases = [
        ("3RT2015-1BB41", Some("3RT20")),
        ("3KD3034-0NE40-0", Some("3KD30")),
        ("NA1-3200A-3200A-M/4", Some("NA1")),
        ("NM8S-630R/315/3/M", Some("NM8S")),
        ("3G3MX2-AB004-P-E", Some("3G3MX2")),
        ("FB 10- 8", Some("FB")),
        ("ÖLFLEX® CLASSIC 100", Some("ÖLFLEX")),
        ("SZ.2327000", Some("SZ")),
        ("CL09D400MWJ", Some("CL09")),
        ("140EHC10500", Some("140EHC")),
        ("20F", Some("20F")),
        ("a22l-gg", Some("A22L")),
        ("", None),
        ("  ", None),
    ];
    for (type_number, expected) in cases {
        assert_eq!(series(type_number).as_deref(), expected, "{type_number}");
    }
}

#[test]
fn technical_values_without_content_are_left_out() {
    let p = Part {
        voltage: r"$(MD_MACROS)\OEZ\CONTEO_OD-SM1".into(),
        current: "-".into(),
        power: "&le; 0.2".into(),
        tech_data: "Colour: $(MD_MACROS)\\Wieland\\x.ema\nMounting holes: : 2,33; 48,45\nNC contacts: 0\nPoles: ?\nRated current: 32 A".into(),
        ..Default::default()
    };
    // `0` is data ("no NC contact"), `-` and `?` are placeholders.
    assert_eq!(
        attributes(&p),
        vec![
            ("Power".to_string(), "≤ 0.2".to_string()),
            ("Mounting holes".to_string(), "2,33; 48,45".to_string()),
            ("NC contacts".to_string(), "0".to_string()),
            ("Rated current".to_string(), "32 A".to_string())
        ]
    );
}

#[test]
fn the_search_filters_by_series_and_by_what_parts_have() {
    let with_3d = Part {
        type_number: "3RT2015-1BB41".into(),
        model_3d: Some(Mesh3d { triangles: vec![[0, 1, 2]], vertices: vec![[0.0; 3]; 3], ..Default::default() }.into()),
        eplan_macro: r"$(MD_MACROS)\Siemens\3RT2015.ema".into(),
        ..part("SIE.3RT2015-1BB41", "SIE", "Relays, contactors", "")
    };
    let with_sheet = Part { type_number: "3RT2016-1BB41".into(), datasheet: "https://example.com/3RT2016.pdf".into(), ..part("SIE.3RT2016-1BB41", "SIE", "Relays, contactors", "") };
    let other = Part { type_number: "3RV2011-1AA10".into(), ..part("SIE.3RV2011-1AA10", "SIE", "Protection devices", "Datasheet: 3RV2 manual") };
    let all = vec![with_3d, with_sheet, other];
    let r = PartQuery::default().search(&all, 1);
    let values = |name: &str| r.attributes.iter().find(|f| f.name == name).map(|f| f.values.iter().map(|v| (v.value.clone(), v.count)).collect::<Vec<_>>());
    assert_eq!(values(SERIES), Some(vec![("3RT20".to_string(), 2), ("3RV20".to_string(), 1)]));
    assert_eq!(values(HAS_3D), Some(vec![(YES.to_string(), 1)]));
    assert_eq!(values(HAS_DATASHEET), Some(vec![(YES.to_string(), 1)]));
    assert_eq!(values(HAS_MACRO), Some(vec![(YES.to_string(), 1)]));
    assert_eq!(values(HAS_2D), None, "no part has a 2D view: no filter");

    let q = PartQuery { attributes: vec![(SERIES.into(), "3rt20".into()), (HAS_3D.into(), YES.into())], ..Default::default() };
    let r = q.search(&all, 1);
    assert_eq!(r.parts.iter().map(|p| p.number.as_str()).collect::<Vec<_>>(), ["SIE.3RT2015-1BB41"]);
    assert_eq!(q.apply(&all).0, 1, "the list filters alike");
    // Told by `search_with` (parts without models, as the server keeps them).
    let slim: Vec<Part> = all.iter().map(|p| Part { model_3d: None, ..p.clone() }).collect();
    assert_eq!(q.search_with(&slim, 1, |i| Has::of(&all[i])).total, 1);
    assert_eq!(q.search(&slim, 1).total, 0);
    let numbers = |(n, parts): (usize, Vec<Part>)| (n, parts.into_iter().map(|p| p.number).collect::<Vec<_>>());
    assert_eq!(numbers(q.apply_with(&slim, |i| Has::of(&all[i]))), numbers(q.apply(&all)), "the list told alike");
}

/// A part's own Series line (the connectors of the bundled catalog) wins over the
/// series read from its type number.
#[test]
fn a_parts_own_series_wins_over_the_derived_one() {
    let gx12 = Part { type_number: "CON-GX12-2M".into(), ..part("CON-GX12-2M", "Generic", "Connectors", "Series: GX12\nPoles: 2") };
    let rj45 = Part { type_number: "CON-RJ45-8".into(), ..part("CON-RJ45-8", "Generic", "Connectors", "Series: RJ45") };
    let plain = Part { type_number: "CON-X-1".into(), ..part("CON-X-1", "Generic", "Connectors", "") };
    let all = vec![gx12, rj45, plain];
    let r = PartQuery::default().search(&all, 1);
    let series = r.attributes.iter().find(|f| f.name == SERIES).unwrap();
    assert_eq!(series.values.iter().map(|v| v.value.as_str()).collect::<Vec<_>>(), ["CON", "GX12", "RJ45"]);
    let q = PartQuery { attributes: vec![(SERIES.into(), "GX12".into())], ..Default::default() };
    assert_eq!(q.search(&all, 1).parts.iter().map(|p| p.number.as_str()).collect::<Vec<_>>(), ["CON-GX12-2M"]);
}

/// Of more values than a facet lists, the most frequent are kept (in natural order).
#[test]
fn a_long_facet_keeps_its_most_frequent_values() {
    let mut values: Vec<String> = (0..200).map(|i| format!("M{i:03}")).collect();
    values.extend(std::iter::repeat_n("Z-frequent".to_string(), 5));
    let counted = count(values.into_iter());
    assert_eq!(counted.len(), MAX_FACET_VALUES);
    assert!(counted.iter().any(|v| v.value == "Z-frequent" && v.count == 5), "kept although last in the alphabet");
    assert!(counted.windows(2).all(|w| natural_cmp(&w[0].value, &w[1].value).is_le()));
}

#[test]
fn light_distributions_are_files_of_their_own_kind_and_left_out_of_brief_parts() {
    assert_eq!(AttachmentKind::guess("Downlight 7W.LDT"), AttachmentKind::Photometry);
    assert_eq!(AttachmentKind::guess("panel.ies"), AttachmentKind::Photometry);
    assert!(AttachmentKind::ALL.contains(&AttachmentKind::Photometry));
    assert_eq!(serde_json::from_str::<AttachmentKind>("\"photometry\"").unwrap(), AttachmentKind::Photometry);
    let part = Part { number: "L1".into(), photometry: Some(crate::Photometry::diffuse(1000.0).into()), ..Default::default() };
    assert!(brief(&part).photometry.is_none());
    // Stored with the part; a part without one writes no key.
    let json = serde_json::to_string(&part).unwrap();
    assert_eq!(serde_json::from_str::<Part>(&json).unwrap(), part);
    assert!(!serde_json::to_string(&Part::default()).unwrap().contains("photometry"));
}
