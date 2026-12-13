//! The replay of journal lines over a project (plan 3.26 PR 3): the lines of the operation
//! journal the files do not hold yet are applied again when the project is opened. An op is
//! checked first: when its target holds the new value already (an object that exists for a
//! create, one that is gone for a delete, the place taken for a move or reorder) it counts as
//! applied; when it holds the old value it is applied; anything else is stale. A stale op
//! that sets an object, a device row or a field whole is merged with what the project holds
//! where the two changed different properties ([`merge`]); the rest are conflicts, kept with
//! the op that would take the line's value ([`Conflict::ours`]), and the project keeps its
//! own. Replaying a line twice therefore gives the same project.

use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::Value as Json;

use crate::model::Project;

use super::journal::{Line, LineOp};
use super::object::{find, id_count, list_len, Object, Place, TypedOp, Value};
use super::op::{on_page, Op};

/// A change of a line that the project holds otherwise: what it addresses, the property and
/// the op that would put the line's value there (none when the target is gone or the op
/// cannot be put over what is there).
#[derive(Clone, Debug, PartialEq)]
pub struct Conflict {
    /// The sequence number of the line.
    pub seq: u64,
    /// What the op addresses: an object id, `device:<tag>`, `field:<name>`, `part:<index>`,
    /// `segment:<id>` or `foreign_key:<system>/<id>`.
    pub target: String,
    /// The property or the properties (`/`-paths of the values, `,`-separated) that differ.
    pub property: String,
    pub ours: Option<TypedOp>,
    /// The op of the line.
    pub line: TypedOp,
}

impl Conflict {
    /// The values of the property that differs as JSON: the files' (what `p` holds now) and the
    /// line's, none where there is none (an object deleted or not there, a device row taken away).
    /// Several properties of an object give an object of their paths and values.
    pub fn values(&self, p: &Project) -> (Option<Json>, Option<Json>) {
        let (now, line) = sides(p, &self.line);
        (at_paths(now, &self.property), at_paths(line, &self.property))
    }

    /// Puts the line's value over `p` as it is now (other conflicts of the object taken
    /// before): the op built over `p` and applied.
    pub fn take(&self, p: &mut Project) -> Retaken {
        match replay_op(p, &self.line) {
            Outcome::Applied(op) | Outcome::Merged(op) => Retaken::Put(op),
            Outcome::Already => Retaken::Already,
            Outcome::Conflict(_, _, Some(op)) if op.apply(p).is_ok() => Retaken::Put(op),
            Outcome::Conflict(..) => Retaken::Not,
        }
    }
}

/// What [`Conflict::take`] did.
#[derive(Clone, Debug, PartialEq)]
pub enum Retaken {
    /// The op that put the line's value.
    Put(TypedOp),
    /// The project holds the line's value already.
    Already,
    /// It cannot be put: the object or its place is gone.
    Not,
}

fn json<T: Serialize>(v: &T) -> Option<Json> {
    serde_json::to_value(v).ok()
}

/// The value of the target of `op` in `p` and the value the op puts there, as JSON.
fn sides(p: &Project, op: &TypedOp) -> (Option<Json>, Option<Json>) {
    let object = |id: u64| find(p, id).and_then(|(_, o)| json(&o));
    let place = |id: u64| find(p, id).and_then(|(at, _)| json(&at));
    match op {
        TypedOp::Create { object: o, .. } => (object(o.id()), json(o)),
        TypedOp::Delete { object: o, .. } => (object(o.id()), None),
        TypedOp::SetProp { object, prop, after, .. } => (prop.get(p, *object).as_ref().and_then(value), value(after)),
        TypedOp::Update { object: id, after, .. } => (object(*id), json(after)),
        TypedOp::Move { object, to, .. } => (place(*object), json(to)),
        TypedOp::Reorder { object, parent, to, .. } => (place(*object), json(&Place { parent: *parent, index: *to })),
        TypedOp::Device { tag, after, .. } => (p.devices.get(tag).and_then(json), after.as_ref().and_then(json)),
        TypedOp::DeviceId { tag, after, .. } => (p.names.get(tag.as_str()).map(|id| Json::from(*id)), after.map(Json::from)),
        TypedOp::RenameDevice { id, after, .. } => (p.names.tag_of(*id).map(Json::from), Some(Json::from(after.as_str()))),
        TypedOp::PartRow { at, after, .. } => (p.parts.get(*at).and_then(json), after.as_ref().and_then(json)),
        TypedOp::SetField { before, after } => (json(&before.current(p)), json(&**after)),
        TypedOp::RenameSegment { id, after, .. } => (p.structures.segments.iter().find(|s| s.id == *id).map(|s| Json::from(s.identifier.as_str())), Some(Json::from(after.as_str()))),
        TypedOp::ForeignKey { system, foreign, after, .. } => (p.foreign_keys.object(system, foreign).map(Json::from), after.map(Json::from)),
        TypedOp::Allocate { group, scope, after, .. } => (p.numbering.counter(group, scope).map(Json::from), after.map(Json::from)),
    }
}

/// A value of a property as JSON without the name of its kind (`{"text": "A"}` is `"A"`).
fn value(v: &Value) -> Option<Json> {
    match json(v)? {
        Json::Object(m) if m.len() == 1 => m.into_iter().next().map(|(_, v)| v),
        other => Some(other),
    }
}

/// The part of `v` at the `/`-paths of `property` (`,`-separated): one value for one path, an
/// object of the paths for several; `v` itself where the property is no path.
fn at_paths(v: Option<Json>, property: &str) -> Option<Json> {
    let v = v?;
    let paths: Vec<&str> = property.split(',').filter(|s| s.starts_with('/')).collect();
    match paths[..] {
        [] => Some(v),
        [path] => v.pointer(path).cloned(),
        _ => Some(Json::Object(paths.iter().filter_map(|path| Some((path.to_string(), v.pointer(path)?.clone()))).collect())),
    }
}

/// What a replay did, counted by op.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    /// Lines replayed.
    pub lines: usize,
    /// Ops applied as they are.
    pub applied: usize,
    /// Ops whose target held the new value already.
    pub already: usize,
    /// Stale ops merged with the project's changes of other properties.
    pub merged: usize,
    /// Ops of whole fields whose values a line does not hold (written by the fold at once): not replayed.
    pub lost: usize,
    pub conflicts: Vec<Conflict>,
}

impl Report {
    /// Whether the replay changed the project.
    pub fn changed(&self) -> bool {
        self.applied + self.merged > 0
    }

    /// The conflicts as they stand over `p`, the project after the whole replay: each op that
    /// takes the line's value is built over `p` (a later line may have changed the object),
    /// a conflict whose value `p` holds is dropped, and of the conflicts of one target and
    /// property only the last line's stays.
    pub fn settle(&mut self, p: &Project) {
        if self.conflicts.is_empty() {
            return;
        }
        let mut scratch = p.clone();
        let mut settled: Vec<Conflict> = Vec::new();
        for c in self.conflicts.drain(..) {
            match replay_op(&mut scratch, &c.line) {
                Outcome::Applied(op) | Outcome::Merged(op) => {
                    _ = op.inverse().apply(&mut scratch);
                    settled.push(Conflict { ours: Some(op), ..c });
                }
                Outcome::Already => {}
                Outcome::Conflict(target, property, ours) => settled.push(Conflict { target, property, ours, ..c }),
            }
        }
        let mut seen = std::collections::HashSet::new();
        settled.reverse();
        settled.retain(|c| seen.insert((c.target.clone(), c.property.clone())));
        settled.reverse();
        self.conflicts = settled;
    }
}

/// What one op did.
enum Outcome {
    Applied(TypedOp),
    Already,
    Merged(TypedOp),
    Conflict(String, String, Option<TypedOp>),
}

/// Replays `line` over `p`.
pub fn replay(p: &mut Project, line: &Line, report: &mut Report) {
    replay_with(p, line, report, false);
}

/// Replays `line`, a change of others, over `p` where the line's values win: the op of a
/// conflict ([`Conflict::ours`]) is put at once, before the next op of the line is checked
/// (the conflict is reported all the same, the op counted applied).
pub fn replay_theirs(p: &mut Project, line: &Line, report: &mut Report) {
    replay_with(p, line, report, true);
}

fn replay_with(p: &mut Project, line: &Line, report: &mut Report, theirs: bool) {
    report.lines += 1;
    let mut done = Vec::new();
    for op in &line.ops {
        let op = match op {
            LineOp::Typed(op) => op,
            LineOp::Fields(_) => {
                report.lost += 1;
                continue;
            }
            LineOp::ReplaceProject => continue,
        };
        match replay_op(p, op) {
            Outcome::Applied(op) => {
                report.applied += 1;
                done.push(Op::Typed(op));
            }
            Outcome::Already => report.already += 1,
            Outcome::Merged(op) => {
                report.merged += 1;
                done.push(Op::Typed(op));
            }
            Outcome::Conflict(target, property, ours) => {
                if let Some(op) = ours.as_ref().filter(|_| theirs) {
                    if op.apply(p).is_ok() {
                        report.applied += 1;
                        done.push(Op::Typed(op.clone()));
                    }
                }
                report.conflicts.push(Conflict { seq: line.seq, target, property, ours, line: op.clone() });
            }
        }
    }
    // As the end of a step ([`Project::apply_step`]).
    if !done.is_empty() {
        p.bind_step(&done);
        if !done.iter().all(on_page) {
            p.settle_device_refs();
        }
    }
}

/// The op that takes `object` from where it is (`at`) to `to`: a reorder within its parent, a move otherwise.
fn relocate(object: u64, at: Place, to: Place) -> TypedOp {
    if at.parent == to.parent {
        TypedOp::Reorder { object, parent: to.parent, from: at.index, to: to.index }
    } else {
        TypedOp::Move { object, from: at, to }
    }
}

/// `op` when it can be put over `p` as it is (tried, then taken back): a create, move or reorder.
fn fitting(p: &mut Project, op: TypedOp) -> Option<TypedOp> {
    op.apply(p).ok()?;
    _ = op.inverse().apply(p);
    Some(op)
}

/// Applies `op`; an op that does not apply (a place that is gone, an id held twice) is a conflict without an op.
fn put(p: &mut Project, op: &TypedOp, target: &str) -> Outcome {
    match op.apply(p) {
        Ok(()) => Outcome::Applied(op.clone()),
        Err(_) => Outcome::Conflict(target.to_string(), property_of(op), None),
    }
}

/// The property a conflict of `op` names where no value differs: its place for a create,
/// delete, move or reorder, the property it sets, none for a value set whole.
fn property_of(op: &TypedOp) -> String {
    match op {
        TypedOp::Create { .. } | TypedOp::Delete { .. } | TypedOp::Move { .. } | TypedOp::Reorder { .. } => "place".into(),
        TypedOp::SetProp { prop, .. } => format!("{prop:?}"),
        TypedOp::DeviceId { .. } => "id".into(),
        TypedOp::RenameDevice { .. } => "tag".into(),
        TypedOp::RenameSegment { .. } => "identifier".into(),
        TypedOp::ForeignKey { .. } => "object".into(),
        TypedOp::Allocate { .. } => "counter".into(),
        TypedOp::Update { .. } | TypedOp::Device { .. } | TypedOp::PartRow { .. } | TypedOp::SetField { .. } => String::new(),
    }
}

/// Replays a create of `object` at `at` (`op`).
fn replay_create(p: &mut Project, op: &TypedOp, at: Place, object: &Object) -> Outcome {
    if id_count(p, object.id()) > 0 {
        return Outcome::Already;
    }
    match put(p, op, &object.id().to_string()) {
        // A place past the end of a shorter list (objects the line's project has and this one lacks): its end.
        Outcome::Conflict(target, why, None) => {
            let end = list_len(p, at.parent, object).filter(|n| at.index > *n).map(|index| TypedOp::Create { at: Place { parent: at.parent, index }, object: object.clone() });
            Outcome::Conflict(target, why, end.and_then(|op| fitting(p, op)))
        }
        done => done,
    }
}

fn replay_op(p: &mut Project, op: &TypedOp) -> Outcome {
    match op {
        TypedOp::Create { at, object } => replay_create(p, op, *at, object),
        TypedOp::Delete { object, .. } => {
            let target = object.id().to_string();
            match find(p, object.id()) {
                None => Outcome::Already,
                // Where it is now.
                Some((at, now)) if now == *object => put(p, &TypedOp::Delete { at, object: object.clone() }, &target),
                Some((at, now)) => Outcome::Conflict(target, String::new(), Some(TypedOp::Delete { at, object: now })),
            }
        }
        TypedOp::SetProp { object, page, prop, before, after } => {
            let target = object.to_string();
            match prop.get(p, *object) {
                None => Outcome::Conflict(target, format!("{prop:?}"), None),
                Some(now) if now == *after => Outcome::Already,
                Some(now) if now == *before => put(p, op, &target),
                Some(now) => Outcome::Conflict(target, format!("{prop:?}"), Some(TypedOp::SetProp { object: *object, page: *page, prop: *prop, before: now, after: after.clone() })),
            }
        }
        TypedOp::Update { object, page, before, after } => {
            let target = object.to_string();
            let Some((_, now)) = find(p, *object) else { return Outcome::Conflict(target, String::new(), None) };
            if now == *after {
                return Outcome::Already;
            }
            if now == *before {
                return put(p, op, &target);
            }
            let update = |after| TypedOp::Update { object: *object, page: *page, before: now.clone(), after };
            match merge(before, after, &now) {
                // What the line changed, the project holds already.
                Ok(merged) if merged == now => Outcome::Already,
                Ok(merged) => merged_put(p, &update(merged), &target),
                Err((paths, ours)) => Outcome::Conflict(target, paths.join(","), ours.map(update)),
            }
        }
        TypedOp::Move { object, from, to } => {
            let target = object.to_string();
            match find(p, *object) {
                Some((at, _)) if at == *to => Outcome::Already,
                Some((at, _)) if at == *from => put(p, op, &target),
                Some((at, _)) => Outcome::Conflict(target, "place".into(), fitting(p, relocate(*object, at, *to))),
                None => Outcome::Conflict(target, "place".into(), None),
            }
        }
        TypedOp::Reorder { object, parent, from, to } => {
            let target = object.to_string();
            match find(p, *object) {
                Some((at, _)) if at.parent == *parent && at.index == *to => Outcome::Already,
                Some((at, _)) if at.parent == *parent && at.index == *from => put(p, op, &target),
                Some((at, _)) => Outcome::Conflict(target, "place".into(), fitting(p, relocate(*object, at, Place { parent: *parent, index: *to }))),
                None => Outcome::Conflict(target, "place".into(), None),
            }
        }
        TypedOp::Device { tag, before, after } => {
            let target = format!("device:{tag}");
            let now = p.devices.get(tag).cloned().map(Box::new);
            if now == *after {
                return Outcome::Already;
            }
            if now == *before {
                return put(p, op, &target);
            }
            let device = |after| TypedOp::Device { tag: tag.clone(), before: now.clone(), after };
            match (before, after, &now) {
                (Some(b), Some(a), Some(n)) => match merge(&**b, &**a, &**n) {
                    Ok(merged) if merged == **n => Outcome::Already,
                    Ok(merged) => merged_put(p, &device(Some(Box::new(merged))), &target),
                    Err((paths, ours)) => Outcome::Conflict(target, paths.join(","), ours.map(|o| device(Some(Box::new(o))))),
                },
                _ => Outcome::Conflict(target, String::new(), Some(device(after.clone()))),
            }
        }
        TypedOp::DeviceId { tag, before, after } => {
            let target = format!("device:{tag}");
            match p.names.get(tag.as_str()).copied() {
                now if now == *after => Outcome::Already,
                now if now == *before => put(p, op, &target),
                now => Outcome::Conflict(target, "id".into(), Some(TypedOp::DeviceId { tag: tag.clone(), before: now, after: *after })),
            }
        }
        TypedOp::RenameDevice { id, before, after } => {
            let target = format!("device:{before}");
            if p.names.get(after.as_str()) == Some(id) && p.names.get(before.as_str()) != Some(id) {
                return Outcome::Already;
            }
            if p.names.get(before.as_str()) == Some(id) {
                return put(p, op, &target);
            }
            Outcome::Conflict(target, "tag".into(), None)
        }
        TypedOp::PartRow { at, before, after } => {
            let target = format!("part:{at}");
            let now = p.parts.get(*at);
            match (before, after) {
                (None, Some(x)) if p.parts.contains(x) => Outcome::Already,
                (Some(b), None) if !p.parts.contains(b) => Outcome::Already,
                // Where it is now.
                (Some(b), None) if now != Some(&**b) => {
                    let at = p.parts.iter().position(|x| x == &**b).unwrap_or(*at);
                    put(p, &TypedOp::PartRow { at, before: before.clone(), after: None }, &format!("part:{at}"))
                }
                (Some(_), Some(x)) if now == Some(&**x) => Outcome::Already,
                (Some(b), Some(_)) if now != Some(&**b) => {
                    Outcome::Conflict(target, String::new(), now.map(|n| TypedOp::PartRow { at: *at, before: Some(Box::new(n.clone())), after: after.clone() }))
                }
                _ => put(p, op, &target),
            }
        }
        TypedOp::SetField { before, after } => {
            let target = format!("field:{}", after.name());
            if after.is_in(p) {
                return Outcome::Already;
            }
            if before.is_in(p) || before.name() != after.name() {
                return put(p, op, &target);
            }
            let now = std::sync::Arc::new(before.current(p));
            let set = |after| TypedOp::SetField { before: now.clone(), after: std::sync::Arc::new(after) };
            // Whole pages, device rows or parts are not merged: their ops are of their own.
            if op.is_whole_objects() {
                return Outcome::Conflict(target, String::new(), Some(set((**after).clone())));
            }
            match merge(&**before, &**after, &*now) {
                Ok(merged) if merged.same(&now) => Outcome::Already,
                Ok(merged) => merged_put(p, &set(merged), &target),
                Err((paths, ours)) => Outcome::Conflict(target, paths.join(","), ours.map(set)),
            }
        }
        TypedOp::RenameSegment { id, before, after } => {
            let target = format!("segment:{id}");
            match p.structures.segments.iter().find(|s| s.id == *id).map(|s| s.identifier.as_str()) {
                Some(now) if now == after => Outcome::Already,
                Some(now) if now == before => put(p, op, &target),
                _ => Outcome::Conflict(target, "identifier".into(), None),
            }
        }
        TypedOp::ForeignKey { system, foreign, before, after } => {
            let target = format!("foreign_key:{system}/{foreign}");
            match p.foreign_keys.object(system, foreign) {
                now if now == *after => Outcome::Already,
                now if now == *before => put(p, op, &target),
                now => Outcome::Conflict(target, "object".into(), Some(TypedOp::ForeignKey { system: system.clone(), foreign: foreign.clone(), before: now, after: *after })),
            }
        }
        TypedOp::Allocate { group, scope, value, before, after } => replay_allocate(p, op, (group, scope, value), *before, *after),
    }
}

/// [`replay_op`] of a [`TypedOp::Allocate`] of the counter `group` / `scope`.
fn replay_allocate(p: &mut Project, op: &TypedOp, (group, scope, value): (&String, &String, &String), before: Option<u64>, after: Option<u64>) -> Outcome {
    let target = format!("counter:{group}/{scope}");
    match p.numbering.counter(group, scope) {
        now if now == after => Outcome::Already,
        now if now == before => put(p, op, &target),
        // A counter never goes back: one the files moved past the line's value has given its numbers already.
        now if now >= after => Outcome::Already,
        now => merged_put(p, &TypedOp::Allocate { group: group.clone(), scope: scope.clone(), value: value.clone(), before: now, after }, &target),
    }
}

/// [`put`] of a merged op.
fn merged_put(p: &mut Project, op: &TypedOp, target: &str) -> Outcome {
    match put(p, op, target) {
        Outcome::Applied(op) => Outcome::Merged(op),
        other => other,
    }
}

/// The three-way merge of `after`, the line's value, into `now`, the project's, both
/// changed from `before`: a property (a key of the values as JSON, at any depth) that only
/// one of them changed takes that change. Where both changed the same property to different
/// values, the paths of those properties, with the value that takes the line's (none when it
/// does not read back).
pub fn merge<T: Serialize + DeserializeOwned>(before: &T, after: &T, now: &T) -> Result<T, (Vec<String>, Option<T>)> {
    let json = |v: &T| serde_json::to_value(v).ok();
    let (Some(b), Some(a), Some(n)) = (json(before), json(after), json(now)) else { return Err((vec![String::new()], None)) };
    let mut paths = Vec::new();
    let (theirs, ours) = merge_json(Some(&b), Some(&a), Some(&n), "", &mut paths);
    let read = |v: Option<Json>| v.and_then(|v| serde_json::from_value::<T>(v).ok());
    if paths.is_empty() {
        return read(theirs).ok_or_else(|| (vec![String::new()], None));
    }
    Err((paths, read(ours)))
}

/// The merged value where both changed a property, once with the project's value there and
/// once with the line's; `None`: no such key.
fn merge_json(b: Option<&Json>, a: Option<&Json>, n: Option<&Json>, path: &str, paths: &mut Vec<String>) -> (Option<Json>, Option<Json>) {
    if a == b || a == n {
        return (n.cloned(), n.cloned());
    }
    if n == b {
        return (a.cloned(), a.cloned());
    }
    if let (Some(Json::Object(b)), Some(Json::Object(a)), Some(Json::Object(n))) = (b, a, n) {
        let (mut theirs, mut ours) = (serde_json::Map::new(), serde_json::Map::new());
        let mut keys: Vec<&String> = b.keys().chain(a.keys()).chain(n.keys()).collect();
        keys.sort();
        keys.dedup();
        for key in keys {
            let (t, o) = merge_json(b.get(key), a.get(key), n.get(key), &format!("{path}/{key}"), paths);
            if let Some(t) = t {
                theirs.insert(key.clone(), t);
            }
            if let Some(o) = o {
                ours.insert(key.clone(), o);
            }
        }
        return (Some(Json::Object(theirs)), Some(Json::Object(ours)));
    }
    paths.push(path.to_string());
    (n.cloned(), a.cloned())
}

#[cfg(test)]
mod tests;
