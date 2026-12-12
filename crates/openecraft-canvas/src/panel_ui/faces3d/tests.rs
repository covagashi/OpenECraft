use super::*;
use egui::pos2;

/// A box of 4 × 2.8 × 3 m seen from the inside: floor, ceiling and the wall at x = 0.
fn room() -> Vec<Face> {
    let (w, h, d) = (4000.0, 2800.0, 3000.0);
    vec![
        Face { corners: [[0.0, 0.0, 0.0], [w, 0.0, 0.0], [w, 0.0, d], [0.0, 0.0, d]], normal: [0.0, 1.0, 0.0], colour: Color32::from_rgb(10, 20, 30) },
        Face { corners: [[0.0, h, 0.0], [w, h, 0.0], [w, h, d], [0.0, h, d]], normal: [0.0, -1.0, 0.0], colour: Color32::from_rgb(40, 50, 60) },
        Face { corners: [[0.0, 0.0, 0.0], [0.0, 0.0, d], [0.0, h, d], [0.0, h, 0.0]], normal: [1.0, 0.0, 0.0], colour: Color32::from_rgb(70, 80, 90) },
    ]
}

const VIEW: Rect = Rect { min: pos2(0.0, 0.0), max: pos2(800.0, 600.0) };

#[test]
fn the_faces_are_fitted_into_the_view() {
    let faces = Faces::new(&room());
    assert_eq!((faces.len(), faces.bounds()), (3, ([0.0; 3], [4000.0, 2800.0, 3000.0])));
    let mut space = Space::default();
    assert!(space.seen(VIEW).is_none());
    space.fit(&faces);
    let seen = space.seen(VIEW).unwrap();
    for f in room() {
        for q in f.corners {
            let at = seen.at(q).unwrap();
            assert!(VIEW.shrink(20.0).contains(at), "{q:?} at {at:?}");
        }
    }
    // Every scene is told from every other one.
    assert_ne!(Faces::new(&room()).scene.id, faces.scene.id);
    assert_eq!(Faces::new(&[]).bounds(), ([0.0; 3], [0.0; 3]));
}

#[test]
fn the_face_under_the_pointer_is_the_nearest_seen_from_its_front() {
    let faces = Faces::new(&room());
    let mut space = Space::default();
    space.fit(&faces);
    let seen = space.seen(VIEW).unwrap();
    // The camera looks down from the front right: the floor and the wall at x = 0 are
    // seen, the ceiling only from below.
    let floor = seen.at([2000.0, 0.0, 1500.0]).unwrap();
    let (i, at) = seen.face_at(&faces, floor).unwrap();
    assert_eq!(i, 0);
    assert!((at[0] - 2000.0).abs() < 1.0 && at[1].abs() < 1.0 && (at[2] - 1500.0).abs() < 1.0, "{at:?}");
    let wall = seen.at([0.0, 1400.0, 1500.0]).unwrap();
    assert_eq!(seen.face_at(&faces, wall).map(|h| h.0), Some(2));
    // Beside the room nothing is met.
    assert!(seen.face_at(&faces, pos2(2.0, 2.0)).is_none());
    // From below the floor the ceiling is what is seen.
    space.cam = space.cam.map(|c| Orbit { pitch: -1.2, ..c });
    let seen = space.seen(VIEW).unwrap();
    let middle = seen.at([2000.0, 2800.0, 1500.0]).unwrap();
    assert_eq!(seen.face_at(&faces, middle).map(|h| h.0), Some(1));
}

#[test]
fn the_view_draws_and_follows_the_pointer() {
    let faces = Faces::new(&room());
    let mut space = Space::default();
    let ctx = egui::Context::default();
    let frame = |space: &mut Space, events: Vec<egui::Event>| {
        let mut seen = None;
        let input = egui::RawInput { screen_rect: Some(VIEW), events, ..Default::default() };
        let mut out = ctx.run_ui(input, |ui| {
            let (resp, painter) = ui.allocate_painter(ui.available_size(), egui::Sense::click_and_drag());
            seen = Some(space.show(ui, &resp, &painter, &faces, false));
        });
        out.textures_delta.clear();
        seen.unwrap()
    };
    // The first frame fits the faces by itself.
    let before = frame(&mut space, Vec::new()).at([4000.0, 0.0, 3000.0]).unwrap();
    assert!(VIEW.contains(before));
    let at = pos2(400.0, 300.0);
    let press = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    frame(&mut space, vec![egui::Event::PointerMoved(at), press(true)]);
    frame(&mut space, vec![egui::Event::PointerMoved(at + vec2(120.0, 0.0))]);
    let after = frame(&mut space, vec![egui::Event::PointerMoved(at + vec2(160.0, 0.0)), egui::Event::PointerButton { pos: at + vec2(160.0, 0.0), button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE }]).at([4000.0, 0.0, 3000.0]).unwrap();
    // A drag turned the camera around the room: its corner is elsewhere on the screen.
    assert!(before.distance(after) > 20.0, "{before:?} {after:?}");
}
