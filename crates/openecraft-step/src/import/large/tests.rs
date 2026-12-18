use super::*;
use monstertruck_modeling::{ExtrusionSurface, Rad, Sphere, TrimmedCurve, UnitCircle};

/// A torus about an axis off the coordinate axes and the surface that replaces it at the
/// angle `v` of its tube agree in position and normal around that point.
fn agrees(major: f64, minor: f64, v: f64) -> Flat<Line<Point3>> {
    let mut whole = Processor::new(Torus::new(Point3::origin(), major, minor));
    whole.transform_by(tilted());
    let u = 0.4;
    let at = whole.evaluate(u, v);
    let flat = torus(&whole, Some(at), 0.05).unwrap().unwrap();
    for (du, dv) in [(0.0, 0.0), (10.0, 0.0), (-10.0, 5.0), (0.0, -5.0)] {
        // Steps of mm along and around the tube, at most 1 rad around it.
        let (u, v) = (u + du / major, v + (dv / minor).clamp(-1.0, 1.0));
        let (point, normal) = (whole.evaluate(u, v), whole.normal(u, v));
        let (found, own) = match &flat {
            Flat::Plane(s) => {
                let (a, b) = s.search_nearest_parameter(point, None, 100).unwrap();
                (s.evaluate(a, b), s.normal())
            }
            Flat::Cylinder(s) => {
                let (a, b) = s.search_nearest_parameter(point, None, 100).unwrap();
                (s.evaluate(a, b), s.normal(a, b))
            }
        };
        assert!(found.distance(point) < 0.05, "{found:?} != {point:?}");
        assert!(own.dot(normal) > 0.999, "{own:?} != {normal:?}");
    }
    flat
}

fn tilted() -> Matrix4 {
    Matrix4::from_translation(Vector3::new(3.0, 4.0, 5.0)) * Matrix4::from_angle_x(Rad(0.7))
}

/// The plane found for a shell of the size 50 is near the surface around the parameters and
/// has its normal, on either side of the surface.
fn is_tangent<S>(
    surface: S,
    (u, v): (f64, f64),
    step: (f64, f64),
    find: impl Fn(&S, Point3) -> Option<Plane>,
) where
    S: ParametricSurface3D + Invertible,
{
    // The inverse has its parameters swapped.
    let inverse = (surface.inverse(), (v, u), (step.1, step.0));
    for (surface, (u, v), step) in [(surface, (u, v), step), inverse] {
        let plane = find(&surface, surface.evaluate(u, v)).unwrap();
        for (i, j) in [(0.0, 0.0), (1.0, 0.0), (-1.0, 1.0), (0.0, -1.0)] {
            let (u, v) = (u + i * step.0, v + j * step.1);
            let off = (surface.evaluate(u, v) - plane.origin()).dot(plane.normal());
            assert!(off.abs() < 0.025, "{off}");
            assert!(plane.normal().dot(surface.normal(u, v)) > 0.999);
        }
    }
}

#[test]
fn large_cylinders_and_cones_become_planes() {
    let r = 6e4;
    // Widening, narrowing, straight, and from the apex.
    for (start, out) in [(r, 1.0), (r, -0.5), (r, 0.0), (0.0, 1.0)] {
        let front = Point3::new(start, 0.0, 0.0);
        let line = Line(front, front + Vector3::new(out, 0.0, 1.0));
        let surface = RevolutionSurface::by_revolution(line, Point3::origin(), Vector3::unit_z());
        let mut surface = Processor::new(surface);
        surface.transform_by(tilted());
        let along = if start == 0.0 { r } else { 7.0 };
        is_tangent(surface, (along, 2.0), (10.0, 20.0 / r), |s, at| {
            revolved(s, at, 50.0)
        });
        let at = surface.evaluate(along, 2.0);
        assert!(revolved(&surface, at, 70.0).is_none());
    }
}

#[test]
fn large_spheres_become_planes() {
    let r = 6e4;
    let mut surface = Processor::new(Sphere::new(Point3::new(1.0, 2.0, 3.0), r));
    surface.transform_by(tilted());
    let centre = surface.entity().center();
    is_tangent(surface, (1.0, 2.0), (20.0 / r, 20.0 / r), |s, at| {
        sphere(s, centre, at, 50.0)
    });
    let at = surface.evaluate(1.0, 2.0);
    assert!(sphere(&surface, centre, at, 70.0).is_none());
}

#[test]
fn extrusions_of_large_ellipses_become_planes() {
    let (a, b) = (9e4, 7e4);
    let matrix = tilted() * Matrix4::from_nonuniform_scale(a, b, b);
    let mut profile = Processor::new(TrimmedCurve::new(UnitCircle::<Point3>::new(), (0.0, 6.0)));
    profile.transform_by(matrix);
    // Oblique to the plane of the ellipse.
    let vector = Vector3::new(0.3, 0.1, 1.0);
    let found = |s: &ExtrusionSurface<_, _>, at, size| extruded(s, &matrix, vector, at, size);
    let surface = ExtrusionSurface::by_extrusion(profile, vector);
    let at = surface.evaluate(2.0, 15.0);
    let plane = found(&surface, at, 50.0).unwrap();
    for (u, v) in [(2.0, 15.0), (2.0 + 20.0 / a, 0.0), (2.0 - 20.0 / a, 30.0)] {
        let off = (surface.evaluate(u, v) - at).dot(plane.normal());
        assert!(off.abs() < 0.025, "{off}");
        assert!(plane.normal().dot(surface.normal(u, v)) > 0.999);
    }
    // The least radius of curvature is 5.4e4.
    assert!(found(&surface, at, 56.0).is_none());
}

#[test]
fn a_plane_holds_the_corners_within_the_tolerance() {
    let plane = Plane::new(
        Point3::origin(),
        Point3::new(1.0, 0.0, 0.0),
        Point3::new(0.0, 1.0, 0.0),
    );
    let at = |z: f64| [Point3::new(5.0, 5.0, 0.0), Point3::new(9.0, 0.0, z)].into_iter();
    assert!(holds(&plane, at(-0.04), 0.05));
    assert!(!holds(&plane, at(0.06), 0.05));
}

#[test]
fn a_torus_with_a_large_ring_becomes_a_cylinder() {
    for v in [0.3, 2.0, 4.0] {
        assert!(matches!(agrees(1e6, 2.0, v), Flat::Cylinder(_)));
    }
}

#[test]
fn a_torus_with_a_large_tube_becomes_a_plane() {
    for v in [0.3, 2.0, 4.0] {
        assert!(matches!(agrees(1e6, 2e5, v), Flat::Plane(_)));
    }
}

#[test]
fn a_torus_that_stays_raises_the_tolerance() {
    use monstertruck_topology::compress::CompressedFace;
    let whole = Processor::new(Torus::new(Point3::origin(), 1e6, 5.0));
    let sheet = ImportedSheet {
        vertices: vec![Point3::origin()],
        edges: Vec::new(),
        faces: vec![CompressedFace {
            boundaries: Vec::new(),
            orientation: true,
            surface: Surface::ToroidalSurface(whole),
        }],
        vertex_stable_ids: None,
        edge_stable_ids: None,
        face_stable_ids: None,
    };
    let (shell, tolerance) = flatten(&sheet, 0.002);
    assert!(matches!(shell, Cow::Borrowed(_)));
    assert!((1.0..1.1).contains(&tolerance), "{tolerance}");
}

#[test]
fn other_tori_stay() {
    let whole = Processor::new(Torus::new(Point3::origin(), 1e4, 5.0));
    let at = Point3::new(10_005.0, 0.0, 0.0);
    let flat = torus::<Line<Point3>>(&whole, Some(at), 0.05);
    assert!(matches!(flat, Ok(None)));
    // A face without a boundary is the whole torus.
    let whole = Processor::new(Torus::new(Point3::origin(), 1e6, 5.0));
    assert!(torus::<Line<Point3>>(&whole, None, 0.05).is_err());
}
