//! The document state of an OpenECraft application ([`session::Session`]): the open
//! project, its undo history, the analysis (rebuilt after committed changes and
//! language changes, with the checks and reports of the plugins), the device index and
//! the saved state, the running simulation ([`simulator::Simulator`]) and the lighting
//! calculations of the rooms ([`lighting::Results`]). The jobs of the worker of a web
//! page are in [`worker`]. No UI code; the editor adds its windows, the website its
//! demos.

pub mod conflicts;
pub mod copies;
pub mod lighting;
pub mod session;
pub mod shape;
pub mod simulator;
pub mod worker;

#[cfg(test)]
mod testing;
