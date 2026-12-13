use super::*;

fn pt(x: f32, y: f32) -> P {
    P { x, y }
}

/// A page with a symbol and a rectangle that share the id 7 (as after a merge, before
/// Verify › Repair) and a second symbol 8.
fn page_with_a_shared_id() -> Page {
    let mut page = Page::default();
    page.symbols.push(SymbolInst { id: 7, sym: "coil".into(), pos: pt(10.0, 10.0), ..Default::default() });
    page.symbols.push(SymbolInst { id: 8, sym: "coil".into(), pos: pt(50.0, 10.0), ..Default::default() });
    page.graphics_mut().shapes_mut().push(Shape { id: 7, a: pt(0.0, 0.0), b: pt(20.0, 20.0), ..Default::default() });
    page
}

#[test]
fn a_selection_holds_drawn_items_by_the_ids_of_the_drawn_items() {
    let page = page_with_a_shared_id();
    assert!(!selects_drawn(&page, &BTreeSet::new()));
    assert!(!selects_drawn(&page, &BTreeSet::from([8])));
    assert!(selects_drawn(&page, &BTreeSet::from([7])));
    assert!(selects_drawn(&page, &BTreeSet::from([7, 8])));
    assert!(!selects_drawn(&Page::default(), &BTreeSet::from([7])));
}

#[test]
fn a_shape_sharing_its_id_with_a_symbol_is_moved_copied_and_deleted_with_it() {
    let mut page = page_with_a_shared_id();
    let sel = BTreeSet::from([7]);
    translate(&mut page, &sel, &[], pt(5.0, 0.0));
    let shape = &page.graphics().shapes()[0];
    assert_eq!((shape.a.x, shape.b.x), (5.0, 25.0));
    let clip = copy(&page, &sel);
    assert_eq!(clip.shapes.len(), 1);
    assert_eq!(clip.symbols.len(), 1);
    delete(&mut page, &sel);
    assert!(page.graphics().shapes().is_empty());
    assert_eq!(page.symbols.iter().map(|s| s.id).collect::<Vec<_>>(), vec![8]);
}

#[test]
fn moving_symbols_alone_leaves_the_drawn_items_where_they_are() {
    let mut page = page_with_a_shared_id();
    translate(&mut page, &BTreeSet::from([8]), &[], pt(5.0, 0.0));
    let shape = &page.graphics().shapes()[0];
    assert_eq!((shape.a.x, shape.b.x), (0.0, 20.0));
    let clip = copy(&page, &BTreeSet::from([8]));
    assert!(clip.shapes.is_empty());
}

#[test]
fn restack_brings_placements_to_the_front_or_back_of_their_kind() {
    let mut page = Page::default();
    for id in 1..=3 {
        page.symbols.push(SymbolInst { id, sym: "coil".into(), ..Default::default() });
    }
    page.texts.push(TextItem { id: 4, ..Default::default() });
    page.texts.push(TextItem { id: 5, ..Default::default() });
    page.graphics_mut().shapes_mut().push(Shape { id: 6, ..Default::default() });
    page.graphics_mut().shapes_mut().push(Shape { id: 7, ..Default::default() });
    let order = |page: &Page| -> (Vec<u64>, Vec<u64>, Vec<u64>) {
        (page.symbols.iter().map(|s| s.id).collect(), page.texts.iter().map(|t| t.id).collect(), page.graphics().shapes().iter().map(|s| s.id).collect())
    };
    assert_eq!(restack(&mut page, &BTreeSet::from([1, 4, 6]), true), 3);
    assert_eq!(order(&page), (vec![2, 3, 1], vec![5, 4], vec![7, 6]));
    assert_eq!(restack(&mut page, &BTreeSet::from([3, 6]), false), 2);
    assert_eq!(order(&page), (vec![3, 2, 1], vec![5, 4], vec![6, 7]));
    assert_eq!(restack(&mut page, &BTreeSet::from([99]), true), 0, "no such item, nothing moves");
    assert_eq!(order(&page), (vec![3, 2, 1], vec![5, 4], vec![6, 7]));
    assert_eq!(restack(&mut page, &BTreeSet::from([1]), true), 0, "already in front, nothing moves");
    assert_eq!(order(&page), (vec![3, 2, 1], vec![5, 4], vec![6, 7]));
}
