use super::*;

fn argv(s: &str) -> Vec<String> {
    s.split_whitespace().map(String::from).collect()
}

#[test]
fn options_and_parameters_in_any_order() {
    let inv = parse(&argv("--project a.oec rename_device --old -K1 --new=-K2 --server http://x -p b.oec --discard")).unwrap();
    assert_eq!(inv.command.as_deref(), Some("rename_device"));
    assert_eq!(inv.options.project.as_deref(), Some("b.oec"));
    assert_eq!(inv.options.server.as_deref(), Some("http://x"));
    assert_eq!(
        inv.params,
        vec![("old".into(), Some("-K1".into())), ("new".into(), Some("-K2".into())), ("discard".into(), None)]
    );
}

#[test]
fn dashes_in_parameter_names_become_underscores() {
    let inv = parse(&argv("place_symbol --function-text Motor")).unwrap();
    assert_eq!(inv.params, vec![("function_text".into(), Some("Motor".into()))]);
}

#[test]
fn help_and_further_words() {
    let inv = parse(&argv("help add_wire")).unwrap();
    assert_eq!(inv.command.as_deref(), Some("help"));
    assert_eq!(inv.words, vec!["add_wire".to_string()]);
    assert!(parse(&argv("check -h")).unwrap().options.help);
}

#[test]
fn options_need_a_value() {
    assert!(parse(&argv("check --project")).is_err());
    assert!(parse(&argv("check --token --project a.oec")).is_err());
}

#[test]
fn version_and_short_options() {
    assert!(parse(&argv("--version")).unwrap().options.version);
    assert!(parse(&argv("-V")).unwrap().options.version);
    assert_eq!(parse(&argv("check -p")).unwrap_err(), "Missing value for --project");
}

#[test]
fn a_parameter_of_the_command_wins_over_an_option_of_the_same_name() {
    let inv = parse_for(&argv("--token server-token parts_connect --kind Eplan --token portal-token"), &["kind", "url", "token"]).unwrap();
    assert_eq!(inv.options.token.as_deref(), Some("server-token"));
    assert_eq!(inv.params, vec![("kind".into(), Some("Eplan".into())), ("token".into(), Some("portal-token".into()))]);
    let inv = parse_for(&argv("parts_connect --token=portal-token"), &["kind", "url", "token"]).unwrap();
    assert_eq!(inv.options.token, None);
    assert_eq!(inv.params, vec![("token".into(), Some("portal-token".into()))]);
}

#[test]
fn a_flag_option_that_is_a_parameter_takes_its_value() {
    let inv = parse_for(&argv("-p a.oec vault_download --version 7 --path out.oec"), &["version", "path"]).unwrap();
    assert!(!inv.options.version);
    assert_eq!(inv.params, vec![("version".into(), Some("7".into())), ("path".into(), Some("out.oec".into()))]);
    assert!(parse_for(&argv("--version vault_download"), &["version", "path"]).unwrap().options.version);
}

#[test]
fn options_after_the_command_stay_options_when_it_has_no_such_parameter() {
    let inv = parse_for(&argv("parts_search --query PT --token t --server http://x"), &["query"]).unwrap();
    assert_eq!(inv.options.token.as_deref(), Some("t"));
    assert_eq!(inv.options.server.as_deref(), Some("http://x"));
    assert_eq!(inv.params, vec![("query".into(), Some("PT".into()))]);
}

#[test]
fn only_token_and_version_give_way_to_a_parameter_of_the_command() {
    let inv = parse_for(&argv("plugin_cmd --project a.oec --lang de"), &["project", "lang"]).unwrap();
    assert_eq!(inv.options.project.as_deref(), Some("a.oec"));
    assert_eq!(inv.options.lang.as_deref(), Some("de"));
    assert!(inv.params.is_empty());
}

#[test]
fn a_flag_parameter_does_not_take_an_option_as_its_value() {
    let inv = parse_for(&argv("vault_download --version -h"), &["version", "path"]).unwrap();
    assert!(inv.options.help);
    assert_eq!(inv.params, vec![("version".into(), None)]);
}

#[test]
fn the_author_is_an_option_unless_the_command_has_a_parameter_of_that_name() {
    let inv = parse_for(&argv("--author Ann rename_symbol --key x"), &["key"]).unwrap();
    assert_eq!(inv.options.author.as_deref(), Some("Ann"));
    let inv = parse_for(&argv("rename_symbol --key x --author Ann"), &["key"]).unwrap();
    assert_eq!((inv.options.author.as_deref(), inv.params.len()), (Some("Ann"), 1));
    let inv = parse_for(&argv("--author Ann import_pdf_comments --path a.pdf --author Bob"), &["path", "author"]).unwrap();
    assert_eq!(inv.options.author.as_deref(), Some("Ann"));
    assert_eq!(inv.params, vec![("path".into(), Some("a.pdf".into())), ("author".into(), Some("Bob".into()))]);
}

/// `--upgrade` agrees for `--project`; after a command with a parameter of that name it is the command's.
#[test]
fn upgrade_is_a_flag_and_gives_way_to_a_command() {
    let inv = parse_for(&argv("--project a.oec --upgrade number_wires"), &[]).unwrap();
    assert!(inv.options.upgrade && inv.command.as_deref() == Some("number_wires") && inv.params.is_empty());
    let inv = parse_for(&argv("number_wires -p a.oec --upgrade"), &[]).unwrap();
    assert!(inv.options.upgrade && inv.params.is_empty());
    let inv = parse_for(&argv("open_project --upgrade --path a.oec"), &["path", "upgrade"]).unwrap();
    assert!(!inv.options.upgrade);
    assert_eq!(inv.params, [("upgrade".to_string(), None), ("path".to_string(), Some("a.oec".to_string()))]);
}
