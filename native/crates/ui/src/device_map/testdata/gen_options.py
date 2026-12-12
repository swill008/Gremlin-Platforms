# ruff: noqa: ANN001, ANN002, ANN201, ANN205, E501
"""Golden for device_map/options.rs: runs the real gremlin/ui/device_map_options.py over a
temporary Configuration and records every step's result, raise and the settings after it.

    USERPROFILE=<temp dir> <venv python> -I gen_options.py <repo root> options_golden.json
"""

import json
import sys

root = sys.argv[1]
sys.path.insert(0, root)
from PySide6 import QtCore  # noqa: E402

app = QtCore.QCoreApplication([])
import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin.config import Configuration  # noqa: E402
from gremlin.settings_layout import entry_title, group_title  # noqa: E402

# DeviceMapOptions moved to Rust (device_map_options_model.rs); its frozen copy is beside this.
sys.path.insert(0, str(__import__("pathlib").Path(__file__).resolve().parent))
import frozen_device_map_options as o  # noqa: E402

cfg = Configuration()
model = o.DeviceMapOptions()
S = o.SECTION

NAN = float("nan")


def snap():
    out = {}
    for g in sorted(cfg.groups(S, False)):
        for n in sorted(cfg.entries(S, g, False)):
            v = cfg.value(S, g, n)
            out[f"{g}/{n}"] = v
    return out


def norm(v):
    return json.loads(json.dumps(v, default=str, allow_nan=True)) if v == v else "NaN"


STEPS = [
    ("registered", []),
    ("value", ["undo-steps"]),
    ("value", ["bm-bg-opacity"]),
    ("value", ["nope"]),
    ("set_value", ["undo-steps", 120]),
    ("set_value", ["undo-steps", "x"]),
    ("set_value", ["nope", 1]),
    ("set_value", ["chip-text", "Action"]),
    ("set_value", ["bm-bg-opacity", 0.5]),
    ("set_value", ["bm-bg-opacity", 1]),
    ("set", ["undo-steps", 99]),
    ("set", ["nope", 1]),
    ("set", ["bm-bg-opacity", 7]),
    ("set", ["bm-bg-opacity", -3]),
    ("set", ["bm-bg-opacity", "0.25"]),
    ("set", ["bm-bg-opacity", "abc"]),
    ("set", ["bm-bg-opacity", None]),
    ("set", ["bm-bg-opacity", True]),
    ("set", ["rulers", True]),
    ("set", ["rulers", 5]),
    ("favourites", []),
    ("toggle_favourite", ["a"]),
    ("toggle_favourite", ["b"]),
    ("toggle_favourite", ["a"]),
    ("toggle_favourite", [""]),
    ("remove_favourite", ["zzz"]),
    ("remove_favourite", ["b"]),
    ("favourites", []),
    ("raw", ["internal", "favourites", ["x", "", None, 0, "x", 5, "y", False]]),
    ("favourites", []),
    ("favourites_shown", []),
    ("set", ["favourites-shown", 40]),
    ("favourites_shown", []),
    ("set", ["favourites-shown", 0]),
    ("favourites_shown", []),
    ("side_panel_state", ["chips"]),
    ("side_panel_state", ["layers"]),
    ("side_panel_state", ["other"]),
    ("set_side_panel_state", ["chips", {"width": 300.6}]),
    ("set_side_panel_state", ["chips", {"width": 300.4, "open": 0}]),
    ("set_side_panel_state", ["chips", {"width": 300, "open": False}]),
    ("set_side_panel_state", ["chips", {"width": -5, "pinned": None}]),
    ("set_side_panel_state", ["chips", {"width": "abc"}]),
    ("set_side_panel_state", ["chips", {"width": "412"}]),
    ("set_side_panel_state", ["chips", {"width": 2.5}]),
    ("set_side_panel_state", ["chips", {"width": 3.5}]),
    ("set_side_panel_state", ["chips", {"width": 1e308}]),
    ("side_panel_state", ["chips"]),
    ("set_side_panel_state", ["chips", {"width": -1e308}]),
    ("set_side_panel_state", ["chips", {"width": 1e19}]),
    ("set_side_panel_state", ["chips", {"width": 9.3e18}]),
    ("set_side_panel_state", ["chips", "junk"]),
    ("set_side_panel_state", ["", {"width": 5}]),
    ("set_side_panel_state", ["shortcuts", {"width": 500, "pinned": 1}]),
    ("set_side_panel_state", ["layers", {"open": "yes", "pinned": []}]),
    ("side_panel_state", ["shortcuts"]),
    ("props_split", []),
    ("set_props_split", [0.5]),
    ("set_props_split", [0.5]),
    ("set_props_split", [9]),
    ("set_props_split", [-1]),
    ("set_props_split", ["0.3"]),
    ("set_props_split", ["junk"]),
    ("set_props_split", [None]),
    ("set_props_split", [NAN]),
    ("set_props_split", [True]),
    ("props_split", []),
    ("raw", ["panels", "props-split", 5.0]),
    ("props_split", []),
    ("set_props_split", [0.8]),
    ("print_area_shown", []),
    ("set_print_area_shown", [True]),
    ("set_print_area_shown", [1]),
    ("set_print_area_shown", [0]),
    ("props_shown", []),
    ("set_props_shown", [False]),
    ("set_props_shown", ["x"]),
    ("options_groups_width", []),
    ("set_options_groups_width", [250.5]),
    ("set_options_groups_width", [250.5]),
    ("set_options_groups_width", [251]),
    ("set_options_groups_width", [9999]),
    ("set_options_groups_width", [-4]),
    ("set_options_groups_width", ["300"]),
    ("set_options_groups_width", ["x"]),
    ("set_options_groups_width", [NAN]),
    ("set_options_groups_width", [None]),
    ("set_options_groups_width", [2.5]),
    ("set_options_groups_width", [0.5]),
    ("options_groups_width", []),
    ("reset_panels", []),
    ("side_panel_state", ["shortcuts"]),
    ("side_panel_state", ["chips"]),
    ("styles", []),
    ("save_style", ["Red", "chip", {"fill": "#f00"}]),
    ("save_style", ["  Blue  ", "shape", {"fill": "#00f"}]),
    ("save_style", ["Red", "chip", {"fill": "#f01"}]),
    ("save_style", ["", "chip", {"a": 1}]),
    ("save_style", ["x", "bad", {"a": 1}]),
    ("save_style", ["x", "chip", {}]),
    ("save_style", ["x", "chip", "s"]),
    ("save_style", ["apple", "chip", {"a": 1}]),
    ("save_style", ["Banana", "chip", {"a": 1}]),
    ("styles", []),
    ("rename_style", ["Red", "chip", "Crimson"]),
    ("rename_style", ["Red", "chip", "x"]),
    ("rename_style", ["Crimson", "chip", "apple"]),
    ("rename_style", ["Crimson", "chip", "  "]),
    ("rename_style", ["Crimson", "chip", " Maroon "]),
    ("delete_style", ["nope", "chip"]),
    ("delete_style", ["Maroon", "shape"]),
    ("delete_style", ["Maroon", "chip"]),
    ("styles", []),
    (
        "raw",
        [
            "internal",
            "styles",
            [
                {"name": "ok", "kind": "line", "fields": {"a": 1}},
                {"name": "", "kind": "line", "fields": {}},
                {"name": 5, "kind": "text", "fields": {"b": 2}},
                {"name": "x", "kind": "nope", "fields": {}},
                {"name": "y", "kind": "chip", "fields": []},
                "str",
                {"name": "Z", "kind": "chip", "fields": {"c": 3}},
                {"name": "z", "kind": "chip", "fields": {"c": 4}},
                {"name": "\u00c4", "kind": "chip", "fields": {"c": 5}},
            ],
        ],
    ),
    ("styles", []),
    ("values", []),
    ("groups", []),
    ("entries", []),
    ("pane_group", []),
    ("set_pane_group", ["editing"]),
    ("pane_group", []),
    ("set_pane_group", ["nope"]),
    ("pane_group", []),
    ("raw_global", ["device-map-options-group", "weird"]),
    ("pane_group", []),
]


def call(op, a):
    if op == "registered":
        o.register()
        return None
    if op == "raw":
        cfg.set(S, a[0], a[1], a[2])
        return None
    if op == "raw_global":
        cfg.set("global", "internal", a[0], a[1])
        return None
    if op == "set":
        model.set(*a)
        return None
    if op == "favourites_shown":
        return model.favouritesShown
    if op == "values":
        return [[k, v] for k, v in model.values.items()]
    if op == "groups":
        return model.groups
    if op == "entries":
        return model.entries
    if op == "pane_group":
        return model.paneGroup
    if op == "set_pane_group":
        model.paneGroup = a[0]
        return None
    return getattr(o, op)(*a)


steps = []
prev = {}
for op, a in STEPS:
    rec = {
        "op": op,
        "args": [("NaN" if isinstance(x, float) and x != x else x) for x in a],
    }
    try:
        res = call(op, [NAN if x == "NaN" else x for x in a])
        rec["result"] = norm(res)
    except Exception as exc:  # noqa: BLE001
        rec["raised"] = [type(exc).__name__, str(exc)]
    now = norm(snap())
    rec["changed"] = {k: v for k, v in now.items() if prev.get(k, "<none>") != v}
    prev = now
    steps.append(rec)

titles = {
    "entries": {n: entry_title(n) for _g, n, *_r in o.OPTIONS},
    "groups": {g: group_title(g) for g in o.GROUPS},
}
with open(sys.argv[2], "w", encoding="utf-8") as fh:
    fh.write(
        json.dumps({"steps": steps, "titles": titles}, indent=1, ensure_ascii=False)
        + chr(10)
    )
