# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Collect the licence texts of the third-party Rust crates in native/Cargo.lock.

For each crate with a `source` in the lock file, reads its folder in the local
cargo registry cache and copies the top-level LICENSE*, LICENCE*, COPYING*,
UNLICENSE* and NOTICE* files into native/licenses/<crate name>.txt. Several
files go into one text, each under a header line naming the file. Texts that
already exist are never overwritten.

A crate with no such file is handled from its Cargo.toml `license` field: if
every licence it names already has a standard text in native/licenses/ (found
by a known phrase), that text is reused and the expression is written at the
top. Otherwise the crate is listed as missing.

A crate whose Cargo.toml says `MPL-2.0` and that has no licence file gets a
header (crate name, version, the licence) and the official text copied from
native/licenses/_texts/MPL-2.0.txt (fetched once from mozilla.org).

Crate folders are untrusted: only text files are read, and nothing in them is
run. Run with `python -I`.

Usage: python -I tools/collect_licences.py [--cache DIR]
"""

from __future__ import annotations

import argparse
import re
import sys
import tomllib
from pathlib import Path

_ROOT = Path(__file__).resolve().parents[1]
_LOCK = _ROOT / "native" / "Cargo.lock"
_OUT = _ROOT / "native" / "licenses"
_MPL_TEXT = _OUT / "_texts" / "MPL-2.0.txt"
_DEFAULT_CACHE = Path.home() / ".cargo" / "registry" / "src" / "index.crates.io-1949cf8c6b5b557f"
_LICENCE_FILE = re.compile(r"^(LICEN[CS]E|COPYING|UNLICEN[CS]E|NOTICE)", re.IGNORECASE)
_MAX_BYTES = 2_000_000

# A phrase that only the standard text of each licence contains.
_STANDARD_PHRASES: dict[str, tuple[str, ...]] = {
    "MIT": ("Permission is hereby granted, free of charge",),
    "Apache-2.0": ("Apache License", "Version 2.0, January 2004"),
    "BSD-3-Clause": ("Redistribution and use in source and binary forms", "Neither the name"),
    "ISC": ("Permission to use, copy, modify, and/or distribute this software for any",),
    "Unlicense": ("This is free and unencumbered software released into the public domain",),
}
_EXPRESSION_WORDS = {"OR", "AND", "WITH"}


def _lock_crates() -> dict[str, list[str]]:
    """Map crate name to its versions, third-party crates only."""
    data = tomllib.loads(_LOCK.read_text(encoding="utf-8"))
    crates: dict[str, list[str]] = {}
    for pkg in data.get("package", []):
        if "source" in pkg:
            crates.setdefault(pkg["name"], []).append(pkg["version"])
    return {name: sorted(set(v)) for name, v in sorted(crates.items())}


def _licence_files(folder: Path) -> list[Path]:
    """Top-level licence-like files of one crate folder, sorted by name."""
    if not folder.is_dir():
        return []
    found = [p for p in folder.iterdir() if p.is_file() and _LICENCE_FILE.match(p.name)]
    return sorted(found, key=lambda p: p.name.upper())


def _bundle(files: list[Path]) -> str:
    """One text from several files, each under a header line."""
    if len(files) == 1:
        return _read(files[0])
    parts = [f"===== {p.name} =====\n\n{_read(p)}" for p in files]
    return "\n\n".join(parts)


def _read(path: Path) -> str:
    return path.read_text(encoding="utf-8", errors="replace")


def _standard_texts() -> dict[str, str]:
    """Licence id to text, from the texts already in native/licenses/."""
    found: dict[str, str] = {}
    if not _OUT.is_dir():
        return found
    for path in sorted(_OUT.glob("*.txt")):
        if path.stat().st_size > _MAX_BYTES:
            continue
        text = _read(path)
        for licence, phrases in _STANDARD_PHRASES.items():
            if licence not in found and all(p in text for p in phrases):
                found[licence] = text
    return found


def _expression_ids(expression: str) -> list[str]:
    tokens = re.split(r"[\s()/]+", expression)
    return [t for t in tokens if t and t not in _EXPRESSION_WORDS]


def _write_mpl(name: str, version: str) -> str | None:
    """Write an MPL-2.0 crate's text: a header, then the official MPL-2.0 text."""
    if not _MPL_TEXT.is_file():
        return f"MPL-2.0 text missing ({_MPL_TEXT.relative_to(_ROOT).as_posix()})"
    header = (
        f"Crate: {name} {version}\n"
        "Licence: MPL-2.0 (from Cargo.toml); text from mozilla.org\n\n"
    )
    text = header + _read(_MPL_TEXT)
    (_OUT / f"{name}.txt").write_text(text, encoding="utf-8", newline="\n")
    return None


def _reuse(
    name: str, version: str, folder: Path, standard: dict[str, str]
) -> str | None:
    """Write a text from the standard licence copies, if they cover the crate."""
    manifest = folder / "Cargo.toml"
    if not manifest.is_file():
        return "no Cargo.toml and no licence file"
    expression = tomllib.loads(_read(manifest)).get("package", {}).get("license")
    if not expression:
        return "no licence file and no license field in Cargo.toml"
    if expression == "MPL-2.0":
        return _write_mpl(name, version)
    ids = _expression_ids(expression)
    absent = [i for i in ids if i not in standard]
    if not ids or absent:
        return f"licence '{expression}' has no standard text in native/licenses/ ({', '.join(absent) or 'none named'})"
    body = [f"License expression (from Cargo.toml): {expression}"]
    for licence in ids:
        body.append(f"===== {licence} standard text =====\n\n{standard[licence]}")
    (_OUT / f"{name}.txt").write_text("\n\n".join(body), encoding="utf-8", newline="\n")
    return None


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--cache", type=Path, default=_DEFAULT_CACHE)
    args = parser.parse_args()
    _OUT.mkdir(parents=True, exist_ok=True)
    standard = _standard_texts()
    copied = reused = kept = 0
    missing: list[str] = []
    for name, versions in _lock_crates().items():
        target = _OUT / f"{name}.txt"
        if target.exists():
            kept += 1
            continue
        done = False
        for version in versions:
            folder = args.cache / f"{name}-{version}"
            files = [p for p in _licence_files(folder) if p.stat().st_size <= _MAX_BYTES]
            if files:
                target.write_text(_bundle(files), encoding="utf-8", newline="\n")
                print(f"copied {name} {version}: {', '.join(p.name for p in files)}")
                copied += 1
                done = True
                break
        if done:
            continue
        folder = args.cache / f"{name}-{versions[-1]}"
        reason = _reuse(name, versions[-1], folder, standard)
        if reason is None:
            print(f"reused standard text for {name} {versions[-1]}")
            reused += 1
        else:
            print(f"missing {name} {', '.join(versions)}: {reason}")
            missing.append(name)
    print(f"done: copied {copied}, reused {reused}, already there {kept}, still missing {len(missing)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
