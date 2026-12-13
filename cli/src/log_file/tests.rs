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
    write(&log, Level::Warn, "openecraft_cli::session", "add_page failed [not_found]");
    write(&log, Level::Trace, "openecraft_cli::mcp", "message tools/call");
    log.flush();
    let text = std::fs::read_to_string(&path).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 3, "{text}");
    assert!(lines[0].ends_with(" DEBUG openecraft_cli::tools: call add_page"), "{text}");
    assert!(lines[1].ends_with(" WARN  openecraft_cli::session: add_page failed [not_found]"), "{text}");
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
    assert!(log.traced("openecraft_cli::tools") && log.traced("openecraft_cli::tools::pages") && !log.traced("tools"));
    assert!(!log.traced("openecraft_cli::toolset") && !log.traced("openecraft_cli::session"));
    assert!(FileLog::open(&temp_dir("log-file-all").join("cli.log"), "*").unwrap().traced("openecraft_client::endpoint"));
}

/// The HTTP crates write the requests with their tokens and passwords at the level trace.
#[test]
fn other_crates_are_never_traced() {
    let path = temp_dir("log-file-others").join("cli.log");
    let log = FileLog::open(&path, "*, ureq_proto, util").unwrap();
    for target in ["ureq_proto::util", "ureq::unversioned::transport", "rustls::client"] {
        let meta = Metadata::builder().level(Level::Trace).target(target).build();
        assert!(!log.enabled(&meta), "{target}");
        write(&log, Level::Trace, target, "Authorization: Bearer secret");
    }
    assert!(!std::fs::read_to_string(&path).unwrap_or_default().contains("secret"));
}

#[test]
fn a_record_stays_on_its_line() {
    let path = temp_dir("log-file-lines").join("cli.log");
    let log = FileLog::open(&path, "").unwrap();
    write(&log, Level::Error, "panic", "one\n2026-01-01T00:00:00.000Z WARN  forged: line\r\\end");
    let text = std::fs::read_to_string(&path).unwrap();
    assert_eq!(text.lines().count(), 1, "{text}");
    assert!(text.trim_end().ends_with(r" ERROR panic: one\n2026-01-01T00:00:00.000Z WARN  forged: line\r\\end"), "{text}");
}

/// A log left switched on (an MCP server with traces) stays bounded: a full file is moved to `<file>.old`.
#[test]
fn a_full_log_file_is_moved_aside() {
    let dir = temp_dir("log-file-size");
    let (path, old) = (dir.join("cli.log"), dir.join("cli.log.old"));
    let log = FileLog::open_limited(&path, "", 400).unwrap();
    for i in 0..18 {
        write(&log, Level::Warn, "openecraft_cli::tools", &format!("add_page failed [not_found] {i:02}"));
    }
    log.flush();
    drop(log);
    let (now, before) = (std::fs::read_to_string(&path).unwrap(), std::fs::read_to_string(&old).unwrap());
    assert!(now.len() < 400 && before.len() < 500, "{now}\n{before}");
    assert!(now.trim_end().ends_with(" 17"), "the newest lines are in the file: {now}");
    assert!(before.lines().count() > 1 && before.trim_end().ends_with(" 14"), "{before}");
    // A file that is already full when the log is opened is moved aside first.
    std::fs::write(&path, "x".repeat(400)).unwrap();
    let log = FileLog::open_limited(&path, "", 400).unwrap();
    write(&log, Level::Error, "panic", "after");
    log.flush();
    assert!(std::fs::read_to_string(&path).unwrap().ends_with(" ERROR panic: after\n"));
    assert_eq!(std::fs::read_to_string(&old).unwrap(), "x".repeat(400));
}

