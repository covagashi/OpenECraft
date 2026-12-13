//! Exchange with KiCad: netlists, boards as devices and symbol libraries, read from and written for the project of openecraft-core.

use openecraft_core::{analysis, device_boxes, draw, frame, geom, model, netlist, ops, parts, sexpr, symbols, symlib};
#[cfg(test)]
use openecraft_core::{issue, sample, strips};

pub mod kicad;
