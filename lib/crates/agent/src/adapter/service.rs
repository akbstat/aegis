//! Adapters that bridge another workspace crate's port into this
//! crate's own domain port.

pub mod project;

pub use project::ProjectLookupImpl;
