use super::*;
use crate::lighting;
use openecraft_i18n::{with_lang, Lang};

const LAMP: &str = "GEN.LAMP-CEILING-LED";

/// What was drawn: filled areas with their ink and corners, lines, texts.
#[derive(Default)]
struct Rec {
    fills: Vec<(Ink, Vec<P>)>,
    lines: Vec<(P, P, Ink)>,
    texts: Vec<(P, String, Ink)>,
    circles: Vec<(P, Ink)>,
}

impl Draw for Rec {
    fn line(&mut self, a: P, b: P, _: f32, ink: Ink, _: bool) {
        self.lines.push((a, b, ink));
    }
    fn poly(&mut self, pts: &[P], closed: bool, _: f32, ink: Ink, fill: bool) {
        if fill {
            self.fills.push((ink, pts.to_vec()));
        } else {
            let n = pts.len();
            (0..if closed { n } else { n - 1 }).for_each(|i| self.lines.push((pts[i], pts[(i + 1) % n], ink)));
        }
    }
    fn circle(&mut self, c: P, _: f32, _: f32, ink: Ink, _: bool) {
        self.circles.push((c, ink));
    }
    fn text(&mut self, pos: P, text: &str, _: f32, _: Anchor, _: VAnchor, ink: Ink) {
        self.texts.push((pos, text.to_string(), ink));
    }
}

/// A project with the room +R1 of 4 × 3 m on no level and a ceiling light in its middle.
fn project() -> (Project, usize, u64) {
    let mut prj = Project::default();
    let room = panel::new_room(&mut prj, "+R1", 4000.0, 3000.0, 2800.0);
    prj.layout.enclosures.push(room);
    let ri = prj.layout.enclosures.len() - 1;
    let q = panel::site_poses(&prj)[ri].apply([2000.0, 0.0, 1500.0]);
    let item = installation::place(&mut prj, ri, LAMP, [q[0], q[2]]).unwrap();
    (prj, ri, item)
}

/// The plan of the rooms at 1 : 100 with the plant's corner at (10, 10).
fn plan(prj: &Project, rooms: &[usize]) -> Map {
    let (lo, _) = extent(prj, rooms).unwrap();
    Map::new(lo, p(10.0, 10.0), 100.0)
}

fn drawn(prj: &Project, ri: usize, show: Show, current: bool, picked: Option<u64>) -> Rec {
    let c = lighting::calculate(prj, ri).unwrap();
    let mut rec = Rec::default();
    with_lang(Lang::En, || draw(&mut rec, prj, &[ri], &[RoomMap { room: ri, result: &c, current }], &plan(prj, &[ri]), show, picked));
    rec
}

fn coloured(rec: &Rec) -> Vec<&(Ink, Vec<P>)> {
    rec.fills.iter().filter(|(ink, _)| matches!(ink, Ink::Color(c) if COLOURS.contains(c))).collect()
}

#[test]
fn rooms_are_found_by_their_level() {
    let (mut prj, ri, _) = project();
    assert_eq!(with_lang(Lang::En, || levels(&prj)), vec![(0, "Rooms without a level".to_string())]);
    assert_eq!(rooms_of(&prj, 0), vec![ri]);
    assert!(rooms_of(&prj, 7).is_empty());
    assert!(levels(&Project::default()).is_empty());
    // On a level of a building the room is listed there.
    panel::buildings::add_building(&mut prj, "B1").unwrap();
    let level = prj.layout.buildings[0].levels[0].id;
    let name = format!("B1 {}", prj.layout.buildings[0].levels[0].name);
    prj.layout.enclosures[ri].level = level;
    assert_eq!(levels(&prj), vec![(level, name)]);
    assert_eq!((rooms_of(&prj, level), rooms_of(&prj, 0)), (vec![ri], vec![]));
}

#[test]
fn the_extent_takes_the_walls_in() {
    let (prj, ri, _) = project();
    let (lo, hi) = extent(&prj, &[ri]).unwrap();
    let t = prj.layout.enclosures[ri].wall();
    assert!(t > 0.0);
    assert!(((hi[0] - lo[0]) - (4000.0 + 2.0 * t)).abs() < 0.5 && ((hi[1] - lo[1]) - (3000.0 + 2.0 * t)).abs() < 0.5);
    assert!(extent(&prj, &[]).is_none() && extent(&prj, &[99]).is_none());
}

#[test]
fn the_map_lies_inside_the_room_in_the_colours_of_its_values() {
    let (prj, ri, _) = project();
    let rec = drawn(&prj, ri, Show { colours: true, isolines: false, values: false, glare: false, scene: SceneKind::Normal }, true, None);
    let boxes = coloured(&rec);
    assert!(!boxes.is_empty());
    // 1 : 100 from (10, 10) plus the wall: the working plane lies 0.5 m inside the walls.
    let t = prj.layout.enclosures[ri].wall() / 100.0;
    let (x0, y0) = (10.0 + t + 5.0, 10.0 + t + 5.0);
    for (_, pts) in &boxes {
        assert!(pts.iter().all(|q| q.x > x0 - 0.01 && q.x < x0 + 30.01 && q.y > y0 - 0.01 && q.y < y0 + 20.01), "{pts:?}");
    }
    // The boxes cover the working plane of 3 × 2 m once.
    let area: f32 = boxes.iter().map(|(_, q)| (q[1].x - q[0].x).abs() * (q[2].y - q[1].y).abs()).sum();
    assert!((area - 600.0).abs() < 0.5, "{area}");
    // Under the luminaire the brightest band of the room, in the corner the darkest.
    let c = lighting::calculate(&prj, ri).unwrap();
    let ink_at = |x: f32, y: f32| boxes.iter().find(|(_, q)| x >= q[0].x && x <= q[1].x && y >= q[0].y && y <= q[2].y).map(|b| b.0);
    assert_eq!(ink_at(x0 + 15.0, y0 + 10.0), Some(Ink::Color(isolines::colour(c.maximum))));
    assert_eq!(ink_at(x0 + 0.5, y0 + 0.5), Some(Ink::Color(isolines::colour(c.minimum))));
    // The part of a point is cut into 6 × 6 boxes in this room, and neighbours of a band
    // are one box: far fewer boxes than pieces.
    assert!(boxes.len() < 35 * 36 / 4, "{}", boxes.len());
    // Between two points the band follows the value between them, not the nearer point.
    let g = &c.grid;
    let pair = g.points().into_iter().find(|&i| (i + 1) % g.nx != 0 && isolines::band(f64::from(c.values[i])) != isolines::band(f64::from(c.values[i + 1]))).unwrap();
    let (a, b) = (g.point(pair), g.point(pair + 1));
    // The middle of a box: the fifth of the six along x of the first point, the fourth along z.
    let between = [a[0] + (b[0] - a[0]) * (4.5 / 6.0 - 0.5), a[1] + g.step[1] * (3.5 / 6.0 - 0.5)];
    let want = isolines::colour(isolines::value_at(&c, between).unwrap());
    assert!(isolines::value_at(&c, between).unwrap() != f64::from(c.values[pair]));
    let on_plan = |q: [f64; 2]| (10.0 + t + q[0] as f32 * 10.0, 10.0 + t + q[1] as f32 * 10.0);
    let (x, y) = on_plan(between);
    assert_eq!(ink_at(x, y), Some(Ink::Color(want)));
    // Without colours nothing is filled in a colour of the scale.
    assert!(coloured(&drawn(&prj, ri, Show { colours: false, isolines: true, values: false, glare: false, scene: SceneKind::Normal }, true, None)).is_empty());
}

#[test]
fn lines_and_values_are_drawn_when_asked_for() {
    let (prj, ri, _) = project();
    let c = lighting::calculate(&prj, ri).unwrap();
    let limits = isolines::levels(&c);
    assert!(!limits.is_empty());
    let plain = drawn(&prj, ri, Show { colours: false, isolines: false, values: false, glare: false, scene: SceneKind::Normal }, true, None);
    let with_lines = drawn(&prj, ri, Show { colours: false, isolines: true, values: false, glare: false, scene: SceneKind::Normal }, true, None);
    assert!(with_lines.lines.len() > plain.lines.len());
    // Each limit is named once, in its colour without the bands.
    for l in &limits {
        assert_eq!(with_lines.texts.iter().filter(|t| t.1 == format!("{l:.0}")).count(), 1, "{l}");
        assert!(with_lines.lines.iter().any(|x| x.2 == Ink::Color(isolines::colour(*l))));
    }
    let with_values = drawn(&prj, ri, Show { colours: true, isolines: true, values: true, glare: false, scene: SceneKind::Normal }, true, None);
    let numbers: Vec<f64> = with_values.texts.iter().filter_map(|t| t.1.parse().ok()).collect();
    // The points are 4.3 mm apart on the plan: every second one along x has room.
    assert_eq!(numbers.len(), 4 * 5);
    assert!(numbers.iter().all(|v| *v >= c.minimum.floor() && *v <= c.maximum.ceil()));
    // On the colours the numbers are white or black, by the band below.
    assert!(with_values.texts.iter().filter(|t| t.1.parse::<f64>().is_ok()).all(|t| matches!(t.2, Ink::Color([255, 255, 255]) | Ink::Color([0, 0, 0]))));
}

#[test]
fn the_room_has_its_walls_its_luminaire_and_its_numbers() {
    let (prj, ri, item) = project();
    let rec = drawn(&prj, ri, Show::default(), true, None);
    let c = lighting::calculate(&prj, ri).unwrap();
    assert!(rec.texts.iter().any(|t| t.1 == "+R1" && t.2 == Ink::Text));
    let ugr = glare::written(c.glare.as_ref().unwrap().ugr().unwrap());
    assert!(rec.texts.iter().any(|t| t.1 == format!("{:.0} lx, uniformity {:.2}, UGR {ugr}", c.average, c.uniformity)), "{:?}", rec.texts);
    // The luminaire in the middle of the room, on paper.
    let t = prj.layout.enclosures[ri].wall() / 100.0;
    let middle = p(10.0 + t + 20.0, 10.0 + t + 15.0);
    assert!(rec.circles.iter().any(|(c, ink)| (c.x - middle.x).abs() < 0.01 && (c.y - middle.y).abs() < 0.01 && *ink == Ink::Paper));
    assert!(!rec.lines.iter().any(|l| l.2 == Ink::Selected) && !rec.circles.iter().any(|c| c.1 == Ink::Selected));
    // Picked it is drawn as the selection.
    let picked = drawn(&prj, ri, Show::default(), true, Some(item));
    assert!(picked.lines.iter().any(|l| l.2 == Ink::Selected) || picked.circles.iter().any(|c| c.1 == Ink::Selected));
    // An earlier result is shown without its numbers.
    let earlier = drawn(&prj, ri, Show::default(), false, None);
    assert!(earlier.texts.iter().any(|t| t.1 == "Calculating …") && !earlier.texts.iter().any(|t| t.1.contains("uniformity")));
    assert!(!coloured(&earlier).is_empty());
    // A room without a result: its walls and its name only.
    let mut bare = Rec::default();
    draw(&mut bare, &prj, &[ri], &[], &plan(&prj, &[ri]), Show::default(), None);
    assert!(coloured(&bare).is_empty() && bare.texts.iter().filter(|t| t.2 == Ink::Text).count() == 1 && !bare.lines.is_empty());
}

#[test]
fn the_legend_names_every_limit() {
    let mut rec = Rec::default();
    legend(&mut rec, p(100.0, 50.0), 4.0, SceneKind::Normal);
    let (w, h) = legend_size(4.0);
    let bands: Vec<&(Ink, Vec<P>)> = coloured(&rec);
    assert_eq!(bands.len(), COLOURS.len());
    // The brightest band on top.
    assert_eq!(bands[0].0, Ink::Color(COLOURS[12]));
    assert!(bands.windows(2).all(|b| b[0].1[0].y < b[1].1[0].y));
    for l in isolines::LEVELS {
        assert_eq!(rec.texts.iter().filter(|t| t.1 == format!("{l:.0}")).count(), 1);
    }
    assert!(rec.texts.iter().any(|t| t.1 == "lx"));
    let inside = |q: &P| q.x >= 100.0 && q.x <= 100.0 + w && q.y >= 50.0 && q.y <= 50.0 + h;
    assert!(bands.iter().all(|b| b.1.iter().all(inside)) && rec.texts.iter().all(|t| inside(&t.0)));
}

#[test]
fn the_surfaces_stand_in_the_plant_in_the_colours_of_their_light() {
    let (prj, ri, _) = project();
    let c = lighting::calculate(&prj, ri).unwrap();
    let pose = panel::site_poses(&prj)[ri];
    let all = faces(&pose, &c);
    assert_eq!(all.len(), c.patches.len());
    let middle = pose.apply([2000.0, 1400.0, 1500.0]);
    for (f, patch) in all.iter().zip(&c.patches) {
        // The colour of a piece is that of its value on the scale of the map.
        assert_eq!((f.colour, f.lux), (isolines::colour(f64::from(patch.lux)), patch.lux));
        // It faces the middle of the room, and its corners lie in the room's box.
        let centre = [0, 1, 2].map(|k| f.corners.iter().map(|q| q[k]).sum::<f32>() / 4.0);
        let toward: f32 = (0..3).map(|k| (middle[k] - centre[k]) * f.normal[k]).sum();
        assert!(toward > 0.0 && (f.normal.iter().map(|v| v * v).sum::<f32>() - 1.0).abs() < 1e-3, "{f:?}");
        for q in f.corners {
            let local = pose.local(q);
            assert!(local[0] > -1.0 && local[0] < 4001.0 && local[1] > -1.0 && local[1] < 2801.0 && local[2] > -1.0 && local[2] < 3001.0, "{local:?}");
        }
    }
    // The floor under the luminaire is brighter than the ceiling, and so is its colour.
    let lux_of = |up: f32| all.iter().filter(|f| (f.normal[1] - up).abs() < 0.1).map(|f| f.lux).fold(0.0, f32::max);
    assert!(lux_of(1.0) > lux_of(-1.0) && lux_of(-1.0) > 0.0);
    assert!(isolines::band(f64::from(lux_of(1.0))) > isolines::band(f64::from(lux_of(-1.0))));
}

#[test]
fn furniture_and_task_areas_are_drawn_on_the_plan() {
    use crate::lighting::furniture;
    let (mut prj, ri, _) = project();
    let desk = furniture::add_obstruction(&mut prj, ri, "desk", Some([1000.0, 1000.0])).unwrap();
    let shelf = furniture::add_obstruction(&mut prj, ri, "shelf", Some([3000.0, 2500.0])).unwrap();
    let task = furniture::add_task_area(&mut prj, ri, None, Some(desk)).unwrap();
    let map = plan(&prj, &[ri]);
    let pose = panel::site_poses(&prj)[ri];
    let at = |q: [f32; 2]| map.at(plant(&pose, q));
    let near = |a: P, b: P| (a.x - b.x).abs() < 1e-3 && (a.y - b.y).abs() < 1e-3;
    let has = |rec: &Rec, a: [f32; 2], b: [f32; 2], ink: Ink| rec.lines.iter().any(|l| l.2 == ink && ((near(l.0, at(a)) && near(l.1, at(b))) || (near(l.0, at(b)) && near(l.1, at(a)))));
    let rec = drawn(&prj, ri, Show::default(), true, None);
    // The desk as its outline; the shelf stands through the working plane: crossed out.
    assert!(has(&rec, [200.0, 600.0], [1800.0, 600.0], Ink::Line) && has(&rec, [1800.0, 600.0], [1800.0, 1400.0], Ink::Line));
    assert!(!has(&rec, [200.0, 600.0], [1800.0, 1400.0], Ink::Line));
    assert!(has(&rec, [2500.0, 2300.0], [3500.0, 2700.0], Ink::Line) && has(&rec, [3500.0, 2300.0], [2500.0, 2700.0], Ink::Line));
    // The task area says what it gets on average, on paper.
    let c = lighting::calculate(&prj, ri).unwrap();
    let text = format!("{:.0} lx", c.tasks[0].average);
    assert!(rec.texts.iter().any(|t| t.1 == text && near(t.0, at([1000.0, 1000.0]))), "{text}");
    assert!(rec.fills.iter().any(|f| f.0 == Ink::Paper && f.1.iter().all(|q| (q.y - at([1000.0, 1000.0]).y).abs() < 2.0)));
    // An earlier result has no number for it; what is picked is marked.
    let earlier = drawn(&prj, ri, Show::default(), false, Some(shelf));
    assert!(!earlier.texts.iter().any(|t| t.1 == text));
    assert!(has(&earlier, [2500.0, 2300.0], [3500.0, 2300.0], Ink::Selected) && has(&earlier, [200.0, 600.0], [1800.0, 600.0], Ink::Line));
    let picked = drawn(&prj, ri, Show::default(), true, Some(task));
    assert!(has(&picked, [200.0, 600.0], [1800.0, 600.0], Ink::Selected) && has(&picked, [200.0, 600.0], [1800.0, 600.0], Ink::Line), "the task area marked on its desk");
}

#[test]
fn observers_and_assumed_seats_show_their_glare() {
    let (mut prj, ri, _) = project();
    let c = lighting::calculate(&prj, ri).unwrap();
    let g = c.glare.as_ref().unwrap();
    assert!(g.assumed && g.seats.len() >= 4);
    // The assumed seats are drawn when asked for: a mark each with its rating.
    let plain = drawn(&prj, ri, Show::default(), true, None);
    let seats = drawn(&prj, ri, Show { glare: true, ..Show::default() }, true, None);
    assert_eq!(seats.circles.len(), plain.circles.len() + 2 * g.seats.len());
    assert_eq!(seats.texts.len(), plain.texts.len() + g.seats.len());
    let map = plan(&prj, &[ri]);
    let pose = panel::site_poses(&prj)[ri];
    for s in &g.seats {
        let at = map.at(plant(&pose, [s.at[0] * 1000.0, s.at[1] * 1000.0]));
        assert!(seats.circles.iter().any(|(c, ink)| (c.x - at.x).abs() < 0.01 && (c.y - at.y).abs() < 0.01 && *ink == Ink::Line), "{s:?}");
        assert!(seats.texts.iter().any(|t| t.1 == glare::written(s.ugr) && (t.0.x - at.x).abs() < 0.01 && t.0.y > at.y));
    }
    // An earlier result shows none of them.
    assert_eq!(drawn(&prj, ri, Show { glare: true, ..Show::default() }, false, None).circles.len(), plain.circles.len());

    // An observer is drawn always, with its rating and a tip the way it looks (along z).
    let id = glare::add_observer(&mut prj, ri, Some([1000.0, 1000.0])).unwrap();
    glare::set_observer(&mut prj, ri, id, |o| o.angle = 90.0).unwrap();
    let c = lighting::calculate(&prj, ri).unwrap();
    let rated = glare::written(c.glare.as_ref().unwrap().of(id).unwrap().ugr);
    let at = map.at(plant(&pose, [1000.0, 1000.0]));
    for show in [Show::default(), Show { glare: true, ..Show::default() }] {
        let rec = drawn(&prj, ri, show, true, None);
        assert_eq!(rec.circles.len(), plain.circles.len() + 2, "no assumed seats beside an observer");
        assert!(rec.texts.iter().any(|t| t.1 == format!("UGR {rated}") && t.0.y > at.y));
        let tip = rec.fills.iter().find(|f| f.0 == Ink::Line && f.1.len() == 3).expect("its tip");
        assert!(tip.1.iter().all(|q| q.y > at.y) && tip.1.iter().any(|q| (q.x - at.x).abs() < 0.01 && (q.y - at.y - OBSERVER * 2.4).abs() < 0.01), "{tip:?}");
    }
    // Picked it is drawn as the selection; while the room is calculated without its rating.
    let picked = drawn(&prj, ri, Show::default(), true, Some(id));
    assert!(picked.circles.iter().any(|(c, ink)| (c.x - at.x).abs() < 0.01 && (c.y - at.y).abs() < 0.01 && *ink == Ink::Selected));
    let earlier = drawn(&prj, ri, Show::default(), false, None);
    assert!(earlier.circles.len() == plain.circles.len() + 2 && !earlier.texts.iter().any(|t| t.1.starts_with("UGR")));
}

/// A building with one level, the room +R1 of 6 × 4 m on it and an escape route along
/// its middle: the project, the room, the level and the route.
fn with_route() -> (Project, usize, u64, u64) {
    let mut prj = Project::default();
    let b = panel::buildings::add_building(&mut prj, "+B1").unwrap();
    let level = prj.layout.buildings[b].levels[0].id;
    let ri = panel::buildings::add_room(&mut prj, "+R1", Some(level)).unwrap();
    let e = &mut prj.layout.enclosures[ri];
    (e.width, e.depth) = (6000.0, 4000.0);
    let line = [[1000.0, 2000.0], [5000.0, 2000.0]].map(|q| emergency::in_building(&prj, ri, q).unwrap()).to_vec();
    let id = emergency::add_route(&mut prj, level, line, None).unwrap();
    (prj, ri, level, id)
}

/// Hangs a ceiling light with an emergency unit of 400 lm at `at` of the floor plan of room `ri`.
fn unit(prj: &mut Project, ri: usize, at: [f32; 2]) {
    let q = panel::site_poses(prj)[ri].apply([at[0], 0.0, at[1]]);
    let item = installation::place(prj, ri, LAMP, [q[0], q[2]]).unwrap();
    emergency::set_unit(prj, ri, item, 400.0).unwrap();
}

#[test]
fn escape_routes_are_drawn_with_their_light() {
    let (mut prj, ri, level, id) = with_route();
    let map = plan(&prj, &[ri]);
    let routes = |prj: &Project, level: u64, picked: Option<u64>, results: &[RouteResult]| {
        let mut rec = Rec::default();
        with_lang(Lang::En, || draw_routes(&mut rec, prj, level, &map, results, picked));
        rec
    };
    let on = |q: [f32; 2]| on_plan(&panel::site_poses(&prj)[ri], &map, [f64::from(q[0]) / 1000.0, f64::from(q[1]) / 1000.0]);
    let near = |a: P, b: P| (a.x - b.x).abs() < 0.01 && (a.y - b.y).abs() < 0.01;
    // Without a result: the line, the arrow at its exit and its name.
    let plain = routes(&prj, level, None, &[]);
    let (a, b) = (on([1000.0, 2000.0]), on([5000.0, 2000.0]));
    assert!(plain.lines.iter().any(|(s, e, ink)| near(*s, a) && near(*e, b) && *ink == Ink::Color(ROUTE)), "{:?}", plain.lines);
    let arrows: Vec<_> = plain.fills.iter().filter(|(ink, pts)| *ink == Ink::Color(ROUTE) && pts.len() == 3).collect();
    assert!(arrows.len() == 1 && near(arrows[0].1[0], b), "{:?}", plain.fills);
    assert!(plain.texts.iter().any(|(_, t, ink)| t == "Escape route 1" && *ink == Ink::Color(ROUTE)), "{:?}", plain.texts);
    assert!(plain.circles.is_empty());
    // Picked: in the ink of what is picked. Without light: said so, the exit has no luminaire.
    let dark = routes(&prj, level, Some(id), &emergency::routes(&prj));
    assert!(dark.texts.iter().any(|(_, t, ink)| t == "Escape route 1: no light" && *ink == Ink::Selected), "{:?}", dark.texts);
    assert!(dark.lines.iter().any(|(s, e, ink)| near(*s, a) && near(*e, b) && *ink == Ink::Selected));
    assert_eq!(dark.lines.iter().filter(|(_, _, ink)| *ink == Ink::Color(MISSING)).count(), 2, "a cross at the exit");
    // With luminaires along it: what it gets, and nothing missing.
    unit(&mut prj, ri, [1500.0, 2000.0]);
    unit(&mut prj, ri, [4500.0, 2000.0]);
    let results = emergency::routes(&prj);
    assert!(results[0].meets() && results[0].places.iter().all(|p| p.lit));
    let lit = routes(&prj, level, None, &results);
    assert!(lit.texts.iter().any(|(_, t, _)| t.starts_with("Escape route 1: ") && t.contains(" lx, ") && t.ends_with(" : 1")), "{:?}", lit.texts);
    assert!(lit.circles.is_empty() && lit.lines.iter().all(|(_, _, ink)| *ink != Ink::Color(MISSING)));
    // Another level has none of it.
    let other = routes(&prj, level + 1000, None, &results);
    assert!(other.lines.is_empty() && other.texts.is_empty() && other.fills.is_empty());
}

#[test]
fn the_map_of_the_emergency_lighting_has_a_scale_of_its_own() {
    let (mut prj, ri, _, _) = with_route();
    let dark = emergency::calculate(&prj, ri).unwrap();
    assert_eq!(with_lang(Lang::En, || summary(&dark)), "Emergency operation: no light");
    unit(&mut prj, ri, [1500.0, 2000.0]);
    unit(&mut prj, ri, [4500.0, 2000.0]);
    let (c, usual) = (emergency::calculate(&prj, ri).unwrap(), lighting::calculate(&prj, ri).unwrap());
    assert!(c.emergency() && !usual.emergency());
    let said = with_lang(Lang::En, || summary(&c));
    assert!(said.starts_with("Emergency operation: ") && said.contains(" lx at the darkest point, ") && said.ends_with(" : 1"), "{said}");
    assert_eq!((number(&c, 0.666), number(&c, 7.26), number(&c, 31.4), number(&usual, 312.4)), ("0.67".to_string(), "7.3".to_string(), "31".to_string(), "312".to_string()));
    // The legend names the limits of the scale shown.
    let texts = |kind: SceneKind| {
        let mut rec = Rec::default();
        legend(&mut rec, p(0.0, 0.0), 4.0, kind);
        rec.texts.into_iter().map(|(_, t, _)| t).collect::<Vec<_>>()
    };
    let (failed, mains) = (texts(SceneKind::Emergency), texts(SceneKind::Normal));
    assert!(failed.contains(&"lx".to_string()) && mains.contains(&"lx".to_string()));
    assert!(isolines::EMERGENCY.iter().all(|l| failed.contains(&limit(*l))) && failed.contains(&"0.5".to_string()), "{failed:?}");
    assert!(isolines::LEVELS.iter().all(|l| mains.contains(&limit(*l))) && !mains.contains(&"0.5".to_string()), "{mains:?}");
    // The values of the points are written with the digits that count, the colours are those of the scale.
    let mut rec = Rec::default();
    with_lang(Lang::En, || draw(&mut rec, &prj, &[ri], &[RoomMap { room: ri, result: &c, current: true }], &plan(&prj, &[ri]), Show { values: true, scene: SceneKind::Emergency, ..Show::default() }, None));
    let values: Vec<f64> = rec.texts.iter().filter_map(|(_, t, _)| t.parse().ok()).collect();
    assert!(values.len() >= c.values.len() && values.iter().all(|v| *v <= c.maximum + 0.5), "{values:?}");
    let bands: Vec<[u8; 3]> = coloured(&rec).iter().filter_map(|(ink, _)| if let Ink::Color(rgb) = ink { Some(*rgb) } else { None }).collect();
    assert!(!bands.is_empty() && bands.contains(&isolines::colour_in(SceneKind::Emergency, c.maximum - 0.01)), "{bands:?}");
}

#[test]
fn the_map_of_the_daylight_is_in_percent() {
    let (mut prj, ri, _) = project();
    let dark = lighting::daylight::calculate(&prj, ri).unwrap();
    assert_eq!(with_lang(Lang::En, || summary(&dark)), "Daylight: no window to the sky");
    panel::add_opening(&mut prj, ri, panel::Opening::Window, panel::Face::Wall(0), None, Some((2400.0, 1400.0)), None).unwrap();
    let c = lighting::daylight::calculate(&prj, ri).unwrap();
    assert!(c.kind == SceneKind::Daylight && c.average > 1.0, "{} %", c.average);
    let said = with_lang(Lang::En, || summary(&c));
    assert!(said.starts_with("Daylight factor ") && said.ends_with(" % on half of the working plane"), "{said}");
    assert_eq!((number(&c, 2.449), number(&c, 12.3)), ("2.4".to_string(), "12".to_string()));
    // The legend is in percent with the limits of its scale.
    let mut rec = Rec::default();
    legend(&mut rec, p(0.0, 0.0), 4.0, SceneKind::Daylight);
    let texts: Vec<String> = rec.texts.into_iter().map(|(_, t, _)| t).collect();
    assert!(texts.contains(&"%".to_string()) && !texts.contains(&"lx".to_string()), "{texts:?}");
    assert!(isolines::DAYLIGHT.iter().all(|l| texts.contains(&limit(*l))) && texts.contains(&"1.5".to_string()) && texts.contains(&"20".to_string()), "{texts:?}");
    // The colours of the map are those of that scale.
    let mut rec = Rec::default();
    draw(&mut rec, &prj, &[ri], &[RoomMap { room: ri, result: &c, current: true }], &plan(&prj, &[ri]), Show { scene: SceneKind::Daylight, ..Show::default() }, None);
    let bands: Vec<[u8; 3]> = coloured(&rec).iter().filter_map(|(ink, _)| if let Ink::Color(rgb) = ink { Some(*rgb) } else { None }).collect();
    assert!(bands.contains(&isolines::colour_in(SceneKind::Daylight, c.maximum - 0.01)) && bands.contains(&isolines::colour_in(SceneKind::Daylight, c.minimum + 0.01)), "{bands:?}");
}

#[test]
fn the_map_of_a_moment_is_lux_with_the_patches_of_sunlight() {
    use crate::lighting::sun;
    use crate::model::panel::GeoReference;
    let (mut prj, ri, _) = project();
    panel::add_opening(&mut prj, ri, panel::Opening::Window, panel::Face::Wall(0), None, Some((2400.0, 1400.0)), None).unwrap();
    // The window looks south or north: with north turned the sun of a noon in March shines in.
    let shines_in = [0.0, 180.0].into_iter().find_map(|north| {
        panel::plot::set_reference(&mut prj, Some(GeoReference { north, latitude: Some(50.0), longitude: Some(8.0), ..GeoReference::default() })).unwrap();
        sun::set_moment(&mut prj, Some([3, 21]), Some(12.5), None, None).unwrap();
        lighting::daylight::calculate_at_moment(&prj, ri).filter(|c| !c.sunlit.is_empty())
    });
    let c = shines_in.expect("the sun shines in from one side");
    assert!(c.kind == SceneKind::Moment && c.maximum > 5000.0, "{} lx", c.maximum);
    let said = with_lang(Lang::En, || summary(&c));
    assert!(said.starts_with("Daylight ") && said.contains(" lx with sun, ") && said.ends_with(" lx at the darkest point"), "{said}");
    // The outline of each patch is drawn in the colour of the sun, the map on the scale of the moment.
    let mut rec = Rec::default();
    draw(&mut rec, &prj, &[ri], &[RoomMap { room: ri, result: &c, current: true }], &plan(&prj, &[ri]), Show { scene: SceneKind::Moment, ..Show::default() }, None);
    let sun_lines = rec.lines.iter().filter(|l| l.2 == Ink::Color(SUN)).count();
    assert_eq!(sun_lines, c.sunlit.iter().map(Vec::len).sum::<usize>());
    let bands: Vec<[u8; 3]> = coloured(&rec).iter().filter_map(|(ink, _)| if let Ink::Color(rgb) = ink { Some(*rgb) } else { None }).collect();
    assert!(bands.contains(&isolines::colour_in(SceneKind::Moment, c.maximum - 0.01)), "{bands:?}");
    let mut rec = Rec::default();
    legend(&mut rec, p(0.0, 0.0), 4.0, SceneKind::Moment);
    let texts: Vec<String> = rec.texts.into_iter().map(|(_, t, _)| t).collect();
    assert!(texts.contains(&"lx".to_string()) && isolines::MOMENT.iter().all(|l| texts.contains(&limit(*l))), "{texts:?}");
    // A blind half lowered is a line along its window; without one there is none.
    assert!(!rec.lines.iter().any(|l| l.2 == Ink::Color(BLIND)));
    let window = lighting::daylight::panes(&prj, ri)[0].id;
    lighting::blind::set(&mut prj, window, Some("venetian_25"), &lighting::blind::Change { lowered: Some(0.5), ..Default::default() }).unwrap();
    let shaded = lighting::daylight::calculate_at_moment(&prj, ri).unwrap();
    let mut rec = Rec::default();
    draw(&mut rec, &prj, &[ri], &[RoomMap { room: ri, result: &shaded, current: true }], &plan(&prj, &[ri]), Show { scene: SceneKind::Moment, ..Show::default() }, None);
    let along: Vec<_> = rec.lines.iter().filter(|l| l.2 == Ink::Color(BLIND)).collect();
    assert!(along.len() == 1 && (along[0].0.dist(along[0].1) - 24.0).abs() < 0.01, "{along:?}");
    assert!(shaded.blinds.len() == 1 && shaded.average < c.average);
    lighting::blind::remove(&mut prj, window).unwrap();
    // Under clouds there is no sun and no patch.
    sun::set_moment(&mut prj, None, None, None, Some(crate::model::lighting::Weather::Overcast)).unwrap();
    let grey = lighting::daylight::calculate_at_moment(&prj, ri).unwrap();
    let said = with_lang(Lang::En, || summary(&grey));
    assert!(grey.sunlit.is_empty() && grey.maximum < c.maximum && !said.contains("with sun"), "{said}");
}
