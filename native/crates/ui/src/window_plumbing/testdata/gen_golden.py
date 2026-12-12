# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
"""Writes golden.json: what the real Python window plumbing rules answered
(frozen copies of the deleted modules in this folder), so the Rust rules
(src/window_plumbing/*.rs) can be compared with them.

Run from the repo root with the Poetry interpreter and a temporary USERPROFILE:
    python native/crates/ui/src/window_plumbing/testdata/gen_golden.py
"""

from __future__ import annotations

import importlib.util
import json
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[5]
sys.path.insert(0, str(ROOT))

OUT = HERE / "golden.json"


def _frozen(name: str):  # noqa: ANN202
    spec = importlib.util.spec_from_file_location(name, HERE / f"{name}.py")
    module = importlib.util.module_from_spec(spec)  # type: ignore[arg-type]
    spec.loader.exec_module(module)  # type: ignore[union-attr]
    return module


PROGRAM = "Gremlin-Platforms R2 1.0.30"
TITLES = [
    "", " ", "\t\x1c ", "* Flight.xml", "Untitled", "Device Library",
    "Help — Device Mapping Editor", PROGRAM, "Gremlin-Platforms R2",
    f"Flight.xml - {PROGRAM}", "Flight.xml  - Gremlin-Platforms R2 9",
    " - Gremlin-Platforms R2",
    "a - Gremlin-Platforms R2 - b - Gremlin-Platforms R2 x",
    "\u3000Options\u3000", "Gremlin-Platforms R2 1.0.30 ",
    "x\x85 - Gremlin-Platforms R2",
    "gremlin-platforms r2", "Ünïcode ✓",
]


def titles() -> dict:
    wt = _frozen("frozen_window_titles")
    rows = [[t, PROGRAM, wt.format_title(t, PROGRAM)] for t in TITLES]
    rows += [[t, "Other 2", wt.format_title(t, "Other 2")] for t in TITLES]
    return {"program": wt.PROGRAM, "format": rows}


class _Screen:
    def __init__(self, name: str, ratio: float) -> None:
        self._n, self._r = name, ratio

    def name(self) -> str:
        return self._n

    def devicePixelRatio(self) -> float:  # noqa: N802
        return self._r


class _Window:
    """A stand-in with the window calls the trace reads."""

    def __init__(self, read: dict) -> None:
        self.r = read

    def isVisible(self) -> bool:  # noqa: N802
        return self.r["visible"]

    def visibility(self):  # noqa: ANN202
        from PySide6 import QtGui

        return QtGui.QWindow.Visibility(self.r["visibility"])

    def windowState(self):  # noqa: ANN202, N802
        from PySide6 import QtCore

        return QtCore.Qt.WindowState(self.r["state"])

    def x(self) -> int:
        return self.r["x"]

    def y(self) -> int:
        return self.r["y"]

    def width(self) -> int:
        return self.r["w"]

    def height(self) -> int:
        return self.r["h"]

    def screen(self):  # noqa: ANN202
        s = self.r["screen"]
        return None if s is None else _Screen(*s)

    def isActive(self) -> bool:  # noqa: N802
        return self.r["active"]


WINDOWS = [
    {"visible": True, "visibility": 2, "state": 0, "x": 40, "y": -7, "w": 300,
     "h": 200, "screen": ["DISPLAY1", 1.25], "active": True, "trayed": False},
    {"visible": False, "visibility": 0, "state": 1, "x": 0, "y": 0, "w": 1,
     "h": 1, "screen": None, "active": False, "trayed": True},
    {"visible": True, "visibility": 4, "state": 2, "x": -30000, "y": 5, "w": 800,
     "h": 600, "screen": [r"\.\DISPLAY2", 1.125], "active": False,
     "trayed": None},
    {"visible": True, "visibility": 5, "state": 6, "x": 1, "y": 2, "w": 3,
     "h": 4, "screen": ["X", 2.675], "active": True, "trayed": True},
]


def trace_rules() -> dict:
    from PySide6 import QtCore, QtGui

    QtGui.QGuiApplication.instance() or QtGui.QGuiApplication(["gen"])
    wt = _frozen("frozen_window_trace")
    ws = wt.window_state
    out: dict = {}
    out["states"] = [[f, wt._state_name(f)] for f in range(16)]
    out["visibility"] = [[int(k.value), v] for k, v in wt._VISIBILITY.items()]
    ratios = [1.0, 1.25, 1.5, 1.005, 1.125, 2.675, 0.995, 0.125, 0.135, 3.0]
    out["screens"] = [[r, wt._screen_text(_Screen("S", r))] for r in ratios]
    out["screen_none"] = wt._screen_text(None)
    out["place"] = wt._screen_place(
        type("G", (), {"name": lambda s: "D", "geometry": lambda s: QtCore.QRect(
            -1920, 0, 1920, 1080)})())
    # The state block over fake windows and stores.
    blocks = []
    trayed_box: list = [None]
    wt._page_trayed = lambda w: trayed_box[0]
    for i, read in enumerate(WINDOWS + [None]):
        for tray in (None, True, False):
            b = wt.WindowTrace()
            b._window = None if read is None else _Window(read)
            b._engine = None
            b._remember_all = lambda: None
            wt._bridge = b
            trayed_box[0] = None if read is None else read["trayed"]
            ws.tray_says = lambda t=tray: t
            pages = {"Home": "loaded", "Device Bindings": "unloaded",
                     "OSC": "failed to load", "Keyboard": "loaded"}
            if i == 1:
                pages = {}
            last = {} if i % 2 else {"displays": "off", "displays_at": "01:02:03",
                                       "power": "resumed", "power_at": "04:05:06"}
            ws.snapshot = lambda p=pages, k=last: (dict(p), dict(k))
            recent = [] if i == 2 else ["12:00:00 Main window  hidden", "x  y"]
            wt.trace.recent_lines = lambda r=recent: list(r)
            wt._screen_saver_text = lambda: "on, keeping displays off no"
            blocks.append({"window": read, "tray": tray, "pages": list(pages.items()),
                           "last": last, "recent": recent,
                           "recent_max": wt.trace.RECENT_MAX,
                           "text": wt.state_text()})
    out["blocks"] = blocks
    # The window was destroyed after attaching: Python's except wrote the error.
    gone = "libshiboken: Internal C++ object (PySide6.QtGui.QWindow) already deleted."

    class _Gone(_Window):
        def x(self) -> int:
            raise RuntimeError(gone)

    unreadable = []
    for recent in ([], ["12:00:00 Main window  hidden"]):
        b = wt.WindowTrace()
        b._window = _Gone(dict(WINDOWS[0]))
        b._remember_all = lambda: None
        wt._bridge = b
        wt.trace.recent_lines = lambda r=recent: list(r)
        unreadable.append({"error": gone, "recent": recent,
                           "recent_max": wt.trace.RECENT_MAX,
                           "text": wt.state_text()})
    out["unreadable"] = unreadable
    # The active gate: changes at given times, the timer as a stand-in.
    gates = []
    for script in ([0.0, 0.1, 0.2, 0.3, 0.4, 0.5, "fire@1.0"],
                   [5.0, 5.5, "fire@6.0", 6.2, 7.3],
                   [0.0, "fire@0.5", 0.9995, 2.0, 2.0005, 2.0015]):
        notes: list = []
        ws.note = lambda c, t, ring=True, n=notes: n.append([c, t, ring])
        ws.remember = lambda **k: None
        now = [0.0]
        wt.clock.monotonic = lambda: now[0]

        class _Timer:
            def __init__(self) -> None:
                self.on = False
                self.starts: list = []

            def isActive(self) -> bool:  # noqa: N802
                return self.on

            def start(self, ms: int) -> None:
                self.on = True
                self.starts.append(ms)

        b = wt.WindowTrace()
        timer = _Timer()
        b._active_timer = timer
        b._window = _Window(dict(WINDOWS[0]))
        steps = []
        for step in script:
            if isinstance(step, str):
                now[0] = float(step.split("@")[1])
                timer.on = False
                b._active_line()
                steps.append(["fire", now[0]])
            else:
                now[0] = step
                b._active_changed()
                steps.append(["change", step])
        gates.append({"steps": steps, "notes": notes, "starts": timer.starts,
                      "active": True})
    out["gates"] = gates
    return out


def window_rules() -> dict:
    sys.modules["gremlin.ui.window_titles"] = _frozen("frozen_window_titles")
    cw = _frozen("frozen_control_windows")
    labels = ["", "&File", "Save && Exit", "a&&&b", "  two\n lines\t", "\x1ctab",
              "&&&&", "Ünï & co", "x\u3000y"]
    plain = [[t, cw._plain(t)] for t in labels] + [[None, cw._plain(None)]]

    class _Field:
        def __init__(self, text: str, spin: bool) -> None:
            self.t, self.spin = text, spin

        def property(self, _name: str) -> str:
            return self.t

        def parentItem(self):  # noqa: ANN202, N802
            return type("P", (), {"inherits": lambda s, n: self.spin})()

    kept = []
    pairs = (("17", "17"), ("1,000", "1000"), ("1.50", "1.5"), ("abc", "abc"),
             ("42", "250"), ("1e3", "1000"), (" 5 ", "5.0"), ("inf", "inf"),
             ("nan", "nan"), ("1_0", "10"), ("", ""), ("0x10", "16"))
    for shown, typed in pairs:
        for spin in (False, True):
            kept.append([shown, typed, spin, cw._kept(_Field(shown, spin), typed)])
    return {"plain": plain, "kept": kept}


def main() -> None:
    golden = {"titles": titles(), "trace": trace_rules(), "windows": window_rules()}
    text = json.dumps(golden, indent=1, ensure_ascii=False) + "\n"
    OUT.write_text(text, encoding="utf-8")


if __name__ == "__main__":
    main()
