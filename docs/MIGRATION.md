# Migrating to Mote for Rust

This guide covers moving from **`klarlabs-mcp` / `klarlabs-mcp-protocol`**
(imports `mcp_rs` / `mcp_protocol`) to **`mote-rs` / `mote-rs-protocol`**
(imports `mote_rs` / `mote_rs_protocol`).

Up to 0.2.x, Mote for Rust was published as `klarlabs-mcp`. From 0.3.0 it is
`mote-rs`. The API is identical; only the package and import names change. See
[ADR 0001](adr/0001-crate-names-mote-rs.md) for the reasoning.

| Before | After |
|---|---|
| `klarlabs-mcp`, `use mcp_rs::…` | `mote-rs`, `use mote_rs::…` |
| `klarlabs-mcp-protocol`, `use mcp_protocol::…` | `mote-rs-protocol`, `use mote_rs_protocol::…` |
| `mcp_rs::protocol`, `mcp_rs::model` | `mote_rs::protocol`, `mote_rs::model` |

---

## You do not have to migrate right away

`klarlabs-mcp` 0.3.0 and `klarlabs-mcp-protocol` 0.3.0 are **deprecated
re-export shims**: `pub use mote_rs::*;` under the name `mcp_rs`, and
`pub use mote_rs_protocol::*;` under the name `mcp_protocol`. Every feature has
the same name as before. Existing code builds unchanged:

```sh
cargo update -p klarlabs-mcp    # with "0.2" in Cargo.toml, change it to "0.3" first
```

The shims depend on `mote-rs = "0.3"` / `mote-rs-protocol = "0.3"`, so every
0.3.x patch and security fix reaches you through `cargo update`. The shims
themselves get no new API.

## Steps

1. **Change the dependency.** In `Cargo.toml`:

   ```toml
   [dependencies]
   # before (either form)
   klarlabs-mcp = "0.2"
   mcp-rs = { package = "klarlabs-mcp", version = "0.2" }

   # after
   mote-rs = "0.3"
   ```

   Keep the same `features` and `default-features` settings: the feature names
   did not change. If you use the protocol engine directly, replace
   `klarlabs-mcp-protocol` with `mote-rs-protocol = "0.3"` the same way.

2. **Rename the import.** Replace `mcp_rs` with `mote_rs` and `mcp_protocol`
   with `mote_rs_protocol`. With [ripgrep](https://github.com/BurntSushi/ripgrep),
   from a clean git checkout so that `git diff` shows every change:

   ```sh
   rg -l0 --type rust '\bmcp_(rs|protocol)\b' \
     | xargs -0 perl -pi -e 's/\bmcp_protocol\b/mote_rs_protocol/g; s/\bmcp_rs\b/mote_rs/g'
   ```

   The `\b` word boundaries leave longer identifiers alone, such as
   `my_mcp_rs_helper`. Review the diff: a local variable or module that is
   itself named `mcp_rs` is renamed too.

3. **Check:**

   ```sh
   cargo update -p mote-rs
   cargo build --all-targets
   cargo tree -i klarlabs-mcp    # should report that nothing depends on it
   ```

### Alternative: keep the import name

To depend on `mote-rs` directly without touching any source file, rename the
dependency in `Cargo.toml`:

```toml
[dependencies]
mcp_rs = { package = "mote-rs", version = "0.3" }
```

Cargo then exposes `mote-rs` as `mcp_rs`, so `use mcp_rs::…` keeps working
without the shim. This is a good first step for a large codebase. Rename the
imports later; the code then reads the same as Mote's documentation and
examples.

## Migrating part of a codebase

The shims re-export the same items; they do not wrap them. `mcp_rs::Server`
**is** `mote_rs::Server`, and `mcp_protocol::model::Tool` **is**
`mote_rs_protocol::model::Tool`. A workspace can move one crate or module at a
time, and values pass between migrated and unmigrated code without conversion.
Two crates of the same workspace may depend on `klarlabs-mcp` 0.3 and on
`mote-rs` 0.3: Cargo resolves a single `mote-rs`, and both names refer to it.

This holds only for 0.3. `klarlabs-mcp` 0.2.x is a separate copy of the code
with its own types. Moving from 0.2 to the 0.3 shim is a normal dependency
update, and it carries the 0.3.0 fixes listed in the [changelog](../CHANGELOG.md).

## What does not change

- The protocol on the wire: the client implementation name (`mcp-rs`), the
  JSON-RPC request ids, the `mcp-protocol-version` header and the gRPC service
  stay as they are. Peers, dashboards and recorded fixtures keep working.
- The API, the feature names and the minimum Rust version (1.89).

## Timeline

| Phase | When | What happens |
|---|---|---|
| 1. Forward | from 0.3.0 | `klarlabs-mcp` / `klarlabs-mcp-protocol` 0.3.0 are deprecated re-export shims. They depend on `mote-rs = "0.3"` / `mote-rs-protocol = "0.3"`, so 0.3.x patch and security fixes reach shim users without a new shim release. |
| 2. First-party migration | within about two weeks of 0.3.0 | All klarlabs-studio repositories depend on `mote-rs` directly. From then on the shims exist for outside users only. |
| 3. Freeze | at `mote-rs` 0.4.0 | No new shim release. The shims stay at 0.3.x, their README says they are frozen and lists these steps, and their source leaves `main` (the last 0.3.x tag keeps it). |

The shims and all old `klarlabs-mcp` / `klarlabs-mcp-protocol` versions are
**never yanked**. Builds that have not migrated keep resolving.
