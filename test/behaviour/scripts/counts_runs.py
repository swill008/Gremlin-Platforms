# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""User script of test_scripts.py: raises while `fail.flag` is beside it, otherwise
adds one "x" to `runs.txt` each time its top-level code runs (the test counts them)."""

import pathlib

from gremlin import user_script

_here = pathlib.Path(__file__)
if _here.with_name("fail.flag").exists():
    raise RuntimeError("fails while the flag is there")
with _here.with_name("runs.txt").open("a", encoding="utf-8") as _runs:
    _runs.write("x")


@user_script.periodic(5.0)
def tick() -> None:
    """Does nothing; the script only counts its runs."""
