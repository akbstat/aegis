//! The desktop's agent module: the one place the desktop orchestrates
//! rather than proxies.
//!
//! Everything else in the desktop's Rust side is a shim over the
//! server's http layer. This module is the exception, and ADR 0010
//! records why: the desktop calls the model itself, so the api key
//! travels from the server to the client process and the provider's
//! message list is the desktop's business.
//!
//! The module holds:
//!
//! - [`view`] — the agent's view: the summary that stands in for a
//!   prefix of the branch, and the turns after the cut.
//! - [`history`] — the model history: the agent's view as the
//!   provider's message list.
//! - [`tools`] — the general tool wrapper, and the tools the agent
//!   ships with.
//! - [`turn`] — the turn itself: persisting the user's turn, running
//!   the model, and persisting the reply.
//! - [`custom_agent`] — the custom agent a turn runs under.
//! - [`running`] — the registry of the turns that are running: what
//!   they have said, who is watching, and how to stop one.

pub mod custom_agent;
pub mod history;
pub mod mission;
pub mod running;
pub mod tools;
pub mod turn;
pub mod view;
