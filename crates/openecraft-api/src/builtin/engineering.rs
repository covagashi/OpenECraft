//! Engineering calculations: enclosure climate, assembly ratings (IEC 61439) and
//! electrical sizing.

use crate::builtin::common::{int_in, num_in, NO_MAX};
use crate::params::{optional, Args, Kind};
use crate::{Ctx, Info, Plugin, Registry};
use super::{add_ctx_commands, info, CtxSpec};
use openecraft_core::analysis::Analysis;
use openecraft_core::assembly;
use openecraft_core::climate::{self, Cooling, Installation, Material};
use openecraft_core::model::Project;
use openecraft_core::netlist::Netlist;
use openecraft_core::sizing;
use openecraft_i18n::{tr_const, tr_fmt};
use serde_json::{json, Value};

pub struct Engineering;

impl Plugin for Engineering {
    fn info(&self) -> Info {
        info("engineering", tr_const!("Engineering"), tr_const!("Enclosure climate, assembly ratings and electrical sizing"))
    }

    fn register(&self, reg: &mut Registry) -> Result<(), String> {
        add_ctx_commands(reg, CTX_COMMANDS)
    }
}

/// The commands of the area, run through a [`Ctx`]: those that read take `ctx.project()`, the
/// others change the project as typed ops.
pub static CTX_COMMANDS: &[CtxSpec] = &[
    CtxSpec {
        name: "temperature_rise",
        help: tr_const!("Temperature-rise verification of the enclosures by calculation (IEC 61439-1, 10.10.4): power loss at 80 % of the rated currents against the permissible loss of the enclosure, or the air temperature rise of IEC/TR 60890 at every device"),
        params: &[],
        run: |c, a| temperature_rise(c.project(), a),
    },
    CtxSpec {
        name: "electrical_sizing",
        help: tr_const!("Wires too thin for their protective device and the voltage drop of the cables (IEC 60204-1)"),
        params: &[],
        run: |c, a| electrical_sizing(c.project(), a),
    },
    CtxSpec {
        name: "enclosure_climate",
        help: tr_const!("Climate of the enclosures (IEC/TR 60890): power loss, inside temperature, fan or cooling unit and heating needed; optionally changes the settings of one"),
        params: &[
            optional("enclosure", Kind::Str, tr_const!("Enclosure (location, e.g. +CAB1) whose settings change")),
            optional("installation", Kind::Str, tr_const!("free_standing, wall_mounted, end_free_standing, end_wall_mounted, middle_free_standing, middle_wall_mounted or middle_wall_mounted_covered")),
            optional("material", Kind::Str, tr_const!("sheet_steel, stainless_steel, aluminium or plastic")),
            optional("ambient_max", Kind::Num, tr_const!("Highest ambient temperature in °C")),
            optional("ambient_min", Kind::Num, tr_const!("Lowest ambient temperature in °C")),
            optional("inside_max", Kind::Num, tr_const!("Highest inside temperature in °C")),
            optional("inside_min", Kind::Num, tr_const!("Lowest inside temperature in °C")),
            optional("extra_loss", Kind::Num, tr_const!("Additional power loss in W")),
            optional("altitude", Kind::Num, tr_const!("Altitude of the site in m")),
            optional("sealed", Kind::Bool, tr_const!("Keep the degree of protection: heat exchanger or cooling unit instead of filter fans")),
            optional("humidity", Kind::Num, tr_const!("Relative humidity of the ambient air in % (0: no condensation check)")),
            optional("partitions", Kind::Int, tr_const!("Horizontal partitions inside the enclosure, 0 to 3 (IEC/TR 60890)")),
            optional("inlet", Kind::Num, tr_const!("Air inlet openings in cm² (0: no ventilation openings)")),
            optional("outlet", Kind::Num, tr_const!("Air outlet openings in cm²")),
        ],
        run: enclosure_climate,
    },
    CtxSpec {
        name: "assembly_ratings",
        help: tr_const!("Ratings of the assemblies (IEC 61439: the line-ups of the panel layout) verified against the mains: rated current with the incoming and outgoing circuits and the rated diversity factor, short-circuit ratings against the currents at the incoming terminals; optionally changes the ratings of one"),
        params: &[
            optional("enclosure", Kind::Str, tr_const!("Enclosure (location, e.g. +CAB1) of the assembly whose ratings change; they are kept on the left enclosure of its line-up")),
            optional("current", Kind::Num, tr_const!("Rated current of the assembly InA in A (0: not declared)")),
            optional("diversity", Kind::Num, tr_const!("Rated diversity factor RDF (0: by the number of outgoing circuits, IEC 61439-2 table 101)")),
            optional("icw", Kind::Num, tr_const!("Rated short-time withstand current Icw in kA")),
            optional("icw_time", Kind::Num, tr_const!("Time of the rated short-time withstand current in s (0: 1 s)")),
            optional("ipk", Kind::Num, tr_const!("Rated peak withstand current Ipk in kA")),
            optional("icc", Kind::Num, tr_const!("Rated conditional short-circuit current Icc in kA")),
            optional("icc_protection", Kind::Num, tr_const!("Largest rated current of the short-circuit protective device the Icc holds for, in A (0: any)")),
            optional("ip", Kind::Str, tr_const!("Degree of protection, e.g. IP54")),
        ],
        run: assembly_ratings,
    },
    CtxSpec {
        name: "size_wires",
        help: tr_const!("Gives the wires behind protective devices that are too thin for the device the smallest cross-section that carries its rated current (IEC 60204-1); wires of cables keep their cable"),
        params: &[],
        run: size_wires,
    },
];

const INSTALLATIONS: [(&str, Installation); 7] = [
    ("free_standing", Installation::FreeStanding),
    ("wall_mounted", Installation::WallMounted),
    ("end_free_standing", Installation::EndFreeStanding),
    ("end_wall_mounted", Installation::EndWallMounted),
    ("middle_free_standing", Installation::MiddleFreeStanding),
    ("middle_wall_mounted", Installation::MiddleWallMounted),
    ("middle_wall_mounted_covered", Installation::MiddleWallMountedCovered),
];

const MATERIALS: [(&str, Material); 4] =
    [("sheet_steel", Material::SheetSteel), ("stainless_steel", Material::StainlessSteel), ("aluminium", Material::Aluminium), ("plastic", Material::Plastic)];

fn enclosure_climate(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        if let Some(name) = a.str("enclosure") {
            let e = prj.layout.enclosures.iter_mut().find(|e| e.name == name).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No enclosure {}", name)))?;
            let c = &mut e.climate;
            if let Some(v) = a.str("installation") {
                c.installation = INSTALLATIONS.iter().find(|x| x.0 == v).map(|x| x.1).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown installation: {}", v)))?;
            }
            if let Some(v) = a.str("material") {
                c.material = MATERIALS.iter().find(|x| x.0 == v).map(|x| x.1).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown material: {}", v)))?;
            }
            num_in(a, "humidity", 0.0, 100.0)?;
            num_in(a, "extra_loss", 0.0, NO_MAX)?;
            if let Some(n) = int_in(a, "partitions", 0, 3)? {
                c.partitions = n as u8;
            }
            if let Some(v) = num_in(a, "inlet", 0.0, NO_MAX)? {
                c.inlet = v;
            }
            if let Some(v) = num_in(a, "outlet", 0.0, NO_MAX)? {
                c.outlet = v;
            }
            for (name, field) in [
                ("ambient_max", &mut c.ambient_max),
                ("ambient_min", &mut c.ambient_min),
                ("inside_max", &mut c.inside_max),
                ("inside_min", &mut c.inside_min),
                ("extra_loss", &mut c.extra_loss),
                ("altitude", &mut c.altitude),
                ("humidity", &mut c.humidity),
            ] {
                if let Some(v) = a.num(name) {
                    *field = v;
                }
            }
            if let Some(v) = a.value("sealed").and_then(Value::as_bool) {
                c.sealed = v;
            }
        }
        let out: Vec<Value> = prj
            .layout
            .enclosures
            .iter()
            .filter(|e| !e.is_room())
            .map(|e| {
                let r = climate::calculate(prj, e);
                let c = &e.climate;
                let (fan, exchanger, unit) = match r.cooling {
                    Cooling::None => (None, None, None),
                    Cooling::Fan(v) => (Some(v), None, None),
                    Cooling::HeatExchanger(q) => (None, Some(q), None),
                    Cooling::CoolingUnit(q) => (None, None, Some(q)),
                };
                json!({
                    "enclosure": e.name,
                    "installation": INSTALLATIONS.iter().find(|x| x.1 == c.installation).map(|x| x.0),
                    "material": MATERIALS.iter().find(|x| x.1 == c.material).map(|x| x.0),
                    "ambient": [c.ambient_min, c.ambient_max],
                    "inside_allowed": [c.inside_min, c.inside_max],
                    "open_assembly": r.open,
                    "surface_m2": r.surface,
                    "power_loss_w": r.loss,
                    "inside_without_cooling": r.inside,
                    "altitude_m": c.altitude,
                    "sealed": c.sealed,
                    "humidity_percent": c.humidity,
                    "fan_m3_per_h": fan,
                    "heat_exchanger_w_per_k": exchanger,
                    "cooling_unit_w": unit,
                    "heating_w": r.heating,
                    "dew_point": r.dew_point,
                    "devices_without_power_loss": r.without_data,
                    "partitions": c.partitions,
                    "inlet_cm2": c.inlet,
                    "outlet_cm2": c.outlet,
                })
            })
            .collect();
        Ok(Value::Array(out))
    })
}

fn temperature_rise(prj: &Project, _: &Args) -> Result<Value, String> {
    use climate::rise::{self, Method};
    let round = |v: f32| (v * 10.0).round() / 10.0;
    let out: Vec<Value> = prj
        .layout
        .enclosures
        .iter()
        .filter(|e| !e.is_room())
        .map(|e| {
            let v = rise::verify(prj, e);
            json!({
                "enclosure": e.name,
                "method": match v.method { Method::Permissible => "permissible_power_loss", Method::Calculation => "iec_tr_60890", Method::Test => "test" },
                "rated_current_a": v.current,
                "power_loss_rated_w": round(v.rated_loss),
                "power_loss_w": round(v.loss),
                "permissible_w": v.permissible.map(|p| p.0),
                "permissible_rise_k": v.permissible.and_then(|p| p.1),
                "reason": v.reason,
                "calculation": v.calculation.map(|c| json!({
                    "surface_m2": round(c.surface * 100.0) / 100.0,
                    "k": c.k, "c": c.c, "d": c.d, "x": c.x,
                    "shape": c.shape,
                    "rise_half_k": round(c.half),
                    "rise_top_k": round(c.top),
                    "beyond_curves": c.beyond_curves,
                })),
                "devices": v.devices.iter().map(|d| json!({ "device": d.tag, "height": round(d.height * 100.0) / 100.0, "air_c": round(d.air), "limit_c": round(d.limit), "limit_from_part": d.from_part, "too_warm": d.too_warm() })).collect::<Vec<_>>(),
                "verified": v.passed(),
                "devices_without_power_loss": v.without_data,
            })
        })
        .collect();
    Ok(Value::Array(out))
}

fn assembly_ratings(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        if let Some(name) = a.str("enclosure") {
            let ei = prj.layout.enclosures.iter().position(|e| e.name == name && !e.is_room()).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No enclosure {}", name)))?;
            for key in ["current", "diversity", "icw", "icw_time", "ipk", "icc", "icc_protection"] {
                num_in(a, key, 0.0, if key == "diversity" { 1.0 } else { NO_MAX })?;
            }
            let left = assembly::rated_enclosure(prj, ei);
            let r = &mut prj.layout.enclosures[left].ratings;
            for (key, field) in [
                ("current", &mut r.current),
                ("diversity", &mut r.diversity),
                ("icw", &mut r.icw),
                ("icw_time", &mut r.icw_time),
                ("ipk", &mut r.ipk),
                ("icc", &mut r.icc),
                ("icc_protection", &mut r.icc_protection),
            ] {
                if let Some(v) = a.num(key) {
                    *field = v;
                }
            }
            if let Some(v) = a.str("ip") {
                r.ip = v.trim().to_string();
            }
        }
        let (nl, open) = (Netlist::build(prj, true), Netlist::build(prj, false));
        let conns = openecraft_core::netlist::connections(prj, &nl, &open);
        let list = assembly::assemblies(prj);
        let issues: Vec<Value> = assembly::problems(prj, &nl, &conns).iter().map(|i| json!({ "severity": format!("{:?}", i.severity).to_lowercase(), "message": i.message() })).collect();
        let out: Vec<Value> = list
            .iter()
            .zip(assembly::verify(prj, &nl, &conns, &list))
            .map(|(x, v)| {
                let r = &x.ratings;
                let declared = |v: f32| (v > 0.0).then_some(v);
                json!({
                    "assembly": x.name,
                    "enclosures": x.enclosures.iter().map(|&i| prj.layout.enclosures[i].name.clone()).collect::<Vec<_>>(),
                    "rated_current_a": declared(r.current),
                    "rated_diversity_factor": declared(r.diversity),
                    "icw_ka": declared(r.icw),
                    "icw_time_s": declared(r.icw).map(|_| r.icw_seconds()),
                    "ipk_ka": declared(r.ipk),
                    "icc_ka": declared(r.icc),
                    "icc_protection_a": declared(r.icc_protection),
                    "ip": (!r.ip.is_empty()).then_some(&r.ip),
                    "separation": x.enclosures.iter().filter_map(|&i| prj.layout.enclosures[i].separation.map(|s| s.code())).collect::<Vec<_>>(),
                    "incoming": v.incoming.iter().map(|(tag, i)| json!({ "device": tag, "rated_a": i })).collect::<Vec<_>>(),
                    "inflow": v.inflow.as_ref().map(|(tags, i)| json!({ "devices": tags, "rated_a": i })),
                    "outgoing": v.outgoing.iter().map(|(tag, i)| json!({ "device": tag, "rated_a": i })).collect::<Vec<_>>(),
                    "diversity_factor": v.diversity,
                    "load_a": v.load,
                    "ik_max_ka": v.ik.map(|x| x.0 / 1000.0),
                    "ip_ka": v.ik.map(|x| x.1 / 1000.0),
                    "short_circuit_protective_device": v.scpd.as_ref().map(|s| &s.0),
                })
            })
            .collect();
        Ok(json!({ "assemblies": out, "issues": issues }))
    })
}

fn size_wires(ctx: &mut Ctx, _: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let changed = sizing::size_wires(prj);
        Ok(json!({ "changed": changed }))
    })
}

fn electrical_sizing(prj: &Project, _: &Args) -> Result<Value, String> {
    let (nl, open) = (Netlist::build(prj, true), Netlist::build(prj, false));
    let an = Analysis::build(prj);
    let overloads: Vec<Value> = sizing::overloads(prj, &nl, &open)
        .into_iter()
        .map(|o| json!({ "device": o.device, "rated_a": o.rated, "cross_section": o.cross_section, "capacity_a": o.ampacity, "page": prj.pages[o.target.0].name, "wire": o.target.1 }))
        .collect();
    let cables: Vec<Value> = sizing::cable_drops(prj, &an.connections)
        .into_iter()
        .map(|d| {
            json!({
                "cable": d.cable,
                "length_m": d.length,
                "cross_section": d.cross_section,
                "load": d.load,
                "current_a": d.current,
                "voltage_v": d.voltage,
                "three_phase": d.three_phase,
                "voltage_drop_v": d.drop.map(|x| x.0),
                "voltage_drop_percent": d.drop.map(|x| x.1),
                "capacity_a": d.ampacity,
            })
        })
        .collect();
    Ok(json!({ "too_thin": overloads, "cables": cables, "voltage_drop_limit_percent": openecraft_core::rules::limits(prj).voltage_drop }))
}

#[cfg(test)]
mod tests;
