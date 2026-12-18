use super::*;

/// Parameter ranges of circular edges from their vertices: a unit circle about z with
/// vertices at 0°, 90° and 180°.
#[test]
fn arcs_get_their_range_from_their_vertices() {
    use cadmpeg_ir::geometry::Curve;
    use cadmpeg_ir::ids::{CurveId, EdgeId, PointId, VertexId};
    use cadmpeg_ir::topology::{Edge, Point, Vertex};
    use std::f64::consts::{FRAC_PI_2, PI, TAU};
    let mut ir = CadIr::empty(Default::default());
    for (k, (x, y)) in [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)].into_iter().enumerate() {
        ir.model.points.push(Point { id: PointId(format!("p{k}")), position: IrPoint::new(x, y, 0.0), source_object: None });
        ir.model.vertices.push(Vertex { id: VertexId(format!("v{k}")), point: PointId(format!("p{k}")), tolerance: None });
    }
    ir.model.curves.push(Curve {
        id: CurveId("c".into()),
        geometry: CurveGeometry::Circle { center: IrPoint::new(0.0, 0.0, 0.0), axis: IrVector::new(0.0, 0.0, 2.0), ref_direction: IrVector::new(3.0, 0.0, 0.0), radius: 1.0 },
        source_object: None,
    });
    let edges = [(0, 1), (1, 0), (2, 2), (1, 2)];
    for (k, (start, end)) in edges.into_iter().enumerate() {
        let id = EdgeId(format!("e{k}"));
        ir.model.edges.push(Edge { id, curve: Some(CurveId("c".into())), start: VertexId(format!("v{start}")), end: VertexId(format!("v{end}")), param_range: None, tolerance: None });
    }
    fill_arc_ranges(&mut ir);
    let ranges: Vec<[f64; 2]> = ir.model.edges.iter().map(|e| e.param_range.unwrap()).collect();
    // Counter-clockwise from start to end; a closed edge once round.
    for (got, want) in ranges.iter().zip([[0.0, FRAC_PI_2], [FRAC_PI_2, TAU], [PI, PI + TAU], [FRAC_PI_2, PI]]) {
        assert!((got[0] - want[0]).abs() < 1e-9 && (got[1] - want[1]).abs() < 1e-9, "{got:?} != {want:?}");
    }
}

#[test]
fn placements_written_from_the_assembly_to_the_part_are_found() {
    use super::super::tests::turned_assembly;
    // As SolidWorks writes them: the transformation from the placement in the assembly
    // to the origin of the part (`import::tests`).
    let mut file = turned_assembly()
        .replacen("#10 = SHAPE_REPRESENTATION('', (#16), #11);", "#10 = SHAPE_REPRESENTATION('', (#16,#980), #11);\n#980 = AXIS2_PLACEMENT_3D('',#1006,#1007,#1008);", 1)
        .replace("REPRESENTATION_RELATIONSHIP('','',#10,#1004)", "REPRESENTATION_RELATIONSHIP('','',#1004,#10)");
    for placement in [1101, 1111] {
        file = file.replacen(&format!("ITEM_DEFINED_TRANSFORMATION('','',#1009,#{placement});"), &format!("ITEM_DEFINED_TRANSFORMATION('','',#{placement},#980);"), 1);
    }
    assert_eq!(reversed_placements(&entities(&file)), HashSet::from([1102, 1112]));
    assert!(reversed_placements(&entities(&turned_assembly())).is_empty());
    assert_size(&read(file.as_bytes(), &|_| false, &ImportOptions::default()).unwrap().0, [50.0, 20.0, 30.0]);
}

#[test]
fn products_linked_through_a_further_representation_are_found() {
    use super::super::tests::{assembly_file, CUBOID_MM};
    // As CADENAS and CATIA write them (`import::tests`).
    let indirect = CUBOID_MM.replacen(
        "#10 = SHAPE_REPRESENTATION('', (#16), #11);",
        "#10 = SHAPE_REPRESENTATION('', (#990), #11);\n#990 = AXIS2_PLACEMENT_3D('',#993,#994,#995);\n#993 = CARTESIAN_POINT('',(0.,0.,0.));\n#994 = DIRECTION('',(0.,0.,1.));\n#995 = DIRECTION('',(1.,0.,0.));\n#991 = ADVANCED_BREP_SHAPE_REPRESENTATION('',(#16),#11);\n#992 = SHAPE_REPRESENTATION_RELATIONSHIP('','',#10,#991);",
        1,
    );
    assert_ne!(indirect, CUBOID_MM);
    assert_eq!(representation_links(&entities(&indirect)).get(&7), Some(&vec![990, 16]));
    assert_size(&read(assembly_file(&indirect, &[0.0, 50.0]).as_bytes(), &|_| false, &ImportOptions::default()).unwrap().0, [60.0, 20.0, 30.0]);
}

fn assert_size(mesh: &Mesh3d, expected: [f32; 3]) {
    for (actual, expected) in mesh.size().into_iter().zip(expected) {
        assert!((actual - expected).abs() < 0.05, "{:?}", mesh.size());
    }
}
