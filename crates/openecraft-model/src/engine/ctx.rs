//! The context of a command: the project a command works on, with methods that change it
//! by typed operations and record them. A command that takes a `Ctx` (instead of a
//! `&mut Project`) never sets the pages or the devices whole: the ops it recorded are the step it
//! makes (`Plugins::run_txn`), so undo and redo keep the ids of what it created, deleted
//! and moved. The project is changed as the ops are made, so reads see the effect so far.

use std::collections::{BTreeSet, HashMap, HashSet};

use crate::model::{Page, Project};

use super::stats;
use super::object::{copy_objects, page_ops, page_props, Object, Place, TypedOp, PROJECT};
use super::op::{beside_ops, changed_beside_objects, renamed, EngineError, FieldValue, Op};
use super::PropRef;
use super::Value;

pub struct Ctx<'a> {
    prj: &'a mut Project,
    ops: Vec<Op>,
    /// What the next [`Ctx::edit`] may change.
    scope: Scope,
}

#[derive(Default)]
enum Scope {
    #[default]
    All,
    Pages(Vec<u64>),
    Beside,
}

/// What an edit in place keeps to find, and to undo, what it did.
enum Saved {
    Fields(Box<Project>),
    Pages {
        ids: Vec<u64>,
        saved: Vec<Page>,
        next_id: u64,
        /// The counters, which a step on pages may move (tags given automatically).
        numbering: crate::model::allocation::Numbering,
        count: usize,
        #[cfg(debug_assertions)]
        full: Box<Project>,
    },
}

impl<'a> Ctx<'a> {
    pub fn new(prj: &'a mut Project) -> Ctx<'a> {
        Ctx { prj, ops: Vec::new(), scope: Scope::All }
    }

    /// The project as the ops so far left it.
    pub fn project(&self) -> &Project {
        self.prj
    }

    /// The ops made so far.
    pub fn ops(&self) -> &[Op] {
        &self.ops
    }

    pub fn into_ops(self) -> Vec<Op> {
        self.ops
    }

    /// Applies `op` and records it.
    pub fn apply(&mut self, op: TypedOp) -> Result<(), String> {
        op.apply(self.prj).map_err(|e| e.to_string())?;
        self.ops.push(Op::Typed(op));
        // A names op that gives a tag another id binds the texts the command set so far (no walk for other ops).
        // shortcut: each such op looks at all ops so far, upgrade to binding once at the end of the command if one applies many.
        if self.ops.last().is_some_and(|op| !renamed(std::slice::from_ref(op)).0.is_empty()) {
            self.prj.bind_step(&self.ops);
        }
        Ok(())
    }

    /// Sets a property of object `id` (nothing happens when it holds the value already).
    pub fn set(&mut self, id: u64, prop: PropRef, value: Value) -> Result<(), String> {
        let op = TypedOp::set(self.prj, id, prop, value).ok_or_else(|| EngineError::Missing(id).to_string())?;
        if matches!(&op, TypedOp::SetProp { before, after, .. } if before == after) {
            return Ok(());
        }
        self.apply(op)
    }

    /// Adds `object` as the last of its kind in `parent` ([`PROJECT`] for a page).
    pub fn create(&mut self, parent: u64, object: Object) -> Result<(), String> {
        let op = TypedOp::create(self.prj, parent, object);
        self.apply(op)
    }

    /// Takes the object `id` away, with what it holds.
    pub fn delete(&mut self, id: u64) -> Result<(), String> {
        let op = TypedOp::delete(self.prj, id).ok_or_else(|| EngineError::Missing(id).to_string())?;
        self.apply(op)
    }

    /// The next [`Ctx::edit`] changes the pages `pages` and takes new ids only: it runs on the project
    /// itself, and only those pages are copied and compared, so the cost is in proportion to
    /// them, not to the project. A failing function puts the pages back and the counter of ids. A
    /// change outside the named pages, in the list of pages or in another field is not seen (in
    /// debug and test builds it fails an assertion); one that cannot be told apart is an error and
    /// leaves the named pages as they were. A page that does not exist: the whole project is copied.
    pub fn on_pages(&mut self, pages: &[u64]) -> &mut Self {
        self.scope = Scope::Pages(pages.to_vec());
        self
    }

    /// The next [`Ctx::edit`] changes what lies beside the pages only (the ids of new devices, the
    /// cable glands): it runs on the project itself, and only the fields, device rows and parts
    /// are copied to find what it did, not the pages. A failing function changes nothing. A change
    /// of the pages is not seen; in debug and test builds it fails an assertion.
    pub fn beside_pages(&mut self) -> &mut Self {
        self.scope = Scope::Beside;
        self
    }

    /// The compatible form for the functions of the core that change a `&mut Project`
    /// (`ops`, `sections`, `numbering`, ...): `f` runs on a copy, and what it did becomes
    /// typed ops ([`diff`]) that are recorded and applied. A failing `f` changes nothing; so
    /// does a change that would set the pages, device rows or parts whole (ids that repeat): an error.
    /// After [`Ctx::on_pages`] or [`Ctx::beside_pages`] it copies and compares less.
    pub fn edit<R>(&mut self, f: impl FnOnce(&mut Project) -> Result<R, String>) -> Result<R, String> {
        let scope = std::mem::take(&mut self.scope);
        let saved = match &scope {
            Scope::Pages(pages) => self.save_pages(pages),
            Scope::Beside => Some(Saved::Fields(Box::new(self.fields()))),
            Scope::All => None,
        };
        if let Some(saved) = saved {
            let result = f(self.prj);
            let result = self.finish(saved, result);
            // The values given automatically are marks of this step's ops now.
            self.prj.numbering.given.clear();
            return result;
        }
        stats::cloned_project();
        let mut after = self.prj.clone();
        let result = f(&mut after)?;
        let typed = diff(self.prj, &after);
        if typed.iter().any(TypedOp::is_whole_objects) {
            return Err(openecraft_i18n::tr("The change gives objects ids that repeat").into());
        }
        *self.prj = after;
        self.prj.numbering.given.clear();
        self.ops.extend(typed.into_iter().map(Op::Typed));
        Ok(result)
    }

    /// What [`Ctx::finish`] needs of the pages named, or `None` when one is missing.
    fn save_pages(&self, pages: &[u64]) -> Option<Saved> {
        let scope: HashSet<u64> = pages.iter().copied().collect();
        let saved: Vec<Page> = self.prj.pages.iter().filter(|pg| scope.contains(&pg.id)).cloned().collect();
        if saved.len() != scope.len() {
            return None;
        }
        stats::cloned_pages(saved.len());
        Some(Saved::Pages {
            ids: pages.to_vec(),
            saved,
            next_id: self.prj.next_id,
            numbering: self.prj.numbering.clone(),
            count: self.prj.pages.len(),
            #[cfg(debug_assertions)]
            full: Box::new(self.prj.clone()),
        })
    }

    /// Records what `result`'s function did to the project (changed in place), or takes it back when it failed.
    fn finish<R>(&mut self, saved: Saved, result: Result<R, String>) -> Result<R, String> {
        match saved {
            Saved::Fields(rest) => {
                let result = match result {
                    Ok(r) => r,
                    Err(e) => {
                        self.put_fields(*rest);
                        return Err(e);
                    }
                };
                #[cfg(debug_assertions)]
                debug_assert!(self.prj.pages == rest.pages, "a step beside the pages changed pages");
                let typed = super::tables::table_ops(&rest, self.prj).into_iter().chain(beside_ops(changed_beside_objects(&rest, self.prj)));
                self.ops.extend(typed.map(Op::Typed));
                Ok(result)
            }
            Saved::Pages { ids, saved, next_id, numbering, count, #[cfg(debug_assertions)] full } => {
                let restore = |ctx: &mut Self| {
                    for pg in &saved {
                        if let Some(slot) = ctx.prj.pages.iter_mut().find(|x| x.id == pg.id) {
                            *slot = pg.clone();
                        }
                    }
                    ctx.prj.next_id = next_id;
                    ctx.prj.numbering = numbering.clone();
                };
                let result = match result {
                    Ok(r) => r,
                    Err(e) => {
                        restore(self);
                        return Err(e);
                    }
                };
                let scope: HashSet<u64> = ids.iter().copied().collect();
                let was: HashMap<u64, &Page> = saved.iter().map(|pg| (pg.id, pg)).collect();
                // A step that adds or removes pages breaks the scope it was given: the pages it did not name cannot be put back.
                debug_assert!(self.prj.pages.len() == count, "a step that named the pages {ids:?} added or removed pages");
                let ops = if self.prj.pages.len() == count { page_set_ops_of(&was, &named(self.prj, &scope), &ids) } else { None };
                let Some(mut ops) = ops else {
                    restore(self);
                    return Err(openecraft_i18n::tr("The change gives objects ids that repeat").into());
                };
                #[cfg(debug_assertions)]
                debug_assert!(
                    self.prj.pages.len() == full.pages.len()
                        && self.prj.pages.iter().zip(&full.pages).all(|(a, b)| scope.contains(&a.id) || a == b)
                        && self.prj.devices == full.devices
                        && self.prj.names == full.names
                        && self.prj.parts == full.parts
                        && changed_beside_objects(&full, self.prj).iter().all(|c| matches!(c.field(), "next_id" | "numbering")),
                    "a step changed more than the pages {ids:?}, the counter of ids and the counters of values"
                );
                if self.prj.next_id != next_id {
                    ops.push(TypedOp::SetField { before: std::sync::Arc::new(FieldValue::next_id(next_id)), after: std::sync::Arc::new(FieldValue::next_id(self.prj.next_id)) });
                }
                ops.extend(super::tables::numbering_ops(&numbering, &self.prj.numbering));
                self.ops.extend(ops.into_iter().map(Op::Typed));
                Ok(result)
            }
        }
    }

    /// A copy of the project without its pages (in debug builds with them, to see that they stay).
    fn fields(&mut self) -> Project {
        stats::cloned_fields();
        #[cfg(debug_assertions)]
        return self.prj.clone();
        #[cfg(not(debug_assertions))]
        {
            let pages = std::mem::take(&mut self.prj.pages);
            let rest = self.prj.clone();
            self.prj.pages = pages;
            rest
        }
    }

    /// Puts the fields of `rest` back, keeping the pages of the project.
    fn put_fields(&mut self, rest: Project) {
        let pages = std::mem::take(&mut self.prj.pages);
        *self.prj = Project { pages, ..rest };
    }

    /// Takes back the ops made so far, newest first (a command that failed).
    pub fn rollback(&mut self) {
        let back: Vec<Op> = std::mem::take(&mut self.ops).iter().rev().map(Op::inverse).collect();
        back.iter().for_each(|op| _ = op.apply(self.prj));
        // The texts the ops taken back set bind to the names as they are again.
        self.prj.bind_step(&back);
    }
}

/// The typed ops that turn `before` into `after`: [`project_ops`] for the pages, device rows
/// and parts, and a [`TypedOp::SetField`] for every other changed field. Where `project_ops`
/// cannot express the objects (ids that repeat), their fields are set whole
/// ([`TypedOp::is_whole_objects`]), which a typed command must not need.
pub fn diff(before: &Project, after: &Project) -> Vec<TypedOp> {
    let mut ops = Vec::new();
    stats::compared(before.pages.len().min(after.pages.len()));
    if before.pages != after.pages || before.devices != after.devices || before.names != after.names || before.parts != after.parts {
        ops = object_ops(before, after).unwrap_or_else(|| {
            let mut whole = Vec::new();
            let field = |b: FieldValue, a: FieldValue| TypedOp::SetField { before: std::sync::Arc::new(b), after: std::sync::Arc::new(a) };
            if before.pages != after.pages {
                whole.push(field(FieldValue::pages(before.pages.clone()), FieldValue::pages(after.pages.clone())));
            }
            if before.devices != after.devices {
                whole.push(field(FieldValue::devices(before.devices.clone()), FieldValue::devices(after.devices.clone())));
            }
            if before.names != after.names {
                whole.push(field(FieldValue::names(before.names.clone()), FieldValue::names(after.names.clone())));
            }
            if before.parts != after.parts {
                whole.push(field(FieldValue::parts(before.parts.clone()), FieldValue::parts(after.parts.clone())));
            }
            whole
        });
    }
    ops.extend(beside_ops(changed_beside_objects(before, after)));
    ops
}

/// [`diff`] for a step that is known to have changed the pages `pages`, and beside the pages,
/// device rows and parts only: the cost is in proportion to the pages named (and what lies
/// beside the objects), not to the project. A change outside the named pages is not seen; in debug
/// and test builds it fails an assertion. Where the named pages cannot be compared alone (one is
/// gone or new, ids repeat) the project is compared whole.
pub fn diff_pages(before: &Project, after: &Project, pages: &[u64]) -> Vec<TypedOp> {
    diff_pages_with(before, after, pages, Some(BTreeSet::new()))
}

/// The fields beside the objects that name devices: a change of one can give or take the id of a device that is on no page.
const DEVICE_FIELDS: [&str; 5] = ["strips", "plugs", "plc_cards", "layout", "model_options"];

/// [`diff_pages`] where the device rows and ids that may differ are those of the tags `tags` and of the
/// tags on the named pages of `before` and `after`: only their rows are compared, not the device tables.
/// `None`, or a change of a field that names devices ([`DEVICE_FIELDS`]), compares the tables whole.
pub(super) fn diff_pages_with(before: &Project, after: &Project, pages: &[u64], tags: Option<BTreeSet<String>>) -> Vec<TypedOp> {
    let Some(mut ops) = page_set_ops(before, after, pages) else { return diff(before, after) };
    let beside = changed_beside_objects(before, after);
    // The device rows, ids and parts are compared (they are no pages: a fixup gives new devices their ids).
    match tags.filter(|_| beside.iter().all(|c| !DEVICE_FIELDS.contains(&c.field()))) {
        Some(mut tags) => {
            tags.extend(page_tags(before, pages));
            tags.extend(page_tags(after, pages));
            ops.extend(super::tables::table_ops_of(before, after, &tags));
        }
        None => ops.extend(super::tables::table_ops(before, after)),
    }
    debug_assert!(
        {
            let mut check = Project { pages: before.pages.clone(), devices: before.devices.clone(), names: before.names.clone(), parts: before.parts.clone(), ..Project::default() };
            // Ops that do not apply (a NaN is not equal to itself) are refused by the caller ([`super::Engine::apply_over_in`]).
            !ops.iter().all(|o| o.apply(&mut check).is_ok()) || check.pages == after.pages && check.devices == after.devices && check.names == after.names && check.parts == after.parts
        },
        "a step changed pages or devices it did not name: {pages:?}"
    );
    ops.extend(beside_ops(beside));
    ops
}

/// The device tags of the symbols on the pages `pages` of `prj`.
pub(super) fn page_tags(prj: &Project, pages: &[u64]) -> BTreeSet<String> {
    let scope: HashSet<u64> = pages.iter().copied().collect();
    prj.pages.iter().filter(|pg| scope.contains(&pg.id)).flat_map(|pg| &pg.symbols).filter(|s| !s.tag.is_empty()).map(|s| s.tag.clone()).collect()
}

/// The typed ops that turn `before` into `after`: deletes, then the new order of the pages
/// that stay, then creates, then the changes of fields and of what stays. `None` when typed
/// ops do not express the difference (a field of the project besides its pages, device rows and parts differs,
/// ids repeat): the ops are applied to a copy of
/// `before` and must give `after` exactly.
pub fn project_ops(before: &Project, after: &Project) -> Option<Vec<TypedOp>> {
    if !changed_beside_objects(before, after).is_empty() {
        return None;
    }
    object_ops(before, after)
}

/// [`project_ops`] for the pages, device rows and parts alone: the other fields are not looked at.
fn object_ops(before: &Project, after: &Project) -> Option<Vec<TypedOp>> {
    let ids = |p: &Project| p.pages.iter().map(|pg| pg.id).collect::<Vec<_>>();
    let (a, b) = (ids(before), ids(after));
    let (in_a, in_b): (HashSet<u64>, HashSet<u64>) = (a.iter().copied().collect(), b.iter().copied().collect());
    if in_a.len() != a.len() || in_b.len() != b.len() {
        return None;
    }
    let (mut deletes, mut moves, mut creates, mut changes) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (index, pg) in before.pages.iter().enumerate().rev().filter(|(_, pg)| !in_b.contains(&pg.id)) {
        deletes.push(TypedOp::Delete { at: Place { parent: PROJECT, index }, object: Object::Page(Box::new(pg.clone())) });
    }
    let now_of: HashMap<u64, &Page> = after.pages.iter().map(|pg| (pg.id, pg)).collect();
    for pg in &before.pages {
        let Some(now) = now_of.get(&pg.id).copied() else { continue };
        stats::compared(1);
        if now != pg {
            page_change(pg, now, [&mut deletes, &mut creates, &mut moves, &mut changes])?;
        }
    }
    // The pages that stay, brought into their new order one by one.
    let mut order: Vec<u64> = a.iter().copied().filter(|id| in_b.contains(id)).collect();
    let target: Vec<u64> = b.iter().copied().filter(|id| in_a.contains(id)).collect();
    let mut reorders = Vec::new();
    for (to, &id) in target.iter().enumerate() {
        let from = order.iter().position(|&x| x == id)?;
        if from != to {
            reorders.push(TypedOp::Reorder { object: id, parent: PROJECT, from, to });
            order.remove(from);
            order.insert(to, id);
        }
    }
    let pages: Vec<TypedOp> = after
        .pages
        .iter()
        .enumerate()
        .filter(|(_, pg)| !in_a.contains(&pg.id))
        .map(|(index, pg)| TypedOp::Create { at: Place { parent: PROJECT, index }, object: Object::Page(Box::new(pg.clone())) })
        .collect();
    let ops: Vec<TypedOp> = [deletes, reorders, moves, pages, creates, changes, super::tables::table_ops(before, after)].concat();
    // The ops touch only the objects: they are checked on a project of those alone.
    stats::cloned_project();
    let mut check = Project { pages: before.pages.clone(), devices: before.devices.clone(), names: before.names.clone(), parts: before.parts.clone(), ..Project::default() };
    for op in &ops {
        op.apply(&mut check).ok()?;
    }
    (check.pages == after.pages && check.devices == after.devices && check.names == after.names && check.parts == after.parts).then_some(ops)
}

/// The ops of one page that differs: what its objects did (deletes, creates, moves, changes)
/// and its own fields, by property where all that differ have one, else the page whole.
fn page_change(pg: &Page, now: &Page, [deletes, creates, moves, changes]: [&mut Vec<TypedOp>; 4]) -> Option<()> {
    for op in page_ops(pg, now)? {
        match op {
            TypedOp::Delete { .. } => deletes.push(op),
            TypedOp::Create { .. } => creates.push(op),
            TypedOp::Reorder { .. } => moves.push(op),
            _ => changes.push(op),
        }
    }
    // The fields of the page itself: by property where all that differ have one, else the page whole (its objects as they are by then).
    let mut mid = pg.clone();
    copy_objects(now, &mut mid);
    let mut check = mid.clone();
    PropRef::PAGE.iter().for_each(|prop| _ = prop.set_page(&mut check, &prop.of_page(now)));
    if check == *now {
        changes.extend(page_props(pg, now));
    } else {
        changes.push(TypedOp::Update { object: pg.id, page: PROJECT, before: Object::Page(Box::new(mid)), after: Object::Page(Box::new(now.clone())) });
    }
    Some(())
}

/// The typed ops that turn the pages `ids` of `before` into those of `after`, looking at
/// these pages only (a change that [`diff`] finds, at a cost in proportion to them): the
/// order of the pages, the other pages, the device rows and the parts are taken as equal.
/// `None` when a page is not in both projects, ids repeat or the ops do not give `after`'s
/// pages: the caller then compares the project whole.
pub fn page_set_ops(before: &Project, after: &Project, ids: &[u64]) -> Option<Vec<TypedOp>> {
    let scope: HashSet<u64> = ids.iter().copied().collect();
    page_set_ops_of(&named(before, &scope), &named(after, &scope), ids)
}

/// The pages of `prj` in `scope`, by id.
fn named<'a>(prj: &'a Project, scope: &HashSet<u64>) -> HashMap<u64, &'a Page> {
    prj.pages.iter().filter(|pg| scope.contains(&pg.id)).map(|pg| (pg.id, pg)).collect()
}

/// [`page_set_ops`] for the pages `ids` as they were and as they are.
fn page_set_ops_of(was: &HashMap<u64, &Page>, now: &HashMap<u64, &Page>, ids: &[u64]) -> Option<Vec<TypedOp>> {
    let mut distinct: Vec<u64> = ids.to_vec();
    distinct.sort_unstable();
    distinct.dedup();
    if was.len() != distinct.len() || now.len() != distinct.len() {
        return None;
    }
    let (mut deletes, mut moves, mut creates, mut changes) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut touched = Vec::new();
    for id in &distinct {
        let (Some(pg), Some(now)) = (was.get(id).copied(), now.get(id).copied()) else { return None };
        stats::compared(1);
        if pg != now {
            page_change(pg, now, [&mut deletes, &mut creates, &mut moves, &mut changes])?;
            touched.push((pg, now));
        }
    }
    let ops: Vec<TypedOp> = [deletes, moves, creates, changes].concat();
    // The ops are checked on the pages they touch alone.
    stats::cloned_pages(touched.len());
    let mut check = Project { pages: touched.iter().map(|(pg, _)| (*pg).clone()).collect(), ..Project::default() };
    for op in &ops {
        op.apply(&mut check).ok()?;
    }
    check.pages.iter().zip(&touched).all(|(c, (_, now))| c == *now).then_some(ops)
}
