//! Reports built from formats (roadmap 3.20, `docs/roadmap/plans/3-20-report-definitions.md`):
//! a [`ReportDef`] gives the same [`Table`] as a report function.

use openecraft_core::block_format::{self, describe, evaluate_text_in, Derived};
use openecraft_core::format_lang::Value;
use openecraft_core::forms::{Aggregate, ReportColumn, ReportDef, ReportRoot};
use openecraft_core::model::{natural_cmp, Project};
use openecraft_core::netlist::Netlist;
use openecraft_core::properties::{DerivedKind, Object};
use openecraft_core::table::Table;
use std::cmp::Ordering;
use openecraft_core::analysis::Analysis;
use openecraft_core::ext::{ReadsFn, Report, ReportSteps, StepReads};
use openecraft_core::report_queries::{Area, Reader};
use std::hash::{DefaultHasher, Hash, Hasher};
use openecraft_core::params::Text;
use openecraft_i18n::tr_fmt;
use std::collections::HashMap;
use std::sync::Arc;

mod shipped;
pub use shipped::shipped;

/// What every definition reads of the project: the pages, the rest and the information (`project.*`).
const PROJECT: [Area; 3] = [Area::Pages, Area::Rest, Area::Info];

/// The areas of the analysis the rows of `root` come from.
pub fn root_areas(root: ReportRoot) -> &'static [Area] {
    match root {
        ReportRoot::Net | ReportRoot::PlcChannel => &[Area::Netlist],
        ReportRoot::Hose | ReportRoot::Tubing => &[Area::Open],
        ReportRoot::PctLoop => &[Area::Index],
        ReportRoot::Marker => &[Area::Index, Area::Connections],
        ReportRoot::Page | ReportRoot::Device | ReportRoot::Function | ReportRoot::Cable | ReportRoot::Part => &[],
    }
}

/// The areas a definition without a code step declares ([`Report::areas`]).
pub fn areas(def: &ReportDef) -> Vec<Area> {
    PROJECT.iter().chain(root_areas(def.root)).copied().collect()
}

/// The key of a definition for the queries ([`Report::key`]): a hash of all its fields and of the
/// registration of its declared code step (`ReportDef` has numbers that are not `Hash`; the key only
/// lives as long as the process).
fn key(def: &ReportDef, step: Option<&StepReads>) -> u64 {
    let mut h = DefaultHasher::new();
    format!("{def:?}").hash(&mut h);
    step.map(|s| s.id).hash(&mut h);
    h.finish()
}

/// The reads, areas and key ([`Report::key`]) of a definition and its declared code step (`None`: no step).
pub(crate) fn declared(def: &ReportDef, step: Option<StepReads>) -> (Arc<ReadsFn>, Vec<Area>, u64) {
    let key = key(def, step.as_ref());
    let mut areas = areas(def);
    areas.extend(step.iter().flat_map(|s| s.areas.iter().copied()).filter(|a| !areas.contains(a)).collect::<Vec<_>>());
    let def = def.clone();
    let reads: Arc<ReadsFn> = match step {
        Some(s) => Arc::new(move |rd: &Reader| (s.run)(rd, run_in(rd, &def)?)),
        None => Arc::new(move |rd: &Reader| run_in(rd, &def)),
    };
    (reads, areas, key)
}

/// The report definitions of a project as reports named by them, for
/// [`openecraft_core::ext::Registry::report_source`]; `steps` are the code steps they may
/// name; one that names a step none of them is is left out, as a report not available.
/// `run` looks its definition up by name in the project it runs on; `reads` holds the
/// definition as this version of the project has it ([`Report::key`]), so the source is
/// asked again for each version. A definition with a code step that declares its reads
/// ([`openecraft_core::ext::Registry::report_step_reads`]) reads its areas and those of the
/// step; one with a step that does not reads everything: the step gets the whole project and analysis.
pub fn reports(prj: &Project, steps: &ReportSteps) -> Vec<Report> {
    prj.forms
        .report_defs
        .iter()
        .filter(|d| !d.name.is_empty() && (d.code.is_empty() || steps.contains_key(&d.code)))
        .map(|d| {
            let (name, steps) = (d.name.clone(), steps.clone());
            let title = if d.title.is_empty() { d.name.clone() } else { d.title.clone() };
            let step = steps.get(&d.code).and_then(|s| s.reads.clone());
            let declared = (d.code.is_empty() || step.is_some()).then(|| declared(d, step));
            Report {
                name: d.name.clone(),
                title: Text::Owned(title),
                keywords: Vec::new(),
                run: Arc::new(move |prj: &Project, an: &Analysis| match prj.forms.report_defs.iter().find(|d| d.name == name) {
                    Some(d) => run_with(prj, an, d, &steps),
                    None => Err(tr_fmt!("Unknown report: {}", name)),
                }),
                areas: declared.as_ref().map(|(_, a, _)| a.clone()).unwrap_or_default(),
                key: declared.as_ref().map(|(_, _, k)| *k),
                reads: declared.map(|(r, _, _)| r),
                stamp: None,
            }
        })
        .collect()
}

/// The page index and item a row jumps to.
type Target = Option<(usize, u64)>;

/// What a row is evaluated at: an object, or the element of its set `ReportDef::each` of that index.
type At = (Object, Option<usize>);

/// The table of a report definition after its code step (`ReportDef::code`), one of `steps`.
pub fn run_with(prj: &Project, an: &Analysis, def: &ReportDef, steps: &ReportSteps) -> Result<Table, String> {
    let table = run(prj, an, def)?;
    if def.code.is_empty() {
        return Ok(table);
    }
    match steps.get(&def.code) {
        Some(step) => (step.run)(prj, an, table),
        None => Err(tr_fmt!("Unknown report step: {}", def.code)),
    }
}

/// [`run`] on a project without its analysis: it is built only when the root needs it.
pub fn run_alone(prj: &Project, def: &ReportDef) -> Result<Table, String> {
    let an = if def.root.analysed() { Analysis::build(prj) } else { Analysis::default() };
    run(prj, &an, def)
}

/// The table of a report definition without its code step; a format that does not parse is
/// refused. `an` is the analysis of `prj`, read by roots that are [`ReportRoot::analysed`].
pub fn run(prj: &Project, an: &Analysis, def: &ReportDef) -> Result<Table, String> {
    table(prj, derived(prj, def.root, &Reader::plain(prj, an)), def)
}

/// [`run`] through a reader of the queries: the project as [`PROJECT`] has it and the areas of
/// the analysis the root reads.
fn run_in(rd: &Reader, def: &ReportDef) -> Result<Table, String> {
    let prj = rd.view(&PROJECT);
    table(&prj, derived(&prj, def.root, rd), def)
}

/// The rows of an analysed root from the areas of the analysis `rd` reads; none for a root of the project.
fn derived(prj: &Project, root: ReportRoot, rd: &Reader) -> Option<DerivedRows> {
    match root {
        ReportRoot::Net => Some(DerivedRows::nets(prj, rd.netlist())),
        ReportRoot::PlcChannel => Some(DerivedRows::plc(prj, rd.netlist())),
        ReportRoot::Hose => Some(DerivedRows::hoses(prj, rd.open())),
        ReportRoot::Tubing => Some(DerivedRows::tubing(prj, rd.open())),
        ReportRoot::PctLoop => Some(DerivedRows::loops(prj, rd.index())),
        ReportRoot::Marker => Some(DerivedRows::markers(prj, rd.index(), rd.connections())),
        ReportRoot::Page | ReportRoot::Device | ReportRoot::Function | ReportRoot::Cable | ReportRoot::Part => None,
    }
}

/// The table of a definition from its formats on `prj`, with the rows of an analysed root.
fn table(prj: &Project, derived: Option<DerivedRows>, def: &ReportDef) -> Result<Table, String> {
    let formats = [&def.filter, &def.each].into_iter().chain(def.sorts.iter().map(|s| &s.format)).chain(&def.groups).chain(def.columns.iter().map(|c| &c.format));
    for f in formats.filter(|f| !f.trim().is_empty()) {
        block_format::parse(f).map_err(|e| describe(f, &e))?;
    }
    let eval = |obj: &Object, text: &str| -> Value {
        match evaluate_text_in(prj, derived.as_ref().map(|d| d as &dyn Derived), obj, text) {
            Ok(c) => c.value,
            Err(e) => Value::Error(describe(text, &e)),
        }
    };
    let each = def.each.trim();
    // A format at an element of `each` is the element of the list the format gives mapped over the set.
    // shortcut: maps the whole set for every element (quadratic per object), fine for the sets of one object.
    let eval_at = |at: &At, text: &str| -> Value {
        match at.1 {
            None => eval(&at.0, text),
            Some(k) => match eval(&at.0, &format!("map({each}, ({text}))")) {
                Value::List(v) => v.into_iter().nth(k).unwrap_or(Value::Empty),
                e @ Value::Error(_) => e,
                v if k == 0 => v,
                _ => Value::Empty,
            },
        }
    };
    let mut rows = objects(prj, def.root, derived.as_ref())
        .into_iter()
        .filter(|(obj, _)| def.filter.trim().is_empty() || eval(obj, &def.filter).truth())
        .flat_map(|(obj, target)| {
            let ks: Vec<Option<usize>> = if each.is_empty() { vec![None] } else { (0..eval(&obj, &format!("count({each})")).num().unwrap_or(0.0) as usize).map(Some).collect() };
            ks.into_iter().map(move |k| ((obj.clone(), k), target))
        })
        .map(|(at, target)| {
            let keys = def.sorts.iter().map(|s| eval_at(&at, &s.format)).collect();
            (at, target, keys)
        })
        .collect::<Vec<(At, Target, Vec<Value>)>>();
    rows.sort_by(|a, b| {
        def.sorts.iter().zip(a.2.iter().zip(&b.2)).map(|(s, (x, y))| if s.descending { compare(y, x) } else { compare(x, y) }).find(|o| o.is_ne()).unwrap_or(Ordering::Equal)
    });
    // Each row of the table: its target and the objects it stands for.
    let mut groups: Vec<(Target, Vec<&At>)> = Vec::new();
    let mut by_key: HashMap<Vec<String>, usize> = HashMap::new();
    for (obj, target, _) in &rows {
        if def.groups.is_empty() {
            groups.push((*target, vec![obj]));
            continue;
        }
        let key = def.groups.iter().map(|g| if g.trim().is_empty() { String::new() } else { eval_at(obj, g).text() }).collect();
        let i = *by_key.entry(key).or_insert_with(|| {
            groups.push((*target, Vec::new()));
            groups.len() - 1
        });
        groups[i].1.push(obj);
    }
    let cell = |c: &ReportColumn, objs: &[&At], total: bool| -> String {
        if c.format.trim().is_empty() {
            return String::new();
        }
        let values = || objs.iter().map(|o| eval_at(o, &c.format));
        match c.aggregate {
            None if total => String::new(),
            None => objs.first().map(|o| eval_at(o, &c.format).text()).unwrap_or_default(),
            Some(Aggregate::Count) => objs.len().to_string(),
            Some(Aggregate::List) => {
                let mut seen: Vec<String> = Vec::new();
                for t in values().map(|v| v.text()).filter(|t| !t.is_empty()) {
                    if !seen.contains(&t) {
                        seen.push(t);
                    }
                }
                seen.join(", ")
            }
            Some(a) => combine(a, values().filter(|v| *v != Value::Empty).collect()).text(),
        }
    };
    let mut cells: Vec<Vec<String>> = groups.iter().map(|(_, objs)| def.columns.iter().map(|c| cell(c, objs, false)).collect()).collect();
    let mut targets: Vec<Option<(usize, u64)>> = groups.iter().map(|g| g.0).collect();
    if def.total {
        let all: Vec<&At> = rows.iter().map(|r| &r.0).collect();
        cells.push(def.columns.iter().map(|c| cell(c, &all, true)).collect());
        targets.push(None);
    }
    let shown: Vec<usize> = (0..def.columns.len()).filter(|&i| !def.columns[i].optional || cells.iter().any(|r| !r[i].is_empty())).collect();
    let mut t = Table::new(shown.iter().map(|&i| def.columns[i].header.clone()));
    t.widths = shown.iter().map(|&i| if def.columns[i].width > 0.0 { def.columns[i].width } else { 1.0 }).collect();
    for (target, row) in targets.into_iter().zip(cells) {
        t.push(shown.iter().map(|&i| row[i].clone()).collect(), target);
    }
    t.tag_columns = shown.iter().enumerate().filter(|(_, &i)| def.columns[i].tags).map(|(k, _)| k).collect();
    t.device_link_columns = shown.iter().enumerate().filter(|(_, &i)| def.columns[i].device_links).map(|(k, _)| k).collect();
    t.sum_rows = usize::from(def.total);
    Ok(t)
}

/// The sum, least, greatest or mean of values: quantities of one kind in the unit of the
/// first, other values as numbers; nothing for no values.
fn combine(a: Aggregate, values: Vec<Value>) -> Value {
    let Some(first) = values.first() else { return Value::Empty };
    let fold = |xs: Vec<f64>| -> f64 {
        let n = xs.len() as f64;
        match a {
            Aggregate::Min => xs.into_iter().fold(f64::INFINITY, f64::min),
            Aggregate::Max => xs.into_iter().fold(f64::NEG_INFINITY, f64::max),
            Aggregate::Avg => xs.into_iter().sum::<f64>() / n,
            _ => xs.into_iter().sum(),
        }
    };
    if let Value::Quantity { group, unit, .. } = first {
        let si: Option<Vec<f64>> = values.iter().map(|v| match v {
            Value::Quantity { si, group: g, .. } if g == group => Some(*si),
            _ => None,
        }).collect();
        if let Some(si) = si {
            return Value::Quantity { si: fold(si), group: *group, unit };
        }
    }
    match values.iter().map(Value::num).collect::<Result<Vec<f64>, String>>() {
        Ok(xs) => Value::Num(fold(xs)),
        Err(e) => Value::Error(e),
    }
}

/// The objects of a kind in the order of the project, each with the place a row jumps to;
/// `derived` are the rows of an analysed root.
fn objects(prj: &Project, root: ReportRoot, derived: Option<&DerivedRows>) -> Vec<(Object, Option<(usize, u64)>)> {
    match root {
        ReportRoot::Page => prj.pages.iter().enumerate().map(|(i, p)| (Object::Page(p.id), Some((i, 0)))).collect(),
        ReportRoot::Function => prj.pages.iter().enumerate().flat_map(|(i, p)| p.symbols.iter().map(move |s| (Object::Function(s.id), Some((i, s.id))))).collect(),
        // A device leads to its main function, else to its first symbol; a cable to its first definition line.
        ReportRoot::Device => prj
            .all_tags()
            .into_iter()
            .map(|t| {
                let target = openecraft_core::properties::device_symbols(prj, &t).first().map(|(i, s)| (*i, s.id));
                (Object::Device(t), target)
            })
            .collect(),
        ReportRoot::Cable => prj
            .cables
            .iter()
            .map(|c| {
                let target = prj.pages.iter().enumerate().find_map(|(i, p)| p.cable_defs.iter().find(|d| d.cable == c.tag).map(|d| (i, d.id)));
                (Object::Cable(c.tag.clone()), target)
            })
            .collect(),
        ReportRoot::Part => prj.parts.iter().map(|p| (Object::Part(p.number.clone()), None)).collect(),
        ReportRoot::Net | ReportRoot::PlcChannel | ReportRoot::Hose | ReportRoot::Tubing | ReportRoot::PctLoop | ReportRoot::Marker => derived.map(|d| (0..d.rows.len()).map(|i| (Object::Derived(d.kind, i as u32), d.rows[i].1)).collect()).unwrap_or_default(),
    }
}

/// The rows of an analysed root, built once per run from the parts of the analysis it reads:
/// the properties of each by name.
pub struct DerivedRows {
    kind: DerivedKind,
    rows: Vec<(Vec<(&'static str, Value)>, Target)>,
}

impl Derived for DerivedRows {
    fn value(&self, obj: &Object, names: &[String]) -> Option<Value> {
        let Object::Derived(kind, i) = obj else { return None };
        let name = match names {
            [k] => k,
            [of, k] if *of == kind.key() => k,
            _ => return None,
        };
        let (values, _) = self.rows.get(*i as usize).filter(|_| *kind == self.kind)?;
        values.iter().find(|(k, _)| *k == name.as_str()).map(|(_, v)| v.clone())
    }
}

impl DerivedRows {
    /// The nets of a netlist in the natural order of their names: `name`, `named` (`true` or
    /// empty), `type` (of a defined potential), `voltage`, `color`, `cross_section`,
    /// `connection_points` (the tagged pins) and `pages`.
    pub fn nets(prj: &Project, nl: &Netlist) -> Self {
        let mut nets: Vec<_> = nl.nets.iter().collect();
        nets.sort_by(|a, b| natural_cmp(&a.name, &b.name));
        let rows = nets
            .into_iter()
            .map(|net| {
                let (pins, pages) = crate::reports::potential_cells(prj, net);
                let defined = prj.potential(&net.name);
                let def = defined.cloned().unwrap_or_default();
                let values = [
                    ("name", net.name.clone()),
                    ("named", if net.named { "true".into() } else { String::new() }),
                    ("type", defined.map(|_| def.kind.title().to_string()).unwrap_or_default()),
                    ("voltage", def.voltage),
                    ("color", def.color),
                    ("cross_section", def.cross_section),
                    ("connection_points", pins),
                    ("pages", pages),
                ];
                (values.into_iter().map(|(k, v)| (k, text_value(&v))).collect(), None)
            })
            .collect();
        DerivedRows { kind: DerivedKind::Net, rows }
    }

    /// The PLC points of a netlist in the order of the PLC assignment, each leading to its
    /// symbol: its cells there (`card`, `address`, `type`, `function_text`, `connected`,
    /// `location`) and `symbolic`.
    pub fn plc(prj: &Project, nl: &Netlist) -> Self {
        let rows = openecraft_core::plc::points(prj, nl)
            .into_iter()
            .map(|p| {
                let mut values = crate::reports::plc_cells(&p).to_vec();
                values.push(("symbolic", p.symbolic.clone()));
                (values.into_iter().map(|(k, v)| (k, text_value(&v))).collect(), Some((p.page, p.id)))
            })
            .collect();
        DerivedRows { kind: DerivedKind::PlcChannel, rows }
    }

    /// The hoses of the open netlist in the order of the hose list, each leading to the symbol
    /// at its first end: its cells there (`number`, `from`, `to`, `medium`, `size`, `color`,
    /// `length`, `page`).
    pub fn hoses(prj: &Project, open: &Netlist) -> Self {
        let rows = openecraft_core::fluid::hoses(prj, open)
            .iter()
            .map(|h| (crate::reports::hose_cells(prj, h).to_vec(), Some((h.a.page, prj.pages[h.a.page].symbols[h.a.sym].id))))
            .collect();
        DerivedRows { kind: DerivedKind::Hose, rows }
    }

    /// The rows of the tubing list from the hoses of the open netlist, in its order: `type`,
    /// `size`, `medium`, `part`, `pieces`, `length`, `bends` and `fittings`, and `length_text`
    /// (the length as the tubing list shows it).
    pub fn tubing(prj: &Project, open: &Netlist) -> Self {
        let hoses = openecraft_core::fluid::hoses(prj, open);
        let rows = openecraft_core::fluid::tubing(prj, &hoses)
            .iter()
            .map(|m| {
                let mut values = crate::reports::tubing_cells(m).to_vec();
                values.push(("length_text", text_value(&openecraft_core::fluid::length_text(m.length))));
                (values, None)
            })
            .collect();
        DerivedRows { kind: DerivedKind::Tubing, rows }
    }

    /// The PCT loops in the order of the PCT loop list, each leading to its first instrument:
    /// `name`, `description`, `functions`, `variable`, `range`, `devices` and `status`.
    pub fn loops(prj: &Project, idx: &openecraft_core::index::Index) -> Self {
        let rows = openecraft_core::process::loops(prj, idx).iter().map(|l| (crate::reports::pct_loop_cells(l).to_vec(), l.target)).collect();
        DerivedRows { kind: DerivedKind::Loop, rows }
    }

    /// The markers in the order of the marking report: `material`, `category`, `text`, `count`
    /// (a number), `enclosure` and `group` (what the marker belongs to).
    pub fn markers(prj: &Project, idx: &openecraft_core::index::Index, conns: &[openecraft_core::netlist::Connection]) -> Self {
        let rows = openecraft_core::marking::markers(prj, idx, conns).iter().map(|m| (crate::reports::marking_cells(m).to_vec(), None)).collect();
        DerivedRows { kind: DerivedKind::Marker, rows }
    }
}

/// A text as the value of a property: empty when it is.
pub(crate) fn text_value(s: &str) -> Value {
    if s.is_empty() { Value::Empty } else { Value::Text(s.to_string()) }
}

/// Numbers by value, everything else by its text in natural order.
fn compare(a: &Value, b: &Value) -> Ordering {
    match (a.num(), b.num()) {
        (Ok(x), Ok(y)) => x.total_cmp(&y),
        _ => natural_cmp(&a.text(), &b.text()),
    }
}

#[cfg(test)]
mod tests;
