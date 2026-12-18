use super::*;

const CUBOID: &str = include_str!("../../cuboid_mm.step");

fn styled_cube(extra: &str) -> Mesh3d {
    let data = format!(
        r#"
#9000 = STYLED_ITEM('',(#9001),#18);
#9001 = PRESENTATION_STYLE_ASSIGNMENT((#9002));
#9002 = SURFACE_STYLE_USAGE(.BOTH.,#9003);
#9003 = SURFACE_SIDE_STYLE('',(#9004));
#9004 = SURFACE_STYLE_FILL_AREA(#9005);
#9005 = FILL_AREA_STYLE('',(#9006));
#9006 = FILL_AREA_STYLE_COLOUR('',#9007);
#9007 = COLOUR_RGB('',1.,0.,0.);
{extra}
"#
    );
    let at = CUBOID.rfind("ENDSEC;").unwrap();
    let file = format!("{}{}{}", &CUBOID[..at], data, &CUBOID[at..]);
    super::super::read(file.as_bytes(), &|_| false, &ImportOptions::default()).unwrap().0
}

#[test]
fn face_style_stays_on_its_triangles() {
    let mesh = styled_cube("");
    assert_eq!(mesh.colors.len(), mesh.triangles.len());
    let mut red = 0;
    for (triangle, color) in mesh.triangles.iter().zip(&mesh.colors) {
        if *color == [255, 0, 0] {
            red += 1;
            assert!(triangle
                .iter()
                .all(|&i| mesh.vertices[i as usize][2].abs() < 0.001));
        }
    }
    assert_eq!(red, 2, "only the bottom face is red");
}

#[test]
fn face_color_overrides_body_color() {
    let mesh = styled_cube("#9010 = COLOUR_RGB('',0.,0.,1.);\n#9011 = FILL_AREA_STYLE_COLOUR('',#9010);\n#9012 = STYLED_ITEM('',(#9011),#16);");
    assert_eq!(mesh.colors.iter().filter(|&&c| c == [255, 0, 0]).count(), 2);
    assert_eq!(
        mesh.colors.iter().filter(|&&c| c == [0, 0, 255]).count(),
        10
    );
}

#[test]
fn overriding_style_takes_precedence() {
    let mesh = styled_cube("#9010 = COLOUR_RGB('',0.,1.,0.);\n#9011 = FILL_AREA_STYLE_COLOUR('',#9010);\n#9012 = OVER_RIDING_STYLED_ITEM('',(#9011),#18,#9000);");
    assert!(!mesh.colors.contains(&[255, 0, 0]));
    assert_eq!(mesh.colors.iter().filter(|&&c| c == [0, 255, 0]).count(), 2);
}

#[test]
fn invalid_rgb_and_cyclic_styles_are_ignored() {
    let mesh = styled_cube("#9010 = COLOUR_RGB('',2.,0.,0.);\n#9011 = FILL_AREA_STYLE_COLOUR('',#9010);\n#9012 = STYLED_ITEM('',(#9011),#25);\n#9013 = PRESENTATION_STYLE_ASSIGNMENT((#9013));\n#9014 = STYLED_ITEM('',(#9013),#32);");
    assert_eq!(mesh.triangles.len(), 12);
    assert_eq!(mesh.colors.iter().filter(|&&c| c == [255, 0, 0]).count(), 2);
}

#[test]
fn part_database_round_trip_retains_surface_colors() {
    use openecraft_parts::{Part, PartsDb};
    let mesh = styled_cube("");
    let expected = mesh.colors.clone();
    let db = PartsDb {
        parts: vec![Part {
            number: "TEST.COLORED".into(),
            model_3d: Some(mesh.into()),
            ..Default::default()
        }],
    };
    let loaded = PartsDb::from_json(&db.to_json()).unwrap();
    assert_eq!(loaded.parts[0].model_3d.as_ref().unwrap().colors, expected);
}

#[test]
fn predefined_colours_are_read() {
    let mesh = styled_cube("#9010 = DRAUGHTING_PRE_DEFINED_COLOUR('blue');\n#9011 = FILL_AREA_STYLE_COLOUR('',#9010);\n#9012 = STYLED_ITEM('',(#9011),#25);");
    assert_eq!(mesh.colors.iter().filter(|&&c| c == [0, 0, 255]).count(), 2);
}
