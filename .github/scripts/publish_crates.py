#!/usr/bin/env python3
"""Verify and publish the workspace crates to crates.io in a fixed order.

Order: mote-rs-protocol, mote-rs, then the deprecated shims
klarlabs-mcp-protocol and klarlabs-mcp. A crate whose manifest version is
already on crates.io is skipped, so the same command is safe to rerun after a
partial failure and on later 0.3.x releases, where the shims are not
republished.

  publish_crates.py verify-tag v0.3.0   tag matches the Mote crates; the shims
                                        still accept that version (or are gone)
  publish_crates.py plan                print what would be published
  publish_crates.py publish             cargo publish each pending crate in order

Credentials come from CARGO_REGISTRY_TOKEN in the environment; this script
never reads or prints them.
"""

from __future__ import annotations

import json
import pathlib
import subprocess
import sys
import tomllib
import urllib.error
import urllib.request
from dataclasses import dataclass

ROOT = pathlib.Path(__file__).resolve().parents[2]
INDEX = "https://index.crates.io"
USER_AGENT = "mote-rs-release (https://github.com/klarlabs-studio/mote-rs)"


@dataclass(frozen=True)
class Crate:
    """A workspace package and the engine it re-exports, if it is a shim."""

    name: str
    manifest: str
    forwards_to: str | None = None


ORDER = (
    Crate("mote-rs-protocol", "crates/mote-rs-protocol/Cargo.toml"),
    Crate("mote-rs", "Cargo.toml"),
    Crate("klarlabs-mcp-protocol", "crates/compat/klarlabs-mcp-protocol/Cargo.toml", "mote-rs-protocol"),
    Crate("klarlabs-mcp", "crates/compat/klarlabs-mcp/Cargo.toml", "mote-rs"),
)


def manifest(crate: Crate) -> dict | None:
    """Parse a crate's manifest, or None when the crate has left the workspace."""
    path = ROOT / crate.manifest
    return tomllib.loads(path.read_text()) if path.exists() else None


def version(crate: Crate) -> str:
    data = manifest(crate)
    if data is None:
        raise SystemExit(f"{crate.manifest} is missing")
    return data["package"]["version"]


def index_path(name: str) -> str:
    """Return the sparse-index path of a crate name."""
    name = name.lower()
    if len(name) <= 2:
        return f"{len(name)}/{name}"
    if len(name) == 3:
        return f"3/{name[0]}/{name}"
    return f"{name[:2]}/{name[2:4]}/{name}"


def published_versions(name: str) -> set[str]:
    """Return the versions crates.io lists for a crate (empty if unknown)."""
    request = urllib.request.Request(f"{INDEX}/{index_path(name)}", headers={"User-Agent": USER_AGENT})
    try:
        with urllib.request.urlopen(request, timeout=30) as response:
            lines = response.read().decode().splitlines()
    except urllib.error.HTTPError as error:
        if error.code == 404:
            return set()
        raise
    return {json.loads(line)["vers"] for line in lines if line.strip()}


def caret_accepts(requirement: str, candidate: str) -> bool:
    """Whether a Cargo caret requirement such as "0.3" accepts a version."""
    wanted = [int(part) for part in requirement.lstrip("^").split(".")]
    have = [int(part) for part in candidate.split("-")[0].split(".")]
    wanted += [0] * (3 - len(wanted))
    significant = next((index for index, part in enumerate(wanted) if part != 0), 2)
    return have[: significant + 1] == wanted[: significant + 1] and have >= wanted


def verify_tag(tag: str) -> None:
    release = tag.removeprefix("v")
    for crate in ORDER:
        data = manifest(crate)
        if crate.forwards_to is None:
            if data["package"]["version"] != release:
                raise SystemExit(f"{tag} does not match {crate.manifest}: {data['package']['version']}")
            continue
        if data is None:
            print(f"{crate.name}: frozen, not in the workspace")
            continue
        requirement = data["dependencies"][crate.forwards_to]["version"]
        if not caret_accepts(requirement, release):
            raise SystemExit(
                f"{crate.name} requires {crate.forwards_to} {requirement!r}, which excludes {release}. "
                "Freeze the shim first: remove it from main (its last tag keeps the source), "
                "see docs/adr/0001-crate-names-mote-rs.md."
            )
    print(f"{tag} matches the Mote crates; the shims forward to it")


def pending() -> list[Crate]:
    todo = []
    for crate in ORDER:
        if manifest(crate) is None:
            continue
        current = version(crate)
        if current in published_versions(crate.name):
            print(f"{crate.name} {current}: already on crates.io, skipped")
        else:
            print(f"{crate.name} {current}: to publish")
            todo.append(crate)
    return todo


def publish() -> None:
    for crate in pending():
        print(f"::group::cargo publish -p {crate.name}", flush=True)
        subprocess.run(["cargo", "publish", "--locked", "--all-features", "-p", crate.name], cwd=ROOT, check=True)
        print("::endgroup::", flush=True)


def main(argv: list[str]) -> None:
    match argv:
        case ["verify-tag", tag]:
            verify_tag(tag)
        case ["plan"]:
            pending()
        case ["publish"]:
            publish()
        case _:
            raise SystemExit(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:])
