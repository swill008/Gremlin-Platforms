# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""`flowEditor.box.add` with only one of x and y is bad_args naming the missing one (13 S174).

`_boxPoint` in `qml/flow_actions.js` is run with node on stub arguments: both left out is
null, "no point" (16 S99: no point is said by leaving the point out); a given pair, a negative
one too, is [x, y], a world point; one left out is a `bad_args` failure, never a quiet -1 that
the editor would refuse as an off-chart point. Fails on the old code: there was no `_boxPoint`
and `_place` turned a missing y into -1.
"""

from __future__ import annotations

import json
import pathlib
import re
import shutil
import sys

import pytest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
import proc_tree  # pyright: ignore[reportMissingImports]  (test/)

JS = pathlib.Path(__file__).resolve().parents[2] / "qml" / "flow_actions.js"

HARNESS = """
const Menus = {Commands: {fail: (code, text) => { const e = new Error(text); e.code = code; return e }}}
%s
const out = {}
for (const [k, a] of Object.entries(%s)) {
    try { out[k] = _boxPoint(a) } catch (e) { out[k] = {code: e.code, text: e.message} }
}
console.log(JSON.stringify(out))
"""


def _run(cases: dict) -> dict:
    node = shutil.which("node")
    if node is None:
        pytest.skip("node is not installed")
    text = JS.read_text(encoding="utf-8")
    funcs = []
    for name in ("_boxPoint",):
        m = re.search(r"^function %s\(.*?^}" % name, text, re.S | re.M)
        assert m, f"{name} is missing from flow_actions.js"
        funcs.append(m.group(0))
    code = HARNESS % ("\n".join(funcs), json.dumps(cases))
    r = proc_tree.run([node, "-e", code], timeout=30)
    assert r.returncode == 0, r.stderr
    return json.loads(r.stdout)


def test_one_missing_coordinate_is_bad_args_naming_it() -> None:
    out = _run(
        {
            "none": {},
            "explicit": {"x": -1, "y": -1},
            "both": {"x": 200, "y": 50.4},
            "noY": {"x": 200},
            "noX": {"y": 50},
            "nullY": {"x": 200, "y": None},
        }
    )
    assert out["none"] is None
    assert out["explicit"] == [-1, -1]
    assert out["both"] == [200, 50]
    for k, name in (("noY", "y"), ("noX", "x"), ("nullY", "y")):
        assert out[k]["code"] == "bad_args", k
        assert out[k]["text"].startswith(name + " is missing"), k
