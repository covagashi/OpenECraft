use super::*;
use crate::testing::temp_dir;

fn write(log: &FileLog, level: Level, target: &str, message: &str) {
    log.log(&Record::builder().level(level).target(target).args(format_args!("{message}")).build());
}

#[test]
fn a_traced_module_writes_its_lines_and_the_others_only_their_errors() {
    let path = temp_dir("log-file").join("cli.log");
    let log = FileLog::open(&path, "tools, mcp").unwrap();
    assert_eq!(log.level(), LevelFilter::Trace);
    write(&log, Level::Debug, "openecraft_cli::tools", "call add_page");
    write(&log, Level::Debug, "openecraft_cli::session", "open p.oec");
    write(&log, Level::Warn, "openecraft_cli::session", "add_page failed [not_found]: No page named 9");
    write(&log, Level::Trace, "openecraft_cli::mcp", "message tools/call");
    log.flush();
    let text = std::fs::read_to_string(&path).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 3, "{text}");
    assert!(lines[0].ends_with(" DEBUG openecraft_cli::tools: call add_page"), "{text}");
    assert!(lines[1].ends_with(" WARN  openecraft_cli::session: add_page failed [not_found]: No page named 9"), "{text}");
    assert!(lines[2].ends_with(" TRACE openecraft_cli::mcp: message tools/call"), "{text}");
    // Each line starts with the time in UTC.
    let time = lines[0].split(' ').next().unwrap();
    assert_eq!((time.len(), &time[10..11], &time[23..]), (24, "T", "Z"), "{time}");
}

#[test]
fn without_traces_only_warnings_and_errors_are_written() {
    let path = temp_dir("log-file-quiet").join("cli.log");
    let log = FileLog::open(&path, "").unwrap();
    assert_eq!(log.level(), LevelFilter::Warn);
    write(&log, Level::Debug, "openecraft_cli::tools", "call add_page");
    write(&log, Level::Error, "panic", "assertion failed");
    let text = std::fs::read_to_string(&path).unwrap();
    assert_eq!(text.lines().count(), 1, "{text}");
    assert!(text.contains(" ERROR panic: assertion failed"), "{text}");
}

#[test]
fn modules_match_whole_parts_of_the_path() {
    let log = FileLog::open(&temp_dir("log-file-match").join("cli.log"), "tools").unwrap();
    assert!(log.traced("openecraft_cli::tools") && log.traced("openecraft_cli::tools::pages") && log.traced("tools"));
    assert!(!log.traced("openecraft_cli::toolset") && !log.traced("openecraft_cli::session"));
    assert!(FileLog::open(&temp_dir("log-file-all").join("cli.log"), "*").unwrap().traced("openecraft_client::endpoint"));
}

#[test]
fn the_time_is_utc_with_milliseconds() {
    let time = std::time::UNIX_EPOCH + std::time::Duration::from_millis(1_765_531_800_250);
    assert_eq!(timestamp(time), "2025-12-12T09:30:00.250Z");
}
