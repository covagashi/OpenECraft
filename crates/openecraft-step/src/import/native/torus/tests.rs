use super::*;

const CUBOID: &str = include_str!("../../cuboid_mm.step");

/// A quarter of a torus about z through the origin as a face of its own: the angle
/// about z and the one about the tube both from 0 to 90°, bounded by the outer equator,
/// the top parallel and the meridians at x and y. The face's normal points away from
/// the tube.
fn patch(kind: &str, major: f64, minor: f64) -> String {
    let prefix = CUBOID.split("#16 = MANIFOLD_SOLID_BREP").next().unwrap();
    let outer = major + minor;
    let select = if kind == "DEGENERATE_TOROIDAL_SURFACE" {
        ",.T."
    } else {
        ""
    };
    format!(
        "{prefix}#16 = SHELL_BASED_SURFACE_MODEL('',(#17));
#17 = OPEN_SHELL('',(#18));
#18 = ADVANCED_FACE('',(#19),#30,.T.);
#19 = FACE_OUTER_BOUND('',#20,.T.);
#20 = EDGE_LOOP('',(#21,#22,#23,#24));
#21 = ORIENTED_EDGE('',*,*,#31,.T.);
#22 = ORIENTED_EDGE('',*,*,#32,.T.);
#23 = ORIENTED_EDGE('',*,*,#33,.F.);
#24 = ORIENTED_EDGE('',*,*,#34,.F.);
#30 = {kind}('',#40,{major:?},{minor:?}{select});
#31 = EDGE_CURVE('',#51,#52,#61,.T.);
#32 = EDGE_CURVE('',#52,#53,#62,.T.);
#33 = EDGE_CURVE('',#54,#53,#63,.T.);
#34 = EDGE_CURVE('',#51,#54,#64,.T.);
#40 = AXIS2_PLACEMENT_3D('',#41,#42,#43);
#41 = CARTESIAN_POINT('',(0.,0.,0.));
#42 = DIRECTION('',(0.,0.,1.));
#43 = DIRECTION('',(1.,0.,0.));
#44 = DIRECTION('',(1.,0.,0.));
#45 = DIRECTION('',(0.,1.,0.));
#46 = DIRECTION('',(0.,-1.,0.));
#51 = VERTEX_POINT('',#71);
#52 = VERTEX_POINT('',#72);
#53 = VERTEX_POINT('',#73);
#54 = VERTEX_POINT('',#74);
#61 = CIRCLE('',#40,{outer:?});
#62 = CIRCLE('',#81,{minor:?});
#63 = CIRCLE('',#83,{major:?});
#64 = CIRCLE('',#85,{minor:?});
#71 = CARTESIAN_POINT('',({outer:?},0.,0.));
#72 = CARTESIAN_POINT('',(0.,{outer:?},0.));
#73 = CARTESIAN_POINT('',(0.,{major:?},{minor:?}));
#74 = CARTESIAN_POINT('',({major:?},0.,{minor:?}));
#81 = AXIS2_PLACEMENT_3D('',#82,#44,#45);
#82 = CARTESIAN_POINT('',(0.,{major:?},0.));
#83 = AXIS2_PLACEMENT_3D('',#84,#42,#43);
#84 = CARTESIAN_POINT('',(0.,0.,{minor:?}));
#85 = AXIS2_PLACEMENT_3D('',#86,#46,#43);
#86 = CARTESIAN_POINT('',({major:?},0.,0.));
ENDSEC;
END-ISO-10303-21;
"
    )
}

fn parse(source: &str) -> Exchange {
    step_p21::parser::parse(source).unwrap()
}

/// The share of the triangles whose normal points away from the tube of a torus about
/// z through the origin.
fn outward(mesh: &Mesh3d, major: f32) -> f32 {
    let outward = mesh
        .triangles
        .iter()
        .filter(|t| {
            let [a, b, c] = t.map(|i| mesh.vertices[i as usize]);
            let (u, v) = (
                [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
                [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
            );
            let normal = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            let g = [
                (a[0] + b[0] + c[0]) / 3.0,
                (a[1] + b[1] + c[1]) / 3.0,
                (a[2] + b[2] + c[2]) / 3.0,
            ];
            let angle = g[1].atan2(g[0]);
            let away = [g[0] - major * angle.cos(), g[1] - major * angle.sin(), g[2]];
            normal[0] * away[0] + normal[1] * away[1] + normal[2] * away[2] > 0.0
        })
        .count();
    outward as f32 / mesh.triangles.len() as f32
}

fn assert_size(mesh: &Mesh3d, expected: [f32; 3]) {
    for (actual, expected) in mesh.size().into_iter().zip(expected) {
        assert!((actual - expected).abs() < 0.1, "{:?}", mesh.size());
    }
}

#[test]
fn a_ring_torus_as_a_revolution_is_the_same_surface() {
    let source = patch("TOROIDAL_SURFACE", 20.0, 5.0);
    let torus = read_native(source.as_bytes(), &|_| false).unwrap().unwrap().0;
    assert_size(&torus, [25.0, 25.0, 5.0]);
    assert!(outward(&torus, 20.0) > 0.99, "{}", outward(&torus, 20.0));
    // The ring torus is read by monstertruck itself; as a revolution it is the same.
    let mut exchange = parse(&source);
    assert_eq!(spindles_as_revolutions(&mut exchange), 0);
    assert_eq!(revolve(&mut exchange, |_, _| true), 1);
    let revolved = read_exchange(&exchange, &|_| false).unwrap().0;
    assert_size(&revolved, [25.0, 25.0, 5.0]);
    assert!(
        outward(&revolved, 20.0) > 0.99,
        "{}",
        outward(&revolved, 20.0)
    );
}

/// A blend on a spindle torus, as CADENAS writes them in Rittal's enclosures.
#[test]
fn self_intersecting_tori_are_read_as_revolutions() {
    for kind in ["DEGENERATE_TOROIDAL_SURFACE", "TOROIDAL_SURFACE"] {
        let source = patch(kind, 10.0, 15.0);
        // monstertruck refuses the torus itself.
        let mut exchange = parse(&source);
        let table = Table::from_iter(exchange.data.iter().flat_map(|d| &d.entities));
        let shell = table.shell.get(&17).unwrap();
        let (_, report) = table.to_compressed_trimmed_shell_reported(shell).unwrap();
        assert!(report
            .losses()
            .any(|(_, reason, _)| reason == LossReason::SurfaceRefused));
        assert_eq!(spindles_as_revolutions(&mut exchange), 1);
        let mesh = read_native(source.as_bytes(), &|_| false).unwrap().unwrap().0;
        assert_size(&mesh, [25.0, 25.0, 15.0]);
        assert!(
            outward(&mesh, 10.0) > 0.99,
            "{kind}: {}",
            outward(&mesh, 10.0)
        );
    }
}

#[test]
fn only_the_refused_radii_are_replaced() {
    assert!(refused(10.0, 15.0));
    assert!(refused(-10.0, 15.0));
    assert!(!refused(20.0, 5.0));
    // A horn torus is read by monstertruck itself.
    assert!(!refused(15.0, 15.0));
    assert!(!refused(10.0, f64::NAN) && !refused(10.0, 0.0));
}

#[test]
fn a_torus_without_a_readable_placement_is_left_as_it_is() {
    let source = patch("DEGENERATE_TOROIDAL_SURFACE", 10.0, 15.0).replace(
        "#30 = DEGENERATE_TOROIDAL_SURFACE('',#40,",
        "#30 = DEGENERATE_TOROIDAL_SURFACE('',#999,",
    );
    let mut exchange = parse(&source);
    assert_eq!(spindles_as_revolutions(&mut exchange), 0);
}
