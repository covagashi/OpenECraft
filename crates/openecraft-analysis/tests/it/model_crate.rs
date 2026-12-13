//! Tests of `openecraft-model` that need the rest of core (the sample project, edits, the analysis).

mod block_format;
mod changes;
mod document;
mod engine;
mod engine_ctx;
mod engine_object;
mod engine_tables;
mod graphics;
mod history;
mod identity;
mod model;
mod model_device_ref;
mod model_prop_rows;
mod model_released;
mod model_structure_refs;
mod mounting;
mod names;
mod options;
mod parts;
mod properties;
mod props;
mod props_layout;
mod sections;
mod settings_scheme;
mod structure;
mod structure_segments;
mod structure_tag_fields;
mod symbols;
mod symbols_national;
mod symlib;
mod symlib_ema;
mod symlib_ema_connections;
mod text;
mod translation;
mod working_copy;

/// Makes what `prj` changed since the committed project one step of `h`: the typed ops of the change
/// (`engine::diff`), as a front end does with a change it made on a copy.
fn commit(h: &mut openecraft_core::history::History, prj: &openecraft_core::model::Project) -> bool {
    let ops = openecraft_core::engine::diff(h.committed(), prj).into_iter().map(openecraft_core::engine::Op::Typed).collect();
    h.track_ops(prj, ops, "")
}
