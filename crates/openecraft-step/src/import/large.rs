//! Surfaces too large for the tessellation.
//!
//! monstertruck divides the chord tolerance by the radius of a circle and panics when the
//! quotient is below [`TOLERANCE`], so for radii over 10⁶ tolerances. A shell is at most 500
//! tolerances across ([`super::TOLERANCES`]): over its extent so large a circle departs from
//! a line, and a torus from a cylinder or a plane, by less than the tolerance, and they are
//! replaced by these. Catching the panic would not do, the browser cannot.
//!
//! It also takes points less than [`TOLERANCE`] apart in the parameters of a surface for one.
//! Around a cylinder these are radians: from some radius on it loses faces or does not end.
//! Such a surface is replaced by its tangent plane from a radius of [`FLAT`] shells on.

use super::*;
use monstertruck_modeling::{Curve, Line, Plane, Processor, RevolutionSurface, Surface, Torus};
use std::borrow::Cow;

/// The smallest tolerance of a tessellation: a little over [`TOLERANCE`], as the scale of a
/// rotation matrix is 1 only up to rounding.
pub(super) const FLOOR: f64 = TOLERANCE * 1.001;

/// The radius, in sizes of the shell, from which a curved surface is a plane over the shell: it
/// departs from its tangent plane by at most size / (2 * FLAT), a quarter of the finest
/// tolerance, and [`TOLERANCE`] radians of it are half that tolerance at most.
const FLAT: f64 = 1000.0;

/// The plane through `at` along the surface, whose normal at a point is `normal` up to the
/// sign; that is taken from the surface at the parameters `(u, v)`.
fn tangent(
    surface: &impl ParametricSurface3D,
    (u, v): (f64, f64),
    at: Point3,
    normal: impl Fn(Point3) -> Vector3,
) -> Option<Plane> {
    let same = surface.normal(u, v).dot(normal(surface.evaluate(u, v))) > 0.0;
    let n = normal(at).normalize() * if same { 1.0 } else { -1.0 };
    let off = if n.x.abs() < 0.6 {
        Vector3::unit_x()
    } else {
        Vector3::unit_y()
    };
    let along = n.cross(off).normalize();
    let plane = Plane::new(at, at + along, at + n.cross(along));
    // Not a number where the surface has no normal.
    (n.magnitude2() > 0.5).then_some(plane)
}

/// The plane for a face through `at` on a line revolved, a cylinder or a cone, when its radius
/// there is too large for a shell of the size `size`.
pub(super) fn revolved<C: ParametricCurve3D + BoundedCurve>(
    surface: &Processor<RevolutionSurface<C>, Matrix4>,
    at: Point3,
    size: f64,
) -> Option<Plane> {
    let (entity, matrix) = (surface.entity(), surface.transform());
    let origin = matrix.transform_point(entity.origin());
    let axis = matrix.transform_vector(entity.axis()).normalize();
    let radial = |p: Point3| (p - origin) - axis * (p - origin).dot(axis);
    if radial(at).magnitude() <= FLAT * size {
        return None;
    }
    let line = entity.entity_curve();
    let (start, end) = line.range_tuple();
    let radius = |t: f64| radial(matrix.transform_point(line.evaluate(t)));
    // The line may start at the apex of a cone, which has no radial direction.
    let t = if radius(start).magnitude() < radius(end).magnitude() {
        end
    } else {
        start
    };
    let direction = matrix.transform_vector(line.derivative(t));
    let (along, out) = (direction.dot(axis), direction.dot(radius(t).normalize()));
    // An inverted surface has its parameters swapped: t is along the line or the angle.
    tangent(surface, (t, t), at, |p| {
        radial(p).normalize() * along - axis * out
    })
}

/// Whether a face through `at` on a curve revolved, no plane, is too far from the axis for a
/// shell of the size `size`: it spans less than 100 times [`TOLERANCE`] radians.
pub(super) fn too_far<C>(
    surface: &Processor<RevolutionSurface<C>, Matrix4>,
    at: Point3,
    size: f64,
) -> bool {
    let (entity, matrix) = (surface.entity(), surface.transform());
    let origin = matrix.transform_point(entity.origin());
    let axis = matrix.transform_vector(entity.axis()).normalize();
    (at - origin).cross(axis).magnitude() * 100.0 * TOLERANCE > size
}

/// The plane for a face through `at` on a sphere about `centre`, placed as `surface` is.
pub(super) fn sphere<S>(
    surface: &Processor<S, Matrix4>,
    centre: Point3,
    at: Point3,
    size: f64,
) -> Option<Plane>
where
    Processor<S, Matrix4>: ParametricSurface3D,
{
    let centre = surface.transform().transform_point(centre);
    if at.distance(centre) <= FLAT * size {
        return None;
    }
    tangent(surface, (0.5, 0.5), at, |p| p - centre)
}

/// The plane for a face through `at` on an ellipse, the unit circle placed by `matrix`,
/// extruded along `vector`.
pub(super) fn extruded(
    surface: &(impl ParametricSurface3D + BoundedSurface),
    matrix: &Matrix4,
    vector: Vector3,
    at: Point3,
    size: f64,
) -> Option<Plane> {
    let axes = [matrix[0], matrix[1]].map(|axis| axis.truncate().magnitude());
    let (short, long) = (axes[0].min(axes[1]), axes[0].max(axes[1]));
    // The least radius of curvature of the ellipse.
    if short * short / long <= FLAT * size {
        return None;
    }
    let inverse = matrix.invert()?;
    let local = inverse.transform_vector(vector);
    let normal = |p: Point3| {
        let p = inverse.transform_point(p).to_vec();
        let p = p - local * (p.z / local.z);
        let along = Vector3::new(-p.y, p.x, 0.0);
        matrix.transform_vector(along).cross(vector)
    };
    tangent(surface, (surface.range_tuple().0 .0, 0.0), at, normal)
}

/// Whether the corners of a face are on the plane within the tolerance.
pub(super) fn holds(
    plane: &Plane,
    mut corners: impl Iterator<Item = Point3>,
    tolerance: f64,
) -> bool {
    let normal = plane.normal();
    corners.all(|p| (p - plane.origin()).dot(normal).abs() <= tolerance)
}

/// The surface that replaces a torus, its cylinder with the curve type `C` of the reader.
pub(super) enum Flat<C> {
    Plane(Plane),
    Cylinder(Processor<RevolutionSurface<C>, Matrix4>),
}

/// The least tolerance for circles of the radius `radius` placed by `matrix`.
fn least(radius: f64, matrix: &Matrix4) -> f64 {
    let axes = (0..3).map(|i| matrix[i].truncate().magnitude());
    radius * axes.fold(0.0, f64::max) * FLOOR
}

/// The surface to use for `torus` in a face through `at`: `Ok(None)` for the torus itself,
/// `Err` when there is none.
pub(super) fn torus<C: From<Line<Point3>>>(
    torus: &Processor<Torus, Matrix4>,
    at: Option<Point3>,
    tolerance: f64,
) -> Result<Option<Flat<C>>, ()>
where
    Processor<RevolutionSurface<C>, Matrix4>: Transformed<Matrix4> + Invertible,
{
    let (entity, matrix) = (torus.entity(), torus.transform());
    let (major, minor) = (entity.large_radius(), entity.small_radius());
    let resolved = |radius: f64| tolerance >= least(radius, matrix);
    if resolved(major + minor) {
        return Ok(None);
    }
    let inverse = matrix.invert().ok_or(())?;
    let p = inverse.transform_point(at.ok_or(())?) - entity.center();
    let radial = Vector3::new(p.x, p.y, 0.0).normalize();
    let centre = entity.center() + radial * major;
    let out = (p - radial * major).normalize();
    // Not a number on the axis or in the middle of the tube.
    if !(radial.magnitude2() > 0.5 && out.magnitude2() > 0.5) {
        return Err(());
    }
    let along = Vector3::new(-radial.y, radial.x, 0.0);
    let start = centre + out * minor;
    let mut flat = if resolved(minor) {
        let line = Line(start, start + along);
        let cylinder = RevolutionSurface::by_revolution(C::from(line), centre, along);
        let mut cylinder = Processor::new(cylinder);
        cylinder.invert();
        Flat::Cylinder(cylinder)
    } else {
        Flat::Plane(Plane::new(start, start + along, start + out.cross(along)))
    };
    match &mut flat {
        Flat::Plane(plane) => plane.transform_by(*matrix),
        Flat::Cylinder(cylinder) => cylinder.transform_by(*matrix),
    }
    Ok(Some(flat))
}

/// The shell with the surfaces too large for it replaced, and the tolerance to tessellate it with:
/// `relative` to its size by the vertices, more if one of its tori needs it.
pub(super) fn flatten(shell: &ImportedSheet, relative: f64) -> (Cow<'_, ImportedSheet>, f64) {
    let mut extent: BoundingBox<Point3> = shell.vertices.iter().collect();
    let mut tolerance = (extent.diameter() * relative).max(FLOOR);
    let mut shell = Cow::Borrowed(shell);
    let curved = |surface: &_| {
        matches!(
            surface,
            Surface::ToroidalSurface(_)
                | Surface::RevolutionSurface(_)
                | Surface::SphericalSurface(_)
        )
    };
    if !shell.faces.iter().any(|f| curved(&f.surface)) {
        return (shell, tolerance);
    }
    // The vertices alone do not tell the size of a whole ring, which has one.
    for edge in &shell.edges {
        let (a, b) = edge.curve.range_tuple();
        (1..16).for_each(|i| extent.push(edge.curve.evaluate(a + (b - a) * i as f64 / 16.0)));
    }
    let size = extent.diameter();
    let reach = (size * relative).max(FLOOR);
    for i in 0..shell.faces.len() {
        let face = &shell.faces[i];
        let edges = face.boundaries.iter().flatten();
        let mut corners = edges.map(|e| shell.vertices[shell.edges[e.index].vertices.0]);
        let at = corners.clone().next();
        let Surface::ToroidalSurface(whole) = &face.surface else {
            let plane = at.and_then(|at| match &face.surface {
                Surface::RevolutionSurface(s) => match s.entity().entity_curve() {
                    Curve::Line(_) => revolved(s, at, size),
                    _ => None,
                },
                Surface::SphericalSurface(s) => sphere(s, s.entity().center(), at, size),
                _ => None,
            });
            if let Some(plane) = plane.filter(|plane| holds(plane, &mut corners, reach)) {
                shell.to_mut().faces[i].surface = Surface::Plane(plane);
            }
            continue;
        };
        match torus(whole, at, reach) {
            Ok(Some(flat)) => {
                shell.to_mut().faces[i].surface = match flat {
                    Flat::Plane(plane) => Surface::Plane(plane),
                    Flat::Cylinder(cylinder) => Surface::RevolutionSurface(cylinder),
                }
            }
            _ => {
                let radius = whole.entity().large_radius() + whole.entity().small_radius();
                tolerance = tolerance.max(least(radius, whole.transform()));
            }
        }
    }
    (shell, tolerance)
}

#[cfg(test)]
mod tests;
