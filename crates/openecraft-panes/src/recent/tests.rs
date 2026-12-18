use super::*;

/// `remember` reads whether every settings file was read, a flag of the process that
/// `a_settings_file_not_read_cuts_no_recent_project` clears: the tests that remember hold
/// this lock.
static SETTINGS_READ: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn settings_read() -> std::sync::MutexGuard<'static, ()> {
    SETTINGS_READ.lock().unwrap_or_else(|e| e.into_inner())
}

fn paths(list: &[Recent]) -> Vec<&str> {
    list.iter().map(|r| r.path.as_str()).collect()
}

#[test]
fn a_list_of_an_older_version_is_read() {
    let list: Vec<Recent> = serde_json::from_str(r#"["a.oec", {"path": "b.oecproj", "date": "2026-12-01", "pinned": true}]"#).unwrap();
    let list = read(list);
    assert_eq!(paths(&list), vec!["b.oecproj", "a.oec"]);
    assert_eq!((list[0].date.as_str(), list[0].pinned, list[1].date.as_str(), list[1].pinned), ("2026-12-01", true, "", false));
    let back: Vec<Recent> = serde_json::from_str(&serde_json::to_string(&list).unwrap()).unwrap();
    assert_eq!(back, list);
}

#[test]
fn pinned_projects_stay_at_the_top_and_are_never_pushed_out() {
    let _read = settings_read();
    let mut list = Vec::new();
    remember(&mut list, "a.oec", "2026-12-01");
    remember(&mut list, "b.oec", "2026-12-02");
    pin(&mut list, "a.oec", true);
    assert_eq!(paths(&list), vec!["a.oec", "b.oec"]);
    for i in 0..20 {
        remember(&mut list, &format!("p{i}.oec"), "2026-12-03");
    }
    assert_eq!(list.len(), KEPT + 1);
    assert_eq!(list[0].path, "a.oec");
    assert!(!paths(&list).contains(&"b.oec"));
    // Opening a pinned one dates it and leaves it in its place.
    remember(&mut list, "a.oec", "2026-12-08");
    assert_eq!((list[0].path.as_str(), list[0].date.as_str()), ("a.oec", "2026-12-08"));
    remember(&mut list, "p3.oec", "2026-12-08");
    assert_eq!(paths(&list)[..2], ["a.oec", "p3.oec"]);
    pin(&mut list, "p19.oec", true);
    assert_eq!(paths(&list)[..2], ["a.oec", "p19.oec"]);
    pin(&mut list, "a.oec", false);
    assert_eq!(paths(&list)[..2], ["p19.oec", "a.oec"]);
    forget(&mut list, "a.oec");
    assert!(!paths(&list).contains(&"a.oec"));
}

#[test]
fn the_mode_tells_how_a_project_is_stored() {
    assert_eq!(mode("C:/p/Plant/Plant.oecproj"), "Project folder");
    assert_eq!(mode("plant.OECP"), "Split project");
    assert_eq!(mode("plant.oecz"), "Archive");
    assert_eq!(mode("plant.oec"), "Project file");
    assert_eq!(Recent { path: "x.oecz".into(), ..Default::default() }.mode(), "Archive");
}

#[test]
fn the_templates_used_lately_come_first() {
    let mut recent = Vec::new();
    for name in ["Machine", "Empty", "Machine", "Motor", "A", "B", "C", "D"] {
        remember_template(&mut recent, name);
    }
    assert_eq!(recent, vec!["D", "C", "B", "A", "Motor"]);
    let lib = vec!["Empty", "Machine", "Motor", "B", "Z"];
    assert_eq!(recent_first(lib, |n| n.to_string(), &recent), vec!["B", "Motor", "Empty", "Machine", "Z"]);
}

#[test]
fn an_older_version_keeps_its_list_of_paths() {
    let list = read(serde_json::from_str(r#"[{"path": "b.oecproj", "date": "2026-12-01", "pinned": true}, {"path": "a.oec", "date": "2026-12-02"}]"#).unwrap());
    // What an older version reads: plain paths.
    let old = serde_json::to_string(&plain_paths(&list)).unwrap();
    assert_eq!(serde_json::from_str::<Vec<String>>(&old).unwrap(), vec!["b.oecproj", "a.oec"]);
    // The days and pins come back from the new key; what the older version opened since
    // comes first after the pinned ones.
    let older: Vec<Recent> = serde_json::from_str(r#"["c.oec", "a.oec"]"#).unwrap();
    let back = load(Some(list.clone()), Some(older.clone()));
    assert_eq!(paths(&back), vec!["b.oecproj", "c.oec", "a.oec"]);
    assert!(back[0].pinned && back[2].date == "2026-12-02");
    // A list of an older version alone.
    assert_eq!(paths(&load(None, Some(older))), vec!["c.oec", "a.oec"]);
}

#[test]
fn a_project_an_older_version_opened_lately_stays_in_a_full_list() {
    let _read = settings_read();
    let mut list = Vec::new();
    for i in 0..KEPT {
        remember(&mut list, &format!("p{i}.oec"), "2026-12-01");
    }
    pin(&mut list, "p0.oec", true);
    let older: Vec<Recent> = serde_json::from_str(r#"["z.oec", "p11.oec"]"#).unwrap();
    let back = load(Some(list), Some(older));
    assert_eq!(paths(&back)[..2], ["p0.oec", "z.oec"]);
    assert_eq!(back.iter().filter(|r| !r.pinned).count(), KEPT);
    // The next project opened keeps it too.
    let mut back = back;
    remember(&mut back, "new.oec", "2026-12-08");
    assert!(paths(&back).contains(&"z.oec"), "{:?}", paths(&back));
}

#[test]
fn file_open_groups_the_projects_by_the_day_they_were_opened() {
    let at = |date: &str| Recent { path: "p".into(), date: date.into(), pinned: false };
    assert_eq!(when(&at("2026-03-01"), "2026-03-01"), When::Today);
    assert_eq!(when(&at("2026-02-28"), "2026-03-01"), When::Yesterday, "across the end of a month");
    assert_eq!(when(&at("2025-12-31"), "2026-01-01"), When::Yesterday, "across the end of a year");
    assert_eq!(when(&at("2026-02-22"), "2026-03-01"), When::LastWeek);
    assert_eq!(when(&at("2026-02-21"), "2026-03-01"), When::Older);
    assert_eq!(when(&at(""), "2026-03-01"), When::Older, "lists of older versions have no day");
    assert_eq!(when(&Recent { pinned: true, ..at("2020-01-01") }, "2026-03-01"), When::Pinned);
    assert_eq!(day_number("1970-01-01"), Some(0));
    assert_eq!(day_number("2000-03-01"), Some(11_017));
    assert_eq!(day_number("2026-13-01"), None);
}

#[test]
fn the_setting_of_the_recent_projects_limits_the_unpinned_ones() {
    let _read = settings_read();
    use openecraft_core::settings::{with_levels, Levels, RECENT_PROJECTS};
    let levels = Levels { user: [(RECENT_PROJECTS.to_string(), "2".to_string())].into_iter().collect(), ..Levels::default() };
    let mut list = Vec::new();
    remember(&mut list, "pinned.oec", "2026-12-01");
    pin(&mut list, "pinned.oec", true);
    with_levels(levels, || {
        for i in 0..5 {
            remember(&mut list, &format!("p{i}.oec"), "2026-12-02");
        }
    });
    assert_eq!(list.iter().map(|r| r.path.as_str()).collect::<Vec<_>>(), ["pinned.oec", "p4.oec", "p3.oec"]);
    keep(&mut list, 0);
    assert_eq!(list.len(), 1, "pinned projects stay");
}

#[test]
fn a_settings_file_not_read_cuts_no_recent_project() {
    let _read = settings_read();
    let list: Vec<Recent> = (0..30).map(|i| Recent { path: format!("p{i}.oec"), date: "2026-12-01".into(), pinned: false }).collect();
    assert_eq!(load(Some(list.clone()), None).len(), 30, "loading cuts nothing");
    assert_eq!(shown(&list).count(), KEPT);
    openecraft_core::settings::set_all_read(false);
    let mut kept = list.clone();
    remember(&mut kept, "new.oec", "2026-12-02");
    openecraft_core::settings::set_all_read(true);
    assert_eq!(kept.len(), 31);
}
