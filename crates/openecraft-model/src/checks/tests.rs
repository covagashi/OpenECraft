use super::*;
use crate::model::checks::Accepted;

/// Two pages, a symbol on each: their ids, the page ids first.
fn two_pages() -> (Project, [u64; 4]) {
    let mut prj = Project::default();
    prj.pages.clear();
    let mut ids = [0; 4];
    for i in 0..2 {
        let (page, sym) = (prj.new_id(), prj.new_id());
        let mut pg = Page::new(page, &(i + 1).to_string(), "", PageKind::Schematic);
        pg.symbols.push(SymbolInst { id: sym, sym: "motor3".into(), tag: format!("-M{i}"), ..Default::default() });
        prj.pages.push(pg);
        (ids[i], ids[2 + i]) = (page, sym);
    }
    (prj, ids)
}

fn accepted(prj: &mut Project, keys: &[String]) {
    prj.check_settings.accepted = keys.iter().map(|id| Accepted { id: id.clone(), ..Default::default() }).collect();
}

fn kept(prj: &Project) -> Vec<&str> {
    prj.check_settings.accepted.iter().map(|a| a.id.as_str()).collect()
}

/// The state of a finding goes with the last of its objects; one about an object left, about no
/// object or about objects gone before stays.
#[test]
fn a_finding_state_goes_with_the_last_of_its_objects() {
    let (mut prj, [p1, _, m1, m2]) = two_pages();
    let key = |ids: &str| format!("devices.3f9a1c:0000abcd:{ids}");
    accepted(&mut prj, &[key(&m1.to_string()), key(&format!("{m1}+{m2}")), key("0"), key("999")]);
    let before = prj.clone();
    prj.pages[0].symbols.clear();
    assert_eq!(follow(&mut prj, &before, Some(&[p1])), 1);
    assert_eq!(kept(&prj), [key(&format!("{m1}+{m2}")), key("0"), key("999")], "-M2 is left; no object; gone before");

    let before = prj.clone();
    prj.pages[1].symbols.clear();
    assert_eq!(follow(&mut prj, &before, None), 1, "the last object of the pair");
    assert_eq!(kept(&prj), [key("0"), key("999")]);
}

/// A message about an object on a page and one beside the pages (a plugin's, about an enclosure) stays while the
/// enclosure is there.
#[test]
fn a_finding_state_stays_while_an_object_beside_the_pages_is_left() {
    let (mut prj, [p1, _, m1, _]) = two_pages();
    let enclosure = prj.new_id();
    prj.layout.enclosures.push(crate::model::panel::Enclosure { id: enclosure, ..Default::default() });
    let key = format!("devices.3f9a1c:0000abcd:{m1}+{enclosure}");
    accepted(&mut prj, std::slice::from_ref(&key));
    let before = prj.clone();
    prj.pages[0].symbols.clear();
    assert_eq!(follow(&mut prj, &before, Some(&[p1])), 0);
    assert_eq!(kept(&prj), [key]);
}

/// A step that deletes nothing, or moves an object to another page, keeps every state.
#[test]
fn a_finding_state_stays_while_its_object_exists() {
    let (mut prj, [p1, p2, m1, _]) = two_pages();
    accepted(&mut prj, &[format!("devices.3f9a1c:0000abcd:{m1}")]);
    let before = prj.clone();
    prj.pages[0].symbols[0].tag = "-M9".into();
    assert_eq!(follow(&mut prj, &before, Some(&[p1])), 0);
    let before = prj.clone();
    let moved = prj.pages[0].symbols.remove(0);
    prj.pages[1].symbols.push(moved);
    assert_eq!(follow(&mut prj, &before, Some(&[p1, p2])), 0);
    assert_eq!(follow(&mut prj, &before, Some(&[p1])), 0, "found on the page not compared");
    // A page deleted takes the states of what it held.
    let before = prj.clone();
    prj.pages.remove(1);
    assert_eq!(follow(&mut prj, &before, None), 1);
    assert!(prj.check_settings.accepted.is_empty());
}
