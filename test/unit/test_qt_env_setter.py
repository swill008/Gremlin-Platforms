# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""One setter for variables Qt reads (13 S136, FX-OFFSCREEN 2026-12-22).

On Windows Qt reads QT_QPA_PLATFORM, QSG_*, QML_*, QV4_* and the like through the C
runtime's
copy of the environment, which Rust's `std::env::set_var` does not reach. A test copy
started
with `--test-home` showed its windows on the real screen because of it. The one owner is
`gremlin_os_win::process_env` (`_wputenv_s`, both copies). This scan fails on:

1. a `set_var(` call with a literal Qt variable name anywhere in `native/`;
2. the old Qt shim setter `env_set` coming back (two owners for one job).

Pure file reading; no Qt, no cargo."""

from __future__ import annotations

import re
from collections.abc import Iterator
from pathlib import Path

NATIVE = Path(__file__).resolve().parents[2] / "native"
QT_NAME = r'"(?:QT_|QSG_|QML_|QV4_|QTWEBENGINE|QMLSCENE_)[A-Z0-9_]*"'
SET_VAR = re.compile(r"\bset_var\(\s*" + QT_NAME)
ENV_SET = re.compile(r"\benv_set\b")


def _rust_and_cpp_files() -> Iterator[Path]:
    for pattern in ("*.rs", "*.cpp", "*.h"):
        for path in NATIVE.rglob(pattern):
            if "target" in path.relative_to(NATIVE).parts:
                continue
            yield path


def test_no_plain_set_var_of_a_qt_variable() -> None:
    """Fails on the old code: `test_home.rs` set QT_QPA_PLATFORM, the Input Tester set
    its
    style and file selectors, and its test set QT_QPA_PLATFORM, all with `set_var`."""
    found = []
    for path in _rust_and_cpp_files():
        text = path.read_text(encoding="utf-8", errors="replace")
        if SET_VAR.search(text):
            found.append(str(path.relative_to(NATIVE)))
    # The old test_home code built its pairs ("QT_QPA_PLATFORM", ..) and called
    # set_var(name, ..)
    # in a loop; the helper now carries them.
    home = (NATIVE / "crates/app/src/test_mode/test_home.rs").read_text(
        encoding="utf-8"
    )
    assert "std::env::set_var" not in home, (
        "test_home.rs sets variables with a plain set_var"
    )
    assert not found, (
        f"plain set_var of a Qt variable (use gremlin_os_win::process_env): {found}"
    )


def test_there_is_one_owner_of_the_setter() -> None:
    """Fails on the old code: the Qt shim had its own `env_set` beside the new
    helper."""
    found = [
        str(p.relative_to(NATIVE))
        for p in _rust_and_cpp_files()
        if ENV_SET.search(p.read_text(encoding="utf-8", errors="replace"))
    ]
    assert not found, f"env_set is gone (use gremlin_os_win::process_env::set): {found}"
