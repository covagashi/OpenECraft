use super::*;
use crate::engine::op::Patch;
use crate::model::Project;

fn txn() -> Txn {
    let b = Project { next_id: 7, ..Project::default() };
    let mut c = b.clone();
    c.wire_colors = true;
    let ops = vec![
        Op::Rebase(Box::new(Patch::between(&Project::default(), &b).unwrap())),
        Op::Rebase(Box::new(Patch::between(&b, &c).unwrap())),
    ];
    Txn::new(ClientId(3), Origin::Mcp, "set_things", 1234, ops)
}

#[test]
fn txn_serde_round_trip_and_defaults() {
    let t = txn();
    let json = serde_json::to_string(&t).unwrap();
    assert!(json.contains("\"mcp\""));
    assert_eq!(serde_json::from_str::<Txn>(&json).unwrap(), t);
    assert_eq!(serde_json::from_str::<Txn>("{}").unwrap(), Txn::default());
}

#[test]
fn inverse_reverses_order_and_keeps_metadata() {
    let t = txn();
    let inv = t.inverse();
    assert_eq!((inv.client, inv.origin, inv.command.as_str(), inv.time_ms), (t.client, t.origin, "set_things", 1234));
    assert_eq!(inv.ops[0], t.ops[1].inverse());
    assert_eq!(inv.ops[1], t.ops[0].inverse());
    assert_eq!(inv.inverse(), t);
}

#[test]
fn a_transaction_tells_whether_it_changed_library_items() {
    use crate::engine::{diff, TypedOp};
    let base = Project::default();
    let changes = |edit: fn(&mut Project)| {
        let mut next = base.clone();
        edit(&mut next);
        let ops: Vec<TypedOp> = diff(&base, &next);
        assert!(!ops.is_empty());
        Txn::new(ClientId(1), Origin::Editor, "edit", 0, ops.into_iter().map(Op::Typed).collect()).changes_library()
    };
    assert!(changes(|p| p.symbols.push(Default::default())));
    assert!(changes(|p| p.parts.push(Default::default())));
    assert!(changes(|p| p.layout.macros.push(Default::default())));
    assert!(changes(|p| p.marking.schemes.push(Default::default())));
    assert!(changes(|p| p.page_types.push(Default::default())));
    // The fields beside the library, also those of the records its items are in.
    assert!(!changes(|p| p.wire_colors = !p.wire_colors));
    assert!(!changes(|p| p.info.name.push('x')));
    assert!(!Txn::new(ClientId(1), Origin::Editor, "open", 0, vec![Op::ReplaceProject]).changes_library());
}
