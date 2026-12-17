//! The format language of block properties (roadmap 2.7, ADR 0007): one small
//! expression language with `let`, `if`, `match`, operators, quantities with units and a
//! few functions, bounded by a step budget and computed with a portable math library.
//! This module is the core: lexer, parser, syntax tree, printer, values and the tree
//! evaluator. It knows no model: names and paths are asked of a [`Resolve`].
//! `formula` is the template dialect on top of it.
//!
//! Syntax in short (`docs/architecture.md`):
//!
//! ```text
//! -- a comment to the end of the line
//! let voltage = coalesce(rated_voltage, 230 V)
//! match voltage { < 50 V => "SELV", 50 V .. 1 kV => "LV", _ => "MV" }
//! if rated_current > 10 A { join(" ", name, rated_current) } else { name }
//! ```
//!
//! A unit is read only directly after a number and only when no `(` follows and the word
//! is no keyword: `10 A`, `2.5 mm²` and `5 min` are quantities, `min(a, b)` is a
//! function, `1e3` is a number, `e` alone is the constant, and `3 in` is not 3 inches
//! (`in` is a keyword). A `--` always starts a comment: write `5 - -3`, not `5--3`.
//!
//! Texts and lists are bounded in size ([`MAX_SIZE`]) and trees in depth ([`MAX_DEPTH`]).
//! The template dialect ([`Dialect::Template`]) has none of this syntax: the formulas of
//! templates are read as they always were.

mod compile;
mod cost;
mod elements;
mod eval;
mod functions;
mod lex;
mod parse;
mod print;
mod regex;
mod replace;
mod sets;
mod value;

pub use compile::{compile, Program};
pub use cost::estimate;
pub use elements::{Element, ElementKind, Elements, Form, List};
pub use eval::{evaluate, Elem, Options, Outcome, Resolve, ResolveError, Step, DEFAULT_BUDGET, LAZY_FUNCTIONS, MAX_SIZE};
pub use sets::{element_arguments, members};
pub use functions::{find as find_function, functions, Builtin, Function};
pub use lex::{find_unit, Dialect, FormatError, Span, KEYWORDS};
pub use parse::{parse, parse_dialect, Arg, Arm, Bin, Expr, Kind, Pattern, Seg, Un, MAX_DEPTH, TEMPLATE_MAX_DEPTH};
pub use print::print;
pub use regex::{matches_whole, MAX_PATTERN};
pub use replace::replacement_tables;
pub use value::{civil_from_days, date_text, days_from_civil, number_text, Value};

/// The version of the language; stored formats say which one they were written for, so
/// that later changes can upgrade old formats.
pub const LANGUAGE_VERSION: u32 = 1;

/// The names a format reads (the first step of every path that is not a `let` variable),
/// each once, in the order of the text.
pub fn names(expr: &Expr) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for segs in paths(expr) {
        if !out.contains(&segs[0].name) {
            out.push(segs[0].name.clone());
        }
    }
    out
}

/// The depth of a tree, counted without recursion: the levels of the evaluator's own
/// recursion one evaluation of it nests (at most [`MAX_DEPTH`] for a parsed format).
pub fn depth(expr: &Expr) -> usize {
    fn children(e: &Expr) -> Vec<&Expr> {
        match &e.kind {
            Kind::Num(_) | Kind::Quantity(..) | Kind::Text(_) | Kind::Bool(_) | Kind::Empty => Vec::new(),
            Kind::Path(segs) => segs.iter().filter_map(|s| s.index.as_deref()).collect(),
            Kind::List(items) => items.iter().collect(),
            Kind::Unary(_, x) => vec![x],
            Kind::Binary(_, a, b) | Kind::In(a, b) | Kind::Let(_, a, b) => vec![a, b],
            Kind::Between(a, b, c) => vec![a, b, c],
            Kind::Call(_, args) => args.iter().map(|a| &a.value).collect(),
            Kind::If(c, t, o) => [Some(&**c), Some(&**t), o.as_deref()].into_iter().flatten().collect(),
            Kind::Match(v, arms) => {
                let mut out = vec![&**v];
                for arm in arms {
                    out.push(&arm.body);
                    for p in &arm.patterns {
                        match p {
                            Pattern::Any => {}
                            Pattern::Value(x) | Pattern::Cmp(_, x) => out.push(x),
                            Pattern::Range(a, b) => out.extend([a, b]),
                        }
                    }
                }
                out
            }
        }
    }
    let (mut deepest, mut stack) = (0, vec![(expr, 1)]);
    while let Some((e, d)) = stack.pop() {
        deepest = deepest.max(d);
        stack.extend(children(e).into_iter().map(|c| (c, d + 1)));
    }
    deepest
}

/// Every path a format reads that is not a `let` variable, with the places of its names, in
/// the order of the tree (the paths inside an index come after the path they index). The
/// paths inside a filter and the element arguments of a set function are not here: they
/// are read at the elements of a set, see [`scoped_paths`].
pub fn paths(expr: &Expr) -> Vec<&[Seg]> {
    walk_paths(expr).into_iter().filter(|(scope, _)| scope.is_none()).map(|(_, segs)| segs).collect()
}

/// The paths a format reads at the elements of a set: in a filter (`connection_points[kind
/// = "PE"]`) and in the element arguments of `filter`, `map`, `sort`, `any`, `all` and
/// `none`. Each comes with the name of the last hop of the set it is read at (`connection_points`),
/// whose elements are tried first; the name is empty when the set is not known (a `map` result).
pub fn scoped_paths(expr: &Expr) -> Vec<(&str, &[Seg])> {
    walk_paths(expr).into_iter().filter_map(|(scope, segs)| scope.map(|s| (s, segs))).collect()
}

/// The name of the set an expression gives, as its last hop: the last name of a path, that
/// of the set a function that keeps elements (`filter`, `sort`, `first`, …) works on.
fn set_name(e: &Expr) -> &str {
    match &e.kind {
        Kind::Path(segs) => segs.last().map_or("", |s| s.name.as_str()),
        Kind::Call(name, args) if sets::is_set_call(name, args) && matches!(name.as_str(), "filter" | "sort" | "distinct" | "first" | "last" | "nth") => {
            args.first().map_or("", |a| set_name(&a.value))
        }
        _ => "",
    }
}

fn walk_paths(expr: &Expr) -> Vec<(Option<&str>, &[Seg])> {
    type Out<'a> = Vec<(Option<&'a str>, &'a [Seg])>;
    fn walk<'a>(e: &'a Expr, scope: Option<&'a str>, bound: &mut Vec<&'a str>, out: &mut Out<'a>) {
        match &e.kind {
            Kind::Path(segs) => {
                if let Some(first) = segs.first() {
                    // Only a single name without an index is a `let` variable (as in the evaluator).
                    let variable = segs.len() == 1 && first.index.is_none() && bound.contains(&first.name.as_str());
                    if !variable {
                        out.push((scope, segs));
                    }
                }
                for s in segs {
                    if let Some(i) = s.index.as_deref() {
                        // A filter is read at each element of the set the name leads to.
                        let at = if sets::is_filter(i) { Some(s.name.as_str()) } else { scope };
                        walk(i, at, bound, out);
                    }
                }
            }
            Kind::List(items) => items.iter().for_each(|i| walk(i, scope, bound, out)),
            Kind::Unary(_, x) => walk(x, scope, bound, out),
            Kind::Binary(_, a, b) | Kind::In(a, b) => {
                walk(a, scope, bound, out);
                walk(b, scope, bound, out);
            }
            Kind::Between(a, b, c) => [a, b, c].iter().for_each(|x| walk(x, scope, bound, out)),
            Kind::Call(name, args) => {
                let is_set = sets::is_set_call(name, args);
                let elements = if is_set { sets::element_arguments(name) } else { 0..0 };
                let at = args.first().map_or("", |a| set_name(&a.value));
                for (i, a) in args.iter().enumerate() {
                    walk(&a.value, if elements.contains(&i) { Some(at) } else { scope }, bound, out);
                }
            }
            Kind::If(c, t, o) => {
                walk(c, scope, bound, out);
                walk(t, scope, bound, out);
                if let Some(o) = o {
                    walk(o, scope, bound, out);
                }
            }
            Kind::Let(name, value, body) => {
                walk(value, scope, bound, out);
                bound.push(name.as_str());
                walk(body, scope, bound, out);
                bound.pop();
            }
            Kind::Match(v, arms) => {
                walk(v, scope, bound, out);
                for arm in arms {
                    for p in &arm.patterns {
                        match p {
                            Pattern::Any => {}
                            Pattern::Value(x) | Pattern::Cmp(_, x) => walk(x, scope, bound, out),
                            Pattern::Range(a, b) => {
                                walk(a, scope, bound, out);
                                walk(b, scope, bound, out);
                            }
                        }
                    }
                    walk(&arm.body, scope, bound, out);
                }
            }
            Kind::Num(_) | Kind::Quantity(..) | Kind::Text(_) | Kind::Bool(_) | Kind::Empty => {}
        }
    }
    let mut out = Vec::new();
    walk(expr, None, &mut Vec::new(), &mut out);
    out
}

#[cfg(test)]
mod tests;
