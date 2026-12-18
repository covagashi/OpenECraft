use super::*;
use crate::MeshBuilder;

/// A box of `size` at `at`, twelve triangles.
fn cuboid(b: &mut MeshBuilder, at: [f32; 3], size: [f32; 3]) {
    let p = |i: usize| [at[0] + size[0] * (i & 1) as f32, at[1] + size[1] * ((i >> 1) & 1) as f32, at[2] + size[2] * ((i >> 2) & 1) as f32];
    for [a, c, d] in [[0, 1, 3], [0, 3, 2], [4, 7, 5], [4, 6, 7], [0, 4, 5], [0, 5, 1], [2, 3, 7], [2, 7, 6], [0, 2, 6], [0, 6, 4], [1, 5, 7], [1, 7, 3]] {
        b.triangle(p(a), p(c), p(d)).unwrap();
    }
}

/// A small box and, apart from it, a larger one.
fn two_bodies() -> Mesh3d {
    let mut b = MeshBuilder::new();
    cuboid(&mut b, [0.0, 0.0, 0.0], [1.0, 1.0, 1.0]);
    cuboid(&mut b, [5.0, 0.0, 0.0], [10.0, 20.0, 30.0]);
    b.finish().unwrap()
}

#[test]
fn the_keys_of_the_choices_are_read_back_and_anything_else_is_the_default() {
    for t in Tessellation::ALL {
        assert_eq!(Tessellation::parse(t.key()), t);
    }
    for u in ModelUnit::ALL {
        assert_eq!(ModelUnit::parse(u.key()), u);
    }
    for b in Bodies::ALL {
        assert_eq!(Bodies::parse(b.key()), b);
    }
    for a in UpAxis::ALL {
        assert_eq!(UpAxis::parse(a.key()), a);
    }
    assert_eq!((Tessellation::parse(" FINE "), ModelUnit::parse("IN"), UpAxis::parse("Y")), (Tessellation::Fine, ModelUnit::Inch, UpAxis::Y));
    assert_eq!((Tessellation::parse(""), ModelUnit::parse("ft"), Bodies::parse("x"), UpAxis::parse("w")), Default::default());
    assert!(Tessellation::Fine.factor() < Tessellation::Normal.factor() && Tessellation::Normal.factor() < Tessellation::Coarse.factor());
}

#[test]
fn the_bodies_are_the_pieces_that_share_corners() {
    let mesh = two_bodies();
    let pieces = bodies(&mesh);
    assert_eq!(pieces.iter().map(Vec::len).collect::<Vec<_>>(), [12, 12]);
    let all = ImportOptions::default().finish(mesh.clone());
    assert_eq!(all, mesh, "the default keeps the model");
    let largest = ImportOptions { bodies: Bodies::Largest, ..Default::default() }.finish(mesh);
    assert_eq!((largest.triangles.len(), largest.size()), (12, [10.0, 20.0, 30.0]));
    assert_eq!(largest.bounds().0, [0.0; 3], "moved to the origin");
}

#[test]
fn the_colours_stay_with_the_triangles_of_the_largest_body() {
    let mut mesh = two_bodies();
    mesh.paint(12, [1, 2, 3]);
    let largest = largest_body(&mesh);
    assert_eq!(largest.colors, vec![[1, 2, 3]; 12]);
}

#[test]
fn the_up_axis_is_turned_to_z() {
    let mut b = MeshBuilder::new();
    cuboid(&mut b, [0.0; 3], [10.0, 20.0, 30.0]);
    let mesh = b.finish().unwrap();
    let up = |up| ImportOptions { up, ..Default::default() }.finish(mesh.clone()).size();
    assert_eq!(up(UpAxis::Z), [10.0, 20.0, 30.0]);
    assert_eq!(up(UpAxis::Y), [10.0, 30.0, 20.0], "the height along Y stands on Z");
    assert_eq!(up(UpAxis::X), [30.0, 20.0, 10.0], "the height along X stands on Z");
}

#[test]
fn a_file_without_a_unit_is_scaled_before_its_corners_are_merged() {
    // A chamfer of 0.4 mm beside a face of 22.5 mm, in metres: read as millimetres, its
    // corners lie closer than the thousandth the builder merges and the chamfer is lost.
    let obj = "v 0 0 0\nv 0.0004 0 0\nv 0 0.0004 0\nv 0.0225 0 0\nv 0 0.0225 0.0225\nf 1 2 3\nf 1 4 5\n";
    assert_eq!(crate::parse_obj(obj).unwrap().triangles.len(), 1);
    let metres = crate::parse_obj_in(obj, ModelUnit::Metre.mm() as f32).unwrap();
    assert_eq!(metres.triangles.len(), 2, "the chamfer is kept");
    let size = metres.size();
    assert!((size[0] - 22.5).abs() < 1e-3 && (size[2] - 22.5).abs() < 1e-3, "{size:?}");
    let mut b = MeshBuilder::scaled(ModelUnit::Inch.mm() as f32);
    cuboid(&mut b, [0.0; 3], [1.0, 2.0, 3.0]);
    let inch = b.finish().unwrap().size();
    assert!((inch[2] - 76.2).abs() < 1e-3, "{inch:?}");
}
