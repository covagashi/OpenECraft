use super::*;

fn upper(input: &str) -> Result<String, String> {
    Ok(input.to_uppercase())
}

fn refuse(input: &str) -> Result<String, String> {
    Err(format!("refused {input}"))
}

fn panics(_: &str) -> Result<String, String> {
    panic!("broken job")
}

const KINDS: &[Kind] = &[Kind { name: "upper", run: upper }, Kind { name: "refuse", run: refuse }, Kind { name: "panics", run: panics }];

#[test]
fn a_kind_is_run_by_its_name() {
    assert_eq!(run(KINDS, "upper", "check"), Ok("CHECK".to_string()));
    assert_eq!(run(KINDS, "refuse", "it"), Err("refused it".to_string()));
}

#[test]
fn an_unknown_kind_is_an_error() {
    assert_eq!(run(KINDS, "export", ""), Err(format!("{UNKNOWN_KIND}export")));
    assert_eq!(run(&[], "upper", ""), Err(format!("{UNKNOWN_KIND}upper")));
}

#[test]
fn a_panic_is_an_error_with_its_message() {
    assert_eq!(run(KINDS, "panics", ""), Err("broken job".to_string()));
}
