use super::*;

fn point(rot: u8, mirror: bool) -> SymbolInst {
    SymbolInst { id: 1, sym: "intr".into(), pos: p(100.0, 100.0), rot, mirror, label: "L1_OUT".into(), ..Default::default() }
}

fn overlap(a: &R, b: &R) -> bool {
    a.min.x < b.max.x && b.min.x < a.max.x && a.min.y < b.max.y && b.min.y < a.max.y
}

/// Areas of the name and of a cross reference to two pages.
fn areas(def: &SymbolDef, s: &SymbolInst, (label, xref): (TextPlace, TextPlace)) -> (R, R) {
    (text_area(s.pos + label.offset, &s.label, label_size(def), label.anchor), text_area(s.pos + xref.offset, "/12.3 /14.1", SMALL_SIZE, xref.anchor))
}

#[test]
fn texts_keep_clear_of_the_arrow_the_conductor_and_each_other() {
    let prj = Project::default();
    let def = prj.symbol("intr").unwrap();
    for rot in 0..4 {
        for mirror in [false, true] {
            let s = point(rot, mirror);
            let arrow = def.world_bounds(s.pos, s.rot, s.mirror).expand(-0.5);
            let pin = def.pin_world(0, s.pos, s.rot, s.mirror);
            let back = pin - (arrow.center() - pin) * 10.0;
            let conductor = R::from_points(pin, back).expand(0.1);
            for side in TextSide::ALL {
                let (label, xref) = areas(&def, &s, side_places(&def, &s, side));
                let at = format!("rot {rot}, mirror {mirror}, {side:?}");
                assert!(!overlap(&label, &arrow), "name on the arrow: {at}");
                assert!(!overlap(&xref, &arrow), "cross reference on the arrow: {at}");
                assert!(!overlap(&label, &xref), "texts on each other: {at}");
                assert!(!overlap(&label, &conductor) && !overlap(&xref, &conductor), "texts on the conductor: {at}");
            }
        }
    }
}

#[test]
fn horizontal_points_show_name_and_cross_reference_along_the_conductor() {
    let prj = Project::default();
    let def = prj.symbol("intr").unwrap();
    // Three quarter turns: the arrow points to the right, the conductor comes from the left.
    let (label, xref) = interruption_places(&def, &point(3, false));
    assert_eq!((label.anchor, xref.anchor), (Anchor::Right, Anchor::Right));
    assert_eq!((label.offset.x, xref.offset.x), (0.0, 0.0), "ending at the connection point");
    assert!(label.offset.y < -2.0 && xref.offset.y > 1.0, "the name above, the cross reference below");
    // One quarter turn: to the left, starting at the connection point.
    let (label, xref) = interruption_places(&def, &point(1, false));
    assert_eq!((label.anchor, xref.anchor), (Anchor::Left, Anchor::Left));
    assert_eq!((label.offset.x, xref.offset.x), (0.0, 0.0));
    // Right of a right arrow: one line after the tip, for conductors 4 mm apart.
    let s = SymbolInst { text_side: TextSide::Right, ..point(3, false) };
    let (label, xref) = interruption_places(&def, &s);
    assert_eq!((label.offset.y, xref.offset.y), (0.0, 0.0), "on the axis of the conductor");
    assert!(label.offset.x > 2.7 && xref.offset.x > label.offset.x + name_width("L1_OUT", 2.5));
    // Vertical: the name beside the arrow, the cross reference below it.
    let (label, xref) = interruption_places(&def, &point(0, false));
    assert_eq!(label.anchor, Anchor::Left);
    assert!(label.offset.x > 1.5 && xref.offset.x == label.offset.x && xref.offset.y > label.offset.y);
}

#[test]
fn texts_placed_by_hand_win_until_a_side_is_chosen() {
    let prj = Project::default();
    let def = prj.symbol("intr").unwrap();
    let mut s = point(3, false);
    assert!(!s.texts_placed());
    let hand = TextPlace { offset: p(4.0, -6.0), anchor: Anchor::Center, angle: 0.0 };
    s.xref_place = Some(hand);
    let (label, xref) = interruption_places(&def, &s);
    assert_eq!(xref, hand);
    assert_eq!(label, side_places(&def, &s, TextSide::Auto).0, "the name stays where it was");
    assert!(s.texts_placed());

    s.set_text_side(TextSide::Below);
    assert_eq!(s.xref_place, None);
    let (label, xref) = interruption_places(&def, &s);
    assert_eq!((label.anchor, xref.anchor), (Anchor::Right, Anchor::Left));
    assert!(label.offset.y > 2.0 && xref.offset.y == label.offset.y, "below the arrow in one line");
    s.set_text_side(TextSide::Auto);
    assert!(!s.texts_placed());
}

#[test]
fn placed_texts_are_saved() {
    let mut s = point(3, false);
    let plain = serde_json::to_value(&s).unwrap();
    assert!(plain.get("text_side").is_none() && plain.get("label_place").is_none(), "nothing stored for automatic placement");
    s.text_side = TextSide::Above;
    s.label_place = Some(TextPlace { offset: p(1.5, -4.0), anchor: Anchor::Left, angle: 0.0 });
    s.xref_place = Some(TextPlace { offset: p(8.0, -4.0), anchor: Anchor::Right, angle: 0.0 });
    let json = serde_json::to_value(&s).unwrap();
    assert_eq!(json["text_side"], "above");
    let back: SymbolInst = serde_json::from_value(json).unwrap();
    assert_eq!(back, s);
}

#[test]
fn hit_areas_follow_the_texts() {
    let mut prj = Project::default();
    let id = prj.new_id();
    prj.pages.push(Page::new(id, "2", "", PageKind::Schematic));
    for page in [0, 1] {
        let id = prj.new_id();
        prj.pages[page].symbols.push(SymbolInst { id, ..point(3, false) });
    }
    let idx = Index::build(&prj);
    let def = prj.symbol("intr").unwrap();
    let s = &mut prj.pages[0].symbols[0];
    s.label_place = Some(TextPlace { offset: p(0.0, -10.0), anchor: Anchor::Center, angle: 0.0 });
    let s = prj.pages[0].symbols[0].clone();
    let areas = interruption_text_bounds(&prj, &idx, 0, &def, &s);
    assert_eq!(areas.len(), 2);
    assert_eq!(areas[0].0, IntrText::Label);
    assert!(areas[0].1.contains(p(100.0, 90.0)));
    let (_, xref) = interruption_places(&def, &s);
    assert_eq!(areas[1].0, IntrText::Xref);
    assert!(areas[1].1.contains(s.pos + xref.offset));
}

#[test]
fn names_are_not_estimated_narrower_than_drawn() {
    // Widths of the SVG export (Arial at 1.25 × size), measured in a browser.
    for (text, size, drawn) in [("L1_OUT", 2.5, 11.82), ("PE_OUT", 2.5, 12.51), ("N_OUT", 2.5, 10.6), ("/2.2", SMALL_SIZE, 3.93), ("X9", 2.5, 4.02)] {
        assert!(name_width(text, size) >= drawn, "{text}: {} < {drawn}", name_width(text, size));
        assert!(name_width(text, size) < drawn * 1.3, "{text}: {} far wider than {drawn}", name_width(text, size));
    }
}

#[test]
fn parallel_points_keep_clear_of_their_neighbours() {
    let prj = Project::default();
    let def = prj.symbol("intr").unwrap();
    for (rot, pitch, sides) in [(3, 8.0, &TextSide::ALL[..]), (1, 8.0, &TextSide::ALL[..]), (3, 4.0, &[TextSide::Right][..]), (1, 4.0, &[TextSide::Left][..])] {
        for side in sides {
            // Five conductors one below the other, ending in points with the texts on `side`.
            let points: Vec<SymbolInst> = (0..5).map(|i| SymbolInst { text_side: *side, pos: p(100.0, 100.0 + pitch * i as f32), ..point(rot, false) }).collect();
            let mut taken: Vec<(usize, R)> = Vec::new();
            for (i, s) in points.iter().enumerate() {
                let arrow = def.world_bounds(s.pos, s.rot, s.mirror).expand(-0.5);
                let pin = def.pin_world(0, s.pos, s.rot, s.mirror);
                let conductor = R::from_points(pin, pin - (arrow.center() - pin) * 20.0).expand(0.1);
                taken.extend([(i, arrow), (i, conductor)]);
            }
            for (i, s) in points.iter().enumerate() {
                let (label, xref) = areas(&def, s, interruption_places(&def, s));
                for (j, r) in &taken {
                    assert!(*j == i || (!overlap(&label, r) && !overlap(&xref, r)), "rot {rot}, {pitch} mm, {side:?}: texts of point {i} on point {j}");
                }
                taken.extend([(i, label), (i, xref)]);
            }
            for (k, (i, a)) in taken.iter().enumerate() {
                for (j, b) in &taken[k + 1..] {
                    assert!(i == j || !overlap(a, b), "rot {rot}, {pitch} mm, {side:?}: point {i} and {j}");
                }
            }
        }
    }
}

#[test]
fn automatic_texts_of_horizontal_points_stay_behind_the_tip() {
    // Points at the edge of the page point at the frame: nothing may run past the tip.
    let prj = Project::default();
    let def = prj.symbol("intr").unwrap();
    for (rot, mirror) in [(1, false), (1, true), (3, false), (3, true)] {
        let s = point(rot, mirror);
        let tip = s.pos + p(0.0, 2.7).transform(rot, mirror);
        let (label, xref) = areas(&def, &s, interruption_places(&def, &s));
        for r in [label, xref] {
            if tip.x > s.pos.x {
                assert!(r.max.x <= tip.x, "rot {rot}: {r:?} past the tip {tip:?}");
            } else {
                assert!(r.min.x >= tip.x, "rot {rot}: {r:?} past the tip {tip:?}");
            }
        }
    }
}

#[test]
fn vertical_points_turn_their_texts_along_the_conductor_on_request() {
    let prj = Project::default();
    let def = prj.symbol("intr").unwrap();
    for rot in 0..4u8 {
        for mirror in [false, true] {
            let s = SymbolInst { text_along: true, ..point(rot, mirror) };
            let plain = interruption_places(&def, &point(rot, mirror));
            let (label, xref) = interruption_places(&def, &s);
            if rot % 2 == 1 {
                assert_eq!((label, xref), plain, "horizontal arrows already run along the conductor: rot {rot}");
                continue;
            }
            let at = format!("rot {rot}, mirror {mirror}");
            assert_eq!((label.angle, xref.angle), (90.0, 90.0), "{at}");
            assert_eq!((plain.0.angle, plain.1.angle), (0.0, 0.0), "{at}: only on request");
            let pin = def.pin_world(0, s.pos, s.rot, s.mirror);
            assert!(s.pos.x + label.offset.x > pin.x && xref.offset.x == label.offset.x, "{at}: one line right of the conductor");
            let arrow = def.world_bounds(s.pos, s.rot, s.mirror).expand(-0.6);
            let a = place_area(s.pos + label.offset, &s.label, label_size(&def), label);
            let b = place_area(s.pos + xref.offset, "/12.3 /14.1", SMALL_SIZE, xref);
            assert!(!overlap(&a, &arrow) && !overlap(&b, &arrow), "{at}: texts on the arrow");
            assert!(!overlap(&a, &b), "{at}: texts on each other");
            assert!(a.max.y - a.min.y > a.max.x - a.min.x, "{at}: the name stands upright");
            let side = SymbolInst { text_side: TextSide::Above, ..s.clone() };
            assert_eq!(interruption_places(&def, &side).0.angle, 0.0, "{at}: a chosen side is kept");
        }
    }
}

#[test]
fn turned_texts_are_saved_and_older_files_still_load() {
    let flat = TextPlace { offset: p(1.0, 2.0), anchor: Anchor::Left, angle: 0.0 };
    let json = serde_json::to_value(flat).unwrap();
    assert!(json.get("angle").is_none(), "nothing stored for an unturned text");
    assert_eq!(serde_json::from_value::<TextPlace>(json).unwrap(), flat);
    let turned = TextPlace { angle: 90.0, ..flat };
    let json = serde_json::to_value(turned).unwrap();
    assert_eq!(json["angle"], 90.0);
    assert_eq!(serde_json::from_value::<TextPlace>(json).unwrap(), turned);
    let s = SymbolInst { text_along: true, label_place: Some(turned), ..point(0, false) };
    let back: SymbolInst = serde_json::from_value(serde_json::to_value(&s).unwrap()).unwrap();
    assert_eq!(back, s);
    assert!(serde_json::to_value(point(0, false)).unwrap().get("text_along").is_none());
}

#[test]
fn hit_areas_of_turned_texts_stand_upright() {
    let flat = TextPlace { offset: p(0.0, -10.0), anchor: Anchor::Left, angle: 0.0 };
    let turned = TextPlace { angle: 90.0, ..flat };
    let q = p(100.0, 90.0);
    let (a, b) = (place_area(q, "L1_OUT", 2.5, flat), place_area(q, "L1_OUT", 2.5, turned));
    assert!((a.max.x - a.min.x - (b.max.y - b.min.y)).abs() < 0.01 && (a.max.y - a.min.y - (b.max.x - b.min.x)).abs() < 0.01);
    assert!(b.min.y < q.y && (b.max.y - q.y).abs() < 0.01, "reading upwards from the anchor");
}

#[test]
fn turning_the_texts_has_one_rule_for_the_editor_and_the_command() {
    let hand = TextPlace { offset: p(4.0, -6.0), anchor: Anchor::Center, angle: 0.0 };
    // Turning puts the side on automatic and drops the texts placed by hand.
    let mut s = SymbolInst { text_side: TextSide::Right, label_place: Some(hand), xref_place: Some(hand), ..point(0, false) };
    s.set_text_along(true);
    assert!(s.text_along && s.text_side.is_auto() && s.label_place.is_none() && s.xref_place.is_none());
    // A side chosen afterwards takes the turn back: nothing is left set that turns nothing.
    s.set_text_side(TextSide::Above);
    assert!(!s.text_along);
    // Choosing automatic again keeps the turn; turning back leaves the placement alone.
    s.set_text_along(true);
    s.set_text_side(TextSide::Auto);
    assert!(s.text_along);
    s.label_place = Some(hand);
    s.set_text_along(false);
    assert!(!s.text_along && s.label_place == Some(hand));
}

#[test]
fn only_vertical_points_can_be_turned() {
    let prj = Project::default();
    let def = prj.symbol("intr").unwrap();
    for rot in 0..4u8 {
        assert_eq!(is_vertical_point(&def, &point(rot, false)), rot % 2 == 0, "rot {rot}");
        assert_eq!(turned_places(&def, &point(rot, false), 90.0).is_some(), rot % 2 == 0, "rot {rot}");
    }
    let s = point(0, false);
    assert!(turned_places(&def, &s, 45.0).is_none(), "only quarter turns are laid along the conductor");
    // The same places as the automatic placement of turned texts.
    let along = SymbolInst { text_along: true, ..s.clone() };
    assert_eq!(turned_places(&def, &s, 90.0), Some(interruption_places(&def, &along)));
    // Reading from top to bottom the texts end where they began, still on the conductor side.
    let (up, down) = (turned_places(&def, &s, 90.0).unwrap(), turned_places(&def, &s, 270.0).unwrap());
    assert_eq!((down.0.angle, down.1.angle), (270.0, 270.0));
    assert!(up.0.anchor != down.0.anchor && up.0.offset == down.0.offset && up.1.offset == down.1.offset);
    let areas = |t: (TextPlace, TextPlace)| (place_area(s.pos + t.0.offset, &s.label, label_size(&def), t.0), place_area(s.pos + t.1.offset, "/12.3 /14.1", SMALL_SIZE, t.1));
    for t in [up, down] {
        let (a, b) = areas(t);
        assert!(!overlap(&a, &b), "the two texts are one line, not on each other");
    }
}

#[test]
fn the_drawn_cross_reference_follows_the_text_of_the_project_and_of_the_point() {
    let mut prj = Project::default();
    let id = prj.new_id();
    prj.pages.push(Page::new(id, "2", "", PageKind::Schematic));
    for page in [0, 1] {
        let id = prj.new_id();
        prj.pages[page].symbols.push(SymbolInst { id, ..point(0, false) });
    }
    prj.pages[1].symbols.push(SymbolInst { id: 50, sym: "term".into(), pos: p(100.0, 104.0), tag: "-X3".into(), label: "7".into(), ..Default::default() });
    let other = prj.pages[1].symbols[0].id;
    let def = prj.symbol("intr").unwrap();
    let xref = |prj: &Project| interruption_xref(prj, &Index::build(prj), 0, &def, &prj.pages[0].symbols[0]).unwrap();
    let (reference, ink, targets) = xref(&prj);
    assert_eq!((ink, targets), (Ink::CrossRef, vec![(reference.clone(), 1, other)]));
    prj.xref.interruption_text = "{device}:{pin} {ref}".into();
    assert_eq!(xref(&prj).0, format!("-X3:7 {reference}"));
    prj.pages[0].symbols[0].values.insert(crate::references::TEXT_PROPERTY.into(), "{label}".into());
    assert_eq!(xref(&prj), ("L1_OUT".to_string(), Ink::CrossRef, vec![("L1_OUT".to_string(), 1, other)]));
}

#[test]
fn every_reference_is_linked_where_it_is_drawn() {
    let mut prj = Project::default();
    for name in ["2", "3", "4", "5"] {
        let id = prj.new_id();
        prj.pages.push(Page::new(id, name, "", PageKind::Schematic));
    }
    for (page, id) in prj.pages.iter_mut().zip(100..) {
        page.symbols.push(SymbolInst { id, ..point(0, false) });
    }
    let def = prj.symbol("intr").unwrap();
    for anchor in [Anchor::Left, Anchor::Center, Anchor::Right] {
        for angle in [0.0, 90.0] {
            prj.pages[0].symbols[0].xref_place = Some(TextPlace { offset: p(0.0, -20.0), anchor, angle });
            let idx = Index::build(&prj);
            let s = &prj.pages[0].symbols[0];
            let (txt, _, targets) = interruption_xref(&prj, &idx, 0, &def, s).unwrap();
            let links = symbol_targets(&prj, &idx, 0, &def, s);
            assert_eq!(links.iter().map(|&(_, page, id)| (page, id)).collect::<Vec<_>>(), [(1, 101), (2, 102), (3, 103), (4, 104)]);
            let width = |t: &str| crate::text::drawn_width(t, SMALL_SIZE, false);
            let left = match anchor {
                Anchor::Left => 0.0,
                Anchor::Center => -width(&txt) / 2.0,
                Anchor::Right => -width(&txt),
            };
            let mut start = 0;
            for (i, (part, ..)) in targets.iter().enumerate() {
                let middle = left + width(&txt[..start]) + width(part) / 2.0;
                let at = s.pos + p(0.0, -20.0) + crate::text::rotate(p(middle, 0.0), angle);
                let hit: Vec<usize> = (0..links.len()).filter(|&k| links[k].0.contains(at)).collect();
                assert_eq!(hit, [i], "{anchor:?} {angle}: {part}");
                start += part.len() + 1;
            }
        }
    }
}
