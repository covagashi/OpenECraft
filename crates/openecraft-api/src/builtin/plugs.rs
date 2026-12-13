//! Plug commands: plugs with their pins, both sides of each pin and unused pins, the
//! pin-out on the mating face and flat cables on IDC connectors.

use crate::params::{optional, param, Args, Kind};
use crate::{Ctx, Info, Plugin, Registry};
use super::{add_ctx_commands, info, CtxSpec};
use openecraft_core::model::Project;
use openecraft_core::netlist::Netlist;
use openecraft_core::pinout::{self, Side};
use openecraft_core::plugs;
use openecraft_core::symbols::PinKind;
use openecraft_i18n::{tr_const, tr_fmt};
use serde_json::{json, Value};

pub struct Plugs;

impl Plugin for Plugs {
    fn info(&self) -> Info {
        info("plugs", tr_const!("Plugs"), tr_const!("Plugs and their pins"))
    }

    fn register(&self, reg: &mut Registry) -> Result<(), String> {
        add_ctx_commands(reg, CTX_COMMANDS)
    }
}

/// The commands of the area, run through a [`Ctx`]: those that read take `ctx.project()`, the
/// others change the project as typed ops.
pub static CTX_COMMANDS: &[CtxSpec] = &[
    CtxSpec {
        name: "list_plugs",
        help: tr_const!("Lists the plugs with the number of pins used, the pin count of their parts and the parts"),
        params: &[],
        run: |c, a| list_plugs(c.project(), a),
    },
    CtxSpec {
        name: "get_plug",
        help: tr_const!("Shows the pins of a plug in plug order: what is connected on the socket side and on the pin side, potential, unused pins"),
        params: &[param("plug", Kind::Str, tr_const!("Plug tag, e.g. -X10"))],
        run: |c, a| get_plug(c.project(), a),
    },
    CtxSpec {
        name: "get_pinout",
        help: tr_const!("Shows the mating face of a plug: pin layout of its part, the position of each pin on the face (mm, seen on the pin side) with potential, wire colour and cable core of both sides"),
        params: &[param("plug", Kind::Str, tr_const!("Plug tag, e.g. -X10"))],
        run: |c, a| get_pinout(c.project(), a),
    },
    CtxSpec {
        name: "connect_flat_cable",
        help: tr_const!("Makes the wires at the pins of a plug cores of a flat (ribbon) cable: pin n takes core n, as on IDC connectors"),
        params: &[
            param("cable", Kind::Str, tr_const!("Cable tag, e.g. -W20")),
            param("plug", Kind::Str, tr_const!("Plug tag, e.g. -X10")),
            optional("side", Kind::Str, tr_const!("Side of the plug the cable leaves: socket or pin (default: socket)")),
        ],
        run: connect_flat_cable,
    },
    CtxSpec {
        name: "move_plug_pin",
        help: tr_const!("Moves a pin of a plug before another pin; nothing is renumbered"),
        params: &[
            param("plug", Kind::Str, tr_const!("Plug tag, e.g. -X10")),
            param("pin", Kind::Str, tr_const!("Pin designation")),
            optional("before", Kind::Str, tr_const!("Pin designation to put it before; without it: at the end")),
        ],
        run: |c, a| {
            c.edit(|prj| {
                require_plug(prj, a.req("plug"))?;
                // As written: an empty designation is one; without `before` the end.
                plugs::move_pin(prj, a.req("plug"), a.req("pin"), a.str("before"))?;
                get_plug(prj, a)
            })
        },
    },
    CtxSpec {
        name: "sort_plug_pins",
        help: tr_const!("Forgets the manual order of the pins of a plug: they follow their designations"),
        params: &[param("plug", Kind::Str, tr_const!("Plug tag, e.g. -X10"))],
        run: |c, a| {
            c.edit(|prj| {
                require_plug(prj, a.req("plug"))?;
                plugs::sort(prj, a.req("plug"));
                get_plug(prj, a)
            })
        },
    },
];

fn list_plugs(prj: &Project, _: &Args) -> Result<Value, String> {
    Ok(plugs::plug_tags(prj)
        .into_iter()
        .map(|tag| {
            let parts: Vec<String> = prj.devices.get(&tag).map(|d| d.parts.iter().map(|r| r.number.clone()).collect()).unwrap_or_default();
            json!({
                "plug": tag,
                "pins_used": plugs::designations(prj, &tag).len(),
                "pin_count": plugs::capacity(prj, &tag),
                "parts": parts,
            })
        })
        .collect())
}

fn get_plug(prj: &Project, a: &Args) -> Result<Value, String> {
    let plug = a.req("plug");
    require_plug(prj, plug)?;
    let (nl, open) = (Netlist::build(prj, true), Netlist::build(prj, false));
    let kind = |k: PinKind| match k {
        PinKind::Pair => "pair",
        PinKind::Male => "male",
        PinKind::Female => "female",
    };
    let rows: Vec<Value> = plugs::rows(prj, plug, &nl, &open)
        .into_iter()
        .map(|r| {
            json!({
                "pin": r.label,
                "spare": r.pins.is_empty(),
                "symbols": r.pins.iter().map(|p| json!({ "id": p.id, "page": prj.pages[p.page].name, "kind": kind(p.kind) })).collect::<Vec<_>>(),
                "socket_side": r.socket,
                "pin_side": r.pin,
                "potential": r.potential,
                "function_text": r.function_text,
            })
        })
        .collect();
    Ok(json!({ "plug": plug, "pin_count": plugs::capacity(prj, plug), "pins": rows }))
}

fn require_plug(prj: &Project, plug: &str) -> Result<(), String> {
    if plugs::plug_tags(prj).iter().any(|t| t == plug) { Ok(()) } else { Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No plug {}", plug))) }
}

fn get_pinout(prj: &Project, a: &Args) -> Result<Value, String> {
    let plug = a.req("plug");
    require_plug(prj, plug)?;
    let (nl, open) = (Netlist::build(prj, true), Netlist::build(prj, false));
    let po = pinout::pinout(prj, plug, &nl, &open);
    let end = |e: &pinout::End| json!({ "targets": e.targets, "color": e.color, "core": e.core });
    let pins: Vec<Value> = po
        .pins
        .iter()
        .map(|p| {
            let at = p.slot.and_then(|s| po.face.slots.get(s)).map(|[x, y]| json!([(x * 100.0).round() / 100.0, (y * 100.0).round() / 100.0]));
            json!({ "pin": p.label, "spare": !p.used(), "at": at, "potential": p.potential, "function_text": p.function_text, "pin_side": end(&p.pin), "socket_side": end(&p.socket) })
        })
        .collect();
    let parts: Vec<Value> = po.parts.iter().map(|(n, d, g)| json!({ "part": n, "description": d, "gender": g })).collect();
    Ok(json!({ "plug": plug, "parts": parts, "layout": po.layout.as_ref().map(|l| l.text()), "coding": po.coding, "pins": pins }))
}

fn connect_flat_cable(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let plug = a.req("plug");
        require_plug(prj, plug)?;
        let side = match a.str("side").unwrap_or("socket") {
            "socket" => Side::Socket,
            "pin" => Side::Pin,
            other => return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown side {} (socket or pin)", other))),
        };
        let wires = pinout::connect_flat_cable(prj, a.req("cable"), plug, side)?;
        Ok(json!({ "cable": a.req("cable"), "plug": plug, "wires": wires }))
    })
}

#[cfg(test)]
mod tests;
