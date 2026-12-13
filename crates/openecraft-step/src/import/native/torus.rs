//! Self-intersecting tori as surfaces of revolution.
//!
//! A torus whose minor radius exceeds its major radius (a spindle torus, written as
//! `DEGENERATE_TOROIDAL_SURFACE` or as `TOROIDAL_SURFACE` with such radii) is refused by
//! monstertruck, because recovering its torus parameters is ambiguous where the surface
//! passes through itself. CADENAS writes them for blends, so Rittal's enclosures lost a
//! face per body and fell back to the cadmpeg reader. The same surface is the revolution
//! of its tube circle about the torus axis, which monstertruck reads and trims by the
//! face's edges; the record is replaced by that `SURFACE_OF_REVOLUTION`.

use super::*;

type Vec3 = [f64; 3];

/// Replaces the tori monstertruck refuses for their radii by surfaces of revolution;
/// returns how many were replaced.
pub(super) fn spindles_as_revolutions(exchange: &mut Exchange) -> usize {
    revolve(exchange, refused)
}

/// The radii monstertruck refuses as a self-intersecting torus (its predicate in
/// `refuse_degenerate_torus`), when both are finite and the minor one is positive.
fn refused(major: f64, minor: f64) -> bool {
    major.is_finite()
        && minor.is_finite()
        && minor > 0.0
        && (major <= 0.0 || minor - major > TOLERANCE * (major + minor))
}

pub(super) fn revolve(exchange: &mut Exchange, which: impl Fn(f64, f64) -> bool) -> usize {
    let records: HashMap<u64, &Record> = exchange
        .data
        .iter()
        .flat_map(|d| &d.entities)
        .filter_map(|e| match e {
            EntityInstance::Simple { id, record } => Some((*id, record)),
            EntityInstance::Complex { .. } => None,
        })
        .collect();
    let mut next = exchange
        .data
        .iter()
        .flat_map(|d| &d.entities)
        .map(|e| match e {
            EntityInstance::Simple { id, .. } | EntityInstance::Complex { id, .. } => *id,
        })
        .max()
        .unwrap_or(0);
    let mut replaced = Vec::new();
    let mut added = Vec::new();
    for (&id, record) in &records {
        if record.name != "DEGENERATE_TOROIDAL_SURFACE" && record.name != "TOROIDAL_SURFACE" {
            continue;
        }
        let p = list(&record.parameter);
        let (Some(major), Some(minor)) = (p.get(2).and_then(number), p.get(3).and_then(number))
        else {
            continue;
        };
        if !which(major, minor) {
            continue;
        }
        let Some((location, z, x)) = p.get(1).and_then(|p| placement(&records, p)) else {
            continue;
        };
        let y = cross(z, x);
        let mut add = |name: &str, parameter: Vec<Parameter>| {
            next += 1;
            added.push(EntityInstance::Simple {
                id: next,
                record: Record {
                    name: name.into(),
                    parameter: Parameter::List(parameter),
                },
            });
            Parameter::Ref(Name::Entity(next))
        };
        let label = || Parameter::String(String::new());
        let point = |v: Vec3| Parameter::List(v.map(Parameter::Real).to_vec());
        // The tube circle in the plane of x and the axis, centred `major` along x. Its
        // normal x × z makes it run from x towards z, so that the revolution about z
        // has the torus normal, away from the tube's centre line.
        let centre = add(
            "CARTESIAN_POINT",
            vec![label(), point(add_scaled(location, x, major))],
        );
        let normal = add("DIRECTION", vec![label(), point(y.map(|c| -c))]);
        let start = add("DIRECTION", vec![label(), point(x)]);
        let frame = add("AXIS2_PLACEMENT_3D", vec![label(), centre, normal, start]);
        let circle = add("CIRCLE", vec![label(), frame, Parameter::Real(minor)]);
        let origin = add("CARTESIAN_POINT", vec![label(), point(location)]);
        let axis = add("DIRECTION", vec![label(), point(z)]);
        let axis = add("AXIS1_PLACEMENT", vec![label(), origin, axis]);
        let name = p.first().cloned().unwrap_or_else(label);
        replaced.push((id, vec![name, circle, axis]));
    }
    let count = replaced.len();
    let replaced: HashMap<u64, Vec<Parameter>> = replaced.into_iter().collect();
    for entity in exchange.data.iter_mut().flat_map(|d| &mut d.entities) {
        if let EntityInstance::Simple { id, record } = entity {
            if let Some(parameter) = replaced.get(id) {
                record.name = "SURFACE_OF_REVOLUTION".into();
                record.parameter = Parameter::List(parameter.clone());
            }
        }
    }
    if let Some(data) = exchange.data.last_mut() {
        data.entities.extend(added);
    }
    count
}

/// The location, axis and reference direction of an `AXIS2_PLACEMENT_3D`, the axis and
/// the reference direction normalised and made perpendicular.
fn placement(records: &HashMap<u64, &Record>, p: &Parameter) -> Option<(Vec3, Vec3, Vec3)> {
    let get = |p: &Parameter, kind: &str| {
        let record = records.get(&reference(p)?)?;
        (record.name == kind).then(|| list(&record.parameter))
    };
    let vector = |p: &Parameter, kind: &str| -> Option<Vec3> {
        let v = list(get(p, kind)?.get(1)?);
        Some([number(v.first()?)?, number(v.get(1)?)?, number(v.get(2)?)?])
    };
    let p = get(p, "AXIS2_PLACEMENT_3D")?;
    let location = vector(p.get(1)?, "CARTESIAN_POINT")?;
    let z = match p.get(2) {
        Some(Parameter::NotProvided) | None => [0.0, 0.0, 1.0],
        Some(p) => normalize(vector(p, "DIRECTION")?)?,
    };
    let x = match p.get(3) {
        Some(Parameter::NotProvided) | None => None,
        Some(p) => Some(vector(p, "DIRECTION")?),
    };
    // ISO 10303-42 `first_proj_axis`: the reference direction projected onto the plane
    // normal to the axis, or a default one when it is missing or parallel to it.
    let project = |d: Vec3| normalize(add_scaled(d, z, -dot(d, z)));
    let x = x
        .and_then(project)
        .or_else(|| project([1.0, 0.0, 0.0]))
        .or_else(|| project([0.0, 1.0, 0.0]))?;
    Some((location, z, x))
}

fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn add_scaled(a: Vec3, b: Vec3, s: f64) -> Vec3 {
    [a[0] + b[0] * s, a[1] + b[1] * s, a[2] + b[2] * s]
}
fn normalize(v: Vec3) -> Option<Vec3> {
    let length = dot(v, v).sqrt();
    (length.is_finite() && length > 1e-12).then(|| v.map(|c| c / length))
}

#[cfg(test)]
mod tests;
