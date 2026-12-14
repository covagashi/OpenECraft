use super::*;

#[test]
fn the_key_is_the_sorted_pair() {
    let key = ConnectionKey::new((34, 1), (12, 0));
    assert_eq!(key, ConnectionKey::new((12, 0), (34, 1)));
    assert_eq!(key.ends(), [(12, 0), (34, 1)]);
    assert_eq!(key.to_string(), "12:0-34:1");
    assert_ne!(key, ConnectionKey::new((12, 1), (34, 1)));
}

#[test]
fn the_text_form_reads_back_in_any_order() {
    let key = ConnectionKey::new((12, 0), (34, 1));
    assert_eq!(key.to_string().parse::<ConnectionKey>(), Ok(key));
    assert_eq!(" 34:1 - 12:0 ".parse::<ConnectionKey>(), Ok(key));
    for bad in ["", "12:0", "12-34", "12:0-34", "a:0-34:1", "12:0-34:x", "-1:0-34:1"] {
        assert!(bad.parse::<ConnectionKey>().is_err(), "{bad}");
    }
}

#[test]
fn serde_writes_the_text_form() {
    let key = ConnectionKey::new((34, 1), (12, 0));
    let json = serde_json::to_string(&key).unwrap();
    assert_eq!(json, "\"12:0-34:1\"");
    assert_eq!(serde_json::from_str::<ConnectionKey>(&json).unwrap(), key);
    assert!(serde_json::from_str::<ConnectionKey>("\"12\"").is_err());
}
