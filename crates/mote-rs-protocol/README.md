# mote-rs-protocol

The protocol engine of **Mote: Model Context Protocol for Rust**, maintained in
[klarlabs-studio/mote-rs](https://github.com/klarlabs-studio/mote-rs).

Package: `mote-rs-protocol`. Rust import: `mote_rs_protocol`.
For application development, prefer the [`mote-rs`](https://crates.io/crates/mote-rs)
framework, which re-exports this engine as `mote_rs::protocol`.
Formerly published as `klarlabs-mcp-protocol` (import `mcp_protocol`); that
name is now a deprecated shim that re-exports this crate.

MCP 2026-07-28 discovery only. Legacy protocol negotiation is not supported.

This is an attributed source fork of rmcp 3.5.1, maintained independently;
it does not depend on rmcp or rmcp-macros. The original authors retain their
copyrights. See [provenance](UPSTREAM.md) and the exact upstream license,
including its documentation terms, in [UPSTREAM-LICENSE](UPSTREAM-LICENSE).
