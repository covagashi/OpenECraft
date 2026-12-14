//! Foundation modules of the OpenECraft project model: geometry, XML, ZIP, XLSX,
//! parameters, tables, issues, formulas, fonts, QR codes, units, UUIDs, raster images, item numbers, the keys
//! of a manual order (`sort_key`) and the file system layer of the stores (`fsys`).
//! They depend on nothing else of the model; `openecraft-core` re-exports them, so
//! their paths stay `openecraft_core::<module>`. Contains no UI code.
#![cfg_attr(not(test), warn(clippy::too_many_lines))]

pub mod charset;
pub mod error_kind;
pub mod format_lang;
pub mod formula;
pub mod fsys;
pub mod geom;
pub mod issue;
pub mod item_number;
pub mod keywords;
pub mod parallel;
pub mod params;
pub mod phases;
pub mod qr;
pub mod raster;
pub mod sexpr;
pub mod sort_key;
pub mod table;
pub mod ttf;
pub mod units;
pub mod uuid;
pub mod wallscan;
pub mod xlsx;
pub mod xml;
pub mod zip;
