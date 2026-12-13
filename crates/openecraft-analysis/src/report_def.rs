//! Reports built from formats (roadmap 3.20, `docs/roadmap/plans/3-20-report-definitions.md`):
//! a [`ReportDef`] gives the same [`Table`] as a report function.

use openecraft_core::block_format::{self, describe, evaluate_text};
use openecraft_core::format_lang::Value;
use openecraft_core::forms::{Aggregate, ReportColumn, ReportDef, ReportRoot};
use openecraft_core::model::{natural_cmp, Project};
use openecraft_core::properties::Object;
use openecraft_core::table::Table;
use std::cmp::Ordering;
use openecraft_core::analysis::Analysis;
use openecraft_core::ext::{Report, ReportSteps};
use openecraft_core::params::Text;
use openecraft_i18n::tr_fmt;
use std::collections::HashMap;
use std::sync::Arc;

/// The report definitions of a project as reports named by them, for
/// [`openecraft_core::ext::Registry::report_source`]; `steps` are the code steps they may
/// name; one that names a step none of them is is left out, as a report not available. A
/// report looks its definition up by name in the project it runs on, so a later version of
/// the project runs the later definition.
pub fn reports(prj: &Project, steps: &ReportSteps) -> Vec<Report> {
    prj.forms
        .report_defs
        .iter()
        .filter(|d| !d.name.is_empty() && (d.code.is_empty() || steps.contains_key(&d.code)))
        .map(|d| {
            let (name, steps) = (d.name.clone(), steps.clone());
            let title = if d.title.is_empty() { d.name.clone() } else { d.title.clone() };
            Report {
                name: d.name.clone(),
                title: Text::Owned(title),
                keywords: Vec::new(),
                run: Arc::new(move |prj: &Project, an: &Analysis| match prj.forms.report_defs.iter().find(|d| d.name == name) {
                    Some(d) => run_with(prj, an, d, &steps),
                    None => Err(tr_fmt!("Unknown report: {}", name)),
                }),
                reads: None,
                areas: Vec::new(),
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
    let table = run(prj, def)?;
    if def.code.is_empty() {
        return Ok(table);
    }
    match steps.get(&def.code) {
        Some(step) => step(prj, an, table),
        None => Err(tr_fmt!("Unknown report step: {}", def.code)),
    }
}

/// The table of a report definition without its code step; a format that does not parse is refused.
pub fn run(prj: &Project, def: &ReportDef) -> Result<Table, String> {
    let formats = [&def.filter, &def.each].into_iter().chain(def.sorts.iter().map(|s| &s.format)).chain(&def.groups).chain(def.columns.iter().map(|c| &c.format));
    for f in formats.filter(|f| !f.trim().is_empty()) {
        block_format::parse(f).map_err(|e| describe(f, &e))?;
    }
    let eval = |obj: &Object, text: &str| -> Value {
        match evaluate_text(prj, obj, text) {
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
    let mut rows = objects(prj, def.root)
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

/// The objects of a kind in the order of the project, each with the place a row jumps to.
fn objects(prj: &Project, root: ReportRoot) -> Vec<(Object, Option<(usize, u64)>)> {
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
    }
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
