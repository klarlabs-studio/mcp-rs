# klarlabs-mcp-protocol (deprecated): now `mote-rs-protocol`

**This crate has been renamed to
[`mote-rs-protocol`](https://crates.io/crates/mote-rs-protocol)**, the protocol
engine of Mote: Model Context Protocol for Rust. Most applications want the
framework, [`mote-rs`](https://crates.io/crates/mote-rs).

`klarlabs-mcp-protocol` 0.3 is a thin shim: `pub use mote_rs_protocol::*;`
under the old import name `mcp_protocol`. A program written for
`klarlabs-mcp-protocol` 0.2 builds unchanged, and the types and exported macros
are the engine's own.

The shim depends on `mote-rs-protocol = "0.3"`, so 0.3.x patch and security
fixes reach you through `cargo update` without a new shim release. The shim
gets no new API, and there will be no shim for `mote-rs-protocol` 0.4: at that
point this crate is frozen at 0.3.x. It is never yanked.

## Migrate

```toml
[dependencies]
mote-rs-protocol = "0.3"
```

Then replace `mcp_protocol::` with `mote_rs_protocol::`. See
[docs/MIGRATION.md](https://github.com/klarlabs-studio/mote-rs/blob/main/docs/MIGRATION.md).
