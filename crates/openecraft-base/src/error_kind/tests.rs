use super::*;

#[test]
fn codes_read_back_and_unknown_ones_fail() {
    for kind in ErrorKind::ALL {
        assert_eq!(ErrorKind::from_code(kind.code()), kind);
    }
    assert_eq!(ErrorKind::from_code("no_such_code"), ErrorKind::Failed);
    let exits: std::collections::BTreeSet<u8> = ErrorKind::ALL.iter().map(|k| k.exit_code()).collect();
    assert_eq!(exits.len(), ErrorKind::ALL.len(), "every kind has an exit status of its own");
    let codes: std::collections::BTreeSet<&str> = ErrorKind::ALL.iter().map(|k| k.code()).collect();
    assert_eq!(codes.len(), ErrorKind::ALL.len());
    assert_eq!(ErrorKind::Failed.exit_code(), 1);
}

#[test]
fn all_holds_every_kind() {
    // A new kind fails to compile here until it is added to the match, and then this test until it is in `ALL`.
    let index = |k: ErrorKind| match k {
        ErrorKind::Failed => 0,
        ErrorKind::Locked => 1,
        ErrorKind::NameConflict => 2,
        ErrorKind::NotFound => 3,
        ErrorKind::Refused => 4,
        ErrorKind::OutOfRange => 5,
        ErrorKind::NeedsUpgrade => 6,
        ErrorKind::Cancelled => 7,
    };
    let mut seen = [false; 8];
    for kind in ErrorKind::ALL {
        seen[index(kind)] = true;
    }
    assert!(seen.iter().all(|s| *s), "{seen:?}");
}

#[test]
fn a_coded_message_keeps_its_kind_also_inside_another() {
    clear();
    let message = coded(ErrorKind::NotFound, "No device -K9".to_string());
    assert_eq!(message, "No device -K9");
    assert_eq!(kind_of("No device -K9"), ErrorKind::NotFound);
    assert_eq!(kind_of("Row 3: No device -K9"), ErrorKind::NotFound);
    assert_eq!(kind_of("Something else"), ErrorKind::Failed);
    coded(ErrorKind::Locked, "No device -K9".to_string());
    assert_eq!(kind_of("No device -K9"), ErrorKind::Locked, "the newest wins");
    clear();
    assert_eq!(kind_of("No device -K9"), ErrorKind::Failed);
}

#[test]
fn only_the_newest_messages_are_kept() {
    clear();
    for i in 0..=KEPT {
        coded(ErrorKind::OutOfRange, format!("error {i:02}"));
    }
    assert_eq!(kind_of("error 00"), ErrorKind::Failed);
    assert_eq!(kind_of(&format!("error {KEPT:02}")), ErrorKind::OutOfRange);
    clear();
}
