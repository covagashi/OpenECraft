//! The shells of the native reader tessellated into one mesh.

use super::super::large::{self, Flat};
use super::*;
use monstertruck_io::step::load::step_geometry::{
    Conic3D, Curve3D, ElementarySurface, Surface, SweepSurface,
};
use monstertruck_modeling::{Line, Plane};

/// Tessellates the placed shells (`factor`: of the tessellation quality). Faces that cannot
/// be are left out and counted.
pub(super) fn mesh(
    bodies: &[(Vec<PaintedShell>, Vec<Matrix4>)],
    factor: f64,
) -> Result<(Mesh3d, Missing), String> {
    let mut last = String::new();
    for relative in tolerances(factor) {
        match tessellate(bodies, relative) {
            Err(e) if e.contains(&MAX_TRIANGLES.to_string()) => last = e,
            result => return result,
        }
    }
    Err(last)
}

fn tessellate(
    bodies: &[(Vec<PaintedShell>, Vec<Matrix4>)],
    relative: f64,
) -> Result<(Mesh3d, Missing), String> {
    let mut builder = MeshBuilder::new();
    let mut missing = Missing::default();
    for (shells, matrices) in bodies {
        for shell in shells {
            let faces = faces(&shell.geometry, relative);
            missing.faces += shell.missing.faces + faces.iter().filter(|f| f.is_none()).count();
            missing.types.extend(shell.missing.types.iter().cloned());
            for (face, mesh) in shell.geometry.faces.iter().zip(&faces) {
                if mesh.is_none() {
                    missing.types.insert(kind(&face.surface).into());
                }
            }
            for matrix in matrices {
                for (mesh, color) in faces.iter().zip(&shell.colors) {
                    let Some(mesh) = mesh else { continue };
                    for face in mesh.face_iter() {
                        for k in 1..face.len().saturating_sub(1) {
                            let point = |i: usize| {
                                let q = matrix.transform_point(mesh.positions()[face[i].pos]);
                                [q.x as f32, q.y as f32, q.z as f32]
                            };
                            if let Some(color) = *color {
                                builder.painted_triangle(
                                    point(0),
                                    point(k),
                                    point(k + 1),
                                    color,
                                )?;
                            } else {
                                builder.triangle(point(0), point(k), point(k + 1))?;
                            }
                        }
                    }
                }
            }
        }
    }
    Ok((builder.finish()?, missing))
}

/// The type of a surface as the file names it.
fn kind(surface: &Surface) -> &'static str {
    match surface {
        Surface::ElementarySurface(surface) => match surface {
            ElementarySurface::Plane(_) => "PLANE",
            ElementarySurface::Sphere(_) => "SPHERICAL_SURFACE",
            ElementarySurface::CylindricalSurface(_) => "CYLINDRICAL_SURFACE",
            ElementarySurface::ToroidalSurface(_) => "TOROIDAL_SURFACE",
            ElementarySurface::ConicalSurface(_) => "CONICAL_SURFACE",
        },
        Surface::SweepSurface(SweepSurface::ExtrusionSurface(_)) => "SURFACE_OF_LINEAR_EXTRUSION",
        Surface::SweepSurface(SweepSurface::RevolutionSurface(_)) => "SURFACE_OF_REVOLUTION",
        Surface::BsplineSurface(_) | Surface::NurbsSurface(_) => "B_SPLINE_SURFACE",
    }
}

/// The mesh of each face, `None` for one that cannot be tessellated.
fn faces(shell: &StepCompressedTrimmedShell, relative: f64) -> Vec<Option<PolygonMesh>> {
    let mut shell = shell.clone();
    straighten(&mut shell, relative);
    let tolerance = shell.relative_tolerance(relative).max(large::FLOOR);
    let kept = resolvable(&mut shell, tolerance, tolerance / relative);
    let all: Vec<usize> = (0..kept.len()).filter(|&i| kept[i]).collect();
    let mut out = vec![None; kept.len()];
    let mut triangulate = |faces: &[usize]| {
        let meshed = caught(|| part(&shell, faces).robust_triangulation(tolerance));
        for (&i, face) in faces.iter().zip(meshed.iter().flat_map(|m| &m.faces)) {
            out[i] = face.surface.as_ref().map(|mesh| {
                if face.orientation {
                    mesh.clone()
                } else {
                    mesh.inverse()
                }
            });
        }
        meshed.is_some()
    };
    if !triangulate(&all) {
        // A panic in one face took the others with it.
        for face in all.chunks(1) {
            triangulate(face);
        }
    }
    out
}

/// The shell of some of the faces, with the edges they use and their vertices only: the
/// tessellation makes a vertex of every one, and the faces of a large shell may be meshed one
/// at a time.
fn part(shell: &StepCompressedTrimmedShell, faces: &[usize]) -> StepCompressedTrimmedShell {
    let (mut index, mut corners) = (HashMap::new(), HashMap::new());
    let (mut vertices, mut edges) = (Vec::new(), Vec::new());
    let mut faces: Vec<_> = faces.iter().map(|&i| shell.faces[i].clone()).collect();
    for used in faces.iter_mut().flat_map(|f| &mut f.boundaries).flatten() {
        used.index = *index.entry(used.index).or_insert_with(|| {
            let mut edge = shell.edges[used.index].clone();
            let mut corner = |v: usize| {
                *corners.entry(v).or_insert_with(|| {
                    vertices.push(shell.vertices[v]);
                    vertices.len() - 1
                })
            };
            let front = corner(edge.vertices.0);
            edge.vertices = (front, corner(edge.vertices.1));
            edges.push(edge);
            edges.len() - 1
        });
    }
    StepCompressedTrimmedShell {
        vertices,
        edges,
        faces,
    }
}

/// The plane for a face through `at` on a surface too large for a shell of the size `size`.
fn plane(surface: &Surface, at: Point3, size: f64) -> Option<Plane> {
    match surface {
        Surface::ElementarySurface(
            ElementarySurface::CylindricalSurface(s) | ElementarySurface::ConicalSurface(s),
        ) => large::revolved(s, at, size),
        Surface::ElementarySurface(ElementarySurface::Sphere(s)) => {
            large::sphere(s, s.entity().0.center(), at, size)
        }
        Surface::SweepSurface(SweepSurface::ExtrusionSurface(s)) => {
            match leader(s.entity_curve()) {
                Curve3D::Conic(Conic3D::Ellipse(profile)) => {
                    large::extruded(s, profile.transform(), s.extruding_vector(), at, size)
                }
                _ => None,
            }
        }
        Surface::SweepSurface(SweepSurface::RevolutionSurface(s)) => {
            match leader(s.entity().entity_curve()) {
                Curve3D::Line(_) => large::revolved(s, at, size),
                _ => None,
            }
        }
        _ => None,
    }
}

/// Replaces the surfaces too large for the tolerance or for a shell of the size `size`
/// ([`large`]); whether each face can be tessellated then.
fn resolvable(shell: &mut StepCompressedTrimmedShell, tolerance: f64, size: f64) -> Vec<bool> {
    // monstertruck refines a boundary it cannot place by halving the tolerance four times.
    let finest = (tolerance / 16.0).max(large::FLOOR);
    let coarse: Vec<bool> = shell
        .edges
        .iter()
        .map(|edge| {
            let curve = &edge.curve;
            curve
                .try_parameter_division(curve.range_tuple(), finest)
                .is_none()
        })
        .collect();
    let (vertices, edges) = (&shell.vertices, &shell.edges);
    shell
        .faces
        .iter_mut()
        .map(|face| {
            let uses = face.boundaries.iter().flatten();
            let mut corners = uses
                .clone()
                .map(|used| vertices[edges[used.index].vertices.0]);
            let at = corners.clone().next();
            if { uses }.any(|used| coarse[used.index]) {
                return false;
            }
            let flat = at
                .and_then(|at| plane(&face.surface, at, size))
                .filter(|plane| large::holds(plane, &mut corners, tolerance));
            let replaced = match &face.surface {
                _ if flat.is_some() => flat.map(ElementarySurface::Plane),
                Surface::ElementarySurface(ElementarySurface::ToroidalSurface(torus)) => {
                    match large::torus(torus, at, tolerance) {
                        Ok(None) => None,
                        Ok(Some(Flat::Plane(plane))) => Some(ElementarySurface::Plane(plane)),
                        Ok(Some(Flat::Cylinder(cylinder))) => {
                            Some(ElementarySurface::CylindricalSurface(cylinder))
                        }
                        Err(()) => return false,
                    }
                }
                Surface::SweepSurface(sweep) => {
                    let profile = match sweep {
                        SweepSurface::ExtrusionSurface(s) => s.entity_curve(),
                        SweepSurface::RevolutionSurface(s) => {
                            if at.is_some_and(|at| large::too_far(s, at, size)) {
                                return false;
                            }
                            s.entity().entity_curve()
                        }
                    };
                    let range = profile.try_range_tuple();
                    if range.is_some_and(|r| profile.try_parameter_division(r, tolerance).is_none())
                    {
                        return false;
                    }
                    None
                }
                _ => None,
            };
            for used in face.boundaries.iter_mut().flatten() {
                let coarse = used.trim_curve.as_ref().is_some_and(|trim| {
                    let curve = trim.curve();
                    curve
                        .try_parameter_division(curve.range_tuple(), finest)
                        .is_none()
                });
                if replaced.is_some() || coarse {
                    used.trim_curve = None;
                }
            }
            if let Some(surface) = replaced {
                face.surface = Surface::ElementarySurface(surface);
            }
            true
        })
        .collect()
}

/// The curve in space that a curve on surfaces follows.
fn leader(mut curve: &Curve3D) -> &Curve3D {
    loop {
        curve = match curve {
            Curve3D::SurfaceCurve(c) => c.leader(),
            Curve3D::IntersectionCurve(c) => c.leader(),
            _ => return curve,
        };
    }
}

/// Arcs of a radius over 100 times the size of the shell as lines where they depart from these
/// by less than the tolerance (`relative` to the size); the parameters of their ends are
/// inexact. The size is that of the vertices, which a long arc exceeds: an open ring may have
/// them all at its gap.
fn straighten(shell: &mut StepCompressedTrimmedShell, relative: f64) {
    let vertices: BoundingBox<Point3> = shell.vertices.iter().collect();
    let size = vertices.diameter();
    let mut straight = HashSet::new();
    for (i, edge) in shell.edges.iter_mut().enumerate() {
        let Curve3D::Conic(Conic3D::Ellipse(circle)) = leader(&edge.curve) else {
            continue;
        };
        let axes = circle.transform();
        let radius = f64::max(
            axes[0].truncate().magnitude(),
            axes[1].truncate().magnitude(),
        );
        let (a, b) = edge.vertices;
        if a == b || radius <= 100.0 * size {
            continue;
        }
        let (a, b) = (shell.vertices[a], shell.vertices[b]);
        let (start, end) = circle.range_tuple();
        let [p, middle, q] = [start, (start + end) / 2.0, end].map(|t| circle.evaluate(t));
        // An ellipse departs most from its chord in the middle of its parameters.
        let short = middle.distance(p.midpoint(q)) <= relative * size;
        // monstertruck adds a turn to an arc of less than TOLERANCE radians. The arc of an open
        // ring is less than a turn, and the ends of a closed one coincide.
        let turned = end - start > std::f64::consts::TAU - 1e-9 && !a.near(&b);
        if short || turned {
            edge.curve = Curve3D::Line(Line(a, b));
            straight.insert(i);
        }
    }
    for used in shell
        .faces
        .iter_mut()
        .flat_map(|f| &mut f.boundaries)
        .flatten()
    {
        if straight.contains(&used.index) {
            used.trim_curve = None;
        }
    }
}

#[cfg(test)]
mod tests;
