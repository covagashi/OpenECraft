#![allow(unused_imports)]
use openecraft_core::symlib::ema::*;
// uses of the module
use openecraft_core::symlib::{UserPin, UserSymbol};
use openecraft_core::geom::{p, P};
use openecraft_core::symbols::{Anchor, Prim};
use openecraft_parts::xml::{self, Element};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use openecraft_core::symlib::ema::connections::Connections;
use openecraft_core::symlib::ema::placeholder::Placeholder;
use openecraft_core::symlib::ema::transfer::Transfer;

#[test]
fn vendor_neutral_part_assignment_uses_the_project_symbol() {
    let mut prj = openecraft_core::model::Project::default();
    prj.symbols.push(openecraft_core::symlib::UserSymbol {
        key: "user:vendor_part".into(),
        pins: vec![openecraft_core::symlib::UserPin { pos: p(0., 0.), label: "11".into(), internal: false }],
        ..Default::default()
    });
    let part = openecraft_parts::Part { number: "vendor.part".into(), symbol: "user:vendor_part".into(), ..Default::default() };
    let (key, pins) = part_symbol(&mut prj, &part, None).unwrap();
    assert_eq!(key, "user:vendor_part");
    assert_eq!(pins, vec!["11"]);
}

#[test]
fn repeating_a_card_uses_each_channel_then_starts_a_new_device() {
    use openecraft_core::{model::Project, ops, parts};
    let mut source = String::from(r#"<EplanPxfRoot Name="Card" Type="WindowMacro">"#);
    let pins = ["1", "5", "2", "6", "3", "7", "4", "8"];
    for (i, pin) in pins.iter().enumerate() {
        let channel = i + 1;
        source.push_str(&format!(r#"<MacroVariant MacroFuncType="1" VariantId="{i}" ReferencePoint="0/0/0">
        <ESymLib ID="0" Name="SPECIAL"/><O4><O26>
        <O17 A1261="0" A1262="13" A1263="0" A1381="300" A1382="3" A1383="7" A185="GND"><S61x183 A1061="1"/><S40x1201 A762="8/0"/></O17>
        <O17 A1261="0" A1262="13" A1263="0" A1381="300" A1382="1" A1383="2" A185="{pin}"><S61x183 A1061="1"/><P11 P20405="BOOL" P20407="Channel {channel}"/></O17>
        </O26></O4></MacroVariant>"#));
    }
    source.push_str("</EplanPxfRoot>");
    let vs = decode(&source).unwrap();
    let part = parts::Part { number: "Card".into(), eplan_variants: vs.iter().map(|v| serde_json::json!(v).into()).collect(), ..Default::default() };
    let other = parts::Part { number: "Other".into(), ..part.clone() };
    let db = parts::PartsDb { parts: vec![part.clone(), other.clone()] };
    let mut prj = Project::new_default();
    let mut tags = Vec::new();
    for (k, (article, i)) in (0..9).map(|i| (&part, i % 8)).chain(std::iter::once((&other, 0))).enumerate() {
        let (key, physical) = part_symbol(&mut prj, article, None).unwrap();
        let def = prj.symbol(key).unwrap();
        let ctx = ops::PlaceCtx { plc_article: Some(article.number.clone()), ..Default::default() };
        let inst = ops::new_symbol(&mut prj, 0, &ctx, &def, p(40., 40.), 0, false);
        // A new card starts after the bytes of the cards before it.
        assert_eq!(inst.label, format!("I{}.{i}", k.saturating_sub(7)));
        assert_eq!(def.plc_channel.as_ref().unwrap().signal_terminal(), Some(pins[i]));
        assert_eq!(physical, ["GND", pins[i]]);
        parts::assign_placed_part(&mut prj, &db, key, &inst.tag, &article.number);
        tags.push(inst.tag.clone());
        prj.pages[0].symbols.push(inst);
    }
    assert!(tags[..8].iter().all(|t| *t == tags[0]));
    assert_ne!(tags[0], tags[8]);
    assert_ne!(tags[8], tags[9]);
    assert!(prj.devices.values().all(|d| d.parts.len() == 1 && d.parts[0].count == 1));
    let mut loose = Project::new_default();
    import_project(&mut loose, &vs);
    for i in 0..9 {
        let key = loose.next_picker_symbol(&vs[0].symbol.key).unwrap();
        let def = loose.symbol(key).unwrap();
        let s = ops::new_symbol(&mut loose, 0, &Default::default(), &def, p(40., 40.), 0, false);
        assert_eq!(s.label, format!("I{}.{}", i / 8, i % 8));
        loose.pages[0].symbols.push(s);
    }
    assert_ne!(loose.pages[0].symbols[0].tag, loose.pages[0].symbols[8].tag);
}

/// A card with two channels of one PLC family.
fn two_channel_card() -> String {
    let mut source = String::from(r#"<EplanPxfRoot Name="Card" Type="WindowMacro">"#);
    for (i, pin) in ["1", "5"].iter().enumerate() {
        let channel = i + 1;
        source.push_str(&format!(r#"<MacroVariant MacroFuncType="1" VariantId="{i}" ReferencePoint="0/0/0">
        <ESymLib ID="0" Name="SPECIAL"/><O4><O26>
        <O17 A1261="0" A1262="13" A1263="0" A1381="300" A1382="3" A1383="7" A185="GND"><S61x183 A1061="1"/><S40x1201 A762="8/0"/></O17>
        <O17 A1261="0" A1262="13" A1263="0" A1381="300" A1382="1" A1383="2" A185="{pin}"><S61x183 A1061="1"/><P11 P20405="BOOL" P20407="Channel {channel}"/></O17>
        </O26></O4></MacroVariant>"#));
    }
    source.push_str("</EplanPxfRoot>");
    source
}

#[test]
fn part_symbol_ready_agrees_with_part_symbol_for_the_channels_of_a_card() {
    use openecraft_core::{model::Project, ops, parts};
    let source = two_channel_card();
    let vs = decode(&source).unwrap();
    let part = parts::Part { number: "Card".into(), eplan_variants: vs.iter().map(|v| serde_json::json!(v).into()).collect(), ..Default::default() };
    let db = parts::PartsDb { parts: vec![part.clone()] };
    let mut prj = Project::new_default();
    assert_eq!(part_symbol_ready(&prj, &part, None), Ready::NeedsInstall);
    let first = part_symbol(&mut prj.clone(), &part, None).unwrap();
    // The channel it places is there, its sibling is not: still an install.
    let own: Vec<Variant> = decode(&source).unwrap().into_iter().filter(|v| v.symbol.key == first.0).collect();
    assert_eq!(own.len(), 1);
    install(&mut prj.symbols, &own);
    assert_eq!(part_symbol_ready(&prj, &part, None), Ready::NeedsInstall);
    assert_eq!(part_symbol(&mut prj, &part, None), Some(first.clone()));
    assert!(vs.iter().all(|v| prj.symbol(&v.symbol.key).is_some()), "the sibling came in");
    assert_eq!(part_symbol_ready(&prj, &part, None), Ready::Symbol(Some(first.clone())));
    // The first channel placed: both pick the other one, without installing anything.
    let def = prj.symbol(first.0).unwrap();
    let ctx = ops::PlaceCtx { plc_article: Some(part.number.clone()), ..Default::default() };
    let inst = ops::new_symbol(&mut prj, 0, &ctx, &def, p(40., 40.), 0, false);
    parts::assign_placed_part(&mut prj, &db, first.0, &inst.tag, &part.number);
    prj.pages[0].symbols.push(inst);
    let Ready::Symbol(Some(next)) = part_symbol_ready(&prj, &part, None) else { panic!("both channels are installed") };
    assert_ne!(next.0, first.0);
    let mut placed = prj.clone();
    assert_eq!(part_symbol(&mut placed, &part, None), Some(next));
    assert_eq!(placed.symbols, prj.symbols, "nothing to install");
}

#[test]
fn install_changes_says_whether_install_would_change_the_definitions() {
    let vs = decode(&two_channel_card()).unwrap();
    let mut symbols: Vec<UserSymbol> = Vec::new();
    assert!(install_changes(&symbols, &vs));
    install(&mut symbols, &vs);
    assert!(!install_changes(&symbols, &vs), "all there in their revision");
    // An older unedited definition is refreshed.
    let mut older = symbols.clone();
    older[0].name.push_str(" (older)");
    restamp(&mut older[0]);
    assert!(install_changes(&older, &vs));
    install(&mut older, &vs);
    assert_eq!(older, symbols);
    // An edited one is kept.
    let mut edited = symbols.clone();
    edited[0].name.push_str(" (edited)");
    assert!(!install_changes(&edited, &vs));
    // A missing one comes in.
    assert!(install_changes(&symbols[..1], &vs));
}

#[test]
fn a_symbol_moved_in_its_library_is_still_refreshed_and_keeps_its_place() {
    let vs = decode(&two_channel_card()).unwrap();
    let mut older: Vec<UserSymbol> = Vec::new();
    install(&mut older, &vs);
    older[0].name.push_str(" (older)");
    restamp(&mut older[0]);
    older[0].sort_key = "V".into();
    let mut prj = openecraft_core::model::Project::new_default();
    prj.symbols.extend(older.clone());
    assert!(install_changes(&older, &vs), "a place is no edit");
    install(&mut older, &vs);
    import_project(&mut prj, &vs);
    for list in [&older[..], &prj.symbols[..]] {
        assert!(!list[0].name.ends_with("(older)"));
        assert_eq!(list[0].sort_key, "V");
    }
    assert!(!install_changes(&older, &vs));
}

#[test]
fn analog_pair_is_one_symbolic_channel_even_when_the_reference_comes_first() {
    use openecraft_core::{model::Project, netlist::Netlist, ops, plc};
    let source = r#"<EplanPxfRoot Name="Analog" Type="WindowMacro"><MacroVariant MacroFuncType="1" VariantId="0" ReferencePoint="0/0/0">
    <ESymLib ID="0" Name="SPECIAL"/><O4><O26>
    <O17 A1261="0" A1262="13" A1263="0" A1381="300" A1382="3" A1383="7" A185="9" A186="U1-"><S61x183 A1061="1"/><P11 P20407="AI Standard Channel 1.Value"/><S40x1201 A762="8/0"/></O17>
    <O17 A1261="0" A1262="13" A1263="0" A1381="300" A1382="1" A1383="4" A185="1" A186="U1+"><S61x183 A1061="1"/><P11 P20405="INT" P20407="AI Standard Channel 1.Value"/></O17>
    </O26></O4></MacroVariant></EplanPxfRoot>"#;
    for (code, kind) in [("4", "AI"), ("5", "AO")] {
        let vs = decode(&source.replace("A1383=\"4\"", &format!("A1383=\"{code}\""))).unwrap();
        let mut prj = Project::new_default();
        import_project(&mut prj, &vs);
        let def = prj.symbol(&vs[0].symbol.key).unwrap();
        let s = ops::new_symbol(&mut prj, 0, &Default::default(), &def, p(40., 40.), 0, false);
        assert_eq!(s.pins, ["9", "1"]);
        assert_eq!(s.label, "U1");
        let tag = s.tag.clone();
        prj.pages[0].symbols.push(s);
        assert_eq!(plc::readdress(&mut prj, &tag), 0);
        let nl = Netlist::build(&prj, true);
        let points = plc::points(&prj, &nl);
        assert_eq!(points.len(), 1);
        assert_eq!(points[0].io_kind(), kind);
        assert_eq!(points[0].terminal, "1");
        assert!(plc::twincat_gvl(&prj, &nl).contains("* : INT;"));
        assert!(def.bridges.is_empty());
        let mut second = prj.pages[0].symbols[0].clone();
        second.id = prj.new_id();
        second.tag = "-A2".into();
        second.function_text = "Pressure".into();
        prj.pages[0].symbols[0].function_text = "Temperature".into();
        prj.pages[0].symbols.push(second);
        openecraft_core::plc_hw::auto_configure(&mut prj, false);
        let net = Netlist::build(&prj, true);
        let table = plc::symbol_table(&prj, &net);
        for s in &mut prj.pages[0].symbols { s.function_text.clear(); }
        assert_eq!(plc::import_symbol_table(&mut prj, &table).unwrap(), 2);
        assert_eq!(prj.pages[0].symbols[0].function_text, "Temperature");
        assert_eq!(prj.pages[0].symbols[1].function_text, "Pressure");
        assert_eq!(plc::import_symbol_table(&mut prj, "Address;Comment\nU1;Unqualified").unwrap(), 0);
    }
    let different = source.replacen("Channel 1.Value", "Channel 2.Value", 1);
    assert!(decode(&different).unwrap()[0].symbol.plc_channel.is_none());
    let untyped = source.replace("P20405=\"INT\"", "").replace("AI Standard Channel 1.Value", "Ch1 Sample 0.Ch1 Value");
    let vs = decode(&untyped).unwrap();
    let channel = vs[0].symbol.plc_channel.as_ref().unwrap();
    assert_eq!(channel.designation, "U1");
    assert!(channel.analog.as_ref().unwrap().data_type.is_empty());
    let unnumbered = source.replace("AI Standard Channel 1.Value", "AI Standard");
    let single = decode(&unnumbered).unwrap();
    assert_eq!(single[0].symbol.plc_channel.as_ref().unwrap().index, 0);
    let second = unnumbered.split_once("<MacroVariant").unwrap().1.split_once("</MacroVariant>").unwrap().0;
    let ambiguous = unnumbered.replace(
        "</EplanPxfRoot>",
        &format!("<MacroVariant{}</MacroVariant></EplanPxfRoot>", second.replace("VariantId=\"0\"", "VariantId=\"1\"").replace("U1", "U2")),
    );
    assert!(decode(&ambiguous).unwrap().iter().all(|v| v.symbol.plc_channel.is_none()));
    let numbered = source.replace("AI Standard Channel 1.Value", "Ch. 2.Ch. 2 Al Inputs.Value").replace("U1+", "+I2");
    let numbered = decode(&numbered).unwrap();
    let channel = numbered[0].symbol.plc_channel.as_ref().unwrap();
    assert_eq!((&*channel.designation, channel.index), ("I2", 1));
}

#[test]
fn digital_channels_keep_their_card_bit_and_terminal_when_placed_out_of_order() {
    use openecraft_core::{model::Project, netlist::Netlist, ops, plc, unplaced};
    let source = |direction, index, pin| {
        format!(
            r#"<MacroVariant MacroFuncType="1" VariantId="{index}" ReferencePoint="0/0/0">
        <ESymLib ID="0" Name="SPECIAL"/><O4><O26><O17 A1261="0" A1262="13" A1263="0" A1381="300" A1382="1" A1383="{direction}" A185="{pin}">
        <S61x183 A1061="1"/><P11 P20405="BOOL" P20407="Channel {index}" P20011="??_??@Sensor;"/><S53x5 A501="0/0" A771="20400"/>
        </O17></O26></O4></MacroVariant>"#
        )
    };
    for (direction, input, prefix) in [(2, true, "I"), (3, false, "Q")] {
        let text = format!(r#"<EplanPxfRoot Name="Card" Type="WindowMacro">{}{}</EplanPxfRoot>"#, source(direction, 1, 1), source(direction, 2, 5));
        let variants = decode(&text).unwrap();
        let mut prj = Project::new_default();
        import_project(&mut prj, &variants);
        let place = |p: &mut Project, v: &Variant, x| {
            let def = p.symbol(&v.symbol.key).unwrap();
            let s = ops::new_symbol(p, 0, &Default::default(), &def, openecraft_core::geom::p(x, 40.), 0, false);
            p.pages[0].symbols.push(s);
        };
        place(&mut prj, &variants[1], 8.);
        let card = prj.pages[0].symbols[0].tag.clone();
        assert_eq!(prj.pages[0].symbols[0].pins, ["5"]);
        assert_eq!(prj.pages[0].symbols[0].label, format!("{prefix}0.1"));
        assert_eq!(unplaced::plc_channels(&prj)[0].pins, ["1"]);
        place(&mut prj, &variants[0], 80.);
        assert_eq!(prj.pages[0].symbols[1].tag, card);
        assert!(unplaced::plc_channels(&prj).is_empty());
        prj.plc_cards.entry(card.clone()).or_default().start_byte = 4;
        assert_eq!(plc::readdress(&mut prj, &card), 2);
        let back: Project = serde_json::from_value(serde_json::to_value(&prj).unwrap()).unwrap();
        let points = plc::points(&back, &Netlist::build(&back, true));
        assert_eq!(points.len(), 2);
        assert!(points.iter().all(|p| p.input == input && p.function_text == "Sensor"));
        assert_eq!(points[1].address, format!("{prefix}4.1"));
        assert_eq!((&*points[1].channel, &*points[1].terminal), ("Channel 2", "5"));
        let mut legacy = Project::new_default();
        let old = decode(&text.replace("P20405=\"BOOL\"", "")).unwrap();
        import_project(&mut legacy, &old);
        place(&mut legacy, &old[1], 8.);
        let previous_tag = legacy.pages[0].symbols[0].tag.clone();
        let authored = decode(&text.replace("P20405=", "P20400=\"remote_address\" P20405=")).unwrap();
        import_project(&mut legacy, &authored);
        assert_eq!(legacy.pages[0].symbols[0].tag, previous_tag);
        assert_eq!(legacy.pages[0].symbols[0].label, "remote_address");
        legacy.pages[0].symbols[0].label = "OperatorAddress".into();
        import_project(&mut legacy, &variants);
        assert_eq!(legacy.pages[0].symbols[0].label, "OperatorAddress");
        place(&mut prj, &variants[0], 100.);
        assert_ne!(prj.pages[0].symbols[2].tag, card);
        let supply = decode(&text.replace("A1382=\"1\"", "A1382=\"2\"")).unwrap();
        assert!(supply.iter().all(|v| v.symbol.plc_channel.is_none()));
        assert!(decode(&text.replace("MacroFuncType=\"1\"", "MacroFuncType=\"4\"")).unwrap().iter().all(|v| v.symbol.plc_channel.is_none()));
    }
}

#[test]
fn placeholder_preserves_selected_set_and_escaped_values() {
    let control = r#"<O106 A1261="0" A1262="323" A1892="mode" A1896="X;Y"><P11 P19301="active"/><S114x1894 A2011="active" A2012="left\;value;."/><S109x1895 R1906="17/2"><S115x1904 A1911="511" A1913="X"/></S109x1895></O106>"#;
    let v = decode(&MACRO.replace("<O4><O26>", &format!("<O4><O26>{control}")).replace("<S31x5 ", "<S31x5 A406=\"1\" ")).unwrap();
    let state = &v[0].placeholders[0];
    assert_eq!(state.selected, "active");
    assert_eq!(state.variables, ["X", "Y"]);
    assert_eq!(state.sets[0].values, ["left;value", "."]);
    assert_eq!(state.bindings[0].object, "17/2");
    assert!(!v[0].symbol.prims.contains(&Prim::Line { a: p(2., 2.), b: p(4., -1.), dashed: false }));
}

#[test]
fn empty_multilingual_properties_stay_blank() {
    assert_eq!(display_text("??_??@;"), "");
    assert_eq!(display_text("de_DE@;en_US@;"), "");
    assert_eq!(display_text("de_DE@Eingang;??_??@Input;"), "Input");
}

const MACRO: &str = r#"<EplanPxfRoot Name="EK1100" Type="WindowMacro">
<MacroVariant MacroFuncType="1" VariantId="0" ReferencePoint="72/92/0">
<ESymLib ID="0" Name="SPECIAL"/><O4><O26>
<O5 A1="5/1"><S31x5 A531="0/0" A532="2/3"/></O5>
<O144 R9="5/1"><S40x1201 A762="74/90"/></O144>
<O17 A185="1" A186="24V" A1261="0" A1262="13" A1263="0"><S61x183 A1061="1"/><S40x1201 A762="80/84"/></O17>
<O17 A185="9" A1261="0" A1262="999" A1263="1"><S40x1201 A762="96/84"/></O17>
</O26></O4></MacroVariant>
<MacroVariant MacroFuncType="4" VariantId="0" ReferencePoint="0/0/0"/></EplanPxfRoot>"#;

#[test]
fn macro_graphics_and_known_contacts_keep_their_relative_positions() {
    let v = decode(MACRO).unwrap();
    assert_eq!(v.len(), 2);
    assert_ne!(v[0].symbol.key, v[1].symbol.key);
    assert_eq!(v[0].symbol.pins, [UserPin { pos: p(8., 4.), label: "1".into(), internal: false }]);
    assert_eq!(v[0].symbol.prims[0], Prim::Line { a: p(2., 2.), b: p(4., -1.), dashed: false });
    assert!(v[0].warnings.contains("library SPECIAL/999/1"));
    let mut symbols = Vec::new();
    assert_eq!(install(&mut symbols, &v), 1);
    symbols[0].name = "Local edit".into();
    assert_eq!(install(&mut symbols, &v), 0);
    assert_eq!(symbols[0].name, "Local edit");
}

#[test]
fn a_cable_definition_line_of_a_macro_stays_a_connection_marker() {
    let text = r#"<EplanPxfRoot Name="CableLine" Type="WindowMacro">
<MacroVariant MacroFuncType="1" VariantId="0" ReferencePoint="0/0/0">
<ESymLib ID="0" Name="SPECIAL"/><O4><O26>
<O17 A1="17/1" A1261="0" A1262="4" A1263="0"><S31x5 A531="90/180" A532="160/180"/></O17>
</O26></O4></MacroVariant>
</EplanPxfRoot>"#;
    let v = decode(text).unwrap();
    assert!(v[0].cable_lines.is_empty());
    assert!(v[0].connection_markers.iter().any(|m| m.kind == "cable definition line"), "{:?}", v[0].connection_markers);
}

#[test]
fn a_project_page_reads_its_cable_definition_lines() {
    let page = xml::parse(r#"<O4><O17 A1="17/1" A1261="0" A1262="4" A1263="0"><P150 P20013="W" P20014="1"/><S31x5 A531="90/180" A532="160/180"/></O17></O4>"#).unwrap();
    let source = Source { name: "Page", identity: "epj", mappings: &[], single_measurement: false, per_function: true, libraries: BTreeMap::from([("0", "SPECIAL")]), layers: BTreeMap::new() };
    let v = decode_variant(&page, &source, Which { function_type: 1, variant_id: 0, origin: p(0., 297.), description: String::new() }).unwrap();
    assert_eq!(v.cable_lines.len(), 1);
    let line = &v.cable_lines[0];
    assert_eq!(line.object, "17/1");
    assert_eq!(line.cable, "-W1");
    // Y up in the file, down on the page around its origin (0, 297).
    assert_eq!((line.a, line.b), (p(90., 117.), p(160., 117.)));
    // The line is no device of its own and no connection marker.
    assert!(v.devices.is_empty());
    assert!(v.connection_markers.is_empty());
}

#[test]
fn invalid_geometry_and_recursive_drawings_are_bounded() {
    assert!(decode(&MACRO.replace("72/92/0", "NaN/92/0")).is_err());
    assert!(decode(&MACRO.replace("<S31x5 A531=\"0/0\" A532=\"2/3\"/>", "<S144x5 R9=\"5/1\"/>")).is_err());
}

#[test]
fn explicit_and_inherited_drawing_strokes_survive_conversion() {
    let text = MACRO
        .replace("<ESymLib", "<O76 A1426=\"1000\" A1428=\"1\" A1427=\"1\" A1429=\"0.35\"/><ESymLib")
        .replace("A531=\"0/0\"", "A411=\"1000\" A412=\"L\" A531=\"0/0\"");
    let variant = decode(&text).unwrap();
    let Prim::Path { color, width, dashed, .. } = &variant[0].symbol.prims[0] else { panic!("Expected a styled path") };
    assert_eq!(*color, Some([255, 0, 0]));
    assert_eq!(*width, 0.35);
    assert!(*dashed);
}

#[test]
fn referenced_devices_stay_separate_and_keep_the_macro_origin() {
    let text = MACRO
        .replace("<S61x183", "<P11 P20006=\"-A1\"/><S61x183")
        .replace("<S40x1201 A762=\"96/84\"/>", "<P11 P20006=\"-A2\"/><S40x1201 A762=\"96/84\"/>");
    let list = decode(&text).unwrap();
    assert_eq!(list[0].devices.len(), 2);
    assert_eq!(list[0].devices[0].tag, "-A1");
    assert_eq!(list[0].devices[0].symbol.pins[0].pos, p(0., -4.));
    assert_eq!(list[0].devices[0].position, p(8., 8.));
    let m = openecraft_core::macros::eplan_window(&list[0]).unwrap();
    let stored = openecraft_core::macros::MacroLibrary::from_json(&serde_json::to_string(&m).unwrap()).unwrap();
    let clip = stored.macros[0].resolve(&Default::default());
    let mut target = openecraft_core::model::Project::new_default();
    openecraft_core::ops::paste(&mut target, 0, &clip, p(24., 24.));
    for instance in &target.pages[0].symbols {
        let def = target.symbol(&instance.sym).unwrap();
        assert!(!def.pins.is_empty() || !def.prims.is_empty());
    }
    assert_eq!(target.pages[0].symbols.len(), clip.symbols.len());
}

#[test]
fn a_function_of_the_terminal_category_carries_its_designation() {
    // Two devices, so the macro is split into them; the first is a terminal.
    let text = MACRO
        .replace(r#"<O17 A185="1" "#, r#"<O17 A1381="100" A1382="1" A1383="1" A185="1" "#)
        .replace("<S61x183", "<P11 P20006=\"-A1\" P20030=\"7\"/><S61x183")
        .replace("<S40x1201 A762=\"96/84\"/>", "<P11 P20006=\"-A2\"/><S40x1201 A762=\"96/84\"/>");
    let list = decode(&text).unwrap();
    assert_eq!(list[0].devices.len(), 2);
    let kinds: Vec<_> = list[0].devices.iter().map(|d| (d.symbol.func, d.symbol.default_label.as_str())).collect();
    assert!(kinds.contains(&(openecraft_core::symbols::Func::Terminal, "7")), "{kinds:?}");
    // Without the terminal category the function stays what it is and carries no label.
    assert_eq!(kinds.iter().filter(|(f, _)| *f == openecraft_core::symbols::Func::Terminal).count(), 1, "{kinds:?}");
    assert!(kinds.iter().any(|(f, l)| *f != openecraft_core::symbols::Func::Terminal && l.is_empty()), "{kinds:?}");
    // The placed terminal has its number, the other device none.
    let m = openecraft_core::macros::eplan_window(&list[0]).unwrap();
    let label = |tag: &str| m.clip.symbols.iter().find(|s| s.tag == tag).map(|s| s.label.as_str());
    // `-A2` draws nothing of its own in this macro, so the window places no symbol for it.
    assert_eq!((label("-A1"), label("-A2").unwrap_or_default()), (Some("7"), ""));
}

#[test]
fn the_terminals_of_a_strip_a_macro_draws_as_one_symbol_are_not_one_terminal() {
    let text = MACRO
        .replace(r#"<O17 A185="1" "#, r#"<O17 A1381="100" A185="1" "#)
        .replace("<S61x183", "<P11 P20006=\"-X1\" P20030=\"1\"/><S61x183")
        .replace(
            r#"<O17 A185="9" A1261="0" A1262="999" A1263="1">"#,
            r#"<O17 A1381="100" A185="2" A1261="0" A1262="13" A1263="0"><P11 P20006="-X1" P20030="2"/><S61x183 A1061="1"/><S40x1201 A762="88/84"/></O17><O17 A185="9" A1261="0" A1262="999" A1263="1"><P11 P20006="-A2"/>"#,
        );
    let list = decode(&text).unwrap();
    assert_eq!(list[0].devices.len(), 2);
    let strip = &list[0].devices.iter().find(|d| d.tag == "-X1").unwrap().symbol;
    assert_ne!(strip.func, openecraft_core::symbols::Func::Terminal);
    assert_eq!(strip.default_label, "");
    assert_eq!(strip.pins.len(), 2);
}

#[test]
fn native_master_mapping_keeps_internal_bridges_and_contact_positions() {
    let mapping = UserSymbol {
        key: "user:eplan-lib:SPECIAL:999:1".into(),
        pins: vec![UserPin { pos: p(-4., 0.), label: "a".into(), internal: false }, UserPin { pos: p(4., 0.), label: "b".into(), internal: false }],
        bridges: vec![(0, 1)],
        ..Default::default()
    };
    let v = decode_with_library(&MACRO.replace("A185=\"9\"", "A185=\"9;10\""), &[mapping]).unwrap();
    assert_eq!(v[0].symbol.bridges, [(1, 2)]);
    assert_eq!(v[0].symbol.pins[1].label, "9");
    assert_eq!(v[0].symbol.pins[2].pos, p(28., 8.));
    assert!(!v[0].warnings.contains("library SPECIAL/999/1"));
}

#[test]
fn explicit_logic_and_mirrored_contacts_use_the_master_direction() {
    let text = MACRO.replace("A1263=\"0\"><S61x183 A1061=\"1\"/>", "A1263=\"7\"><S61x183 A1061=\"0\" A1063=\"1\"><S16x1062 A161=\"1\"/></S61x183>");
    let v = decode(&text).unwrap();
    assert_eq!(v[0].symbol.pins[0], UserPin { pos: p(4., 8.), label: "1".into(), internal: false });
    let unknown = &v[0].unresolved[0];
    assert_eq!(unknown.master, "SPECIAL/999/1");
    assert_eq!(unknown.designations, ["9"]);
    assert_eq!(unknown.placement, p(24., 8.));
}

#[test]
fn repeated_two_sided_designations_remain_two_independent_endpoints() {
    let text = MACRO.replace("A185=\"1\"", "A185=\"L1;L1\"").replace("A1262=\"13\"", "A1262=\"22\"");
    let v = decode(&text).unwrap();
    assert_eq!(v[0].symbol.pins, [UserPin { pos: p(8., 4.), label: "L1".into(), internal: false }, UserPin { pos: p(8., 10.), label: "L1".into(), internal: false }]);
    assert!(v[0].symbol.bridges.is_empty());
    let v = decode(&text.replace("L1;L1", "A;B")).unwrap();
    assert!(v[0].symbol.pins.is_empty());
    assert_eq!(v[0].unresolved[0].designations, ["A", "B"]);
}

#[test]
fn connection_controls_are_preserved_without_becoming_device_terminals() {
    let text =
        MACRO.replace("<O17 A185=\"9\"", "<O42 A1=\"42/11\" A1261=\"0\" A1262=\"255\" A1263=\"0\"><S40x1201 A762=\"84/80\"/></O42><O17 A185=\"9\"");
    let v = decode(&text).unwrap();
    let marker = &v[0].connection_markers[0];
    assert_eq!(marker.object, "42/11");
    assert_eq!(marker.position, p(12., 12.));
    assert_eq!(v[0].symbol.pins.len(), 1);
    assert!(!v[0].warnings.contains("library SPECIAL/255/0"));
}

#[test]
fn omitted_zero_coordinates_are_drawn_inside_embedded_blocks() {
    let v = decode(&MACRO.replace("A531=\"0/0\" ", "").replace("<S31x5", "<S34x5 A621=\"1/1;;2/3\"/><S31x5")).unwrap();
    assert!(matches!(&v[0].symbol.prims[0],Prim::Poly{pts,..} if pts==&[p(3.,1.),p(2.,2.),p(4.,-1.)]));
    assert_eq!(v[0].symbol.prims[1], Prim::Line { a: p(2., 2.), b: p(4., -1.), dashed: false });
    let graphics = r#"<S89x5 A1652="3/4"/><S32x5 A556="2/0" A554="1.57"/>"#;
    let v = decode(&MACRO.replace("<S31x5", &format!("{graphics}<S31x5"))).unwrap();
    assert!(matches!(&v[0].symbol.prims[0], Prim::Poly { pts, closed: true, .. } if pts[0] == p(2., 2.)));
    assert!(matches!(&v[0].symbol.prims[1], Prim::Poly { pts, closed: false, .. } if pts[0] == p(4., 2.)));
}

#[test]
fn texts_keep_their_justification() {
    let text = |justification: &str, text: &str| {
        let record = format!(r#"<S30x5 A511="??_??@{text};"><S54x505 A961="2" A966="{justification}"/></S30x5><S31x5"#);
        let v = decode(&MACRO.replace("<S31x5", &record)).unwrap();
        let Prim::Text { pos, anchor, .. } = v[0].symbol.prims[0].clone() else { panic!("{:?}", v[0].symbol.prims) };
        (pos, anchor)
    };
    // Drawn around its middle: a bottom justified text (table labels of the S7-1200) rises
    // to stand on its point instead of being struck through by the line below it.
    assert_eq!(text("7", "0"), (p(2., 2. - 0.7), Anchor::Left));
    assert_eq!(text("9", "6ES7"), (p(2., 2. - 0.7), Anchor::Right));
    assert_eq!(text("2", "X10"), (p(2., 2. + 1.1), Anchor::Center));
    assert_eq!(text("0", "X10"), (p(2., 2.), Anchor::Left));
    // The last line of a bottom justified text stands on the point.
    assert_eq!(text("7", "CPU 1212C&#10;DC/DC/RLY").0, p(2., 2. - 0.7 - 2.5));
}

#[test]
fn polylines_are_closed_only_without_the_open_flag() {
    // 6ES7212-1HG50-0XB0 draws its edges as open polylines: closed, each got a chord
    // back to its start, across the device.
    let poly = |record: &str| {
        let v = decode(&MACRO.replace("<S31x5", &format!("{record}<S31x5"))).unwrap();
        let Prim::Poly { closed, .. } = v[0].symbol.prims[0] else { panic!("{:?}", v[0].symbol.prims) };
        closed
    };
    assert!(!poly(r#"<S34x5 A621="0/0;10/0;10/40" A623="0"/>"#));
    assert!(poly(r#"<S34x5 A621="0/0;10/0;10/40"/>"#));
}

#[test]
fn elliptic_arcs_keep_the_ratio_of_their_axes() {
    // A vertical major semi-axis of 4 mm and a minor one half as long, all around.
    let v = decode(&MACRO.replace("<S31x5", r#"<S32x5 A556="0/4" A557="0.5"/><S31x5"#)).unwrap();
    let Prim::Poly { pts, .. } = &v[0].symbol.prims[0] else { panic!("{:?}", v[0].symbol.prims) };
    let span = |f: fn(&P) -> f32| pts.iter().map(f).fold(f32::MIN, f32::max) - pts.iter().map(f).fold(f32::MAX, f32::min);
    assert!((span(|q| q.x) - 4.).abs() < 0.01, "{pts:?}");
    assert!((span(|q| q.y) - 8.).abs() < 0.01, "{pts:?}");
    // The angles are seen from the centre: an eighth of a flat ellipse ends on its diagonal
    // (the parameter would end far out on the major axis).
    let v = decode(&MACRO.replace("<S31x5", r#"<S32x5 A556="4/0" A557="0.5" A554="0.785398"/><S31x5"#)).unwrap();
    let Prim::Poly { pts, .. } = &v[0].symbol.prims[0] else { panic!() };
    let end = *pts.last().unwrap() - p(2., 2.);
    assert!((end.x - 1.789).abs() < 0.01 && (end.y + 1.789).abs() < 0.01, "{end:?}");
    // 6ES7212-1HG50-0XB0: a 52 mm edge drawn as an arc of a 800 mm long, 3.5 mm wide ellipse.
    let edge = r#"<S32x5 A553="0.0676127642085957" A554="3.07397988938122" A556="0/400" A557="0.004361"/><S31x5"#;
    let v = decode(&MACRO.replace("<S31x5", edge)).unwrap();
    let Prim::Poly { pts, .. } = &v[0].symbol.prims[0] else { panic!() };
    assert!(pts.iter().all(|q| (q.y - 2.).abs() < 26.5 && (q.x - 2.).abs() < 1.8), "{pts:?}");
}

#[test]
fn local_slots_and_named_potentials_resolve_only_reciprocal_unambiguous_pairs() {
    let device = r#"<P150 P20013="Q" P20014="1"/>"#;
    let gnd = |plug: &str, pin: &str, target: &str| {
        format!(
            r#"<O17 A1="17/{pin}" A1261="0" A1262="13" A1263="0" A185="{pin}">
        {device}<P11 P20406="{plug}"/><S61x183 A1061="0" A1063="0"><S16x1062 A161="1" A163="{target}"/></S61x183></O17>"#
        )
    };
    let a = gnd("X137", "13", "&quot;X136:2&quot;");
    let b = gnd("X136", "2", "&quot;X137:13&quot;");
    let dual = r#"<O17 A1="17/3" A1261="0" A1262="22" A1263="0" A185="L1;L1"><S61x183 A1061="1">
        <S16x1062 A161="1" A163="2"/><S16x1062 A161="2" A163="1"/></S61x183></O17>"#;
    let source = MACRO.replace("<O4><O26>", &format!("<O4><O26>{a}{b}{dual}"));
    let v = decode(&source).unwrap();
    assert_eq!(v[0].symbol.bridges, [(0, 1), (2, 3)]);
    assert!(v[0].transfers.iter().all(|r| r.status == "native bridge"));
    let missing = decode(&source.replace("&quot;X137:13&quot;", "&quot;X137:99&quot;")).unwrap();
    assert_eq!(missing[0].symbol.bridges, [(2, 3)]);
    assert!(missing[0].transfers.iter().any(|r| r.status == "one-way transfer"));
    let duplicate = decode(&source.replace(&b, &format!("{b}{b}"))).unwrap();
    assert!(duplicate[0].transfers.iter().any(|r| r.status == "ambiguous target designation"));
    assert_eq!(duplicate[0].symbol.bridges, [(3, 4)]);
}

#[test]
fn reimport_preserves_placed_pin_overrides_when_new_contacts_precede_existing_ones() {
    let mut project = openecraft_core::model::Project::new_default();
    let old = decode(MACRO).unwrap();
    import_project(&mut project, &old);
    project.pages[0].symbols.push(openecraft_core::model::SymbolInst { sym: old[0].symbol.key.clone(), pins: vec!["custom".into()], ..Default::default() });
    let extra = r#"<O17 A1261="0" A1262="17" A1263="2" A185="2"><S61x183 A1061="1"/><S40x1201 A762="72/76"/></O17>"#;
    let expanded = decode(&MACRO.replace("<O4><O26>", &format!("<O4><O26>{extra}"))).unwrap();
    assert_eq!(import_project(&mut project, &expanded), 0);
    assert_eq!(project.pages[0].symbols[0].pins, ["2", "custom"]);
    assert_eq!(project.symbols[0].pins[1], old[0].symbol.pins[0]);
    let moved = decode(&MACRO.replace("80/84", "84/84")).unwrap();
    import_project(&mut project, &moved);
    assert_eq!(project.symbols[0], expanded[0].symbol);
}

#[test]
fn reimport_updates_source_graphics_and_preserves_changed_endpoints() {
    let v = decode(MACRO).unwrap();
    let mut symbols = Vec::new();
    install(&mut symbols, &v);
    let newer = decode(&MACRO.replace("A532=\"2/3\"", "A532=\"5/3\"")).unwrap();
    assert_eq!(openecraft_core::symlib::legacy_revision(&symbols[0], usize::BITS), openecraft_core::symlib::fingerprint(&symbols));
    for width in [32, 64] {
        let mut legacy = symbols.clone();
        legacy[0].ema_revision = Some(format!("{:016x}", openecraft_core::symlib::legacy_revision(&legacy[0], width)));
        install(&mut legacy, &newer);
        assert_eq!(legacy[0], newer[0].symbol);
    }
    install(&mut symbols, &newer);
    assert_eq!(symbols[0], newer[0].symbol);
    let moved = decode(&MACRO.replace("80/84", "84/84")).unwrap();
    install(&mut symbols, &moved);
    assert_eq!(symbols[0], newer[0].symbol);
}

const SINGLE_LINE: &str = r#"<EplanPxfRoot Name="Breaker" Type="WindowMacro">
<MacroVariant MacroFuncType="2" VariantId="0" ReferencePoint="0/0/0">
<ESymLib ID="3" Name="SINGLE"/><O4><O26>
<O17 A185="1;2;3;4;5;6" A1261="3" A1262="7" A1263="0"><S40x1201 A762="10/20"/></O17>
</O26></O4></MacroVariant></EplanPxfRoot>"#;

fn two_point_mapping() -> UserSymbol {
    UserSymbol {
        key: "user:eplan-lib:SINGLE:7:0".into(),
        pins: vec![UserPin { pos: p(0., 4.), label: "a".into(), internal: false }, UserPin { pos: p(0., -4.), label: "b".into(), internal: false }],
        bridges: vec![(0, 1)],
        ..Default::default()
    }
}

#[test]
fn single_line_placements_stack_their_poles_on_the_drawn_points() {
    let v = decode_with_library(SINGLE_LINE, &[two_point_mapping()]).unwrap();
    let s = &v[0].symbol;
    assert!(v[0].unresolved.is_empty(), "{:?}", v[0].unresolved);
    assert_eq!(s.func, openecraft_core::symbols::Func::Overview);
    assert!(s.single_line);
    assert_eq!(openecraft_core::symlib::to_def(s).category, openecraft_core::symbols::Category::SingleLine);
    let (top, bottom) = (p(10., -16.), p(10., -24.));
    assert_eq!(s.pins.iter().map(|pin| pin.pos).collect::<Vec<_>>(), [top, bottom, top, bottom, top, bottom]);
    assert_eq!(s.pins.iter().map(|pin| pin.label.as_str()).collect::<Vec<_>>(), ["1", "2", "3", "4", "5", "6"]);
    assert_eq!(s.bridges, [(0, 1), (2, 3), (4, 5)]);
    let v = decode_with_library(&SINGLE_LINE.replace("1;2;3;4;5;6", ";;;"), &[two_point_mapping()]).unwrap();
    assert_eq!(v[0].symbol.pins.iter().map(|pin| pin.label.as_str()).collect::<Vec<_>>(), ["a", "b", "a", "b"]);
}

#[test]
fn designations_that_are_no_multiple_of_the_points_or_stacked_in_a_multi_line_drawing_stay_unresolved() {
    let drawing = |kind: &str| SINGLE_LINE.replace("MacroFuncType=\"2\"", &format!("MacroFuncType=\"{kind}\""));
    for text in [SINGLE_LINE.replace("1;2;3;4;5;6", "1;2;3"), drawing("1"), drawing("4"), drawing("6")] {
        let v = decode_with_library(&text, &[two_point_mapping()]).unwrap();
        assert_eq!(v[0].symbol.single_line, v[0].function_type == 2);
        assert!(v[0].symbol.pins.is_empty());
        assert_eq!(v[0].unresolved[0].reason, "supplied mapping has a different pin count");
    }
}
