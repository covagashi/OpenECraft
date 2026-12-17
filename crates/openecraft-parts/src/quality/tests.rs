use super::*;
use crate::portal::Attachment;

fn good() -> Part {
    Part {
        number: "ACME.1".into(),
        description: "Contactor".into(),
        manufacturer: "ACME".into(),
        licence: "Datasheet of ACME".into(),
        voltage: "230V/400 V AC".into(),
        current: "9 A".into(),
        power: "4 kW".into(),
        width: 45.0,
        datasheet: "https://example.com/1.pdf".into(),
        ..Default::default()
    }
}

fn one(part: Part, text: &str) {
    let found = problems(&part, &["ACME".into()]);
    assert!(found.len() == 1 && found[0].contains(text), "{text}: {found:?}");
}

#[test]
fn a_complete_part_passes() {
    assert_eq!(problems(&good(), &[]), Vec::<String>::new());
    assert_eq!(problems(&good(), &["ACME".into(), "Acme".into()]), Vec::<String>::new());
    // Texts without a number and values left empty are fine.
    let part = Part { voltage: String::new(), current: "see datasheet".into(), power: String::new(), datasheet: String::new(), ..good() };
    assert_eq!(problems(&part, &[]), Vec::<String>::new());
}

#[test]
fn required_fields_are_missed() {
    one(Part { description: " ".into(), ..good() }, "description");
    one(Part { manufacturer: String::new(), ..good() }, "manufacturer");
    one(Part { licence: String::new(), ..good() }, "licence or source");
}

#[test]
fn a_manufacturer_has_one_spelling() {
    one(Part { manufacturer: "Acme".into(), ..good() }, "spelled 'ACME'");
    one(Part { manufacturer: "ACME ".into(), ..good() }, "spelled 'ACME'");
}

#[test]
fn values_need_plausible_numbers_and_units() {
    one(Part { width: -1.0, ..good() }, "width");
    one(Part { height: f32::NAN, ..good() }, "height");
    one(Part { weight: 1e9, ..good() }, "weight");
    one(Part { price: f32::INFINITY, ..good() }, "price");
    one(Part { voltage: "24".into(), ..good() }, "voltage");
    one(Part { current: "AC 230 V".into(), ..good() }, "current");
    one(Part { power: "35 A".into(), ..good() }, "power");
}

#[test]
fn a_datasheet_is_an_address_or_a_file_of_the_part() {
    let part = Part { datasheet: "1.pdf".into(), ..good() };
    one(part.clone(), "datasheet");
    let attached = Part { attachments: vec![Attachment { name: "1.pdf".into(), ..Default::default() }], ..part };
    assert_eq!(problems(&attached, &[]), Vec::<String>::new());
}
