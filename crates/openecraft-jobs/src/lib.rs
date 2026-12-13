//! Jobs of OpenECraft (roadmap 2.5): see [`engine`]; jobs that run elsewhere, such as the
//! worker of a web page (roadmap 1.6): see [`remote`].

pub mod engine;
pub mod remote;
pub use engine::*;
