use super::*;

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
        &read(source.as_bytes(), &|_| false).unwrap(),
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
    let mesh = read(source.as_bytes(), &|_| false).unwrap();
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
        &read(source.as_bytes(), &|_| false).unwrap(),
        [254., 508., 762.],
    );
}

#[test]
fn missing_face_is_not_silently_dropped() {
    let source = CUBOID.replace("#18 = ADVANCED_FACE('', (#19), #80, .T.);", "");
    assert_ne!(source, CUBOID);
    assert!(read_native(source.as_bytes(), &|_| false).is_err());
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
    let mesh = read(&std::fs::read(path).unwrap(), &|_| false).unwrap();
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
        &read(source.as_bytes(), &|_| false).unwrap(),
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
    let mesh = read_native(source.as_bytes(), &|_| false).unwrap().unwrap();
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
        &read(source.as_bytes(), &|_| false).unwrap(),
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
fn a_few_faces_on_refused_surfaces_are_left_out() {
    // 1 face of 10 is lost: the shell is read without it.
    // The colour of the face after it stays on that face and its 4 copies.
    let source = with_degenerate_torus(4).replace(
        "#17 = CLOSED_SHELL",
        "#991 = COLOUR_RGB('',1.,0.,0.);\n#992 = FILL_AREA_STYLE_COLOUR('',#991);\n#993 = FILL_AREA_STYLE('',(#992));\n#994 = SURFACE_STYLE_FILL_AREA(#993);\n#995 = SURFACE_SIDE_STYLE('',(#994));\n#996 = SURFACE_STYLE_USAGE(.BOTH.,#995);\n#997 = PRESENTATION_STYLE_ASSIGNMENT((#996));\n#998 = STYLED_ITEM('',(#997),#25);\n#17 = CLOSED_SHELL",
    );
    assert!(source.contains("DEGENERATE_TOROIDAL_SURFACE"));
    let mesh = read_native(source.as_bytes(), &|_| false).unwrap().unwrap();
    size(&mesh, [10., 20., 30.]);
    assert_eq!(
        mesh.colors.iter().filter(|&&c| c == [255, 0, 0]).count(),
        10
    );
    // 1 face of 6 is lost: refused, and read by the existing reader.
    assert!(read_native(with_degenerate_torus(0).as_bytes(), &|_| false)
        .unwrap_err()
        .contains("1 faces lost of 6"));
}
