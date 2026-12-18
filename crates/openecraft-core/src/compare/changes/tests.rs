use super::*;
use crate::model::{Page, PageKind};
use crate::sample::demo_project;

fn find<'a>(c: &'a [ObjectChange], object: &str, id: u64) -> Vec<&'a ObjectChange> {
    c.iter().filter(|x| x.object == object && x.id == Some(id)).collect()
}

#[test]
fn equal_states_have_no_changes() {
    let prj = demo_project();
    assert_eq!(changes(&prj, &prj.clone()), Vec::new());
}

#[test]
fn objects_pair_by_id() {
    let a = demo_project();
    let mut b = a.clone();
    // A renamed device: changed, not removed and added.
    let tag = a.devices.keys().find(|t| a.device_id(t).is_some()).unwrap().clone();
    let device = a.device_id(&tag).unwrap();
    crate::ops::rename_device(&mut b, &tag, "-Q99");
    // A symbol moved to another page.
    let (from, to) = (1, 2);
    let at = b.pages[from].symbols.iter().position(|s| !s.is_placement() && s.tag != tag).unwrap();
    let sym = b.pages[from].symbols.remove(at);
    let symbol = sym.id;
    b.pages[to].symbols.push(sym);
    // An added page and a removed cable.
    let page = b.new_id();
    b.pages.push(Page::new(page, "99", "extra", PageKind::Schematic));
    let cable = b.cables.remove(0).id;

    let c = changes(&a, &b);
    let renamed = find(&c, "Device", device);
    assert!(renamed.iter().all(|x| x.kind == Kind::Changed), "{renamed:?}");
    assert!(renamed.iter().any(|x| x.property == "Device tag" && x.old == tag && x.new == "-Q99"), "{renamed:?}");
    assert!(!c.iter().any(|x| x.object == "Device" && x.kind != Kind::Changed), "{c:?}");

    let moved = find(&c, "Symbol", symbol);
    assert_eq!(moved.len(), 1, "{moved:?}");
    assert_eq!(moved[0].kind, Kind::Moved);
    assert_eq!(moved[0].page, Some(b.pages[to].id));
    assert_eq!((moved[0].old.clone(), moved[0].new.clone()), (page_name(&a.pages[from]), page_name(&b.pages[to])));

    assert_eq!(find(&c, "Page", page).iter().map(|x| x.kind).collect::<Vec<_>>(), [Kind::Added]);
    assert_eq!(find(&c, "Cable", cable).iter().map(|x| x.kind).collect::<Vec<_>>(), [Kind::Removed]);
    // The other way round, the same objects with the opposite kinds.
    let back = changes(&b, &a);
    assert_eq!(find(&back, "Page", page)[0].kind, Kind::Removed);
    assert_eq!(find(&back, "Cable", cable)[0].kind, Kind::Added);
    assert_eq!(find(&back, "Symbol", symbol)[0].page, Some(a.pages[from].id));
}

#[test]
fn a_moved_item_brings_its_changes_along_also_to_a_new_page() {
    let a = demo_project();
    let mut b = a.clone();
    let at = b.pages[1].symbols.iter().position(|s| !s.is_placement()).unwrap();
    let mut sym = b.pages[1].symbols.remove(at);
    sym.function_text = "moved along".into();
    let id = sym.id;
    let page = b.new_id();
    let mut new = Page::new(page, "99", "extra", PageKind::Schematic);
    new.symbols.push(sym);
    b.pages.push(new);

    let c = changes(&a, &b);
    let found = find(&c, "Symbol", id);
    assert_eq!(found.iter().map(|x| x.kind).collect::<Vec<_>>(), [Kind::Moved, Kind::Changed], "{found:?}");
    assert_eq!((found[0].page, found[0].old.clone()), (Some(page), page_name(&a.pages[1])));
    assert_eq!((found[1].property.as_str(), found[1].new.as_str()), ("Function text", "moved along"));
    // The page it was on is gone: the item is not.
    let back = changes(&b, &a);
    assert_eq!(find(&back, "Page", page)[0].kind, Kind::Removed);
    let found = find(&back, "Symbol", id);
    assert_eq!(found.iter().map(|x| x.kind).collect::<Vec<_>>(), [Kind::Moved, Kind::Changed], "{found:?}");
    assert_eq!(found[0].page, Some(a.pages[1].id));
}

#[test]
fn changed_properties_are_listed_one_by_one() {
    let a = demo_project();
    let mut b = a.clone();
    let id = b.cables[0].id;
    b.cables[0].length = 12.0;
    b.parts[0].description = "other".into();
    b.info.name = "renamed".into();
    let c = changes(&a, &b);
    let cable = find(&c, "Cable", id);
    assert_eq!(cable.len(), 1, "{cable:?}");
    assert_eq!((cable[0].property.as_str(), cable[0].new.as_str()), ("length", "12.0"));
    let part = c.iter().find(|x| x.object == "Part").unwrap();
    assert_eq!((part.id, part.name.as_str(), part.property.as_str()), (None, a.parts[0].number.as_str(), "description"));
    assert!(c.iter().any(|x| x.object == "Settings" && x.kind == Kind::Changed));
}
