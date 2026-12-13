//! What a transaction changed, as a set of inputs of the query engine
//! (`openecraft-query`, roadmap 2.4): pages and enclosures by their hidden id, the other
//! top-level fields of the project as coarse areas. Found from the patch of the
//! transaction, the one diff of the engine; no analysis reads it yet.

use std::collections::{BTreeSet, HashMap};

use openecraft_query::Key;

use crate::engine::{Change, FieldValue, Object, Op, Patch, TypedOp, PROJECT};
use crate::model::options::Item;
use crate::model::structure::{Aspect, Dt};
use crate::model::structure_levels::at_or_below;
use crate::model::{Layout, Page, Project};

/// One input that can change.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Input {
    /// A page (hidden id) that was added, removed or edited.
    Page(u64),
    /// The list of pages: one added or removed, or the order changed.
    Pages,
    /// An enclosure of the panel layout (hidden id), as `Page`.
    Enclosure(u64),
    /// The panel layout beyond its enclosures (and their order).
    Layout,
    /// Any other top-level field of the project, by its name (library, settings, side tables).
    Area(&'static str),
    /// Everything: the history no longer knows the changes.
    All,
}

impl Input {
    /// The key of the input in a query database.
    pub fn key(&self) -> Key {
        match self {
            Input::Page(id) => Key::new("page", id),
            Input::Pages => Key::new("pages", &()),
            Input::Enclosure(id) => Key::new("enclosure", id),
            Input::Layout => Key::new("layout", &()),
            Input::Area(name) => Key::new("area", *name),
            Input::All => Key::new("all", &()),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChangeSet(pub BTreeSet<Input>);

impl ChangeSet {
    /// The change set of everything.
    pub fn all() -> ChangeSet {
        ChangeSet(BTreeSet::from([Input::All]))
    }

    /// The inputs changed by `patch`.
    pub fn of_patch(patch: &Patch) -> ChangeSet {
        let mut out = BTreeSet::new();
        for c in &patch.changes {
            match (&*c.before, &*c.after) {
                (FieldValue::pages(a), FieldValue::pages(b)) => by_id(a, b, |p: &Page| p.id, Input::Page, Input::Pages, &mut out),
                (FieldValue::layout(a), FieldValue::layout(b)) => layout(a, b, &mut out),
                _ => {
                    out.insert(Input::Area(c.field()));
                }
            }
        }
        ChangeSet(out)
    }

    /// The inputs changed by `ops`.
    pub fn of_ops(ops: &[Op]) -> ChangeSet {
        let mut set = ChangeSet::default();
        for op in ops {
            match op {
                Op::Rebase(p) => set.extend(&ChangeSet::of_patch(p)),
                Op::ReplaceProject => return ChangeSet::all(),
                Op::Typed(t) => set.of_typed(t),
            }
        }
        set
    }

    /// [`ChangeSet::of_ops`] for ops that were applied: `prj` is the project after them, which names the
    /// pages a [`TypedOp::RenameSegment`] changed (the op alone cannot).
    pub fn of_ops_in(ops: &[Op], prj: &Project) -> ChangeSet {
        let mut set = ChangeSet::default();
        for op in ops {
            match op {
                Op::Typed(TypedOp::RenameSegment { id, after, .. }) => set.of_rename(prj, *id, after),
                op => set.extend(&ChangeSet::of_ops(std::slice::from_ref(op))),
            }
        }
        set
    }

    /// The level `after` of the row `id` came from a rename: the pages and the fields that hold it or a
    /// level below it. Everything the op can reach when the row is not there.
    fn of_rename(&mut self, prj: &Project, id: u64, after: &str) {
        let Some(aspect) = prj.structures.segments.iter().find(|s| s.id == id).map(|s| s.aspect) else {
            return self.of_typed(&TypedOp::RenameSegment { id, before: String::new(), after: after.into() });
        };
        let holds = |text: &str| at_or_below(aspect, text, after);
        let page_holds = |pg: &Page| holds(Dt::of_page(pg).get(aspect)) || pg.area_structures().any(|dt| holds(dt.get(aspect)));
        self.0.extend(prj.pages.iter().filter(|pg| page_holds(pg)).map(|pg| Input::Page(pg.id)));
        self.0.insert(Input::Area("structures"));
        let level = |a: Aspect, text: &str| a == aspect && holds(text);
        if prj.report_blocks.iter().any(|b| level(Aspect::Function, &b.function) || level(Aspect::Location, &b.location)) {
            self.0.insert(Input::Area("report_blocks"));
        }
        if prj.preplanning.segments.iter().any(|s| level(Aspect::Function, &s.function) || level(Aspect::Location, &s.location)) {
            self.0.insert(Input::Area("preplanning"));
        }
        let parked = prj.model_options.options.iter().flat_map(|o| &o.parked).filter_map(|p| if let Item::Page(pg) = &p.item { Some(pg) } else { None });
        if parked.into_iter().any(|pg| page_holds(pg)) {
            self.0.insert(Input::Area("model_options"));
        }
    }

    /// A page object that is created, deleted or moved changes its page; a page changes the
    /// list of pages too; a property changes the page it is on.
    fn of_typed(&mut self, op: &TypedOp) {
        let page = |s: &mut ChangeSet, id: u64| {
            if id != PROJECT {
                s.0.insert(Input::Page(id));
            }
        };
        match op {
            TypedOp::Create { at, object } | TypedOp::Delete { at, object } => match object {
                Object::Page(pg) => {
                    self.0.extend([Input::Pages, Input::Page(pg.id)]);
                }
                _ => page(self, at.parent),
            },
            TypedOp::SetProp { object, page: on, .. } | TypedOp::Update { object, page: on, .. } => page(self, if *on == PROJECT { *object } else { *on }),
            TypedOp::Move { from, to, .. } => {
                page(self, from.parent);
                page(self, to.parent);
            }
            TypedOp::Device { .. } => {
                self.0.insert(Input::Area("devices"));
            }
            TypedOp::DeviceId { .. } | TypedOp::RenameDevice { .. } => {
                self.0.extend([Input::Area("devices"), Input::Area("names")]);
            }
            TypedOp::PartRow { .. } => {
                self.0.insert(Input::Area("parts"));
            }
            TypedOp::ForeignKey { .. } => {
                self.0.insert(Input::Area("foreign_keys"));
            }
            TypedOp::Allocate { .. } => {
                self.0.insert(Input::Area("numbering"));
            }
            TypedOp::Reorder { object, parent, .. } => match parent {
                &PROJECT => self.0.extend([Input::Pages, Input::Page(*object)]),
                parent => page(self, *parent),
            },
            // The op alone does not name the pages: all may differ ([`ChangeSet::of_ops_in`] names them).
            TypedOp::RenameSegment { .. } => {
                self.0.extend([Input::Pages, Input::Area("structures"), Input::Area("report_blocks"), Input::Area("preplanning"), Input::Area("model_options")]);
            }
            TypedOp::SetField { before, after } => self.extend(&ChangeSet::of_patch(&Patch { changes: vec![Change { before: before.clone(), after: after.clone() }] })),
        }
    }

    pub fn extend(&mut self, other: &ChangeSet) {
        self.0.extend(other.0.iter().copied());
    }

    pub fn contains(&self, input: Input) -> bool {
        self.0.contains(&input)
    }

    /// Whether the page with hidden id `id` (or any page, when the list of pages changed)
    /// may differ from what a query database holds. A database that holds nothing of the
    /// page compares it whatever this says.
    pub fn page_may_differ(&self, id: u64) -> bool {
        self.contains(Input::All) || self.contains(Input::Pages) || self.contains(Input::Page(id))
    }

    /// As [`ChangeSet::page_may_differ`] for the enclosure with hidden id `id`.
    pub fn enclosure_may_differ(&self, id: u64) -> bool {
        self.contains(Input::All) || self.contains(Input::Layout) || self.contains(Input::Enclosure(id))
    }

    /// Whether something beyond the pages changed (the panel layout, the library, a
    /// side table): what the project holds besides its pages is read again.
    pub fn beyond_pages(&self) -> bool {
        self.iter().any(|i| !matches!(i, Input::Page(_) | Input::Pages))
    }

    /// The pages changed when that is all that changed among the objects: no page added, removed
    /// or moved, no device row or part, nothing unknown. Panel layout and the other fields beside
    /// the objects may be in the set. `None` otherwise.
    pub fn only_pages(&self) -> Option<Vec<u64>> {
        let mut pages = Vec::new();
        for input in self.iter() {
            match input {
                Input::Page(id) => pages.push(id),
                Input::Pages | Input::All | Input::Area("devices" | "names" | "parts" | "pages") => return None,
                Input::Enclosure(_) | Input::Layout | Input::Area(_) => {}
            }
        }
        Some(pages)
    }

    pub fn iter(&self) -> impl Iterator<Item = Input> + '_ {
        self.0.iter().copied()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// Objects of `a` and `b` that exist on one side only or differ, by id; `order` when the ids
/// are listed in another order or other ids.
fn by_id<T: PartialEq>(a: &[T], b: &[T], id: impl Fn(&T) -> u64, item: fn(u64) -> Input, order: Input, out: &mut BTreeSet<Input>) {
    // Id 0 means "not assigned yet" and ids may repeat in old files: such lists have no usable keys, so any difference is the whole list.
    let unkeyed = |l: &[T]| l.iter().any(|x| id(x) == 0) || l.iter().map(&id).collect::<BTreeSet<_>>().len() != l.len();
    if unkeyed(a) || unkeyed(b) {
        if a != b {
            out.insert(order);
        }
        return;
    }
    if a.iter().map(&id).ne(b.iter().map(&id)) {
        out.insert(order);
    }
    let before: HashMap<u64, &T> = a.iter().map(|x| (id(x), x)).collect();
    let after: HashMap<u64, &T> = b.iter().map(|x| (id(x), x)).collect();
    out.extend(after.iter().filter(|(k, v)| before.get(k) != Some(v)).map(|(k, _)| item(*k)));
    out.extend(before.keys().filter(|k| !after.contains_key(k)).map(|k| item(*k)));
}

fn layout(a: &Layout, b: &Layout, out: &mut BTreeSet<Input>) {
    by_id(&a.enclosures, &b.enclosures, |e| e.id, Input::Enclosure, Input::Layout, out);
    // shortcut: clones the layout to compare all but the enclosures, upgrade when a layout edit shows in a profile.
    let mut rest = a.clone();
    rest.enclosures = b.enclosures.clone();
    if rest != *b {
        out.insert(Input::Layout);
    }
}
