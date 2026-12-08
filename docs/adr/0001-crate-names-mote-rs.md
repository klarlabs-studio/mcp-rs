# ADR 0001: Publish as mote-rs and keep klarlabs-mcp as deprecated re-export shims

- Status: Accepted (owner decisions, 2026-12-08)
- Deciders: repository owner
- Supersedes: the package names `klarlabs-mcp` / `klarlabs-mcp-protocol` and the
  import names `mcp_rs` / `mcp_protocol` as the home of the code
- Counterpart: Mote for Go,
  [ADR 0001: module path go.klarlabs.de/mote](https://github.com/klarlabs-studio/mote/blob/main/docs/adr/0001-module-path-mote.md)

## Context

The Go library this framework mirrors was renamed **Mote** ("Mote: Model Context
Protocol for Go") and moved to `go.klarlabs.de/mote`. It moved because several
MCP libraries share the name `mcp`, and coding agents and documentation indexes
mix them up. The Rust crates have the same problem: `klarlabs-mcp` imports as
`mcp_rs`, which reads like any other "MCP for Rust", and its protocol engine is a
source fork of the official SDK `rmcp`, which makes the confusion worse.

The Rust project takes the same name, "Mote: Model Context Protocol for Rust".
`klarlabs-mcp` 0.2.0 and `klarlabs-mcp-protocol` 0.2.0 are on crates.io and have
users, so those names must keep working.

Relevant crates.io and Cargo rules:

1. Crate names are global and first-come. `mote` belongs to an unrelated
   project (tiziano88/mote-rs, 0.1.x). Hyphens and underscores are equivalent.
2. A package's import name is its `[lib] name`, by default the package name
   with `-` replaced by `_`.
3. A dependency can be imported under another name:
   `mcp_rs = { package = "mote-rs", version = "0.3" }`.
4. A glob re-export, `pub use other::*;`, re-exports every public item of the
   other crate's root, including its `#[macro_export]` macros, as the *same*
   items. No new types are created.
5. A caret requirement `"0.3"` accepts every 0.3.x release and nothing from 0.4.
6. Published versions are immutable. Yanking hides a version from new lockfiles
   but breaks nothing that already resolved it.

## Decision

### 1. The code is published as `mote-rs` and `mote-rs-protocol`, starting at 0.3.0

| Before | After |
|---|---|
| `klarlabs-mcp`, import `mcp_rs` | `mote-rs`, import `mote_rs` |
| `klarlabs-mcp-protocol`, import `mcp_protocol` | `mote-rs-protocol`, import `mote_rs_protocol` |

- `mote-rs` because `mote` is taken; the `-rs` suffix also matches the
  repository name, `klarlabs-studio/mote-rs`.
- **0.3.0, not 0.1.0 and not 1.0.0.** The API is exactly `klarlabs-mcp` 0.2.x's
  plus the fixes that followed 0.2.0, so the version continues the existing
  line: "mote-rs 0.3.0 = klarlabs-mcp 0.2 + fixes + new names". Starting at
  0.1.0 would suggest a new, less mature project; 1.0.0 would make a stability
  promise the project has not made.
- Wire behaviour is unchanged: the client implementation name (`mcp-rs`), the
  JSON-RPC request ids, the gRPC service and the `mcp-protocol-version` header
  stay as they are. A rename must not change what peers, dashboards or
  conformance fixtures see. Renaming wire identifiers would be a separate,
  announced change.

### 2. `klarlabs-mcp` and `klarlabs-mcp-protocol` 0.3.0 become deprecated re-export shims

Both live in this workspace under `crates/compat/`:

- `klarlabs-mcp` 0.3.0: `[lib] name = "mcp_rs"`, body `pub use mote_rs::*;`,
  dependency `mote-rs = "0.3"` with `default-features = false`, and every
  `mote-rs` feature forwarded under the same name (`default` included).
- `klarlabs-mcp-protocol` 0.3.0: `[lib] name = "mcp_protocol"`, body
  `pub use mote_rs_protocol::*;`, dependency `mote-rs-protocol = "0.3"`, every
  feature forwarded.

Because of rule 4, `mcp_rs::Server` **is** `mote_rs::Server`. A program can
migrate one module at a time and pass values between migrated and unmigrated
code without conversions.

Deprecation is stated in the crate descriptions, READMEs and crate docs, not
with `#[deprecated]` on items. As in the Go move, an attribute would make every
use a warning, and consumers who build with `-D warnings` would break on a
routine `cargo update`. That would contradict "existing code keeps compiling".

Guards, all run in CI:

- **Old-API program:** `crates/compat/*/tests/v0_2_program.rs` are written the
  way a 0.2 user wrote them (only `mcp_rs::` / `mcp_protocol::`): they build a
  server with a typed tool and middleware, serve it, and discover and call it
  over an in-memory connection. A second test passes values between `mcp_rs`
  and `mote_rs` code.
- **API coverage:** `tests/compat_forwarding.py` reads every public root item
  and exported macro of each engine crate, with its `cfg` gates. It generates
  `crates/compat/*/tests/forwarded_items.rs`, which imports each one by the old
  name, and checks that each shim's feature table mirrors the engine's.
  `--check` (in the `quality` job) fails when either is stale, and the test
  job compiles the generated files with `--all-features`.
- **Packaging:** `cargo package --workspace` builds all four packages as
  published, and the release order is fixed in
  `.github/scripts/publish_crates.py`: `mote-rs-protocol`, `mote-rs`,
  `klarlabs-mcp-protocol`, `klarlabs-mcp`.

### 3. Shim lifecycle

**Phase 1: forward (from 0.3.0).** The shims are released once, at 0.3.0.
Because they require `mote-rs = "0.3"` / `mote-rs-protocol = "0.3"`, every
0.3.x patch and security fix reaches shim users through `cargo update`, with no
new shim release. The release script skips the shims once 0.3.0 is on
crates.io. They get no new API of their own; new API appears in `mote-rs` and
is visible through the glob re-export as long as 0.3.x lasts.

**Phase 2: first-party migration (about two weeks from 0.3.0).** Every
klarlabs-studio repository moves to `mote-rs` directly. The shims exist for
outside users only; no first-party code depends on them after this phase.

**Phase 3: freeze (at mote-rs 0.4.0).** There is no 0.4 shim. The shim crates
stay at 0.3.x, and their README states that they are frozen, with the migration
steps. Their source leaves `main` in the 0.4 release preparation; the last
0.3.x tag keeps it. `publish_crates.py verify-tag` refuses a 0.4 tag while a
shim still requires `"0.3"`, so the freeze cannot be skipped by accident.

**Never yank** the shims or any old `klarlabs-mcp` / `klarlabs-mcp-protocol`
version. Yanking would break fresh resolution for users who have not migrated
and would gain nothing, since old versions stay downloadable anyway.

## Consequences

- **Existing code builds unchanged** after `cargo update -p klarlabs-mcp`
  (or with `klarlabs-mcp = "0.3"`). It now also depends on `mote-rs`.
- **Mixed code works,** because the shim re-exports the same items.
- **Two names on crates.io for one codebase during 0.3.x.** crates.io search,
  docs.rs and the shim READMEs all point to `mote-rs`.
- **docs.rs shows the full API under the shim names,** because rustdoc inlines
  glob re-exports. The crate-level docs open with the deprecation note.
- **Releases publish four crates the first time and two afterwards.** Partial
  failures are recoverable by rerunning: published crates are skipped.
- **The repository is renamed** from `klarlabs-studio/mcp-rs` to
  `klarlabs-studio/mote-rs`. GitHub redirects the old URL, and the 0.2.x
  manifests' repository links keep working.

## Alternatives considered

- **Keep `klarlabs-mcp` and only rebrand.** The import name `mcp_rs` is exactly
  what agents and indexes confuse. Rejected by the owner, as in the Go move.
- **`mote` or `mote_rs` as the package name.** `mote` is taken; `mote_rs`
  is equivalent to `mote-rs` on crates.io and contradicts Rust naming
  conventions for packages.
- **Start the new crates at 0.1.0 or 1.0.0.** See decision 1.
- **Shims with explicit item lists** instead of a glob. They need a regeneration
  step for every new item and would drift from the engine between releases. The
  glob forwards everything by construction; the coverage guard covers the
  remaining risk (a name collision shadowing an item, or a change to the glob).
- **Publish a new shim for every 0.3.x release.** It is unnecessary because of
  rule 5, and it adds two uploads per release that can fail.
- **Yank the old versions to push users over.** It breaks builds that have not
  migrated and does nothing for builds that have already resolved them.
