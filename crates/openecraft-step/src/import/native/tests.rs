use super::*;
use std::f64::consts::TAU;

const CUBOID: &str = include_str!("../cuboid_mm.step");

fn size(mesh: &Mesh3d, expected: [f32; 3]) {
    for (actual, expected) in mesh.size().into_iter().zip(expected) {
        assert!((actual - expected).abs() < 0.05, "{:?}", mesh.size());
    }
}

#[test]
fn polyline_edges_are_read() {
    let source = CUBOID.replace(
        "#111 = LINE('', #112, #113);",
        "#111 = POLYLINE('',(#170,#171));",
    );
    assert_ne!(source, CUBOID);
    size(
        &read(source.as_bytes(), &|_| false, &ImportOptions::default()).unwrap().0,
        [10., 20., 30.],
    );
}

#[test]
fn elliptical_face_is_read() {
    let prefix = CUBOID.split("#16 = MANIFOLD_SOLID_BREP").next().unwrap();
    let source = format!(
        "{prefix}{}",
        r#"
#16 = SHELL_BASED_SURFACE_MODEL('',(#17));
#17 = OPEN_SHELL('',(#18));
#18 = ADVANCED_FACE('',(#19),#30,.T.);
#19 = FACE_OUTER_BOUND('',#20,.T.);
#20 = EDGE_LOOP('',(#21));
#21 = ORIENTED_EDGE('',*,*,#22,.T.);
#22 = EDGE_CURVE('',#23,#23,#24,.T.);
#23 = VERTEX_POINT('',#25);
#24 = ELLIPSE('',#26,10.,5.);
#25 = CARTESIAN_POINT('',(10.,0.,0.));
#26 = AXIS2_PLACEMENT_3D('',#27,#28,#29);
#27 = CARTESIAN_POINT('',(0.,0.,0.));
#28 = DIRECTION('',(0.,0.,1.));
#29 = DIRECTION('',(1.,0.,0.));
#30 = PLANE('',#26);
ENDSEC;
END-ISO-10303-21;
"#
    );
    let mesh = read(source.as_bytes(), &|_| false, &ImportOptions::default()).unwrap().0;
    size(&mesh, [20., 10., 0.]);
    assert!(mesh.triangles.len() > 12);
}

#[test]
fn inch_conversion_based_units_are_read() {
    let source = CUBOID.replace(
        "#12 = ( LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.) );",
        "#12 = ( CONVERSION_BASED_UNIT('inch',#990) LENGTH_UNIT() NAMED_UNIT(#992) );\n#990 = LENGTH_MEASURE_WITH_UNIT(LENGTH_MEASURE(25.4),#991);\n#991 = ( LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.) );\n#992 = DIMENSIONAL_EXPONENTS(1.,0.,0.,0.,0.,0.,0.);",
    );
    size(
        &read(source.as_bytes(), &|_| false, &ImportOptions::default()).unwrap().0,
        [254., 508., 762.],
    );
}

#[test]
fn missing_face_is_reported() {
    let source = CUBOID.replace("#18 = ADVANCED_FACE('', (#19), #80, .T.);", "");
    assert_ne!(source, CUBOID);
    let (mesh, missing) = read(source.as_bytes(), &|_| false, &ImportOptions::default()).unwrap();
    assert_eq!(mesh.triangles.len(), 10);
    assert_eq!(missing, one("#18"));
}

#[test]
fn cyclic_units_are_refused() {
    let source = CUBOID.replace("#12 = ( LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.) );", "#12 = ( CONVERSION_BASED_UNIT('cycle',#990) LENGTH_UNIT() NAMED_UNIT(*) );\n#990 = LENGTH_MEASURE_WITH_UNIT(LENGTH_MEASURE(1.),#12);");
    assert!(read_native(source.as_bytes(), &|_| false)
        .unwrap_err()
        .contains("cyclic STEP length unit"));
}

#[test]
#[ignore = "requires OPENECRAFT_WAGO_STEP with the manufacturer's model"]
fn wago_pfc200_elliptical_edges_are_read() {
    let path = std::env::var("OPENECRAFT_WAGO_STEP").unwrap();
    let mesh = read(&std::fs::read(path).unwrap(), &|_| false, &ImportOptions::default()).unwrap().0;
    size(&mesh, [100., 71.9, 78.5]);
    assert!(mesh.triangles.len() > 1000);
    assert_eq!(mesh.colors.len(), mesh.triangles.len());
    assert_eq!(
        mesh.colors
            .iter()
            .copied()
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        5
    );
}

#[test]
fn mapped_representations_keep_the_existing_reader() {
    let source = CUBOID.replace(
        "#10 = SHAPE_REPRESENTATION('', (#16), #11);",
        "#10 = SHAPE_REPRESENTATION('', (#995), #11);\n#990 = AXIS2_PLACEMENT_3D('',#993,#994,#997);\n#991 = REPRESENTATION_MAP(#990,#992);\n#992 = SHAPE_REPRESENTATION('body',(#16),#11);\n#993 = CARTESIAN_POINT('',(0.,0.,0.));\n#994 = DIRECTION('',(0.,0.,1.));\n#995 = MAPPED_ITEM('',#991,#990);\n#997 = DIRECTION('',(1.,0.,0.));",
    );
    size(
        &read(source.as_bytes(), &|_| false, &ImportOptions::default()).unwrap().0,
        [10., 20., 30.],
    );
}

/// A cone of radius 5 and height 10 below the origin: its apex bounds the conical face
/// with a vertex loop, which monstertruck reports as a degenerate loss.
#[test]
fn cone_apex_vertex_loop_is_read() {
    let prefix = CUBOID.split("#16 = MANIFOLD_SOLID_BREP").next().unwrap();
    let source = format!(
        "{prefix}{}",
        r#"
#16 = MANIFOLD_SOLID_BREP('',#17);
#17 = CLOSED_SHELL('',(#18,#40));
#18 = ADVANCED_FACE('',(#19,#30),#36,.T.);
#19 = FACE_OUTER_BOUND('',#20,.T.);
#20 = EDGE_LOOP('',(#21));
#21 = ORIENTED_EDGE('',*,*,#22,.F.);
#22 = EDGE_CURVE('',#23,#23,#24,.T.);
#23 = VERTEX_POINT('',#25);
#24 = CIRCLE('',#26,5.);
#25 = CARTESIAN_POINT('',(5.,0.,0.));
#26 = AXIS2_PLACEMENT_3D('',#27,#28,#29);
#27 = CARTESIAN_POINT('',(0.,0.,0.));
#28 = DIRECTION('',(0.,0.,1.));
#29 = DIRECTION('',(1.,0.,0.));
#30 = FACE_BOUND('',#31,.T.);
#31 = VERTEX_LOOP('',#32);
#32 = VERTEX_POINT('',#33);
#33 = CARTESIAN_POINT('',(0.,0.,-10.));
#36 = CONICAL_SURFACE('',#26,5.,0.463647609000806);
#40 = ADVANCED_FACE('',(#41),#44,.T.);
#41 = FACE_OUTER_BOUND('',#42,.T.);
#42 = EDGE_LOOP('',(#43));
#43 = ORIENTED_EDGE('',*,*,#22,.T.);
#44 = PLANE('',#26);
ENDSEC;
END-ISO-10303-21;
"#
    );
    let mesh = read_native(source.as_bytes(), &|_| false)
        .unwrap()
        .unwrap()
        .0;
    // The circle is tessellated, so its width along y is a little short of 10.
    for (actual, expected) in mesh.size().into_iter().zip([10., 10., 10.]) {
        assert!((actual - expected).abs() < 0.1, "{:?}", mesh.size());
    }
}

#[test]
fn files_the_native_reader_refuses_fall_back_to_the_existing_reader() {
    // A record unrelated to the solid that the native reader cannot deserialize.
    let source = CUBOID.replace(
        "#10 = SHAPE_REPRESENTATION('', (#16), #11);",
        "#10 = SHAPE_REPRESENTATION('', (#16), #11);\n#990 = CARTESIAN_POINT($,(0.,0.,0.));",
    );
    assert_ne!(source, CUBOID);
    assert!(read_native(source.as_bytes(), &|_| false).is_err());
    size(
        &read(source.as_bytes(), &|_| false, &ImportOptions::default()).unwrap().0,
        [10., 20., 30.],
    );
}

/// The cuboid with one face on a torus without a tube (its edges stay on the plane),
/// which the kernel cannot represent, and its shell listing `extra` further
/// copies of the other faces.
fn with_degenerate_torus(extra: usize) -> String {
    let faces = ", #25".repeat(extra);
    CUBOID
        .replace(
            "#18 = ADVANCED_FACE('', (#19), #80, .T.);",
            "#18 = ADVANCED_FACE('', (#19), #990, .T.);\n#990 = DEGENERATE_TOROIDAL_SURFACE('', #81, 5., 0., .T.);",
        )
        .replace("(#18, #25, #32, #39, #46, #53));", &format!("(#18, #25, #32, #39, #46, #53{faces}));"))
}

#[test]
fn faces_on_refused_surfaces_are_left_out() {
    // The colour of the face after it stays on that face and its 4 copies.
    let source = with_degenerate_torus(4).replace(
        "#17 = CLOSED_SHELL",
        "#991 = COLOUR_RGB('',1.,0.,0.);\n#992 = FILL_AREA_STYLE_COLOUR('',#991);\n#993 = FILL_AREA_STYLE('',(#992));\n#994 = SURFACE_STYLE_FILL_AREA(#993);\n#995 = SURFACE_SIDE_STYLE('',(#994));\n#996 = SURFACE_STYLE_USAGE(.BOTH.,#995);\n#997 = PRESENTATION_STYLE_ASSIGNMENT((#996));\n#998 = STYLED_ITEM('',(#997),#25);\n#17 = CLOSED_SHELL",
    );
    assert!(source.contains("DEGENERATE_TOROIDAL_SURFACE"));
    let (mesh, missing) = read_native(source.as_bytes(), &|_| false).unwrap().unwrap();
    size(&mesh, [10., 20., 30.]);
    assert_eq!(
        mesh.colors.iter().filter(|&&c| c == [255, 0, 0]).count(),
        10
    );
    assert_eq!(missing.faces, 1);
}

/// One face left out for an entity of the type `name`.
fn one(name: &str) -> Missing {
    Missing {
        faces: 1,
        types: BTreeSet::from([name.to_string()]),
    }
}

fn area(mesh: &Mesh3d) -> f32 {
    let vector = |a: [f32; 3], b: [f32; 3]| [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let half = |t: &[u32; 3]| {
        let [a, b, c] = t.map(|i| mesh.vertices[i as usize]);
        let (u, v) = (vector(a, b), vector(a, c));
        let x = u[1] * v[2] - u[2] * v[1];
        let y = u[2] * v[0] - u[0] * v[2];
        let z = u[0] * v[1] - u[1] * v[0];
        (x * x + y * y + z * z).sqrt() / 2.0
    };
    mesh.triangles.iter().map(half).sum()
}

/// The cuboid with its face `#18` on an `OFFSET_SURFACE`, which monstertruck does not read.
fn with_offset_surface() -> String {
    CUBOID.replace(
        "#18 = ADVANCED_FACE('', (#19), #80, .T.);",
        "#18 = ADVANCED_FACE('', (#19), #990, .T.);\n#990 = OFFSET_SURFACE('', #80, 0., .F.);",
    )
}

#[test]
fn a_face_on_an_unread_surface_is_left_out_and_named() {
    let source = with_offset_surface();
    assert_ne!(source, CUBOID);
    let (mesh, missing) = read(source.as_bytes(), &|_| false, &ImportOptions::default()).unwrap();
    size(&mesh, [10., 20., 30.]);
    assert_eq!(mesh.triangles.len(), 10);
    assert_eq!(missing, one("OFFSET_SURFACE"));
}

/// The edges name the surfaces on both their sides.
#[test]
fn an_unread_surface_leaves_the_neighbours_of_its_face() {
    let source = CUBOID.replace(
        "#80 = PLANE('', #81);",
        "#80 = RECTANGULAR_TRIMMED_SURFACE('',#990,-100.,100.,-100.,100.,.T.,.T.);\n#990 = PLANE('', #81);",
    );
    assert_ne!(source, CUBOID);
    let (mesh, missing) = read(source.as_bytes(), &|_| false, &ImportOptions::default()).unwrap();
    assert_eq!(mesh.triangles.len(), 10);
    assert_eq!(missing, one("RECTANGULAR_TRIMMED_SURFACE"));
}

/// The same for a surface that is read but cannot be converted.
#[test]
fn a_refused_surface_leaves_the_neighbours_of_its_face() {
    for radii in ["5., 0., .T.", "5., 5., .F."] {
        let source = CUBOID.replace(
            "#80 = PLANE('', #81);",
            &format!("#80 = DEGENERATE_TOROIDAL_SURFACE('', #81, {radii});"),
        );
        assert_ne!(source, CUBOID);
        let (mesh, missing) = read_native(source.as_bytes(), &|_| false).unwrap().unwrap();
        size(&mesh, [10., 20., 30.]);
        assert_eq!((mesh.triangles.len(), missing.faces), (10, 1));
        assert!((area(&mesh) - 2000.0).abs() < 0.1);
    }
}

/// The cuboid and a second body, a copy of it with 2000 added to the numbers of its
/// entities and one face on an `OFFSET_SURFACE`.
fn with_second_body() -> String {
    let start = CUBOID.find("#16 = MANIFOLD_SOLID_BREP").unwrap();
    let end = CUBOID.rfind("ENDSEC;").unwrap();
    let mut copy = String::new();
    for part in CUBOID[start..end].split('#').skip(1) {
        let digits = part.find(|c: char| !c.is_ascii_digit()).unwrap();
        let id = part[..digits].parse::<u32>().unwrap() + 2000;
        copy += &format!("#{id}{}", &part[digits..]);
    }
    let copy = copy.replace(
        "(#2019), #2080, .T.);",
        "(#2019), #990, .T.);\n#990 = OFFSET_SURFACE('', #2080, 0., .F.);",
    );
    assert!(copy.contains("OFFSET_SURFACE"));
    format!("{}{copy}{}", &CUBOID[..end], &CUBOID[end..])
        .replace("(#16), #11);", "(#16, #2016), #11);")
}

#[test]
fn a_body_with_an_unread_face_stays_beside_the_others() {
    let source = with_second_body();
    let (mesh, missing) = read(source.as_bytes(), &|_| false, &ImportOptions::default()).unwrap();
    assert_eq!(mesh.triangles.len(), 22);
    assert_eq!(missing, one("OFFSET_SURFACE"));
    // The cadmpeg reader leaves the whole body out, and tells it.
    let (mesh, missing) = legacy::read(source.as_bytes(), &|_| false, &ImportOptions::default()).unwrap();
    assert_eq!((mesh.triangles.len(), missing.faces), (12, 6));
}

/// An edge on a `TRIMMED_CURVE` is read by the cadmpeg reader only.
#[test]
fn the_reader_that_lacks_fewer_faces_is_taken() {
    let source = CUBOID.replace(
        "#111 = LINE('', #112, #113);",
        "#111 = TRIMMED_CURVE('',#990,(PARAMETER_VALUE(0.)),(PARAMETER_VALUE(1.)),.T.,.PARAMETER.);\n#990 = LINE('', #112, #113);",
    );
    let (_, missing) = read_native(source.as_bytes(), &|_| false).unwrap().unwrap();
    assert_eq!(missing.faces, 2);
    assert!(missing.types.contains("TRIMMED_CURVE"));
    let (mesh, missing) = read(source.as_bytes(), &|_| false, &ImportOptions::default()).unwrap();
    assert_eq!(mesh.triangles.len(), 12);
    assert_eq!(missing, Missing::default());
}

const RADII: [f64; 15] = [
    3e3, 5e3, 1.2e4, 3.6e4, 4e4, 7e4, 8e4, 1e5, 1e6, 3e6, 1e7, 5e7, 1e8, 1e9, 1e10,
];

/// The cuboid with its edge from (0, 20, 0) to the origin on a circle of the radius `r`.
fn with_arc(r: f64) -> String {
    let centre = (r * r - 100.0).sqrt();
    let arc = format!(
        "#111 = CIRCLE('', #991, {r:.12});
#991 = AXIS2_PLACEMENT_3D('',#992,#993,#994);
#992 = CARTESIAN_POINT('',({centre:?},10.,0.));
#993 = DIRECTION('',(0.,0.,1.));
#994 = DIRECTION('',(1.,0.,0.));"
    );
    CUBOID.replace("#111 = LINE('', #112, #113);", &arc)
}

/// The cuboid with one more face in its shell: a fillet of the radius 2 and the length 20
/// along y, a quarter of the tube of a torus of the radius `r` about z.
fn with_fillet(r: f64) -> String {
    let (m, a) = (2.0, 20.0 / r);
    let (sin, cos) = (a.sin(), a.cos());
    let [[bx, by], [cx, cy]] = [r + m, r].map(|q| [q * cos - r, q * sin]);
    let face = format!(
        "#46, #53, #918));
#918 = ADVANCED_FACE('',(#919),#930,.T.);
#919 = FACE_OUTER_BOUND('',#920,.T.);
#920 = EDGE_LOOP('',(#921,#922,#923,#924));
#921 = ORIENTED_EDGE('',*,*,#931,.T.);
#922 = ORIENTED_EDGE('',*,*,#932,.T.);
#923 = ORIENTED_EDGE('',*,*,#933,.F.);
#924 = ORIENTED_EDGE('',*,*,#934,.F.);
#930 = TOROIDAL_SURFACE('',#940,{r:.12},{m:?});
#931 = EDGE_CURVE('',#951,#952,#961,.T.);
#932 = EDGE_CURVE('',#952,#953,#962,.T.);
#933 = EDGE_CURVE('',#954,#953,#963,.T.);
#934 = EDGE_CURVE('',#951,#954,#964,.T.);
#940 = AXIS2_PLACEMENT_3D('',#941,#942,#943);
#941 = CARTESIAN_POINT('',({mr:.15},0.,0.));
#942 = DIRECTION('',(0.,0.,1.));
#943 = DIRECTION('',(1.,0.,0.));
#944 = DIRECTION('',({sin:.15},{mcos:.15},0.));
#945 = DIRECTION('',({cos:.15},{sin:.15},0.));
#946 = DIRECTION('',(0.,-1.,0.));
#951 = VERTEX_POINT('',#971);
#952 = VERTEX_POINT('',#972);
#953 = VERTEX_POINT('',#973);
#954 = VERTEX_POINT('',#974);
#961 = CIRCLE('',#940,{outer:.15});
#962 = CIRCLE('',#981,{m:?});
#963 = CIRCLE('',#983,{r:.12});
#964 = CIRCLE('',#985,{m:?});
#971 = CARTESIAN_POINT('',({m:?},0.,0.));
#972 = CARTESIAN_POINT('',({bx:.15},{by:.15},0.));
#973 = CARTESIAN_POINT('',({cx:.15},{cy:.15},{m:?}));
#974 = CARTESIAN_POINT('',(0.,0.,{m:?}));
#981 = AXIS2_PLACEMENT_3D('',#982,#944,#945);
#982 = CARTESIAN_POINT('',({cx:.15},{cy:.15},0.));
#983 = AXIS2_PLACEMENT_3D('',#984,#942,#943);
#984 = CARTESIAN_POINT('',({mr:.15},0.,{m:?}));
#985 = AXIS2_PLACEMENT_3D('',#986,#946,#943);
#986 = CARTESIAN_POINT('',(0.,0.,0.));",
        mr = -r,
        mcos = -cos,
        outer = r + m,
    );
    CUBOID.replace("#46, #53));", &face)
}

/// The cuboid with the face at x = 0 on `surface`, bulging out with the radius `r` about the
/// axis `#991` along z, and its edges across on circles about it.
fn with_bulge(r: f64, surface: &str) -> String {
    let arc = "#166 = CIRCLE('', #891, ";
    let upper = format!(
        "{arc}{r:.12});
#891 = AXIS2_PLACEMENT_3D('',#892,#993,#994);
#892 = CARTESIAN_POINT('',({:?},10.,30.));
#893 = VECTOR('',#993,1.);",
        (r * r - 100.0).sqrt()
    );
    with_arc(r)
        .replace("#166 = LINE('', #167, #168);", &upper)
        .replace("#100 = PLANE('', #101);", &format!("#100 = {surface};"))
}

fn with_cylinder(r: f64) -> String {
    with_bulge(r, &format!("CYLINDRICAL_SURFACE('',#991,{r:.12})"))
}

fn with_extrusion(r: f64) -> String {
    with_bulge(r, "SURFACE_OF_LINEAR_EXTRUSION('',#111,#893)")
}

type Corner = [f64; 3];

/// The cuboid with one more face on `surface`, placed by `#940` at (-r, 0, 0): between four
/// corners, its edges on circles about the given centres or straight.
fn with_patch(r: f64, surface: &str, corners: [Corner; 4], centres: [Option<Corner>; 4]) -> String {
    let triple = |[x, y, z]: Corner| format!("({x:.15},{y:.15},{z:.15})");
    let mut face = format!(
        "#46, #53, #918));
#918 = ADVANCED_FACE('',(#919),#930,.T.);
#919 = FACE_OUTER_BOUND('',#920,.T.);
#920 = EDGE_LOOP('',(#800,#810,#820,#830));
#930 = {surface};
#940 = AXIS2_PLACEMENT_3D('',#941,#942,#943);
#941 = CARTESIAN_POINT('',({:?},0.,0.));
#942 = DIRECTION('',(0.,0.,1.));
#943 = DIRECTION('',(1.,0.,0.));",
        -r
    );
    for i in 0..4 {
        let (n, next) = (800 + 10 * i, 800 + 10 * ((i + 1) % 4));
        let (a, b) = (corners[i], corners[(i + 1) % 4]);
        let from = |c: Corner, p: Corner| [p[0] - c[0], p[1] - c[1], p[2] - c[2]];
        let curve = match centres[i] {
            Some(c) => {
                let (u, v) = (from(c, a), from(c, b));
                let axis = [
                    u[1] * v[2] - u[2] * v[1],
                    u[2] * v[0] - u[0] * v[2],
                    u[0] * v[1] - u[1] * v[0],
                ];
                let radius = (u[0] * u[0] + u[1] * u[1] + u[2] * u[2]).sqrt();
                format!(
                    "CIRCLE('',#{},{radius:?});
#{} = AXIS2_PLACEMENT_3D('',#{},#{},#{});
#{} = CARTESIAN_POINT('',{});
#{} = DIRECTION('',{});
#{} = DIRECTION('',{});",
                    n + 5,
                    n + 5,
                    n + 6,
                    n + 7,
                    n + 8,
                    n + 6,
                    triple(c),
                    n + 7,
                    triple(axis),
                    n + 8,
                    triple(u)
                )
            }
            None => format!(
                "LINE('',#{},#{});
#{} = VECTOR('',#{},1.);
#{} = DIRECTION('',{});",
                n + 3,
                n + 5,
                n + 5,
                n + 6,
                n + 6,
                triple(from(a, b))
            ),
        };
        face += &format!(
            "
#{n} = ORIENTED_EDGE('',*,*,#{},.T.);
#{} = EDGE_CURVE('',#{},#{},#{},.T.);
#{} = VERTEX_POINT('',#{});
#{} = CARTESIAN_POINT('',{});
#{} = {curve}",
            n + 1,
            n + 1,
            n + 2,
            next + 2,
            n + 4,
            n + 2,
            n + 3,
            n + 3,
            triple(a),
            n + 4,
        );
    }
    CUBOID.replace("#46, #53));", &face)
}

/// 20 along y and 10 up a cone of the radius `r` at z = 0 that widens by 45 degrees.
fn with_cone(r: f64) -> String {
    let point = |y: f64, z: f64| {
        let (q, a) = (r + z, y / r);
        [z - 2.0 * q * (a / 2.0).sin().powi(2), q * a.sin(), z]
    };
    with_patch(
        r,
        &format!("CONICAL_SURFACE('',#940,{r:?},0.7853981633974483)"),
        [
            point(0., 0.),
            point(20., 0.),
            point(20., 10.),
            point(0., 10.),
        ],
        [Some([-r, 0., 0.]), None, Some([-r, 0., 10.]), None],
    )
}

/// 20 along y and 10 up a sphere of the radius `r` from its equator.
fn with_sphere(r: f64) -> String {
    let point = |y: f64, z: f64| {
        let (a, b) = (y / r, z / r);
        let flat = r * b.cos();
        let x = -2.0 * r * (b / 2.0).sin().powi(2) - 2.0 * flat * (a / 2.0).sin().powi(2);
        [x, flat * a.sin(), r * b.sin()]
    };
    with_patch(
        r,
        &format!("SPHERICAL_SURFACE('',#940,{r:?})"),
        [
            point(0., 0.),
            point(20., 0.),
            point(20., 10.),
            point(0., 10.),
        ],
        [Some([-r, 0., 0.]); 4],
    )
}

/// The cadmpeg reader does not read an extrusion.
#[test]
fn huge_extrusions_are_tessellated_or_named() {
    for r in RADII {
        let source = with_extrusion(r);
        let (mesh, missing) = read_native(source.as_bytes(), &|_| false).unwrap().unwrap();
        size(&mesh, [10., 20., 30.]);
        let area = area(&mesh);
        assert!((area - 2200.0).abs() < 1.0, "{r}: {area}");
        assert_eq!(missing, Missing::default(), "{r}");
    }
    // An ellipse with a sharp end is no plane.
    let source = CUBOID.replace(
        "#100 = PLANE('', #101);",
        "#100 = SURFACE_OF_LINEAR_EXTRUSION('',#990,#143);\n#990 = ELLIPSE('',#101,1.E8,1.E2);",
    );
    assert_ne!(source, CUBOID);
    let (mesh, missing) = read_native(source.as_bytes(), &|_| false).unwrap().unwrap();
    size(&mesh, [10., 20., 30.]);
    assert!((area(&mesh) - 1600.0).abs() < 1.0, "{}", area(&mesh));
    assert_eq!(missing, one("SURFACE_OF_LINEAR_EXTRUSION"));
}

/// From 2E6 on monstertruck loses such a face or does not end.
#[test]
fn huge_revolutions_of_an_arc_are_tessellated_or_named() {
    for r in [3e3, 1e5, 1e6, 3e6, 1e7, 2e7, 5e7, 1e8, 1e9, 1e10] {
        let a = 20.0 / r;
        let turned = |x: f64, z: f64| [x - 2.0 * (x + r) * (a / 2.0).sin().powi(2), (x + r) * a.sin(), z];
        // The seam of the profile is away from the face.
        let surface = "SURFACE_OF_REVOLUTION(\x27\x27,#990,#991);
#990 = CIRCLE(\x27\x27,#992,2.);
#991 = AXIS1_PLACEMENT(\x27\x27,#941,#942);
#992 = AXIS2_PLACEMENT_3D(\x27\x27,#993,#994,#995);
#993 = CARTESIAN_POINT(\x27\x27,(-2.,0.,0.));
#994 = DIRECTION(\x27\x27,(0.,-1.,0.));
#995 = DIRECTION(\x27\x27,(-1.,0.,0.))";
        let corners = [[0., 0., 0.], turned(0., 0.), turned(-2., 2.), [-2., 0., 2.]];
        let middle = turned(-2., 0.);
        let centres = [Some([-r, 0., 0.]), Some(middle), Some([-r, 0., 2.]), Some([-2., 0., 0.])];
        let source = with_patch(r, surface, corners, centres);
        let (mesh, missing) = read_native(source.as_bytes(), &|_| false).unwrap().unwrap();
        let area = area(&mesh) - 2200.0;
        if r <= 1e5 {
            assert!((area - 62.83).abs() < 2.0, "{r}: {area}");
            assert_eq!(missing, Missing::default(), "{r}");
        } else {
            assert!(area.abs() < 1.0, "{r}: {area}");
            assert_eq!(missing, one("SURFACE_OF_REVOLUTION"), "{r}");
        }
        read(source.as_bytes(), &|_| false, &ImportOptions::default()).unwrap();
    }
}

/// A file with the face `#18` alone.
fn sheet(face: &str) -> String {
    let prefix = CUBOID.split("#16 = MANIFOLD_SOLID_BREP").next().unwrap();
    format!(
        "{prefix}#16 = SHELL_BASED_SURFACE_MODEL('',(#17));
#17 = OPEN_SHELL('',(#18));
#40 = AXIS2_PLACEMENT_3D('',#41,#42,#43);
#41 = CARTESIAN_POINT('',(0.,0.,0.));
#42 = DIRECTION('',(0.,0.,1.));
#43 = DIRECTION('',(1.,0.,0.));
{face}
ENDSEC;
END-ISO-10303-21;
"
    )
}

/// All corners of an open ring are at its gap, far nearer than its radius.
#[test]
fn open_rings_stay_whole() {
    for (r, m, gap) in [(20.0f64, 5.0, 0.1), (60.0, 5.0, 0.5), (200.0, 20.0, 1.0)] {
        let (sin, cos) = (-gap / r).sin_cos();
        let outer = r + m;
        let source = sheet(&format!(
            "#18 = ADVANCED_FACE('',(#19),#30,.T.);
#19 = FACE_OUTER_BOUND('',#20,.T.);
#20 = EDGE_LOOP('',(#21,#22,#23,#24));
#21 = ORIENTED_EDGE('',*,*,#31,.T.);
#22 = ORIENTED_EDGE('',*,*,#32,.T.);
#23 = ORIENTED_EDGE('',*,*,#31,.F.);
#24 = ORIENTED_EDGE('',*,*,#33,.F.);
#30 = TOROIDAL_SURFACE('',#40,{r:?},{m:?});
#31 = EDGE_CURVE('',#51,#52,#61,.T.);
#32 = EDGE_CURVE('',#52,#52,#62,.T.);
#33 = EDGE_CURVE('',#51,#51,#63,.T.);
#51 = VERTEX_POINT('',#71);
#52 = VERTEX_POINT('',#72);
#61 = CIRCLE('',#40,{outer:?});
#62 = CIRCLE('',#81,{m:?});
#63 = CIRCLE('',#85,{m:?});
#71 = CARTESIAN_POINT('',({outer:?},0.,0.));
#72 = CARTESIAN_POINT('',({:?},{:?},0.));
#81 = AXIS2_PLACEMENT_3D('',#82,#83,#84);
#82 = CARTESIAN_POINT('',({:?},{:?},0.));
#83 = DIRECTION('',({sin:?},{:?},0.));
#84 = DIRECTION('',({cos:?},{sin:?},0.));
#85 = AXIS2_PLACEMENT_3D('',#86,#87,#43);
#86 = CARTESIAN_POINT('',({r:?},0.,0.));
#87 = DIRECTION('',(0.,-1.,0.));",
            outer * cos,
            outer * sin,
            r * cos,
            r * sin,
            -cos
        ));
        let (mesh, missing) = read_native(source.as_bytes(), &|_| false).unwrap().unwrap();
        for (found, whole) in mesh.size().into_iter().zip([outer, outer, m]) {
            assert!((found / (2.0 * whole) as f32 - 1.0).abs() < 0.01, "{found}");
        }
        let (area, whole) = (area(&mesh), TAU * m * (TAU * r - gap));
        assert!((area / whole as f32 - 1.0).abs() < 0.02, "{area} {whole}");
        assert_eq!(missing, Missing::default());
    }
}

#[test]
fn slit_rings_keep_their_area() {
    for width in [0.1, 0.3] {
        let (r, q) = (50.0f64, 50.0 + width);
        // The slit is 0.1 wide.
        let [a, b] = [r, q].map(|r| (r * r - 0.01).sqrt());
        let source = sheet(&format!(
            "#18 = ADVANCED_FACE('',(#19),#30,.T.);
#19 = FACE_OUTER_BOUND('',#20,.T.);
#20 = EDGE_LOOP('',(#21,#22,#23,#24));
#21 = ORIENTED_EDGE('',*,*,#31,.T.);
#22 = ORIENTED_EDGE('',*,*,#32,.T.);
#23 = ORIENTED_EDGE('',*,*,#33,.F.);
#24 = ORIENTED_EDGE('',*,*,#34,.F.);
#30 = PLANE('',#40);
#31 = EDGE_CURVE('',#51,#52,#61,.T.);
#32 = EDGE_CURVE('',#52,#53,#62,.T.);
#33 = EDGE_CURVE('',#54,#53,#63,.T.);
#34 = EDGE_CURVE('',#51,#54,#64,.T.);
#44 = VECTOR('',#43,1.);
#45 = DIRECTION('',(-1.,0.,0.));
#46 = VECTOR('',#45,1.);
#51 = VERTEX_POINT('',#71);
#52 = VERTEX_POINT('',#72);
#53 = VERTEX_POINT('',#73);
#54 = VERTEX_POINT('',#74);
#61 = CIRCLE('',#40,{q:?});
#62 = LINE('',#72,#46);
#63 = CIRCLE('',#40,{r:?});
#64 = LINE('',#71,#46);
#71 = CARTESIAN_POINT('',({b:?},0.1,0.));
#72 = CARTESIAN_POINT('',({q:?},0.,0.));
#73 = CARTESIAN_POINT('',({r:?},0.,0.));
#74 = CARTESIAN_POINT('',({a:?},0.1,0.));"
        ));
        let (mesh, missing) = read_native(source.as_bytes(), &|_| false).unwrap().unwrap();
        let (found, area) = (mesh.size(), area(&mesh));
        assert!(found[0] > 99.0 && found[1] > 99.0, "{found:?}");
        let whole = std::f64::consts::PI * (q * q - r * r) - 0.1 * width;
        assert!((area / whole as f32 - 1.0).abs() < 0.03, "{area} {whole}");
        assert_eq!(missing, Missing::default());
    }
}

/// Both readers tessellate them without a panic, which the browser could not catch.
#[test]
fn huge_circles_and_surfaces_are_tessellated() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static PANICS: AtomicUsize = AtomicUsize::new(0);
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        PANICS.fetch_add(1, Ordering::SeqCst);
        hook(info);
    }));
    let fillet = 2200.0 + std::f32::consts::PI * 20.0;
    for r in RADII {
        // The bulge of the faces and edges across.
        let bulge = 400.0 / r as f32;
        for (source, expected) in [
            (with_arc(r), 2200.0),
            (with_fillet(r), fillet),
            (with_cylinder(r), 2200.0),
            (with_cone(r), 2200.0 + 200.0 * std::f32::consts::SQRT_2),
            (with_sphere(r), 2400.0),
        ] {
            assert_ne!(source, CUBOID);
            let native = read_native(source.as_bytes(), &|_| false).unwrap().unwrap();
            let mut read = vec![native];
            // The cadmpeg reader takes an arc of 1e-9 radians for a circle, and the sphere has one.
            if r < 1e10 {
                read.push(legacy::read(source.as_bytes(), &|_| false, &ImportOptions::default()).unwrap());
            }
            for (mesh, missing) in read {
                let area = area(&mesh);
                assert!((area - expected).abs() < 1.0, "{r}: {area} != {expected}");
                for (found, expected) in mesh.size().into_iter().zip([10., 20., 30.]) {
                    assert!((found - expected).abs() < 0.05 + bulge, "{r}: {found}");
                }
                assert_eq!(missing, Missing::default(), "{r}");
            }
        }
    }
    assert_eq!(PANICS.load(Ordering::SeqCst), 0);
}

/// A whole torus of the radii 20 and 5: one vertex and two closed edges, which tell its size.
fn ring() -> String {
    let prefix = CUBOID.split("#16 = MANIFOLD_SOLID_BREP").next().unwrap();
    format!(
        "{prefix}#16 = MANIFOLD_SOLID_BREP('',#17);
#17 = CLOSED_SHELL('',(#18));
#18 = ADVANCED_FACE('',(#19),#30,.T.);
#19 = FACE_OUTER_BOUND('',#20,.T.);
#20 = EDGE_LOOP('',(#21,#22,#23,#24));
#21 = ORIENTED_EDGE('',*,*,#31,.T.);
#22 = ORIENTED_EDGE('',*,*,#32,.T.);
#23 = ORIENTED_EDGE('',*,*,#31,.F.);
#24 = ORIENTED_EDGE('',*,*,#32,.F.);
#30 = TOROIDAL_SURFACE('',#40,20.,5.);
#31 = EDGE_CURVE('',#51,#51,#61,.T.);
#32 = EDGE_CURVE('',#51,#51,#62,.T.);
#40 = AXIS2_PLACEMENT_3D('',#41,#42,#43);
#41 = CARTESIAN_POINT('',(0.,0.,0.));
#42 = DIRECTION('',(0.,0.,1.));
#43 = DIRECTION('',(1.,0.,0.));
#46 = DIRECTION('',(0.,-1.,0.));
#51 = VERTEX_POINT('',#71);
#61 = CIRCLE('',#40,25.);
#62 = CIRCLE('',#85,5.);
#71 = CARTESIAN_POINT('',(25.,0.,0.));
#85 = AXIS2_PLACEMENT_3D('',#86,#46,#43);
#86 = CARTESIAN_POINT('',(20.,0.,0.));
ENDSEC;
END-ISO-10303-21;
"
    )
}

#[test]
fn a_whole_torus_stays_one_in_the_cadmpeg_reader() {
    let (mesh, missing) = legacy::read(ring().as_bytes(), &|_| false, &ImportOptions::default()).unwrap();
    size(&mesh, [50., 50., 10.]);
    assert_eq!(missing, Missing::default());
}

/// The second body as a further shell of the first, which `body` gives.
fn with_second_shell(body: &str) -> String {
    with_second_body()
        .replace("#16 = MANIFOLD_SOLID_BREP('', #17);", body)
        .replace("#2016 = MANIFOLD_SOLID_BREP('', #2017);", "")
        .replace("(#16, #2016)", "(#16)")
}

const VOID: &str = "#16 = BREP_WITH_VOIDS('', #17, (#989));
#989 = ORIENTED_CLOSED_SHELL('',*,#2017,.F.);";
const SHEETS: &str = "#16 = SHELL_BASED_SURFACE_MODEL('', (#17, #2017));";

#[test]
fn the_faces_of_every_shell_are_counted() {
    for source in [VOID, SHEETS].map(with_second_shell) {
        let (mesh, missing) = read_native(source.as_bytes(), &|_| false).unwrap().unwrap();
        assert_eq!(mesh.triangles.len(), 22);
        assert_eq!(missing, one("OFFSET_SURFACE"));
    }
    let source = with_second_shell(SHEETS);
    let (mesh, missing) = legacy::read(source.as_bytes(), &|_| false, &ImportOptions::default()).unwrap();
    assert_eq!((mesh.triangles.len(), missing.faces), (12, 6));
    let whole = source.replace("#990, .T.);", "#2080, .T.);");
    let (mesh, missing) = legacy::read(whole.as_bytes(), &|_| false, &ImportOptions::default()).unwrap();
    assert_eq!((mesh.triangles.len(), missing.faces), (24, 0));
}

/// The void runs against the cuboid: their volumes cancel out.
#[test]
fn a_shell_against_its_orientation_is_turned() {
    let source = with_second_shell(VOID).replace("#990, .T.);", "#2080, .T.);");
    let volume = |source: &str| {
        let mesh = read(source.as_bytes(), &|_| false, &ImportOptions::default()).unwrap().0;
        let part = |t: &[u32; 3]| {
            let [a, b, c] = t.map(|i| mesh.vertices[i as usize]);
            let x = b[1] * c[2] - b[2] * c[1];
            let y = b[2] * c[0] - b[0] * c[2];
            let z = b[0] * c[1] - b[1] * c[0];
            (a[0] * x + a[1] * y + a[2] * z) / 6.0
        };
        mesh.triangles.iter().map(part).sum::<f32>()
    };
    assert!((volume(CUBOID) - 6000.0).abs() < 1.0);
    assert!(volume(&source).abs() < 1.0);
}
