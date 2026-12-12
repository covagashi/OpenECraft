//! Device tools: assign parts, also from the parts server.

use super::{edit_copy, Args, Tool};
use crate::session::Session;
use openecraft_api::builtin::devices;
use openecraft_api::output::ASSIGN_PART;
use serde_json::Value;

pub static TOOLS: &[Tool] = &[Tool { name: ASSIGN_PART.name, help: ASSIGN_PART.help, params: ASSIGN_PART.params, needs_project: true, run: assign_part }];

/// The part of the project or the built-in catalog, else of the parts server; the
/// assignment is shared with the editor (`openecraft_api::builtin::devices`).
fn assign_part(s: &mut Session, a: &Args) -> Result<Value, String> {
    let number = a.req("number");
    let prj = s.project()?;
    devices::check_tag(prj, a.req("tag"))?;
    let part = match devices::find_part(prj, number) {
        Some(p) => p,
        None => match s.server.get(number) {
            Ok(Some(p)) => p,
            found => return Err(devices::unknown_part(s.project().ok(), number, found.err())),
        },
    };
    edit_copy(s, "assign_part", |prj| devices::assign_part(prj, part, a))
}

#[cfg(test)]
mod tests;
