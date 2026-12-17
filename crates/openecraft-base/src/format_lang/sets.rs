//! Sets, filters and aggregates (roadmap 2.7, PR 5). A name of a path can lead to a set of
//! objects of the model (the connection points of a function, the functions of a device,
//! what a connection point is wired to). Base knows no model: it asks a [`Resolve`] for the
//! [`Elem`]ents of a set and for the values at one of them.
//!
//! ```text
//! sum(connection_points.target.cross_section)       -- a set on the way gives a list
//! count(connection_points[kind = "PE"])             -- a filter in a path
//! map(filter(connection_points, kind = "L1"), target.name)
//! first(sort(device_functions, name, "desc"))
//! any(connection_points, kind = "PE")
//! ```
//!
//! Inside a filter, `map`, `sort`, `any`, `all` and `none` the names are read at the element
//! first (`kind` of the connection point), then as everywhere. A `[…]` that is a comparison
//! or a logical condition is a filter; any other is an index (`connection_points[2]`).
//! Sets are bounded by the project and every element a model visits costs one step, so a
//! set cannot run away; a set that is empty gives empty aggregates, not errors.
//!
//! The functions that take expressions (`filter`, `map`, `sort`, `distinct`, `first`,
//! `last`, `nth`, `any`, `all`, `none`) are run here for the tree evaluator and for the
//! compiled program alike: both give the same [`Node`] (the expressions as trees or as
//! code) to the same code, so they cannot differ. The aggregates take evaluated values and
//! are in the function table.

use super::eval::{arity, equals, failure, grow, order, weight_of, Elem, Eval, Fail, Options, Res, Resolve, Step, WEIGHT_PER_STEP};
use super::functions::{free, function, whole, Function};
use super::parse::{Arg, Bin, Expr, Kind, Seg, Un};
use super::value::Value;
use openecraft_i18n::tr_fmt;
use std::cmp::Ordering;
use std::collections::HashSet;

/// The functions that evaluate a set: names in `LAZY_FUNCTIONS`.
const SET_FUNCTIONS: &[&str] = &["filter", "map", "sort", "distinct", "first", "last", "nth", "any", "all", "none"];

pub(super) fn is_set_function(name: &str) -> bool {
    SET_FUNCTIONS.contains(&name)
}

/// A call of a function of sets (one with named values is no set call: it fails as any call).
pub(super) fn is_set_call(name: &str, args: &[Arg]) -> bool {
    is_set_function(name) && args.iter().all(|a| a.name.is_none())
}

/// Whether an index is a condition (a filter) and no position.
pub(super) fn is_filter(e: &Expr) -> bool {
    match &e.kind {
        Kind::Binary(op, ..) => matches!(op, Bin::Eq | Bin::Ne | Bin::Lt | Bin::Le | Bin::Gt | Bin::Ge | Bin::And | Bin::Or | Bin::Xor),
        Kind::Unary(Un::Not, _) | Kind::In(..) | Kind::Between(..) => true,
        _ => false,
    }
}

/// Whether a path has a filter.
pub(super) fn filters(segs: &[Seg]) -> bool {
    segs.iter().any(|s| s.index.as_deref().is_some_and(is_filter))
}

/// The arguments of a set function that are read at each element, as a range of positions
/// (the others are read where the call stands).
pub fn element_arguments(name: &str) -> std::ops::Range<usize> {
    match name {
        "filter" | "map" | "sort" | "any" | "all" | "none" => 1..2,
        _ => 0..0,
    }
}

// ------------------------------------------------------------------------ the expressions

/// What of a call or a path is run here: the expressions as trees (`B` is `&Expr`) or as
/// code (`B` is the instructions of a program).
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Node<B> {
    /// An expression that is no set.
    Body(B),
    /// A path that may lead to a set. `whole` reads it as an ordinary path when its names
    /// end in a property (not for a path with a filter, which is always a set).
    Path { parts: Vec<Part<B>>, whole: Option<B> },
    Call { name: String, args: Vec<Node<B>> },
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Part<B> {
    pub name: String,
    pub start: usize,
    pub index: Option<Index<B>>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Index<B> {
    /// `[kind = "PE"]`, run at each element.
    Filter(B),
    /// `[2]`, run once.
    Value(B),
}

/// The node of an expression: `body` makes what a part is run as. `variable` says whether a
/// name is a `let` variable (a path of that name alone is no set).
pub(super) fn build<'e, B>(e: &'e Expr, variable: &dyn Fn(&str) -> bool, body: &mut dyn FnMut(&'e Expr) -> B) -> Node<B> {
    match &e.kind {
        Kind::Path(segs) if !(segs.len() == 1 && segs[0].index.is_none() && variable(&segs[0].name)) => {
            let parts = segs
                .iter()
                .map(|s| Part {
                    name: s.name.clone(),
                    start: s.span.start,
                    index: s.index.as_deref().map(|i| if is_filter(i) { Index::Filter(body(i)) } else { Index::Value(body(i)) }),
                })
                .collect();
            let whole = if filters(segs) { None } else { Some(body(e)) };
            Node::Path { parts, whole }
        }
        Kind::Call(name, args) if is_set_call(name, args) => {
            let args = args.iter().enumerate().map(|(i, a)| if i == 0 { build(&a.value, variable, body) } else { Node::Body(body(&a.value)) }).collect();
            Node::Call { name: name.clone(), args }
        }
        _ => Node::Body(body(e)),
    }
}

/// The node of an expression for the tree evaluator.
pub(super) fn tree_node<'e>(e: &'e Expr, variable: &dyn Fn(&str) -> bool) -> Node<&'e Expr> {
    build(e, variable, &mut |x| x)
}

/// An evaluator the code of a set can run on: the tree evaluator (`B` is `&Expr`) or the
/// machine of a program (`B` is its code).
pub(super) trait Run<'a, B> {
    fn ev(&mut self) -> &mut Eval<'a>;
    /// Evaluates a body where the evaluator stands (the element, the variables).
    fn run(&mut self, body: &B) -> Res;
}

impl<'a, 'e> Run<'a, &'e Expr> for Eval<'a> {
    fn ev(&mut self) -> &mut Eval<'a> {
        self
    }

    fn run(&mut self, body: &&'e Expr) -> Res {
        self.eval(body)
    }
}

// ----------------------------------------------------------------------------- evaluation

/// What a node gives: elements of the model, or a value.
enum Out {
    Elems(Vec<Elem>),
    Value(Value),
}

/// The value of a node whose step was counted by the caller: a set is its elements as the
/// texts that name them.
pub(super) fn value<'a, B, H: Run<'a, B>>(h: &mut H, node: &Node<B>) -> Res {
    match out(h, node, false)? {
        Out::Value(v) => Ok(v),
        Out::Elems(elems) => refs(h, &elems),
    }
}

/// The elements of the set an expression gives, read once by the tree evaluator; `None` when it gives a value,
/// else why it failed.
pub fn members(expr: &Expr, resolve: &mut dyn Resolve, budget: u64) -> Result<Option<Vec<Elem>>, String> {
    let options = Options { budget, ..Options::default() };
    let mut ev = Eval::new(resolve, &options);
    let node = tree_node(expr, &|_| false);
    let found = out(&mut ev, &node, true);
    match found {
        Ok(Out::Elems(elems)) => Ok(Some(elems)),
        Ok(Out::Value(_)) => Ok(None),
        Err(f) => Err(failure(f, budget).text()),
    }
}

fn refs<'a, B, H: Run<'a, B>>(h: &mut H, elems: &[Elem]) -> Res {
    let mut items = Vec::with_capacity(elems.len());
    let mut held = 1;
    for e in elems {
        let v = h.ev().value_at(*e, &[])?;
        grow(&mut held, weight_of(&v))?;
        items.push(v);
    }
    h.ev().take(Value::List(items))
}

/// The node as elements or a value; `count` is whether this node's own step is still to be
/// counted (an argument; the caller counted a node it evaluates as an expression).
fn out<'a, B, H: Run<'a, B>>(h: &mut H, node: &Node<B>, count: bool) -> Result<Out, Fail> {
    match node {
        Node::Body(b) => Ok(Out::Value(h.run(b)?)),
        Node::Path { parts, whole } => match whole {
            None => {
                if count {
                    h.ev().tick()?;
                }
                path(h, parts)
            }
            Some(whole) => {
                let mut steps = Vec::with_capacity(parts.len());
                for p in parts {
                    let index = match &p.index {
                        Some(Index::Value(b)) => Some(h.run(b)?),
                        _ => None,
                    };
                    steps.push(Step { name: p.name.clone(), index, start: p.start });
                }
                match reach(h, None, &steps)? {
                    Some(elems) => {
                        if count {
                            h.ev().tick()?;
                        }
                        Ok(Out::Elems(elems))
                    }
                    None => Ok(Out::Value(h.run(whole)?)),
                }
            }
        },
        Node::Call { name, args } => {
            if count {
                h.ev().tick()?;
            }
            call(h, name, args)
        }
    }
}

/// The elements the steps lead to: from the element the evaluator stands at, else from the
/// object of the format; `None` when they end in a property.
fn reach<'a, B, H: Run<'a, B>>(h: &mut H, from: Option<&[Elem]>, steps: &[Step]) -> Result<Option<Vec<Elem>>, Fail> {
    match from {
        Some(elems) => {
            let mut all = Vec::new();
            for e in elems {
                match h.ev().members(Some(*e), steps)? {
                    Some(found) => all.extend(found),
                    None => return Ok(None),
                }
            }
            Ok(Some(all))
        }
        None => {
            if let Some(at) = h.ev().elem {
                if let Some(found) = h.ev().members(Some(at), steps)? {
                    return Ok(Some(found));
                }
            }
            h.ev().members(None, steps)
        }
    }
}

fn needs_objects(steps: &[Step]) -> Fail {
    let dotted = steps.iter().map(|s| s.name.as_str()).collect::<Vec<_>>().join(".");
    Fail::Error(tr_fmt!("{} does not lead to a set of objects", dotted))
}

/// Runs `f` with the evaluator reading names at the element.
fn at<'a, B, H: Run<'a, B>, R>(h: &mut H, e: Elem, f: impl FnOnce(&mut H) -> R) -> R {
    let before = h.ev().elem.replace(e);
    let r = f(h);
    h.ev().elem = before;
    r
}

/// A path with a filter: the elements up to each filter are kept by it; what follows the
/// last filter is read at each kept element.
fn path<'a, B, H: Run<'a, B>>(h: &mut H, parts: &[Part<B>]) -> Result<Out, Fail> {
    let mut from: Option<Vec<Elem>> = None;
    let mut group: Vec<Step> = Vec::new();
    for part in parts {
        let index = match &part.index {
            Some(Index::Value(b)) => Some(h.run(b)?),
            _ => None,
        };
        group.push(Step { name: part.name.clone(), index, start: part.start });
        if let Some(Index::Filter(condition)) = &part.index {
            let reached = reach(h, from.as_deref(), &group)?.ok_or_else(|| needs_objects(&group))?;
            let mut kept = Vec::new();
            for e in reached {
                if at(h, e, |h| h.run(condition))?.truth() {
                    kept.push(e);
                }
            }
            from = Some(kept);
            group.clear();
        }
    }
    let elems = from.unwrap_or_default();
    if group.is_empty() || elems.is_empty() {
        return Ok(Out::Elems(elems));
    }
    // What follows the last filter: more elements, or the value of a property at each.
    if let Some(found) = reach(h, Some(&elems), &group)? {
        return Ok(Out::Elems(found));
    }
    let mut items = Vec::with_capacity(elems.len());
    let mut held = 1;
    for e in elems {
        match h.ev().value_at(e, &group)? {
            Value::List(inner) => {
                for v in inner {
                    grow(&mut held, weight_of(&v))?;
                    items.push(v);
                }
            }
            v => {
                grow(&mut held, weight_of(&v))?;
                items.push(v);
            }
        }
    }
    Ok(Out::Value(h.ev().take(Value::List(items))?))
}

fn needs_set(name: &str) -> Fail {
    Fail::Error(tr_fmt!("{} needs a set of objects", name))
}

fn needs_list(name: &str) -> Fail {
    Fail::Error(tr_fmt!("{} needs a set or a list", name))
}

/// A condition at each element, with the result of each.
fn conditions<'a, B, H: Run<'a, B>>(h: &mut H, elems: &[Elem], condition: &Node<B>) -> Result<Vec<bool>, Fail> {
    let mut out = Vec::with_capacity(elems.len());
    for e in elems {
        out.push(at(h, *e, |h| value(h, condition))?.truth());
    }
    Ok(out)
}

/// Whether `sort` is to run backwards: `"desc"`, or any true value.
fn descending(v: &Value) -> bool {
    match v {
        Value::Text(t) => matches!(t.trim().to_lowercase().as_str(), "desc" | "descending"),
        other => other.truth(),
    }
}

/// The order `sort` keeps: numbers, quantities and dates as they are, else by text; nothing
/// first. A quantity and a text, or two groups, are no order.
fn sorted(a: &Value, b: &Value) -> Result<Ordering, String> {
    match (a, b) {
        (Value::Empty, Value::Empty) => Ok(Ordering::Equal),
        (Value::Empty, _) => Ok(Ordering::Less),
        (_, Value::Empty) => Ok(Ordering::Greater),
        (Value::Quantity { .. }, _) | (_, Value::Quantity { .. }) | (Value::Date(_), Value::Date(_)) => order(a, b),
        _ => match (a.num(), b.num()) {
            (Ok(x), Ok(y)) => Ok(x.partial_cmp(&y).unwrap_or(Ordering::Equal)),
            _ => Ok(a.text().to_lowercase().cmp(&b.text().to_lowercase()).then_with(|| a.text().cmp(&b.text()))),
        },
    }
}

fn sort_values(items: &mut [(Value, usize)], desc: bool) -> Result<(), Fail> {
    let mut failed = None;
    items.sort_by(|x, y| match sorted(&x.0, &y.0) {
        Ok(o) => {
            if desc {
                o.reverse()
            } else {
                o
            }
        }
        Err(m) => {
            failed.get_or_insert(m);
            Ordering::Equal
        }
    });
    failed.map_or(Ok(()), |m| Err(Fail::Error(m)))
}

fn call<'a, B, H: Run<'a, B>>(h: &mut H, name: &str, args: &[Node<B>]) -> Result<Out, Fail> {
    match name {
        "filter" => {
            arity(name, args.len() == 2)?;
            let Out::Elems(elems) = out(h, &args[0], true)? else { return Err(needs_set(name)) };
            let keep = conditions(h, &elems, &args[1])?;
            Ok(Out::Elems(elems.into_iter().zip(keep).filter(|(_, k)| *k).map(|(e, _)| e).collect()))
        }
        "map" => {
            arity(name, args.len() == 2)?;
            let Out::Elems(elems) = out(h, &args[0], true)? else { return Err(needs_set(name)) };
            let mut items = Vec::with_capacity(elems.len());
            let mut held = 1;
            for e in elems {
                let v = at(h, e, |h| value(h, &args[1]))?;
                grow(&mut held, weight_of(&v))?;
                items.push(v);
            }
            Ok(Out::Value(h.ev().take(Value::List(items))?))
        }
        "sort" => {
            arity(name, (1..=3).contains(&args.len()))?;
            match out(h, &args[0], true)? {
                Out::Elems(elems) => {
                    let mut keyed = Vec::with_capacity(elems.len());
                    for (i, e) in elems.iter().enumerate() {
                        let key = if args.len() >= 2 { at(h, *e, |h| value(h, &args[1]))? } else { h.ev().value_at(*e, &[])? };
                        keyed.push((key, i));
                    }
                    let desc = if args.len() == 3 { descending(&value(h, &args[2])?) } else { false };
                    sort_values(&mut keyed, desc)?;
                    Ok(Out::Elems(keyed.into_iter().map(|(_, i)| elems[i]).collect()))
                }
                Out::Value(Value::List(items)) => {
                    arity(name, args.len() <= 2)?;
                    let desc = if args.len() == 2 { descending(&value(h, &args[1])?) } else { false };
                    let mut keyed: Vec<(Value, usize)> = items.iter().cloned().zip(0..).collect();
                    sort_values(&mut keyed, desc)?;
                    Ok(Out::Value(Value::List(keyed.into_iter().map(|(_, i)| items[i].clone()).collect())))
                }
                Out::Value(_) => Err(needs_list(name)),
            }
        }
        "distinct" => {
            arity(name, args.len() == 1)?;
            match out(h, &args[0], true)? {
                Out::Elems(elems) => {
                    let mut seen = HashSet::new();
                    Ok(Out::Elems(elems.into_iter().filter(|e| seen.insert(*e)).collect()))
                }
                Out::Value(Value::List(items)) => {
                    h.ev().charge_steps((items.len().saturating_mul(items.len()) / WEIGHT_PER_STEP) as u64)?;
                    let mut kept: Vec<Value> = Vec::new();
                    for v in items {
                        if !kept.iter().any(|k| equals(k, &v)) {
                            kept.push(v);
                        }
                    }
                    Ok(Out::Value(Value::List(kept)))
                }
                Out::Value(_) => Err(needs_list(name)),
            }
        }
        "first" | "last" | "nth" => {
            arity(name, args.len() == if name == "nth" { 2 } else { 1 })?;
            let position = if name == "nth" {
                let n = whole(&value(h, &args[1])?)?;
                if n < 1 {
                    return Err(Fail::Error(tr_fmt!("{} is not a position", n)));
                }
                Some(n as usize)
            } else {
                None
            };
            let pick = |len: usize| match (name, position) {
                ("first", _) => len.checked_sub(1).map(|_| 0),
                ("last", _) => len.checked_sub(1),
                (_, Some(n)) => (n <= len).then(|| n - 1),
                _ => None,
            };
            match out(h, &args[0], true)? {
                Out::Elems(elems) => match pick(elems.len()) {
                    Some(i) => Ok(Out::Value(h.ev().value_at(elems[i], &[])?)),
                    None => Ok(Out::Value(Value::Empty)),
                },
                Out::Value(Value::List(items)) => Ok(Out::Value(pick(items.len()).map_or(Value::Empty, |i| items[i].clone()))),
                Out::Value(v) => Ok(Out::Value(if pick(1).is_some() { v } else { Value::Empty })),
            }
        }
        "any" | "all" | "none" => {
            arity(name, (1..=2).contains(&args.len()))?;
            let results = match out(h, &args[0], true)? {
                Out::Elems(elems) if args.len() == 2 => {
                    // Stops at the first element that decides.
                    let decides = name != "all";
                    let mut found = false;
                    for e in elems {
                        if at(h, e, |h| value(h, &args[1]))?.truth() == decides {
                            found = true;
                            break;
                        }
                    }
                    return Ok(Out::Value(h.ev().boolean(found == (name == "any"))));
                }
                Out::Elems(elems) => elems.iter().map(|_| true).collect::<Vec<bool>>(),
                Out::Value(Value::List(items)) if args.len() == 1 => {
                    h.ev().charge_steps(items.len() as u64)?;
                    items.iter().map(Value::truth).collect()
                }
                Out::Value(Value::List(_)) => return Err(needs_set(name)),
                Out::Value(v) if args.len() == 1 => vec![v.truth()],
                Out::Value(_) => return Err(needs_set(name)),
            };
            let holds = match name {
                "any" => results.iter().any(|t| *t),
                "all" => results.iter().all(|t| *t),
                _ => !results.iter().any(|t| *t),
            };
            Ok(Out::Value(h.ev().boolean(holds)))
        }
        _ => Err(Fail::Error(tr_fmt!("Unknown function {} in the formula", name))),
    }
}

// ------------------------------------------------------------------------------ aggregates

/// The values of the arguments with the items of the lists among them (a list in a list
/// too), in order.
pub(super) fn flatten(values: &[Value]) -> Vec<&Value> {
    fn items<'v>(list: &'v [Value], out: &mut Vec<&'v Value>) {
        for v in list {
            match v {
                Value::List(inner) => items(inner, out),
                v if v.is_empty() => {}
                v => out.push(v),
            }
        }
    }
    let mut out = Vec::new();
    for v in values {
        match v {
            Value::List(list) => items(list, &mut out),
            other => out.push(other),
        }
    }
    out
}

/// What an aggregate works on: the values and list items that are not empty.
fn present(values: &[Value]) -> Vec<&Value> {
    flatten(values).into_iter().filter(|v| !v.is_empty()).collect()
}

/// For a function that compares each item with each other: a step for every hundred pairs
/// (what the items are worth is paid where the set is read).
fn pairs(values: &[Value]) -> u64 {
    let n = values.iter().filter(|v| matches!(v, Value::List(_))).map(|v| flatten(std::slice::from_ref(v)).len() as u64).sum::<u64>();
    n.saturating_mul(n) / WEIGHT_PER_STEP as u64
}

pub(in crate::format_lang) const FUNCTIONS: &[Function] = &[
    function("count", 1, None, free, count),
    function("sum", 1, None, free, sum),
    function("avg", 1, None, free, avg),
    function("median", 1, None, free, median),
    function("mode", 1, None, pairs, mode),
    function("stddev", 1, None, free, stddev),
    function("distinct_count", 1, None, pairs, distinct_count),
];

/// `count(set)`: how many values are not empty.
fn count(a: &[Value]) -> Result<Value, String> {
    Ok(Value::Num(present(a).len() as f64))
}

/// A number or a quantity to calculate with.
fn plain(v: &Value) -> Result<Value, String> {
    match v {
        Value::Quantity { .. } => Ok(v.clone()),
        other => Ok(Value::Num(other.num()?)),
    }
}

fn total(values: &[&Value]) -> Result<Option<Value>, String> {
    let mut sum: Option<Value> = None;
    for v in values {
        let v = plain(v)?;
        sum = Some(match sum {
            None => v,
            Some(s) => super::eval::arithmetic(Bin::Add, &s, &v)?,
        });
    }
    Ok(sum)
}

/// `sum(set)`: the total; of nothing, 0.
fn sum(a: &[Value]) -> Result<Value, String> {
    Ok(total(&present(a))?.unwrap_or(Value::Num(0.0)))
}

/// `avg(set)`: the mean; of nothing, empty.
fn avg(a: &[Value]) -> Result<Value, String> {
    let values = present(a);
    match total(&values)? {
        Some(s) => super::eval::arithmetic(Bin::Div, &s, &Value::Num(values.len() as f64)),
        None => Ok(Value::Empty),
    }
}

/// `median(set)`: the middle value, the mean of the two in the middle for an even number.
fn median(a: &[Value]) -> Result<Value, String> {
    let mut values: Vec<Value> = present(a).into_iter().map(plain).collect::<Result<_, _>>()?;
    let mut failed = None;
    values.sort_by(|x, y| order(x, y).unwrap_or_else(|m| {
        failed.get_or_insert(m);
        Ordering::Equal
    }));
    if let Some(m) = failed {
        return Err(m);
    }
    let n = values.len();
    match n {
        0 => Ok(Value::Empty),
        _ if n % 2 == 1 => Ok(values[n / 2].clone()),
        _ => {
            let both = super::eval::arithmetic(Bin::Add, &values[n / 2 - 1], &values[n / 2])?;
            super::eval::arithmetic(Bin::Div, &both, &Value::Num(2.0))
        }
    }
}

/// `mode(set)`: the value that occurs most often (the first of them); of nothing, empty.
fn mode(a: &[Value]) -> Result<Value, String> {
    let values = present(a);
    let mut best: Option<(&Value, usize)> = None;
    for v in &values {
        let n = values.iter().filter(|w| equals(v, w)).count();
        if best.is_none_or(|(_, m)| n > m) {
            best = Some((v, n));
        }
    }
    Ok(best.map_or(Value::Empty, |(v, _)| v.clone()))
}

/// `distinct_count(set)`: how many different values.
fn distinct_count(a: &[Value]) -> Result<Value, String> {
    let mut seen: Vec<&Value> = Vec::new();
    for v in present(a) {
        if !seen.iter().any(|s| equals(s, v)) {
            seen.push(v);
        }
    }
    Ok(Value::Num(seen.len() as f64))
}

/// `stddev(set)`: the standard deviation of all the values (not of a sample); of nothing, empty.
fn stddev(a: &[Value]) -> Result<Value, String> {
    let values = present(a);
    if values.is_empty() {
        return Ok(Value::Empty);
    }
    let unit = match plain(values[0])? {
        Value::Quantity { group, unit, .. } => Some((group, unit)),
        _ => None,
    };
    let mut numbers = Vec::with_capacity(values.len());
    for v in &values {
        numbers.push(match (plain(v)?, unit) {
            (Value::Quantity { si, group, .. }, Some((g, _))) if group == g => si,
            (Value::Num(x), None) => x,
            (other, _) => return Err(super::eval::mixed(&other, values[0])),
        });
    }
    let n = numbers.len() as f64;
    let mean = numbers.iter().sum::<f64>() / n;
    let variance = numbers.iter().map(|x| (x - mean) * (x - mean)).sum::<f64>() / n;
    let deviation = super::eval::finite(libm::sqrt(variance))?;
    Ok(match unit {
        Some((group, unit)) if unit.offset == 0.0 => Value::Quantity { si: deviation, group, unit },
        Some((_, unit)) => Value::Num(deviation / unit.factor),
        None => Value::Num(deviation),
    })
}

#[cfg(test)]
mod tests;
