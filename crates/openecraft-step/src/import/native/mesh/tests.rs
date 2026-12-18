use super::*;

const CUBOID: &str = include_str!("../../cuboid_mm.step");

/// The closed shell of the cuboid as the native reader converts it.
fn cuboid() -> StepCompressedTrimmedShell {
    let exchange = step_p21::parser::parse(CUBOID).map_err(|e| e.to_string()).unwrap();
    let table = Table::from_iter(exchange.data.iter().flat_map(|d| &d.entities));
    complete(&table, &table.shell[&17]).unwrap().unwrap()
}

#[test]
fn a_face_alone_takes_only_its_own_corners() {
    let shell = cuboid();
    assert_eq!(shell.vertices.len(), 8);
    let alone = part(&shell, &[0]);
    assert_eq!((alone.faces.len(), alone.edges.len(), alone.vertices.len()), (1, 4, 4));
    // The edges still join the corners they joined in the shell.
    for (used, face) in alone.faces[0].boundaries.iter().flatten().zip(shell.faces[0].boundaries.iter().flatten()) {
        let (a, b) = alone.edges[used.index].vertices;
        let (c, d) = shell.edges[face.index].vertices;
        assert_eq!((alone.vertices[a], alone.vertices[b]), (shell.vertices[c], shell.vertices[d]));
    }
    assert!(faces(&alone, TOLERANCES[0])[0].is_some());
}
