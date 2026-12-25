# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""View › Show Only a Mode has one owner of who is faint, read from the QML source
(D-16-MODE-DIM; the user, 2026-12-24: "lets add them all", "approved as
recommended", question 24 a).

Rust decides which items are faint (`chart::build_with` writes `"dim": true` on the
chart entries); the QML only draws them faint and gives them no hits. So among the
Binding Flow Editor's QML and JS files only `qml/flow_cull.js` reads chart_json's
`dim` (`dimOf()`: it copies it onto the made items and `hitAt()` skips them), and
only `qml/FlowItems.qml` draws it, each item through `flow_world.js` `opacityOf()`,
whose `DIM_OPACITY` is the one number. A guard, not a proof test: it stops a second
rule from growing in another file (a QML file working out a mode of its own, or its
own opacity number). The behaviour is tested in
test/qml/gremlin_style/tst_flow_mode_dim.qml.
"""

from __future__ import annotations

import pathlib
import re

QML = pathlib.Path(__file__).resolve().parents[2] / "qml"
WORLD = "flow_world.js"
ITEMS = "FlowItems.qml"


def _code(text: str) -> str:
    return "\n".join(line.split("//")[0] for line in text.splitlines())


def _flow_files() -> list[pathlib.Path]:
    return sorted([*QML.glob("Flow*.qml"), *QML.glob("flow_*.js")])


def test_only_flow_cull_reads_dim_and_only_flow_items_draws_it() -> None:
    readers: dict[str, int] = {}
    for path in _flow_files():
        found = re.findall(r"\.dim\b", _code(path.read_text(encoding="utf-8")))
        if found:
            readers[path.name] = len(found)
    assert set(readers) == {"flow_cull.js", ITEMS}, readers
    cull = _code((QML / "flow_cull.js").read_text(encoding="utf-8"))
    # Its one reading of the entry; every other line goes through dimOf().
    reads = re.findall(r"\w+\.dim\b(?!\s*=)", cull)
    assert reads == ["entry.dim"], reads
    assert "_hitAt(_normal(made)" in cull, "hitAt() skips the faint items"
    items = _code((QML / ITEMS).read_text(encoding="utf-8"))
    lines = [ln.strip() for ln in items.splitlines() if ".dim" in ln]
    drawn = "opacity: World.opacityOf(modelData.dim)"
    assert lines and all(ln == drawn for ln in lines), lines


def test_dim_opacity_is_one_number_in_flow_world() -> None:
    for path in _flow_files():
        code = _code(path.read_text(encoding="utf-8"))
        named = re.findall(r"\bvar DIM_OPACITY\b", code)
        assert len(named) == (1 if path.name == WORLD else 0), path.name
        if path.name == WORLD:
            continue
        assert "DIM_OPACITY" not in code, f"{path.name}: use World.opacityOf()"
        if path.name != ITEMS:
            assert "opacityOf(" not in code, f"{path.name}: only {ITEMS} draws it"
