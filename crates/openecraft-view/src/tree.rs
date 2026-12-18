//! Views as definitions (roadmap 2.41, `docs/roadmap/plans/2-41-views.md`): a [`ViewDef`]
//! evaluated in two steps. [`rows`] runs its formats once per object; [`tree`] filters the rows
//! by the inputs and a work area and groups them level by level, running none. The titles and
//! cells of rows are made one by one for those shown ([`row_title`], [`cells`]).

use crate::project::{device_title, sort_groups, structure_tree, Node};
use openecraft_core::block_format::{self, compare, describe, evaluate_text, ERROR_TEXT};
use openecraft_core::format_lang::Value;
use openecraft_core::forms::{LevelKey, ReportRoot, ViewDef};
use openecraft_core::index::Index;
use openecraft_core::model::{natural_cmp, Project};
use openecraft_core::properties::Object;
use openecraft_core::structure::{self, Dt, WorkArea};
use openecraft_i18n::{tr, tr_fmt};
use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap};

/// An object of a view.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub object: Object,
    /// The group keys of each level; several only for further designations, the own one first.
    keys: Vec<Vec<String>>,
    /// The texts of each input, lower case.
    search: Vec<Vec<String>>,
}

/// The objects a view keeps, before its inputs and a work area.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ViewRows {
    /// In the order shown.
    pub rows: Vec<Row>,
    /// The first message of a format that failed at an object.
    pub error: Option<String>,
}

/// What the user of a view chose.
#[derive(Clone, Debug, Default)]
pub struct ViewParams<'a> {
    /// The text typed, by the name of its input.
    pub inputs: BTreeMap<String, String>,
    pub area: Option<&'a WorkArea>,
}

/// A group of a view with the groups below it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TreeNode {
    /// `1:=A1.P2`: the number of the level and the key; unique among its siblings.
    pub key: String,
    pub title: String,
    /// The rows directly in the group, as indices into [`ViewRows::rows`].
    pub rows: Vec<usize>,
    pub children: Vec<TreeNode>,
    /// The rows here and below, once per place.
    pub count: usize,
    /// Below a structure level: devices are titled without their structure.
    pub structured: bool,
}

impl TreeNode {
    /// The group the keys `path` lead to from this one.
    pub fn at(&self, path: &[String]) -> Option<&TreeNode> {
        path.iter().try_fold(self, |node, key| node.children.iter().find(|c| c.key == *key))
    }

    fn count_rows(&mut self) {
        self.count = self.rows.len() + self.children.iter().map(|c| c.count).sum::<usize>();
    }
}

/// Refuses a definition that no view can show, with the reason.
pub fn check(def: &ViewDef) -> Result<(), String> {
    if def.root != ReportRoot::Device {
        return Err(tr("A view cannot list this kind of object yet").into());
    }
    let levels = def.levels.iter().filter_map(|l| match &l.by {
        LevelKey::Format(f) => Some(f),
        LevelKey::Structure | LevelKey::Type => None,
    });
    let needed: Vec<&String> = levels.chain(def.sorts.iter().map(|s| &s.format)).chain(def.inputs.iter().flat_map(|i| &i.of)).collect();
    if needed.iter().any(|f| f.trim().is_empty()) || def.inputs.iter().any(|i| i.of.is_empty()) {
        return Err(tr("A level, a sort and an input of a view need a format").into());
    }
    if def.inputs.iter().enumerate().any(|(i, input)| input.name.trim().is_empty() || def.inputs[..i].iter().any(|o| o.name == input.name)) {
        return Err(tr("The inputs of a view need names of their own").into());
    }
    if def.columns.iter().any(|c| c.aggregate.is_some() || c.optional || c.tags || c.device_links) {
        return Err(tr("A column of a view has only a header, a format and a width").into());
    }
    let formats = needed.into_iter().chain([&def.filter, &def.leaf]).chain(def.columns.iter().map(|c| &c.format));
    for f in formats.filter(|f| !f.trim().is_empty()) {
        block_format::parse(f).map_err(|e| describe(f, &e))?;
    }
    Ok(())
}

#[cfg(test)]
thread_local! {
    /// How many values [`value`] has read on this thread.
    static EVALUATED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The value of a format at an object. The tag and the further designations of a device, which
/// the shipped views read for every row, are read without the interpreter.
fn value(prj: &Project, object: &Object, text: &str) -> Value {
    #[cfg(test)]
    EVALUATED.with(|n| n.set(n.get() + 1));
    if let Object::Device(tag) = object {
        match text.trim() {
            "device.tag" => return Value::Text(tag.clone()),
            structure::FURTHER_DESIGNATIONS => return Value::Text(structure::further_designations(prj, tag).join("\n")),
            _ => {}
        }
    }
    match evaluate_text(prj, object, text) {
        Ok(c) => c.value,
        Err(e) => Value::Error(describe(text, &e)),
    }
}

/// A value as a key, a title or a cell.
fn shown(v: Value) -> String {
    match v {
        Value::Error(_) => ERROR_TEXT.to_string(),
        v => v.text(),
    }
}

/// The structures a device is listed under: its own, then those of its further designations.
fn structures_of(prj: &Project, tag: &str) -> Vec<String> {
    let mut keys = vec![Dt::parse(tag).structure()];
    for d in structure::further_designations(prj, tag).iter().filter(|d| structure::is_designation(d)) {
        let st = Dt::parse(d).structure();
        if !st.is_empty() && !keys.contains(&st) {
            keys.push(st);
        }
    }
    keys
}

/// The objects of a view in the order shown, with what [`tree`] groups and filters by.
pub fn rows(prj: &Project, idx: &Index, def: &ViewDef) -> Result<ViewRows, String> {
    check(def)?;
    let mut error = None;
    let mut read = |object: &Object, text: &str| -> Value {
        let v = value(prj, object, text);
        if let (Value::Error(message), None) = (&v, &error) {
            error = Some(message.clone());
        }
        v
    };
    let mut sorted: Vec<(Row, Vec<Value>)> = Vec::new();
    for tag in idx.sorted_tags() {
        let object = Object::Device(tag.clone());
        if !def.filter.trim().is_empty() && !read(&object, &def.filter).truth() {
            continue;
        }
        let keys = def
            .levels
            .iter()
            .map(|l| match &l.by {
                LevelKey::Structure => structures_of(prj, tag),
                LevelKey::Type => vec![structure::type_designation(prj, tag).unwrap_or_default()],
                LevelKey::Format(f) => vec![shown(read(&object, f))],
            })
            .collect();
        let mut text = |f: &String| match read(&object, f) {
            Value::Error(_) => String::new(),
            v => v.text().to_lowercase(),
        };
        let search = def.inputs.iter().map(|i| i.of.iter().map(&mut text).collect()).collect();
        let by = def.sorts.iter().map(|s| read(&object, &s.format)).collect();
        sorted.push((Row { object, keys, search }, by));
    }
    sorted.sort_by(|a, b| {
        let mut orders = def.sorts.iter().zip(a.1.iter().zip(&b.1)).map(|(s, (x, y))| if s.descending { compare(y, x) } else { compare(x, y) });
        orders.find(|o| o.is_ne()).unwrap_or(Ordering::Equal)
    });
    Ok(ViewRows { rows: sorted.into_iter().map(|(row, _)| row).collect(), error })
}

/// The groups of the rows the inputs and the work area keep, below a root node with an empty key
/// and title. Runs no format. The titles are in the language of the moment.
pub fn tree(prj: &Project, def: &ViewDef, rows: &ViewRows, params: &ViewParams) -> Result<TreeNode, String> {
    let mut wanted: Vec<(usize, String)> = Vec::new();
    for (name, text) in &params.inputs {
        let i = def.inputs.iter().position(|i| i.name == *name).ok_or_else(|| tr_fmt!("The view {} has no input named {}", def.name, name))?;
        if !text.is_empty() {
            wanted.push((i, text.to_lowercase()));
        }
    }
    let in_area = |row: &Row| match (&row.object, params.area) {
        (Object::Device(tag), Some(area)) => area.shows_device(tag),
        _ => true,
    };
    let kept = |row: &Row| in_area(row) && wanted.iter().all(|(i, text)| row.search[*i].iter().any(|t| t.contains(text.as_str())));
    let shown = (0..rows.rows.len()).filter(|&i| kept(&rows.rows[i])).collect();
    let mut root = TreeNode::default();
    Grouping { prj, def, rows: &rows.rows }.fill(&mut root, 0, shown);
    Ok(root)
}

/// The grouping of one run of [`tree`].
struct Grouping<'a> {
    prj: &'a Project,
    def: &'a ViewDef,
    rows: &'a [Row],
}

impl Grouping<'_> {
    /// Puts `rows` into `node`, grouped by the levels from `level` on.
    fn fill(&self, node: &mut TreeNode, level: usize, rows: Vec<usize>) {
        match self.def.levels.get(level).map(|l| &l.by) {
            None => node.rows = rows,
            Some(LevelKey::Structure) => {
                let mut groups = self.structures(level, &rows);
                if groups.iter().all(|g| g.0.is_empty()) {
                    return self.fill(node, level + 1, rows);
                }
                sort_groups(&self.prj.structures, &mut groups);
                node.children = structure_tree(self.prj, groups).into_iter().map(|n| self.structure_node(n, level)).collect();
            }
            Some(by) => {
                let mut groups: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
                for i in rows {
                    groups.entry(self.rows[i].keys[level][0].as_str()).or_default().push(i);
                }
                let mut groups: Vec<(&str, Vec<usize>)> = groups.into_iter().collect();
                groups.sort_by(|a, b| a.0.is_empty().cmp(&b.0.is_empty()).then_with(|| natural_cmp(a.0, b.0)));
                for (key, rows) in groups {
                    let title = match by {
                        _ if !key.is_empty() => key,
                        LevelKey::Type => tr("(no part)"),
                        _ => tr("(none)"),
                    };
                    let mut child = TreeNode { key: format!("{}:{key}", level + 1), title: title.to_string(), structured: node.structured, ..Default::default() };
                    self.fill(&mut child, level + 1, rows);
                    node.children.push(child);
                }
            }
        }
        node.count_rows();
    }

    /// The rows by structure: each under its own, then those listed there by a further designation.
    fn structures(&self, level: usize, rows: &[usize]) -> Vec<(String, Vec<usize>)> {
        let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
        let mut places: HashMap<&str, usize> = HashMap::new();
        let own = rows.iter().map(|&i| (i, &self.rows[i].keys[level][0]));
        let further = rows.iter().flat_map(|&i| self.rows[i].keys[level][1..].iter().map(move |k| (i, k)));
        for (i, key) in own.chain(further) {
            let at = *places.entry(key).or_insert_with(|| {
                groups.push((key.clone(), Vec::new()));
                groups.len() - 1
            });
            groups[at].1.push(i);
        }
        groups
    }

    /// A level of the structure tree: the groups of its own rows, then the deeper structures.
    fn structure_node(&self, n: Node<usize>, level: usize) -> TreeNode {
        let title = if n.structure.is_empty() { tr("(no structure)").to_string() } else { n.title };
        let mut node = TreeNode { key: format!("{}:{}", level + 1, n.structure), title, structured: true, ..Default::default() };
        self.fill(&mut node, level + 1, n.items);
        node.children.extend(n.children.into_iter().map(|c| self.structure_node(c, level)));
        node.count_rows();
        node
    }
}

/// The title of a row in a group ([`TreeNode::structured`]).
pub fn row_title(prj: &Project, def: &ViewDef, row: &Row, structured: bool) -> String {
    if !def.leaf.trim().is_empty() {
        return shown(value(prj, &row.object, &def.leaf));
    }
    match &row.object {
        Object::Device(tag) => device_title(tag, structured),
        other => other.title(prj),
    }
}

/// The texts of a row in the columns of the view.
pub fn cells(prj: &Project, def: &ViewDef, row: &Row) -> Vec<String> {
    def.columns.iter().map(|c| if c.format.trim().is_empty() { String::new() } else { shown(value(prj, &row.object, &c.format)) }).collect()
}

/// The place a row leads to, as page and symbol: the first main function of the device, else its
/// first auxiliary or other one, its first overview symbol or device box.
pub fn target(idx: &Index, row: &Row) -> Option<(usize, u64)> {
    let Object::Device(tag) = &row.object else { return None };
    let dev = idx.devices.get(tag)?;
    [&dev.mains, &dev.auxs, &dev.others, &dev.overviews, &dev.boxes].into_iter().find_map(|locs| locs.first()).map(|l| (l.page, l.sym_id))
}

#[cfg(test)]
mod tests;
