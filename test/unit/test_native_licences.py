# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Every third-party Rust crate in `native/Cargo.lock` has a licence text
in `native/licenses/` named `<crate name>.txt` (the same name as the crate,
one file per crate, copied into the install by `tools/package_native.py`).
The workspace's own crates have no `source` in the lock file and are
skipped. Pure file reading; no cargo, no Qt."""

from __future__ import annotations

import tomllib
from pathlib import Path

_ROOT = Path(__file__).resolve().parents[2]
_LOCK = _ROOT / "native" / "Cargo.lock"
_LICENSES = _ROOT / "native" / "licenses"


def _third_party_names() -> list[str]:
    data = tomllib.loads(_LOCK.read_text(encoding="utf-8"))
    names = {p["name"] for p in data.get("package", []) if "source" in p}
    return sorted(names)


def _missing() -> list[str]:
    return [n for n in _third_party_names() if not (_LICENSES / f"{n}.txt").is_file()]


def test_the_lock_file_lists_third_party_crates() -> None:
    names = _third_party_names()
    assert len(names) > 100, f"native/Cargo.lock lists only {len(names)} crates"


def test_every_third_party_crate_has_a_licence_text() -> None:
    missing = _missing()
    assert not missing, (
        f"{len(missing)} crate(s) in native/Cargo.lock have no licence text "
        f"in native/licenses/ (add <crate name>.txt for each): "
        + ", ".join(missing)
    )
