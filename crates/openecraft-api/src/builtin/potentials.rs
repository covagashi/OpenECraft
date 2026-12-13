//! Potential commands: potential definitions (wire colour and cross-section per
//! potential), the default of nets without a defined potential, presets and connection
//! classes (wire colour, cross-section and wire type that wires refer to by name).

use crate::builtin::common::{cross_section, hex_color, wire_color};
use crate::params::{optional, param, Args, Kind};
use crate::{Ctx, Info, Plugin, Registry};
use super::{add_ctx_commands, info, CtxSpec};
use openecraft_core::model::Project;
use openecraft_core::potentials::{normalize_color, ColorCode, ConnectionClass, PotentialDef, PotentialKind, Preset};
use openecraft_i18n::{tr, tr_const, tr_fmt};
use serde_json::{json, Value};

pub struct Potentials;

impl Plugin for Potentials {
    fn info(&self) -> Info {
        info("potentials", tr_const!("Potentials"), tr_const!("Potential definitions, wire defaults and wire colours"))
    }

    fn register(&self, reg: &mut Registry) -> Result<(), String> {
        add_ctx_commands(reg, CTX_COMMANDS)
    }
}

/// The commands of the area, run through a [`Ctx`]: those that read take `ctx.project()`, the
/// others change the project as typed ops.
pub static CTX_COMMANDS: &[CtxSpec] = &[
    CtxSpec {
        name: "list_potentials",
        help: tr_const!("Lists the potential definitions and the wire default of nets without a defined potential"),
        params: &[],
        run: |c, a| list_potentials(c.project(), a),
    },
    CtxSpec {
        name: "set_potential",
        help: tr_const!("Creates or changes a potential definition; its wires take the colour and cross-section unless set on the wire"),
        params: &[
            param("name", Kind::Str, tr_const!("Potential name, e.g. L1 or +24V")),
            optional("new_name", Kind::Str, tr_const!("New name")),
            optional("kind", Kind::Str, tr_const!("l, n, pe, dc_plus, dc_minus, signal or other")),
            optional("voltage", Kind::Str, tr_const!("Voltage, e.g. 400 V AC")),
            optional("color", Kind::Str, tr_const!("Wire colour (IEC 60757), e.g. BK")),
            optional("cross_section", Kind::Str, tr_const!("Cross section, e.g. 1.5 mm²")),
            optional("description", Kind::Str, tr_const!("Description")),
        ],
        run: set_potential,
    },
    CtxSpec {
        name: "delete_potential",
        help: tr_const!("Deletes a potential definition"),
        params: &[param("name", Kind::Str, tr_const!("Potential name"))],
        run: delete_potential,
    },
    CtxSpec {
        name: "set_wire_defaults",
        help: tr_const!("Sets the wire colour and cross-section of nets without a defined potential (empty = none)"),
        params: &[
            optional("color", Kind::Str, tr_const!("Wire colour, e.g. BU")),
            optional("cross_section", Kind::Str, tr_const!("Cross section, e.g. 0.75 mm²")),
        ],
        run: set_wire_defaults,
    },
    CtxSpec {
        name: "set_wire_colors",
        help: tr_const!("Draws the wires in their colour on the schematic pages and in PDF / SVG export, or in black"),
        params: &[param("enabled", Kind::Bool, tr_const!("Draw wires in their colour"))],
        run: set_wire_colors,
    },
    CtxSpec {
        name: "set_wire_color_code",
        help: tr_const!("Creates or changes a wire colour code of the project beside those of IEC 60757, e.g. LBU light blue; accepted wherever a wire colour is"),
        params: &[
            param("code", Kind::Str, tr_const!("Colour code, one to six letters, e.g. LBU")),
            optional("name", Kind::Str, tr_const!("Name, e.g. light blue")),
            optional("color", Kind::Str, tr_const!("Colour it is drawn in, #RRGGBB (needed for a new code)")),
        ],
        run: set_color_code,
    },
    CtxSpec {
        name: "delete_wire_color_code",
        help: tr_const!("Deletes a wire colour code of the project that no wire or potential uses"),
        params: &[param("code", Kind::Str, tr_const!("Colour code"))],
        run: delete_color_code,
    },
    CtxSpec {
        name: "load_potential_preset",
        help: tr_const!("Loads the potential definitions of a standard (replaces those of the same name)"),
        params: &[param("preset", Kind::Str, tr_const!("iec60204 (machinery, phases BK) or iec60445 (phases BN, BK, GY)"))],
        run: load_preset,
    },
    CtxSpec {
        name: "list_connection_classes",
        help: tr_const!("Lists the connection classes with the number of wires that refer to each"),
        params: &[],
        run: |c, _| Ok(classes(c.project())),
    },
    CtxSpec {
        name: "set_connection_class",
        help: tr_const!("Creates or changes a connection class; its wires take the colour, cross-section and wire type unless set on the wire or its connection definition point"),
        params: &[
            param("name", Kind::Str, tr_const!("Class name, e.g. Control 24 V")),
            optional("new_name", Kind::Str, tr_const!("New name (the wires of the class keep it)")),
            optional("color", Kind::Str, tr_const!("Wire colour (IEC 60757), e.g. BK")),
            optional("cross_section", Kind::Str, tr_const!("Cross section, e.g. 1.5 mm²")),
            optional("wire_type", Kind::Str, tr_const!("Wire type, e.g. H07V-K")),
            optional("description", Kind::Str, tr_const!("Description")),
        ],
        run: set_connection_class,
    },
    CtxSpec {
        name: "remove_connection_class",
        help: tr_const!("Removes a connection class; its wires and connection definition points lose the class and take their values from the potential or the project default again"),
        params: &[param("name", Kind::Str, tr_const!("Class name"))],
        run: remove_connection_class,
    },
];

const KINDS: [(&str, PotentialKind); 7] = [
    ("l", PotentialKind::L),
    ("n", PotentialKind::N),
    ("pe", PotentialKind::Pe),
    ("dc_plus", PotentialKind::DcPlus),
    ("dc_minus", PotentialKind::DcMinus),
    ("signal", PotentialKind::Signal),
    ("other", PotentialKind::Other),
];

fn kind_name(k: PotentialKind) -> &'static str {
    KINDS.iter().find(|x| x.1 == k).map(|x| x.0).unwrap_or("other")
}

fn def_json(d: &PotentialDef) -> Value {
    json!({
        "name": d.name,
        "kind": kind_name(d.kind),
        "voltage": d.voltage,
        "color": d.color,
        "cross_section": d.cross_section,
        "description": d.description,
    })
}

fn class_json(prj: &Project, c: &ConnectionClass) -> Value {
    let wires = prj.pages.iter().flat_map(|pg| &pg.wires).filter(|w| w.class == c.name).count();
    json!({
        "name": c.name,
        "color": c.color,
        "cross_section": c.cross_section,
        "wire_type": c.wire_type,
        "description": c.description,
        "wires": wires,
    })
}

fn classes(prj: &Project) -> Value {
    json!({ "connection_classes": prj.connection_classes.iter().map(|c| class_json(prj, c)).collect::<Vec<_>>() })
}

fn list(prj: &Project) -> Result<Value, String> {
    Ok(json!({
        "potentials": prj.potentials.iter().map(def_json).collect::<Vec<_>>(),
        "wire_defaults": { "color": prj.wire_defaults.color, "cross_section": prj.wire_defaults.cross_section },
        "wire_colors": prj.wire_colors,
        "color_codes": prj.wire_defaults.colors.iter().map(code_json).collect::<Vec<_>>(),
    }))
}

fn code_json(c: &ColorCode) -> Value {
    let [r, g, b] = c.rgb;
    json!({ "code": c.code, "name": c.name, "color": format!("#{r:02X}{g:02X}{b:02X}") })
}

fn list_potentials(prj: &Project, _: &Args) -> Result<Value, String> {
    list(prj)
}

fn set_potential(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let name = a.req("name").trim().to_string();
        if name.is_empty() {
            return Err(tr_fmt!("Missing parameter: {}", "name"));
        }
        let kind = match a.str("kind") {
            Some(k) => Some(KINDS.iter().find(|x| x.0 == k.trim().to_ascii_lowercase()).map(|x| x.1).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown potential kind: {}", k)))?),
            None => None,
        };
        if let Some(new) = a.str("new_name").map(str::trim).filter(|n| *n != name) {
            if new.is_empty() || prj.potential(new).is_some() {
                return Err(crate::coded(crate::ErrorKind::NameConflict, tr_fmt!("Potential {} already exists", new)));
            }
        }
        let color = a.str("color").map(|v| wire_color(prj, v)).transpose()?;
        let cross = a.str("cross_section").map(cross_section).transpose()?;
        let i = match prj.potentials.iter().position(|p| p.name == name) {
            Some(i) => i,
            None => {
                prj.potentials.push(PotentialDef { name: name.clone(), ..Default::default() });
                prj.potentials.len() - 1
            }
        };
        let d = &mut prj.potentials[i];
        if let Some(k) = kind {
            d.kind = k;
        }
        for (field, value) in [("voltage", &mut d.voltage), ("description", &mut d.description)] {
            if let Some(v) = a.str(field) {
                *value = v.trim().into();
            }
        }
        if let Some(c) = color {
            d.color = c;
        }
        if let Some(c) = cross {
            d.cross_section = c;
        }
        if let Some(new) = a.str("new_name") {
            d.name = new.trim().into();
        }
        Ok(def_json(d))
    })
}

fn set_connection_class(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let name = a.req("name").trim().to_string();
        if name.is_empty() {
            return Err(tr_fmt!("Missing parameter: {}", "name"));
        }
        let new = a.str("new_name").map(str::trim).filter(|n| *n != name);
        if let Some(new) = new {
            if new.is_empty() {
                return Err(tr("A connection class needs a name").into());
            }
            if prj.connection_class(new).is_some() {
                return Err(crate::coded(crate::ErrorKind::NameConflict, tr_fmt!("Connection class {} already exists", new)));
            }
            let released = prj.class_released(&name);
            if !released.is_empty() {
                return Err(released.refuse());
            }
        }
        let color = a.str("color").map(|v| wire_color(prj, v)).transpose()?;
        let cross = a.str("cross_section").map(cross_section).transpose()?;
        let i = match prj.connection_classes.iter().position(|c| c.name == name) {
            Some(i) => i,
            None => {
                prj.connection_classes.push(ConnectionClass { name: name.clone(), ..Default::default() });
                prj.connection_classes.len() - 1
            }
        };
        let c = &mut prj.connection_classes[i];
        for (field, value) in [("wire_type", &mut c.wire_type), ("description", &mut c.description)] {
            if let Some(v) = a.str(field) {
                *value = v.trim().into();
            }
        }
        if let Some(v) = color {
            c.color = v;
        }
        if let Some(v) = cross {
            c.cross_section = v;
        }
        if let Some(new) = new {
            c.name = new.to_string();
            prj.rename_class_references(&name, new);
        }
        Ok(class_json(prj, &prj.connection_classes[i]))
    })
}

fn remove_connection_class(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let name = a.req("name");
        let i = prj.connection_classes.iter().position(|c| c.name == name).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No connection class {}", name)))?;
        let released = prj.move_class_references(name, "")?;
        prj.connection_classes.remove(i);
        let mut v = classes(prj);
        v["wires_released"] = json!(released);
        Ok(v)
    })
}

fn delete_potential(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let name = a.req("name");
        let i = prj.potentials.iter().position(|p| p.name == name).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No potential definition {}", name)))?;
        prj.potentials.remove(i);
        list(prj)
    })
}

fn set_wire_defaults(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let color = a.str("color").map(|v| wire_color(prj, v)).transpose()?;
        let cross = a.str("cross_section").map(cross_section).transpose()?;
        if let Some(v) = color {
            prj.wire_defaults.color = v;
        }
        if let Some(v) = cross {
            prj.wire_defaults.cross_section = v;
        }
        list(prj)
    })
}

fn set_wire_colors(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        prj.wire_colors = a.flag("enabled");
        list(prj)
    })
}

fn set_color_code(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let code = openecraft_core::potentials::own_color_code(a.req("code"))?;
        let rgb = a.str("color").map(hex_color).transpose()?;
        let colors = &mut prj.wire_defaults.colors;
        let c = match colors.iter().position(|c| normalize_color(&c.code) == code) {
            Some(i) => &mut colors[i],
            None => {
                let rgb = rgb.ok_or_else(|| tr_fmt!("Missing parameter: {}", "color"))?;
                colors.push(ColorCode { code: code.clone(), name: String::new(), rgb });
                colors.last_mut().expect("pushed")
            }
        };
        c.code = code;
        if let Some(rgb) = rgb {
            c.rgb = rgb;
        }
        if let Some(name) = a.str("name") {
            c.name = name.trim().into();
        }
        Ok(code_json(c))
    })
}

fn delete_color_code(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let code = normalize_color(a.req("code"));
        let i = prj.wire_defaults.colors.iter().position(|c| normalize_color(&c.code) == code).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No wire colour code {} in the project", code)))?;
        let uses = openecraft_core::potentials::color_code_uses(prj, &code);
        if uses > 0 {
            return Err(tr_fmt!("Wire colour code {} is used {} times (wires, potentials, wire default)", code, uses));
        }
        prj.wire_defaults.colors.remove(i);
        list(prj)
    })
}

fn load_preset(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let preset = match a.req("preset").trim().to_ascii_lowercase().replace(['-', ' '], "").as_str() {
            "iec60204" | "iec602041" => Preset::Iec60204,
            "iec60445" => Preset::Iec60445,
            p => return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown preset: {}", p))),
        };
        prj.apply_preset(preset);
        list(prj)
    })
}

#[cfg(test)]
mod tests;
