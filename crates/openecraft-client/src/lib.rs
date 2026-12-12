//! Requests to the parts server (`openecraft-parts-server`), the project server
//! (`openecraft-project-server`) and Autodesk Vault ([`vault`]) and the decoding of
//! their answers. Shared by the background clients of the applications and the
//! blocking clients of the command line; only sending the request differs.
//! [`eplan`] wraps the API of the EPLAN Data Portal so that it can be read like a
//! parts server ([`Connection`]). [`update`] looks for new releases of OpenECraft on
//! GitHub. [`places`] names the folders of the user (data, project templates),
//! [`workspaces`] reads and writes the files of saved workspaces.
//! [`access`] signs in to a parts server behind Cloudflare Access (managed OAuth).

pub mod access;
pub mod assistant_keys;
mod connection;
pub mod credentials;
pub mod project_credentials;
pub mod eplan;
pub mod places;
pub mod workspaces;
mod endpoint;
mod projects;
mod send;
pub mod update;
pub mod vault;

pub use connection::{Call, Connection, Decoder, PortalKind};
pub use ehttp;
pub use endpoint::{check, decode, decode_found, origin, same_origin, text, Endpoint};
pub(crate) use endpoint::reason;
pub use eplan::EplanEndpoint;
pub use projects::{decode_failure, ProjectEndpoint};
pub use send::{fetch, prepared, set_prepare};
