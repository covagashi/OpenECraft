use super::*;

#[test]
fn tabs_and_groups_have_unique_keys_and_tips() {
    let mut keys = std::collections::BTreeSet::new();
    let mut tips = std::collections::BTreeSet::new();
    for t in TABS {
        assert!(keys.insert(t.key), "tab {} twice", t.key);
        assert!(tips.insert(t.key_tip), "key tip {} twice", t.key_tip);
        let mut groups = std::collections::BTreeSet::new();
        for g in t.groups {
            assert!(groups.insert(g.id), "group {}/{} twice", t.key, g.id);
            assert!(!g.items.is_empty(), "group {}/{} is empty", t.key, g.id);
        }
    }
    assert!(!tips.contains(&'F'), "F is the key tip of the File tab");
    assert_eq!(tab(TabId::Plugins).groups.len(), 1, "favorites, recent and external plugins are added from the registry");
}

#[test]
fn context_tabs_are_the_layout_space_the_wiring_the_simulation_and_the_lighting() {
    let ctx: Vec<TabId> = TABS.iter().filter(|t| t.context).map(|t| t.id).collect();
    assert_eq!(ctx, vec![TabId::LayoutSpace, TabId::Wiring, TabId::Simulation, TabId::Lighting]);
}

#[test]
fn the_backstage_offers_files_and_settings() {
    for c in [Cmd::Save, Cmd::SaveAs, Cmd::Settings, Cmd::Quit, Cmd::Open, Cmd::NewProject, Cmd::CloseProject, Cmd::PrintAll, Cmd::ImportDrawing] {
        assert!(places(c).iter().any(|p| p.starts_with("backstage")), "{c:?}");
    }
    assert!(places(Cmd::Undo).contains(&"quick".to_string()));
}

#[test]
fn file_open_works_without_a_project() {
    assert_eq!(BACKSTAGE[0], Entry::Page(Page::New), "the first page of the File tab");
    assert!(!BACKSTAGE.iter().any(|e| matches!(e, Entry::Command(Cmd::StartPage))), "the welcome page is a pane, not a page of File");
    for &c in Page::Open.commands() {
        assert!(!commands::needs_project(c) || c == Cmd::OpenInNewWindow, "{c:?}");
    }
    for p in [Page::Export, Page::Print, Page::Info] {
        assert!(p.needs_project(), "{p:?} shows the open project");
    }
    for p in [Page::New, Page::Open, Page::Import, Page::Help] {
        assert!(!p.needs_project(), "{p:?}");
    }
}

#[test]
fn key_tips_take_free_letters_of_the_titles() {
    let titles: Vec<String> = ["Paste", "Cut", "Copy", "Paste special", "?"].iter().map(|s| s.to_string()).collect();
    let tips = key_tips(&titles, &['F']);
    assert_eq!(tips[0], 'P');
    assert_eq!(tips[1], 'C');
    assert_eq!(tips[2], 'O', "C is taken, the next letter of Copy");
    assert_eq!(tips[3], 'A');
    assert!(tips[4].is_ascii_alphanumeric());
    let unique: std::collections::BTreeSet<char> = tips.iter().copied().collect();
    assert_eq!(unique.len(), tips.len());
    assert!(!tips.contains(&'F'));
}

#[test]
fn customisation_hides_groups_and_adds_own_ones() {
    let home = tab(TabId::Home);
    let mut c = Custom::default();
    c.set_hidden(home, &home.groups[0], true);
    assert!(c.is_hidden(home, &home.groups[0]));
    c.groups.push(CustomGroup { tab: "home".into(), title: "Mine".into(), commands: vec!["save".into(), "nonsense".into(), "wire_tool".into()] });
    let own = c.groups_of(home);
    assert_eq!(own.len(), 1);
    assert_eq!(own[0].2, vec![Cmd::Save, Cmd::WireTool]);
    let back = Custom::from_json(&c.to_json()).unwrap();
    assert_eq!(back.groups[0].commands, vec!["save".to_string(), "wire_tool".to_string()], "unknown commands are dropped");
    assert!(back.is_hidden(home, &home.groups[0]));
    c.set_hidden(home, &home.groups[0], false);
    assert!(!c.is_hidden(home, &home.groups[0]));
    assert!(Custom::from_json("not json").is_err());
    let foreign = r#"{"hidden":["mars/rover"],"groups":[{"tab":"mars","title":"x","commands":["save"]}]}"#;
    let f = Custom::from_json(foreign).unwrap();
    assert!(f.hidden.is_empty() && f.groups.is_empty());
}

#[test]
fn groups_collapse_from_the_right_until_the_tab_fits() {
    let full = [100.0, 200.0, 150.0, 60.0];
    let short = [60.0, 60.0, 60.0, 60.0];
    assert_eq!(collapsed(&full, &short, 600.0), vec![false; 4], "everything fits");
    // 510 wide: the last group would not get narrower, the third one collapses.
    assert_eq!(collapsed(&full, &short, 450.0), vec![false, false, true, false]);
    assert_eq!(collapsed(&full, &short, 300.0), vec![false, true, true, false]);
    assert_eq!(collapsed(&full, &short, 10.0), vec![true, true, true, false], "as narrow as it gets");
    assert!(collapsed(&[], &[], 0.0).is_empty());
    // The wide group had to go; the narrow one collapsed before it fits again.
    assert_eq!(collapsed(&[100.0, 400.0, 100.0], &[60.0, 60.0, 60.0], 300.0), vec![false, true, false]);
}

#[test]
fn a_command_has_one_place_in_the_ribbon() {
    // Deliberate second entry points: the navigators of Home and the quick access row.
    let mut seen: std::collections::BTreeMap<Cmd, Vec<String>> = Default::default();
    for t in TABS {
        for g in t.groups {
            if t.id == TabId::Home && g.id == "navigators" {
                continue;
            }
            for i in g.items {
                seen.entry(i.cmd()).or_default().push(format!("{}/{}", t.key, g.id));
            }
        }
    }
    let twice: Vec<_> = seen.iter().filter(|(_, p)| p.len() > 1).collect();
    assert!(twice.is_empty(), "commands in more than one group: {twice:?}");
    let search: Vec<String> = places(Cmd::CommandSearch).into_iter().filter(|p| !p.starts_with("backstage")).collect();
    assert_eq!(search, vec!["home/find".to_string()], "the box of the quick access row and Home › Find");
    assert_eq!(places(Cmd::ManagePlugins).iter().filter(|p| !p.starts_with("backstage") && *p != "view/panes").count(), 1);
    for c in [Cmd::ZoomActual, Cmd::ZoomIn, Cmd::ZoomOut, Cmd::FitPage] {
        assert!(places(c).contains(&"view/zoom".to_string()), "{c:?}");
    }
    assert!(places(Cmd::DevicesPane).contains(&"devices/navigators".to_string()));
    // The status bar and the Messages pane offer it after a cancelled check too (1.6).
    assert!(places(Cmd::CheckAgain).contains(&"project_data/check".to_string()));
}

#[test]
fn the_view_settings_of_the_panel_layout_fold_into_an_eye() {
    // Folded, the group showed the setting that is on: Wires, a schematic wire.
    let show = tab(TabId::LayoutSpace).groups.iter().find(|g| g.id == "show").unwrap();
    assert_eq!(show.icon, Some(openecraft_ui::icons::Icon::Eye));
    assert!(tab(TabId::Insert).groups.iter().all(|g| g.icon.is_none()), "tool groups show the tool that is on");
}

#[test]
fn arrow_keys_reach_every_tab_and_wrap() {
    let all: Vec<TabId> = TABS.iter().map(|t| t.id).collect();
    let mut seen = vec![all[0]];
    let mut at = all[0];
    for _ in 1..all.len() {
        at = step_tab(&all, at, 1).unwrap();
        seen.push(at);
    }
    assert_eq!(seen, all);
    assert_eq!(step_tab(&all, at, 1), Some(all[0]));
    assert_eq!(step_tab(&all, all[0], -1), Some(*all.last().unwrap()));
    // A hidden current tab starts at the first shown one.
    assert_eq!(step_tab(&[TabId::Home, TabId::Insert], TabId::Wiring, 1), Some(TabId::Home));
    assert_eq!(step_tab(&[], TabId::Home, 1), None);
}

/// The key tips of the View tab before View back, View forward and Text contrast came, in
/// tab order (English titles).
const VIEW_TIPS: &str = "FZOMPNECSDARGITVBWHJXUKLQY1234567890000000000000000";

#[test]
fn view_back_and_forward_leave_the_key_tips_of_the_view_tab_as_they_were() {
    let view = tab(TabId::View);
    let last = view.groups.last().unwrap();
    assert_eq!(last.id, "history");
    assert_eq!(last.items.iter().map(|i| i.cmd()).collect::<Vec<_>>(), [Cmd::ViewBack, Cmd::ViewForward]);
    let titles: Vec<String> = view.groups.iter().flat_map(|g| g.items.iter().map(|i| commands::def(i.cmd()).title.to_string())).collect();
    let tips: String = key_tips(&titles, &[]).into_iter().collect();
    assert_eq!(tips.len(), VIEW_TIPS.len() + 3);
    assert_eq!(&tips[..VIEW_TIPS.len()], VIEW_TIPS);
    assert_eq!(&tips[VIEW_TIPS.len()..], "000", "no letter or digit is left for them");
}

#[test]
fn own_groups_keep_commands_stored_under_a_former_id() {
    let c = Custom::from_json(r#"{"groups":[{"tab":"view","title":"Mine","commands":["saved_workspaces","save_workspace","gone"]}]}"#).unwrap();
    assert_eq!(c.groups[0].commands, ["workspace_open", "workspace_save"]);
    let (_, _, cmds) = c.groups_of(tab(TabId::View)).remove(0);
    assert_eq!(cmds, [Cmd::SavedWorkspaces, Cmd::SaveWorkspace]);
}

#[test]
fn every_backstage_entry_has_its_own_access_character_in_every_language() {
    let entries = backstage_entries();
    assert!(!entries.contains(&Entry::Separator));
    for lang in openecraft_i18n::Lang::ALL {
        let keys = openecraft_i18n::with_lang(lang, backstage_keys);
        assert_eq!(keys.len(), entries.len(), "{lang:?}");
        let unique: std::collections::BTreeSet<char> = keys.iter().copied().collect();
        assert_eq!(unique.len(), keys.len(), "{lang:?}: {keys:?}");
        // A key reaches them all: letters and digits only.
        assert!(keys.iter().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()), "{lang:?}: {keys:?}");
        assert_eq!(openecraft_i18n::with_lang(lang, backstage_keys), keys, "{lang:?}: the same every time");
    }
    let keys = openecraft_i18n::with_lang(openecraft_i18n::Lang::En, backstage_keys);
    let of = |e: Entry| keys[entries.iter().position(|x| *x == e).unwrap()];
    assert_eq!(of(Entry::Page(Page::New)), 'N');
    assert_eq!(of(Entry::Page(Page::Open)), 'O');
    assert_eq!(of(Entry::Command(Cmd::Save)), 'S');
}

#[test]
fn up_and_down_in_the_backstage_skip_disabled_entries_and_go_round() {
    let enabled = [true, false, true, true, false];
    assert_eq!(backstage_step(&enabled, 0, 1), Some(2));
    assert_eq!(backstage_step(&enabled, 2, -1), Some(0));
    assert_eq!(backstage_step(&enabled, 3, 1), Some(0), "past the last to the first");
    assert_eq!(backstage_step(&enabled, 0, -1), Some(3), "before the first to the last");
    assert_eq!(backstage_step(&enabled, 1, 1), Some(2), "from a disabled entry");
    assert_eq!(backstage_step(&[false, false], 0, 1), None);
    assert_eq!(backstage_step(&[true], 0, 1), Some(0));
}
