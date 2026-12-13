use super::*;

fn unit_box() -> Mesh3d {
    let mut m = Mesh3d::default();
    m.add_box([0.0, 0.0, 0.0], [10.0, 20.0, 30.0]);
    m
}

fn close(a: [f32; 3], b: [f32; 3]) -> bool {
    (0..3).all(|k| (a[k] - b[k]).abs() < 1e-4)
}

/// Every triangle of a closed box faces outwards (normal points away from the centre).
fn outward(m: &Mesh3d) -> bool {
    let (min, max) = m.bounds();
    let c = [(min[0] + max[0]) / 2.0, (min[1] + max[1]) / 2.0, (min[2] + max[2]) / 2.0];
    m.triangles.iter().all(|t| {
        let [a, b, d] = [m.vertices[t[0] as usize], m.vertices[t[1] as usize], m.vertices[t[2] as usize]];
        let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let v = [d[0] - a[0], d[1] - a[1], d[2] - a[2]];
        let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        let to_face = [a[0] - c[0], a[1] - c[1], a[2] - c[2]];
        n[0] * to_face[0] + n[1] * to_face[1] + n[2] * to_face[2] > 0.0
    })
}

#[test]
fn box_mesh_and_transforms() {
    let mut m = unit_box();
    assert_eq!((m.vertices.len(), m.triangles.len()), (8, 12));
    assert!(close(m.size(), [10.0, 20.0, 30.0]));
    assert!(outward(&m));
    m.rotate90(2); // around z: width and height swap
    assert!(close(m.size(), [20.0, 10.0, 30.0]));
    assert!(close(m.bounds().0, [0.0, 0.0, 0.0]));
    m.rotate90(0); // around x: height and depth swap
    assert!(close(m.size(), [20.0, 30.0, 10.0]));
    assert!(outward(&m));
    m.scale(2.0);
    assert!(close(m.size(), [40.0, 60.0, 20.0]));
}

fn ascii_stl(m: &Mesh3d) -> String {
    let mut s = String::from("solid test\n");
    for t in &m.triangles {
        s.push_str("  facet normal 0 0 0\n    outer loop\n");
        for &i in t {
            let v = m.vertices[i as usize];
            s.push_str(&format!("      vertex {} {} {}\n", v[0], v[1], v[2]));
        }
        s.push_str("    endloop\n  endfacet\n");
    }
    s.push_str("endsolid test\n");
    s
}

fn binary_stl(m: &Mesh3d) -> Vec<u8> {
    let mut b = vec![0u8; 80];
    b.extend((m.triangles.len() as u32).to_le_bytes());
    for t in &m.triangles {
        b.extend([0u8; 12]);
        for &i in t {
            for c in m.vertices[i as usize] {
                b.extend(c.to_le_bytes());
            }
        }
        b.extend([0u8; 2]);
    }
    b
}

#[test]
fn stl_ascii_and_binary() {
    let m = unit_box();
    for parsed in [parse_stl(ascii_stl(&m).as_bytes()).unwrap(), parse_stl(&binary_stl(&m)).unwrap()] {
        // Vertices of neighbouring triangles are merged again.
        assert_eq!((parsed.vertices.len(), parsed.triangles.len()), (8, 12));
        assert!(close(parsed.size(), [10.0, 20.0, 30.0]));
        assert!(outward(&parsed));
    }
    assert!(parse_stl(b"solid x\nendsolid x\n").is_err());
    let mut truncated = binary_stl(&m);
    truncated.truncate(200);
    assert!(parse_stl(&truncated).unwrap_err().contains("truncated"));
    assert!(parse_mesh("model.STL", ascii_stl(&m).as_bytes()).is_ok());
    assert!(parse_mesh("model.step", b"").is_err());
}

#[test]
fn obj_with_quads_and_negative_indices() {
    let obj = "# cube face\nv 0 0 0\nv 10 0 0\nv 10 10 0\nv 0 10 0\nvt 0 0\nf 1/1/1 2/1/1 3/1/1 4/1/1\nv 0 0 5\nf -1 1 2\n";
    let m = parse_obj(obj).unwrap();
    assert_eq!(m.triangles.len(), 3);
    assert!(close(m.size(), [10.0, 10.0, 5.0]));
    assert!(parse_obj("v 0 0 0\nf 1 2 3\n").unwrap_err().contains("out of range"));
    assert!(parse_obj("o nothing\n").is_err());
}

#[test]
fn svg_elements_units_and_paths() {
    let svg = r#"<?xml version="1.0"?>
<svg xmlns="http://www.w3.org/2000/svg" width="45mm" height="90mm" viewBox="0 0 450 900">
  <rect x="0" y="0" width="450" height="900" fill="none" stroke="black"/>
  <rect x="50" y="100" width="350" height="200" style="fill:#ccc"/>
  <line x1="0" y1="450" x2="450" y2="450"/>
  <circle cx="100" cy="50" r="20"/>
  <polygon points="10,10 40,10 40,40"/>
  <path d="M 10 800 l 100 0 v 50 h -100 z m 200 0 L 300 850"/>
  <text x="225" y="600" font-size="40">-K1</text>
</svg>"#;
    let m = parse_svg(svg).unwrap();
    assert_eq!((m.width, m.height), (45.0, 90.0));
    // viewBox units are scaled to millimetres (1/10)
    assert_eq!(m.prims[1], Prim2d::Rect { min: [5.0, 10.0], max: [40.0, 30.0], fill: true });
    assert_eq!(m.prims[0], Prim2d::Rect { min: [0.0, 0.0], max: [45.0, 90.0], fill: false });
    assert_eq!(m.prims[3], Prim2d::Circle { c: [10.0, 5.0], r: 2.0, fill: false });
    // Relative path commands and closing
    let closed = m.prims.iter().find_map(|p| match p {
        Prim2d::Polyline { pts, closed: true, .. } if pts.len() == 4 => Some(pts.clone()),
        _ => None,
    });
    assert_eq!(closed.unwrap(), vec![[1.0, 80.0], [11.0, 80.0], [11.0, 85.0], [1.0, 85.0]]);
    assert!(m.prims.iter().any(|p| matches!(p, Prim2d::Polyline { pts, closed: false, .. } if pts == &vec![[21.0, 80.0], [30.0, 85.0]])));
    assert!(m.prims.iter().any(|p| matches!(p, Prim2d::Text { text, size, .. } if text == "-K1" && (*size - 4.0).abs() < 1e-4)));
    // Without units one user unit is one millimetre
    let plain = parse_svg(r#"<svg viewBox="0 0 20 10"><line x1="0" y1="0" x2="20" y2="10"/></svg>"#).unwrap();
    assert_eq!((plain.width, plain.height), (20.0, 10.0));
    assert!(parse_svg("<html></html>").is_err());
    assert!(parse_svg("<svg width='10' height='10'></svg>").is_err());
}

#[test]
fn number_lists() {
    assert_eq!(numbers("10,20 -5-6 1e2 .5.5"), vec![10.0, 20.0, -5.0, -6.0, 100.0, 0.5, 0.5]);
}

fn close_2d(a: [f32; 2], b: [f32; 2]) -> bool {
    (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3
}

#[test]
fn svg_transforms_of_elements_and_groups_are_applied() {
    let svg = r#"<svg width="100mm" height="50mm" viewBox="0 0 1000 500">
 <g transform="translate(500,250)">
  <g transform="scale(2)"><line x1="-50" y1="-25" x2="50" y2="25"/></g>
  <rect x="-100" y="-50" width="200" height="100" transform="rotate(90)"/>
 </g>
 <circle cx="450" cy="200" r="50" transform="matrix(1,0,0,1,0,0)"/>
</svg>"#;
    let m = parse_svg(svg).unwrap();
    // On the page the line runs from 40 / 20 to 60 / 30 mm, the turned rectangle from
    // 45 / 15 to 55 / 35 and the circle from 40 / 15 to 50 / 25: the view is their extent.
    assert!((m.width - 20.0).abs() < 1e-3 && (m.height - 20.0).abs() < 1e-3, "{} x {}", m.width, m.height);
    let Prim2d::Line { a, b } = m.prims[0] else { panic!("{:?}", m.prims[0]) };
    assert!(close_2d(a, [0.0, 5.0]) && close_2d(b, [20.0, 15.0]), "{a:?} {b:?}");
    let Prim2d::Polyline { pts, closed: true, .. } = &m.prims[1] else { panic!("{:?}", m.prims[1]) };
    for (got, want) in pts.iter().zip([[15.0, 0.0], [15.0, 20.0], [5.0, 20.0], [5.0, 0.0]]) {
        assert!(close_2d(*got, want), "{pts:?}");
    }
    // The group of the line and the rectangle has ended.
    assert_eq!(m.prims[2], Prim2d::Circle { c: [5.0, 5.0], r: 5.0, fill: false });
    // A circle scaled unevenly is an ellipse.
    let oval = parse_svg(r#"<svg viewBox="0 0 40 20"><circle cx="10" cy="10" r="10" transform="scale(2 1)"/></svg>"#).unwrap();
    assert!(matches!(&oval.prims[0], Prim2d::Polyline { pts, closed: true, .. } if pts.len() == 24 && close_2d(pts[0], [40.0, 10.0])));
    assert!((oval.width - 40.0).abs() < 1e-3 && (oval.height - 20.0).abs() < 1e-3);
}

#[test]
fn svg_view_is_the_drawing_not_its_page() {
    // As FreeCAD's TechDraw writes a view: in the middle of a sheet, the faces white
    // without a stroke before the edges, paints and placement on the groups.
    let svg = r##"<svg width="297mm" height="210mm" viewBox="0 0 2970 2100">
 <defs><clipPath id="c"><rect x="0" y="0" width="2970" height="2100"/></clipPath></defs>
 <g fill="none" stroke="black">
  <g fill="#ffffff" stroke="none" transform="matrix(1,0,0,1,1485,1050)">
   <path d="M-750,-550 L750,-550 L750,550 L-750,550 Z"/>
  </g>
  <g fill="none" stroke="#000000" transform="matrix(1,0,0,1,1485,1050)">
   <path d="M-750,-550 L750,-550 L750,550 L-750,550 L-750,-550"/>
  </g>
  <rect x="1000" y="1000" width="100" height="100" style="stroke: none; fill: #FFF"/>
 </g>
</svg>"##;
    let m = parse_svg(svg).unwrap();
    assert_eq!((m.width, m.height), (150.0, 110.0));
    assert_eq!(m.prims, [Prim2d::Polyline { pts: vec![[0.0, 0.0], [150.0, 0.0], [150.0, 110.0], [0.0, 110.0], [0.0, 0.0]], closed: false, fill: false }]);
    // White with an outline is an outline; another fill stays one without a stroke.
    let fills = parse_svg(r##"<svg viewBox="0 0 10 10"><rect width="10" height="10" fill="#fff" stroke="black"/><g stroke="none" fill="red"><circle cx="5" cy="5" r="2"/></g></svg>"##).unwrap();
    assert_eq!(fills.prims, [Prim2d::Rect { min: [0.0, 0.0], max: [10.0, 10.0], fill: false }, Prim2d::Circle { c: [5.0, 5.0], r: 2.0, fill: true }]);
    // Fills not kept are outlines, also without a stroke.
    let outlined = parse_svg_with(r##"<svg viewBox="0 0 10 10"><rect width="10" height="10" fill="#eee" stroke="none"/><circle cx="5" cy="5" r="2" fill="black"/></svg>"##, |f| f == "black").unwrap();
    assert_eq!(outlined.prims, [Prim2d::Rect { min: [0.0, 0.0], max: [10.0, 10.0], fill: false }, Prim2d::Circle { c: [5.0, 5.0], r: 2.0, fill: true }]);
    // Nothing visible is no drawing.
    assert!(parse_svg(r#"<svg viewBox="0 0 10 10"><rect width="10" height="10" fill="none" stroke="none"/></svg>"#).is_err());
}

#[test]
fn svg_curves_are_drawn_with_short_lines() {
    let cubic = &path_polylines("M 0 0 C 0 10 10 10 10 0")[0].0;
    assert_eq!(cubic.len(), 1 + CURVE_STEPS);
    assert!(close_2d(cubic[CURVE_STEPS / 2], [5.0, 7.5]) && close_2d(cubic[CURVE_STEPS], [10.0, 0.0]), "{cubic:?}");
    // A smooth curve mirrors the control point before it: 10 / -10 here.
    let smooth = &path_polylines("M 0 0 c 0 10 10 10 10 0 s 10 -10 10 0")[0].0;
    assert!(close_2d(smooth[CURVE_STEPS + CURVE_STEPS / 2], [15.0, -7.5]) && close_2d(smooth[2 * CURVE_STEPS], [20.0, 0.0]), "{smooth:?}");
    let quadratic = &path_polylines("M 0 0 Q 5 10 10 0 T 20 0 L 30 0")[0].0;
    assert_eq!(quadratic.len(), 2 + 2 * CURVE_STEPS);
    assert!(close_2d(quadratic[CURVE_STEPS / 2], [5.0, 5.0]) && close_2d(quadratic[CURVE_STEPS + CURVE_STEPS / 2], [15.0, -5.0]), "{quadratic:?}");
}

#[test]
fn painted_builder_keeps_colors_aligned_after_degenerate_and_unpainted_triangles() {
    let mut b = MeshBuilder::new();
    let (a, c, d) = ([0., 0., 0.], [1., 0., 0.], [0., 1., 0.]);
    b.triangle(a, c, d).unwrap();
    b.painted_triangle(a, c, d, [255, 0, 0]).unwrap();
    b.painted_triangle(a, a, d, [0, 255, 0]).unwrap();
    b.triangle(a, c, d).unwrap();
    b.painted_triangle(a, c, d, [0, 0, 255]).unwrap();
    let mesh = b.finish().unwrap();
    assert_eq!(mesh.triangles.len(), 4);
    assert_eq!(mesh.colors, [UNPAINTED, [255, 0, 0], UNPAINTED, [0, 0, 255]]);
}
