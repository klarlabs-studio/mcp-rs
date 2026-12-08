# klarlabs-mcp (deprecated): now `mote-rs`

**This crate has been renamed to [`mote-rs`](https://crates.io/crates/mote-rs)
(Mote: Model Context Protocol for Rust).** Write new code against `mote-rs`.

`klarlabs-mcp` 0.3 is a thin shim: `pub use mote_rs::*;` under the old import
name `mcp_rs`. A program written for `klarlabs-mcp` 0.2 builds unchanged, and
the types are the same types (`mcp_rs::Server` is `mote_rs::Server`), so you
can migrate one module at a time.

The shim depends on `mote-rs = "0.3"`, so 0.3.x patch and security fixes reach
you through `cargo update` without a new shim release. The shim gets no new
API, and there will be no shim for `mote-rs` 0.4: at that point this crate is
frozen at 0.3.x. It is never yanked.

## Migrate

```toml
[dependencies]
# before
mcp-rs = { package = "klarlabs-mcp", version = "0.2" }
# after
mote-rs = "0.3"
```

Then replace `mcp_rs::` with `mote_rs::` (`use mcp_rs::…` becomes
`use mote_rs::…`). To keep the old import name while depending on `mote-rs`
directly:

```toml
mcp_rs = { package = "mote-rs", version = "0.3" }
```

Full guide, including a safe search-and-replace command:
[docs/MIGRATION.md](https://github.com/klarlabs-studio/mote-rs/blob/main/docs/MIGRATION.md).
