use super::*;

#[test]
fn codes_read_back_and_unknown_ones_fail() {
    for kind in ErrorKind::ALL {
        assert_eq!(ErrorKind::from_code(kind.code()), kind);
    }
    assert_eq!(ErrorKind::from_code("no_such_code"), ErrorKind::Failed);
    let mut exits: Vec<u8> = ErrorKind::ALL.iter().map(|k| k.exit_code()).collect();
    exits.dedup();
    assert_eq!(exits.len(), ErrorKind::ALL.len());
    assert_eq!(ErrorKind::Failed.exit_code(), 1);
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
