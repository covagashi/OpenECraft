use cadmpeg_ir::products::{AssemblyGraph, Occurrence, OccurrenceParent, ProductDefinition, PrototypeReference};
use cadmpeg_ir::topology::{Body, BodyKind};
use cadmpeg_ir::transform::Transform;
use cadmpeg_ir::geometry::CurveGeometry;
use cadmpeg_ir::math::{Point3 as IrPoint, Vector3 as IrVector};
use cadmpeg_ir::CadIr;
use monstertruck_io::cadmpeg::{to_bodies, ImportedBody};
use monstertruck_meshing::prelude::*;
use openecraft_parts::import3d::ImportOptions;
use openecraft_parts::Mesh3d;
use std::collections::{HashMap, HashSet};

use super::{body_shells, mesh_shells_with, Missing, Placed};

fn matrix(t: &Transform) -> Matrix4 {
    let r = &t.rows;
    Matrix4::new(
        r[0][0], r[1][0], r[2][0], r[3][0], r[0][1], r[1][1], r[2][1], r[3][1], r[0][2], r[1][2], r[2][2], r[3][2], r[0][3], r[1][3], r[2][3], r[3][3],
    )
}

/// The number of a STEP entity reference (`#123`, also in an id, where the body of one shell
/// of several is `#123-shell-124`).
fn entity(reference: &str) -> Option<u64> {
    let (_, n) = reference.rsplit_once('#')?;
    n.split('-').next()?.parse().ok()
}

/// The entities of a STEP file by number: the type (empty for a complex entity) and
/// the entities it refers to, in order.
type Entities = HashMap<u64, (String, Vec<u64>)>;

fn entities(text: &str) -> Entities {
    let mut entities = Entities::new();
    let (mut start, mut quoted) = (0, false);
    for (i, c) in text.char_indices() {
        match c {
            '\'' => quoted = !quoted,
            ';' if !quoted => {
                let statement = text[start..i].trim();
                start = i + 1;
                let Some((id, body)) = statement.strip_prefix('#').and_then(|s| s.split_once('=')) else { continue };
                let (Ok(id), body) = (id.trim().parse::<u64>(), body.trim()) else { continue };
                let kind: String = body.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
                let refs = body.split('#').skip(1).filter_map(|r| r.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()).collect();
                entities.insert(id, (kind, refs));
            }
            _ => {}
        }
    }
    entities
}

fn of_kind<'a>(entities: &'a Entities, kind: &'static str) -> impl Iterator<Item = (u64, &'a Vec<u64>)> {
    entities.iter().filter(move |(_, (k, _))| k == kind).map(|(id, (_, refs))| (*id, refs))
}

/// The items of a representation; its last reference is its context.
fn items(entities: &Entities, representation: u64) -> &[u64] {
    entities.get(&representation).and_then(|(_, refs)| refs.split_last()).map_or(&[], |(_, items)| items)
}

/// The representations of the shape of each product definition (by its entity number).
fn definition_representations(entities: &Entities) -> HashMap<u64, Vec<u64>> {
    let mut of_shape: HashMap<u64, Vec<u64>> = HashMap::new();
    for (_, refs) in of_kind(entities, "SHAPE_DEFINITION_REPRESENTATION") {
        if let [shape, rep, ..] = refs[..] {
            of_shape.entry(shape).or_default().push(rep);
        }
    }
    let mut out: HashMap<u64, Vec<u64>> = HashMap::new();
    for (shape, refs) in of_kind(entities, "PRODUCT_DEFINITION_SHAPE") {
        if let (Some(&definition), Some(reps)) = (refs.first(), of_shape.get(&shape)) {
            out.entry(definition).or_default().extend(reps);
        }
    }
    out
}

/// The uses of a part in an assembly (`NEXT_ASSEMBLY_USAGE_OCCURRENCE`, by entity
/// number) whose transformation is written from the placement in the assembly to the
/// origin of the part, as SolidWorks does. `ITEM_DEFINED_TRANSFORMATION` does not say
/// which of its two items is which, the representations they are items of do: the
/// placement is one of the assembly, the origin one of the part (others take both from
/// the assembly, or the origin first).
fn reversed_placements(entities: &Entities) -> HashSet<u64> {
    let representations = definition_representations(entities);
    let kind = |id: &u64| entities.get(id).map_or("", |(kind, _)| kind.as_str());
    let refs = |id: &u64| entities.get(id).map_or(&[][..], |(_, refs)| refs.as_slice());
    let items_of = |definition: &u64| -> HashSet<u64> { representations.get(definition).into_iter().flatten().flat_map(|r| items(entities, *r)).copied().collect() };
    let mut out = HashSet::new();
    for (_, shown) in of_kind(entities, "CONTEXT_DEPENDENT_SHAPE_REPRESENTATION") {
        let [relation, shape, ..] = shown[..] else { continue };
        let Some(usage) = refs(&shape).iter().find(|r| kind(r) == "NEXT_ASSEMBLY_USAGE_OCCURRENCE") else { continue };
        let Some(transformation) = refs(&relation).iter().find(|r| kind(r) == "ITEM_DEFINED_TRANSFORMATION") else { continue };
        let ([assembly, part, ..], [first, second, ..]) = (refs(usage), refs(transformation)) else { continue };
        let (of_assembly, of_part) = (items_of(assembly), items_of(part));
        if of_assembly.contains(first) && of_part.contains(second) && !(of_part.contains(first) && of_assembly.contains(second)) {
            out.insert(*usage);
        }
    }
    out
}

/// The solids and surface models of each product (by the entity number of its
/// `PRODUCT`) as the file links them: product definition, its shape, the shape's
/// representation and the representations related to that one without a placement
/// (`SHAPE_REPRESENTATION_RELATIONSHIP`, as CADENAS and CATIA write them).
fn representation_links(entities: &Entities) -> HashMap<u64, Vec<u64>> {
    // Product → its formation → definition → shape → representations.
    let formations: HashMap<u64, u64> = entities.iter().filter(|(_, (k, _))| k.starts_with("PRODUCT_DEFINITION_FORMATION")).filter_map(|(id, (_, refs))| Some((*refs.last()?, *id))).collect();
    let definitions: HashMap<u64, u64> = of_kind(entities, "PRODUCT_DEFINITION").filter_map(|(id, refs)| Some((*refs.first()?, id))).collect();
    let representations = definition_representations(entities);
    let mut related: HashMap<u64, Vec<u64>> = HashMap::new();
    for (_, refs) in of_kind(entities, "SHAPE_REPRESENTATION_RELATIONSHIP") {
        if let [a, b, ..] = refs[..] {
            related.entry(a).or_default().push(b);
            related.entry(b).or_default().push(a);
        }
    }
    let mut out = HashMap::new();
    for (&product, &formation) in &formations {
        let Some(mut reps) = definitions.get(&formation).and_then(|d| representations.get(d)).cloned() else { continue };
        let mut i = 0;
        while i < reps.len() {
            for &r in related.get(&reps[i]).into_iter().flatten() {
                if !reps.contains(&r) {
                    reps.push(r);
                }
            }
            i += 1;
        }
        out.insert(product, reps.iter().flat_map(|r| items(entities, *r)).copied().collect());
    }
    out
}

/// All shells of the solids and surface models with their placements: one per use
/// in the assembly structure; bodies of no product where they are. Uses of a product
/// whose name `skip` accepts are left out with everything below them. A product
/// the decoder left without solids gets those of [`representation_links`]. Also gives the
/// number of faces the file lists that are in none of the shells.
fn placed_shells(ir: &CadIr, entities: &Entities, skip: &dyn Fn(&str) -> bool) -> Result<(Vec<Placed>, usize), String> {
    let links = representation_links(entities);
    let mut uses: HashMap<_, Vec<Matrix4>> = HashMap::new();
    let mut left_out = HashSet::new();
    let owned: HashSet<_> = ir.model.product_definitions.iter().flat_map(|p| &p.bodies).collect();
    let bodies_of = |p: &ProductDefinition| -> Vec<_> {
        if !p.bodies.is_empty() {
            return p.bodies.clone();
        }
        let items = p.native_ref.as_deref().and_then(entity).and_then(|n| links.get(&n)).map_or(&[][..], Vec::as_slice);
        ir.model.bodies.iter().filter(|b| !owned.contains(&b.id) && entity(b.id.as_str()).is_some_and(|n| items.contains(&n))).map(|b| b.id.clone()).collect()
    };
    if let Ok(graph) = AssemblyGraph::new(&ir.model.occurrences) {
        let definition = |o: &Occurrence| match &o.prototype {
            PrototypeReference::Local { definition } => ir.model.product_definitions.iter().find(|p| &p.id == definition),
            _ => None,
        };
        let named = |o: &Occurrence| {
            let product = definition(o).into_iter().flat_map(|p| [&p.label, &p.source_name, &p.part_number]);
            [&o.name].into_iter().chain(product).flatten().any(|name| skip(name))
        };
        let skipped = |o: &Occurrence| {
            let mut at = Some(o);
            while let Some(o) = at {
                if named(o) {
                    return true;
                }
                at = match &o.parent {
                    OccurrenceParent::Occurrence { occurrence } => graph.occurrence(occurrence),
                    OccurrenceParent::Root => None,
                };
            }
            false
        };
        for occurrence in &ir.model.occurrences {
            let Some(product) = definition(occurrence) else { continue };
            let bodies = bodies_of(product);
            if skipped(occurrence) {
                left_out.extend(bodies);
                continue;
            }
            let placement = graph.resolved_transform(&occurrence.id).map_or(Matrix4::identity(), |t| matrix(&t));
            for body in bodies {
                uses.entry(body).or_default().push(placement);
            }
        }
    }
    let keep = |b: &Body| uses.contains_key(&b.id) || !left_out.contains(&b.id);
    let skipped = ir.model.bodies.iter().filter(|b| !keep(b)).filter_map(|b| entity(b.id.as_str())).collect();
    let mut out = Vec::new();
    let mut read: HashMap<u64, usize> = HashMap::new();
    for (body, imported) in convert(ir, &keep)? {
        let placements = uses.get(&body.id).cloned().unwrap_or_else(|| vec![Matrix4::identity()]);
        for shell in body_shells(imported) {
            if let Some(id) = entity(body.id.as_str()) {
                *read.entry(id).or_default() += shell.faces.len();
            }
            out.push((shell, placements.clone()));
        }
    }
    Ok((out, missing_faces(entities, &read, &skipped)))
}

/// How many faces the bodies of the file list that are not among those `read` of each. The
/// decoder and the conversion leave out bodies and faces without an error.
fn missing_faces(entities: &Entities, read: &HashMap<u64, usize>, skipped: &HashSet<u64>) -> usize {
    let kinds = ["MANIFOLD_SOLID_BREP", "BREP_WITH_VOIDS", "SHELL_BASED_SURFACE_MODEL"];
    let mut bodies: Vec<u64> = kinds.into_iter().flat_map(|kind| of_kind(entities, kind)).map(|(id, _)| id).filter(|id| !skipped.contains(id)).collect();
    // A second body of the same shells is not decoded: count each shell with the body read.
    bodies.sort_by_key(|id| (!read.contains_key(id), *id));
    let mut seen = HashSet::new();
    bodies.into_iter().map(|id| listed_faces(entities, id, &mut seen).saturating_sub(read.get(&id).copied().unwrap_or(0))).sum()
}

/// How many faces the shells of a body list that are not `seen` yet.
fn listed_faces(entities: &Entities, body: u64, seen: &mut HashSet<u64>) -> usize {
    let (mut pending, mut count) = (vec![body], 0);
    while let Some(id) = pending.pop() {
        let Some((kind, refs)) = entities.get(&id).filter(|_| seen.insert(id)) else { continue };
        match kind.as_str() {
            "CLOSED_SHELL" | "OPEN_SHELL" => count += refs.len(),
            _ => pending.extend(refs),
        }
    }
    count
}

/// Converts the bodies `keep` accepts. A body `cadmpeg` cannot convert (e.g. a
/// circular edge without parameter range) fails the conversion of all, so they are
/// then converted one by one and those that fail are left out.
fn convert<'a>(ir: &'a CadIr, keep: &dyn Fn(&Body) -> bool) -> Result<Vec<(&'a Body, ImportedBody)>, String> {
    let bodies: Vec<&Body> = ir.model.bodies.iter().filter(|b| keep(b)).collect();
    let mut part = None;
    let all = if bodies.len() == ir.model.bodies.len() {
        to_bodies(ir, "STEP")
    } else {
        let ir = part.insert(ir.clone());
        ir.model.bodies = bodies.iter().map(|&b| b.clone()).collect();
        to_bodies(ir, "STEP")
    };
    let error = match all {
        Ok(converted) => return Ok(bodies.into_iter().zip(converted).collect()),
        Err(e) => format!("STEP file: {e}"),
    };
    let one = part.get_or_insert_with(|| ir.clone());
    let mut out = Vec::new();
    for body in bodies {
        one.model.bodies = vec![body.clone()];
        if let Some(converted) = to_bodies(one, "STEP").ok().and_then(|mut c| c.pop()) {
            out.push((body, converted));
        }
    }
    if out.is_empty() {
        return Err(error);
    }
    Ok(out)
}

/// STEP gives the arc of a circular edge by its vertices only, which `cadmpeg` does
/// not convert. Its edges run along their curve (it swaps the vertices of edges against
/// the sense of the curve), so the arc runs counter-clockwise about the axis from the
/// start to the end vertex; a closed edge goes once round.
fn fill_arc_ranges(ir: &mut CadIr) {
    let dot = |a: IrVector, b: IrVector| a.x * b.x + a.y * b.y + a.z * b.z;
    let scale = |a: IrVector, k: f64| IrVector { x: a.x * k, y: a.y * k, z: a.z * k };
    let minus = |a: IrVector, b: IrVector| IrVector { x: a.x - b.x, y: a.y - b.y, z: a.z - b.z };
    let unit = |a: IrVector| scale(a, 1.0 / dot(a, a).sqrt());
    let points: HashMap<_, _> = ir.model.points.iter().map(|p| (&p.id, p.position)).collect();
    let vertices: HashMap<_, _> = ir.model.vertices.iter().filter_map(|v| Some((&v.id, *points.get(&v.point)?))).collect();
    let circles: HashMap<_, _> = ir
        .model
        .curves
        .iter()
        .filter_map(|c| match &c.geometry {
            CurveGeometry::Circle { center, axis, ref_direction, .. } => {
                let z = unit(*axis);
                let x = unit(minus(*ref_direction, scale(z, dot(*ref_direction, z))));
                let y = IrVector { x: z.y * x.z - z.z * x.y, y: z.z * x.x - z.x * x.z, z: z.x * x.y - z.y * x.x };
                Some((&c.id, (*center, x, y)))
            }
            _ => None,
        })
        .filter(|(_, (_, x, y))| [x.x, x.y, x.z, y.x, y.y, y.z].iter().all(|v| v.is_finite()))
        .collect();
    let mut ranges = Vec::new();
    for (k, edge) in ir.model.edges.iter().enumerate().filter(|(_, e)| e.param_range.is_none()) {
        let Some(&(c, x, y)) = edge.curve.as_ref().and_then(|id| circles.get(id)) else { continue };
        let (Some(&a), Some(&b)) = (vertices.get(&edge.start), vertices.get(&edge.end)) else { continue };
        let angle = |p: IrPoint| {
            let d = IrVector { x: p.x - c.x, y: p.y - c.y, z: p.z - c.z };
            dot(d, y).atan2(dot(d, x))
        };
        let (start, mut end) = (angle(a), angle(b));
        if edge.start == edge.end || end <= start + 1e-9 {
            end += std::f64::consts::TAU;
        }
        ranges.push((k, [start, end]));
    }
    for (k, range) in ranges {
        ir.model.edges[k].param_range = Some(range);
    }
}

/// Reads a STEP file into a mesh in mm without the products whose name `skip` accepts
/// (and everything they are assembled from), e.g. the keep-out bodies of an enclosure.
pub(super) fn read(bytes: &[u8], skip: &dyn Fn(&str) -> bool, options: &ImportOptions) -> Result<(Mesh3d, Missing), String> {
    let mut ir = monstertruck_io::cadmpeg::step::decode_to_ir(&mut std::io::Cursor::new(bytes))
        .map_err(|e| format!("not a readable STEP file: {e}"))?;
    ir.model.bodies.retain(|b| matches!(b.kind, BodyKind::Solid | BodyKind::Sheet));
    if ir.model.bodies.is_empty() {
        return Err("the STEP file contains no solids or surface models".into());
    }
    fill_arc_ranges(&mut ir);
    let entities = entities(&String::from_utf8_lossy(bytes));
    // cadmpeg reads every placement from the first item to the second.
    let reversed = reversed_placements(&entities);
    for occurrence in &mut ir.model.occurrences {
        if occurrence.native_ref.as_deref().and_then(entity).is_some_and(|usage| reversed.contains(&usage)) {
            occurrence.transform = occurrence.transform.try_inverse_affine().unwrap_or(occurrence.transform);
        }
    }
    let (shells, left_out) = placed_shells(&ir, &entities, skip)?;
    // cadmpeg converts lengths to millimetres while decoding; it reads a file without a
    // length unit in millimetres: in the unit of the settings, scaled before the mesh
    // merges its corners, which are compared in millimetres.
    let unitless = !String::from_utf8_lossy(bytes).contains("LENGTH_UNIT");
    let unit = if unitless { options.unit.mm() } else { 1.0 };
    let (mesh, missing) = mesh_shells_with(&shells, unit, &[], options.tessellation.factor())?;
    Ok((mesh, Missing { faces: left_out + missing, ..Default::default() }))
}


#[cfg(test)]
mod tests;
