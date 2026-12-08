//! **Deprecated: `klarlabs-mcp-protocol` is now
//! [`mote-rs-protocol`](https://crates.io/crates/mote-rs-protocol)**, the
//! protocol engine of Mote: Model Context Protocol for Rust.
//!
//! This crate re-exports `mote_rs_protocol` under its old import name
//! `mcp_protocol`, so code written against `klarlabs-mcp-protocol` 0.2 keeps
//! compiling unchanged. The types and exported macros are the engine's own.
//!
//! It depends on `mote-rs-protocol = "0.3"`: 0.3.x fixes reach you without a
//! new release of this crate. It gets no new API and will not follow
//! `mote-rs-protocol` 0.4. Migrate by depending on `mote-rs-protocol = "0.3"`
//! and replacing `mcp_protocol::` with `mote_rs_protocol::`. See
//! <https://github.com/klarlabs-studio/mote-rs/blob/main/docs/MIGRATION.md>.
#![forbid(unsafe_code)]

pub use mote_rs_protocol::*;
