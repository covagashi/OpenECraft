use super::*;
use monstertruck_io::step::load::{
    convert::StepCompressedTrimmedShell,
    report::{LossCategory, LossReason},
    step_geometry::Surface,
    step_p21::{
        self,
        ast::{EntityInstance, Exchange, Name, Parameter, Record},
        tables::{EntityTable, IntoOwned, PlaceHolder},
    },
    ItemDefinedTransformationHolder, SurfaceAnyHolder, Table,
};
use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap, HashSet};

mod color;
mod torus;

struct PaintedShell {
    geometry: StepCompressedTrimmedShell,
    colors: Vec<Option<[u8; 3]>>,
}

struct Source<'a> {
    records: BTreeMap<u64, Vec<&'a Record>>,
    /// Ids of the records of each entity name, ascending.
    kinds: HashMap<&'a str, Vec<u64>>,
    /// `NEXT_ASSEMBLY_USAGE_OCCURRENCE`s by their parent product definition.
    usages: HashMap<u64, Vec<u64>>,
    /// The first `CONTEXT_DEPENDENT_SHAPE_REPRESENTATION` relation of each usage.
    placements: HashMap<u64, u64>,
    /// Shape representations related without a transformation, both ways.
    links: HashMap<u64, Vec<u64>>,
}

fn list(p: &Parameter) -> &[Parameter] {
    match p {
        Parameter::List(v) => v,
        _ => &[],
    }
}
fn reference(p: &Parameter) -> Option<u64> {
    match p {
        Parameter::Ref(Name::Entity(id)) => Some(*id),
        _ => None,
    }
}
fn string(p: &Parameter) -> Option<&str> {
    match p {
        Parameter::String(v) | Parameter::Enumeration(v) => Some(v),
        _ => None,
    }
}
fn number(p: &Parameter) -> Option<f64> {
    match p {
        Parameter::Real(v) => Some(*v),
        Parameter::Integer(v) => Some(*v as f64),
        Parameter::Typed { parameter, .. } => number(parameter),
        _ => None,
    }
}

impl<'a> Source<'a> {
    fn new(entities: impl Iterator<Item = &'a EntityInstance>) -> Self {
        let records = entities
            .map(|e| match e {
                EntityInstance::Simple { id, record } => (*id, vec![record]),
                EntityInstance::Complex { id, subsuper } => (*id, subsuper.0.iter().collect()),
            })
            .collect::<BTreeMap<u64, Vec<&'a Record>>>();
        let mut kinds: HashMap<&'a str, Vec<u64>> = HashMap::new();
        for (&id, parts) in &records {
            for record in parts {
                kinds.entry(record.name.as_str()).or_default().push(id);
            }
        }
        let mut source = Self {
            records,
            kinds,
            usages: HashMap::new(),
            placements: HashMap::new(),
            links: HashMap::new(),
        };
        let mut usages: HashMap<u64, Vec<u64>> = HashMap::new();
        for (id, p) in source.all("NEXT_ASSEMBLY_USAGE_OCCURRENCE") {
            if let Some(parent) = p.get(3).and_then(reference) {
                usages.entry(parent).or_default().push(id);
            }
        }
        let mut placements = HashMap::new();
        for (_, p) in source.all("CONTEXT_DEPENDENT_SHAPE_REPRESENTATION") {
            let usage = p
                .get(1)
                .and_then(reference)
                .and_then(|shape| source.part(shape, "PRODUCT_DEFINITION_SHAPE"))
                .and_then(|shape| shape.get(2))
                .and_then(reference);
            if let (Some(usage), Some(relation)) = (usage, p.first().and_then(reference)) {
                placements.entry(usage).or_insert(relation);
            }
        }
        let mut links: HashMap<u64, Vec<u64>> = HashMap::new();
        for (id, p) in source.all("SHAPE_REPRESENTATION_RELATIONSHIP") {
            if source
                .part(id, "REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION")
                .is_some()
            {
                continue;
            }
            if let [_, _, a, b, ..] = p {
                if let (Some(a), Some(b)) = (reference(a), reference(b)) {
                    links.entry(a).or_default().push(b);
                    links.entry(b).or_default().push(a);
                }
            }
        }
        source.usages = usages;
        source.placements = placements;
        source.links = links;
        source
    }
    fn part(&self, id: u64, kind: &str) -> Option<&[Parameter]> {
        self.records
            .get(&id)?
            .iter()
            .find(|r| r.name == kind)
            .map(|r| list(&r.parameter))
    }
    fn all<'s>(&'s self, kind: &'s str) -> impl Iterator<Item = (u64, &'s [Parameter])> + 's {
        self.kinds
            .get(kind)
            .into_iter()
            .flatten()
            .filter_map(move |&id| self.part(id, kind).map(|p| (id, p)))
    }
    fn usages(&self, parent: u64) -> impl Iterator<Item = (u64, &[Parameter])> + '_ {
        self.usages
            .get(&parent)
            .into_iter()
            .flatten()
            .filter_map(move |&id| {
                self.part(id, "NEXT_ASSEMBLY_USAGE_OCCURRENCE")
                    .map(|p| (id, p))
            })
    }
    fn representation(&self, id: u64) -> Option<&[Parameter]> {
        self.records
            .get(&id)?
            .iter()
            .find(|r| r.name == "SHAPE_REPRESENTATION" || r.name.ends_with("_SHAPE_REPRESENTATION"))
            .map(|r| list(&r.parameter))
    }
    fn items(&self, rep: u64) -> Vec<u64> {
        self.representation(rep)
            .and_then(|p| p.get(1))
            .map_or_else(Vec::new, |p| list(p).iter().filter_map(reference).collect())
    }
    fn shape_items(&self, rep: u64) -> Vec<u64> {
        let mut pending = vec![rep];
        let mut seen = HashSet::new();
        let mut items = Vec::new();
        while let Some(rep) = pending.pop() {
            if !seen.insert(rep) {
                continue;
            }
            items.extend(self.items(rep));
            pending.extend(self.links.get(&rep).into_iter().flatten());
        }
        items.sort_unstable();
        items.dedup();
        items
    }
    fn unit(&self, id: u64, active: &mut HashSet<u64>) -> Result<f64, String> {
        if active.len() >= 64 || !active.insert(id) {
            return Err("cyclic STEP length unit".into());
        }
        let result = if let Some(p) = self.part(id, "SI_UNIT") {
            if p.get(1).and_then(string) != Some("METRE") {
                return Err("unsupported STEP length unit".into());
            }
            let prefix = match p.first() {
                Some(Parameter::NotProvided) => 1.0,
                Some(Parameter::Enumeration(prefix)) if prefix == "EXA" => 1e18,
                Some(Parameter::Enumeration(prefix)) if prefix == "PETA" => 1e15,
                Some(Parameter::Enumeration(prefix)) if prefix == "TERA" => 1e12,
                Some(Parameter::Enumeration(prefix)) if prefix == "GIGA" => 1e9,
                Some(Parameter::Enumeration(prefix)) if prefix == "MEGA" => 1e6,
                Some(Parameter::Enumeration(prefix)) if prefix == "KILO" => 1e3,
                Some(Parameter::Enumeration(prefix)) if prefix == "HECTO" => 1e2,
                Some(Parameter::Enumeration(prefix)) if prefix == "DECA" => 1e1,
                Some(Parameter::Enumeration(prefix)) if prefix == "DECI" => 1e-1,
                Some(Parameter::Enumeration(prefix)) if prefix == "CENTI" => 1e-2,
                Some(Parameter::Enumeration(prefix)) if prefix == "MILLI" => 1e-3,
                Some(Parameter::Enumeration(prefix)) if prefix == "MICRO" => 1e-6,
                Some(Parameter::Enumeration(prefix)) if prefix == "NANO" => 1e-9,
                Some(Parameter::Enumeration(prefix)) if prefix == "PICO" => 1e-12,
                Some(Parameter::Enumeration(prefix)) if prefix == "FEMTO" => 1e-15,
                Some(Parameter::Enumeration(prefix)) if prefix == "ATTO" => 1e-18,
                _ => return Err("unsupported STEP SI prefix".into()),
            };
            prefix * 1000.0
        } else if let Some(factor) = self
            .part(id, "CONVERSION_BASED_UNIT")
            .and_then(|p| p.get(1))
            .and_then(reference)
        {
            let p = self
                .part(factor, "LENGTH_MEASURE_WITH_UNIT")
                .or_else(|| self.part(factor, "MEASURE_WITH_UNIT"))
                .ok_or("missing STEP unit conversion")?;
            let value = p
                .first()
                .and_then(number)
                .ok_or("invalid STEP unit conversion")?;
            let base = p
                .get(1)
                .and_then(reference)
                .ok_or("missing STEP base unit")?;
            value * self.unit(base, active)?
        } else {
            return Err("unsupported STEP length unit".into());
        };
        active.remove(&id);
        if !result.is_finite() || result <= 0.0 {
            return Err("invalid STEP length unit".into());
        }
        Ok(result)
    }
    fn scale(&self, rep: Option<u64>) -> Result<f64, String> {
        let context = rep
            .and_then(|r| self.representation(r))
            .and_then(|p| p.last())
            .and_then(reference);
        let units = context.and_then(|id| self.part(id, "GLOBAL_UNIT_ASSIGNED_CONTEXT"));
        let unit = units
            .and_then(|p| p.first())
            .into_iter()
            .flat_map(list)
            .filter_map(reference)
            .find(|&id| self.part(id, "LENGTH_UNIT").is_some());
        match unit.or_else(|| self.all("LENGTH_UNIT").next().map(|(id, _)| id)) {
            Some(id) => self.unit(id, &mut HashSet::new()),
            None => Ok(1.0),
        }
    }
    fn products(&self) -> BTreeMap<u64, u64> {
        self.all("SHAPE_DEFINITION_REPRESENTATION")
            .filter_map(|(_, p)| {
                let shape = p.first().and_then(reference)?;
                let definition = self
                    .part(shape, "PRODUCT_DEFINITION_SHAPE")?
                    .get(2)
                    .and_then(reference)?;
                self.part(definition, "PRODUCT_DEFINITION")?;
                Some((definition, p.get(1).and_then(reference)?))
            })
            .collect()
    }
    fn named(&self, definition: u64, skip: &dyn Fn(&str) -> bool) -> bool {
        let formation = self
            .part(definition, "PRODUCT_DEFINITION")
            .and_then(|p| p.get(2))
            .and_then(reference);
        let product = formation
            .and_then(|f| {
                self.part(f, "PRODUCT_DEFINITION_FORMATION")
                    .or_else(|| self.part(f, "PRODUCT_DEFINITION_FORMATION_WITH_SPECIFIED_SOURCE"))
            })
            .and_then(|p| p.get(2))
            .and_then(reference);
        product
            .and_then(|id| self.part(id, "PRODUCT"))
            .into_iter()
            .flatten()
            .take(3)
            .filter_map(string)
            .any(skip)
    }
    fn placement(
        &self,
        table: &Table,
        usage: u64,
        parent: u64,
        child: u64,
    ) -> Result<Matrix4, String> {
        let relation = *self
            .placements
            .get(&usage)
            .ok_or("missing STEP assembly placement")?;
        let transform = self
            .part(relation, "REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION")
            .and_then(|p| p.last())
            .and_then(reference)
            .ok_or("missing STEP transformation")?;
        let source = self
            .part(transform, "ITEM_DEFINED_TRANSFORMATION")
            .ok_or("unsupported STEP transformation")?;
        let value = EntityTable::<ItemDefinedTransformationHolder>::get_owned(table, transform)
            .map_err(|e| e.to_string())?;
        let mut matrix = Matrix4::try_from(&value).map_err(|e| e.to_string())?;
        if source
            .get(2)
            .and_then(reference)
            .is_some_and(|id| self.items(parent).contains(&id))
            && source
                .get(3)
                .and_then(reference)
                .is_some_and(|id| self.items(child).contains(&id))
        {
            matrix = matrix.invert().ok_or("singular STEP placement")?;
        }
        let scale = self.scale(Some(parent))?;
        Ok(Matrix4::from_scale(scale) * matrix * Matrix4::from_scale(1.0 / scale))
    }
}

fn geometry(table: &Table, id: u64) -> bool {
    table.manifold_solid_brep.contains_key(&id) || table.shell_based_surface_model.contains_key(&id)
}
/// Whether the kernel refuses the surface, as its shell conversion does.
fn refused_surface(table: &Table, id: u64) -> bool {
    PlaceHolder::<SurfaceAnyHolder>::Ref(Name::Entity(id))
        .into_owned(table)
        .is_ok_and(|surface| Surface::try_from(&surface).is_err())
}

fn shells(
    table: &Table,
    id: u64,
    source: &Source<'_>,
    colors: &BTreeMap<u64, [u8; 3]>,
    default: Option<[u8; 3]>,
) -> Result<Vec<PaintedShell>, String> {
    let refs = if let Some(solid) = table.manifold_solid_brep.get(&id) {
        let mut refs = vec![match &solid.outer {
            PlaceHolder::Ref(Name::Entity(id)) => *id,
            _ => return Err("inline STEP solid shell is not supported".into()),
        }];
        for shell in &solid.voids {
            refs.push(match shell {
                PlaceHolder::Ref(Name::Entity(id)) => *id,
                _ => return Err("inline STEP void shell is not supported".into()),
            });
        }
        refs
    } else if let Some(surface) = table.shell_based_surface_model.get(&id) {
        surface
            .sbsm_boundary
            .iter()
            .map(|p| match p {
                PlaceHolder::Ref(Name::Entity(id)) => Ok(*id),
                _ => Err("inline STEP shell is not supported".to_string()),
            })
            .collect::<Result<Vec<_>, _>>()?
    } else {
        return Err(format!("unsupported STEP body #{id}"));
    };
    if refs.is_empty() {
        return Err(format!("STEP body #{id} has no shells"));
    }
    refs.into_iter()
        .map(|id| {
            let (shell, report) = if let Some(shell) = table.shell.get(&id) {
                table.to_compressed_trimmed_shell_reported(shell)
            } else if let Some(shell) = table.oriented_shell.get(&id) {
                table.to_compressed_trimmed_shell_reported(shell)
            } else {
                return Err(format!("missing STEP shell #{id}"));
            }
            .map_err(|e| e.to_string())?;
            // A vertex loop at a cone apex or a sphere pole is reported as lost, but the
            // kernel needs no edge there. Faces on a surface the kernel cannot represent
            // (a self-intersecting degenerate torus) are left out, a few per shell.
            let refused = report.lost_for(LossReason::SurfaceRefused);
            if report.losses().any(|(_, reason, _)| {
                !matches!(
                    reason,
                    LossReason::DegenerateVertexLoop | LossReason::SurfaceRefused
                )
            }) || report.lost(LossCategory::Face) != refused
                || refused * 10 > report.count(LossCategory::Face).listed
            {
                return Err(format!("STEP shell #{id}: {report}"));
            }
            let original = table
                .shell
                .get(&id)
                .or_else(|| {
                    let oriented = table.oriented_shell.get(&id)?;
                    match &oriented.shell_element {
                        PlaceHolder::Ref(Name::Entity(id)) => table.shell.get(id),
                        _ => None,
                    }
                })
                .ok_or("missing STEP source shell")?;
            let default = colors.get(&id).copied().or(default);
            let face_colors: Vec<_> = original
                .cfs_faces
                .iter()
                .filter(|face| {
                    refused == 0
                        || !matches!(face, PlaceHolder::Ref(Name::Entity(id))
                            if source.surface(*id).is_some_and(|s| refused_surface(table, s)))
                })
                .map(|face| match face {
                    PlaceHolder::Ref(Name::Entity(id)) => {
                        source.face_color(*id, colors).or(default)
                    }
                    _ => default,
                })
                .collect();
            if face_colors.len() != shell.faces.len() {
                return Err("STEP face colour mapping does not match the loaded shell".into());
            }
            Ok(PaintedShell {
                geometry: shell,
                colors: face_colors,
            })
        })
        .collect()
}

struct Reader<'a, 'b> {
    table: &'a Table,
    source: &'a Source<'b>,
    products: BTreeMap<u64, u64>,
    skip: &'a dyn Fn(&str) -> bool,
    colors: BTreeMap<u64, [u8; 3]>,
    /// The shells of each body and colour, converted once, with their placements.
    bodies: Vec<(Vec<PaintedShell>, Vec<Matrix4>)>,
    converted: HashMap<(u64, Option<[u8; 3]>), usize>,
}
impl Reader<'_, '_> {
    fn add(
        &mut self,
        id: u64,
        matrix: Matrix4,
        scale: f64,
        default: Option<[u8; 3]>,
    ) -> Result<(), String> {
        let default = self.colors.get(&id).copied().or(default);
        let index = match self.converted.get(&(id, default)) {
            Some(&index) => index,
            None => {
                let shells = shells(self.table, id, self.source, &self.colors, default)?;
                self.bodies.push((shells, Vec::new()));
                self.converted.insert((id, default), self.bodies.len() - 1);
                self.bodies.len() - 1
            }
        };
        self.bodies[index]
            .1
            .push(matrix * Matrix4::from_scale(scale));
        Ok(())
    }
    fn visit(
        &mut self,
        definition: u64,
        matrix: Matrix4,
        active: &mut HashSet<u64>,
    ) -> Result<(), String> {
        if active.len() >= 256 || !active.insert(definition) {
            return Err("cyclic or excessively deep STEP assembly".into());
        }
        if !self.source.named(definition, self.skip) {
            let rep = *self
                .products
                .get(&definition)
                .ok_or("missing STEP product representation")?;
            for id in self
                .source
                .shape_items(rep)
                .into_iter()
                .filter(|&id| geometry(self.table, id))
            {
                self.add(
                    id,
                    matrix,
                    self.source.scale(Some(rep))?,
                    self.colors.get(&rep).copied(),
                )?;
            }
            for (usage, p) in self.source.usages(definition) {
                if p.iter().take(3).filter_map(string).any(self.skip) {
                    continue;
                }
                let child = p
                    .get(4)
                    .and_then(reference)
                    .ok_or("missing STEP child product")?;
                let child_rep = *self
                    .products
                    .get(&child)
                    .ok_or("missing STEP child representation")?;
                let placement = self.source.placement(self.table, usage, rep, child_rep)?;
                self.visit(child, matrix * placement, active)?;
            }
        }
        active.remove(&definition);
        Ok(())
    }
}

/// Reads with the native reader; files it cannot read, or refuses as incomplete, go to
/// the cadmpeg reader, which read them before. The native error is kept when both fail.
pub(super) fn read(bytes: &[u8], skip: &dyn Fn(&str) -> bool) -> Result<Mesh3d, String> {
    match read_native(bytes, skip) {
        Ok(Some(mesh)) => Ok(mesh),
        Ok(None) => super::legacy::read(bytes, skip),
        Err(e) => super::legacy::read(bytes, skip).map_err(|_| e),
    }
}

/// The native reader; `None` for files with representation maps, which it leaves to
/// the cadmpeg reader.
pub(super) fn read_native(
    bytes: &[u8],
    skip: &dyn Fn(&str) -> bool,
) -> Result<Option<Mesh3d>, String> {
    let text = match std::str::from_utf8(bytes) {
        Ok(s) => Cow::Borrowed(s),
        Err(_) => Cow::Owned(bytes.iter().map(|&b| b as char).collect()),
    };
    // Rendering the unplaced source solids of a representation map would silently change
    // their layout; looked for in the text, so these files are parsed only once.
    if text.contains("MAPPED_ITEM") {
        return Ok(None);
    }
    let mut exchange =
        step_p21::parser::parse(&text).map_err(|e| format!("not a readable STEP file: {e}"))?;
    torus::spindles_as_revolutions(&mut exchange);
    read_exchange(&exchange, skip).map(Some)
}

/// The native reader on a parsed file.
fn read_exchange(exchange: &Exchange, skip: &dyn Fn(&str) -> bool) -> Result<Mesh3d, String> {
    let table = Table::from_iter(exchange.data.iter().flat_map(|d| &d.entities));
    table
        .entity_report
        .require_empty()
        .map_err(|e| e.to_string())?;
    let source = Source::new(exchange.data.iter().flat_map(|d| &d.entities));
    let products = source.products();
    let owned: HashSet<_> = products
        .values()
        .flat_map(|&rep| source.shape_items(rep))
        .filter(|&id| geometry(&table, id))
        .collect();
    // Validate the complete graph before filtering products: an unreachable cycle
    // must not make part of the model disappear from the result.
    let mut incoming: BTreeMap<_, usize> = products.keys().map(|&id| (id, 0)).collect();
    let mut children: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
    for (_, p) in source.all("NEXT_ASSEMBLY_USAGE_OCCURRENCE") {
        let parent = p
            .get(3)
            .and_then(reference)
            .ok_or("missing STEP parent product")?;
        let child = p
            .get(4)
            .and_then(reference)
            .ok_or("missing STEP child product")?;
        if !products.contains_key(&parent) {
            return Err("missing STEP parent representation".into());
        }
        *incoming
            .get_mut(&child)
            .ok_or("missing STEP child representation")? += 1;
        children.entry(parent).or_default().push(child);
    }
    let roots: Vec<_> = incoming
        .iter()
        .filter_map(|(&id, &n)| (n == 0).then_some(id))
        .collect();
    let mut pending = roots.clone();
    let mut visited = 0;
    while let Some(parent) = pending.pop() {
        visited += 1;
        for child in children.get(&parent).into_iter().flatten() {
            let count = incoming.get_mut(child).expect("validated STEP product");
            *count -= 1;
            if *count == 0 {
                pending.push(*child);
            }
        }
    }
    if visited != products.len() {
        return Err("cyclic STEP assembly".into());
    }
    let mut reader = Reader {
        table: &table,
        source: &source,
        products,
        skip,
        colors: source.colors(),
        bodies: Vec::new(),
        converted: HashMap::new(),
    };
    for definition in roots {
        reader.visit(definition, Matrix4::identity(), &mut HashSet::new())?;
    }
    let mut loose: Vec<_> = table
        .manifold_solid_brep
        .keys()
        .chain(table.shell_based_surface_model.keys())
        .copied()
        .filter(|id| !owned.contains(id))
        .collect();
    loose.sort_unstable();
    for id in loose {
        reader.add(id, Matrix4::identity(), source.scale(None)?, None)?;
    }
    let mut last = String::new();
    for relative in TOLERANCES {
        let result = (|| {
            let mut builder = MeshBuilder::new();
            for (shells, matrices) in &reader.bodies {
                for shell in shells {
                    let tolerance = shell.geometry.relative_tolerance(relative).max(TOLERANCE);
                    let meshed = shell.geometry.robust_triangulation(tolerance);
                    let mut faces = Vec::with_capacity(meshed.faces.len());
                    for face_mesh in &meshed.faces {
                        let surface = face_mesh
                            .surface
                            .as_ref()
                            .ok_or("STEP surface could not be triangulated")?;
                        faces.push(if face_mesh.orientation {
                            surface.clone()
                        } else {
                            surface.inverse()
                        });
                    }
                    for matrix in matrices {
                        for (mesh, color) in faces.iter().zip(&shell.colors) {
                            for face in mesh.face_iter() {
                                for k in 1..face.len().saturating_sub(1) {
                                    let point = |i: usize| {
                                        let q =
                                            matrix.transform_point(mesh.positions()[face[i].pos]);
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
            builder.finish()
        })();
        match result {
            Ok(mesh) => return Ok(mesh),
            Err(e) if e.contains(&MAX_TRIANGLES.to_string()) => last = e,
            Err(e) => return Err(e),
        }
    }
    Err(last)
}

#[cfg(test)]
mod tests;
