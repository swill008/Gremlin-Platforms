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

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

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


def tray_rules() -> dict:  # noqa: C901, PLR0915
    """The frozen SystemTrayIcon's answers, its methods run on bare instances
    with every Windows, Qt and Python call it makes stubbed and recorded."""
    import ctypes
    import ctypes.wintypes
    import itertools
    import types
    import uuid

    import win32con
    from PySide6 import QtGui

    st = _frozen("frozen_system_tray")
    V = QtGui.QWindow.Visibility  # noqa: N806
    out: dict = {
        "consts": {
            "WM_TRAY": st._WM_TRAY, "QUIT_REQUEST_NAME": st.QUIT_REQUEST_NAME,
            "QUIT_REQUEST_HANDLED": st.QUIT_REQUEST_HANDLED,
            "ids": [st._ID_SHOW, st._ID_TOGGLE, st._ID_QUIT, st._ID_SSM,
                    st._ID_DISPLAYS_OFF, st._ID_START_WITH_WINDOWS],
            "WM_SHOWWINDOW": st._WM_SHOWWINDOW,
            "WM_WINDOWPOSCHANGED": st._WM_WINDOWPOSCHANGED,
            "SWP_SHOWWINDOW": st._SWP_SHOWWINDOW,
            "WM_POWERBROADCAST": st._WM_POWERBROADCAST,
            "PBT": [st._PBT_APMSUSPEND, st._PBT_APMRESUMEAUTOMATIC,
                    st._PBT_POWERSETTINGCHANGE],
            "NOTIFYICON_VERSION_4": st._NOTIFYICON_VERSION_4,
        },
    }
    out["coords"] = [[w, list(st._extract_screen_coordinates(w))] for w in (
        0, 1, 0x7FFF, 0x8000, 0xFFFF, 0x10000, 0x00640032, 0xFFFF8000,
        0x1234FFFF, 0x7FFF8001, 2**40 + 5)]

    def bare(**attrs: object) -> object:
        t = st.SystemTrayIcon.__new__(st.SystemTrayIcon)
        t.__dict__.update(attrs)
        return t

    # The menu.
    class Gui:
        error = Exception

        def __init__(self) -> None:
            self.items: list = []

        def CreatePopupMenu(self) -> int:  # noqa: N802
            return 1

        def AppendMenu(self, _m: int, flags: int, ident: int, text: str) -> None:  # noqa: N802
            self.items.append([flags, ident, text])

        def SetForegroundWindow(self, _h: int) -> None:  # noqa: N802
            pass

        def TrackPopupMenu(self, *_a: object) -> None:  # noqa: N802
            pass

        def PostMessage(self, *_a: object) -> None:  # noqa: N802
            pass

        def DestroyMenu(self, _m: int) -> None:  # noqa: N802
            pass

    real_gui = st.win32gui
    menus = []
    ssm_cases = {"missing": None, "on": True, "off": False, "raise": "raise"}
    for visible, ssm, active, start in itertools.product(
        (False, True), ssm_cases, (False, True),
        ("on", "off", "off_in_windows", "raise"),
    ):
        gui = Gui()
        st.win32gui = gui

        def enabled(v: object = ssm_cases[ssm]) -> bool:
            if v == "raise":
                raise RuntimeError("no model")
            return bool(v)

        funcs = None if ssm == "missing" else (enabled, None, None)

        def state(store: object = None, s: str = start) -> str:
            if s == "raise":
                raise OSError("registry")
            return s

        t = bare(_window=types.SimpleNamespace(isVisible=lambda v=visible: v),
                 _backend=types.SimpleNamespace(gremlinActive=active), _hwnd=5)
        t._ssm_functions = lambda f=funcs: f
        saved = st.SystemTrayIcon.__dict__["_start_with_windows_state"]
        st.SystemTrayIcon._start_with_windows_state = staticmethod(
            lambda store=None, f=state: f() if start != "raise" else "off")
        try:
            t._show_menu(3, 4)
        finally:
            st.SystemTrayIcon._start_with_windows_state = saved
        st_on = start == "on"
        menus.append({"visible": visible, "ssm": ssm, "active": active,
                      "start_on": st_on, "items": gui.items})
    st.win32gui = real_gui
    out["menus"] = menus

    # Commands and icon reports.
    commands = []
    for w in (1023, 1024, 1025, 1026, 1027, 1028, 0, 999, 1029, 0x50400, 0x10403):
        seen: list[str] = []
        t = bare()
        for name in ("_toggle_visibility", "_toggle_run", "_toggle_screen_saver_mode",
                     "_turn_displays_off_now", "_toggle_start_with_windows",
                     "_quit_gremlin"):
            setattr(t, name, lambda n=name: seen.append(n))
        answer = t._handle_context_menu_cb(5, win32con.WM_COMMAND, w, 0)
        commands.append([w, seen, answer])
    out["commands"] = commands
    events = []
    for lp, wp in ((0x202, 0), (0x205, 0x00640032), (0x205, 0xFFFF8000), (0x200, 0),
                   (0x201, 0), (0x30202, 0), (0x400, 0), (0x7B, 0), (-0xFFFE, 0)):
        seen = []
        t = bare()
        t.restore_window = lambda cause="shown": seen.append(["restore", cause])
        t._show_menu = lambda x, y: seen.append(["menu", x, y])
        answer = t._system_tray_event_cb(5, st._WM_TRAY, wp, lp)
        events.append([lp, wp, seen, answer])
    out["icon_events"] = events

    # The native filter.
    filt = []
    for main, hwnd, message, wparam, pos in itertools.product(
        (0, 1234), (1234, 99),
        (st._WM_SHOWWINDOW, st._WM_WINDOWPOSCHANGED, 0x0005, 0x0046),
        (0, 1), (None, 0, st._SWP_SHOWWINDOW, 0x0001, st._SWP_SHOWWINDOW | 0x0010),
    ):
        calls: list[int] = []
        tray = types.SimpleNamespace(
            main_hwnd=main, native_shown=lambda c=calls: c.append(1))
        f = st.NativeShowFilter.__new__(st.NativeShowFilter)
        f._tray = tray
        msg = ctypes.wintypes.MSG()
        msg.hWnd = hwnd
        msg.message = message
        msg.wParam = wparam
        wp_struct = st._WINDOWPOS()
        if pos is not None:
            wp_struct.flags = pos
            msg.lParam = ctypes.addressof(wp_struct)
        result = f.nativeEventFilter(b"windows_generic_MSG", ctypes.addressof(msg))
        filt.append({"main": main, "hwnd": hwnd, "message": message, "wparam": wparam,
                     "pos": pos, "result": list(result), "shown": bool(calls)})
    out["filter"] = filt

    # Power messages.
    from gremlin import screen_saver_mode as ssm_mod

    power = []
    display = uuid.UUID("6fe69556-704a-47a0-8f24-c28d936fda47")
    other = uuid.UUID("3c0bc021-c8a8-4e07-a973-6b14cbcb2b7e")
    for wparam, guid, data in [
        (st._PBT_APMSUSPEND, None, None), (st._PBT_APMRESUMEAUTOMATIC, None, None),
        (st._PBT_POWERSETTINGCHANGE, None, None), (0x000A, None, None),
        (0x0007, None, None),
        *[(st._PBT_POWERSETTINGCHANGE, display, d) for d in (0, 1, 2, 3, 255)],
        (st._PBT_POWERSETTINGCHANGE, other, 0), (st._PBT_POWERSETTINGCHANGE, other, 1),
    ]:
        notes: list[str] = []
        st._note = notes.append
        keep = None
        lparam = 0
        if guid is not None:
            keep = ssm_mod.POWERBROADCAST_SETTING()
            ctypes.memmove(ctypes.byref(keep.PowerSetting), guid.bytes_le, 16)
            keep.DataLength = 4
            keep.Data[0] = data
            lparam = ctypes.addressof(keep)
        answer = bare()._power_broadcast_cb(5, st._WM_POWERBROADCAST, wparam, lparam)
        power.append({"wparam": wparam, "display": None if guid != display else data,
                      "notes": notes, "answer": answer})
    out["power"] = power

    # The one tray decision.
    syncs = []
    flags = (False, True)
    for shown, qt_shown, icon, trayed, asked, cause, enter_ok, leave_ok in (
        itertools.product(flags, flags, flags, flags, flags, ("", "X"), flags, flags)
    ):
        notes, warns, natives = [], [], []
        st._note = notes.append
        st._warn = warns.append
        st.rust_install = types.SimpleNamespace(
            enter_tray=lambda w, e, ok=enter_ok: ok,
            leave_tray=lambda w, ok=leave_ok: ok)
        t = bare(_icon_present=icon, _trayed=trayed, _hide_asked=asked, _cause=cause,
                 _window=None, _backend=types.SimpleNamespace(engine=None))
        t._native_state = lambda s=shown: (s, False)
        t._qt_shown = lambda q=qt_shown: q
        t.native_shown = lambda: natives.append(1)
        t._sync_tray("visibility")
        syncs.append({"shown": shown, "qt_shown": qt_shown, "icon": icon,
                      "trayed": trayed,
                      "asked": asked, "cause": cause, "enter_ok": enter_ok,
                      "leave_ok": leave_ok, "notes": notes, "warns": warns,
                      "trayed_after": t._trayed, "native_shown": bool(natives),
                      "cause_after": t._cause, "asked_after": t._hide_asked})
    out["sync"] = syncs

    # Adopting a show Windows made.
    adopts = []
    for shown, minimized, qt_shown, last in itertools.product(
        (False, True), (False, True), (False, True),
        (V.Windowed, V.Maximized, V.FullScreen),
    ):
        warns, calls = [], []
        st._warn = warns.append
        t = bare(_adopt_queued=True, _last_window_mode=last, _cause="",
                 _window=types.SimpleNamespace(
                     setVisibility=lambda m: calls.append(m.value)))
        t._native_state = lambda s=shown, m=minimized: (s, m)
        t._qt_shown = lambda q=qt_shown: q
        t._adopt_native_show()
        adopts.append({"shown": shown, "minimized": minimized, "qt_shown": qt_shown,
                       "last": last.value, "warns": warns, "set": calls,
                       "cause": t._cause, "queued": t._adopt_queued})
    out["adopt"] = adopts

    # Remembered visibilities and the minimize hide.
    modes = []
    for mode in V:
        queued: list[str] = []
        t = bare(_last_window_mode=V.Windowed, _icon_present=True)
        t._minimize_to_tray = lambda: True
        saved_timer = st.QtCore.QTimer
        st.QtCore.QTimer = types.SimpleNamespace(
            singleShot=lambda _ms, _ctx, fn: queued.append(
                "hide" if getattr(fn, "__name__", "") == "_hide_if_still_minimized"
                else "sync"))
        try:
            t._window_mode_changed_cb(mode)
        finally:
            st.QtCore.QTimer = saved_timer
        modes.append([mode.value, t._last_window_mode.value, queued])
    out["modes"] = modes

    # Start with Windows clicks.
    starts = []
    for state, set_ok, open_ok in itertools.product(
        ("on", "off", "off_in_windows", "raise"), (False, True), (False, True)
    ):
        logs: list = []
        calls = []

        class Log:
            def info(self, text: str, *a: object, **k: object) -> None:
                logs.append(["info", text % a if a else text])

            def warning(self, text: str, *a: object, **k: object) -> None:
                logs.append(["warning", text % a if a else text])

        def get_state(store: object = None, s: str = state) -> str:
            if s == "raise":
                raise OSError("registry")
            return s

        module = types.ModuleType("gremlin.startup_entry")
        module.state = get_state
        module.set_enabled = (
            lambda on, store=None, ok=set_ok: calls.append(["set", on]) or ok)
        module.open_windows_startup_settings = (
            lambda ok=open_ok: calls.append(["open"]) or ok)
        saved_mod = sys.modules.get("gremlin.startup_entry")
        sys.modules["gremlin.startup_entry"] = module
        import gremlin

        saved_attr = getattr(gremlin, "startup_entry", None)
        gremlin.startup_entry = module
        saved_log = st.logging.getLogger
        st.logging.getLogger = lambda _n=None: Log()
        try:
            bare()._toggle_start_with_windows()
        finally:
            st.logging.getLogger = saved_log
            if saved_mod is not None:
                sys.modules["gremlin.startup_entry"] = saved_mod
            else:
                sys.modules.pop("gremlin.startup_entry", None)
            if saved_attr is not None:
                gremlin.startup_entry = saved_attr
        starts.append({"state": state, "set_ok": set_ok, "open_ok": open_ok,
                       "logs": logs, "calls": calls})
    out["start"] = starts

    # Screen Saver Mode clicks.
    ssm_clicks = []
    for which, on, fails in itertools.product(
        ("toggle", "off"), (False, True), (False, True)
    ):
        logs, traces, calls = [], [], []

        class Log2:
            def warning(self, text: str, *a: object, **k: object) -> None:
                logs.append(text)

        def boom(*_a: object) -> None:
            raise RuntimeError("model")

        funcs = (lambda o=on: o,
                 boom if fails else (lambda v: calls.append(["set", v])),
                 boom if fails else (lambda: calls.append(["off"])))
        t = bare()
        t._ssm_functions = lambda f=funcs: f
        t._ssm_trace = traces.append
        saved_log = st.logging.getLogger
        st.logging.getLogger = lambda _n=None: Log2()
        try:
            if which == "toggle":
                t._toggle_screen_saver_mode()
            else:
                t._turn_displays_off_now()
        finally:
            st.logging.getLogger = saved_log
        ssm_clicks.append({"which": which, "on": on, "fails": fails, "logs": logs,
                           "traces": traces, "calls": calls})
    out["ssm"] = ssm_clicks

    # The display power report warning and the other texts.
    warns = []
    st._warn = warns.append
    for code in (0, 5, 1234, 4294967295):
        st._display_notify_warned = False
        class Refuse:
            def __call__(self, *_a: object) -> int:
                return 0

        st.ctypes = types.SimpleNamespace(
            WinDLL=lambda *a, **k: types.SimpleNamespace(
                RegisterPowerSettingNotification=Refuse()),
            get_last_error=lambda c=code: c, byref=ctypes.byref,
            wintypes=ctypes.wintypes,
            c_void_p=ctypes.c_void_p, c_ubyte=ctypes.c_ubyte)
        st._register_display_notify(1)
        st._register_display_notify(1)  # once per program start
    st.ctypes = ctypes
    out["display_warnings"] = warns
    notice = []

    class Cfg:
        def __init__(self) -> None:
            self.v = False

        def exists(self, *_k: object) -> bool:
            return True

        def value(self, *_k: object) -> bool:
            return self.v

        def set(self, *_kv: object) -> None:
            self.v = True

    cfg = Cfg()
    st.Configuration = lambda: cfg
    t = bare()
    t.show_balloon = lambda title, text: notice.append([title, text])
    t._tell_once_still_running()
    t._tell_once_still_running()
    out["notice"] = notice
    return out


def main() -> None:
    golden = {"titles": titles(), "trace": trace_rules(), "windows": window_rules(),
              "tray": tray_rules()}
    text = json.dumps(golden, indent=1, ensure_ascii=False) + "\n"
    OUT.write_text(text, encoding="utf-8")


if __name__ == "__main__":
    main()
    # The frozen tray imports the Backend, whose modules leave threads running.
    import os

    os._exit(0)
