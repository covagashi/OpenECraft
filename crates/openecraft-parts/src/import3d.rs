//! The import settings of 3D data (roadmap F27B.9, E-27-448): how finely the B-rep of a
//! STEP, IGES, Parasolid or SolidCraft model is tessellated, the unit of length of files
//! that name none, which bodies of a model with several are kept and which axis of the
//! file points up. The settings are kept as the keys of their choices (`KEYS`); the
//! importers take them as [`ImportOptions`].

use crate::Mesh3d;

/// How finely curved faces are divided into triangles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tessellation {
    Coarse,
    #[default]
    Normal,
    Fine,
}

impl Tessellation {
    pub const ALL: [Tessellation; 3] = [Tessellation::Coarse, Tessellation::Normal, Tessellation::Fine];
    pub const KEYS: &'static [&'static str] = &["coarse", "normal", "fine"];

    pub fn key(self) -> &'static str {
        Self::KEYS[self as usize]
    }

    /// The choice of `key`; anything else: the default.
    pub fn parse(key: &str) -> Tessellation {
        Self::ALL.into_iter().find(|t| t.key().eq_ignore_ascii_case(key.trim())).unwrap_or_default()
    }

    /// The factor of the chord tolerance the tessellation starts with (smaller: finer).
    pub fn factor(self) -> f64 {
        match self {
            Tessellation::Coarse => 4.0,
            Tessellation::Normal => 1.0,
            Tessellation::Fine => 0.25,
        }
    }
}

/// The unit of length of a file that names none (STEP without a length unit, STL, OBJ).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ModelUnit {
    #[default]
    Millimetre,
    Centimetre,
    Metre,
    Inch,
}

impl ModelUnit {
    pub const ALL: [ModelUnit; 4] = [ModelUnit::Millimetre, ModelUnit::Centimetre, ModelUnit::Metre, ModelUnit::Inch];
    pub const KEYS: &'static [&'static str] = &["mm", "cm", "m", "in"];

    pub fn key(self) -> &'static str {
        Self::KEYS[self as usize]
    }

    pub fn parse(key: &str) -> ModelUnit {
        Self::ALL.into_iter().find(|u| u.key().eq_ignore_ascii_case(key.trim())).unwrap_or_default()
    }

    /// Millimetres per unit.
    pub fn mm(self) -> f64 {
        match self {
            ModelUnit::Millimetre => 1.0,
            ModelUnit::Centimetre => 10.0,
            ModelUnit::Metre => 1000.0,
            ModelUnit::Inch => 25.4,
        }
    }
}

/// The bodies of a model with several that are kept.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Bodies {
    /// All, joined into one model.
    #[default]
    All,
    /// Only the largest (by the diagonal of its bounding box); a body is a piece of the
    /// mesh whose triangles share corners.
    Largest,
}

impl Bodies {
    pub const ALL: [Bodies; 2] = [Bodies::All, Bodies::Largest];
    pub const KEYS: &'static [&'static str] = &["all", "largest"];

    pub fn key(self) -> &'static str {
        Self::KEYS[self as usize]
    }

    pub fn parse(key: &str) -> Bodies {
        Self::ALL.into_iter().find(|b| b.key().eq_ignore_ascii_case(key.trim())).unwrap_or_default()
    }
}

/// The axis of the file's coordinate system that points up; the model is turned so that
/// it points along Z, the up axis of the 3D views.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UpAxis {
    #[default]
    Z,
    Y,
    X,
}

impl UpAxis {
    pub const ALL: [UpAxis; 3] = [UpAxis::Z, UpAxis::Y, UpAxis::X];
    pub const KEYS: &'static [&'static str] = &["z", "y", "x"];

    pub fn key(self) -> &'static str {
        Self::KEYS[self as usize]
    }

    pub fn parse(key: &str) -> UpAxis {
        Self::ALL.into_iter().find(|a| a.key().eq_ignore_ascii_case(key.trim())).unwrap_or_default()
    }
}

/// The import settings of 3D data; the default keeps a model as its file has it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ImportOptions {
    pub tessellation: Tessellation,
    pub unit: ModelUnit,
    pub bodies: Bodies,
    pub up: UpAxis,
}

impl ImportOptions {
    /// The bodies kept and the model turned to stand on Z; moved to the origin as every
    /// imported model.
    pub fn finish(&self, mesh: Mesh3d) -> Mesh3d {
        let mut mesh = match self.bodies {
            Bodies::All => mesh,
            Bodies::Largest => largest_body(&mesh),
        };
        match self.up {
            UpAxis::Z => {}
            // Y up: a quarter turn about X takes Y to Z.
            UpAxis::Y => mesh.rotate90(0),
            // X up: three quarter turns about Y take X to Z.
            UpAxis::X => (0..3).for_each(|_| mesh.rotate90(1)),
        }
        mesh.normalize();
        mesh
    }
}

/// The triangles of each body of `mesh`: the pieces whose triangles share corners, in the
/// order of their first triangle.
pub fn bodies(mesh: &Mesh3d) -> Vec<Vec<usize>> {
    let mut parent: Vec<usize> = (0..mesh.vertices.len()).collect();
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    for t in &mesh.triangles {
        let a = root(&mut parent, t[0] as usize);
        for &v in &t[1..] {
            let b = root(&mut parent, v as usize);
            parent[b] = a;
        }
    }
    let mut index = std::collections::HashMap::new();
    let mut out: Vec<Vec<usize>> = Vec::new();
    for (i, t) in mesh.triangles.iter().enumerate() {
        let r = root(&mut parent, t[0] as usize);
        let k = *index.entry(r).or_insert_with(|| {
            out.push(Vec::new());
            out.len() - 1
        });
        out[k].push(i);
    }
    out
}

/// The largest body of `mesh` ([`Bodies::Largest`]); the first of equal ones.
pub fn largest_body(mesh: &Mesh3d) -> Mesh3d {
    let pieces = bodies(mesh);
    if pieces.len() < 2 {
        return mesh.clone();
    }
    let diagonal = |tris: &Vec<usize>| {
        let (mut min, mut max) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for &t in tris {
            for &v in &mesh.triangles[t] {
                let p = mesh.vertices[v as usize];
                for k in 0..3 {
                    min[k] = min[k].min(p[k]);
                    max[k] = max[k].max(p[k]);
                }
            }
        }
        (0..3).map(|k| (max[k] - min[k]).powi(2)).sum::<f32>()
    };
    let mut best = 0;
    let mut best_size = diagonal(&pieces[0]);
    for (i, piece) in pieces.iter().enumerate().skip(1) {
        let size = diagonal(piece);
        if size > best_size {
            (best, best_size) = (i, size);
        }
    }
    let mut out = Mesh3d::default();
    let mut map = std::collections::HashMap::new();
    let mut tris = pieces[best].clone();
    tris.sort_unstable();
    for t in tris {
        let tri = mesh.triangles[t].map(|v| {
            *map.entry(v).or_insert_with(|| {
                out.vertices.push(mesh.vertices[v as usize]);
                (out.vertices.len() - 1) as u32
            })
        });
        out.triangles.push(tri);
        if let Some(c) = mesh.color(t) {
            out.colors.push(c);
        }
    }
    out.normalize();
    out
}

#[cfg(test)]
mod tests;
