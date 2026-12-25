# SPDX-License-Identifier: GPL-3.0-only
"""The Binding Flow Editor's Options › Text Size (G10; the user: "lets use what ever font size it
is now as default, then smaller and lower font sizes that are approprate", questions 71, 72 a).

Rust's `flow_editor_window/text_sizes.rs` (the sizes the box heights count with) and the QML's
`flow_text.js` (the menu's rows and the drawing) list the same kinds, keys, defaults and sizes;
the defaults are the sizes FlowBox.qml drew before; the five settings are registered (the
settings registry's golden) in the `internal` group, which History leaves out. Each test fails
on d754d96c8: neither file existed and nothing was registered.
"""

from __future__ import annotations

import json
import pathlib
import re

ROOT = pathlib.Path(__file__).resolve().parents[2]
RUST = ROOT / "native/crates/ui/src/flow_editor_window/text_sizes.rs"
QML = ROOT / "qml/flow_text.js"
GOLDEN = ROOT / "test/golden_files/settings_registry_expected.json"

KEYS = {
    "title": "flow-editor-text-title",
    "detail": "flow-editor-text-detail",
    "label": "flow-editor-text-label",
    "note": "flow-editor-text-note",
}
FOLLOW = "flow-editor-follow-switch"
# What FlowBox.qml drew before G10 (title 13 bold, details 11, point names 10, live notes 10).
TODAY = {"title": 13, "detail": 11, "label": 10, "note": 10}


def _rust_kinds() -> dict[str, tuple[str, int, list[int]]]:
    src = RUST.read_text(encoding="utf-8")
    out = {}
    for m in re.finditer(
        r'name: "(\w+)",\s*key: "([\w-]+)",\s*default: (\d+),\s*sizes: &\[([\d, ]+)\]', src
    ):
        out[m.group(1)] = (m.group(2), int(m.group(3)), [int(s) for s in m.group(4).split(",")])
    return out


def _qml_kinds() -> dict[str, tuple[str, list[int]]]:
    src = QML.read_text(encoding="utf-8")
    out = {}
    for m in re.finditer(r'\{ name: "(\w+)", key: "([\w-]+)", title: "[^"]+", sizes: \[([\d, ]+)\] \}', src):
        out[m.group(1)] = (m.group(2), [int(s) for s in m.group(3).split(",")])
    return out


def _qml_defaults() -> dict[str, int]:
    m = re.search(r"var DEFAULTS = \{([^}]*)\}", QML.read_text(encoding="utf-8"))
    assert m, "flow_text.js has no DEFAULTS"
    return {k: int(v) for k, v in re.findall(r"(\w+): (\d+)", m.group(1))}


def test_rust_and_qml_list_the_same_kinds_keys_and_sizes() -> None:
    rust, qml = _rust_kinds(), _qml_kinds()
    assert list(rust) == list(KEYS) == list(qml)
    for name, (key, _default, sizes) in rust.items():
        assert key == KEYS[name] == qml[name][0]
        assert sizes == qml[name][1], name


def test_each_default_is_todays_size_with_smaller_and_larger_ones() -> None:
    rust, defaults = _rust_kinds(), _qml_defaults()
    assert defaults == TODAY
    for name, (_key, default, sizes) in rust.items():
        assert default == TODAY[name], name
        assert default in sizes and sizes == sorted(sizes), name
        assert min(sizes) < default < max(sizes), name


def test_the_five_settings_are_registered_where_history_leaves_them_out() -> None:
    rows = {r["name"]: r for r in json.loads(GOLDEN.read_text(encoding="utf-8"))}
    follow = rows[FOLLOW]
    assert (follow["section"], follow["group"], follow["type"], follow["default"]) == (
        "global", "internal", "bool", True,
    )
    rust = _rust_kinds()
    for name, key in KEYS.items():
        row = rows[key]
        assert (row["section"], row["group"], row["type"], row["default"]) == (
            "global", "internal", "int", TODAY[name],
        )
        sizes = rust[name][2]
        assert row["properties"] == {"min": min(sizes), "max": max(sizes)}, key
