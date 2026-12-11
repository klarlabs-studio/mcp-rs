# Independent slice 1: JSON-RPC request-id wire codec

- Issue: #6 (replace the inherited rmcp engine with an independent implementation), plan steps 2 and 3
- Base: `d69ee56` (main)
- Status: integration candidate. The independent codec delegates the public
  wire representation; workspace and pinned Go interoperability gates pass.
- License of the new files: MIT, owned by mote-rs

## Scope

This slice covers the wire form of the JSON-RPC request id only: the
`Serialize`/`Deserialize` behaviour of `model::NumberOrString`, which is exported
as `RequestId` and wrapped by `ProgressToken`. It does not cover message
envelopes, method dispatch, `Display`, the schemars schema, the crate-internal
id-matching helpers or `ProgressToken` itself. No public type, function, feature
or dependency changes.

| File | Role | Provenance |
| --- | --- | --- |
| `crates/mote-rs-protocol/src/model/request_id_codec.rs` | Independent codec (crate-private) and its unit and equivalence tests | New, MIT |
| `crates/mote-rs-protocol/tests/fixtures/request_id.json` | Framework-owned wire fixtures | New, MIT |
| `crates/mote-rs-protocol/tests/request_id_wire.rs` | Public-API contract test at message level | New, MIT |
| `crates/mote-rs-protocol/src/model.rs` | One line: `mod request_id_codec;` | Inherited rmcp file, already marked as modified |

## Sources

The design comes from the specifications, not from the inherited code:

1. MCP 2026-07-28, Base Protocol, *Requests*
   (<https://modelcontextprotocol.io/specification/2026-07-28/basic>):
   `id: string | number`. "Requests MUST include a string or integer ID." "Unlike
   base JSON-RPC, the ID MUST NOT be `null`." Responses carry the same id as
   their request.
2. JSON-RPC 2.0, section 4 (<https://www.jsonrpc.org/specification>): the id is
   a String, Number or Null; "Numbers SHOULD NOT contain fractional parts". The
   server must echo the same value.
3. The existing public contract: `NumberOrString { Number(i64), String(Arc<str>) }`
   with `RequestId = NumberOrString`. The value domain is signed 64-bit, so an
   integer outside that range cannot be represented.

No rmcp source, tests or comments were copied. The rmcp-derived implementation
was read only to state the equivalence target below.

## Design

The inherited `Deserialize` first buffers the input into a `serde_json::Value`
and then inspects it. The independent codec is a `serde::de::Visitor` driven by
`deserialize_any`. It accepts only `visit_i64`, `visit_u64` (when the value fits
in `i64`) and `visit_str`/`visit_string`. Everything else, including floats and
unit/null, falls through to serde's default "invalid type" error. The codec does
not allocate an intermediate value, and it does not depend on `serde_json`. The
functions have the `#[serde(with = "...")]` shape, so the later swap is one
attribute or a two-line delegating impl.

Wire contract:

| Input | Result |
| --- | --- |
| JSON integer in `[i64::MIN, i64::MAX]` | `Number(n)`, encoded back as the same integer |
| Any JSON string, including `""` and digits such as `"42"` | `String(s)`, encoded back as the same string; `"42"` and `42` stay distinct |
| `null`, `1.5`, `2.0`, integer `> i64::MAX`, boolean, array, object | Rejected |

## Equivalence criteria

The inherited impls are replaced only when all of these hold:

- **E1, decode outcome.** For every fixture, both implementations agree on
  accept or reject.
- **E2, decoded value.** For every accepted fixture, both produce equal
  `NumberOrString` values (variant and contents).
- **E3, encoded bytes.** For every accepted fixture, both encode to
  byte-identical JSON, and that JSON equals the fixture text.
- **E4, buffered input.** The codec decodes correctly when serde buffers input,
  as untagged and internally tagged message enums do.
- **E5, message level.** `tests/request_id_wire.rs` passes before and after the
  swap. It covers ping requests and `resultType: "complete"` responses carrying
  every valid id, string/number distinctness, and rejection of every
  non-conforming id.
- **E6, no regressions.** The protocol-crate suite and the workspace suite pass
  unchanged after the swap, with fmt and clippy clean.

Error message text is not part of the contract, and it differs between the two
implementations. No test or consumer matches on it.

## Evidence at this commit

Run on darwin with the `client` and `server` features:

- `cargo test -p mote-rs-protocol --features client,server --lib request_id_codec`:
  4 passed (E1 to E4).
- `cargo test -p mote-rs-protocol --features client,server --test request_id_wire`:
  4 passed (E5 against the inherited implementation).
- `cargo test -p mote-rs-protocol --features client,server`: all suites passed
  (51 lib, plus the integration tests).
- `cargo fmt --all -- --check`, plus clippy (`--all-targets`) and a default-feature
  build with no new warnings.
- Mutation check: making `visit_u64` wrap instead of reject failed E1 and the
  rejection test, so the equivalence test detects a real divergence.

## Integration decision

The pre-swap baseline at c7a6dbe independently passed eight targeted tests.
Following review, the integration delegates just the public wire codec and
keeps the type, helpers, schema, and existing file-level attribution intact.

The original plan was to swap the inherited `impl Serialize/Deserialize for NumberOrString` in `model.rs`
to delegate to `request_id_codec`. Then remove the `dead_code` expectation and
re-run E5 and E6, including the root `mote-rs` workspace tests and the
interoperability reports. Only after that swap may the inherited code for this
unit be deleted. The rmcp license notice for `model.rs` stays as long as any
derived code remains in that file.

## Limitations

- The fixtures are a representative set, not exhaustive. Property-based coverage
  over arbitrary integers and strings was left out to avoid a new dev-dependency.
- Only `serde_json` is exercised. Other serde formats are out of scope because
  the protocol is JSON-only.
- In the rejection tests, "rejected" at message level means "does not decode as
  a request". Which error or fallback variant results is not pinned.
- Independent SDK cross-checks (the Go Mote reference and the official SDKs) were
  not run for this slice. The ids here are plain JSON values, which those
  harnesses already exchange in the existing interoperability reports.

Post-swap protocol suite: 62 passed, zero failed. The comparative unit test
now checks delegation only; the independent pre-swap evidence remains at
c7a6dbe. Full workspace and pinned Go interoperability are verified separately below.

Review on Dec 11: all-feature workspace regression 436 passed, zero failed;
both strict Clippy configurations, rustfmt and compatibility-shim forwarding
passed. Pinned Go interoperability at 52fa574 passed all 19 checks;
other independent SDKs and hosted platform/feature/package matrices were not
rerun in this local review. The license
notices on the remaining inherited model code are unchanged.

Reconciliation decision: concurrent session commit 6bffe64 independently
implements the same delegation and retains the inherited codec as a test-only
oracle while extending wire/error coverage. Preserve those tests and the
oracle until the separately reviewed deletion step. It has no runtime role.
This avoids the self-comparison issue in the first integration candidate.
Prior local regression and Go results apply to the previous candidate;
the reconciled revision requires its own final gates.
