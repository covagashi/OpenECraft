//! STEP import (ISO 10303-21, AP203 / AP214 / AP242), IGES import (5.3) and Parasolid
//! import (XT text and binary transmit files) and SolidCraft import (`.sc` designs):
//! the solids and surface models of a file, placed by its assembly structure and
//! tessellated into a part mesh in millimetres. Reading and tessellating the B-rep is
//! done by `monstertruck` (native STEP, `cadmpeg` for STEP representation maps and IGES; Parasolid
//! files are parsed by `parasolid-core`, SolidCraft designs by `openecraft-core`, and
//! converted to the `cadmpeg` model). The import settings of 3D data of the user
//! ([`ImportOptions`]: tessellation quality, unit of files that name none, bodies kept, up
//! axis) apply to every reader; the `_with` functions take them explicitly.

mod iges;
mod import;
mod parasolid;
mod solidcraft;

pub use iges::{parse_iges, parse_iges_with};
pub use import::{import_options, parse_step, parse_step_reported, parse_step_with, parse_step_without, Missing};
pub use parasolid::{parse_parasolid, parse_parasolid_with};
pub use solidcraft::{parse_solidcraft, parse_solidcraft_with};
pub use openecraft_parts::import3d::ImportOptions;
