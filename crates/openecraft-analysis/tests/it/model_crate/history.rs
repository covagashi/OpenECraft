#![allow(unused_imports)]
use openecraft_core::history::*;
// uses of the module
use openecraft_core::changes::ChangeSet;
use openecraft_core::engine::{ClientId, Engine, Log, Op, Origin, Txn};
use openecraft_core::model::Project;

#[test]
fn steps_are_counted_for_the_undo_list() {
    let mut prj = Project::default();
    let mut h = History::new(&prj);
    assert_eq!((h.undo_steps(), h.redo_steps()), (0, 0));
    for name in ["A", "B", "C"] {
        prj.info.name = name.into();
        super::commit(&mut h, &prj);
    }
    assert_eq!(h.undo_steps(), 3);
    h.undo(&mut prj);
    h.undo(&mut prj);
    assert_eq!((h.undo_steps(), h.redo_steps()), (1, 2));
    assert_eq!(prj.info.name, "A");
}

#[test]
fn undo_redo_roundtrip() {
    let mut prj = Project::default();
    let mut h = History::new(&prj);
    prj.info.name = "A".into();
    assert!(!h.can_undo());
    super::commit(&mut h, &prj);
    prj.info.name = "B".into();
    super::commit(&mut h, &prj);
    h.undo(&mut prj);
    assert_eq!(prj.info.name, "A");
    h.redo(&mut prj);
    assert_eq!(prj.info.name, "B");
}

#[test]
fn rebase_drops_the_steps_it_leaves_without_a_change() {
    let mut prj = Project::default();
    let first = prj.info.name.clone();
    let mut h = History::new(&prj);
    prj.info.name = "A".into();
    super::commit(&mut h, &prj);
    prj.info.company = "mine".into();
    super::commit(&mut h, &prj);
    prj.info.name = "B".into();
    super::commit(&mut h, &prj);
    h.undo(&mut prj);
    assert_eq!((h.undo_steps(), h.redo_steps()), (2, 1));
    // The server refuses the company: the step that set it changes nothing any more.
    h.rebase(&mut prj, |p| {
        let mut p = p.clone();
        p.info.company = String::new();
        p
    });
    assert_eq!((h.undo_steps(), h.redo_steps()), (1, 1));
    h.undo(&mut prj);
    assert_eq!((prj.info.name.as_str(), prj.info.company.as_str()), (first.as_str(), ""));
    assert!(!h.can_undo());
    h.redo(&mut prj);
    h.redo(&mut prj);
    assert_eq!(prj.info.name, "B");
    assert!(!h.can_redo());
}

#[test]
fn rebase_changes_all_steps() {
    let mut prj = Project::default();
    let mut h = History::new(&prj);
    prj.info.name = "A".into();
    super::commit(&mut h, &prj);
    prj.info.name = "B".into();
    super::commit(&mut h, &prj);
    let rev = h.rev;
    h.rebase(&mut prj, |p| {
        let mut p = p.clone();
        p.info.company = "remote".into();
        p
    });
    assert!(h.rev > rev);
    assert_eq!(prj.info.company, "remote");
    h.undo(&mut prj);
    assert_eq!((prj.info.name.as_str(), prj.info.company.as_str()), ("A", "remote"));
    h.undo(&mut prj);
    assert_eq!(prj.info.company, "remote");
    h.redo(&mut prj);
    h.redo(&mut prj);
    assert_eq!((prj.info.name.as_str(), prj.info.company.as_str()), ("B", "remote"));
}

#[test]
fn undo_and_redo_bring_back_the_id_of_a_state() {
    let mut prj = Project::default();
    let mut h = History::new(&prj);
    let start = h.state();
    prj.info.name = "A".into();
    assert!(super::commit(&mut h, &prj));
    assert!(!super::commit(&mut h, &prj), "nothing new to commit");
    let a = h.state();
    assert_ne!(a, start);
    h.undo(&mut prj);
    assert_eq!(h.state(), start);
    h.redo(&mut prj);
    assert_eq!(h.state(), a);
    // A new change after undo is a new state, not the one undone.
    h.undo(&mut prj);
    prj.info.name = "B".into();
    super::commit(&mut h, &prj);
    assert!(h.state() != a && h.state() != start);
    h.rebase(&mut prj, |p| p.clone());
    let rebased = h.state();
    h.undo(&mut prj);
    assert_ne!(h.state(), start, "a rebased state is not the state before");
    h.redo(&mut prj);
    assert_eq!(h.state(), rebased);
}

#[test]
fn log_records_client_front_end_and_time_of_each_step() {
    let mut prj = Project::default();
    let mut h = History::new(&prj);
    h.client = ClientId(7);
    h.origin = Origin::Mcp;
    h.time_ms = 1234;
    prj.info.name = "A".into();
    super::commit(&mut h, &prj);
    h.origin = Origin::Editor;
    h.time_ms = 2000;
    prj.info.name = "B".into();
    super::commit(&mut h, &prj);
    h.undo(&mut prj);
    let e = h.log().entries();
    assert_eq!(e.len(), 3);
    assert_eq!((e[0].txn.client, e[0].txn.origin, e[0].txn.time_ms), (ClientId(7), Origin::Mcp, 1234));
    assert_eq!((e[1].txn.client, e[1].txn.origin, e[1].txn.time_ms), (ClientId(7), Origin::Editor, 2000));
    assert_eq!(e[2].kind, openecraft_core::engine::Kind::Undo);
}

#[test]
fn the_next_steps_of_undo_and_redo_tell_who_made_them() {
    let mut prj = Project::default();
    let mut h = History::new(&prj);
    assert!(h.next_undo().is_none() && h.next_redo().is_none());
    h.origin = Origin::Mcp;
    prj.info.name = "A".into();
    let ops = openecraft_core::engine::diff(h.committed(), &prj).into_iter().map(Op::Typed).collect();
    assert!(h.track_ops(&prj, ops, "set_project_info"));
    h.origin = Origin::Editor;
    prj.info.name = "B".into();
    assert!(super::commit(&mut h, &prj));
    assert_eq!(h.next_undo().map(|t| t.origin), Some(Origin::Editor));
    h.undo(&mut prj);
    assert_eq!(h.next_redo().map(|t| t.origin), Some(Origin::Editor));
    assert_eq!(h.next_undo().map(|t| (t.origin, t.command.as_str())), Some((Origin::Mcp, "set_project_info")));
}

#[test]
fn rebase_is_logged_and_is_no_undo_step() {
    let mut prj = Project::default();
    let mut h = History::new(&prj);
    prj.info.name = "A".into();
    super::commit(&mut h, &prj);
    h.rebase(&mut prj, |p| {
        let mut p = p.clone();
        p.info.company = "x".into();
        p
    });
    assert!(matches!(h.log().entries().last().unwrap().txn.ops[0], Op::Rebase(_)));
    assert_eq!(h.undo_steps(), 1);
    h.undo(&mut prj);
    assert!(!h.can_undo());
    assert_eq!((prj.info.name.as_str(), prj.info.company.as_str()), ("New project", "x"));
}

#[test]
fn steps_are_capped_at_200_and_the_log_is_bounded() {
    let mut prj = Project::default();
    let mut h = History::new(&prj);
    for i in 0..450 {
        prj.info.name = i.to_string();
        super::commit(&mut h, &prj);
    }
    assert_eq!(h.undo_steps(), 200);
    // The engine keeps one step more (an amend joins the last step), the log twice that.
    assert_eq!(h.log().len(), 402);
    assert_eq!(h.log().entries().last().unwrap().seq, 450);
    assert_eq!(h.log().entries()[0].seq, 49);
}

#[test]
fn undo_keeps_the_id_floor_of_the_project() {
    let mut prj = Project::default();
    let mut h = History::new(&prj);
    prj.id_floor.0 = 99;
    prj.info.name = "A".into();
    super::commit(&mut h, &prj);
    h.undo(&mut prj);
    assert_eq!(prj.id_floor.0, 99);
}

#[test]
fn undo_and_redo_keep_the_log_bounded() {
    let mut prj = Project::default();
    let mut h = History::new(&prj);
    for i in 0..3 {
        prj.info.name = i.to_string();
        super::commit(&mut h, &prj);
    }
    for _ in 0..500 {
        h.undo(&mut prj);
        h.redo(&mut prj);
    }
    assert_eq!(h.log().len(), 402);
}

/// Undoes everything there is; the project is never at the state `saved` with another content.
fn undo_all(h: &mut History, prj: &mut Project, saved: (u64, &Project)) {
    while h.can_undo() {
        h.undo(prj);
        assert_eq!(h.state() == saved.0, prj.info == saved.1.info, "the state names what the project holds");
    }
}

#[test]
fn a_joined_step_at_the_limit_keeps_the_states_beside_the_steps() {
    let mut prj = Project::default();
    let mut h = History::new(&prj);
    h.set_limit(3);
    let mut saved = (0, Project::default());
    for name in ["A", "B", "C", "D"] {
        prj.info.name = name.into();
        super::commit(&mut h, &prj);
        if name == "B" {
            saved = (h.state(), prj.clone());
        }
    }
    prj.info.description = "follows D".into();
    super::commit(&mut h, &prj);
    h.join_last();
    let end = h.state();
    assert_eq!(h.undo_steps(), 3);
    undo_all(&mut h, &mut prj, (saved.0, &saved.1));
    assert_eq!(prj.info.name, "A");
    while h.can_redo() {
        h.redo(&mut prj);
    }
    assert_eq!((h.state(), prj.info.description.as_str()), (end, "follows D"));
}

#[test]
fn a_full_history_without_steps_after_a_replacement_or_a_rebase_counts_none() {
    for rebase in [false, true] {
        let mut prj = Project::default();
        let mut h = History::new(&prj);
        h.set_limit(2);
        for name in ["A", "B", "C"] {
            prj.info.name = name.into();
            super::commit(&mut h, &prj);
        }
        if rebase {
            // The others' project has the name already: no step changes anything.
            h.rebase(&mut prj, |p| {
                let mut p = p.clone();
                p.info.name = "Theirs".into();
                p
            });
        } else {
            h.replace(&prj, "replace_project");
        }
        assert_eq!((h.undo_steps(), h.can_undo()), (0, false), "rebase: {rebase}");
        prj.info.description = "next".into();
        super::commit(&mut h, &prj);
        assert_eq!(h.undo_steps(), 1);
    }
}

#[test]
fn a_batch_taken_back_at_a_limit_of_one_leaves_the_step_before_it() {
    let mut prj = Project::default();
    let mut h = History::new(&prj);
    h.set_limit(1);
    prj.info.name = "A".into();
    super::commit(&mut h, &prj);
    let mark = h.batch_mark();
    prj.info.name = "B".into();
    super::commit(&mut h, &prj);
    assert!(h.take_back_batch(&mut prj, mark));
    assert_eq!((prj.info.name.as_str(), h.undo_steps()), ("A", 1));
    h.undo(&mut prj);
    assert_eq!(prj.info.name, Project::default().info.name);
    assert!(!h.can_undo());
}

/// The snapshot history this one replaced, as the reference of the differential test.
struct Snapshots {
    undo: Vec<(Project, u64)>,
    redo: Vec<(Project, u64)>,
    committed: Project,
    state: u64,
    next_state: u64,
    rev: u64,
}

impl Snapshots {
    fn new(prj: &Project) -> Snapshots {
        Snapshots { undo: Vec::new(), redo: Vec::new(), committed: prj.clone(), state: 1, next_state: 2, rev: 1 }
    }

    fn step(&mut self, prj: &Project) {
        if *prj == self.committed {
            return;
        }
        let prev = std::mem::replace(&mut self.committed, prj.clone());
        self.next_state += 1;
        let state = self.next_state - 1;
        self.undo.push((prev, std::mem::replace(&mut self.state, state)));
        if self.undo.len() > MAX_STEPS {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.rev += 1;
    }

    fn rebase(&mut self, prj: &mut Project, f: impl Fn(&Project) -> Project) {
        let mut next = self.next_state;
        for (p, id) in self.undo.iter_mut().chain(self.redo.iter_mut()) {
            *p = f(p);
            *id = next;
            next += 1;
        }
        self.committed = f(&self.committed);
        self.state = next;
        self.next_state = next + 1;
        *prj = f(prj);
        self.rev += 1;
    }

    fn undo(&mut self, prj: &mut Project) {
        if let Some((prev, id)) = self.undo.pop() {
            self.redo.push((std::mem::replace(&mut self.committed, prev), std::mem::replace(&mut self.state, id)));
            *prj = self.committed.clone();
            self.rev += 1;
        }
    }

    fn redo(&mut self, prj: &mut Project) {
        if let Some((next, id)) = self.redo.pop() {
            self.undo.push((std::mem::replace(&mut self.committed, next), std::mem::replace(&mut self.state, id)));
            *prj = self.committed.clone();
            self.rev += 1;
        }
    }
}

/// Edits one of several fields, by a number.
fn edit(prj: &mut Project, n: u64) {
    match n % 4 {
        0 => prj.info.name = format!("name {n}"),
        1 => {
            let i = (n as usize / 4) % prj.pages.len();
            prj.pages[i].description = format!("page {n}");
        }
        2 => prj.wire_colors = !prj.wire_colors,
        _ => prj.cables.push(Default::default()),
    }
}

#[test]
fn behaves_like_the_snapshot_history_on_a_recorded_session() {
    let mut a = openecraft_core::sample::bench_project(6, 3);
    let mut b = a.clone();
    let mut new = History::new(&a);
    let mut old = Snapshots::new(&b);
    let mut seed = 12345u64;
    for step in 0..500u64 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        match (seed >> 33) % 10 {
            0..=4 => {
                edit(&mut a, step);
                edit(&mut b, step);
                super::commit(&mut new, &a);
                old.step(&b);
            }
            5 | 6 => {
                new.undo(&mut a);
                old.undo(&mut b);
            }
            7 | 8 => {
                new.redo(&mut a);
                old.redo(&mut b);
            }
            _ => {
                let f = |p: &Project| {
                    let mut p = p.clone();
                    p.info.company = format!("remote {}", step % 5);
                    p
                };
                new.rebase(&mut a, f);
                old.rebase(&mut b, f);
            }
        }
        assert_eq!(a, b, "project at step {step}");
        assert_eq!(new.committed(), &old.committed, "committed at step {step}");
        assert_eq!((new.rev, new.state()), (old.rev, old.state), "rev and state at step {step}");
        assert_eq!((new.undo_steps(), new.redo_steps()), (old.undo.len(), old.redo.len()), "steps at step {step}");
    }
}

/// Baseline of the plan: a commit costs about what the snapshot history cost (a clone and
/// a comparison of the project), not a multiple of it. Generous bound: timing varies.
#[test]
fn a_commit_costs_about_a_clone_and_a_comparison() {
    use std::time::Instant;
    let mut prj = openecraft_core::sample::bench_project(120, 1);
    let mut h = History::new(&prj);
    let n = 30;
    let t = Instant::now();
    for i in 0..n {
        prj.pages[i % 120].description = format!("edit {i}");
        super::commit(&mut h, &prj);
    }
    let engine = t.elapsed();
    let t = Instant::now();
    let mut committed = prj.clone();
    for i in 0..n {
        prj.pages[i % 120].description = format!("again {i}");
        if prj != committed {
            committed = prj.clone();
        }
    }
    let snapshot = t.elapsed();
    assert!(engine < snapshot * 8 + std::time::Duration::from_millis(50), "engine {engine:?}, snapshot {snapshot:?}");
}

#[test]
fn replacing_the_project_clears_undo_and_logs_one_entry() {
    let mut prj = Project::default();
    let mut h = History::new(&prj);
    prj.info.name = "A".into();
    super::commit(&mut h, &prj);
    h.undo(&mut prj);
    let (rev, state) = (h.rev, h.state());
    let mut other = Project::default();
    other.info.name = "Other".into();
    h.replace(&other, "open");
    assert!(h.rev > rev && h.state() != state);
    assert_eq!((h.can_undo(), h.can_redo()), (false, false));
    assert_eq!(h.committed(), &other);
    assert_eq!(h.log().len(), 1);
    let txn = &h.log().entries()[0].txn;
    assert_eq!(txn.command, "open");
    assert!(matches!(txn.ops[0], Op::ReplaceProject));
}

#[test]
fn a_step_known_to_hold_its_ops_only_compares_the_pages_they_name() {
    use openecraft_core::engine::{stats, PropRef, TypedOp, Value};
    let mut prj = openecraft_core::sample::bench_project(80, 1);
    let at = (prj.pages.len() / 2..).find(|&i| !prj.pages[i].symbols.is_empty()).unwrap();
    let (page, sym) = (prj.pages[at].id, prj.pages[at].symbols[0].id);
    let mut h = History::new(&prj);
    let before = prj.clone();
    let rev = h.rev;
    let step = |h: &mut History, prj: &mut Project, x: f32, known: bool| {
        let op = TypedOp::set(prj, sym, PropRef::SymbolPos, Value::Pos(openecraft_core::geom::p(x, 7.0))).unwrap();
        let op = Op::Typed(op);
        op.apply(prj).unwrap();
        h.set_known(known);
        stats::reset();
        assert!(h.track_ops(prj, vec![op], "move"));
        stats::counts()
    };
    // Without the claim the whole project is compared, with it the named page only.
    let whole = step(&mut h, &mut prj, 33.0, false);
    assert!(whole.pages_compared >= prj.pages.len(), "{whole:?}");
    let known = step(&mut h, &mut prj, 44.0, true);
    assert_eq!((known.pages_compared, known.projects_cloned), (1, 0), "{known:?}");
    // The claim is used up by the call, and the step is the same as the compared one.
    let again = step(&mut h, &mut prj, 55.0, false);
    assert!(again.pages_compared >= prj.pages.len());
    assert_eq!(h.committed(), &prj);
    assert!(h.changes_since(rev).contains(openecraft_core::changes::Input::Page(page)));
    for _ in 0..3 {
        h.undo(&mut prj);
    }
    assert_eq!(prj, before);
    for _ in 0..3 {
        h.redo(&mut prj);
    }
    assert_eq!(prj.pages[at].symbols[0].pos, openecraft_core::geom::p(55.0, 7.0));
}

/// Commits `ops`, applied to `prj` already, as known after the fixup of the session (the ids of new devices), and
/// gives what the step cost.
fn known_step(h: &mut History, prj: &mut Project, ops: Vec<Op>) -> openecraft_core::engine::stats::Counts {
    prj.sync_device_ids();
    h.set_known(true);
    openecraft_core::engine::stats::reset();
    assert!(h.track_ops(prj, ops, "edit"));
    let counts = openecraft_core::engine::stats::counts();
    assert_eq!(h.committed(), &*prj);
    counts
}

/// A large project with the ids of its devices, and the index of a page in the middle with tagged symbols.
fn large_with_ids() -> (Project, usize) {
    let mut prj = openecraft_core::sample::bench_project(120, 1);
    prj.sync_device_ids();
    let at = (prj.pages.len() / 2..).find(|&i| prj.pages[i].symbols.iter().filter(|s| !s.tag.is_empty()).count() > 1).unwrap();
    (prj, at)
}

#[test]
fn a_known_commit_of_one_symbol_compares_no_device_table_or_other_page() {
    use openecraft_core::engine::{PropRef, TypedOp, Value};
    let (mut prj, at) = large_with_ids();
    let sym = prj.pages[at].symbols[0].id;
    let tags = prj.pages[at].symbols.len();
    assert!(prj.devices.len() + prj.names.len() > 20 * tags, "the project has too few devices to tell");
    let mut h = History::new(&prj);
    let op = Op::Typed(TypedOp::set(&prj, sym, PropRef::SymbolPos, Value::Pos(openecraft_core::geom::p(41.0, 7.0))).unwrap());
    op.apply(&mut prj).unwrap();
    let counts = known_step(&mut h, &mut prj, vec![op]);
    assert_eq!((counts.pages_compared, counts.projects_cloned, counts.fields_cloned), (1, 0, 0), "{counts:?}");
    assert!(counts.pages_cloned <= 1, "{counts:?}");
    // The rows of the devices on the page alone: the device rows and the ids.
    assert!(counts.rows_compared <= 2 * tags, "{counts:?}");
}

#[test]
fn a_known_commit_keeps_the_ids_of_devices_its_ops_retag_or_add() {
    use openecraft_core::engine::{Object, PropRef, TypedOp, Value};
    let (mut prj, at) = large_with_ids();
    // A retagged symbol whose tag no other symbol or device row has: the old tag loses its id, the new one gets one.
    let s = prj.pages[at].symbols.iter().find(|s| !s.tag.is_empty() && prj.pages.iter().flat_map(|p| &p.symbols).filter(|x| x.tag == s.tag).count() == 1).unwrap().clone();
    prj.devices.remove(&s.tag);
    let before = prj.clone();
    let mut h = History::new(&prj);
    let op = Op::Typed(TypedOp::set(&prj, s.id, PropRef::SymbolTag, Value::Text("-K9001".into())).unwrap());
    op.apply(&mut prj).unwrap();
    known_step(&mut h, &mut prj, vec![op]);
    assert!(!prj.names.contains_key(&s.tag) && prj.names.contains_key("-K9001"));
    let retagged = prj.clone();
    // A new symbol with a tag of its own.
    let mut new = s.clone();
    new.id = prj.new_id();
    new.tag = "-K9002".into();
    let page = prj.pages[at].id;
    let op = Op::Typed(TypedOp::create(&prj, page, Object::Symbol(Box::new(new))));
    op.apply(&mut prj).unwrap();
    known_step(&mut h, &mut prj, vec![op]);
    assert!(prj.names.contains_key("-K9002"));
    let added = prj.clone();
    h.undo(&mut prj);
    assert_eq!(prj, retagged);
    h.undo(&mut prj);
    assert_eq!(prj, before);
    h.redo(&mut prj);
    h.redo(&mut prj);
    assert_eq!(prj, added);
}

#[test]
fn a_known_commit_that_sets_a_field_naming_devices_compares_the_device_tables() {
    use openecraft_core::engine::{FieldValue, PropRef, TypedOp, Value};
    use std::sync::Arc;
    let (mut prj, at) = large_with_ids();
    let before = prj.clone();
    let mut h = History::new(&prj);
    // A strip on no page gets its id from the fixup: no named page holds its tag.
    let mut strips = prj.strips.clone();
    strips.insert("-X9001".into(), Default::default());
    let field = Op::Typed(TypedOp::SetField { before: Arc::new(FieldValue::strips(prj.strips.clone())), after: Arc::new(FieldValue::strips(strips)) });
    let sym = prj.pages[at].symbols[0].id;
    let moved = Op::Typed(TypedOp::set(&prj, sym, PropRef::SymbolPos, Value::Pos(openecraft_core::geom::p(43.0, 7.0))).unwrap());
    field.apply(&mut prj).unwrap();
    moved.apply(&mut prj).unwrap();
    known_step(&mut h, &mut prj, vec![field, moved]);
    assert!(prj.names.contains_key("-X9001"));
    let after = prj.clone();
    h.undo(&mut prj);
    assert_eq!(prj, before);
    h.redo(&mut prj);
    assert_eq!(prj, after);
}

#[test]
fn a_joined_step_is_undone_with_the_step_before() {
    let mut prj = Project::default();
    let mut h = History::new(&prj);
    prj.info.name = "A".into();
    super::commit(&mut h, &prj);
    h.join_last();
    assert_eq!(h.undo_steps(), 1, "one step: nothing to join");
    let a = prj.clone();
    prj.info.name = "B".into();
    super::commit(&mut h, &prj);
    prj.info.description = "follows from B".into();
    super::commit(&mut h, &prj);
    h.join_last();
    assert_eq!(h.undo_steps(), 2, "B and what followed from it are one step");
    let after = prj.clone();
    h.undo(&mut prj);
    assert_eq!(prj, a, "the change and what followed from it");
    h.redo(&mut prj);
    assert_eq!(prj, after);
    h.undo(&mut prj);
    h.undo(&mut prj);
    assert_eq!(prj.info, Project::default().info);
    assert!(!h.can_undo());
}

#[test]
fn steps_joined_one_by_one_keep_what_they_changed_as_one_revision_and_are_taken_back_for_good() {
    let mut prj = Project::default();
    let mut h = History::new(&prj);
    for name in ["first", "second"] {
        prj.info.name = name.into();
        super::commit(&mut h, &prj);
    }
    h.undo(&mut prj);
    h.undo(&mut prj);
    let (before, rev, mark) = (prj.clone(), h.rev, h.batch_mark());
    // More steps than the undo history holds, joined as they come (a batch).
    for i in 0..MAX_STEPS + 50 {
        prj.info.description = format!("{i}");
        super::commit(&mut h, &prj);
        if i > 0 {
            h.join_batch();
        }
    }
    h.name_last("batch");
    assert_eq!((h.undo_steps(), h.next_undo().map(|t| t.command.as_str())), (1, Some("batch")));
    let changed = h.changes_since(rev);
    assert!(!changed.is_empty() && changed != ChangeSet::all(), "the change set of the batch, not everything");
    assert!(h.take_back_batch(&mut prj, mark));
    assert_eq!(prj, before);
    assert_eq!((h.undo_steps(), h.redo_steps()), (0, 2), "the redo steps before the batch are back, the batch is not one of them");
    h.redo(&mut prj);
    assert_eq!(prj.info.name, "first");
}

#[test]
fn the_first_batch_of_a_new_history_keeps_what_it_changed_and_not_everything() {
    let mut prj = Project::default();
    let mut h = History::new(&prj);
    let rev = h.rev;
    for i in 0..3 {
        prj.info.description = format!("{i}");
        super::commit(&mut h, &prj);
        if i > 0 {
            h.join_batch();
        }
    }
    let changed = h.changes_since(rev);
    assert!(!changed.is_empty() && changed != ChangeSet::all(), "the change set of the batch, not everything");
    assert!(h.changes_since(h.rev).is_empty());
    // A step after the batch is seen alone from the batch's end.
    prj.info.name = "after".into();
    super::commit(&mut h, &prj);
    assert!(h.changes_since(h.rev - 1) != ChangeSet::all());
}

#[test]
fn a_step_that_swaps_two_device_tags_is_undone_and_redone() {
    let mut prj = openecraft_core::sample::demo_project();
    prj.sync_device_ids();
    let mut h = History::new(&prj);
    let before = prj.clone();
    let (k1, f1) = (prj.names["-K1"], prj.names["-F1"]);
    let shows = |p: &Project, tag: &str| p.pages.iter().flat_map(|pg| &pg.symbols).filter(|s| s.tag == tag).map(|s| s.device.0).collect::<Vec<_>>();
    let tags = |p: &Project| p.pages.iter().flat_map(|pg| &pg.symbols).map(|s| (s.id, s.tag.clone(), s.device.0)).collect::<Vec<_>>();
    assert!(!shows(&prj, "-K1").is_empty() && !shows(&prj, "-F1").is_empty());
    // As renumbering does: through a temporary tag, all in one step.
    openecraft_core::ops::rename_device(&mut prj, "-K1", "-TMP");
    openecraft_core::ops::rename_device(&mut prj, "-F1", "-K1");
    openecraft_core::ops::rename_device(&mut prj, "-TMP", "-F1");
    // Typed ops, no field set whole.
    assert!(!openecraft_core::engine::diff(&before, &prj).iter().any(|o| o.is_whole_objects()));
    assert!(super::commit(&mut h, &prj));
    let swapped = prj.clone();
    let c = h.committed();
    assert_eq!((c.names["-K1"], c.names["-F1"]), (f1, k1));
    assert!(c.refs_agree().0);
    assert!(shows(c, "-K1").iter().all(|id| *id == f1) && shows(c, "-F1").iter().all(|id| *id == k1));
    assert_eq!(tags(c), tags(&swapped));
    assert!(*c == swapped);
    h.undo(&mut prj);
    assert_eq!(tags(&prj), tags(&before));
    assert!(prj == before);
    h.redo(&mut prj);
    assert_eq!(tags(&prj), tags(&swapped));
    assert!(prj == swapped);
}

#[test]
fn a_step_that_renames_a_device_to_the_old_tag_of_another_is_undone_and_redone() {
    let mut prj = openecraft_core::sample::demo_project();
    prj.sync_device_ids();
    let mut h = History::new(&prj);
    let before = prj.clone();
    let tags = |p: &Project| p.pages.iter().flat_map(|pg| &pg.symbols).map(|s| (s.id, s.tag.clone(), s.device.0)).collect::<Vec<_>>();
    openecraft_core::ops::rename_device(&mut prj, "-F1", "-F9");
    openecraft_core::ops::rename_device(&mut prj, "-K1", "-F1");
    assert!(super::commit(&mut h, &prj));
    let renamed = prj.clone();
    assert_eq!(tags(h.committed()), tags(&renamed));
    h.undo(&mut prj);
    assert_eq!(tags(&prj), tags(&before));
    assert!(prj == before);
    h.redo(&mut prj);
    assert_eq!(tags(&prj), tags(&renamed));
}

#[test]
fn a_renumbering_of_many_devices_in_one_step_binds_every_symbol_and_is_undone() {
    let mut prj = openecraft_core::sample::bench_project(30, 1);
    prj.sync_device_ids();
    let mut h = History::new(&prj);
    let before = prj.clone();
    let tags = |p: &Project| p.pages.iter().flat_map(|pg| &pg.symbols).map(|s| (s.id, s.tag.clone(), s.device.0)).collect::<Vec<_>>();
    // Every device on a page takes the tag of another (the order reversed), through temporary tags as renumbering does.
    let mut shown: Vec<String> = prj.pages.iter().flat_map(|pg| &pg.symbols).map(|s| s.tag.clone()).filter(|t| prj.names.contains_key(t.as_str())).collect();
    shown.sort();
    shown.dedup();
    assert!(shown.len() >= 20, "{} devices", shown.len());
    let ids: Vec<u64> = shown.iter().map(|t| prj.names[t.as_str()]).collect();
    for (i, old) in shown.iter().enumerate() {
        openecraft_core::ops::rename_device(&mut prj, old, &format!("-TMP{i}"));
    }
    for i in 0..shown.len() {
        openecraft_core::ops::rename_device(&mut prj, &format!("-TMP{i}"), &shown[shown.len() - 1 - i]);
    }
    assert!(shown.iter().zip(ids.iter().rev()).all(|(t, id)| prj.names[t.as_str()] == *id));
    assert!(super::commit(&mut h, &prj));
    let renumbered = prj.clone();
    assert_eq!(tags(h.committed()), tags(&renumbered));
    h.undo(&mut prj);
    assert_eq!(tags(&prj), tags(&before));
    assert!(prj == before);
    h.redo(&mut prj);
    assert_eq!(tags(&prj), tags(&renumbered));
}

#[test]
fn undo_of_another_clients_step_under_a_protection_is_refused() {
    use openecraft_core::model::protection::{Source, SET_PROTECTION};
    let mut prj = openecraft_core::sample::demo_project();
    let mut h = History::new(&prj);
    prj.pages[0].name.push_str(" (edited)");
    assert!(super::commit(&mut h, &prj));
    let edited = prj.clone();
    // Another client protects the page: the protection is in the committed project, not in this client's steps.
    let id = prj.pages[0].id;
    prj.protection.objects.insert(id, Source::Manual);
    let me = h.client;
    h.client = ClientId(7);
    let ops = openecraft_core::engine::diff(h.committed(), &prj).into_iter().map(Op::Typed).collect();
    assert!(h.track_ops(&prj, ops, SET_PROTECTION));
    h.client = me;
    let reason = h.undo(&mut prj);
    assert!(reason.is_some_and(|r| r.contains("protected")));
    assert_eq!(prj.pages[0], edited.pages[0]);
}
