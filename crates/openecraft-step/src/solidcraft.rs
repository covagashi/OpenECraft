use crate::import::{body_shells, mesh_shells_with};
use crate::parasolid::{basis, triangulate, Spline};
use cadmpeg_ir::geometry::{Curve as IrCurve, CurveGeometry, NurbsCurve as IrNurbsCurve, NurbsSurface as IrNurbsSurface, Surface as IrSurface, SurfaceGeometry};
use cadmpeg_ir::math::{Point3 as IrPoint3, Vector3 as IrVector3};
use cadmpeg_ir::topology::{Body as IrBody, BodyKind, Coedge, Edge as IrEdge, Face as IrFace, Loop as IrLoop, LoopBoundaryRole, Point as IrPoint, Region, Sense, Shell as IrShell, Vertex as IrVertex};
use cadmpeg_ir::units::Units;
use cadmpeg_ir::CadIr;
use monstertruck_io::cadmpeg::{to_bodies, ImportedSheet};
use monstertruck_meshing::prelude::*;
use openecraft_core::solidcraft::{self as sc, Brep, Curve, Shape, Surface};
use openecraft_parts::import3d::ImportOptions;
use openecraft_parts::Mesh3d;
use std::f64::consts::TAU;

type V3 = [f64; 3];

/// Points on a sampled curve per full turn, and along a free-form curve.
const TURN_SAMPLES: usize = 48;
const CURVE_SAMPLES: usize = 24;
/// Steps of a grid over a surface per knot span of a curved direction.
const SPAN_STEPS: usize = 12;

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn unit(a: V3) -> V3 {
    let l = dot(a, a).sqrt();
    if l > 0.0 {
        a.map(|c| c / l)
    } else {
        a
    }
}
fn point(p: V3) -> IrPoint3 {
    IrPoint3::new(p[0], p[1], p[2])
}
fn vector(v: V3) -> IrVector3 {
    IrVector3::new(v[0], v[1], v[2])
}

/// A B-spline of the file with its degree; None if knots and poles do not match.
fn spline(s: &sc::Spline) -> Option<Spline> {
    let (knots, poles) = s.poles()?;
    let degree = knots.len().checked_sub(poles.len() + 1)?;
    (degree >= 1 && !poles.is_empty() && poles.iter().all(|p| p[3].abs() > 1e-12)).then(|| Spline { degree, knots: knots.to_vec(), poles })
}

/// The circle of an edge as angles from its x axis towards its y axis.
struct Circle {
    center: V3,
    x: V3,
    y: V3,
    radius: f64,
}

impl Circle {
    fn new(frame: &sc::Frame, radius: f64) -> Circle {
        Circle { center: frame.origin, x: unit(frame.x_axis), y: unit(frame.y_axis), radius }
    }
    fn angle(&self, p: V3) -> f64 {
        let d = sub(p, self.center);
        dot(d, self.y).atan2(dot(d, self.x))
    }
    fn at(&self, t: f64) -> V3 {
        let (c, s) = (self.radius * t.cos(), self.radius * t.sin());
        [0, 1, 2].map(|k| self.center[k] + self.x[k] * c + self.y[k] * s)
    }
    /// Angles from `start` to `end` turning from x towards y (a full turn when equal).
    fn range(&self, start: V3, end: V3) -> (f64, f64) {
        let t0 = self.angle(start);
        let mut t1 = self.angle(end);
        while t1 <= t0 + 1e-9 {
            t1 += TAU;
        }
        (t0, t1)
    }
}

/// The geometry of an edge between its vertices.
enum EdgeShape {
    Line,
    Spline(Spline, [f64; 2]),
    Circle(Circle, (f64, f64)),
}

fn edge_shape(brep: &Brep, edge: &sc::Edge) -> EdgeShape {
    let [a, b] = edge.vertices.map(|v| brep.vertices[v].point);
    if let Some(s) = edge.nurbs.as_ref().and_then(spline) {
        return EdgeShape::Spline(s, edge.interval);
    }
    match &edge.curve {
        Curve::Circle { frame, radius } => {
            let circle = Circle::new(frame, *radius);
            let range = circle.range(a, b);
            EdgeShape::Circle(circle, range)
        }
        _ => EdgeShape::Line,
    }
}

impl EdgeShape {
    /// Points from the start vertex `a` to the end vertex `b`.
    fn sample(&self, a: V3, b: V3) -> Vec<V3> {
        let mut points: Vec<V3> = match self {
            EdgeShape::Line => vec![a, b],
            EdgeShape::Spline(s, [t0, t1]) => (0..=CURVE_SAMPLES).map(|k| s.at(t0 + (t1 - t0) * k as f64 / CURVE_SAMPLES as f64)).collect(),
            EdgeShape::Circle(c, (t0, t1)) => {
                let steps = ((t1 - t0) / TAU * TURN_SAMPLES as f64).ceil().max(2.0) as usize;
                (0..=steps).map(|k| c.at(t0 + (t1 - t0) * k as f64 / steps as f64)).collect()
            }
        };
        let n = points.len();
        points[0] = a;
        points[n - 1] = b;
        points
    }

    /// The point halfway along (for splitting a closed edge).
    fn middle(&self, a: V3, b: V3) -> V3 {
        match self {
            EdgeShape::Line => [0, 1, 2].map(|k| (a[k] + b[k]) / 2.0),
            EdgeShape::Spline(s, [t0, t1]) => s.at((t0 + t1) / 2.0),
            EdgeShape::Circle(c, (t0, t1)) => c.at((t0 + t1) / 2.0),
        }
    }

    /// The model curve of the part of the edge from parameter share `from` to `to`.
    fn curve(&self, a: V3, b: V3, from: f64, to: f64) -> (CurveGeometry, Option<[f64; 2]>) {
        let along = |t0: f64, t1: f64| [t0 + (t1 - t0) * from, t0 + (t1 - t0) * to];
        match self {
            EdgeShape::Line => (CurveGeometry::Line { origin: point(a), direction: vector(unit(sub(b, a))) }, None),
            EdgeShape::Spline(s, [t0, t1]) => {
                let rational = s.poles.iter().any(|p| (p[3] - 1.0).abs() > 1e-12);
                let nurbs = IrNurbsCurve {
                    degree: s.degree as u32,
                    knots: s.knots.clone(),
                    control_points: s.poles.iter().map(|p| point([p[0] / p[3], p[1] / p[3], p[2] / p[3]])).collect(),
                    weights: rational.then(|| s.poles.iter().map(|p| p[3]).collect()),
                    periodic: false,
                };
                (CurveGeometry::Nurbs(nurbs), Some(along(*t0, *t1)))
            }
            EdgeShape::Circle(c, (t0, t1)) => {
                (CurveGeometry::Circle { center: point(c.center), axis: vector(unit(cross(c.x, c.y))), ref_direction: vector(c.x), radius: c.radius }, Some(along(*t0, *t1)))
            }
        }
    }
}

/// The model of chosen faces of a B-rep as one sheet body.
struct Builder<'a> {
    brep: &'a Brep,
    ir: CadIr,
    vertex_ids: Vec<Option<String>>,
    /// The model edges of each edge, from its start to its end vertex.
    edge_ids: Vec<Option<Vec<String>>>,
}

impl<'a> Builder<'a> {
    fn new(brep: &'a Brep) -> Builder<'a> {
        Builder { brep, ir: CadIr::empty(Units::default()), vertex_ids: vec![None; brep.vertices.len()], edge_ids: vec![None; brep.edges.len()] }
    }

    fn add_vertex(&mut self, position: V3) -> String {
        let n = self.ir.model.vertices.len();
        let (vid, pid) = (format!("v{n}"), format!("p{n}"));
        self.ir.model.points.push(IrPoint { id: pid.clone().into(), position: point(position), source_object: None });
        self.ir.model.vertices.push(IrVertex { id: vid.clone().into(), point: pid.into(), tolerance: None });
        vid
    }

    fn vertex(&mut self, v: usize) -> String {
        if let Some(id) = &self.vertex_ids[v] {
            return id.clone();
        }
        let id = self.add_vertex(self.brep.vertices[v].point);
        self.vertex_ids[v] = Some(id.clone());
        id
    }

    fn add_edge(&mut self, (geometry, param_range): (CurveGeometry, Option<[f64; 2]>), a: String, b: String) -> String {
        let n = self.ir.model.edges.len();
        let (id, cid) = (format!("e{n}"), format!("c{n}"));
        self.ir.model.curves.push(IrCurve { id: cid.clone().into(), geometry, source_object: None });
        self.ir.model.edges.push(IrEdge { id: id.clone().into(), curve: Some(cid.into()), start: a.into(), end: b.into(), param_range, tolerance: None });
        id
    }

    /// The model edges of an edge; a closed edge is split in two (the tessellator
    /// cannot trim with an edge that starts where it ends).
    fn edge(&mut self, e: usize) -> Option<Vec<String>> {
        if let Some(ids) = &self.edge_ids[e] {
            return Some(ids.clone());
        }
        let edge = self.brep.edges.get(e)?;
        let [va, vb] = edge.vertices;
        let (a, b) = (self.brep.vertices.get(va)?.point, self.brep.vertices.get(vb)?.point);
        let shape = edge_shape(self.brep, edge);
        let (sa, sb) = (self.vertex(va), self.vertex(vb));
        let ids = if va == vb {
            if matches!(shape, EdgeShape::Line) {
                return None;
            }
            let m = self.add_vertex(shape.middle(a, b));
            vec![self.add_edge(shape.curve(a, b, 0.0, 0.5), sa, m.clone()), self.add_edge(shape.curve(a, b, 0.5, 1.0), m, sb)]
        } else {
            vec![self.add_edge(shape.curve(a, b, 0.0, 1.0), sa, sb)]
        };
        self.edge_ids[e] = Some(ids.clone());
        Some(ids)
    }

    /// Adds a face to `shell`; false if its surface or boundary cannot be represented.
    fn face(&mut self, face: usize, outward: bool, shell: &str) -> bool {
        let f = &self.brep.faces[face];
        let geometry = match (&f.surface, f.nurbs.as_ref().and_then(|n| n.poles())) {
            (Surface::Plane { origin, u_axis, v_axis }, _) => SurfaceGeometry::Plane { origin: point(*origin), normal: vector(unit(cross(*u_axis, *v_axis))), u_axis: vector(unit(*u_axis)) },
            (_, Some((u_knots, v_knots, rows))) => {
                let (nu, nv) = (rows.len(), rows.first().map_or(0, Vec::len));
                let poles: Vec<[f64; 4]> = rows.iter().flatten().copied().collect();
                if nu < 2 || nv < 2 || poles.len() != nu * nv || u_knots.len() <= nu + 1 || v_knots.len() <= nv + 1 || poles.iter().any(|p| p[3].abs() <= 1e-12) {
                    return false;
                }
                let rational = poles.iter().any(|p| (p[3] - 1.0).abs() > 1e-12);
                SurfaceGeometry::Nurbs(IrNurbsSurface {
                    u_degree: (u_knots.len() - nu - 1) as u32,
                    v_degree: (v_knots.len() - nv - 1) as u32,
                    u_knots: u_knots.to_vec(),
                    v_knots: v_knots.to_vec(),
                    u_count: nu as u32,
                    v_count: nv as u32,
                    control_points: poles.iter().map(|p| point([p[0] / p[3], p[1] / p[3], p[2] / p[3]])).collect(),
                    weights: rational.then(|| poles.iter().map(|p| p[3]).collect()),
                    u_periodic: false,
                    v_periodic: false,
                })
            }
            _ => return false,
        };
        // The model edges along each loop: the coedges are listed against the loop,
        // each one turned round makes it run anticlockwise about the surface normal.
        let mut rings: Vec<Vec<(String, Sense)>> = Vec::new();
        for lp in f.loops.iter().filter(|l| !l.edges.is_empty()) {
            let mut uses = Vec::new();
            for c in &lp.edges {
                let Some(mut ids) = self.edge(c.edge) else { return false };
                let sense = if c.forward { Sense::Reversed } else { Sense::Forward };
                if sense == Sense::Reversed {
                    ids.reverse();
                }
                uses.extend(ids.into_iter().map(|e| (e, sense)));
            }
            rings.push(uses);
        }
        let n = self.ir.model.faces.len();
        let (fid, sid) = (format!("f{n}"), format!("s{n}"));
        let mut loops = Vec::new();
        for uses in rings {
            let lid = format!("{fid}l{}", loops.len());
            let ids: Vec<String> = (0..uses.len()).map(|k| format!("{lid}c{k}")).collect();
            for (k, (edge, sense)) in uses.into_iter().enumerate() {
                let (next, previous) = (ids[(k + 1) % ids.len()].clone(), ids[(k + ids.len() - 1) % ids.len()].clone());
                self.ir.model.coedges.push(Coedge {
                    id: ids[k].clone().into(),
                    owner_loop: lid.clone().into(),
                    edge: edge.into(),
                    next: next.into(),
                    previous: previous.into(),
                    radial_next: ids[k].clone().into(),
                    sense,
                    pcurves: Vec::new(),
                    use_curve: None,
                    use_curve_parameter_range: None,
                });
            }
            self.ir.model.loops.push(IrLoop { id: lid.clone().into(), face: fid.clone().into(), boundary_role: LoopBoundaryRole::Unspecified, coedges: ids.into_iter().map(Into::into).collect(), vertex_uses: Vec::new() });
            loops.push(lid);
        }
        if loops.is_empty() {
            return false;
        }
        self.ir.model.surfaces.push(IrSurface { id: sid.clone().into(), geometry, source_object: None });
        self.ir.model.faces.push(IrFace {
            id: fid.into(),
            shell: shell.to_string().into(),
            surface: sid.into(),
            sense: if outward { Sense::Forward } else { Sense::Reversed },
            loops: loops.into_iter().map(Into::into).collect(),
            name: None,
            color: None,
            tolerance: None,
        });
        true
    }

    /// One sheet body of the faces (with whether each one's outside is along its
    /// surface normal); returns the faces that were left out.
    fn body(&mut self, faces: &[(usize, bool)]) -> Vec<usize> {
        let n = self.ir.model.bodies.len();
        let (bid, rid, sid) = (format!("b{n}"), format!("r{n}"), format!("sh{n}"));
        let first = self.ir.model.faces.len();
        let rest: Vec<usize> = faces.iter().filter(|&&(f, outward)| !self.face(f, outward, &sid)).map(|&(f, _)| f).collect();
        let face_ids: Vec<_> = self.ir.model.faces[first..].iter().map(|f| f.id.clone()).collect();
        if !face_ids.is_empty() {
            self.ir.model.shells.push(IrShell { id: sid.clone().into(), region: rid.clone().into(), faces: face_ids, wire_edges: Vec::new(), free_vertices: Vec::new() });
            self.ir.model.regions.push(Region { id: rid.clone().into(), body: bid.clone().into(), shells: vec![sid.into()] });
            self.ir.model.bodies.push(IrBody { id: bid.into(), kind: BodyKind::Sheet, regions: vec![rid.into()], transform: None, name: None, color: None, visible: None });
        }
        rest
    }

    fn shells(&self) -> Result<Vec<ImportedSheet>, String> {
        Ok(to_bodies(&self.ir, "SolidCraft").map_err(|e| e.to_string())?.into_iter().flat_map(body_shells).collect())
    }
}

/// Triangles of a face from its boundary alone: each loop sampled along its edges,
/// the polygon ear-clipped in its best-fitting plane.
fn boundary_triangles(brep: &Brep, face: usize) -> Vec<[V3; 3]> {
    let mut rings = Vec::new();
    for lp in &brep.faces[face].loops {
        let mut ring: Vec<V3> = Vec::new();
        // In loop order: the list from its end, each coedge as it says.
        for c in lp.edges.iter().rev() {
            let Some(edge) = brep.edges.get(c.edge) else { continue };
            let (Some(a), Some(b)) = (brep.vertices.get(edge.vertices[0]), brep.vertices.get(edge.vertices[1])) else { continue };
            let (a, b) = (a.point, b.point);
            let mut points = edge_shape(brep, edge).sample(a, b);
            if !c.forward {
                points.reverse();
            }
            points.pop();
            ring.extend(points);
        }
        if ring.len() >= 3 {
            rings.push(ring);
        }
    }
    triangulate(rings)
}

/// Triangles of a face bounded by nothing but its seams (every edge of its loops used
/// twice, as on a torus or a whole sphere): a grid over the whole parameter range of
/// its NURBS form, wound about its outside. The tessellator cannot place such
/// boundaries on the surface.
fn seamed_grid(brep: &Brep, face: usize, outward: bool) -> Option<Vec<[V3; 3]>> {
    let f = &brep.faces[face];
    let uses: Vec<usize> = f.loops.iter().flat_map(|l| l.edges.iter().map(|c| c.edge)).collect();
    if uses.is_empty() || uses.iter().any(|e| uses.iter().filter(|x| *x == e).count() != 2) {
        return None;
    }
    let (u_knots, v_knots, rows) = f.nurbs.as_ref()?.poles()?;
    let (nu, nv) = (rows.len(), rows.first().map_or(0, Vec::len));
    let (du, dv) = (u_knots.len().checked_sub(nu + 1)?, v_knots.len().checked_sub(nv + 1)?);
    if nu < 2 || nv < 2 || rows.iter().any(|r| r.len() != nv) || du == 0 || dv == 0 {
        return None;
    }
    let at = |u: f64, v: f64| {
        let ((su, bu), (sv, bv)) = (basis(u_knots, du, nu, u), basis(v_knots, dv, nv, v));
        let mut h = [0.0; 4];
        for (i, a) in bu.iter().enumerate() {
            for (j, b) in bv.iter().enumerate() {
                let p = rows[su - du + i][sv - dv + j];
                for c in 0..4 {
                    h[c] += a * b * p[c];
                }
            }
        }
        [h[0] / h[3], h[1] / h[3], h[2] / h[3]]
    };
    // The parameters of the grid: the knots of each span and steps between them.
    let steps = |knots: &[f64], degree: usize, count: usize| {
        let mut out = vec![knots[degree]];
        let parts = if degree == 1 { 1 } else { SPAN_STEPS };
        for w in knots[degree..=count].windows(2).filter(|w| w[1] > w[0]) {
            out.extend((1..=parts).map(|k| w[0] + (w[1] - w[0]) * k as f64 / parts as f64));
        }
        out
    };
    let (us, vs) = (steps(u_knots, du, nu), steps(v_knots, dv, nv));
    let grid: Vec<Vec<V3>> = us.iter().map(|&u| vs.iter().map(|&v| at(u, v)).collect()).collect();
    let mut out = Vec::new();
    for i in 0..us.len() - 1 {
        for j in 0..vs.len() - 1 {
            let (a, b, c, d) = (grid[i][j], grid[i + 1][j], grid[i + 1][j + 1], grid[i][j + 1]);
            // Anticlockwise in (u, v): along the surface normal.
            for t in [[a, b, c], [a, c, d]] {
                out.push(if outward { t } else { [t[0], t[2], t[1]] });
            }
        }
    }
    (out.iter().flatten().all(|p| p.iter().all(|c| c.is_finite()))).then_some(out)
}

/// The faces of a B-rep with whether the outside of each is along its surface normal.
fn sided_faces(brep: &Brep) -> Vec<(usize, bool)> {
    let mut faces: Vec<(usize, bool)> = brep.shells.iter().flat_map(|s| s.faces.iter()).filter(|f| f.face < brep.faces.len()).map(|f| (f.face, !f.forward)).collect();
    // Faces in no shell (sheets) keep the side of their surface.
    for f in 0..brep.faces.len() {
        if !faces.iter().any(|(g, _)| *g == f) {
            faces.push((f, true));
        }
    }
    faces
}

/// The shells of a B-rep and the triangles of the faces the tessellator cannot carry
/// (filled from their boundary).
fn convert(brep: &Brep) -> (Vec<ImportedSheet>, Vec<[V3; 3]>) {
    let mut triangles = Vec::new();
    let mut faces = Vec::new();
    for (face, outward) in sided_faces(brep) {
        match seamed_grid(brep, face, outward) {
            Some(t) => triangles.extend(t),
            None => faces.push((face, outward)),
        }
    }
    let mut builder = Builder::new(brep);
    let mut rest = builder.body(&faces);
    let shells = match builder.shells() {
        Ok(shells) => shells,
        // One face the converter refuses must not lose the others: one at a time.
        Err(_) => {
            let mut shells = Vec::new();
            let tried: Vec<(usize, bool)> = faces.iter().copied().filter(|(f, _)| !rest.contains(f)).collect();
            for (face, outward) in tried {
                let mut single = Builder::new(brep);
                match single.body(&[(face, outward)]).is_empty().then(|| single.shells()) {
                    Some(Ok(s)) => shells.extend(s),
                    _ => rest.push(face),
                }
            }
            shells
        }
    };
    triangles.extend(rest.into_iter().flat_map(|f| boundary_triangles(brep, f)));
    (shells, triangles)
}

fn matrix4(m: &sc::Matrix) -> Matrix4 {
    Matrix4::new(m[0][0], m[0][1], m[0][2], m[0][3], m[1][0], m[1][1], m[1][2], m[1][3], m[2][0], m[2][1], m[2][2], m[2][3], m[3][0], m[3][1], m[3][2], m[3][3])
}

/// Reads a SolidCraft design (`.sc`, container or JSON) into a mesh in mm: the bodies
/// of its evaluated model, B-rep tessellated, placed by their components. Planes and
/// the NURBS form SolidCraft keeps of every curved face are tessellated exactly; faces
/// without one are filled from their boundary. With the import settings of the user.
pub fn parse_solidcraft(bytes: &[u8]) -> Result<Mesh3d, String> {
    parse_solidcraft_with(bytes, &crate::import_options())
}

/// Reads a SolidCraft design as [`parse_solidcraft`] with `options` (the tessellation
/// quality, the bodies kept and the up axis; designs are in millimetres).
pub fn parse_solidcraft_with(bytes: &[u8], options: &ImportOptions) -> Result<Mesh3d, String> {
    let design = sc::read(bytes)?;
    let mut shells = Vec::new();
    let mut extra: Vec<[[f32; 3]; 3]> = Vec::new();
    let place = |m: &sc::Matrix, p: V3| sc::transform(m, p).map(|c| c as f32);
    for body in &design.bodies {
        match &body.shape {
            Shape::Mesh { positions, triangles } => {
                for m in &body.placements {
                    extra.extend(triangles.iter().map(|t| t.map(|i| place(m, positions[i as usize]))));
                }
            }
            Shape::Brep(brep) => {
                let (converted, rest) = convert(brep);
                let placements: Vec<Matrix4> = body.placements.iter().map(matrix4).collect();
                shells.extend(converted.into_iter().map(|s| (s, placements.clone())));
                for m in &body.placements {
                    extra.extend(rest.iter().map(|t| t.map(|p| place(m, p))));
                }
            }
        }
    }
    mesh_shells_with(&shells, 1.0, &extra, options.tessellation.factor()).map(|(mesh, _)| options.finish(mesh))
}

#[cfg(test)]
mod tests;
