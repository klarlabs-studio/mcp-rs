//! **Deprecated: `klarlabs-mcp` is now [`mote-rs`](https://crates.io/crates/mote-rs)**
//! (Mote: Model Context Protocol for Rust).
//!
//! This crate re-exports `mote_rs` under its old import name `mcp_rs`, so code
//! written against `klarlabs-mcp` 0.2 keeps compiling unchanged. The types are
//! the same types: `mcp_rs::Server` *is* `mote_rs::Server`, so a program can
//! migrate one module at a time.
//!
//! It depends on `mote-rs = "0.3"`: 0.3.x fixes reach you without a new
//! release of this crate. It gets no new API and will not follow `mote-rs`
//! 0.4. Migrate by changing the dependency and the import name:
//!
//! ```toml
//! [dependencies]
//! mote-rs = "0.3"
//! ```
//!
//! and `use mcp_rs::` becomes `use mote_rs::`. See
//! <https://github.com/klarlabs-studio/mote-rs/blob/main/docs/MIGRATION.md>.
#![forbid(unsafe_code)]

pub use mote_rs::*;
