use monstertruck_io::cadmpeg::{ImportedBody, ImportedSheet};
use monstertruck_meshing::prelude::*;
use openecraft_parts::import3d::ImportOptions;
use openecraft_parts::{Mesh3d, MeshBuilder, MAX_TRIANGLES};
use std::collections::BTreeSet;

mod large;
mod legacy;
mod native;

/// Chord tolerance relative to shell size; coarser steps bound the triangle count.
const TOLERANCES: [f64; 4] = [0.002, 0.006, 0.02, 0.06];

/// What a model read from a file lacks.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Missing {
    /// Faces that could not be read or tessellated, once for all uses of their part.
    pub faces: usize,
    /// The types of the entities that could not be read, and of the surfaces that could not be
    /// tessellated, as the file names them.
    pub types: BTreeSet<String>,
}

/// A shell with its placements.
pub(crate) type Placed = (ImportedSheet, Vec<Matrix4>);

/// `None` after a panic. The browser cannot catch one.
fn caught<T>(f: impl FnOnce() -> T) -> Option<T> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).ok()
}

/// The chord tolerances tried in turn with the factor of the tessellation quality
/// (`Tessellation::factor`): the steps times the factor, then the steps of the normal
/// quality that are coarser still, so that a fine quality never gives up on a model the
/// normal one keeps within [`MAX_TRIANGLES`].
fn tolerances(factor: f64) -> Vec<f64> {
    let mut out: Vec<f64> = TOLERANCES.iter().map(|t| t * factor).collect();
    let last = out[out.len() - 1];
    out.extend(TOLERANCES.into_iter().filter(|t| *t > last));
    out
}

pub(crate) fn body_shells(body: ImportedBody) -> Vec<ImportedSheet> {
    match body {
        ImportedBody::Solid(solid) => solid.boundaries,
        ImportedBody::Sheet(sheet) => vec![sheet],
    }
}

fn tessellate(
    shells: &[Placed],
    relative: f64,
    unit: f64,
    extra: &[[[f32; 3]; 3]],
) -> Result<(Mesh3d, usize), String> {
    let mut b = MeshBuilder::new();
    let mut missing = 0;
    for (shell, placements) in shells {
        let (shell, tolerance) = large::flatten(shell, relative);
        let meshed = shell.robust_triangulation(tolerance);
        missing += meshed.faces.iter().filter(|f| f.surface.is_none()).count();
        let mesh = meshed.to_polygon();
        for matrix in placements {
            let pos: Vec<[f32; 3]> = mesh
                .positions()
                .iter()
                .map(|p| {
                    let q = matrix.transform_point(*p);
                    [
                        (q.x * unit) as f32,
                        (q.y * unit) as f32,
                        (q.z * unit) as f32,
                    ]
                })
                .collect();
            for face in mesh.face_iter() {
                for k in 1..face.len().saturating_sub(1) {
                    b.triangle(pos[face[0].pos], pos[face[k].pos], pos[face[k + 1].pos])?;
                }
            }
        }
    }
    for t in extra {
        b.triangle(t[0], t[1], t[2])?;
    }
    Ok((b.finish()?, missing))
}

/// Tessellates placed shells into a mesh in mm (`unit`: mm per model unit; `factor`: of
/// the tessellation quality). Fine details are tessellated more coarsely if the mesh would
/// exceed [`MAX_TRIANGLES`].
pub(crate) fn mesh_shells(shells: &[Placed], unit: f64, factor: f64) -> Result<Mesh3d, String> {
    mesh_shells_with(shells, unit, &[], factor).map(|(mesh, _)| mesh)
}

/// Like [`mesh_shells`], with triangles (mm) that are already tessellated; also gives the
/// number of faces that could not be.
pub(crate) fn mesh_shells_with(
    shells: &[Placed],
    unit: f64,
    extra: &[[[f32; 3]; 3]],
    factor: f64,
) -> Result<(Mesh3d, usize), String> {
    let mut last = String::new();
    for relative in tolerances(factor) {
        match tessellate(shells, relative, unit, extra) {
            Ok(meshed) => return Ok(meshed),
            Err(e) if e.contains(&MAX_TRIANGLES.to_string()) => last = e,
            Err(e) => return Err(e),
        }
    }
    Err(last)
}

/// The import settings of 3D data of the user's settings (roadmap F27B.9), which the
/// `parse_*` functions without options read with.
pub fn import_options() -> ImportOptions {
    openecraft_core::settings::import_options()
}

/// Reads STEP solids and surface models into a mesh in mm, with the import settings of
/// the user. Wire bodies are omitted.
pub fn parse_step(bytes: &[u8]) -> Result<Mesh3d, String> {
    parse_step_without(bytes, &|_| false)
}

/// Reads STEP without products whose names `skip` accepts and their descendants, with the
/// import settings of the user.
pub fn parse_step_without(bytes: &[u8], skip: &dyn Fn(&str) -> bool) -> Result<Mesh3d, String> {
    parse_step_with(bytes, skip, &import_options())
}

/// Reads STEP as [`parse_step_without`] with `options`: the tessellation quality, the unit
/// of a file without a length unit, the bodies kept and the up axis.
pub fn parse_step_with(bytes: &[u8], skip: &dyn Fn(&str) -> bool, options: &ImportOptions) -> Result<Mesh3d, String> {
    parse_step_reported(bytes, skip, options).map(|(mesh, _)| mesh)
}

/// [`parse_step_with`] with what the mesh lacks.
pub fn parse_step_reported(bytes: &[u8], skip: &dyn Fn(&str) -> bool, options: &ImportOptions) -> Result<(Mesh3d, Missing), String> {
    native::read(bytes, skip, options).map(|(mesh, missing)| (options.finish(mesh), missing))
}

#[cfg(test)]
mod tests;
