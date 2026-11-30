#!/usr/bin/env python3
"""M17.21 — SBOM generation (CycloneDX-style JSON, no external deps).

`cargo tree` for the Rust workspace + `pnpm list` for the web app, merged
into docs/sbom/. Attached to every release per ROADMAP G10.
"""
from __future__ import annotations
import json
import pathlib
import subprocess
import sys

REPO = pathlib.Path(__file__).resolve().parent.parent
OUT = REPO / "docs" / "sbom"
OUT.mkdir(exist_ok=True)


def cargo_packages() -> list[dict]:
    try:
        tree = subprocess.run(
            ["cargo", "tree", "--prefix", "none", "--edges", "normal"],
            cwd=REPO, capture_output=True, text=True, timeout=120,
        ).stdout
    except (subprocess.SubprocessError, FileNotFoundError):
        return []
    pkgs = set()
    for line in tree.splitlines():
        # "<name> vX.Y.Z" segments after the edge annotations
        for token in line.split("->")[-1].strip().split():
            if " v" in token and token[0].isalpha():
                name, ver = token.rsplit(" v", 1)
                pkgs.add((name, ver))
    return [{"name": n, "version": v, "type": "library", "scope": "required"} for n, v in sorted(pkgs)]


def pnpm_packages() -> list[dict]:
    try:
        out = subprocess.run(
            ["pnpm", "list", "--prod", "--json", "--depth", "10"],
            cwd=REPO / "apps" / "web", capture_output=True, text=True, timeout=120,
        ).stdout
        data = json.loads(out)
    except (subprocess.SubprocessError, FileNotFoundError, json.JSONDecodeError):
        return []
    pkgs: dict[str, str] = {}
    def walk(node):
        if isinstance(node, dict):
            for name, info in node.get("dependencies", {}).items() or {}:
                if isinstance(info, dict) and info.get("version"):
                    pkgs.setdefault(name, info["version"])
                walk(info)
    for entry in (data if isinstance(data, list) else [data]):
        walk(entry)
    return [{"name": n, "version": v, "type": "library", "scope": "required"} for n, v in sorted(pkgs.items())]


def main() -> int:
    cargo = cargo_packages()
    (OUT / "sbom-cargo.json").write_text(json.dumps({
        "bomFormat": "CycloneDX", "specVersion": "1.5",
        "component": {"type": "application", "name": "rdm-studio-rust"},
        "components": cargo,
    }, indent=1))
    pnpm = pnpm_packages()
    (OUT / "sbom-pnpm.json").write_text(json.dumps({
        "bomFormat": "CycloneDX", "specVersion": "1.5",
        "component": {"type": "application", "name": "rdm-studio-web"},
        "components": pnpm,
    }, indent=1))
    print(f"SBOM: {len(cargo)} rust packages, {len(pnpm)} npm packages -> docs/sbom/")
    return 0

if __name__ == "__main__":
    sys.exit(main())
