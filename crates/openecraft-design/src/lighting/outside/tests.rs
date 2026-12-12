use super::*;
use crate::lighting::daylight::outside as lit;
use crate::lighting::scene::Window;
use crate::lighting::RoomLighting;
use crate::model::panel::{Face, Opening, RoofShape, SitePlace};
use crate::panel::buildings as bld;

/// A room of 6 × 5 × 2.8 m by day with a window in its wall along x at z = 0.
fn room() -> Scene {
    let mut s = Scene::new("R", vec![[0.0, 0.0], [6.0, 0.0], [6.0, 5.0], [0.0, 5.0]], 2.8, &RoomLighting::default());
    s.sky = Some(Sky::Overcast);
    s.windows.push(Window { id: 1, corners: [[2.0, 0.0, 0.9], [4.0, 0.0, 0.9], [4.0, 0.0, 2.1], [2.0, 0.0, 2.1]], normal: [0.0, 1.0, 0.0], passes: 0.5, open: true, depth: 0.0, screen: None });
    s
}

/// A wall across the plan at z = `at` that looks towards the room, from the ground up to `top`.
fn wall(at: f64, top: f64) -> Shade {
    Shade { corners: vec![[-50.0, at, 0.0], [50.0, at, 0.0], [50.0, at, top], [-50.0, at, top]], normal: [0.0, 1.0, 0.0], reflectance: BUILT }
}

#[test]
fn the_directions_of_a_dome_share_out_an_even_light() {
    for normal in [[0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, -0.6, 0.8], [0.0, 0.0, -1.0]] {
        for bands in [GROUND_BANDS, FACE_BANDS, 90] {
            let (mut sum, mut count) = (0.0, 0);
            dome(normal, bands, |d, share| {
                assert!(dot(normal, d) > 0.0 && share > 0.0 && (len(d) - 1.0).abs() < 1e-12);
                sum += share;
                count += 1;
            });
            assert!((sum - 1.0).abs() < 0.02 && count >= bands * bands - 2 * bands, "{normal:?} in {bands} bands: {sum} of {count}");
        }
    }
}

#[test]
fn a_face_is_met_from_its_front_inside_its_corners() {
    // An L in the plane y = 2 that looks towards -y.
    let l = Shade { corners: vec![[0.0, 2.0, 0.0], [4.0, 2.0, 0.0], [4.0, 2.0, 1.0], [1.0, 2.0, 1.0], [1.0, 2.0, 3.0], [0.0, 2.0, 3.0]], normal: [0.0, -1.0, 0.0], reflectance: BUILT };
    assert_eq!(l.middle(), [10.0 / 6.0, 2.0, 8.0 / 6.0]);
    let toward = [0.0, 1.0, 0.0];
    assert_eq!(l.met([0.5, 0.0, 2.0], toward), Some(2.0));
    assert_eq!(l.met([3.0, 0.0, 0.5], toward), Some(2.0));
    // Beside it, in its notch, from behind and along it.
    assert_eq!(l.met([3.0, 0.0, 2.0], toward), None);
    assert_eq!(l.met([5.0, 0.0, 0.5], toward), None);
    assert_eq!(l.met([0.5, 4.0, 2.0], [0.0, -1.0, 0.0]), None);
    assert_eq!(l.met([0.5, 4.0, 2.0], toward), None);
    assert_eq!(l.met([0.5, 0.0, 2.0], [1.0, 0.0, 0.0]), None);
    // At a slant it is as far as the line is long.
    let far = l.met([0.5, 0.0, 0.5], [0.0, 0.8, 0.6]).unwrap();
    assert!((far - 2.5).abs() < 1e-12, "{far}");
    // A roof slope is tested on the plan.
    let slope = Shade { corners: vec![[0.0, 0.0, 3.0], [4.0, 0.0, 3.0], [4.0, 3.0, 5.0], [0.0, 3.0, 5.0]], normal: [0.0, -2.0 / 13f64.sqrt(), 3.0 / 13f64.sqrt()], reflectance: BUILT };
    assert!(slope.met([2.0, 1.5, 10.0], [0.0, 0.0, -1.0]).is_some_and(|far| (far - 6.0).abs() < 1e-9));
    assert_eq!(slope.met([2.0, 1.5, 0.0], [0.0, 0.0, 1.0]), None);
    assert_eq!(slope.met([5.0, 1.5, 10.0], [0.0, 0.0, -1.0]), None);
}

#[test]
fn nothing_outside_leaves_the_sky_and_the_open_ground() {
    let mut s = room();
    for ground in [None, Some(0.0)] {
        s.ground = ground;
        let around = Outside::new(&s, Sky::Overcast);
        assert!(around.free());
        assert_eq!(around.beyond([3.0, -0.1, 1.5], [0.0, -0.6, 0.8]), (Seen::Sky, Sky::Overcast.radiance([0.0, -0.6, 0.8])));
        assert_eq!(around.beyond([3.0, -0.1, 1.5], [0.0, -0.6, -0.8]), (Seen::Ground, 100.0 * GROUND));
        assert_eq!(around.ground([3.0, -4.0]), 100.0 * GROUND);
    }
}

#[test]
fn a_wall_shades_the_ground_at_its_foot_and_is_seen_through_the_window() {
    let mut s = room();
    s.ground = Some(0.0);
    s.outside = vec![wall(-6.0, 12.0)];
    for sky in [Sky::Even, Sky::Overcast] {
        let around = Outside::new(&s, sky);
        assert!(!around.free());
        // Before the wall the ground has about half of the sky and what the wall sends
        // back; further off more, beyond the cells all of it.
        let (foot, off, far) = (around.ground([3.0, -5.0]), around.ground([3.0, 9.0]), around.ground([3.0, 60.0]));
        assert!(foot > 0.45 * 100.0 * GROUND && foot < 0.75 * 100.0 * GROUND, "{sky:?}: {foot}");
        assert!(off > foot + 1.0 && off < 100.0 * GROUND && far == 100.0 * GROUND, "{sky:?}: {off} and {far}");
        // The wall has the sky before it and darker ground at its foot.
        let alone = BUILT * lit(sky, [0.0, 1.0, 0.0]);
        assert!(around.face(0) < alone && around.face(0) > 0.9 * alone, "{sky:?}: {} of {alone}", around.face(0));
        // Lines of sight: at the wall, over it to the sky, down to the ground before it.
        assert_eq!(around.beyond([3.0, -0.1, 1.5], [0.0, -1.0, 0.0]), (Seen::Face(0), around.face(0)));
        assert_eq!(around.beyond([3.0, -0.1, 1.5], [0.0, -0.28, 0.96]).0, Seen::Sky);
        let down = around.beyond([3.0, -0.1, 1.5], [0.0, -0.6, -0.8]);
        assert!(down.0 == Seen::Ground && (down.1 - around.ground([3.0, -0.1 - 1.5 * 0.75])).abs() < 1e-12);
        // Under the ground and level along it nothing of the cells is met.
        assert_eq!(around.beyond([3.0, -0.1, -1.0], [0.0, -0.6, -0.8]).1, 100.0 * GROUND);
    }
    // A wall behind the room, or one that turns its back, is none a window looks at.
    for hidden in [wall(8.0, 12.0), Shade { normal: [0.0, -1.0, 0.0], ..wall(-6.0, 12.0) }] {
        s.outside = vec![hidden];
        assert!(Outside::new(&s, Sky::Overcast).free());
    }
    // Nor is the wall the window is in, however deep its opening.
    s.outside = vec![Shade { corners: vec![[0.0, -0.01, 0.0], [6.0, -0.01, 0.0], [6.0, -0.01, 2.8], [0.0, -0.01, 2.8]], normal: [0.0, -1.0, 0.0], reflectance: BUILT }];
    for depth in [0.0, 0.3] {
        s.windows[0].depth = depth;
        assert!(Outside::new(&s, Sky::Overcast).free(), "{depth}");
    }
}

/// Two buildings 8 m apart, each with a room of 6 × 4 m; the first has a window that
/// looks at the second.
fn plot() -> (Project, [usize; 2]) {
    let mut prj = Project::default();
    let mut rooms = [0; 2];
    for (i, z) in [0.0, -12_000.0].into_iter().enumerate() {
        let b = bld::add_building(&mut prj, &format!("+B{}", i + 1)).unwrap();
        prj.layout.buildings[b].site = SitePlace { x: 0.0, z, angle: 0.0 };
        let level = prj.layout.buildings[b].levels[0].id;
        let ri = bld::add_room(&mut prj, &format!("+R{}", i + 1), Some(level)).unwrap();
        let e = &mut prj.layout.enclosures[ri];
        (e.width, e.depth) = (6000.0, 4000.0);
        e.site = Some(SitePlace { x: 0.0, z: 0.0, angle: 0.0 });
        rooms[i] = ri;
    }
    panel::add_opening(&mut prj, rooms[0], Opening::Window, Face::Wall(0), None, Some((2400.0, 1400.0)), None).unwrap();
    (prj, rooms)
}

#[test]
fn the_buildings_of_the_plot_stand_around_a_room() {
    let (mut prj, [here, there]) = plot();
    let poses = panel::site_poses(&prj);
    let apart = f64::from(poses[there].at[2] - poses[here].at[2]) * MM;
    let (faces, ground) = surroundings(&prj, here);
    // Four walls and a top of each room, on ground level with the floor.
    assert_eq!((faces.len(), ground), (10, Some(0.0)));
    let tops: Vec<&Shade> = faces.iter().filter(|f| f.normal[2] > 0.99).collect();
    let high = f64::from(prj.layout.buildings[0].levels[0].height) * MM;
    assert!(tops.len() == 2 && tops.iter().all(|t| t.corners.len() == 4 && t.corners.iter().all(|c| (c[2] - high).abs() < 1e-6)), "{tops:?}");
    // The other room stands where its building does, its walls looking away from it.
    let other: Vec<&Shade> = faces[5..].iter().filter(|f| f.normal[2].abs() < 1e-6).collect();
    assert_eq!(other.len(), 4);
    for f in &other {
        let m = f.middle();
        let from = [m[0] - 3.0, m[1] - (apart + 2.0)];
        assert!(f.normal[0] * from[0] + f.normal[1] * from[1] > 0.0 && (len(f.normal) - 1.0).abs() < 1e-9, "{f:?}");
        assert!(f.corners.iter().all(|c| c[1] > apart - 0.1 && c[1] < apart + 4.1 && c[2] >= 0.0 && c[2] <= high + 1e-6), "{f:?}");
    }
    // The window looks at one of them, and the room is darker for it.
    let scene = crate::lighting::scene::daylight(&prj, here).unwrap();
    assert!(scene.outside == faces && scene.ground == ground && crate::lighting::scene::scene(&prj, here).unwrap().outside.is_empty());
    let around = Outside::new(&scene, Sky::Overcast);
    assert!(!around.free());
    let window = scene.windows[0].corners;
    let from = [0, 1, 2].map(|k| (window[0][k] + window[2][k]) / 2.0 - scene.windows[0].normal[k] * 0.31);
    let out = scene.windows[0].normal.map(|k| -k);
    assert!(matches!(around.beyond(from, out), (Seen::Face(i), shine) if i >= 5 && shine > 0.0));
    let shaded = crate::lighting::daylight::calculate(&prj, here).unwrap();
    let key = scene.key();
    prj.layout.enclosures.remove(there);
    prj.layout.buildings.pop();
    let alone = crate::lighting::scene::daylight(&prj, here).unwrap();
    assert!(alone.outside.len() == 5 && alone.key() != key && Outside::new(&alone, Sky::Overcast).free());
    let free = crate::lighting::daylight::calculate(&prj, here).unwrap();
    assert!(shaded.average < 0.97 * free.average && shaded.average > 0.5 * free.average, "{} of {} %", shaded.average, free.average);
}

#[test]
fn rooms_in_a_row_have_one_front_and_a_roof_stands_over_them() {
    let mut prj = Project::default();
    let b = bld::add_building(&mut prj, "+B1").unwrap();
    let ground = prj.layout.buildings[b].levels[0].id;
    let mut row = Vec::new();
    for (i, x) in [0.0, 4020.0].into_iter().enumerate() {
        let ri = bld::add_room(&mut prj, &format!("+R{}", i + 1), Some(ground)).unwrap();
        let e = &mut prj.layout.enclosures[ri];
        (e.width, e.depth) = (4000.0, 3000.0);
        e.site = Some(SitePlace { x, z: 0.0, angle: 0.0 });
        row.push(ri);
    }
    // Each room loses the wall the other lies behind; the fronts reach over the wall between.
    let (faces, _) = surroundings(&prj, row[0]);
    assert_eq!(faces.len(), 2 * (3 + 1));
    let fronts: Vec<&Shade> = faces.iter().filter(|f| f.normal[1] < -0.99).collect();
    assert_eq!(fronts.len(), 2);
    let ends = |f: &Shade| (f.corners.iter().map(|c| c[0]).fold(f64::INFINITY, f64::min), f.corners.iter().map(|c| c[0]).fold(f64::NEG_INFINITY, f64::max));
    let ((_, right), (left, _)) = (ends(fronts[0]), ends(fronts[1]));
    assert!(right > left && right < 4.3 && left > 3.7, "{right} and {left}");
    // A level above: the rooms below lose their tops, and the ground lies lower for the room up there.
    let above = bld::add_level(&mut prj, b, None, None, None).unwrap();
    let up = bld::add_room(&mut prj, "+R3", Some(above)).unwrap();
    let e = &mut prj.layout.enclosures[up];
    (e.width, e.depth) = (4000.0, 3000.0);
    e.site = Some(SitePlace { x: 0.0, z: 0.0, angle: 0.0 });
    let (faces, ground) = surroundings(&prj, up);
    let floor = f64::from(prj.layout.buildings[b].levels[1].elevation) * MM;
    assert_eq!((faces.iter().filter(|f| f.normal[2] > 0.99).count(), ground), (1, Some(-floor)));
    assert!(floor > 2.0 && faces.iter().any(|f| f.corners.iter().any(|c| c[2] < -2.0)));
    // A gable roof with an overhang: its slopes, undersides and edges, no top of the room under it.
    let plain = faces.len();
    crate::panel::roofs::add_roof(&mut prj, b, RoofShape::Gable).unwrap();
    prj.layout.buildings[b].roofs[0].overhang = 500.0;
    let (faces, _) = surroundings(&prj, up);
    assert!(faces.len() > plain + 4, "{} after {plain}", faces.len());
    assert!(faces.iter().any(|f| f.normal[2] > 0.1 && f.normal[2] < 0.99) && faces.iter().any(|f| f.normal[2] < -0.1));
    assert!(surroundings(&prj, 99).0.is_empty());
}
