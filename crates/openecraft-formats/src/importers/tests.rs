use super::*;
use std::collections::BTreeSet;
use crate::params::Args;
use serde_json::Map;

#[test]
fn the_importers_name_their_files_and_options() {
    let all = builtin();
    let epr = all.iter().find(|i| i.name == "epr").unwrap();
    assert!(epr.reads("Haus.EPR") && epr.reads("a.b.epr") && !epr.reads("haus.oec") && !epr.reads("epr"));
    assert_eq!(epr.params.iter().map(|p| p.name.as_ref()).collect::<Vec<_>>(), ["fit", "rooms", "plan_scale"]);
    assert!((epr.run)(b"no project", &Args(&Map::new())).is_err());
    // It says what to know about a file before it reads it.
    assert!(epr.notes.is_some() && epr.notes_of(b"no project").is_err());
}
/// A small project export made for the tests: a form, two symbol libraries (the second
/// holds one symbol of two connection points) and these pages: 1 (structure `1 1`) with
/// devices tagged through their designation (-H1 twice, -H2, one unnumbered) and a
/// placement of a symbol the export does not define, 3.a on a scaled form with a
/// structure box and -H1 in and outside it and a drawn line, an overview and a model
/// view page, 4 with untagged devices, 5 with two lamps in line and a break point
/// between them, 1 of structure `2 1` on no form and wider than A3 with -H1, a second
/// page 1 of the first structure, and a page whose record is broken.
const EXPORT: &str = r#"<?xml version="1.0" encoding="utf-8" ?>
<EplanPxfRoot Name="Demo" Type="Project">
 <ESymLib Name="SPECIAL" ID="0"/>
 <ESymLib Name="LIB" ID="1"/>
 <O14 A1="14/1"/>
 <O21 A902="Form"><P11 P12033="420" P12034="297"/></O21>
 <O46 A1="46/1"/>
 <O46 A1="46/2">
  <O20 A1="20/1" A241="Lamp" A242="20">
   <O45 A1="45/1">
    <S48x823 A861="0" A862="0/0" A863="1"/>
    <S48x823 A861="1" A862="0/10" A863="2"/>
    <S31x5 A531="0/0" A532="0/10"/>
   </O45>
  </O20>
 </O46>
 <O4 A1="4/1" A47="1" A1101="1 1:1" A1102="">
  <P11 P11011="??_??@Supply;" P11016="Form"/>
  <O17 A1="17/1" A1261="1" A1262="20" A1263="0" A185="1;2"><P11 P20006="X"/><P150 P20013="H" P20014="1"/><S40x1201 A762="100/200"/></O17>
  <O17 A1="17/2" A1261="1" A1262="20" A1263="0" A185="1;2"><P150 P20013="H" P20014="2"/><S40x1201 A762="140/200"/></O17>
  <O17 A1="17/3" A1261="1" A1262="99" A1263="0" A185="1;2"><P150 P20013="H" P20014="3"/><S40x1201 A762="180/200"/></O17>
  <O17 A1="17/4" A1261="1" A1262="20" A1263="0" A185="1;2"><P150 P20013="H" P20014="1"/><S40x1201 A762="100/150"/></O17>
  <O17 A1="17/5" A1261="1" A1262="20" A1263="0" A185="1;2"><P150 P20013="H"/><S40x1201 A762="220/120"/></O17>
 </O4>
 <O4 A1="4/2" A47="3" A1101="1 1:2"><P11/></O4>
 <O4 A1="4/3" A47="1" A1101="1 1:3" A1102="a">
  <P11 P11011="??_??@Control;" P11016="Form" P11048="1.2"/>
  <O88 A1="88/1" A1261="0" A1262="2" A1631="40/40" A1632="80/80"><P144 P1200="BX" P1400="LC"/></O88>
  <O17 A1="17/6" A1261="1" A1262="20" A1263="0" A185="1;2"><P150 P20013="H" P20014="1"/><S40x1201 A762="60/60"/></O17>
  <O17 A1="17/10" A1261="1" A1262="20" A1263="0" A185="1;2"><P150 P20013="H" P20014="1"/><S40x1201 A762="200/60"/></O17>
  <S31x5 A531="400/340" A532="480/340"/>
 </O4>
 <O4 A1="4/4" A47="40" A1101="1 1:4"><P11/><S31x5 A531="0/0" A532="5/5"/></O4>
 <O4 A1="4/5" A47="1" A1101="1 1:4">
  <P11 P11016="Form"/>
  <O17 A1="17/7" A1261="1" A1262="20" A1263="0" A185="1;2"><P150 P20013="?H" P20014="1"/><S40x1201 A762="60/60"/></O17>
  <O17 A1="17/8" A1261="1" A1262="20" A1263="0" A185="1;2"><S40x1201 A762="100/60"/></O17>
 </O4>
 <O4 A1="4/11" A47="1" A1101="1 1:5">
  <P11 P11016="Form"/>
  <O17 A1="17/12" A1261="1" A1262="20" A1263="0" A185="1;2"><P150 P20013="H" P20014="5"/><S40x1201 A762="100/200"/></O17>
  <O17 A1="17/13" A1261="1" A1262="20" A1263="0" A185="1;2"><P150 P20013="H" P20014="6"/><S40x1201 A762="100/150"/></O17>
  <O42 A1="42/1" A1261="0" A1262="255" A1263="0"><S40x1201 A762="100/175"/></O42>
 </O4>
 <O4 A1="4/6" A47="1" A1101="2 1:1">
  <P11/>
  <O17 A1="17/9" A1261="1" A1262="20" A1263="0" A185="1;2"><P150 P20013="H" P20014="1"/><S40x1201 A762="500/300"/></O17>
 </O4>
 <O4 A1="4/8" A47="1" A1101="1 1:1"><P11/></O4>
 <O4 A1="4/7" A47="1" A1101="1 1:7"><P11></O4>
</EplanPxfRoot>"#;

fn import_export(text: &str) -> Result<crate::ext::Imported, String> {
    let all = builtin();
    let epj = all.iter().find(|i| i.name == "epj").unwrap();
    assert!(epj.reads("Haus.EPJ") && !epj.reads("a.epr"));
    (epj.run)(text.as_bytes(), &Args(&Map::new()))
}

fn tags(page: &crate::model::Page) -> Vec<&str> {
    page.symbols.iter().filter(|s| s.sym.contains(":device:")).map(|s| s.tag.as_str()).collect()
}

#[test]
fn a_project_export_gives_its_schematic_pages_in_order() {
    let imported = import_export(EXPORT).unwrap();
    let pages = &imported.project.pages;
    assert_eq!(pages.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["1", "3.a", "4", "5", "1_2", "1_3"]);
    assert_eq!(pages.iter().map(|p| p.description.as_str()).take(3).collect::<Vec<_>>(), ["Supply", "Control", ""]);
    assert_eq!(imported.project.info.name, "Demo");
    // The numbers of a structure are not texts: no page takes them as its structure.
    assert!(pages.iter().all(|p| p.function.is_empty() && p.location.is_empty()));
}

#[test]
fn devices_are_drawn_with_the_symbol_the_export_defines_where_the_page_has_them() {
    let imported = import_export(EXPORT).unwrap();
    let page = &imported.project.pages[0];
    let device = page.symbols.iter().find(|s| s.tag == "-H2").unwrap();
    assert_eq!(device.pins, ["1", "2"]);
    // File (140 / 200) on a 297 mm high sheet.
    assert_eq!((device.pos.x, device.pos.y), (140.0, 97.0));
    let first = page.symbols.iter().find(|s| s.tag == "-H1").unwrap();
    assert_eq!((first.pos.x, first.pos.y), (100.0, 97.0));
    assert!(imported.project.symbols.iter().any(|s| s.pins.len() == 2 && !s.prims.is_empty()));
}

#[test]
fn a_tag_has_the_texts_of_its_structure_box_and_a_clashing_tag_is_not_merged() {
    let imported = import_export(EXPORT).unwrap();
    let pages = &imported.project.pages;
    // Two functions of -H1 stay two symbols; the unnumbered one has no tag.
    assert_eq!(tags(&pages[0]), ["-H1", "-H2", "-H1", ""]);
    let keys: BTreeSet<&str> = pages[0].symbols.iter().map(|s| s.sym.as_str()).collect();
    assert_eq!(keys.len(), pages[0].symbols.len());
    // A device inside a structure box takes the box's texts; the same -H1 outside it, in
    // the same structure, is the device of the first page.
    assert_eq!(tags(&pages[1]), ["=BX+LC-H1", "-H1"]);
    let devices = imported.project.device_tags();
    assert_eq!(devices.iter().filter(|t| **t == "-H1").count(), 1);
    assert!(devices.contains(&"=BX+LC-H1"));
    // The same -H1 in another structure is not merged with it: it keeps no tag.
    assert_eq!(tags(&pages[4]), [""]);
    assert!(imported.left_out.iter().any(|s| s.starts_with("1 devices or cables have the tag")), "{:?}", imported.left_out);
    // Unknown letters and no designation give no tag.
    assert_eq!(tags(&pages[2]), ["", ""]);
    // The numbers of the page identifiers never become part of a tag.
    assert!(devices.iter().all(|t| !t.contains('+') || t.starts_with("=BX")));
}

#[test]
fn a_device_has_one_main_function_and_its_further_functions_are_auxiliary() {
    let imported = import_export(EXPORT).unwrap();
    let project = &imported.project;
    let func = |s: &crate::model::SymbolInst| project.symbols.iter().find(|d| d.key == s.sym).map(|d| d.func);
    // -H1 twice on page 1 and once on 3.a: one device, the first placement its main function.
    let h1: Vec<_> = project.pages.iter().flat_map(|p| &p.symbols).filter(|s| s.tag == "-H1").map(func).collect();
    assert_eq!(h1.len(), 3);
    assert!(matches!(h1[0], Some(crate::symbols::Func::Main { .. })), "{h1:?}");
    assert!(h1[1..].iter().all(|f| *f == Some(crate::symbols::Func::Auxiliary)), "{h1:?}");
    // A device placed once keeps its main function.
    let h2 = project.pages[0].symbols.iter().find(|s| s.tag == "-H2").and_then(func);
    assert!(matches!(h2, Some(crate::symbols::Func::Main { .. })), "{h2:?}");
}

#[test]
fn a_scale_counts_only_on_a_page_with_a_form() {
    // Two pages without a form get a scale: their sheet is a standard one, not scaled.
    let scaled = EXPORT.replace("<P11/>", r#"<P11 P11048="2"/>"#);
    let left_out = import_export(&scaled).unwrap().left_out;
    assert!(left_out.iter().any(|s| s.starts_with("1 pages have a drawing scale")), "{left_out:?}");
}

#[test]
fn the_wires_are_the_automatic_connections_except_across_a_break_point() {
    let imported = import_export(EXPORT).unwrap();
    let pages = &imported.project.pages;
    // The two lamps of -H1 in line: the first point of the upper to the second of the lower.
    assert_eq!(pages[0].wires.len(), 1, "{:?}", pages[0].wires);
    let w = &pages[0].wires[0];
    assert_eq!((w.a.x, w.b.x), (100.0, 100.0));
    assert_eq!((w.a.y.min(w.b.y), w.a.y.max(w.b.y)), (97.0, 137.0));
    // The same two lamps with a break point between them are not connected.
    assert!(pages[3].wires.is_empty(), "{:?}", pages[3].wires);
    let without = EXPORT.replace(r#"<O42 A1="42/1" A1261="0" A1262="255" A1263="0"><S40x1201 A762="100/175"/></O42>"#, "");
    assert_eq!(import_export(&without).unwrap().project.pages[3].wires.len(), 1);
    // A break point on the end of the wire (a connection point) stops nothing.
    let at_end = EXPORT.replace(r#"A762="100/175""#, r#"A762="100/200""#);
    assert_eq!(import_export(&at_end).unwrap().project.pages[3].wires.len(), 1);
    // A break point is used, so it is not among the markers or records left out.
    let left_out = import_export(EXPORT).unwrap().left_out;
    assert!(!left_out.iter().any(|s| s.contains("connection markers")), "{left_out:?}");
}

#[test]
fn a_cable_definition_line_makes_a_cable_of_the_wires_it_crosses() {
    // A cable line across the wire of page 1, designated -W1 by the export.
    let text = EXPORT.replace(
        r#"<P150 P20013="H"/><S40x1201 A762="220/120"/></O17>
 </O4>"#,
        r#"<P150 P20013="H"/><S40x1201 A762="220/120"/></O17>
  <O17 A1="17/20" A1261="0" A1262="4" A1263="0"><P150 P20013="W" P20014="1"/><S31x5 A531="90/180" A532="160/180"/></O17>
 </O4>"#);
    let imported = import_export(&text).unwrap();
    let project = &imported.project;
    // The cable keeps the designation of the export; the wire it crosses is its core.
    assert_eq!(project.cables.iter().map(|c| c.tag.as_str()).collect::<Vec<_>>(), ["-W1"]);
    let cores: Vec<_> = project.pages[0].wires.iter().filter(|w| !w.cable.is_empty()).map(|w| (w.cable.as_str(), w.core.as_str())).collect();
    assert_eq!(cores, [("-W1", "1")]);
    assert_eq!(project.pages[0].cable_defs.len(), 1);
    // The line is no device of its own.
    assert!(!tags(&project.pages[0]).contains(&"-W1"));
    assert!(imported.left_out.iter().any(|s| s.starts_with("1 cables are defined by the cable definition lines")), "{:?}", imported.left_out);
}

#[test]
fn a_page_has_the_sheet_of_its_form_and_scale() {
    let imported = import_export(EXPORT).unwrap();
    let project = &imported.project;
    assert_eq!(project.pages[0].frame, "A3 landscape");
    assert_eq!(project.pages[1].frame, "504 x 356.4 mm");
    let frame = crate::frame::of_page(project, 1);
    assert_eq!(frame.size(), (504.0, 356.4));
    // No form named: the smallest standard sheet from A3 that holds the content.
    assert_eq!(project.pages[4].frame, "A2 landscape");
    // A page with no form and little content has the smallest sheet from A3 up.
    assert_eq!(project.pages[5].frame, "A3 landscape");
    // The content of the scaled page lies on it: y 340 of a 356.4 mm high sheet.
    let line = &project.pages[1].graphics().shapes()[0];
    assert!((line.a.y - 16.4).abs() < 0.01 && line.b.x == 480.0, "{line:?}");
}

#[test]
fn what_is_not_imported_is_said() {
    let left_out = import_export(EXPORT).unwrap().left_out;
    let said = |start: &str| left_out.iter().any(|s| s.starts_with(start));
    assert!(said("1 overview"), "{left_out:?}");
    assert!(said("1 panel layout"), "{left_out:?}");
    assert!(said("1 placements"), "{left_out:?}");
    assert!(said("1 schematic pages could not be read"), "{left_out:?}");
    assert!(said("1 pages have a drawing scale"), "{left_out:?}");
    assert!(said("2 pages name no form"), "{left_out:?}");
    assert!(said("2 pages have the number of another page"), "{left_out:?}");
    assert!(said("6 pages have structure numbers"), "{left_out:?}");
    assert!(left_out.iter().any(|s| s.starts_with("1 wires were drawn")), "{left_out:?}");
}

#[test]
fn the_parts_of_the_export_are_imported() {
    let text = EXPORT.replace(
        "</EplanPxfRoot>",
        "<O117 A1=\"117/901\"><P11 P22001=\"ACME.RELAY-1\" P22002=\"RELAY\" P22007=\"ACME\"/><S99x5 A3=\"0\"/></O117>\n\
         <O117 A1=\"117/902\"><P11 P22001=\"ACME.KONTAKTOR-1\" P22003=\"K-24\" P22007=\"ACME\"/><S99x5 A1381=\"200\" A1382=\"1\" A1383=\"1\"><P11 P20030=\"X1\" P21000_1=\"13\" P21000_2=\"14\" P21007_1=\"A1\"/></S99x5></O117>\n\
         </EplanPxfRoot>",
    );
    let imported = import_export(&text).unwrap();
    let parts = &imported.project.parts;
    assert_eq!(parts.iter().map(|p| p.number.as_str()).collect::<Vec<_>>(), ["ACME.RELAY-1", "ACME.KONTAKTOR-1"]);
    assert!(parts.iter().all(|p| p.manufacturer == "ACME"));
    // The S99x5 without a connection point is the main function: no template; the
    // other one becomes the function template of its part.
    assert!(parts[0].functions.is_empty());
    let f = &parts[1].functions;
    assert_eq!(f.len(), 1);
    assert_eq!((f[0].pins.as_str(), f[0].description.as_str()), ("X1.13 X1.14", "A1"));
    assert!(imported.left_out.iter().any(|s| s.starts_with("2 parts of the project")), "{:?}", imported.left_out);
}

#[test]
fn the_devices_are_linked_to_the_parts_their_functions_name() {
    let text = EXPORT
        .replace(r#"<P150 P20013="H" P20014="2"/>"#, r#"<P11 P20100_1="ACME.RELAY-1" P20101_1="2" P20100_2="ACME.KONTAKTOR-1"/><P150 P20013="H" P20014="2"/>"#)
        .replace(r#"<P150 P20013="H" P20014="5"/>"#, r#"<P11 P20100_1="ACME.RELAY-1"/><P150 P20013="H" P20014="5"/>"#);
    let imported = import_export(&text).unwrap();
    let parts = |tag: &str| {
        imported.project.devices.get(tag).map(|d| d.parts.iter().map(|p| (p.number.as_str(), p.count)).collect::<Vec<_>>())
    };
    assert_eq!(parts("-H2").unwrap(), [("ACME.RELAY-1", 2), ("ACME.KONTAKTOR-1", 1)]);
    assert_eq!(parts("-H5").unwrap(), [("ACME.RELAY-1", 1)]);
    assert!(parts("-H1").unwrap_or_default().is_empty());
    assert!(imported.left_out.iter().any(|s| s == "2 devices were linked to their parts"), "{:?}", imported.left_out);
}

#[test]
fn the_functions_of_the_terminal_category_are_terminals_of_their_strip() {
    // The two lamps of page 5 become the two terminals of one strip.
    let text = EXPORT
        .replace(r#"A185="1;2"><P150 P20013="H" P20014="5"/>"#, r#"A185="1;2" A1381="100"><P11 P20030="1"/><P150 P20013="X" P20014="1"/>"#)
        .replace(r#"A185="1;2"><P150 P20013="H" P20014="6"/>"#, r#"A185="1;2" A1381="100"><P11 P20030="2"/><P150 P20013="X" P20014="1"/>"#);
    let imported = import_export(&text).unwrap();
    let project = &imported.project;
    let func = |s: &crate::model::SymbolInst| project.symbols.iter().find(|d| d.key == s.sym).map(|d| d.func);
    let strip: Vec<_> = project.pages[3].symbols.iter().filter(|s| s.tag == "-X1").collect();
    assert_eq!(strip.len(), 2);
    // Both placements of the strip are terminals: neither is demoted to an auxiliary
    // function because they share the tag of the strip.
    let kinds: Vec<_> = strip.iter().copied().map(func).collect();
    assert!(kinds.iter().all(|f| *f == Some(crate::symbols::Func::Terminal)), "{kinds:?}");
    assert_eq!(strip.iter().map(|s| s.label.as_str()).collect::<Vec<_>>(), ["1", "2"]);
    // A function of another category stays what it is.
    let lamp = project.pages[0].symbols.iter().find(|s| s.tag == "-H2").and_then(func);
    assert!(matches!(lamp, Some(crate::symbols::Func::Main { .. })), "{lamp:?}");
    // The export names no order, jumpers, levels or spares of the strip.
    assert!(project.strips.is_empty());
    assert!(imported.left_out.iter().any(|s| s.starts_with("2 terminals were imported; their order")), "{:?}", imported.left_out);
    assert!(!import_export(EXPORT).unwrap().left_out.iter().any(|s| s.contains("terminals were imported")));
}

#[test]
fn the_parts_of_a_function_without_a_drawing_go_to_its_device() {
    // The export defines no symbol 99. Its placement is a further function of -H5, which is
    // drawn on a later page, or of -H1 inside the structure box of page 3.a.
    let undrawn = |id: &str, number: &str, part: &str, at: &str| {
        format!(r#"<O17 A1="{id}" A1261="1" A1262="99" A1263="0" A185="1;2"><P11 P20100_1="{part}" P20101_1="2"/><P150 P20013="H" P20014="{number}"/><S40x1201 A762="{at}"/></O17>"#)
    };
    let text = EXPORT
        .replace(r#"<O17 A1="17/3" "#, &format!(r#"{}{}<O17 A1="17/3" "#, undrawn("17/20", "5", "ACME.RELAY-1", "180/100"), undrawn("17/21", "9", "ACME.RELAY-9", "180/50")))
        .replace(r#"<O17 A1="17/6" "#, &format!(r#"{}<O17 A1="17/6" "#, undrawn("17/22", "1", "ACME.BOXED-1", "70/70")))
        .replace(r#"<O17 A1="17/9" "#, &format!(r#"{}<O17 A1="17/9" "#, undrawn("17/23", "2", "ACME.OTHER-1", "400/300")))
        .replace(r#"<P150 P20013="H" P20014="5"/><S40x1201 A762="100/200"/>"#, r#"<P11 P20100_1="ACME.LAMP-1"/><P150 P20013="H" P20014="5"/><S40x1201 A762="100/200"/>"#);
    let project = import_export(&text).unwrap().project;
    let parts = |tag: &str| project.devices.get(tag).map(|d| d.parts.iter().map(|p| (p.number.as_str(), p.count)).collect::<Vec<_>>()).unwrap_or_default();
    assert_eq!(parts("-H5"), [("ACME.LAMP-1", 1), ("ACME.RELAY-1", 2)]);
    assert_eq!(parts("=BX+LC-H1"), [("ACME.BOXED-1", 2)]);
    assert!(parts("-H1").is_empty());
    // A device that is drawn nowhere is not created, and -H2 of another structure is not
    // the -H2 of the first page.
    assert!(!project.devices.contains_key("-H9"));
    assert!(parts("-H2").is_empty());
}

#[test]
fn a_page_that_parses_but_cannot_be_drawn_is_left_out() {
    let (open, close) = ("<O37>".repeat(200), "</O37>".repeat(200));
    let deep = format!(r#"<O4 A1="4/9" A47="1" A1101="1 1:9"><P11/>{open}{close}</O4>"#);
    let broken = EXPORT.replace("</EplanPxfRoot>", &format!("{deep}</EplanPxfRoot>"));
    let imported = import_export(&broken).unwrap();
    assert_eq!(imported.project.pages.len(), 6);
    assert!(imported.left_out.iter().any(|s| s.starts_with("1 schematic pages could not be drawn")), "{:?}", imported.left_out);
}

#[test]
fn an_export_without_schematic_pages_says_so() {
    let none = "<EplanPxfRoot Name=\"Demo\" Type=\"Project\"><O4 A1=\"4/1\" A47=\"3\" A1101=\"1\"><P11/></O4></EplanPxfRoot>";
    let error = import_export(none).unwrap_err();
    assert!(error.contains("no schematic pages"), "{error}");
}

#[test]
fn only_project_exports_are_read() {
    let macro_file = EXPORT.replace("Type=\"Project\"", "Type=\"WindowMacro\"");
    assert!(import_export(&macro_file).is_err());
    assert!(import_export("not xml").is_err());
}
