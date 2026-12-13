# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Computes the expected results for the Rust `hidhide_setup` tests (J1-G).

python test/golden_files/make_hidhide_setup_expected.py <repo root> test/golden_files/hidhide_setup_expected.json
(run with a temporary USERPROFILE; it sets one itself; no driver, registry or real
configuration file is touched: gremlin/hidhide_setup.py runs over a dict-backed
Configuration, a fake driver and a fake Input Tester link).

Writes: the options `ensure_options` registers (and what it logs when registering fails);
the readers and writers of the saved setup (games, photos, links, list mode, hidden devices,
cloak, start, gaming-only, managed) with the text stored; `settings_error` after a failed
write; `forget_devices` and `forget_unlisted_photos`; `apply_on_start` and `apply_saved_list`
over scripted driver states (every driver call, the stored settings, the log lines, the
Input Tester link's calls); `file_url` over text paths and `card_photo`'s URL reading."""

import json
import logging
import os
import pathlib
import sys
import tempfile
import types

ROOT = pathlib.Path(sys.argv[1])
OUT = pathlib.Path(sys.argv[2])
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="hhs-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import hidhide_setup as hs  # noqa: E402
from gremlin.types import PropertyType  # noqa: E402


class FakeConfig:
    def __init__(self):
        self.data = {}
        self.registered = []
        self.fail_register = False
        self.fail_set = False

    def register(self, section, group, name, ptype, initial, description, props, expose):
        if self.fail_register:
            raise RuntimeError("register boom")
        key = (section, group, name)
        self.registered.append([section, group, name, ptype.name, initial, description,
                                props, expose])
        self.data.setdefault(key, initial)

    def value(self, section, group, name):
        return self.data[(section, group, name)]

    def set(self, section, group, name, value):
        if self.fail_set:
            raise OSError("disk full")
        self.data[(section, group, name)] = value


cfg = FakeConfig()
hs.config = types.SimpleNamespace(Configuration=lambda: cfg)

log_lines = []
hs._hh_log = lambda message, level=logging.DEBUG: log_lines.append(
    [logging.getLevelName(level), message])


class SysLog(logging.Handler):
    def emit(self, record):
        log_lines.append([record.levelname, record.getMessage()])


logging.getLogger("system").addHandler(SysLog())
logging.getLogger("system").setLevel(logging.DEBUG)


def fresh(**data):
    global cfg
    cfg = FakeConfig()
    log_lines.clear()
    hs.clear_settings_error()
    hs.ensure_options()
    cfg.registered.clear()
    log_lines.clear()
    for key, value in data.items():
        section, group, name = key.split("|")
        cfg.data[(section, group, name)] = value


def cfg_dump():
    return {"|".join(k): v for k, v in sorted(cfg.data.items())}


out = {}

# ------------------------------------------------------------------ ensure_options
cfg = FakeConfig()
hs.ensure_options()
out["options"] = cfg.registered
cfg = FakeConfig()
cfg.fail_register = True
log_lines.clear()
hs.ensure_options()
out["options_fail_log"] = [list(x) for x in log_lines]
out["defaults"] = {}
cfg = FakeConfig()
hs.ensure_options()
out["defaults"] = {"|".join(k): v for k, v in sorted(cfg.data.items())}

# --------------------------------------------------------------------- games
GAMES_RAW = [
    "[]", "", "not json", "{}", "[1, 2]",
    '[{"path": "C:\\\\g\\\\Zeta.exe"}, {"name": "alpha", "path": "D:\\\\a.b.exe"}, '
    '{"name": "Beta", "path": ""}, {"name": "x"}, "str", {"path": "  E:\\\\sp.exe  "}]',
    '[{"name": "\\u00c4pfel", "path": "C:\\\\x\\\\\\u00e4.exe"}, {"name": "apple", "path": "C:\\\\y.exe"}]',
    '[{"name": "Dup", "path": "C:\\\\d.exe"}, {"name": "dup", "path": "C:\\\\e.exe"}]',
    '[{"path": "C:\\\\nodot"}, {"path": "C:\\\\dir\\\\.hidden"}, {"path": "C:\\\\trail."}]',
    "NaN", "[NaN]", '[{"name": 5, "path": 6}]',
]
out["load_games"] = []
for raw in GAMES_RAW:
    fresh(**{"display|hidhide|games": raw})
    out["load_games"].append({"raw": raw, "result": hs.load_games()})
out["save_games"] = []
for rows in [[], [{"name": "A", "path": "C:\\a.exe"}],
             [{"name": "\u00c4pfel \u20ac", "path": "C:\\x\\\u00e4.exe"},
              {"name": 'q"uote', "path": "C:\\back\\slash.exe"}]]:
    fresh()
    hs.save_games(rows)
    out["save_games"].append({"rows": rows, "stored": cfg.data[("display", "hidhide", "games")],
                              "log": [list(x) for x in log_lines]})
fresh()
cfg.fail_set = True
hs.save_games([{"name": "A", "path": "C:\\a.exe"}])
out["save_fail"] = {"error": hs.settings_error(), "log": [list(x) for x in log_lines]}
hs.clear_settings_error()
out["save_fail"]["cleared"] = hs.settings_error()

# ------------------------------------------------------ photos, links, forgetting
DICTS = ["{}", "", "bad", "[]", '{"A": "x", "b": "", "": "y", "c": 5}', '"str"',
         '{"HID\\\\X": "p1", "hid\\\\y": "p2"}']
out["load_dicts"] = []
for raw in DICTS:
    fresh(**{"display|hidhide|photos": raw, "display|hidhide|module-links": raw})
    out["load_dicts"].append({"raw": raw, "photos": hs.load_photos(), "links": hs.load_links()})
out["save_dicts"] = []
for rows in [{}, {"A": "x", "\u00e4": "\u20ac"}]:
    fresh()
    hs.save_photos(rows)
    hs.save_links(rows)
    out["save_dicts"].append({"rows": rows, "photos": cfg.data[("display", "hidhide", "photos")],
                              "links": cfg.data[("display", "hidhide", "module-links")]})

out["forget_devices"] = []
for gone, photos, links in [
    (["Gone"], {"HID\\A": "p", "HID\\B": "q"}, {"hid\\a": "Gone", "HID\\B": "Kept"}),
    ([], {"HID\\A": "p"}, {"HID\\A": "Kept"}),
    (["Gone"], {}, {"HID\\A": "Gone"}),
    (["Gone", "Gone2"], {"X": "p", "Y": "q"}, {"x": "Gone", "Y": "Gone2", "Z": "Kept"}),
]:
    fresh(**{"display|hidhide|photos": json.dumps(photos),
             "display|hidhide|module-links": json.dumps(links)})
    hs.forget_devices(lambda label, gone=gone: label in gone)
    out["forget_devices"].append({
        "gone": gone, "photos": photos, "links": links, "config": cfg_dump(),
        "log": [list(x) for x in log_lines],
    })
out["forget_unlisted"] = []
ROWS = [{"instanceIds": ["HID\\A", "hid\\b"]}, {"instanceId": "HID\\C"}, {"instanceIds": []},
        {"instanceId": ""}]
for photos, links in [
    ({"HID\\A": "p", "HID\\Z": "q", "hid\\c": "r"}, {"HID\\Z": "Linked"}),
    ({"HID\\Z": "q"}, {}),
    ({}, {"HID\\Z": "x"}),
    ({"hid\\b": "p"}, {}),
]:
    fresh(**{"display|hidhide|photos": json.dumps(photos),
             "display|hidhide|module-links": json.dumps(links)})
    hs.forget_unlisted_photos(ROWS)
    out["forget_unlisted"].append({
        "rows": ROWS, "photos": photos, "links": links, "config": cfg_dump(),
        "log": [list(x) for x in log_lines],
    })

# ------------------------------------------------------- the small saved settings
simple = []
for raw in ["", "block", "allow", " BLOCK ", "x"]:
    fresh(**{"display|hidhide|list-mode": raw})
    simple.append(["saved_block_list", raw, hs.saved_block_list()])
for raw in ["", "on", "off", " On ", "yes"]:
    fresh(**{"display|hidhide|cloak": raw})
    simple.append(["saved_cloak", raw, hs.saved_cloak()])
for raw in ["", "on", "off", " ON ", "x"]:
    fresh(**{"display|hidhide|gaming-only": raw})
    simple.append(["saved_gaming_only", raw, hs.saved_gaming_only()])
for raw in ["", "yes", " YES ", "no", "on"]:
    fresh(**{"display|hidhide|managed": raw})
    simple.append(["hidhide_managed", raw, hs.hidhide_managed()])
for raw in [False, True]:
    fresh(**{"global|general|hidhide-on-start": raw})
    simple.append(["start_enabled", raw, hs.start_enabled()])
for raw in ["", "  ", "bad", "[]", "{}", '["A", "", " ", "B"]', '[1, "x"]', '"s"', "null"]:
    fresh(**{"display|hidhide|hidden-devices": raw})
    simple.append(["saved_hidden", raw, hs.saved_hidden()])
out["simple_readers"] = simple

writers = []
for call, arg in [("save_list_mode", True), ("save_list_mode", False), ("save_cloak", True),
                  ("save_cloak", False), ("save_start", True), ("save_start", False),
                  ("save_gaming_only", True), ("save_gaming_only", False),
                  ("mark_managed", None), ("clear_managed", None),
                  ("save_hidden", ["HID\\A", "hid\\a", " ", "", "HID\\B ", "x"]),
                  ("save_hidden", [])]:
    fresh()
    fn = getattr(hs, call)
    fn() if arg is None else fn(arg)
    writers.append({"call": call, "arg": arg, "config": cfg_dump(),
                    "log": [list(x) for x in log_lines]})
out["writers"] = writers

# ------------------------------------------------------------------ apply flows


class Driver:
    def __init__(self, spec):
        self.spec = spec
        self.present = spec.get("present", True)
        self.inverse = spec.get("inverse", False)
        self.active = spec.get("active", False)
        self.calls = []
        self.blacklist = None
        self.whitelist = None

    def driver_present(self):
        self.calls.append(["driver_present"])
        return self.present

    def get_inverse(self):
        self.calls.append(["get_inverse"])
        return self.inverse

    def set_inverse(self, value):
        self.calls.append(["set_inverse", value])
        if self.spec.get("set_inverse_fails"):
            return False
        self.inverse = value
        return True

    def get_active(self):
        self.calls.append(["get_active"])
        return self.active

    def set_active(self, value):
        self.calls.append(["set_active", value])
        self.active = value
        return True

    def set_blacklist(self, ids):
        self.calls.append(["set_blacklist", list(ids)])

    def set_whitelist(self, paths):
        self.calls.append(["set_whitelist", list(paths)])

    def gremlin_exe(self):
        self.calls.append(["gremlin_exe"])
        return self.spec.get("gremlin_exe", "C:\\gremlin\\Gremlin.exe")

    def full_image_name(self, path):
        self.calls.append(["full_image_name", path])
        return self.spec.get("images", {}).get(path, "")


class Link:
    def __init__(self, spec):
        self.spec = spec
        self.calls = []

    def hidhide_changed(self, what):
        self.calls.append(["hidhide_changed", what])
        if self.spec.get("link_fails"):
            raise RuntimeError("link boom")

    def record_hidhide_change(self, what):
        self.calls.append(["record_hidhide_change", what])
        if self.spec.get("link_fails"):
            raise RuntimeError("link boom")


GAMES_SAVED = json.dumps([{"name": "A", "path": "C:\\g\\a.exe"},
                          {"name": "B", "path": "C:\\g\\b.exe"},
                          {"name": "Dup", "path": "c:\\g\\A.exe"}])
IMAGES = {"C:\\g\\a.exe": "\\Device\\HarddiskVolume3\\g\\a.exe",
          "C:\\g\\b.exe": "",
          "c:\\g\\A.exe": "\\Device\\HarddiskVolume3\\g\\A.EXE",
          "C:\\gremlin\\Gremlin.exe": "\\Device\\HarddiskVolume3\\gremlin\\Gremlin.exe"}
SPECS = []


def spec(**kw):
    SPECS.append(kw)


spec()
spec(present=False)
spec(config={"display|hidhide|managed": ""})
spec(config={"display|hidhide|managed": "yes"})
spec(config={"display|hidhide|managed": "yes", "display|hidhide|games": GAMES_SAVED},
     images=IMAGES)
spec(config={"display|hidhide|managed": "yes", "display|hidhide|games": GAMES_SAVED,
             "display|hidhide|list-mode": "block"}, images=IMAGES, inverse=False)
spec(config={"display|hidhide|managed": "yes", "display|hidhide|games": GAMES_SAVED,
             "display|hidhide|list-mode": "allow"}, images=IMAGES, inverse=True)
spec(config={"display|hidhide|managed": "yes", "display|hidhide|games": GAMES_SAVED,
             "display|hidhide|list-mode": "block"},
     images={"C:\\g\\a.exe": "\\Device\\HarddiskVolume3\\gremlin\\Gremlin.exe",
             "C:\\gremlin\\Gremlin.exe": "\\Device\\HarddiskVolume3\\gremlin\\Gremlin.exe"},
     inverse=True)
spec(config={"display|hidhide|managed": "yes"}, images={}, inverse=False)
spec(config={"display|hidhide|managed": "yes", "display|hidhide|games": GAMES_SAVED,
             "display|hidhide|list-mode": "block"}, images=IMAGES, set_inverse_fails=True)
spec(config={"display|hidhide|managed": "yes", "display|hidhide|hidden-devices":
             '["HID\\\\A", "HID\\\\B"]', "display|hidhide|cloak": "on"}, images=IMAGES)
spec(config={"display|hidhide|managed": "yes", "display|hidhide|cloak": "off"},
     images=IMAGES, active=True)
spec(config={"display|hidhide|managed": "yes", "display|hidhide|cloak": "on"},
     images=IMAGES, active=True)
spec(config={"display|hidhide|managed": "yes"}, images=IMAGES, link=None)
spec(config={"display|hidhide|managed": "yes"}, images=IMAGES, link_fails=True)
spec(config={"display|hidhide|managed": "yes"}, images=IMAGES, gremlin_exe="")
spec(config={"display|hidhide|managed": "yes", "display|hidhide|list-mode": "block"},
     images=IMAGES, gremlin_exe="")
spec(config={"display|hidhide|managed": "yes", "display|hidhide|games": GAMES_SAVED,
             "display|hidhide|list-mode": "block"}, images=IMAGES, fail_set=True)

out["apply_saved_list"] = []
out["apply_on_start"] = []
for which in ("apply_saved_list", "apply_on_start"):
    for sp in SPECS:
        starts = [False, True] if which == "apply_on_start" else [None]
        for start in starts:
            data = dict(sp.get("config", {}))
            if start is not None:
                data["global|general|hidhide-on-start"] = start
            fresh(**data)
            cfg.fail_set = sp.get("fail_set", False)
            drv = Driver(sp)
            hs.driver_present = drv.driver_present
            hs.get_inverse, hs.set_inverse = drv.get_inverse, drv.set_inverse
            hs.get_active, hs.set_active = drv.get_active, drv.set_active
            hs.set_blacklist, hs.set_whitelist = drv.set_blacklist, drv.set_whitelist
            hs._gremlin_exe, hs._full_image_name = drv.gremlin_exe, drv.full_image_name
            link = Link(sp)
            hs.tester_link = (lambda link=link: None) if "link" in sp else (lambda link=link: link)
            getattr(hs, which)()
            out[which].append({
                "spec": sp, "start": start, "config": cfg_dump(),
                "driver_calls": drv.calls, "link_calls": link.calls,
                "log": [list(x) for x in log_lines], "error": hs.settings_error(),
            })

# -------------------------------------------------------------- file_url, card_photo
from PySide6 import QtCore  # noqa: E402

urls = []
for text in ["file:///C:/Users/x/a.png", "file:///C:/Users/x/a%20b%23c.png", "file://server/share/a.png",
             "file:///C:/Users/x/%C3%A4.png", "file:C:/a.png", "file:///C:/a.png?x=1#frag",
             "FILE:///C:/a.png", "http://x/a.png", "C:\\a.png", "file:///", "file:", "file:///C:/a b.png",
             "file:///c%3A/a.png", "file://localhost/C:/a.png",
             # odd URLs (RM-B, R18): invalid escapes, bad hosts, bytes that are not UTF-8, ports,
             # user info, empty and relative forms, back slashes, spaces around
             "file:///C:/a%zz.png", "file:///C:/a%.png", "file:///C:/a%2", "file://host/", "file://server",
             "file://LOCALHOST/C:/a.png", "file:/C:/a.png", "file:////server/share/a.png",
             "file:///C:/a%2Fb.png", "file:///C:/a%00b.png", "file://[::1]/a.png", "file://ho st/a.png",
             "file:///%E4.png", "file://user@host/a.png", "file://host:80/a.png", "file:///C:\\a.png",
             "file:C%3A/a.png", "file:///C:/\u00e4.png", "file://server/share/%C3%A4.png",
             " file:///C:/a.png", "file:///C:/a.png ", "file:///C:/a b?q#f", "file:relative/a.png",
             "file://", "file:///C|/a.png", "file:///1:/a.png", "file://SERVER/Share/A.png",
             "file:///C:/a%23b%3Fc.png", "file://server./a.png", "file://xn--bcher-kva/a.png",
             "file://B\u00fccher/a.png"]:
    urls.append([text, QtCore.QUrl(text).toLocalFile()])
out["to_local_file"] = urls

uris = []
import urllib.parse as _up  # noqa: E402

for text in ["C:\\Users\\x\\a.png", "C:\\Users\\x y\\a b.png", "D:\\\u00e4\\\u20ac#%?&=+.png",
             "\\\\server\\share\\dir\\a.png", "C:\\a\\b'c(d).png", "C:\\~x\\a;b,c.png", "C:\\"]:
    uris.append([text, pathlib.PureWindowsPath(text).as_uri()])
out["as_uri"] = uris

OUT.parent.mkdir(parents=True, exist_ok=True)
OUT.write_text(json.dumps(out, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
print("wrote", OUT)
