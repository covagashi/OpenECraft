use super::*;

fn en(d: &Def) -> String {
    d.title.to_string()
}

/// The command of the editor for `text`, without plugins.
fn best_cmd(text: &str, label: impl Fn(&Def) -> String) -> Option<Cmd> {
    match best(text, label, &[]) {
        Some(Hit::Cmd(c)) => Some(c),
        _ => None,
    }
}

fn cmds(text: &str, label: impl Fn(&Def) -> String) -> Vec<Hit> {
    matches(text, label, &[])
}

#[test]
fn aliases_are_lower_case_unique_and_no_command_id() {
    let mut seen = std::collections::BTreeSet::new();
    for (a, _) in ALIASES {
        assert!(a.chars().all(|c| c.is_ascii_lowercase()), "alias {a}");
        assert!(seen.insert(*a), "alias {a} twice");
        assert!(commands::by_id(a).is_none(), "alias {a} is the id of a command");
    }
}

#[test]
fn an_alias_runs_its_command() {
    assert_eq!(best_cmd("l", en), Some(Cmd::LineTool));
    assert_eq!(best_cmd(" REC ", en), Some(Cmd::RectTool));
    assert_eq!(best_cmd("cp", en), Some(Cmd::Copy));
    assert_eq!(aliases(Cmd::Copy), ["co", "cp"]);
}

#[test]
fn sec_keeps_the_second_page_and_sect_the_section_view() {
    assert_eq!(best_cmd("sec", en), Some(Cmd::SecondPageRight));
    assert_eq!(best_cmd("sect", en), Some(Cmd::ModelViewSection));
}

#[test]
fn spl_runs_the_spline_tool_and_sp_still_the_special_text() {
    assert_eq!(best_cmd("sp", en), Some(Cmd::SpecialText));
    assert_eq!(best_cmd("spl", en), Some(Cmd::SplineTool));
    assert_eq!(best_cmd("spline", en), Some(Cmd::SplineTool));
    assert_eq!(best_cmd("split", en), Some(Cmd::SaveAsSplit));
}

/// The titles of other commands, in every language, that start with `alias`: typing
/// the alias used to run the first of them and runs `cmd` instead.
fn titles_taken(alias: &str, cmd: Cmd) -> Vec<String> {
    let mut taken = Vec::new();
    for lang in openecraft_i18n::Lang::ALL {
        for d in commands::ALL.iter().filter(|d| d.cmd != cmd) {
            let title = openecraft_i18n::with_lang(lang, || openecraft_i18n::tr(d.title).to_lowercase());
            if title.starts_with(alias) {
                taken.push(format!("{alias} {} {}", lang.code(), d.id));
            }
        }
    }
    taken
}

/// Aliases that take the titles starting with them on purpose: the short aliases of
/// CAD programs, and `sec` and `sect`, which keep what they ran before the sector tool.
const TAKEN_ON_PURPOSE: &[&str] = &[
    "l", "rec", "c", "el", "a", "pl", "pol", "t", "w", "j", "co", "cp", "x", "m", "ro", "mi", "e", "del", "al", "u", "re", "sel", "all", "f",
    "ze", "za", "zi", "zo", "gr", "pr", "new", "op", "sa", "pri", "dal", "dh", "dv", "pg", "sec", "sect",
];

#[test]
fn a_new_alias_takes_no_translated_title_of_another_command() {
    let taken: Vec<String> = ALIASES.iter().filter(|(a, _)| !TAKEN_ON_PURPOSE.contains(a)).flat_map(|(a, c)| titles_taken(a, *c)).collect();
    assert!(taken.is_empty(), "{}", taken.join("\n"));
    // `pie` for the sector would take the T-junction of Spanish and Romanian.
    let pie = titles_taken("pie", Cmd::SectorTool);
    assert!(pie.contains(&"pie es t_junction".to_string()) && pie.contains(&"pie ro t_junction".to_string()), "{pie:?}");
}

#[test]
fn every_command_runs_by_its_name() {
    for d in commands::ALL {
        assert_eq!(best_cmd(d.id, en), Some(d.cmd), "{}", d.id);
        assert_eq!(best_cmd(&d.id.replace('_', " "), en), Some(d.cmd), "{}", d.id);
    }
}

#[test]
fn prefixes_and_titles_find_commands() {
    assert_eq!(best_cmd("save_a", en), Some(Cmd::SaveAs));
    assert_eq!(best_cmd("Save as", en), Some(Cmd::SaveAs));
    assert_eq!(best_cmd("zoom in", en), Some(Cmd::ZoomIn));
    assert!(cmds("rotat", en).contains(&Hit::Cmd(Cmd::Rotate)));
    // The translated title is matched, not only the id.
    let german = |d: &Def| if d.cmd == Cmd::Undo { "Rückgängig".to_string() } else { en(d) };
    assert_eq!(best_cmd("rückg", german), Some(Cmd::Undo));
    assert!(cmds("", en).is_empty());
    assert!(cmds("qqqzzz", en).is_empty());
}

/// Review of #428: the commands of the plugins run from the command line too.
#[test]
fn plugin_commands_run_by_their_name() {
    let plugins = ["align_items", "copy_items", "renumber_wires"];
    assert_eq!(best("align_items", en, &plugins), Some(Hit::Plugin(0)));
    assert_eq!(best("copy items", en, &plugins), Some(Hit::Plugin(1)));
    assert_eq!(best("renumber_w", en, &plugins), Some(Hit::Plugin(2)), "a prefix");
    // The commands of the editor come first: an alias, an id.
    assert_eq!(best("co", en, &plugins), Some(Hit::Cmd(Cmd::Copy)));
    assert_eq!(best("copy", en, &plugins), Some(Hit::Cmd(Cmd::Copy)));
    assert_eq!(best("align", en, &plugins), Some(Hit::Cmd(Cmd::Align)));
    assert!(matches("qqqzzz", en, &plugins).is_empty());
}
