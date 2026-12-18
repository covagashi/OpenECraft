use super::*;
use openecraft_i18n::{with_lang, Lang};

#[test]
fn messages_are_rendered_in_the_current_language() {
    let i = crate::issue!(Severity::Warning, Some((2, 7)), "Cable {} defined {} times", "-W1", 2);
    assert_eq!(i.message(), "Cable -W1 defined 2 times");
    assert_eq!((i.key(), i.args()), (Some("Cable {} defined {} times"), &["-W1".to_string(), "2".to_string()][..]));
    assert_eq!(i.target, Some((2, 7)));
    let german = with_lang(Lang::De, || i.message());
    assert_ne!(german, i.message());
    assert!(german.contains("-W1") && german.contains('2'), "{german}");
    let plain = Issue::plain(Severity::Info, "as is", None);
    assert_eq!((plain.message().as_str(), plain.key(), plain.args().len()), ("as is", None, 0));
}

#[test]
fn codes_and_finding_keys() {
    let mut a = crate::issue!(Severity::Error, Some((0, 7)), "Cable {} defined {} times", "-W1", 2);
    a.check = "wires".into();
    let mut b = crate::issue!(Severity::Error, Some((3, 9)), "Cable {} defined {} times", "-W2", 3);
    b.check = "wires".into();
    assert_eq!(a.code(), b.code(), "one code per kind of message");
    assert!(a.code().starts_with("wires.") && a.code().len() == 12);
    assert_ne!(a.finding_key(), b.finding_key(), "one key per occurrence");
    let moved = Issue { target: Some((5, 7)), ..a.clone() };
    assert_eq!(a.finding_key(), moved.finding_key(), "the page index is not part of it");
    let plain = Issue::plain(Severity::Info, "free text", None);
    assert_eq!(plain.code(), "project");
}

#[test]
fn a_finding_with_one_object_keeps_the_fingerprint_of_earlier_versions() {
    let mut a = crate::issue!(Severity::Error, Some((0, 7)), "Cable {} defined {} times", "-W1", 2);
    a.check = "wires".into();
    // The fingerprint as earlier versions stored it: code, hash of the arguments, item.
    let earlier = format!("{}:{:08x}:7", a.code(), hash("-W1|2"));
    assert_eq!(a.finding_key(), earlier);
    let project = Issue { target: None, ..a.clone() };
    assert_eq!(project.finding_key(), format!("{}:{:08x}:0", a.code(), hash("-W1|2")));
}

#[test]
fn a_key_names_every_object_in_order() {
    let a = crate::issue!(Severity::Error, Some((0, 7)), "Cable {} defined {} times", "-W1", 2).about([12, 3, 7]);
    let b = crate::issue!(Severity::Error, Some((4, 12)), "Cable {} defined {} times", "-W1", 2).about([7, 3]);
    assert_eq!(a.object_ids(), [3, 7, 12]);
    assert_eq!(a.finding_key(), b.finding_key(), "whichever object the target is");
    assert!(a.finding_key().ends_with(":3+7+12"), "{}", a.finding_key());
    let key = a.finding_key();
    let (code, _, ids) = parse_key(&key).unwrap();
    assert_eq!((code, ids), (a.code().as_str(), vec![3, 7, 12]));
}

#[test]
fn a_discriminator_keeps_the_key_when_the_arguments_change() {
    let a = crate::issue!(Severity::Warning, Some((0, 7)), "Open connection point {} ({})", "A1", "2.3").discriminated("A1");
    let moved = crate::issue!(Severity::Warning, Some((1, 7)), "Open connection point {} ({})", "A1", "5.8").discriminated("A1");
    let other = crate::issue!(Severity::Warning, Some((0, 7)), "Open connection point {} ({})", "A2", "2.3").discriminated("A2");
    assert_eq!(a.finding_key(), moved.finding_key());
    assert_ne!(a.finding_key(), other.finding_key());
    let undiscriminated = Issue { discriminator: None, ..moved.clone() };
    assert_ne!(undiscriminated.finding_key(), Issue { discriminator: None, ..a.clone() }.finding_key(), "by default the arguments tell them apart");
}

#[test]
fn keys_are_read_and_renumbered() {
    assert_eq!(parse_key("wires.3f9a1c:0000abcd:12"), Some(("wires.3f9a1c", 0xabcd, vec![12])));
    assert_eq!(parse_key("plain_one:0000abcd:0"), Some(("plain_one", 0xabcd, vec![])));
    for bad in ["nosuch", "a:0000abcd", "a:abcd:1", "a:0000abcd:x", ":0000abcd:1", "a:0000abcd:1:2"] {
        assert_eq!(parse_key(bad), None, "{bad}");
    }
    assert_eq!(key_check("wires.3f9a1c:0000abcd:12"), "wires");
    assert_eq!(key_check("plain_one:0000abcd:0"), "plain_one");
    let new = |id: u64| (id == 12).then_some(99);
    assert_eq!(renumber_key("wires.3f9a1c:0000abcd:12", new), "wires.3f9a1c:0000abcd:99");
    assert_eq!(renumber_key("wires.3f9a1c:0000abcd:12+150", new), "wires.3f9a1c:0000abcd:99+150");
    assert_eq!(renumber_key("wires.3f9a1c:0000abcd:0", new), "wires.3f9a1c:0000abcd:0");
    assert_eq!(renumber_key("no key", new), "no key");
}

#[test]
fn a_severity_is_read_back_from_its_key() {
    for s in [Severity::Error, Severity::Warning, Severity::Info] {
        assert_eq!(Severity::from_key(s.key()), Some(s));
    }
    assert_eq!(Severity::from_key("fatal"), None);
}
