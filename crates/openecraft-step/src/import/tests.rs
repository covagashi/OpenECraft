use super::*;

/// A cuboid of 10 × 20 × 30 mm from the origin, written by monstertruck.
pub(super) const CUBOID_MM: &str = include_str!("cuboid_mm.step");
/// The same cuboid in metres (`SI_UNIT($,.METRE.)`).
const CUBOID_M: &str = include_str!("cuboid_m.step");

fn assert_size(mesh: &Mesh3d, expected: [f32; 3]) {
    let size = mesh.size();
    for k in 0..3 {
        assert!((size[k] - expected[k]).abs() < 0.01, "size {size:?}, expected {expected:?}");
    }
}

#[test]
fn single_solid_in_millimetres() {
    let mesh = parse_step(CUBOID_MM.as_bytes()).unwrap();
    assert_size(&mesh, [10.0, 20.0, 30.0]);
    assert!(mesh.triangles.len() >= 12, "six faces, at least two triangles each");
    // Moved to the origin like every imported model.
    assert_eq!(mesh.bounds().0, [0.0, 0.0, 0.0]);
}

#[test]
fn lengths_are_converted_to_millimetres() {
    assert_size(&parse_step(CUBOID_M.as_bytes()).unwrap(), [10.0, 20.0, 30.0]);
}

/// The cuboid file plus a top product that uses its part (`#5`, shape
/// representation `#10`) once per offset: the AP214 assembly structure with
/// `NEXT_ASSEMBLY_USAGE_OCCURRENCE` and `ITEM_DEFINED_TRANSFORMATION`.
pub(super) fn assembly_file(part: &str, offsets: &[f64]) -> String {
    let mut entities = vec![
        "#1000 = PRODUCT('top','top','',(#8));".to_string(),
        "#1001 = PRODUCT_DEFINITION_FORMATION('','',#1000);".into(),
        "#1002 = PRODUCT_DEFINITION('design','',#1001,#9);".into(),
        "#1003 = PRODUCT_DEFINITION_SHAPE('','',#1002);".into(),
        "#1006 = CARTESIAN_POINT('',(0.,0.,0.));".into(),
        "#1007 = DIRECTION('',(0.,0.,1.));".into(),
        "#1008 = DIRECTION('',(1.,0.,0.));".into(),
        "#1009 = AXIS2_PLACEMENT_3D('',#1006,#1007,#1008);".into(),
    ];
    let mut placements = Vec::new();
    for (i, x) in offsets.iter().enumerate() {
        let n = 1100 + 10 * i;
        placements.push(format!("#{}", n + 1));
        entities.extend([
            format!("#{n} = CARTESIAN_POINT('',({x:.1},0.,0.));"),
            format!("#{} = AXIS2_PLACEMENT_3D('',#{n},#1007,#1008);", n + 1),
            format!("#{} = NEXT_ASSEMBLY_USAGE_OCCURRENCE('{i}','block','',#1002,#5,$);", n + 2),
            format!("#{} = PRODUCT_DEFINITION_SHAPE('','',#{});", n + 3, n + 2),
            format!("#{} = ITEM_DEFINED_TRANSFORMATION('','',#1009,#{});", n + 4, n + 1),
            format!(
                "#{} = ( REPRESENTATION_RELATIONSHIP('','',#10,#1004) REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION(#{}) SHAPE_REPRESENTATION_RELATIONSHIP() );",
                n + 5,
                n + 4
            ),
            format!("#{} = CONTEXT_DEPENDENT_SHAPE_REPRESENTATION(#{},#{});", n + 6, n + 5, n + 3),
        ]);
    }
    entities.push(format!("#1004 = SHAPE_REPRESENTATION('top',(#1009,{}),#11);", placements.join(",")));
    entities.push("#1005 = SHAPE_DEFINITION_REPRESENTATION(#1003,#1004);".into());
    let end = part.rfind("ENDSEC;").unwrap();
    format!("{}{}\n{}", &part[..end], entities.join("\n"), &part[end..])
}

#[test]
fn assemblies_place_their_parts() {
    // One part used twice, 50 mm apart.
    let mesh = parse_step(assembly_file(CUBOID_MM, &[0.0, 50.0]).as_bytes()).unwrap();
    assert_size(&mesh, [60.0, 20.0, 30.0]);
    // Used once: only the part.
    assert_size(&parse_step(assembly_file(CUBOID_MM, &[50.0]).as_bytes()).unwrap(), [10.0, 20.0, 30.0]);
}

/// The second use of the part turned a quarter about z (its x along y) and moved 50 mm
/// along x: the part of 10 × 20 from the origin then lies at x 30 … 50 and y 0 … 10.
pub(super) fn turned_assembly() -> String {
    assembly_file(CUBOID_MM, &[0.0, 50.0]).replacen("#1111 = AXIS2_PLACEMENT_3D('',#1110,#1007,#1008);", "#1111 = AXIS2_PLACEMENT_3D('',#1110,#1007,#1012);\n#1012 = DIRECTION('',(0.,1.,0.));", 1)
}

#[test]
fn turned_parts_are_placed() {
    assert_size(&parse_step(turned_assembly().as_bytes()).unwrap(), [50.0, 20.0, 30.0]);
}

#[test]
fn placements_written_from_the_assembly_to_the_part_are_read() {
    // As SolidWorks writes them: the assembly's representation first, and the
    // transformation from the placement in the assembly to the origin of the part,
    // an item of the part's representation.
    let mut file = turned_assembly()
        .replacen("#10 = SHAPE_REPRESENTATION('', (#16), #11);", "#10 = SHAPE_REPRESENTATION('', (#16,#980), #11);\n#980 = AXIS2_PLACEMENT_3D('',#1006,#1007,#1008);", 1)
        .replace("REPRESENTATION_RELATIONSHIP('','',#10,#1004)", "REPRESENTATION_RELATIONSHIP('','',#1004,#10)");
    for placement in [1101, 1111] {
        file = file.replacen(&format!("ITEM_DEFINED_TRANSFORMATION('','',#1009,#{placement});"), &format!("ITEM_DEFINED_TRANSFORMATION('','',#{placement},#980);"), 1);
    }
    assert!(file.contains("#980);") && !file.contains("'',#1009,#11"), "{file}");
    // Read the other way round the second part would lie along y.
    assert_size(&parse_step(file.as_bytes()).unwrap(), [50.0, 20.0, 30.0]);
}

/// A STEP assembly of the issue 280 (SolidWorks, 12 uses of 10 parts: a PLC of
/// 150 × 110 × 88 mm); the file is not part of the repository
/// (`OPENECRAFT_SOLIDWORKS_STEP=<path to CP1H_X40DT_D.step>`).
#[test]
fn solidworks_assembly_has_the_size_of_its_device() {
    let Ok(path) = std::env::var("OPENECRAFT_SOLIDWORKS_STEP") else { return };
    assert_size(&parse_step(&std::fs::read(path).unwrap()).unwrap(), [150.0, 110.0, 88.0]);
}

#[test]
fn skipped_products_are_left_out() {
    // The second use is a keep-out body.
    let file = assembly_file(CUBOID_MM, &[0.0, 50.0]).replacen("('1','block'", "('1','Restricted placing area'", 1);
    let skip = |name: &str| name.starts_with("Restricted");
    assert_size(&parse_step_without(file.as_bytes(), &skip).unwrap(), [10.0, 20.0, 30.0]);
    assert_size(&parse_step(file.as_bytes()).unwrap(), [60.0, 20.0, 30.0]);
    // Skipping the assembly leaves out everything below it.
    assert!(parse_step_without(file.as_bytes(), &|name| name == "top").map_or(true, |m| m.triangles.is_empty()));
}

/// The STEP model of a Rittal configurator package without its restricted areas; the
/// file is not part of the repository (`OPENECRAFT_RITTAL_STEP=<path to 3D_Step.stp>`).
#[test]
fn rittal_step_without_restricted_areas() {
    let Ok(path) = std::env::var("OPENECRAFT_RITTAL_STEP") else { return };
    let bytes = std::fs::read(path).unwrap();
    let mesh = parse_step_without(&bytes, &|name| name.contains("Restricted")).unwrap();
    let all = parse_step(&bytes).unwrap();
    eprintln!("without restricted areas: {} triangles {:?}, all: {} triangles {:?}", mesh.triangles.len(), mesh.size(), all.triangles.len(), all.size());
    assert!(mesh.triangles.len() < all.triangles.len());
}

#[test]
fn files_without_geometry_are_refused() {
    assert!(parse_step(b"not a step file").is_err());
    let empty = "ISO-10303-21;\nHEADER;\nENDSEC;\nDATA;\nENDSEC;\nEND-ISO-10303-21;\n";
    assert!(parse_step(empty.as_bytes()).is_err());
}

#[test]
fn products_linked_through_a_further_representation_are_placed() {
    // As CADENAS and CATIA write them: the product's shape representation holds only a
    // placement and is related to the one with the solid.
    let indirect = CUBOID_MM.replacen(
        "#10 = SHAPE_REPRESENTATION('', (#16), #11);",
        "#10 = SHAPE_REPRESENTATION('', (#990), #11);\n#990 = AXIS2_PLACEMENT_3D('',#993,#994,#995);\n#993 = CARTESIAN_POINT('',(0.,0.,0.));\n#994 = DIRECTION('',(0.,0.,1.));\n#995 = DIRECTION('',(1.,0.,0.));\n#991 = ADVANCED_BREP_SHAPE_REPRESENTATION('',(#16),#11);\n#992 = SHAPE_REPRESENTATION_RELATIONSHIP('','',#10,#991);",
        1,
    );
    assert_ne!(indirect, CUBOID_MM);
    assert_size(&parse_step(assembly_file(&indirect, &[0.0, 50.0]).as_bytes()).unwrap(), [60.0, 20.0, 30.0]);
}

/// Rittal's CAD models of seven enclosures (STEP AP214, low detail level, from
/// rittal.com; `OPENECRAFT_RITTAL_STEP_DIR` with a folder per part, `RIT.8806000/8806.000(2).stp`),
/// which link their parts and solids through a further representation: assembled as the
/// files place their parts, each has the size of its enclosure (hinges, handle and roof
/// a few millimetres more).
#[test]
#[ignore = "requires OPENECRAFT_RITTAL_STEP_DIR with Rittal's STEP models"]
fn rittal_models_have_the_size_of_their_enclosure() {
    let dir = std::env::var("OPENECRAFT_RITTAL_STEP_DIR").unwrap();
    let enclosures = [
        ("RIT.8606000", [600.0, 2000.0, 600.0]),
        ("RIT.8806000", [800.0, 2000.0, 600.0]),
        ("RIT.8805000", [800.0, 2000.0, 500.0]),
        ("RIT.8806500", [800.0, 2000.0, 600.0]),
        ("RIT.1050000", [500.0, 500.0, 210.0]),
        ("RIT.1060000", [600.0, 600.0, 210.0]),
        ("RIT.1502000", [200.0, 200.0, 120.0]),
    ];
    for (part, expected) in enclosures {
        // The enclosure, not its mounting plate (`CAD_MPL_…`) or gland plate (`CAD_FPL_…`).
        let file = std::fs::read_dir(std::path::Path::new(&dir).join(part))
            .unwrap()
            .map(|e| e.unwrap().path())
            .find(|f| f.extension().is_some_and(|e| e == "stp") && !f.file_name().unwrap().to_string_lossy().starts_with("CAD_"))
            .unwrap();
        let size = parse_step(&std::fs::read(&file).unwrap()).unwrap().size();
        for k in 0..3 {
            assert!(size[k] > expected[k] - 5.0 && size[k] < expected[k] + 25.0, "{part}: {size:?}, expected {expected:?}");
        }
        // The model of its mounting plate gives the size of the plate.
        let plate = std::path::Path::new(&dir).join(part).join(format!("CAD_MPL_{}.{}.stp", &part[4..8], &part[8..]));
        if let Ok(bytes) = std::fs::read(&plate) {
            let mut p = openecraft_parts::Part { width: expected[0], height: expected[1], depth: expected[2], ..Default::default() };
            let [w, h] = openecraft_parts::set_mounting_plate(&mut p, parse_step(&bytes).unwrap().size()).unwrap();
            assert!(w > expected[0] - 150.0 && h > expected[1] - 150.0, "{part}: plate {w} x {h}");
        }
    }
}

#[test]
fn assembly_placements_in_metres_are_converted_to_mm() {
    let source = assembly_file(CUBOID_M, &[0.0, 0.1]);
    assert_size(&parse_step(source.as_bytes()).unwrap(), [110., 20., 30.]);
}

#[test]
fn cyclic_assembly_is_refused_even_beside_a_valid_root() {
    let source = assembly_file(CUBOID_MM, &[0.0]).replace(
        "#1005 = SHAPE_DEFINITION_REPRESENTATION(#1003,#1004);",
        "#1005 = SHAPE_DEFINITION_REPRESENTATION(#1003,#1004);\n#1200 = NEXT_ASSEMBLY_USAGE_OCCURRENCE('cycle','cycle','',#5,#5,$);",
    );
    // The native reader refuses it; the file then goes to the cadmpeg reader, as before.
    let error = native::read_native(source.as_bytes(), &|_| false).err().unwrap();
    assert!(error.contains("cyclic STEP assembly"), "{error}");
}

#[test]
fn the_import_settings_change_what_a_step_file_gives() {
    use openecraft_parts::import3d::{Bodies, ModelUnit, UpAxis};
    let with = |text: &str, options: ImportOptions| parse_step_with(text.as_bytes(), &|_| false, &options).unwrap();
    // A file without a length unit is read in the unit of the settings; one with a unit
    // keeps it.
    let unitless = CUBOID_MM.replacen("( LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.) )", "( NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.) )", 1);
    assert_ne!(unitless, CUBOID_MM);
    let inch = ImportOptions { unit: ModelUnit::Inch, ..Default::default() };
    assert_size(&with(&unitless, ImportOptions::default()), [10.0, 20.0, 30.0]);
    assert_size(&with(&unitless, inch), [254.0, 508.0, 762.0]);
    assert_size(&with(CUBOID_MM, inch), [10.0, 20.0, 30.0]);
    // Only the largest body of two equal ones: the first.
    let two = assembly_file(CUBOID_MM, &[0.0, 50.0]);
    assert_size(&with(&two, ImportOptions::default()), [60.0, 20.0, 30.0]);
    assert_size(&with(&two, ImportOptions { bodies: Bodies::Largest, ..Default::default() }), [10.0, 20.0, 30.0]);
    // A file with Y up stands on Z.
    assert_size(&with(CUBOID_MM, ImportOptions { up: UpAxis::Y, ..Default::default() }), [10.0, 30.0, 20.0]);
}

#[test]
fn the_import_settings_of_the_user_are_read_by_parse_step() {
    use openecraft_core::settings::{with_levels, Levels, IMPORT_UP_AXIS};
    let mut levels = Levels::default();
    levels.user.insert(IMPORT_UP_AXIS.to_string(), "x".to_string());
    let mesh = with_levels(levels, || parse_step(CUBOID_MM.as_bytes())).unwrap();
    assert_size(&mesh, [30.0, 20.0, 10.0]);
}

#[test]
fn a_finer_tessellation_still_falls_back_to_the_coarsest_step_of_the_normal_one() {
    use openecraft_parts::import3d::Tessellation;
    assert_eq!(tolerances(Tessellation::Normal.factor()), TOLERANCES);
    let fine = tolerances(Tessellation::Fine.factor());
    assert_eq!(fine[0], TOLERANCES[0] * Tessellation::Fine.factor(), "starts finer");
    assert_eq!(fine.last(), TOLERANCES.last(), "{fine:?}");
    assert!(fine.windows(2).all(|w| w[0] < w[1]), "coarser step by step: {fine:?}");
    let coarse = tolerances(Tessellation::Coarse.factor());
    assert_eq!(coarse, TOLERANCES.map(|t| t * Tessellation::Coarse.factor()));
}
