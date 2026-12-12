# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Computes the expected results for the Rust HidHide backend tests (J2-W4A).

python test/golden_files/make_hidhide_backend.py <repo root> test/golden_files/hidhide_backend.json
(run with a temporary USERPROFILE; it sets one itself; nothing here talks to the HidHide
driver, lists real devices, starts the Input Tester or opens a program: the driver client,
the process list, the device walk and the Input Tester link are the fakes).

It drives `rust_install._HidHideBackend` (the Python class the Rust `RustHidHideBackend`
replaces) and records what the methods the class adds to the owners answer: the device rows,
`vid_pid`, `display_name`, the programs list work, the Input Tester's result and datetimes,
the process checks, the window size and the divider share, the log lines, the photos a scan
forgets, and the Reset Devices check."""

import datetime
import json
import logging
import os
import pathlib
import sys
import tempfile

ROOT = pathlib.Path(sys.argv[1])
OUT = pathlib.Path(sys.argv[2])
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="hidhide-backend-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import config, hidhide_driver as hh, hidhide_setup, process_paths  # noqa: E402
from gremlin.ui import rust_install, window_placement  # noqa: E402

B = rust_install._HidHideBackend()
out = {}


class Lines(logging.Handler):
    def __init__(self):
        super().__init__()
        self.lines = []

    def emit(self, record):
        self.lines.append([record.levelname, record.getMessage()])


handler = Lines()
logging.getLogger("system").addHandler(handler)
logging.getLogger("system").setLevel(logging.DEBUG)


def logged(call):
    handler.lines.clear()
    result = call()
    return result, handler.lines[:]


# ------------------------------------------------------------------ device rows
ROWS = [
    {"instanceId": "HID\\VID_046D&PID_C216\\1", "instanceIds": ["HID\\VID_046D&PID_C216\\1", "HID\\VID_046D&PID_C216\\2"],
     "gamingIds": ["HID\\VID_046D&PID_C216\\1"], "name": "Logitech Pad", "canHide": True, "photo": "",
     "gaming": True, "openDenied": False},
    {"instanceId": "HID\\VID_231D&PID_0200\\9", "instanceIds": ["HID\\VID_231D&PID_0200\\9"],
     "gamingIds": [], "name": "VKB Gladiator", "canHide": True, "photo": "", "gaming": False,
     "openDenied": True},
    {"instanceId": "HID\\X\\3", "instanceIds": ["HID\\X\\3"], "name": "Other", "canHide": True,
     "photo": "", "gaming": False, "openDenied": False},
]
out["rows"] = ROWS
hh.list_hid_devices = lambda gaming_only: [dict(r) for r in ROWS]
out["list"] = B.list_hid_devices(True)

# ------------------------------------------------------------- vid_pid, display_name
out["vid_pid"] = [
    [t, list(B.vid_pid(t))]
    for t in ["HID\\VID_046D&PID_C216\\7&1", "usb\\vid_231d&pid_0200\\x", "HID\\VID_ZZZZ&PID_12\\1",
              "HID\\VID_1&PID_\\1", "NOTHING", "", "HID\\PID_0001", "HID\\VID_FFFF&PID_FFFF"]
]
out["display_name"] = [
    [a, b, B.display_name(a, b)]
    for a, b in [("", ""), ("Logitech Pad", ""), ("", "Dill Name"), ("HID-compliant game controller", "Stick"),
                 ("HID\\VID_1\\2", ""), ("  spaced  ", "x"), ("HID-compliant game controller", ""),
                 ("USB Input Device", "")]
]

# ------------------------------------------------------------------ log lines
out["log"] = []
for call, args in [
    ("hh_log", ("a message", 10)), ("hh_log", ("an info", 20)), ("hh_log", ("a warning", 30)),
    ("log_set_hidden", (True, "HID\\A", ["HID\\A", "HID\\B"], ["HID\\A", "it's"])),
    ("log_set_hidden", (False, "HID\\A", [], [])),
]:
    _, lines = logged(lambda c=call, a=args: getattr(B, c)(*a))
    out["log"].append({"call": call, "args": list(args), "lines": lines})

# ------------------------------------------------------------- the programs list
GAMES = [("Sim", r"C:\Games\Sim.exe"), ("Race", r"c:/games/race.exe"), ("Other", r"D:\x\..\y\Other.exe")]
ADD = [
    (GAMES, "", r"C:\Games\New Game.exe"),
    (GAMES, "  My Name  ", r"C:\Games\New\..\Fresh.exe"),
    (GAMES, "Again", r"c:\GAMES\sim.EXE"),
    (GAMES, "", r"D:\y\Other.exe"),
    (GAMES, "Zed", r"C:/Games//Zed.exe"),
    (GAMES, "", r"C:\Games\noext"),
    (GAMES, "", r"C:\Games\.hidden"),
    (GAMES, "", r"C:\Games\trail."),
    (GAMES, "name", ""),
    ([], "", r"E:\One.exe"),
]
out["add_game_rows"] = [
    {"games": [list(g) for g in games], "name": name, "path": path,
     "result": (None if (r := B.add_game_rows(list(games), name, path)) is None else [list(x) for x in r])}
    for games, name, path in ADD
]
out["same_path"] = [
    [a, b, B.same_path(a, b)]
    for a, b in [(r"C:\A\b.exe", r"c:/a/B.EXE"), (r"C:\A\b.exe", r"C:\A\c.exe"), (r"C:\A\..\A\b.exe", r"C:\A\b.exe"),
                 (r"C:\A\b.exe ", r"C:\A\b.exe"), ("", ""), (r"\\srv\sh\x", r"//SRV/SH/x"), ("rel\\a", "REL/a")]
]
TESTER = r"C:\Gremlin\Gremlin Input Tester.exe"
out["old_tester_entry"] = [
    [paths, cur, B.old_tester_entry(paths, cur)]
    for paths, cur in [([r"C:\Old\Gremlin Input Tester.exe", TESTER], TESTER), ([r"C:\Old\gremlin input tester.EXE"], TESTER),
                       ([TESTER], TESTER), ([r"C:\Old\Gremlin Input Tester.exe"], ""), ([], TESTER)]
]

# ------------------------------------------------------------- the Input Tester link


class Link:
    def __init__(self, path=TESTER, result=None, change=None, launch=None, fail=()):
        self.path, self.result, self.change, self.launched, self.fail = path, result, change, launch, fail
        self.calls = []

    def tester_path(self):
        if "path" in self.fail:
            raise RuntimeError("no path")
        return None if self.path is None else pathlib.PurePath(self.path)

    def last_result(self):
        if "result" in self.fail:
            raise RuntimeError("no result")
        return self.result

    def last_hidhide_change(self):
        if "change" in self.fail:
            raise RuntimeError("no change")
        return self.change

    def launch(self, fresh=False):
        self.calls.append(fresh)
        if "launch" in self.fail:
            raise RuntimeError("could not start")
        return self.launched or ""


def with_link(link):
    hidhide_setup.tester_link = lambda: link


T0 = datetime.datetime(2026, 12, 12, 10, 30, 0)
CHANGE = (T0, "settings")
RESULTS = [
    None, {}, {"verdict": "pass", "written": "2026-12-12T10:45:10", "summary": " ok  "},
    {"verdict": "fail", "written": "2026-12-12T09:15:00", "summary": "1 stick missing"},
    {"verdict": "fail", "written": "2026-12-12 09:15", "summary": ""},
    {"verdict": "pass", "written": "2026-12-12T10:30:00", "summary": "same second"},
    {"verdict": "pass", "written": "2026-12-12T10:29:59.999999", "summary": "just before"},
    {"verdict": "pass", "written": "2026-12-12T09:00:00+00:00", "summary": "aware"},
    {"verdict": "pass", "written": "2026-12-12T09:00:00Z", "summary": "aware z"},
    {"verdict": "pass", "written": "garbage", "summary": "bad time"},
    {"verdict": "pass", "written": "", "summary": "empty time"},
    {"verdict": "pass", "summary": "no time"},
    {"summary": "only a summary", "written": "2026-12-12T11:00:00"},
    {"verdict": None, "written": "2026-12-12", "summary": None},
    {"verdict": "pass", "written": "20261212T080000", "summary": "basic"},
    {"verdict": "pass", "written": "2026-12-12T08", "summary": "hour only"},
    {"verdict": "pass", "written": "2026-02-30T08:00:00", "summary": "no such day"},
    {"verdict": "pass", "written": "2026-12-12T24:00:00", "summary": "hour 24"},
    {"verdict": "pass", "written": "2026-12-12T08:00:00.5", "summary": "fraction"},
]
out["tester_result"] = []
for result in RESULTS:
    for change in (CHANGE, None):
        with_link(Link(result=result, change=change))
        got, lines = logged(B.tester_result)
        out["tester_result"].append({"result": result, "change": change[0].isoformat() if change else None,
                                     "answer": [None if got[0] is None else list(got[0]), got[1], got[2]],
                                     "log": lines})
for fail in (("result",), ("change",)):
    with_link(Link(result=RESULTS[3], change=CHANGE, fail=fail))
    got, lines = logged(B.tester_result)
    out["tester_result"].append({"result": RESULTS[3], "change": CHANGE[0].isoformat(), "fail": fail[0],
                                 "answer": [None if got[0] is None else list(got[0]), got[1], got[2]],
                                 "log": lines})
with_link(None)
got, lines = logged(B.tester_result)
out["tester_result"].append({"result": None, "change": None, "no_link": True,
                             "answer": [None if got[0] is None else list(got[0]), got[1], got[2]], "log": lines})

out["tester_path"] = []
for label, link in [("link", Link()), ("none", Link(path=None)), ("raises", Link(fail=("path",))), ("no_link", None)]:
    with_link(link)
    got, lines = logged(B.tester_path)
    out["tester_path"].append({"label": label, "path": got, "log": lines, "present": B.tester_link_present()})

out["tester_path_problem"] = []
for label, link in [("link", Link()), ("none", Link(path=None)), ("no_link", None)]:
    with_link(link)
    for paths in ([r"C:\Old\Gremlin Input Tester.exe"], [TESTER], [], [r"C:\Old\Gremlin Input Tester.exe", TESTER]):
        out["tester_path_problem"].append({"label": label, "paths": paths, "result": B.tester_path_problem(paths)})

out["launch_tester"] = []
for label, link, fresh in [
    ("started", Link(launch=""), False), ("message", Link(launch="not built"), False),
    ("fresh", Link(launch=""), True), ("raises", Link(fail=("launch",)), False), ("no_link", None, False),
]:
    with_link(link)
    got, lines = logged(lambda f=fresh: B.launch_tester(f))
    out["launch_tester"].append({"label": label, "fresh": fresh, "answer": list(got), "log": lines,
                                 "calls": link.calls if link else None})

# --------------------------------------------------------------- the process checks
IMAGES = [r"C:\Games\Sim.exe", r"D:\Other\Sim.exe", r"c:\games\RACE.exe", r"E:\Race.exe", r"E:\race.EXE", ""]
process_paths.running_images = lambda: list(IMAGES)
GAME_LISTS = [
    [["Sim", r"C:\Games\Sim.exe"], ["Race", r"C:\Games\Race.exe"]],
    [["Sim", r"C:\Games\Sim.exe"]],
    [],
    [["x", ""]],
]
out["images"] = IMAGES
out["game_path_problems"] = [{"games": g, "result": B.game_path_problems([tuple(x) for x in g])} for g in GAME_LISTS]

SIM = r"C:\Games\Sim.exe"
PROGRAMS = [
    (SIM, datetime.datetime(2026, 12, 12, 9, 0, 0)),
    (r"D:\Other\Sim.exe", datetime.datetime(2026, 12, 12, 9, 5, 0)),
    (TESTER, datetime.datetime(2026, 12, 12, 8, 15, 0)),
    (r"c:\games\sim.exe", datetime.datetime(2026, 12, 12, 7, 45, 0)),
    (r"C:\Games\Late.exe", datetime.datetime(2026, 12, 12, 11, 0, 0)),
    (r"C:\Games\Unknown.exe", None),
]
asked = []


def fake_programs(names=None):
    asked.append(None if names is None else list(names))
    wanted = None if names is None else {process_paths._name(n) for n in names if n}
    if wanted is not None and not wanted:
        return []
    return [(p, s) for p, s in PROGRAMS if wanted is None or process_paths._name(p) in wanted]


process_paths.running_programs = fake_programs
out["programs"] = [[p, s.isoformat() if s else None] for p, s in PROGRAMS]
STALE = [
    ("link", Link(change=CHANGE), [["Sim", SIM], ["Late", r"C:\Games\Late.exe"], ["T", TESTER]]),
    ("link_no_games", Link(change=CHANGE), []),
    ("link_empty_paths", Link(change=CHANGE), [["x", ""]]),
    ("no_change", Link(change=None), [["Sim", SIM]]),
    ("change_raises", Link(change=CHANGE, fail=("change",)), [["Sim", SIM]]),
    ("no_link", None, [["Sim", SIM]]),
    ("tester_missing", Link(change=CHANGE, path=None), [["T", TESTER], ["Sim", SIM]]),
]
out["stale_programs"] = []
for label, link, games in STALE:
    with_link(link)
    asked.clear()
    got, lines = logged(lambda g=games: B.stale_programs([tuple(x) for x in g]))
    out["stale_programs"].append({"label": label, "games": games, "answer": [got[0], got[1]], "log": lines,
                                  "asked": [a[:] if a else a for a in asked]})

# ----------------------------------------------------- window size and divider share
cfg = config.Configuration()
hidhide_setup.ensure_options()
out["window"] = []
for w, h, split, splits in [
    (900, 700, 600, None), (480, 360, 150, '{"hardwareHide": 0.4}'), (8000, 8000, 850, "{}"),
    (720, 640, 600, "not json"), (720, 640, 300, "[1, 2]"), (720, 640, 300, '{"hardwareHide": "0.25"}'),
    (720, 640, 300, '{"hardwareHide": "x"}'), (720, 640, 300, '{"hardwareHide": null}'),
    (720, 640, 300, '{"hardwareHide": true}'), (720, 640, 300, '{"other": 0.9}'),
    (720, 640, 300, '{"hardwareHide": 0.123456}'),
]:
    cfg.set(hidhide_setup.CFG_SECTION, hidhide_setup.CFG_GROUP, hidhide_setup.CFG_WINDOW_W, w)
    cfg.set(hidhide_setup.CFG_SECTION, hidhide_setup.CFG_GROUP, hidhide_setup.CFG_WINDOW_H, h)
    cfg.set(hidhide_setup.CFG_SECTION, hidhide_setup.CFG_GROUP, hidhide_setup.CFG_SPLIT, split)
    window_placement._ensure()
    if splits is not None:
        cfg.set(window_placement.SECTION, window_placement.GROUP, window_placement.KEY_SPLITS, splits)
    out["window"].append({"width": w, "height": h, "split": split, "splits": splits,
                          "answer": [B.window_width(), B.window_height(), B.split_share()]})

out["save_window_size"] = []
for w, h in [(1000, 800), (500, 400)]:
    B.save_window_size(w, h)
    out["save_window_size"].append({"width": w, "height": h, "stored": [
        cfg.value(hidhide_setup.CFG_SECTION, hidhide_setup.CFG_GROUP, hidhide_setup.CFG_WINDOW_W),
        cfg.value(hidhide_setup.CFG_SECTION, hidhide_setup.CFG_GROUP, hidhide_setup.CFG_WINDOW_H)]})
out["save_split"] = []
cfg.set(window_placement.SECTION, window_placement.GROUP, window_placement.KEY_SPLITS, '{"zed": 0.5, "a": 1}')
for share in [0.4, 0.123456, 0.00005, 0.99995, 0.5, 1.0, 0.33335]:
    B.save_split_share(share)
    out["save_split"].append({"share": share, "stored": cfg.value(
        window_placement.SECTION, window_placement.GROUP, window_placement.KEY_SPLITS)})

# ------------------------------------------------------------ access denied
out["access_denied"] = []
for code in (0, 5, 32, -1):
    hh.last_open_error = lambda c=code: c
    out["access_denied"].append([code, B.access_denied()])

# ------------------------------------------------ the photos a scan forgets
PHOTOS = {"HID\\A\\1": "a.png", "HID\\B\\2": "b.png", "hid\\c\\3": "c.png", "HID\\D\\4": "d.png"}
LINKS = {"HID\\D\\4": "Some Stick"}
SCAN = [
    [{"instanceIds": ["HID\\A\\1"], "instanceId": "HID\\A\\1"}],
    [{"instanceId": "hid\\b\\2"}],
    [{"instanceIds": [], "instanceId": "HID\\C\\3"}],
    [{"instanceIds": None, "instanceId": None}, {"instanceId": ""}],
    [],
]
out["forget_unlisted_photos"] = []
for rows in SCAN:
    hidhide_setup.save_photos(dict(PHOTOS))
    hidhide_setup.save_links(dict(LINKS))
    handler.lines.clear()
    B.forget_unlisted_photos(rows)
    out["forget_unlisted_photos"].append({
        "photos": PHOTOS, "links": LINKS, "rows": rows, "after": hidhide_setup.load_photos(), "log": handler.lines[:]})

# ------------------------------------------------------- the Reset Devices check
PARENTS = {
    "HID\\VID_046D&PID_C216\\1": "USB\\VID_046D&PID_C216\\A1",
    "HID\\VID_046D&PID_C216\\2": "USB\\VID_046D&PID_C216\\A1",
    "HID\\VID_231D&PID_0200\\9": "USB\\VID_231D&PID_0200\\B2",
    "HID\\VIGEM\\1": "USB\\VID_045E&PID_028E\\D4",
    "USB\\VID_045E&PID_028E\\D4": "ROOT\\ViGEmBus\\0000",
    "ROOT\\ViGEmBus\\0000": "ROOT\\SYSTEM",
}
DESC = {"ROOT\\ViGEmBus\\0000": "Virtual Gamepad Emulation Bus", "USB\\VID_046D&PID_C216\\A1": "USB Input Device"}
hh._parent_instance = lambda i: PARENTS.get(i, "")
hh._device_description = lambda i: DESC.get(i, "")
RESET_ROWS = [
    ("real", [ROWS[0]]),
    ("gaming_only_filter", [ROWS[1]]),
    ("none_gaming", [ROWS[1], ROWS[2]]),
    ("vigem_only", [{"instanceId": "HID\\VIGEM\\1", "instanceIds": ["HID\\VIGEM\\1"], "name": "Xbox", "gamingIds": ["HID\\VIGEM\\1"]}]),
    ("empty", []),
    ("no_gaming_key", [ROWS[2], {"instanceId": "HID\\VID_231D&PID_0200\\9", "instanceIds": ["HID\\VID_231D&PID_0200\\9"], "name": "VKB"}]),
]
out["parents"] = PARENTS
out["descriptions"] = DESC
out["reset_available"] = [{"label": label, "rows": rows, "result": B.reset_available(rows)} for label, rows in RESET_ROWS]

OUT.write_text(json.dumps(out, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
print(f"wrote {OUT}")
