//! The design functions of an OpenECraft project below its analysis: netlist and device index, edits, electrical sizing and protection, PLC, fluid, harnesses, panel layout and production, 3D routing, building installation; no UI
#![cfg_attr(not(test), warn(clippy::too_many_lines))]

use openecraft_base::{charset, geom, issue, parallel, raster, table, units, wallscan};
use openecraft_model::{changes, devdesc, document, engine, frame, functions, graphics, model, parts, placements, properties, representation, sections, settings, structure, symbols, symlib, text};

pub mod cabledef;
pub mod climate;
pub mod conndef;
pub mod device_boxes;
pub mod dxf_header;
pub mod electrical;
pub mod electrofluid;
pub mod fluid;
pub mod harness;
pub mod index;
pub mod installation;
pub mod interchange;
pub mod letter_codes;
pub mod lighting;
pub mod loads;
pub mod macro_boxes;
pub mod macros;
pub mod manufacturing;
pub mod netlist;
pub mod ops;
pub mod panel;
pub mod placement_ops;
pub mod plc;
pub mod plc_hw;
pub mod plugs;
pub mod potentials;
pub mod production;
pub mod protection;
pub mod references;
pub mod routing;
pub mod routing3d;
pub mod rules;
pub mod shortcircuit;
pub mod sizing;
pub mod strips;
pub mod structure_boxes;
pub mod wirenum;
