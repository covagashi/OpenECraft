//! Table commands: devices, connections, terminals, cables, plug pins, PLC points, pages and parts as rows to read and change in bulk,
//! and the CSV round trip.

use crate::params::{optional, param, Args, Kind, Param};
use crate::{Ctx, Info, Plugin, Registry};
use super::{add_ctx_commands, info, CtxSpec};
use openecraft_core::model::Project;
use openecraft_core::netlist::Netlist;
use openecraft_core::search::{self, Query};
use openecraft_core::tables::{self, TableKind};
use openecraft_i18n::{tr_const, tr_fmt};
use serde_json::{json, Value};

pub struct Tables;

impl Plugin for Tables {
    fn info(&self) -> Info {
        info("tables", tr_const!("Tables"), tr_const!("Changes the device, connection and terminal tables"))
    }

    fn register(&self, reg: &mut Registry) -> Result<(), String> {
        add_ctx_commands(reg, CTX_COMMANDS)
    }
}

/// The commands of the area, run through a [`Ctx`]: those that read take `ctx.project()`, the
/// others change the project as typed ops.
pub static CTX_COMMANDS: &[CtxSpec] = &[
    CtxSpec {
        name:"trace_wire_routes",
        help:tr_const!("Traces local drawn routes between exact connection points, including interruption points"),
        params:&[param("routes",Kind::Object,tr_const!("Object with pairs of from and to symbol IDs and zero-based pin indices"))],
        run: |c, a| trace_wire_routes(c.project(), a),
    },
    CtxSpec {
        name: "list_connections",
        help: tr_const!("Lists native point-to-point wiring connections by symbol ID and pin index"),
        params: &[],
        run: |c, a| list_connections(c.project(), a),
    },
    CtxSpec {
        name: "list_nets",
        help: tr_const!("Lists native net membership by symbol ID and pin index"),
        params: &[optional("bridge_terminals", Kind::Bool, tr_const!("Include internal terminal bridges"))],
        run: |c, a| list_nets(c.project(), a),
    },
    CtxSpec {
        name: "find",
        help: tr_const!("Finds text in the whole project: pages, device tags, function texts, free texts, wire numbers, terminals, cables, parts, descriptions and the values of defined properties"),
        params: &[
            optional("text", Kind::Str, tr_const!("Text to find (not needed with compare)")),
            optional("case_sensitive", Kind::Bool, tr_const!("Match case")),
            optional("whole_word", Kind::Bool, tr_const!("Whole words only")),
            optional("kinds", Kind::Str, tr_const!("Only these kinds, separated by commas: page, device, function_text, text, wire_number, terminal, cable, part, description, property")),
            optional("property", Kind::Str, tr_const!("Only the values of this property, by key or name")),
            optional("compare", Kind::Str, tr_const!("With property: operator and value in a unit of the property instead of the text, e.g. \"> 2 kW\"")),
        ],
        run: |c, a| find(c.project(), a),
    },
    CtxSpec {
        name: "replace_text",
        help: tr_const!("Replaces text in free texts, function texts, page, device and cable descriptions of the whole project; released pages stay"),
        params: &[
            param("find", Kind::Str, tr_const!("Text to find")),
            param("replace", Kind::Str, tr_const!("Replacement")),
            optional("case_sensitive", Kind::Bool, tr_const!("Match case")),
            optional("whole_word", Kind::Bool, tr_const!("Whole words only")),
            optional("kinds", Kind::Str, tr_const!("Only these kinds, separated by commas: page, function_text, text, description")),
        ],
        run: replace_text,
    },
    CtxSpec {
        name: "table_set",
        help: tr_const!("Changes a cell of a table: device tag, function text, description, part; wire number, colour, cross-section, cable, core; strip, terminal"),
        params: &[KIND, param("key", Kind::Str, tr_const!("Row key (from table_get)")), param("column", Kind::Str, tr_const!("Column name, e.g. Description")), param("value", Kind::Str, tr_const!("New value"))],
        run: table_set,
    },
    CtxSpec {
        name: "table_replace",
        help: tr_const!("Finds and replaces text in a column of all (filtered) rows; without find the column is filled with the replacement"),
        params: &[
            KIND,
            param("column", Kind::Str, tr_const!("Column name, e.g. Description")),
            optional("find", Kind::Str, tr_const!("Text to find; empty: fill")),
            param("replace", Kind::Str, tr_const!("Replacement")),
            optional("filter", Kind::Str, tr_const!("Only rows containing this text, or rows whose property satisfies a comparison such as power > 2 kW")),
        ],
        run: table_replace,
    },
];

pub const KIND: Param = param("table", Kind::Str, tr_const!("devices, connections, terminals, cables, plugs, plc, pages, parts, inspection or inspection_data"));

fn list_connections(prj: &Project, _: &Args) -> Result<Value, String> {
    let potentials = Netlist::build(prj, true);
    let open = Netlist::build(prj, false);
    let endpoint = |pin: openecraft_core::netlist::PinRef| {
        json!({"symbol":prj.pages[pin.page].symbols[pin.sym].id,"pin":pin.pin})
    };
    Ok(Value::Array(openecraft_core::netlist::connections(prj, &potentials, &open).iter().map(|c| {
        json!({"key":c.key.to_string(),"from":endpoint(c.a),"to":endpoint(c.b),"potential":c.potential,"number":c.number,
               "color":c.color,"cross_section":c.cross_section,"wire_type":c.wire_type,"cable":c.cable,"core":c.core,"route_traced":c.route_traced,"wires":c.wires.iter().map(|(page,id)|json!({"page":prj.pages[*page].id,"id":id})).collect::<Vec<_>>()})
    }).collect()))
}

fn trace_wire_routes(prj:&Project,a:&Args)->Result<Value,String> {
    let invalid=||openecraft_i18n::tr("Invalid local wire route query");
    let pairs=a.value("routes").and_then(|v|v.get("pairs")).and_then(Value::as_array).ok_or_else(invalid)?;
    let open=Netlist::build(prj,false);
    let routes=openecraft_core::netlist::LocalRoutes::new(prj,&open);
    let numbers=openecraft_core::wirenum::wire_numbers(prj,&open,None);
    pairs.iter().map(|pair| {
        let endpoint=|side:&str|->Result<(u64,usize),String> {
            let symbol=pair.get(side).and_then(|v|v.get("symbol")).and_then(Value::as_u64).ok_or_else(invalid)?;
            let pin=pair.get(side).and_then(|v|v.get("pin")).and_then(Value::as_u64).and_then(|p|usize::try_from(p).ok()).ok_or_else(invalid)?;
            Ok((symbol,pin))
        };
        let route=routes.route(endpoint("from")?,endpoint("to")?);
        let wires=route.iter().flatten().filter_map(|(page,id)| {
            let p=&prj.pages[*page];let w=p.wires.iter().find(|w|w.id==*id)?;
            Some(json!({"page":p.id,"id":id,"wire_type":w.wire_type,"color":w.color,"cross_section":w.cross_section,"number":numbers.get(id).cloned().unwrap_or_default()}))
        }).collect::<Vec<_>>();
        Ok(json!({"from":pair["from"],"to":pair["to"],"route_traced":route.is_some(),"wires":wires}))
    }).collect::<Result<Vec<_>,_>>().map(Value::Array)
}

fn list_nets(prj: &Project, a: &Args) -> Result<Value, String> {
    let netlist = Netlist::build(prj, a.value("bridge_terminals").and_then(Value::as_bool).unwrap_or(true));
    let mut pins: Vec<_> = netlist.pin_net.iter().map(|(&(symbol, pin), &net)| (symbol, pin, net)).collect();
    pins.sort_unstable();
    let mut points: Vec<_> = netlist.connection_point_net.iter().map(|(&(symbol, pin), &net)| (symbol, pin, net)).collect();
    points.sort_unstable();
    Ok(json!({
        "pins": pins.into_iter().map(|(symbol,pin,net)| json!({"symbol":symbol,"pin":pin,"net":net})).collect::<Vec<_>>(),
        "connection_points": points.into_iter().map(|(symbol,pin,net)| json!({"symbol":symbol,"pin":pin,"net":net})).collect::<Vec<_>>()
    }))
}

pub fn kind(a: &Args) -> Result<TableKind, String> {
    TableKind::from_key(a.req("table")).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown table: {}", a.req("table"))))
}

fn column(prj: &Project, kind: TableKind, name: &str) -> Result<usize, String> {
    tables::column_index(prj, kind, name).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown column: {}", name)))
}

fn table_set(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let kind = kind(a)?;
        let col = column(prj, kind, a.req("column"))?;
        let open = Netlist::build(prj, false);
        let changed = tables::set_cell(prj, &open, kind, a.req("key"), col, a.req("value"), &Default::default())?;
        Ok(json!({ "changed": changed }))
    })
}

fn table_replace(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let kind = kind(a)?;
        let col = column(prj, kind, a.req("column"))?;
        let (nl, open) = (Netlist::build(prj, true), Netlist::build(prj, false));
        let all = tables::rows_in(prj, &nl, &open, kind, &Default::default());
        let rows: Vec<tables::Row> = tables::filter_rows(prj, kind, &all, a.str("filter").unwrap_or(""))?.into_iter().cloned().collect();
        let (n, problems, refused) = tables::replace(prj, &open, kind, &rows, col, a.str("find").unwrap_or(""), a.req("replace"), &Default::default());
        // Rows on released pages: one refusal for all of them, so that nothing changes and one revision takes every row.
        if !refused.is_empty() {
            return Err(refused.refuse());
        }
        Ok(json!({ "changed": n, "problems": problems }))
    })
}

fn query(a: &Args) -> Result<Query, String> {
    let mut kinds = Vec::new();
    for code in crate::builtin::common::words(a.str("kinds").unwrap_or_default()) {
        kinds.push(search::Kind::from_code(code).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown kind: {}", code)))?);
    }
    // `find` searches `text`, `replace_text` replaces `find`.
    let text = a.str("find").or(a.str("text")).unwrap_or_default();
    let (property, compare) = (a.str("property").unwrap_or_default().trim().to_string(), a.str("compare").unwrap_or_default().trim().to_string());
    if (!compare.is_empty() || !property.is_empty()) && kinds.is_empty() {
        kinds.push(search::Kind::Property);
    }
    if compare.is_empty() && text.is_empty() {
        return Err(tr_fmt!("Missing parameter: {}", if a.value("find").is_some() { "find" } else { "text" }));
    }
    Ok(Query { text: text.to_string(), case_sensitive: a.flag("case_sensitive"), whole_word: a.flag("whole_word"), kinds, property, compare })
}

fn find(prj: &Project, a: &Args) -> Result<Value, String> {
    let q = query(a)?;
    search::check(prj, &q)?;
    let hits = search::find(prj, &q);
    Ok(Value::Array(
        hits.into_iter()
            .map(|h| json!({ "kind": h.kind.code(), "page": h.page.map(|p| prj.pages[p].name.clone()), "id": Some(h.item).filter(|i| *i != 0), "text": h.text }))
            .collect(),
    ))
}

fn replace_text(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let q = query(a)?;
        let n = search::replace(prj, &q, a.req("replace"));
        Ok(json!({ "changed": n }))
    })
}

#[cfg(test)]
mod tests;
