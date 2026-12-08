#!/usr/bin/env python3
"""Keep the deprecated klarlabs-mcp shims forwarding every public item.

For each shim this script

* reads the engine crate's root public items (`pub mod`, `pub use`, `pub type`,
  `pub struct`, ...) and every `#[macro_export]` macro, with the `#[cfg(...)]`
  gates that decide whether the item exists;
* writes `tests/forwarded_items.rs` into the shim: a test that imports each of
  those items through the shim's old crate name, under the same gates, so a
  missing forward fails to compile under `--all-features`;
* checks that the shim mirrors the engine's feature table (same names, same
  default set, each feature enabling only its engine counterpart).

Usage: python3 tests/compat_forwarding.py [--check]
With --check nothing is written; stale output or a feature mismatch exits 1.
"""

from __future__ import annotations

import argparse
import pathlib
import re
import sys
import tomllib
from dataclasses import dataclass

ROOT = pathlib.Path(__file__).resolve().parent.parent


@dataclass(frozen=True)
class Shim:
    """A deprecated package that re-exports an engine crate."""

    engine_dir: pathlib.Path
    engine_package: str
    shim_dir: pathlib.Path
    shim_lib: str


SHIMS = (
    Shim(ROOT, "mote-rs", ROOT / "crates/compat/klarlabs-mcp", "mcp_rs"),
    Shim(
        ROOT / "crates/mote-rs-protocol",
        "mote-rs-protocol",
        ROOT / "crates/compat/klarlabs-mcp-protocol",
        "mcp_protocol",
    ),
)

ATTRIBUTE = re.compile(r"^\s*#\[(?P<body>.*)\]\s*$")
CFG = re.compile(r"^cfg\((?P<predicate>.*)\)$")
MOD_DECL = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+(?P<name>\w+)\s*;")
ROOT_ITEM = re.compile(
    r"^pub\s+(?:unsafe\s+)?(?:async\s+)?"
    r"(?P<kind>mod|struct|enum|trait|type|fn|const|static|union)\s+(?P<name>\w+)"
)
MACRO = re.compile(r"^\s*macro_rules!\s+(?P<name>\w+)")


def preceding_cfgs(lines: list[str], index: int) -> list[str]:
    """Return the cfg predicates in the attribute block directly above a line."""
    cfgs: list[str] = []
    cursor = index - 1
    while cursor >= 0:
        line = lines[cursor].strip()
        if line.startswith("///") or line.startswith("//"):
            cursor -= 1
            continue
        attribute = ATTRIBUTE.match(lines[cursor])
        if not attribute:
            break
        cfg = CFG.match(attribute.group("body"))
        if cfg:
            cfgs.append(cfg.group("predicate"))
        cursor -= 1
    return list(reversed(cfgs))


def module_cfgs(src: pathlib.Path, file: pathlib.Path) -> list[str]:
    """Return the cfg gates on the chain of `mod` declarations reaching a file."""
    relative = file.relative_to(src).with_suffix("")
    parts = list(relative.parts)
    if parts[-1] == "mod":
        parts.pop()
    if parts in ([], ["lib"]):
        return []
    parent_parts, name = parts[:-1], parts[-1]
    if parent_parts:
        parent = src.joinpath(*parent_parts).with_suffix(".rs")
        if not parent.exists():
            parent = src.joinpath(*parent_parts, "mod.rs")
    else:
        parent = src / "lib.rs"
    lines = parent.read_text().splitlines()
    for index, line in enumerate(lines):
        declaration = MOD_DECL.match(line)
        if declaration and declaration.group("name") == name:
            return module_cfgs(src, parent) + preceding_cfgs(lines, index)
    raise SystemExit(f"cannot find `mod {name};` in {parent.relative_to(ROOT)}")


def use_leaves(tree: str) -> list[str]:
    """Return the names a `pub use` tree binds, e.g. `a::{B, c::D as E}` -> [B, E]."""
    tree = re.sub(r"\s+", " ", tree).strip()
    depth, start, parts = 0, 0, []
    brace = tree.find("{")
    if brace == -1:
        if " as " in tree:
            return [tree.rsplit(" as ", 1)[1].strip()]
        leaf = tree.rsplit("::", 1)[-1].strip()
        if leaf == "*":
            raise SystemExit(f"glob re-export `{tree}` at a crate root cannot be checked")
        return [leaf]
    inner = tree[brace + 1 : tree.rindex("}")]
    for position, char in enumerate(inner):
        if char == "{":
            depth += 1
        elif char == "}":
            depth -= 1
        elif char == "," and depth == 0:
            parts.append(inner[start:position])
            start = position + 1
    parts.append(inner[start:])
    prefix = tree[:brace].rstrip(":").rsplit("::", 1)[-1].strip()
    leaves: list[str] = []
    for part in (p.strip() for p in parts):
        if not part:
            continue
        if part == "self":
            leaves.append(prefix)
        else:
            leaves.extend(use_leaves(part))
    return leaves


def root_items(src: pathlib.Path) -> dict[str, list[str]]:
    """Map each public crate-root name to its cfg gates."""
    lines = (src / "lib.rs").read_text().splitlines()
    items: dict[str, list[str]] = {}
    index = 0
    while index < len(lines):
        line = lines[index]
        if line.startswith("pub use "):
            statement, end = line, index
            while not statement.rstrip().endswith(";"):
                end += 1
                statement += " " + lines[end]
            tree = statement[len("pub use ") :].rstrip().rstrip(";")
            for name in use_leaves(tree):
                items.setdefault(name, preceding_cfgs(lines, index))
            index = end + 1
            continue
        item = ROOT_ITEM.match(line)
        if item:
            items.setdefault(item.group("name"), preceding_cfgs(lines, index))
        index += 1
    return items


def exported_macros(src: pathlib.Path) -> dict[str, list[str]]:
    """Map each `#[macro_export]` macro to the cfg gates that compile it."""
    macros: dict[str, list[str]] = {}
    for file in sorted(src.rglob("*.rs")):
        lines = file.read_text().splitlines()
        for index, line in enumerate(lines):
            if line.strip() != "#[macro_export]":
                continue
            cursor = index + 1
            while cursor < len(lines) and ATTRIBUTE.match(lines[cursor]):
                cursor += 1
            macro = MACRO.match(lines[cursor]) if cursor < len(lines) else None
            if not macro:
                raise SystemExit(f"{file.relative_to(ROOT)}:{index + 1}: no macro_rules! after #[macro_export]")
            gates = module_cfgs(src, file) + preceding_cfgs(lines, cursor)
            macros[macro.group("name")] = gates
    return macros


def render(shim: Shim) -> str:
    """Render the generated forwarding test for one shim."""
    src = shim.engine_dir / "src"
    items = root_items(src)
    for name, gates in exported_macros(src).items():
        items.setdefault(name, gates)
    out = [
        "// @generated by tests/compat_forwarding.py from the",
        f"// `{shim.engine_package}` crate root. Do not edit; rerun the script.",
        "//! Every public crate-root item and exported macro of",
        f"//! `{shim.engine_package}` must stay reachable as `{shim.shim_lib}::<name>`.",
        "#![allow(unused_imports)]",
        "",
        "mod forwarded {",
    ]
    for name in sorted(items):
        for gate in items[name]:
            out.append(f"    #[cfg({gate})]")
        out.append(f"    pub use {shim.shim_lib}::{name};")
    out += [
        "}",
        "",
        "#[test]",
        "fn every_engine_item_is_forwarded() {",
        f"    // Compiling this file is the check: {len(items)} items are imported above.",
        "}",
        "",
    ]
    return "\n".join(out)


def feature_problems(shim: Shim) -> list[str]:
    """Return how the shim's feature table differs from a mirror of the engine's."""
    engine = tomllib.loads((shim.engine_dir / "Cargo.toml").read_text())
    manifest = tomllib.loads((shim.shim_dir / "Cargo.toml").read_text())
    engine_features = engine.get("features", {})
    shim_features = manifest.get("features", {})
    problems = []
    dependency = manifest.get("dependencies", {}).get(shim.engine_package, {})
    if dependency.get("default-features", True):
        problems.append(f"the {shim.engine_package} dependency must set default-features = false")
    expected = {"default": [f"{shim.engine_package}/default"] if "default" in engine_features else []}
    for name in engine_features:
        if name != "default":
            expected[name] = [f"{shim.engine_package}/{name}"]
    for name in sorted(set(expected) | set(shim_features)):
        if shim_features.get(name) != expected.get(name):
            problems.append(f"feature {name!r}: expected {expected.get(name)}, found {shim_features.get(name)}")
    return problems


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--check", action="store_true", help="fail instead of writing when output is stale")
    args = parser.parse_args()
    failed = False
    for shim in SHIMS:
        target = shim.shim_dir / "tests/forwarded_items.rs"
        content = render(shim)
        current = target.read_text() if target.exists() else None
        if current != content:
            if args.check:
                print(f"{target.relative_to(ROOT)} is stale: run python3 tests/compat_forwarding.py", file=sys.stderr)
                failed = True
            else:
                target.write_text(content)
                print(f"wrote {target.relative_to(ROOT)}")
        for problem in feature_problems(shim):
            print(f"{shim.shim_dir.relative_to(ROOT)}/Cargo.toml: {problem}", file=sys.stderr)
            failed = True
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
