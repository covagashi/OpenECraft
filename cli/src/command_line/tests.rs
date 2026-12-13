use super::*;
use crate::testing::temp_dir;

#[test]
fn json_parameters_can_be_read_from_a_file() {
    let dir = temp_dir("json-argument");
    let path = dir.join("parameters.json");
    std::fs::write(&path, r#"{"macro":"large portable drawing"}"#).unwrap();
    assert_eq!(read_json_argument(Some(&format!("@{}", path.display()))).unwrap(), Some(r#"{"macro":"large portable drawing"}"#.into()));
    assert_eq!(read_json_argument(Some("{} ")).unwrap(), Some("{} ".into()));
    assert!(read_json_argument(Some("@does-not-exist.json")).is_err());
}

/// Runs the command line in English (the tests do not follow the system language).
fn cli(words: &[&str]) -> Result<String, String> {
    let argv: Vec<String> = ["--lang", "en"].iter().chain(words).map(|s| s.to_string()).collect();
    run(&argv)
}

#[test]
fn version_and_help_of_the_session_words() {
    let v = format!("openecraft-cli {}\n", env!("CARGO_PKG_VERSION"));
    assert_eq!(cli(&["--version"]).unwrap(), v);
    assert_eq!(cli(&["-V"]).unwrap(), v);
    assert_eq!(cli(&["version"]).unwrap(), v);
    assert!(cli(&["help", "mcp"]).unwrap().starts_with("openecraft-cli mcp"));
    assert!(cli(&["help", "version"]).unwrap().contains("--version"));
    assert!(cli(&["help", "help"]).unwrap().starts_with("Usage:"));
}

#[test]
fn version_after_a_command_with_a_version_parameter_reaches_the_command() {
    let v = format!("openecraft-cli {}\n", env!("CARGO_PKG_VERSION"));
    // vault_download has a parameter `version`: the command runs (and fails, without a
    // vault) instead of the command line answering with its own version
    let out = cli(&["vault_download", "--version", "7", "--path", "out.oec"]);
    assert_ne!(out.as_deref(), Ok(v.as_str()));
    assert!(out.is_err());
    assert_ne!(cli(&["vault_open", "--version", "7"]).as_deref(), Ok(v.as_str()));
    // `--version -h` asks for the help of the command, not for -h as the version id
    assert!(cli(&["vault_download", "--version", "-h"]).unwrap().contains("vault_download"));
    // before the command, and after a command without such a parameter, it is the option
    assert_eq!(cli(&["--version", "vault_download"]).unwrap(), v);
    assert_eq!(cli(&["list_exports", "--version"]).unwrap(), v);
}

#[test]
fn help_lists_the_commands_in_one_column() {
    let help = cli(&["help"]).unwrap();
    let starts: std::collections::BTreeSet<usize> = help
        .lines()
        .filter(|l| l.starts_with("  ") && !l.starts_with("   "))
        .map(|l| {
            let name_end = 2 + l[2..].find(' ').unwrap();
            name_end + l[name_end..].find(|c: char| c != ' ').unwrap()
        })
        .collect();
    assert_eq!(starts.len(), 1, "descriptions start in different columns: {starts:?}");
    assert!(help.lines().any(|l| l.trim_start().starts_with("undo") && l.ends_with("(MCP server only)")));
}

#[test]
fn undo_is_refused_on_the_command_line() {
    let dir = temp_dir("cli-undo");
    let file = dir.join("p.oec").display().to_string();
    cli(&["new_project", "--path", &file]).unwrap();
    let err = cli(&["-p", &file, "undo"]).unwrap_err();
    assert!(err.contains("MCP session only"), "{err}");
    // Its help is still shown.
    assert!(cli(&["undo", "--help"]).unwrap().contains("undo"));
}

#[test]
fn changes_of_an_archive_are_refused_not_lost() {
    let dir = temp_dir("cli-archive");
    let file = dir.join("p.oec").display().to_string();
    let archive = dir.join("p.oecz").display().to_string();
    cli(&["new_project", "--name", "Original", "--path", &file]).unwrap();
    cli(&["-p", &file, "archive_project", "--path", &archive]).unwrap();
    // Reading and exporting work.
    assert!(cli(&["-p", &archive, "list_pages"]).is_ok());
    // A change would not reach the archive: it is an error.
    let err = cli(&["-p", &archive, "set_project_info", "--name", "Changed"]).unwrap_err();
    assert!(err.contains("is an archive"), "{err}");
    let info = cli(&["archive_info", "--path", &archive]).unwrap();
    assert!(info.contains("Original"), "{info}");
    // Saving it as a project file is the way.
    let copy = dir.join("copy.oec").display().to_string();
    cli(&["-p", &archive, "save_project", "--path", &copy]).unwrap();
    assert!(std::path::Path::new(&copy).exists());
}

#[test]
fn numbers_are_printed_without_float_noise() {
    let dir = temp_dir("cli-numbers");
    let file = dir.join("p.oec").display().to_string();
    cli(&["new_project", "--example", "cabinet_lineup", "--path", &file]).unwrap();
    let strips = cli(&["-p", &file, "list_strips"]).unwrap();
    assert!(!strips.contains("99999"), "{strips}");
}

/// A project folder of the demo whose second page got the id of the first in a merge; its manifest.
fn merged_folder(name: &str) -> std::path::PathBuf {
    let dir = temp_dir(name).join("plant");
    openecraft_core::store::layout::ProjectFolder::create(&dir, &openecraft_core::sample::demo_project()).unwrap();
    let mut pages: Vec<_> = std::fs::read_dir(dir.join("pages")).unwrap().flatten().map(|e| e.path()).filter(|p| !p.to_string_lossy().ends_with(".graphics.json")).collect();
    pages.sort();
    let id = |text: &str| text.split(',').next().unwrap().to_string();
    let (first, second) = (std::fs::read_to_string(&pages[0]).unwrap(), std::fs::read_to_string(&pages[1]).unwrap());
    std::fs::write(&pages[1], second.replacen(&id(&second), &id(&first), 1)).unwrap();
    std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.path()).find(|p| openecraft_core::store::layout::is_manifest(p)).unwrap()
}

#[test]
fn a_command_on_a_merged_folder_reports_the_changed_files_it_writes() {
    let manifest = merged_folder("one-shot-merged");
    let path = manifest.to_str().unwrap();
    let out: serde_json::Value = serde_json::from_str(&cli(&["--project", path, "set_project_info", "--description", "after the merge"]).unwrap()).unwrap();
    assert_eq!(out["changed_files"].as_array().map(Vec::len), Some(1), "{out}");
    assert_eq!(out["data_check"]["passed"], false, "{out}");
    // Written by this app now: the next command reports nothing.
    let next: serde_json::Value = serde_json::from_str(&cli(&["--project", path, "project_info"]).unwrap()).unwrap();
    assert!(next.get("changed_files").is_none(), "{next}");
}

#[test]
fn the_changes_found_on_open_do_not_replace_those_the_command_reports() {
    let found = json!({ "changed_files": ["pages/a.json"], "data_check": { "passed": false } });
    let own = json!({ "path": "p.oecproj", "changed_files": ["pages/b.json"], "data_check": { "passed": true } });
    let mut saved = own.clone();
    add_found_changes(&mut saved, found.clone());
    assert_eq!(saved, own);
    let mut info = json!({ "pages": 3 });
    add_found_changes(&mut info, found);
    assert_eq!(info["changed_files"], json!(["pages/a.json"]));
    let mut text = json!("done");
    add_found_changes(&mut text, json!({}));
    assert_eq!(text, json!("done"));
}

#[test]
fn an_export_that_changed_names_prints_the_file_as_it_is() {
    let answer = json!({ "content": "Motor_1\n", "changed": [{ "from": "Motor 1", "to": "Motor_1" }] });
    assert_eq!(file_content(answer), json!("Motor_1\n"));
    assert!(changed_names(&json!([{ "from": "Motor 1", "to": "Motor_1" }])).ends_with("\nMotor 1 -> Motor_1\n"));
    // Written to a file, or a plain text: the answer stays.
    let written = json!({ "path": "p.sdf", "bytes": 3, "changed": [] });
    assert_eq!(file_content(written.clone()), written);
    assert_eq!(file_content(json!("Motor 1\n")), json!("Motor 1\n"));
}

#[test]
fn a_failing_command_gives_the_kind_of_its_error_and_its_exit_status() {
    let dir = temp_dir("cli-error-kinds");
    let file = dir.join("p.oec").display().to_string();
    cli(&["new_project", "--path", &file]).unwrap();
    let kind = |e: String| openecraft_api::kind_of(&e);
    assert_eq!(kind(cli(&["-p", &file, "rename_device", "--tag", "-NOPE", "--new_tag", "-K99"]).unwrap_err()), openecraft_api::ErrorKind::NotFound);
    assert_eq!(kind(cli(&["no_such_command"]).unwrap_err()), openecraft_api::ErrorKind::NotFound);
    let e = cli(&["-p", &file, "set_page", "--page", "1", "--scale", "0"]).unwrap_err();
    assert_eq!((kind(e.clone()), kind(e).exit_code()), (openecraft_api::ErrorKind::OutOfRange, 14));
    // Any other error keeps the exit status 1.
    let e = cli(&["-p", &file, "undo"]).unwrap_err();
    assert_eq!(kind(e).exit_code(), 1);
}
