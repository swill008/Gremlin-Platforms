# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
# ruff: noqa: E501
"""Writes golden.json: what the real Python WindowPlacement class (the frozen copy of
gremlin/ui/window_placement.py) does over fake settings, screens and windows: its result,
every call it made on the settings and the window, in order, and the settings afterwards.

Run from the repo root with the Poetry Python and a temporary USERPROFILE:
    python native/crates/ui/src/window_placement/testdata/gen_golden.py
"""

from __future__ import annotations

import importlib.util
import itertools
import json
import os
import pathlib
import sys
import types

from PySide6 import QtCore, QtGui

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[5]
sys.path.insert(0, str(ROOT))

spec = importlib.util.spec_from_file_location(
    "frozen_window_placement", HERE / "frozen_window_placement.py"
)
assert spec and spec.loader
frozen = importlib.util.module_from_spec(spec)
spec.loader.exec_module(frozen)

DEFAULTS = {
    "window-x": 0,
    "window-y": 0,
    "window-width": 1400,
    "window-height": 900,
    "window-maximized": False,
    "display-panels": "{}",
    "close-pane-after-ok": False,
    "action-pane-width": 560,
    "tool-windows": "{}",
    "pane-splits": "{}",
    "tool-rows": "{}",
    "list-appearance": "{}",
}

LOG: list[str] = []


class FakeCfg:
    def __init__(self, store: dict) -> None:
        self.store = store

    def value(self, _section: str, _group: str, key: str) -> object:
        return self.store[key]

    def set(self, _section: str, _group: str, key: str, value: object) -> None:
        LOG.append(f"set {key} {json.dumps(value, sort_keys=True)}")
        self.store[key] = value


CFG: list[FakeCfg] = []


def fake_ensure() -> FakeCfg:
    LOG.append("ensure")
    for key, value in DEFAULTS.items():
        CFG[0].store.setdefault(key, value)
    return CFG[0]


class FakeScreen:
    def __init__(self, x: int, y: int, w: int, h: int, dpr: float) -> None:
        self.rect, self.dpr = (x, y, w, h), dpr

    def availableGeometry(self) -> QtCore.QRect:
        return QtCore.QRect(*self.rect)

    def devicePixelRatio(self) -> float:
        return self.dpr


class FakeWindow:
    def __init__(self, spec: dict) -> None:
        self.min = list(spec["min"])
        self.margins = spec["margins"]
        self.dpr = spec["dpr"]
        self.visible = spec["visible"]
        self.maximized = spec["maximized"]
        self.geom = spec["geom"]

    def minimumSize(self) -> QtCore.QSize:
        return QtCore.QSize(*self.min)

    def frameMargins(self) -> QtCore.QMargins:
        left, top, right, bottom = self.margins
        return QtCore.QMargins(left, top, right, bottom)

    def devicePixelRatio(self) -> float:
        return self.dpr

    def isVisible(self) -> bool:
        return self.visible

    def visibility(self) -> object:
        V = QtGui.QWindow.Visibility
        return V.Maximized if self.maximized else V.Windowed

    def setVisibility(self, v: object) -> None:
        self.maximized = v == QtGui.QWindow.Visibility.Maximized
        LOG.append("setVisibility " + ("Maximized" if self.maximized else "Windowed"))

    def setWindowStates(self, s: object) -> None:
        LOG.append(
            "setWindowStates "
            + ("Max" if s == QtCore.Qt.WindowState.WindowMaximized else "None")
        )

    def setGeometry(self, r: QtCore.QRect) -> None:
        LOG.append(f"setGeometry {r.x()} {r.y()} {r.width()} {r.height()}")

    def setMinimumWidth(self, w: int) -> None:
        LOG.append(f"setMinimumWidth {w}")
        self.min[0] = w

    def setMinimumHeight(self, h: int) -> None:
        LOG.append(f"setMinimumHeight {h}")
        self.min[1] = h

    def x(self) -> int:
        return self.geom[0]

    def y(self) -> int:
        return self.geom[1]

    def width(self) -> int:
        return self.geom[2]

    def height(self) -> int:
        return self.geom[3]

    def setWidth(self, w: int) -> None:
        LOG.append(f"setWidth {w}")

    def setHeight(self, h: int) -> None:
        LOG.append(f"setHeight {h}")


class StubCursor:
    @staticmethod
    def pos() -> QtCore.QPoint:
        return QtCore.QPoint(0, 0)


frozen.QtGui = types.SimpleNamespace(
    QCursor=StubCursor,
    QWindow=QtGui.QWindow,
    QScreen=QtGui.QScreen,
    QGuiApplication=QtGui.QGuiApplication,
)
frozen._ensure = fake_ensure


def run(case: dict) -> dict:
    CFG[:] = [FakeCfg(json.loads(json.dumps(case["store"])))]
    screens = [FakeScreen(*s) for s in case.get("screens", [])]
    frozen._available_screens = lambda: screens
    frozen._screen_at = lambda _p: screens[case["cursor"]] if case.get("cursor") is not None else None
    frozen._main_window_screen = lambda: (
        screens[case["main"]] if case.get("main") is not None
        else (screens[case["cursor"]] if case.get("cursor") is not None else None)
    )
    placement = frozen.WindowPlacement()
    LOG.clear()
    args = list(case["args"])
    if "window" in case:
        args.insert(0, FakeWindow(case["window"]))
    result = getattr(placement, case["fn"])(*args)
    return {**case, "result": result, "log": list(LOG), "after": CFG[0].store}


SCREEN_SETS = {
    "none": [],
    "one": [(0, 0, 1920, 1080, 1.0)],
    "two": [(0, 0, 1920, 1080, 1.0), (1920, 0, 2560, 1400, 1.5)],
    "small": [(0, 0, 800, 600, 1.0)],
}
WINDOWS = {
    "plain": {"min": (200, 100), "margins": (8, 31, 8, 8), "dpr": 1.0, "visible": True,
              "maximized": False, "geom": (10, 20, 640, 480)},
    "hidden": {"min": (1000, 700), "margins": (0, 0, 0, 0), "dpr": 2.0, "visible": False,
               "maximized": False, "geom": (-5, 7, 1000, 700)},
    "max": {"min": (3000, 2000), "margins": (8, 31, 8, 8), "dpr": 1.25, "visible": True,
            "maximized": True, "geom": (0, 0, 2000, 1000)},
}
CASES: dict[str, dict] = {}


def add(name: str, case: dict) -> None:
    CASES[name] = run(case)


def screens_for(key: str) -> dict:
    n = len(SCREEN_SETS[key])
    return {
        "screens": SCREEN_SETS[key],
        "cursor": 0 if n else None,
        "main": (n - 1) if n else None,
    }


WINDOW_STORES = {
    "default": {},
    "onscreen": {"window-x": 100, "window-y": 120, "window-width": 1000, "window-height": 700},
    "offscreen": {"window-x": 9000, "window-y": 9000, "window-width": 1000, "window-height": 700},
    "partial": {"window-x": 1800, "window-y": 100, "window-width": 1400, "window-height": 900},
    "maximized": {"window-x": 50, "window-y": 60, "window-width": 900, "window-height": 600,
                  "window-maximized": True},
    "zero_size": {"window-x": 10, "window-y": 10, "window-width": 0, "window-height": 0},
}
for s, sk, wk in itertools.product(WINDOW_STORES, SCREEN_SETS, WINDOWS):
    base = {"store": WINDOW_STORES[s], **screens_for(sk), "window": WINDOWS[wk]}
    add(f"restore_window/{s}/{sk}/{wk}", {**base, "fn": "restore", "args": []})
    add(f"save/{s}/{sk}/{wk}", {**base, "fn": "save", "args": []})
    add(f"save_tool/{s}/{sk}/{wk}", {**base, "fn": "saveTool", "args": ["T"]})

TOOL = lambda entry: {"tool-windows": json.dumps({"T": entry, "U": {"x": 1, "y": 2}})}  # noqa: E731
TOOL_STORES = {
    "empty": {},
    "valid": TOOL({"x": 100, "y": 100, "w": 800, "h": 600}),
    "max": TOOL({"x": 100, "y": 100, "w": 800, "h": 600, "max": True}),
    "x_only": TOOL({"x": 100, "w": 800}),
    "w_none": TOOL({"x": 100, "y": 100, "w": None, "h": 600}),
    "w_text": TOOL({"x": 100, "y": 100, "w": "700", "h": 500.9}),
    "w_bad": TOOL({"x": 100, "y": 100, "w": "abc", "h": 600}),
    "x_bad": TOOL({"x": [1], "y": 100, "w": 800, "h": 600}),
    "off": TOOL({"x": 9000, "y": 9000, "w": 800, "h": 600}),
    "tiny": TOOL({"x": 10, "y": 10, "w": 10, "h": 10}),
    "huge": TOOL({"x": 0, "y": 0, "w": 5000, "h": 4000}),
    "not_dict": {"tool-windows": json.dumps({"T": 5})},
    "corrupt": {"tool-windows": "{bad"},
    "list": {"tool-windows": "[]"},
}
for (t, tv), sk, (wk, wv) in itertools.product(TOOL_STORES.items(), SCREEN_SETS, WINDOWS.items()):
    case = {"store": tv, **screens_for(sk), "window": wv, "fn": "restoreTool", "args": ["T", 640, 480]}
    add(f"restore_tool/{t}/{sk}/{wk}", case)
    if sk == "two":
        # the main window on the first screen, the mouse on the second
        add(f"restore_tool_main0/{t}/{wk}",
            {**case, "main": 0, "cursor": 1})

SLOT_STORES = {
    "empty": {},
    "text": {
        "display-panels": json.dumps({"k|dev": False, "k|zero": 0, "j|dev": "x"}),
        "list-appearance": json.dumps(
            {"p": {"a": 1}, "p/dev": {"b": 2}, "q": 5, "p/x": [], "r": {"é": 1.5}}
        ),
        "tool-rows": json.dumps({"r": {"b": 2, "a": [1, 2.5]}, "s": 3}),
    },
    "corrupt": {"display-panels": "{bad", "list-appearance": "[1]", "tool-rows": "nope"},
    "wide": {"action-pane-width": 5000, "close-pane-after-ok": True},
    "narrow": {"action-pane-width": 100},
    "zero": {"action-pane-width": 0},
}
CALLS = [
    ("listAppearance", ["p"]), ("listAppearance", ["q"]), ("listAppearance", ["zz"]),
    ("setListAppearance", ["p", '{"k": 1}']), ("setListAppearance", ["p", "{}"]),
    ("setListAppearance", ["p", "bad"]), ("setListAppearance", ["p", "[1]"]),
    ("setListAppearance", ["new", '{"z": "é"}']),
    ("listAppearanceFor", ["p", "dev"]), ("listAppearanceFor", ["p", "x"]),
    ("listAppearanceFor", ["p", "nope"]), ("listAppearanceFor", ["p", ""]),
    ("hasOwnListAppearance", ["p", "dev"]), ("hasOwnListAppearance", ["p", "x"]),
    ("hasOwnListAppearance", ["p", ""]),
    ("setListAppearanceFor", ["p", "dev", '{"z": 1}']),
    ("setListAppearanceFor", ["p", "dev", "{}"]),
    ("setListAppearanceFor", ["p", "", '{"z": 1}']),
    ("setListAppearanceFor", ["p", "dev", "bad"]),
    ("applyListAppearanceToAll", ["p", '{"all": true}']),
    ("applyListAppearanceToAll", ["p", "{}"]),
    ("applyListAppearanceToAll", ["p", "x"]),
    ("toolRowState", ["r"]), ("toolRowState", ["s"]), ("toolRowState", ["none"]),
    ("saveToolRowState", ["r", '{"b": 2, "a": [1, 2.5]}']),
    ("saveToolRowState", ["n", '{"z": {"y": 1}}']),
    ("saveToolRowState", ["r", "bad"]), ("saveToolRowState", ["r", "[1]"]),
    ("closePaneAfterOk", []), ("setClosePaneAfterOk", [True]),
    ("setClosePaneAfterOk", [False]),
    ("actionPaneWidth", []), ("setActionPaneWidth", [10]), ("setActionPaneWidth", [700]),
    ("setActionPaneWidth", [9999]),
    ("displayPanelOpen", ["k", " Dev "]), ("displayPanelOpen", ["k", "zero"]),
    ("displayPanelOpen", ["j", "dev"]), ("displayPanelOpen", ["k", "  "]),
    ("displayPanelOpen", ["k", "new"]),
    ("setDisplayPanelOpen", ["k", " DEV ", True]), ("setDisplayPanelOpen", ["k", "", True]),
    ("setDisplayPanelOpen", ["m", "Other", False]),
]
for (sname, store), (fn, args) in itertools.product(SLOT_STORES.items(), CALLS):
    add(f"slot/{sname}/{fn}/{json.dumps(args)}", {"store": store, "fn": fn, "args": args})

(HERE / "golden.json").write_text(
    json.dumps(CASES, indent=0, ensure_ascii=True, sort_keys=True) + "\n", encoding="utf-8"
)
print("golden.json written:", len(CASES))
sys.stdout.flush()
os._exit(0)
