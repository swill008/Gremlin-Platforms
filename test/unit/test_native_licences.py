# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Every third-party Rust crate compiled into the Windows program has a licence
text in `native/licenses/` named `<crate name>.txt` (the same name as the crate,
one file per crate, copied into the install by `tools/package_native.py`).

The crate set is the dependency graph for the Windows target, read from
`cargo metadata --offline --filter-platform x86_64-pc-windows-msvc` (no compile,
no download). Crates that only other platforms or only build tools use are not
checked. The workspace's own crates have no `source` and are skipped. Skipped
when cargo is not on PATH."""

from __future__ import annotations

import json
import shutil
from pathlib import Path

import proc_tree  # pyright: ignore[reportMissingImports]  (test/)
import pytest

_ROOT = Path(__file__).resolve().parents[2]
_NATIVE = _ROOT / "native"
_LICENSES = _NATIVE / "licenses"
_WINDOWS_TARGET = "x86_64-pc-windows-msvc"


def _windows_crates() -> list[str]:
    cargo = shutil.which("cargo")
    if cargo is None:
        pytest.skip("cargo is not on PATH; cannot read the Windows dependency graph")
    proc = proc_tree.run(
        [
            cargo,
            "metadata",
            "--format-version",
            "1",
            "--offline",
            "--filter-platform",
            _WINDOWS_TARGET,
            "--manifest-path",
            str(_NATIVE / "Cargo.toml"),
        ],
        timeout=300,
        text=True,
    )
    assert proc.returncode == 0, f"cargo metadata failed: {proc.stderr.strip()}"
    data = json.loads(proc.stdout)
    by_id = {p["id"]: p for p in data["packages"]}
    reached = {node["id"] for node in data["resolve"]["nodes"]}
    return sorted({by_id[i]["name"] for i in reached if by_id[i].get("source")})


def _missing() -> list[str]:
    return [n for n in _windows_crates() if not (_LICENSES / f"{n}.txt").is_file()]


def test_the_windows_graph_lists_third_party_crates() -> None:
    names = _windows_crates()
    assert len(names) > 100, f"the Windows graph lists only {len(names)} crates"


def test_every_windows_crate_has_a_licence_text() -> None:
    missing = _missing()
    assert not missing, (
        f"{len(missing)} crate(s) in the Windows dependency graph have no licence text "
        f"in native/licenses/ (add <crate name>.txt for each): "
        + ", ".join(missing)
    )
