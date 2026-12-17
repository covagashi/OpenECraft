//! A transaction: a group of operations, the unit of undo.

use serde::{Deserialize, Serialize};

use super::object::TypedOp;
use super::op::{FieldValue, Op};

/// Who works on the project; every client has its own undo and redo stacks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ClientId(pub u64);

/// The front end a transaction came from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    #[default]
    Editor,
    Cli,
    Mcp,
    Plugin,
    Import,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Txn {
    pub client: ClientId,
    pub origin: Origin,
    /// Name of the command that made it (empty for direct edits).
    pub command: String,
    /// Supplied by the caller: the core has no clock on wasm.
    pub time_ms: u64,
    pub ops: Vec<Op>,
}

impl Txn {
    pub fn new(client: ClientId, origin: Origin, command: &str, time_ms: u64, ops: Vec<Op>) -> Txn {
        Txn { client, origin, command: command.to_string(), time_ms, ops }
    }

    /// Takes this transaction back: the inverse ops in reverse order.
    pub fn inverse(&self) -> Txn {
        Txn { ops: self.ops.iter().rev().map(Op::inverse).collect(), ..self.clone() }
    }

    /// Whether it changed items of the library (`Project::library_keys`), as far as the fields
    /// it set tell; a project replaced as a whole is no change of them.
    pub fn changes_library(&self) -> bool {
        self.ops.iter().any(|op| match op {
            Op::Rebase(patch) => patch.changes.iter().any(|c| library_differs(&c.before, &c.after)),
            Op::ReplaceProject => false,
            Op::Typed(TypedOp::PartRow { .. }) => true,
            Op::Typed(TypedOp::SetField { before, after }) => library_differs(before, after),
            Op::Typed(_) => false,
        })
    }
}

/// Whether two values of a field differ in library items: of a field that holds other things
/// too only those are compared.
fn library_differs(before: &FieldValue, after: &FieldValue) -> bool {
    match (before, after) {
        (FieldValue::layout(a), FieldValue::layout(b)) => a.macros != b.macros,
        (FieldValue::electrical(a), FieldValue::electrical(b)) => a.rule_sets != b.rule_sets,
        (FieldValue::languages(a), FieldValue::languages(b)) => a.dictionary != b.dictionary,
        (FieldValue::marking(a), FieldValue::marking(b)) => a.schemes != b.schemes,
        _ => matches!(after.name(), "parts" | "symbols" | "forms" | "property_db" | "page_templates" | "layers" | "plot_table" | "page_types"),
    }
}

#[cfg(test)]
mod tests;
