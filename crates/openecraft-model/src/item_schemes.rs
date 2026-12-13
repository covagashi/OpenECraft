//! Numbering schemes of library items (roadmap 3.7, `docs/architecture/ids-and-names.md`):
//! for each kind the segments of its item numbers, their names, the steps new numbers
//! take and the titles of the levels of the tree they build (the Insert center). The
//! shipped symbols have frozen numbers (`item_schemes/symbols.tsv`, extended only by the
//! example `number_items`); the numbers of the other shipped items are derived
//! (`openecraft_core::item_numbers`). No UI.

use crate::item_number::ItemNumber;
use crate::model::functions::FnCategory;
use crate::symbols::Category;
use openecraft_i18n::{tr, tr_const};
use std::collections::HashMap;
use std::sync::OnceLock;

/// A segment of a scheme: its key, its name (translated where shown) and the step of new
/// numbers in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SegmentDef {
    pub key: &'static str,
    pub name: &'static str,
    pub step: u32,
}

/// The title of a node of the tree (translated where shown) and whether it starts closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Label {
    pub name: &'static str,
    pub closed: bool,
}

/// The numbering scheme of a kind of library item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NumberingScheme {
    pub kind: &'static str,
    pub segments: &'static [SegmentDef],
    /// The last segment holds the rest of the number, dots and all (part numbers).
    pub rest: bool,
    /// Numbers may have more segments than named (property names, macro category paths).
    pub open: bool,
    /// The levels the tree shows; deeper segments only sort the items.
    pub tree_depth: usize,
    /// Titles of the nodes by prefix; a level that has titles leaves out the nodes without one.
    pub labels: &'static [(&'static str, Label)],
}

const fn seg(key: &'static str, name: &'static str, step: u32) -> SegmentDef {
    SegmentDef { key, name, step }
}

const fn open(name: &'static str) -> Label {
    Label { name, closed: false }
}

const fn closed(name: &'static str) -> Label {
    Label { name, closed: true }
}

const TRADE: SegmentDef = seg("trade", tr_const!("Trade"), 1);
const AREA: SegmentDef = seg("area", tr_const!("Area"), 10);
const CATEGORY: SegmentDef = seg("category", tr_const!("Category"), 10);
const GROUP: SegmentDef = seg("group", tr_const!("Group"), 10);
const POINTS: SegmentDef = seg("points", tr_const!("Connection points"), 1);
const DEFINITION: SegmentDef = seg("definition", tr_const!("Definition"), 10);
const KIND: SegmentDef = seg("kind", tr_const!("Kind"), 1);
const NUMBER: SegmentDef = seg("number", tr_const!("Number"), 1);
const NAME: SegmentDef = seg("name", tr_const!("Name"), 1);

const SYMBOL_SEGMENTS: &[SegmentDef] = &[TRADE, AREA, CATEGORY, GROUP, POINTS, DEFINITION, seg("symbol", tr_const!("Symbol"), 1), seg("variant", tr_const!("Variant"), 1)];

/// Trades, the areas that hold more than one category and the categories: the prefix of each
/// [`FnCategory`] is [`category_prefix`].
const FUNCTION_LABELS: &[(&str, Label)] = &[
    ("1", open(tr_const!("Electrical engineering"))),
    ("2", closed(tr_const!("Fluid power"))),
    ("3", closed(tr_const!("Process engineering"))),
    ("4", closed(tr_const!("Mechanics and panel layout"))),
    ("9", closed(tr_const!("General"))),
    ("1.10", open(tr_const!("Coils and contacts"))),
    ("1.40", open(tr_const!("Motors and drives"))),
    ("1.10.10", open(tr_const!("Relays, contactors"))),
    ("1.10.20", open(tr_const!("Contacts"))),
    ("1.20.10", open(tr_const!("Switches, pushbuttons"))),
    ("1.30.10", open(tr_const!("Protective devices"))),
    ("1.40.10", open(tr_const!("Motors"))),
    ("1.40.20", open(tr_const!("Drives"))),
    ("1.50.10", open(tr_const!("Signal devices"))),
    ("1.60.10", open(tr_const!("Measuring instruments"))),
    ("1.70.10", open(tr_const!("Power supplies, transformers"))),
    ("1.80.10", open(tr_const!("Passive components"))),
    ("1.90.10", open(tr_const!("Semiconductor components"))),
    ("1.100.10", open(tr_const!("Sensors"))),
    ("1.110.10", open(tr_const!("Terminals"))),
    ("1.120.10", open(tr_const!("Plugs"))),
    ("1.130.10", open(tr_const!("PLC"))),
    ("1.150.10", open(tr_const!("Potentials, interruption points"))),
    ("1.160.10", closed(tr_const!("Black boxes"))),
    ("1.180.10", closed(tr_const!("Installation devices"))),
    ("2.10.10", closed(tr_const!("Fluid power"))),
    ("3.10.10", closed(tr_const!("Process engineering"))),
    ("9.10.10", closed(tr_const!("General"))),
];

/// Trade, area and category of the function definitions of a [`FnCategory`]: the first three
/// segments of their numbers.
pub fn category_prefix(c: FnCategory) -> &'static str {
    match c {
        FnCategory::Relays => "1.10.10",
        FnCategory::Contacts => "1.10.20",
        FnCategory::Switches => "1.20.10",
        FnCategory::Protection => "1.30.10",
        FnCategory::Motors => "1.40.10",
        FnCategory::Drives => "1.40.20",
        FnCategory::Signal => "1.50.10",
        FnCategory::Measuring => "1.60.10",
        FnCategory::PowerSupply => "1.70.10",
        FnCategory::Passive => "1.80.10",
        FnCategory::Semiconductors => "1.90.10",
        FnCategory::Sensors => "1.100.10",
        FnCategory::Terminals => "1.110.10",
        FnCategory::Plugs => "1.120.10",
        FnCategory::Plc => "1.130.10",
        FnCategory::Potentials => "1.150.10",
        FnCategory::BlackBox => "1.160.10",
        FnCategory::Installation => "1.180.10",
        FnCategory::Fluid => "2.10.10",
        FnCategory::Process => "3.10.10",
        FnCategory::General => "9.10.10",
    }
}

/// The levels of macro categories the tree shows.
const MACRO_DEPTH: usize = 8;

const fn named(kind: &'static str) -> NumberingScheme {
    NumberingScheme { kind, segments: &[KIND, NUMBER], rest: false, open: false, tree_depth: 0, labels: &[] }
}

/// The shipped schemes, one per kind of library item.
pub fn builtin() -> &'static [NumberingScheme] {
    const SCHEMES: &[NumberingScheme] = &[
        NumberingScheme { kind: "symbol", segments: SYMBOL_SEGMENTS, rest: false, open: false, tree_depth: 3, labels: FUNCTION_LABELS },
        NumberingScheme { kind: "function_definition", segments: SYMBOL_SEGMENTS.split_at(6).0, rest: false, open: false, tree_depth: 3, labels: FUNCTION_LABELS },
        NumberingScheme {
            kind: "part",
            segments: &[seg("product_group", tr_const!("Product group"), 1), GROUP, seg("subgroup", tr_const!("Subgroup"), 1), seg("part_number", tr_const!("Part number"), 1)],
            rest: true,
            open: false,
            tree_depth: 3,
            labels: &[],
        },
        NumberingScheme {
            kind: "plot_frame",
            segments: &[seg("paper", tr_const!("Paper size"), 1), seg("orientation", tr_const!("Orientation"), 1), seg("frame", tr_const!("Frame"), 1)],
            rest: false,
            open: false,
            tree_depth: 2,
            labels: &[],
        },
        NumberingScheme { kind: "report_form", segments: &[seg("report_kind", tr_const!("Report kind"), 1), seg("form", tr_const!("Report form"), 1)], rest: false, open: false, tree_depth: 1, labels: &[] },
        NumberingScheme { kind: "macro", segments: &[CATEGORY, NAME], rest: false, open: true, tree_depth: MACRO_DEPTH, labels: &[] },
        NumberingScheme { kind: "panel_macro", segments: &[NAME], rest: false, open: false, tree_depth: 0, labels: &[] },
        NumberingScheme { kind: "property", segments: &[NAME], rest: false, open: true, tree_depth: 1, labels: &[] },
        named("title_block"),
        named("page_template"),
        named("report_scheme"),
        named("property_scheme"),
        named("letter_scheme"),
        named("numbering_scheme"),
    ];
    SCHEMES
}

/// The scheme of a kind.
pub fn scheme(kind: &str) -> Option<&'static NumberingScheme> {
    builtin().iter().find(|s| s.kind == kind)
}

impl NumberingScheme {
    /// The title of a node by its prefix.
    pub fn label(&self, prefix: &ItemNumber) -> Option<&Label> {
        let text = prefix.to_string();
        self.labels.iter().find(|(p, _)| *p == text).map(|(_, l)| l)
    }

    /// The titles of the nodes a number lies in, from the top (translated).
    pub fn titles(&self, n: &ItemNumber) -> Vec<&'static str> {
        (1..=self.tree_depth.min(n.len())).filter_map(|k| self.label(&n.prefix(k))).map(|l| tr(l.name)).collect()
    }

    /// A number of this scheme from its text: where the last segment holds the rest
    /// ([`NumberingScheme::rest`]), the dots after the segments before it stay in it.
    pub fn parse(&self, text: &str) -> Option<ItemNumber> {
        if self.rest {
            ItemNumber::parse_with_rest(text, self.segments.len().saturating_sub(1))
        } else {
            ItemNumber::parse(text)
        }
    }

    /// Whether the scheme names nodes with `depth` segments.
    fn labels_level(&self, depth: usize) -> bool {
        self.labels.iter().any(|(p, _)| p.split('.').count() == depth)
    }

    /// Whether a number has the segments of the scheme. An open scheme takes any number of
    /// segments (a macro without a category has its name alone, a property name one segment
    /// per dot), so every number fits it.
    pub fn fits(&self, n: &ItemNumber) -> bool {
        self.open || n.len() == self.segments.len()
    }
}

/// A node of the tree of a scheme: the prefix it stands for, its title, the nodes and
/// items below it in number order.
#[derive(Clone, Debug, PartialEq)]
pub struct Node<T> {
    pub prefix: String,
    pub title: String,
    pub children: Vec<Node<T>>,
    pub items: Vec<(ItemNumber, T)>,
    pub initially_open: bool,
}

/// A node with more items than this starts closed.
pub const LARGE_NODE: usize = 24;

/// The tree of numbered items by the segments of `scheme`, down to its `tree_depth`: a level
/// the scheme names leaves out the nodes it has no title for (their nodes and items move up),
/// a node of one node and no item takes over that node's content (an open scheme joins their
/// titles), a level the scheme names nowhere is titled by its segment and value (an open
/// scheme's by the value). The root holds what lies above the first node.
pub fn tree<T>(scheme: &NumberingScheme, items: Vec<(ItemNumber, T)>) -> Node<T> {
    let (children, items) = level(scheme, 0, items);
    Node { prefix: String::new(), title: String::new(), children, items, initially_open: true }
}

fn level<T>(scheme: &NumberingScheme, depth: usize, mut items: Vec<(ItemNumber, T)>) -> (Vec<Node<T>>, Vec<(ItemNumber, T)>) {
    items.sort_by(|a, b| a.0.cmp(&b.0));
    if depth >= scheme.tree_depth {
        return (Vec::new(), items);
    }
    let mut loose = Vec::new();
    let mut groups: Vec<(ItemNumber, Vec<(ItemNumber, T)>)> = Vec::new();
    for (n, t) in items {
        if n.len() <= depth + 1 {
            loose.push((n, t));
            continue;
        }
        let prefix = n.prefix(depth + 1);
        match groups.last_mut() {
            Some((p, list)) if *p == prefix => list.push((n, t)),
            _ => groups.push((prefix, vec![(n, t)])),
        }
    }
    let mut nodes = Vec::new();
    for (prefix, list) in groups {
        let (children, rest) = level(scheme, depth + 1, list);
        let (title, closed) = match scheme.label(&prefix) {
            Some(l) => (tr(l.name).to_string(), l.closed),
            None if scheme.labels_level(depth + 1) => {
                nodes.extend(children);
                loose.extend(rest);
                continue;
            }
            // The levels of an open scheme are names of their own (macro categories).
            None if scheme.open => (prefix.segments()[depth].clone(), false),
            None => {
                let name = scheme.segments.get(depth).map_or("", |s| tr(s.name));
                (format!("{name} {}", prefix.segments()[depth]), false)
            }
        };
        let mut node = Node { prefix: prefix.to_string(), title, children, items: rest, initially_open: false };
        if node.items.is_empty() && node.children.len() == 1 {
            let only = node.children.remove(0);
            if scheme.open {
                node.title = format!("{} / {}", node.title, only.title);
            }
            node.children = only.children;
            node.items = only.items;
        }
        node.initially_open = !closed && node.items.len() <= LARGE_NODE;
        nodes.push(node);
    }
    loose.sort_by(|a, b| a.0.cmp(&b.0));
    (nodes, loose)
}

/// The symbol sets in the order they are listed (the Insert center's nodes, `library_items`).
pub const SYMBOL_SETS: [&str; 8] = ["iec", "single_line", "nfpa", "gb", "gost", "jis", "ch", "user"];

/// The symbol set a built-in symbol belongs to: its numbers are unique within the set, and
/// the national and NFPA sets reuse the numbers of the IEC symbols they stand for. The
/// single-line symbols of overview pages are a set of their own, so that they are not mixed
/// with the multi-line symbols of the same function.
pub fn symbol_set(c: Category) -> &'static str {
    match c {
        Category::SingleLine => "single_line",
        Category::Nfpa => "nfpa",
        Category::Gb => "gb",
        Category::Gost => "gost",
        Category::Jis => "jis",
        Category::Ch => "ch",
        Category::User => "user",
        _ => "iec",
    }
}

/// The frozen numbers of the built-in symbols, `key<TAB>number` per line: lines are only
/// appended, by the example `number_items` (`cargo run -p openecraft-model --example
/// number_items`), never changed. The counted kinds have a table of the same rule in
/// `openecraft_core::item_numbers::FROZEN_TSV`, appended by its test with `UPDATE_GOLDEN=1`.
pub const SYMBOLS_TSV: &str = include_str!("item_schemes/symbols.tsv");

fn symbol_numbers() -> &'static HashMap<&'static str, ItemNumber> {
    static NUMBERS: OnceLock<HashMap<&'static str, ItemNumber>> = OnceLock::new();
    NUMBERS.get_or_init(|| {
        SYMBOLS_TSV
            .lines()
            .filter_map(|l| l.split_once('\t'))
            .filter_map(|(key, number)| Some((key, ItemNumber::parse(number)?)))
            .collect()
    })
}

/// The item number of a built-in symbol.
pub fn symbol_number(key: &str) -> Option<&'static ItemNumber> {
    symbol_numbers().get(key)
}

#[cfg(test)]
mod tests;
