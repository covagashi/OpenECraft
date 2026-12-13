use super::*;
use crate::model::properties::{ObjectClass, PropDef};
use crate::model::{Page, SymbolInst};

fn project() -> Project {
    let mut prj = Project { pages: Vec::new(), ..Project::default() };
    prj.languages.targets = vec!["de".into(), "fr".into()];
    let mut pg = Page { id: 7, description: "Motor".into(), ..Default::default() };
    pg.symbols.push(SymbolInst { id: 3, function_text: "Motor\nPump 1".into(), ..Default::default() });
    pg.symbols[0].values.insert("user.note".into(), "Keep dry".into());
    pg.symbols[0].values.insert("user.code".into(), "AB".into());
    prj.pages.push(pg);
    prj.property_db.properties.push(PropDef { key: "user.note".into(), name: "Note".into(), class: ObjectClass::Function, translate: true, ..Default::default() });
    prj.property_db.properties.push(PropDef { key: "user.code".into(), name: "Code".into(), class: ObjectClass::Function, ..Default::default() });
    set(&mut prj, "Motor", "de", "Motor");
    prj
}

#[test]
fn the_missing_words_of_each_language_are_the_lines_without_a_translation_with_their_places() {
    let prj = project();
    let de = missing_words(&prj, "de");
    assert_eq!(de.iter().map(|m| m.text.as_str()).collect::<Vec<_>>(), ["Keep dry", "Pump 1"], "Motor has a German translation, a value without the Translate flag is no text");
    assert_eq!(de[0].places, [Place { kind: "symbol", page: Some(7), object: "3".into(), field: "user.note".into() }]);
    let fr = missing_words(&prj, "fr");
    let motor = fr.iter().find(|m| m.text == "Motor").unwrap();
    assert_eq!(motor.places.iter().map(|p| (p.kind, p.field.as_str())).collect::<Vec<_>>(), [("page", "description"), ("symbol", "function_text")]);
    assert!(missing_words(&prj, "en").is_empty(), "the source language misses nothing");
    assert_eq!(missing(&prj, "fr"), fr.iter().map(|m| m.text.clone()).collect::<Vec<_>>());
}

#[test]
fn the_missing_words_follow_an_edit_of_a_text_and_of_the_dictionary() {
    let mut prj = project();
    prj.pages[0].symbols[0].function_text = "Motor\nPump 2".into();
    assert!(missing_words(&prj, "de").iter().any(|m| m.text == "Pump 2"));
    assert!(!missing_words(&prj, "de").iter().any(|m| m.text == "Pump 1"));
    set(&mut prj, "Pump 2", "de", "Pumpe 2");
    assert!(!missing_words(&prj, "de").iter().any(|m| m.text == "Pump 2"));
}

#[test]
fn a_value_with_the_translate_flag_is_put_out_in_the_language() {
    let mut prj = project();
    set(&mut prj, "Keep dry", "de", "Trocken halten");
    assert_eq!(translated(&prj, "de").pages[0].symbols[0].values["user.note"], "Trocken halten");
    assert_eq!(translated(&prj, "de").pages[0].symbols[0].values["user.code"], "AB");
}

#[test]
fn the_missing_words_name_what_the_system_dictionary_has_and_take_system_copies_it() {
    let system = dictionary_from_csv("en\tde_DE\tfr_FR\nPump 1\tPumpe 1\t\nKeep dry\t\tGarder au sec\n").unwrap();
    assert_eq!(system["Pump 1"]["de-de"], "Pumpe 1", "codes with a region are read as such");
    let mut prj = project();
    with_system_dictionary(system.clone(), || {
        let de = missing_words(&prj, "de");
        assert_eq!(de.iter().map(|m| (m.text.as_str(), m.system.as_deref())).collect::<Vec<_>>(), [("Keep dry", None), ("Pump 1", Some("Pumpe 1"))], "a line stays missing until the project has it");
        assert_eq!(take_system(&mut prj), 2, "Pump 1 into German, Keep dry into French");
        assert_eq!(missing(&prj, "de"), ["Keep dry"]);
        assert_eq!(prj.languages.lookup("Keep dry", "fr"), Some("Garder au sec"));
    });
    assert!(missing_words(&prj, "de")[0].system.is_none(), "without the dictionary installed there is none");
    assert_eq!(dictionary_from_csv(&dictionary_to_csv(&system, "en")).unwrap(), system);
}

#[test]
fn the_system_dictionary_keeps_the_language_of_its_lines_and_serves_only_that_source() {
    let system = dictionary_from_csv("de;en;fr\nGift;Poison;Poison\nMotor;Motor;Moteur\n").unwrap();
    assert_eq!(system["Gift"]["de"], "Gift", "the language of the first column stays with the line");
    assert!(dictionary_to_csv(&system, "source").starts_with("source;de;en;fr\n"), "and in the file");
    assert_eq!(suggestion(&system, "Gift", "en", "fr"), None, "an English line spelt like a German one");
    assert_eq!(suggestion(&system, "Gift", "de", "fr").as_deref(), Some("Poison"));
    assert_eq!(suggestion(&system, "Motor", "en", "fr").as_deref(), Some("Moteur"), "the line is English too");
    let unnamed = dictionary_from_csv("source;fr\nGift;Cadeau\n").unwrap();
    assert_eq!(suggestion(&unnamed, "Gift", "en", "fr").as_deref(), Some("Cadeau"), "a file without the language of its lines serves every one");
    let mut dict = Dictionary::new();
    assert_eq!(merge(&mut dict, system), 2, "lines, not columns");
    assert_eq!(merge(&mut dict, dictionary_from_csv("en;de\nPump;\n").unwrap()), 0);
    assert!(!dict.contains_key("Pump"), "a line without a translation is left out");
}
