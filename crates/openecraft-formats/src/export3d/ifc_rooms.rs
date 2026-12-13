//! Rooms and luminaires as IFC 2x3 for lighting programs (DIALux evo, ReluxDesktop):
//! project, site, the buildings with a storey per level, a space per room (its floor
//! plan extruded to its height, with the illuminance it asks for) and in it the
//! luminaires as flow terminals of a light fixture type that names manufacturer, order
//! number, power and luminous flux. Millimetres, z up, on the plan of
//! `openecraft_core::lighting::handover`. Walls, doors and windows are not written:
//! the rooms are spaces, not a building model.

use super::ifc::{text, Ifc};
use super::*;
use openecraft_core::lighting::handover::{corners, fixture, heading, plan};
use openecraft_core::lighting::{self, Luminaire};
use openecraft_core::panel::{self, buildings};

/// Seconds since 1970 of a date `YYYY-MM-DD` (0 when it is none): the time stamp of
/// the file, which must not come from a clock.
fn seconds(date: &str) -> i64 {
    let mut n = date.trim().splitn(3, '-').map(|p| p.trim().parse::<i64>().ok());
    let (Some(Some(y)), Some(Some(m)), Some(Some(d))) = (n.next(), n.next(), n.next()) else { return 0 };
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return 0;
    }
    // Days from the civil date (the usual era arithmetic).
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    (era * 146_097 + doe - 719_468) * 86_400
}

/// A text or `$` when it is empty.
fn optional(s: &str) -> String {
    if s.trim().is_empty() { "$".to_string() } else { text(s.trim()) }
}

struct File<'a> {
    f: Ifc,
    prj: &'a Project,
    history: usize,
    ctx: usize,
    world: usize,
    up: usize,
    /// The light fixture types by part, with the luminaires of each.
    types: Vec<(String, Luminaire, Vec<usize>)>,
}

impl File<'_> {
    fn point(&mut self, q: [f32; 3]) -> usize {
        self.f.add(&format!("IFCCARTESIANPOINT(({},{},{}))", real(q[0]), real(q[1]), real(q[2])))
    }

    /// A placement at `at` relative to `parent`, its x axis turned by `turn` degrees.
    fn placement(&mut self, parent: Option<usize>, at: [f32; 3], turn: f64) -> usize {
        let axes = if at == [0.0; 3] && turn == 0.0 {
            self.world
        } else {
            let p = self.point(at);
            let (s, c) = turn.to_radians().sin_cos();
            let x = self.f.add(&format!("IFCDIRECTION(({},{},0.))", real(c as f32), real(s as f32)));
            self.f.add(&format!("IFCAXIS2PLACEMENT3D(#{p},#{},#{x})", self.up))
        };
        let parent = parent.map_or("$".to_string(), |p| format!("#{p}"));
        self.f.add(&format!("IFCLOCALPLACEMENT({parent},#{axes})"))
    }

    /// The shape of a profile extruded upwards by `height`.
    fn extruded(&mut self, profile: usize, height: f32) -> usize {
        let solid = self.f.add(&format!("IFCEXTRUDEDAREASOLID(#{profile},#{},#{},{})", self.world, self.up, real(height.max(1.0))));
        let rep = self.f.add(&format!("IFCSHAPEREPRESENTATION(#{},'Body','SweptSolid',(#{solid}))", self.ctx));
        self.f.add(&format!("IFCPRODUCTDEFINITIONSHAPE($,$,(#{rep}))"))
    }

    fn aggregate(&mut self, whole: usize, parts: &[usize]) {
        if !parts.is_empty() {
            let list = parts.iter().map(|p| format!("#{p}")).collect::<Vec<_>>().join(",");
            let guid = self.f.guid();
            self.f.add(&format!("IFCRELAGGREGATES('{guid}',#{},$,$,#{whole},({list}))", self.history));
        }
    }

    /// A property set of single values (name, value as written).
    fn properties(&mut self, name: &str, values: &[(&str, String)]) -> usize {
        let ids: Vec<String> = values.iter().map(|(n, v)| format!("#{}", self.f.add(&format!("IFCPROPERTYSINGLEVALUE('{n}',$,{v},$)")))).collect();
        let guid = self.f.guid();
        self.f.add(&format!("IFCPROPERTYSET('{guid}',#{},'{name}',$,({}))", self.history, ids.join(",")))
    }

    /// The space of room `ri` on a storey whose floor is at `floor` (placement
    /// `storey`), with its luminaires.
    fn space(&mut self, ri: usize, storey: usize, floor: f32) -> usize {
        let prj = self.prj;
        let e = &prj.layout.enclosures[ri];
        let pose = panel::site_poses(prj)[ri];
        let placement = self.placement(Some(storey), [0.0, 0.0, pose.at[1] - floor], 0.0);
        let pts = corners(e, &pose);
        let ids: Vec<String> = pts.iter().chain(pts.first()).map(|q| format!("#{}", self.f.add(&format!("IFCCARTESIANPOINT(({},{}))", real(q[0]), real(q[1]))))).collect();
        let line = self.f.add(&format!("IFCPOLYLINE(({}))", ids.join(",")));
        let profile = self.f.add(&format!("IFCARBITRARYCLOSEDPROFILEDEF(.AREA.,$,#{line})"));
        let shape = self.extruded(profile, e.height);
        let description = openecraft_core::render::installation_plan::room_description(prj, ri).unwrap_or_default();
        let guid = self.f.guid();
        let space = self.f.add(&format!("IFCSPACE('{guid}',#{},{},$,$,#{placement},#{shape},{},.ELEMENT.,.INTERNAL.,$)", self.history, text(&e.name), optional(description)));
        if let Some(target) = lighting::target(&e.lighting) {
            let set = self.properties("Pset_SpaceLightingRequirements", &[("ArtificialLighting", "IFCBOOLEAN(.T.)".to_string()), ("Illuminance", format!("IFCILLUMINANCEMEASURE({})", real(target.lux)))]);
            let guid = self.f.guid();
            self.f.add(&format!("IFCRELDEFINESBYPROPERTIES('{guid}',#{},$,$,(#{space}),#{set})", self.history));
        }
        let mut inside = Vec::new();
        for l in lighting::luminaires(prj, ri) {
            let q = plan(&pose, l.at);
            let body = fixture(prj, &l).body;
            // Its box hangs with its underside at the height of the luminaire.
            let at = self.placement(Some(placement), [q[0], q[1], l.height], heading(&pose, &l));
            let centre = self.f.add("IFCCARTESIANPOINT((0.,0.))");
            let axes = self.f.add(&format!("IFCAXIS2PLACEMENT2D(#{centre},$)"));
            let profile = self.f.add(&format!("IFCRECTANGLEPROFILEDEF(.AREA.,$,#{axes},{},{})", real(body[0].max(1.0)), real(body[1].max(1.0))));
            let shape = self.extruded(profile, body[2]);
            let guid = self.f.guid();
            let id = self.f.add(&format!("IFCFLOWTERMINAL('{guid}',#{},{},$,{},#{at},#{shape},{})", self.history, text(l.name()), text(&l.part), optional(&l.tag)));
            inside.push(id);
            match self.types.iter_mut().find(|(part, _, _)| *part == l.part) {
                Some((_, _, of)) => of.push(id),
                None => self.types.push((l.part.clone(), l.clone(), vec![id])),
            }
        }
        if !inside.is_empty() {
            let list = inside.iter().map(|p| format!("#{p}")).collect::<Vec<_>>().join(",");
            let guid = self.f.guid();
            self.f.add(&format!("IFCRELCONTAINEDINSPATIALSTRUCTURE('{guid}',#{},$,$,({list}),#{space})", self.history));
        }
        space
    }

    /// A storey with the spaces of `rooms`, its floor at `floor` above the origin.
    fn storey(&mut self, parent: usize, name: &str, floor: f32, rooms: &[usize]) -> usize {
        let placement = self.placement(Some(parent), [0.0, 0.0, floor], 0.0);
        let guid = self.f.guid();
        let storey = self.f.add(&format!("IFCBUILDINGSTOREY('{guid}',#{},{},$,$,#{placement},$,$,.ELEMENT.,{})", self.history, text(name), real(floor)));
        let spaces: Vec<usize> = rooms.iter().map(|&ri| self.space(ri, placement, floor)).collect();
        self.aggregate(storey, &spaces);
        storey
    }

    /// The light fixture types with what is known of each, and the luminaires they define.
    fn fixture_types(&mut self) {
        for (part, l, of) in std::mem::take(&mut self.types) {
            let k = fixture(self.prj, &l);
            let mut common = vec![("NumberOfSources", format!("IFCINTEGER({})", k.lamps))];
            if k.power > 0.0 {
                common.push(("TotalWattage", format!("IFCPOWERMEASURE({})", real(k.power))));
            }
            let mut sets = vec![self.properties("Pset_LightFixtureTypeCommon", &common)];
            let mut maker = vec![("ArticleNumber", format!("IFCIDENTIFIER({})", text(&k.order))), ("ModelLabel", format!("IFCLABEL({})", text(&k.name)))];
            if !k.manufacturer.is_empty() {
                maker.push(("Manufacturer", format!("IFCLABEL({})", text(&k.manufacturer))));
            }
            sets.push(self.properties("Pset_ManufacturerTypeInformation", &maker));
            if k.flux > 0.0 {
                sets.push(self.properties("OpenECraft_Luminaire", &[("LuminousFlux", format!("IFCLUMINOUSFLUXMEASURE({})", real(k.flux)))]));
            }
            let sets = sets.iter().map(|s| format!("#{s}")).collect::<Vec<_>>().join(",");
            let guid = self.f.guid();
            let kind = self.f.add(&format!("IFCLIGHTFIXTURETYPE('{guid}',#{},{},{},$,({sets}),$,$,$,.NOTDEFINED.)", self.history, text(&part), optional(&k.description)));
            let list = of.iter().map(|p| format!("#{p}")).collect::<Vec<_>>().join(",");
            let guid = self.f.guid();
            self.f.add(&format!("IFCRELDEFINESBYTYPE('{guid}',#{},$,$,({list}),#{kind})", self.history));
        }
    }
}

/// The rooms of the project with their luminaires as IFC 2x3 (STEP physical file).
pub fn rooms_ifc(prj: &Project, file_name: &str) -> String {
    let name = if prj.info.name.is_empty() { "Rooms" } else { &prj.info.name };
    let seed = name.bytes().fold(0x84222325_cbf29ce4u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    let mut f = Ifc { out: String::new(), next: 1, seed };
    // Who wrote it: IFC 2x3 asks for an owner history on everything.
    let person = f.add(&format!("IFCPERSON($,{},$,$,$,$,$,$)", text(if prj.info.creator.trim().is_empty() { "Unknown" } else { prj.info.creator.trim() })));
    let company = f.add(&format!("IFCORGANIZATION($,{},$,$,$)", text(if prj.info.company.trim().is_empty() { "Unknown" } else { prj.info.company.trim() })));
    let author = f.add(&format!("IFCPERSONANDORGANIZATION(#{person},#{company},$)"));
    let developer = f.add("IFCORGANIZATION($,'OpenECraft',$,$,$)");
    let application = f.add(&format!("IFCAPPLICATION(#{developer},'{}','OpenECraft','OpenECraft')", env!("CARGO_PKG_VERSION")));
    let history = f.add(&format!("IFCOWNERHISTORY(#{author},#{application},$,.ADDED.,$,$,$,{})", seconds(&prj.info.date)));
    let origin = f.add("IFCCARTESIANPOINT((0.,0.,0.))");
    let world = f.add(&format!("IFCAXIS2PLACEMENT3D(#{origin},$,$)"));
    let up = f.add("IFCDIRECTION((0.,0.,1.))");
    let ctx = f.add(&format!("IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-05,#{world},$)"));
    let units: Vec<String> = [
        "IFCSIUNIT(*,.LENGTHUNIT.,.MILLI.,.METRE.)",
        "IFCSIUNIT(*,.AREAUNIT.,$,.SQUARE_METRE.)",
        "IFCSIUNIT(*,.VOLUMEUNIT.,$,.CUBIC_METRE.)",
        "IFCSIUNIT(*,.PLANEANGLEUNIT.,$,.RADIAN.)",
        "IFCSIUNIT(*,.POWERUNIT.,$,.WATT.)",
        "IFCSIUNIT(*,.LUMINOUSFLUXUNIT.,$,.LUMEN.)",
        "IFCSIUNIT(*,.ILLUMINANCEUNIT.,$,.LUX.)",
    ]
    .iter()
    .map(|u| format!("#{}", f.add(u)))
    .collect();
    let units = f.add(&format!("IFCUNITASSIGNMENT(({}))", units.join(",")));
    let project = f.add(&format!("IFCPROJECT('{}',#{history},{},$,$,$,$,(#{ctx}),#{units})", f.guid(), text(name)));
    let mut file = File { f, prj, history, ctx, world, up, types: Vec::new() };
    let site_at = file.placement(None, [0.0; 3], 0.0);
    let plot = &prj.layout.plot;
    let guid = file.f.guid();
    let site = file.f.add(&format!("IFCSITE('{guid}',#{history},{},$,$,#{site_at},$,$,.ELEMENT.,$,$,$,$,$)", text(if plot.name.is_empty() { "Site" } else { &plot.name })));
    file.aggregate(project, &[site]);

    // The buildings with a storey per level that has rooms; rooms on no level stand in
    // a building of their own, on one storey.
    let layout = &prj.layout;
    let rooms = panel::rooms(layout);
    let mut houses = Vec::new();
    for b in &layout.buildings {
        let levels: Vec<(&str, f32, Vec<usize>)> = b.levels.iter().map(|l| (l.name.as_str(), l.elevation, buildings::rooms_on(layout, l.id))).filter(|(_, _, of)| !of.is_empty()).collect();
        if levels.is_empty() {
            continue;
        }
        let at = file.placement(Some(site_at), [0.0; 3], 0.0);
        let guid = file.f.guid();
        let house = file.f.add(&format!("IFCBUILDING('{guid}',#{history},{},$,$,#{at},$,{},.ELEMENT.,$,$,$)", text(&b.name), optional(&b.description)));
        let storeys: Vec<usize> = levels.iter().map(|(name, floor, of)| file.storey(at, name, *floor, of)).collect();
        file.aggregate(house, &storeys);
        houses.push(house);
    }
    let loose: Vec<usize> = rooms.iter().copied().filter(|&ri| buildings::find_level(layout, layout.enclosures[ri].level).is_none()).collect();
    if !loose.is_empty() || houses.is_empty() {
        let at = file.placement(Some(site_at), [0.0; 3], 0.0);
        let guid = file.f.guid();
        let house = file.f.add(&format!("IFCBUILDING('{guid}',#{history},'Building',$,$,#{at},$,$,.ELEMENT.,$,$,$)"));
        let storey = file.storey(at, "Storey", 0.0, &loose);
        file.aggregate(house, &[storey]);
        houses.push(house);
    }
    file.aggregate(site, &houses);
    file.fixture_types();

    let mut out = String::from("ISO-10303-21;\nHEADER;\n");
    out.push_str("FILE_DESCRIPTION(('ViewDefinition [CoordinationView_V2.0]'),'2;1');\n");
    let _ = writeln!(out, "FILE_NAME({},{},(''),(''),'OpenECraft','OpenECraft','');", text(file_name), text(&prj.info.date));
    out.push_str("FILE_SCHEMA(('IFC2X3'));\nENDSEC;\nDATA;\n");
    out.push_str(&file.f.out);
    out.push_str("ENDSEC;\nEND-ISO-10303-21;\n");
    out
}

#[cfg(test)]
mod tests;
