use super::*;
use crate::app::settings_ui::Node;

#[test]
fn kept_dialogs_read_back_from_their_keys() {
    let all = [
        Kept::Settings(Node::Startup),
        Kept::Settings(Node::WireNumbering),
        Kept::ProjectProperties,
        Kept::SectionProperties(42),
        Kept::DeviceNumbering,
        Kept::RenumberPages,
        Kept::ProjectMaintenance,
    ];
    for k in all {
        assert_eq!(Kept::parse(&k.key()), Some(k), "{}", k.key());
    }
    for n in Node::PROJECT.into_iter().chain(Node::USER) {
        assert_eq!(Node::from_key(n.key()), Some(n));
    }
}

#[test]
fn unknown_kept_dialogs_are_left_out() {
    let keys = ["project_properties", "a_dialog_of_a_later_version", "settings:nowhere", "section_properties:x", "project_properties:1", "device_numbering", "project_properties"].map(String::from);
    assert_eq!(Kept::restored(&keys), [Kept::ProjectProperties, Kept::DeviceNumbering]);
}
