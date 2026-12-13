use super::*;

/// What a symbol draws: the outlines of its graphics and its texts.
#[derive(Default)]
struct Rec {
    polys: Vec<Vec<P>>,
    texts: Vec<(P, String, f32, Anchor, VAnchor)>,
    styled: usize,
}

impl Draw for Rec {
    fn line(&mut self, _: P, _: P, _: f32, _: Ink, _: bool) {}
    fn poly(&mut self, pts: &[P], _: bool, _: f32, _: Ink, _: bool) {
        self.polys.push(pts.to_vec());
    }
    fn circle(&mut self, _: P, _: f32, _: f32, _: Ink, _: bool) {}
    fn text(&mut self, pos: P, text: &str, size: f32, h: Anchor, v: VAnchor, _: Ink) {
        self.texts.push((pos, text.to_owned(), size, h, v));
    }
    fn styled_text(&mut self, _: P, _: &str, _: &TextStyle, _: Ink) {
        self.styled += 1;
    }
}

/// The capitals of a text as the SVG and PDF exports draw them: the baseline below the
/// anchor by their offset, 0.72 × 1.25 × size per letter (Arial in the exports).
fn glyph_box(q: P, text: &str, size: f32, h: Anchor, v: VAnchor) -> R {
    let base = q.y + size * baseline(v);
    let w = text.chars().count() as f32 * 0.72 * size * 1.25;
    let x0 = match h {
        Anchor::Left => q.x,
        Anchor::Center => q.x - w / 2.0,
        Anchor::Right => q.x - w,
    };
    R::from_points(p(x0, base - CAP_HEIGHT * size), p(x0 + w, base))
}

fn gap(a: &R, b: &R) -> f32 {
    (a.min.x - b.max.x).max(b.min.x - a.max.x).max(a.min.y - b.max.y).max(b.min.y - a.max.y)
}

/// The gap between the name and the arrow head of a placed `pot_0v`.
fn name_gap(prj: &Project, rot: u8, mirror: bool) -> f32 {
    let def = prj.symbol("pot_0v").unwrap();
    let s = SymbolInst { id: 1, sym: "pot_0v".into(), pos: p(40.0, 40.0), rot, mirror, label: "0V".into(), ..Default::default() };
    let mut rec = Rec::default();
    draw_symbol(&mut rec, &def, &s, Ink::Line);
    assert_eq!(rec.styled, 0, "the name stays horizontal");
    let [(q, text, size, h, v)] = &rec.texts[..] else { panic!("one name: {:?}", rec.texts) };
    assert_eq!(text, "0V");
    let [head] = &rec.polys[..] else { panic!("one arrow head") };
    let mut arrow = R::nothing();
    for c in head {
        arrow.extend(*c);
    }
    gap(&glyph_box(*q, text, *size, *h, *v), &arrow)
}

#[test]
fn name_keeps_the_gap_of_0_degrees_at_every_turn() {
    let prj = Project::default();
    let upright = name_gap(&prj, 0, false);
    assert!(upright > 0.5, "{upright}");
    for rot in 0..4 {
        for mirror in [false, true] {
            let g = name_gap(&prj, rot, mirror);
            assert!((g - upright).abs() < 0.01, "rot {rot} mirror {mirror}: gap {g}, at 0°: {upright}");
        }
    }
}

#[test]
fn upright_arrows_and_other_fields_keep_the_label_field() {
    let prj = Project::default();
    let def = prj.symbol("pot_0v").unwrap();
    for mirror in [false, true] {
        assert!(label_at(&def, &SymbolInst { sym: "pot_0v".into(), mirror, ..Default::default() }).is_none());
    }
    assert!(label_at(&def, &SymbolInst { sym: "pot_0v".into(), rot: 2, ..Default::default() }).is_some());
    // A name field anchored on its left, like the busbars of EPLAN projects, is drawn as it is.
    let mut left = (*def).clone();
    for prim in &mut left.prims {
        if let Prim::Field { anchor, .. } = prim {
            *anchor = Anchor::Left;
        }
    }
    assert!(label_at(&left, &SymbolInst { rot: 1, ..Default::default() }).is_none());
    assert!(label_at(&prj.symbol("ground").unwrap(), &SymbolInst { rot: 2, ..Default::default() }).is_none());
    // Without an arrow head the label field draws the name.
    let mut headless = (*def).clone();
    headless.prims.retain(|prim| !matches!(prim, Prim::Poly { closed: true, .. }));
    let s = SymbolInst { sym: "pot_0v".into(), pos: p(40.0, 40.0), rot: 2, label: "0V".into(), ..Default::default() };
    assert!(label_at(&headless, &s).is_none());
    let mut rec = Rec::default();
    draw_symbol(&mut rec, &headless, &s, Ink::Line);
    assert_eq!(rec.texts.iter().map(|t| (t.0, t.1.as_str())).collect::<Vec<_>>(), [(p(40.0, 41.6), "0V")]);
}

#[test]
fn rail_names_at_the_left_edge_stay_inside_the_frame() {
    // The examples feed their rails from arrows at x = 20, turned to the right; the
    // frame runs at x = 15.
    let prj = Project::default();
    for key in ["pot_24", "pot_0v", "pot_l1", "pot_pe"] {
        let def = prj.symbol(key).unwrap();
        let s = SymbolInst { id: 1, sym: key.into(), pos: p(20.0, 24.0), rot: 3, label: def.default_label.to_string(), ..Default::default() };
        let mut rec = Rec::default();
        draw_symbol(&mut rec, &def, &s, Ink::Line);
        let [(q, text, size, h, v)] = &rec.texts[..] else { panic!("one name") };
        let name = glyph_box(*q, text, *size, *h, *v);
        assert!(name.min.x > 15.0, "{key}: {name:?}");
        assert!(name.max.y < s.pos.y, "{key} above the conductor: {name:?}");
    }
}

#[test]
fn names_of_sideways_rails_4_mm_apart_stay_clear_of_the_rail_above() {
    let prj = Project::default();
    for (rot, x, run) in [(3, 20.0, 40.0), (1, 400.0, -40.0)] {
        let rail = |key: &str, label: &str, y: f32| {
            let def = prj.symbol(key).unwrap();
            let s = SymbolInst { id: 1, sym: key.into(), pos: p(x, y), rot, label: label.into(), ..Default::default() };
            let mut rec = Rec::default();
            draw_symbol(&mut rec, &def, &s, Ink::Line);
            let [(q, text, size, h, v)] = &rec.texts[..] else { panic!("one name") };
            let mut head = R::nothing();
            for c in &rec.polys[0] {
                head.extend(*c);
            }
            // The conductor runs from the connection point along the name.
            let mut conductor = R::from_points(p(x, y), p(x + run, y));
            conductor.extend(head.center());
            (glyph_box(*q, text, *size, *h, *v), head, conductor)
        };
        let (upper_name, upper_head, upper_conductor) = rail("pot_l1", "L1", 24.0);
        let (lower_name, lower_head, lower_conductor) = rail("pot_24", "+24V", 28.0);
        for (name, other) in [(&lower_name, &upper_head), (&lower_name, &upper_conductor), (&upper_name, &lower_head), (&upper_name, &lower_conductor)] {
            assert!(gap(name, other) > 0.5, "rot {rot}: {name:?} against {other:?}");
        }
    }
}
