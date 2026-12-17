use super::*;
use crate::model::SymbolInst;

/// A project with the user symbol `key` and one placed symbol of it on its first page.
fn placed(key: &str, id: u64, sym: &str) -> Project {
    let mut prj = Project::default();
    prj.symbols.push(UserSymbol { key: key.into(), name: "Test symbol".into(), ..Default::default() });
    prj.pages[0].symbols.push(SymbolInst { id, sym: sym.into(), ..Default::default() });
    prj
}

/// The ids a selection holds.
fn sel(ids: &[u64]) -> BTreeSet<u64> {
    ids.iter().copied().collect()
}

#[test]
fn selected_gives_the_key_of_the_selected_user_symbol() {
    let prj = placed("user:test", 7, "user:test");
    assert_eq!(selected(&prj, 0, &sel(&[7])).as_deref(), Some("user:test"));
    // Nothing selected, another id and another page.
    assert_eq!(selected(&prj, 0, &sel(&[])), None);
    assert_eq!(selected(&prj, 0, &sel(&[8])), None);
    assert_eq!(selected(&prj, 1, &sel(&[7])), None);
}

#[test]
fn selected_gives_the_key_without_the_scale_of_a_placed_symbol() {
    let prj = placed("user:test", 7, "user:test@0.5");
    assert_eq!(selected(&prj, 0, &sel(&[7])).as_deref(), Some("user:test"));
}

#[test]
fn selected_passes_over_builtin_and_missing_symbols() {
    let mut prj = Project::default();
    prj.pages[0].symbols.push(SymbolInst { id: 7, sym: "coil".into(), ..Default::default() });
    prj.pages[0].symbols.push(SymbolInst { id: 8, sym: "user:gone".into(), ..Default::default() });
    assert_eq!(selected(&prj, 0, &sel(&[7])), None);
    assert_eq!(selected(&prj, 0, &sel(&[8])), None);
}

#[test]
fn selected_takes_the_first_symbol_of_the_page() {
    let mut prj = placed("user:test", 7, "user:test");
    prj.pages[0].symbols.push(SymbolInst { id: 8, sym: "coil".into(), ..Default::default() });
    // The page decides, not the order the selection was made in.
    assert_eq!(selected(&prj, 0, &sel(&[8, 7])).as_deref(), Some("user:test"));
    assert_eq!(selected(&prj, 0, &sel(&[7, 8])).as_deref(), Some("user:test"));
}
