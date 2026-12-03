//! HTTP functions under `/api/sdtm-project/*`.
//!
//! The per-project SDTM model tree: a project owns *versions*, a
//! version owns *domains*, a domain owns *variables*. The server
//! namespace is documented in
//! `apps/server/aegis-server/src/transport/http/sdtm_project/`.

pub mod domain;
pub mod version;
