# ruff: noqa: ANN401
"""Generate golden.json for device_library_window.rs (from device_library_model.py).

Run from the repo root with the Poetry Python and a temporary USERPROFILE:
  USERPROFILE=<tmp> python
    native/crates/ui/src/device_library_window/testdata/gen_golden.py
Writes golden.json next to this script. It has two parts:
  "functions": one case per pure helper (name, input, expected output);
  "scenarios": library states with a list of model operations; after each one the
               model's rows, details, selection, status and other reads are recorded.
Nothing here touches the real Library, vJoy or any device: the model runs over a fake
owner namespace, with its background size measure turned off.
"""

from __future__ import annotations

import copy
import importlib.util
import json
import sys
import types
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[5]
sys.path.insert(0, str(ROOT))

from PySide6 import QtCore  # noqa: E402

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin.ui import device_library_model as dlm  # noqa: E402

_app = QtCore.QCoreApplication.instance() or QtCore.QCoreApplication([])

_spec = importlib.util.spec_from_file_location(
    "dl_fake", ROOT / "test" / "unit" / "device_library_LU_fake_smoke.py"
)
assert _spec and _spec.loader
_fake = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(_fake)

KEYBOARD = "{6F1D2B61-D5A0-11CF-BFC7-444553540000}"


def setup(key: Any, device: Any, name: Any, **kw: Any) -> Any:
    return _fake._setup(
        key, device, name, kw.pop("created", "2026-10-02T14:20:00"), **kw
    )


def dev(
    key: Any,
    name: Any,
    state: Any = "connected",
    guid: Any = "",
    module: Any = "",
    setups: Any = None,
    **kw: Any,
) -> Any:
    out = {
        "key": key,
        "name": name,
        "description": kw.pop("description", ""),
        "state": state,
        "guid": guid,
        "module": module,
        "setups": setups or [],
    }
    out.update(kw)
    return out


def twins_state() -> Any:
    return [
        dev(
            "dev-1",
            "Stick",
            guid="{AAAA1111-2222}",
            module="stick",
            setups=[
                setup("set-1", "dev-1", "One", origin="autosave", own=False, reason=""),
                setup("set-2", "dev-1", "Two", origin="autosave", own=True),
            ],
            description="first twin",
        ),
        dev(
            "dev-2",
            "STICK",
            state="not_connected",
            guid="{bbbb-2222}",
            seen="2026-11-02T08:09:10",
        ),
        dev("dev-3", "Stick", state="deleted", guid=""),
        dev("dev-4", "Keyboard", guid=KEYBOARD, builtIn=True, module="keyboard"),
        dev("dev-5", "keyboard", guid="", builtIn=True, state="not_connected"),
        dev(
            "dev-6",
            "Mouse",
            guid="{mouse}",
            builtIn=True,
            state="connected",
            setups=[
                setup("set-3", "dev-6", "Mouse thing", origin="pack", reason=""),
            ],
        ),
        dev(
            "dev-7",
            "Zeta pad",
            state="deleted",
            guid="{zzzz}",
            ownName="Zeta",
            module="zeta",
        ),
        dev("dev-8", "Plain", state="weird_state", guid="{12-34}"),
    ]


def odd_setups_state() -> Any:
    full = [
        "setup",
        "setup_damaged",
        "device_map",
        "appearance",
        "calibration",
        "bindings",
    ]
    return [
        dev(
            "dev-1",
            "Odd",
            guid="{O1}",
            module="odd",
            setups=[
                setup(
                    "set-1",
                    "dev-1",
                    "All parts",
                    holds=full,
                    profiles=[
                        {
                            "name": "A.xml",
                            "path": "C:/a/A.xml",
                            "modes": ["Default", "Alt"],
                            "actions": 1,
                        },
                        {
                            "name": "B.xml",
                            "path": "C:/a/B.xml",
                            "modes": ["Default", "Third"],
                            "actions": 0,
                        },
                        {"name": "C.xml", "path": "C:/a/C.xml", "actions": None},
                        {"name": "D.xml", "modes": [], "actions": 2},
                        {"path": "x"},
                    ],
                    vjoys={"10": 2, "2": 1, "3": 0},
                ),
                setup("set-2", "dev-1", "No holds", holds=[]),
                setup(
                    "set-3", "dev-1", "Bindings only no profiles", holds=["bindings"]
                ),
                setup(
                    "set-4",
                    "dev-1",
                    "Auto own",
                    origin="autosave",
                    own=True,
                    reason="why",
                    created="2026-10-02T14:20:59",
                ),
                setup(
                    "set-5", "dev-1", "Auto not own named", origin="autosave", own=False
                ),
                setup("set-6", "dev-1", "", origin="autosave", own=False, reason=""),
                setup(
                    "set-7",
                    "dev-1",
                    "Pack why",
                    origin="pack",
                    reason="From file.gmap",
                    created="",
                    history=[
                        {"at": "", "text": "x"},
                        {"text": "no at"},
                        {"at": "2026-01-01T00:00:00", "text": "ü"},
                    ],
                ),
                setup("set-8", "dev-1", "Mystery", origin="mystery"),
            ],
            description="d\u00e9j\u00e0 vu",
        ),
        dev("dev-2", "Empty", state="not_connected", module="", guid="{E}"),
    ]


ODD_VALUES = [
    None,
    True,
    False,
    0,
    3,
    1.5,
    1.0,
    1e16,
    1.5e-07,
    [1, "a", None],
    {"k": [True, 2.5], "s": "it's"},
    "it's",
]


def odd_types_state() -> Any:
    """Fields holding values of every JSON type, so str() of each is checked."""
    out = []
    for i, odd in enumerate(ODD_VALUES):
        key = f"dev-{i}"
        out.append(
            dev(
                key,
                odd,
                state="connected"
                if i % 3 == 0
                else ("not_connected" if i % 3 == 1 else None),
                guid=odd if i % 2 else "{AB%d}" % i,
                module=odd if i % 4 == 0 else "",
                description=odd,
                seen=odd,
                setups=[
                    setup(
                        f"set-{i}",
                        key,
                        odd,
                        origin="autosave" if i % 2 else "pack",
                        own=odd,
                        reason=odd,
                        description=odd,
                        holds=["bindings", "setup"],
                        profiles=[
                            {
                                "name": odd,
                                "modes": ["M", odd] if isinstance(odd, str) else ["M"],
                                "actions": odd if not isinstance(odd, str) else 2,
                            }
                            if not isinstance(odd, (list, dict))
                            else {"name": odd, "actions": 2}
                        ],
                        vjoys={
                            "1": odd if not isinstance(odd, (list, dict)) else 1,
                            "2": 1.0,
                            "3": True,
                        },
                        history=[
                            {
                                "at": odd
                                if isinstance(odd, str) or odd is None
                                else "",
                                "text": odd,
                            }
                        ],
                    )
                ],
            )
        )
    out.append(dev("dev-ok", "plain", setups=[]))
    return out


def empty_state() -> Any:
    return []


def sample_state() -> Any:
    return _fake.sample_devices()


def search_map(devs: Any) -> Any:
    keys = [d["key"] for d in devs] + [s["key"] for d in devs for s in d["setups"]]
    first_setup = next((s["key"] for d in devs for s in d["setups"]), "none")
    first_dev = devs[0]["key"] if devs else "none"
    return {
        "a": keys[:3],
        "dev": [first_dev],
        "set": [first_setup],
        "all": keys,
        "unknown": ["nope-1"],
        "empty": [],
    }


class FakeLib:
    """The owner namespace's library part, with its optional readers."""

    def __init__(self, state: Any, scenario: Any) -> None:
        self.devs = state
        self.sc = scenario
        self.noted = []

    def devices(self) -> Any:
        return copy.deepcopy(self.devs)

    def settings(self) -> Any:
        if self.sc.get("settings_fail"):
            raise RuntimeError("no settings")
        return dict(self.sc["settings"])

    def search(self, text: Any) -> Any:
        if text == "fail":
            raise RuntimeError("search failed")
        return list(self.sc["search"].get(text, []))

    def size_bytes(self) -> Any:
        return 0

    def set_settings(self, values: Any) -> None:
        self.sc["set_settings"].append(values)

    def inputs(self, key: Any) -> Any:
        if key in self.sc.get("inputs_fail", []):
            raise RuntimeError("inputs")
        return self.sc["inputs"].get(key)

    def photo(self, key: Any) -> Any:
        if key in self.sc.get("photo_fail", []):
            raise RuntimeError("photo")
        return self.sc["photos"].get(key)

    def device_photo(self, folder: Any) -> Any:
        if folder in self.sc.get("thumb_fail", []):
            raise RuntimeError("thumb")
        return self.sc["thumbs"].get(folder)

    def note_seen(self, changed: Any) -> None:
        self.noted.append(list(changed))


class FakeNoReaders:
    def __init__(self, base: Any) -> None:
        self._b = base

    def devices(self) -> Any:
        return self._b.devices()

    def settings(self) -> Any:
        return self._b.settings()

    def search(self, text: Any) -> Any:
        return self._b.search(text)

    def size_bytes(self) -> Any:
        return 0


def make_model(state: Any, scenario: Any) -> Any:
    lib = FakeLib(state, scenario)
    library = FakeNoReaders(lib) if scenario.get("no_readers") else lib
    prof = types.SimpleNamespace(
        open_profile_row=lambda guids, flag: scenario.get("open_row"),
        saved_profiles_using=lambda guids, path: scenario.get("saved_rows", []),
    )
    api = types.SimpleNamespace(library=library, profiles=prof, vjoy_ids=lambda: [1])
    model = dlm.DeviceLibraryModel(api=api, watch_devices=False)
    model._measure = lambda: None  # no size thread
    return model, lib


def snapshot(model: Any) -> Any:
    return {
        "rows": copy.deepcopy(model.rows),
        "selected": model.selected,
        "selectedKeys": list(model.selectedKeys),
        "details": copy.deepcopy(model.details),
        "filters": dict(model.filters),
        "searchText": model.searchText,
        "statusText": model.statusText,
        "folderText": model.folderText,
        "sticks": model.connectedSticks(),
    }


def run_step(model: Any, lib: Any, step: Any) -> Any:
    op = step["op"]
    note = None
    if op == "refresh":
        if "devices" in step:
            lib.devs = copy.deepcopy(step["devices"])
        before = len(lib.noted)
        model.refresh()
        if len(lib.noted) > before:
            note = lib.noted[-1]
    elif op == "toggleOpen":
        model.toggleOpen(step["key"])
    elif op == "setAllOpen":
        model.setAllOpen(step["on"])
    elif op == "select":
        model.select(step["key"])
    elif op == "pick":
        model.pick(step["key"], step["how"])
    elif op == "setFilter":
        model.setFilter(step["name"], step["on"])
    elif op == "setSearch":
        model.setSearch(step["text"])
    elif op == "busy":
        model._busy = step["on"]
    elif op == "size":
        model._take_size(step["value"])
    else:
        raise ValueError(op)
    out = snapshot(model)
    out["noteSeen"] = note
    return out


def queries(model: Any, state: Any) -> Any:
    keys = (
        [d["key"] for d in state]
        + [s["key"] for d in state for s in d["setups"]]
        + ["nope"]
    )
    finds = []
    for name, guid in [
        ("Stick", ""),
        ("", "{aaaa1111-2222}"),
        ("", "AAAA11112222"),
        ("x", "{BBBB-0002}"),
        ("Left throttle", ""),
        ("Left throttle", "{zzz}"),
        ("", ""),
        ("Nope", "nope"),
        ("Keyboard", ""),
        ("Mouse", "{MOUSE}"),
        ("", "{12-34}"),
    ]:
        finds.append({"name": name, "guid": guid, "key": model.findDevice(name, guid)})
    return {
        "find": finds,
        "newest": {k: model.newestSetup(k) for k in keys},
        "target": {k: list(model._target(k)) for k in keys},
        "shown": {k: model._shown(k) for k in keys},
        "deviceTarget": {k: model.deviceTarget(k) for k in keys},
        "kind": {k: model._kind(k) for k in keys},
    }


def steps_for(state: Any) -> Any:
    devs = state
    dkeys = [d["key"] for d in devs]
    skeys = [s["key"] for d in devs for s in d["setups"]]
    steps = [{"op": "refresh"}, {"op": "size", "value": 50_000_000}]
    for k in dkeys[:3] + skeys[:2]:
        steps.append({"op": "select", "key": k})
    for k in dkeys[:2]:
        steps.append({"op": "toggleOpen", "key": k})
    steps += [{"op": "setAllOpen", "on": True}, {"op": "setAllOpen", "on": False}]
    for name in ("connected", "not_connected", "deleted", "autosaves", "bogus"):
        steps.append({"op": "setFilter", "name": name, "on": False})
    steps.append({"op": "setAllOpen", "on": True})
    for name in ("connected", "not_connected", "deleted", "autosaves"):
        steps.append({"op": "setFilter", "name": name, "on": True})
    for text in ("a", "  dev  ", "set", "all", "unknown", "empty", "fail", ""):
        steps.append({"op": "setSearch", "text": text})
    steps.append({"op": "setSearch", "text": "a"})
    steps.append({"op": "refresh"})
    steps.append({"op": "setSearch", "text": ""})
    # Selection: toggle, range, mixed kinds.
    allk = dkeys + skeys
    steps.append({"op": "select", "key": ""})
    steps.append({"op": "pick", "key": dkeys[0] if dkeys else "x", "how": "toggle"})
    for how in ("toggle", "range"):
        for k in allk[:6] + ["nope"]:
            steps.append({"op": "pick", "key": k, "how": how})
            steps.append({"op": "pick", "key": k, "how": how})
    steps.append({"op": "select", "key": skeys[0] if skeys else "x"})
    for k in skeys[::-1][:3]:
        steps.append({"op": "pick", "key": k, "how": "range"})
        steps.append({"op": "pick", "key": k, "how": "toggle"})
    steps.append({"op": "pick", "key": dkeys[-1] if dkeys else "x", "how": "toggle"})
    steps.append({"op": "pick", "key": "k", "how": "other"})
    # Refresh after the selected things go away.
    steps.append({"op": "select", "key": skeys[0] if skeys else "x"})
    steps.append({"op": "pick", "key": skeys[-1] if skeys else "x", "how": "toggle"})
    steps.append({"op": "busy", "on": True})
    steps.append({"op": "refresh", "devices": []})
    steps.append({"op": "busy", "on": False})
    steps.append({"op": "refresh", "devices": devs[1:]})
    steps.append({"op": "refresh", "devices": []})
    steps.append({"op": "size", "value": -1})
    return steps


VARIANTS = {
    "sample": ("readers", "settings_fail"),
    "twins": ("readers", "no_readers", "failing_readers"),
    "odd_setups": ("readers", "failing_readers"),
    "empty": ("readers",),
    "odd_types": ("readers", "failing_readers"),
}


def scenarios() -> Any:
    out = []
    base = {
        "settings": {"keep": 10, "default_parts": [], "folder": "C:/Lib"},
        "inputs": {},
        "photos": {},
        "thumbs": {},
        "set_settings": [],
    }
    builders = {
        "sample": sample_state,
        "twins": twins_state,
        "odd_setups": odd_setups_state,
        "empty": empty_state,
        "odd_types": odd_types_state,
    }
    for name, build in builders.items():
        for variant in VARIANTS[name]:
            state = build()
            sc = copy.deepcopy(base)
            sc["search"] = search_map(state)
            keys = [d["key"] for d in state] + [
                s["key"] for d in state for s in d["setups"]
            ]
            mods = [str(d["module"]) for d in state if d.get("module")]
            sc["inputs"] = {
                k: {"buttons": i, "axes": 6 - i, "hats": i % 3}
                for i, k in enumerate(keys)
            }
            sc["inputs"][keys[0] if keys else "x"] = {}
            if len(keys) > 1:
                sc["inputs"][keys[1]] = None
            sc["photos"] = {k: f"C:\\ph oto\\{k}.png?t=5" for k in keys[::2]}
            sc["thumbs"] = {
                m: (f"qrc:/{m}.png" if i % 2 else f"C:/pics/{m}.png")
                for i, m in enumerate(mods)
            }
            if variant == "no_readers":
                sc["no_readers"] = True
            if variant == "failing_readers":
                sc["inputs_fail"] = keys[:2]
                sc["photo_fail"] = keys[:2]
                sc["thumb_fail"] = mods[:1]
            if variant == "settings_fail":
                sc["settings_fail"] = True
            steps = steps_for(state)
            model, lib = make_model(copy.deepcopy(state), sc)
            if variant == "settings_fail":
                model._settings = {"keep": 3, "default_parts": [], "folder": "C:/Old"}
            recorded = []
            for step in steps:
                recorded.append(run_step(model, lib, step))
            # A last refresh with the full list, to ask the queries against it.
            lib.devs = copy.deepcopy(state)
            model.refresh()
            sc_out = {k: v for k, v in sc.items() if k != "set_settings"}
            out.append(
                {
                    "name": f"{name}/{variant}",
                    "devices": state,
                    "scenario": sc_out,
                    "steps": steps,
                    "after": recorded,
                    "queries": queries(model, state),
                }
            )
    return out


def functions() -> Any:
    f = []

    def case(name: Any, arg: Any, result: Any) -> Any:
        f.append({"fn": name, "in": arg, "out": result})

    for n in (
        0,
        1,
        1023,
        1024,
        1025,
        1536,
        5120,
        10239,
        10240,
        10752,
        1048575,
        1048576,
        1572864,
        11534336,
        52428800,
        5 * 1024**3,
        1024**3,
        1023 * 1024**2,
        1024**4,
        10 * 1024**4,
        2**62,
        9999,
        10000,
        123456789,
    ):
        case("size_text", n, dlm.size_text(n))
    for n in (0, 1, 2, 11):
        case("count_text", n, dlm._count_text(n))
    for v in (
        "",
        "qrc:/a.png",
        "file:///C:/x.png",
        "http://h/x",
        r"C:\p q\a.png",
        "C:/p/a.png?t=5",
        "/u/a b.png",
        "rel/x.png?",
        "C:/a#b.png?x=1",
        "C:/a/b%c.png",
        "C:/a[1].png",
        "C:/ü/é.png",
        "//srv/share/f.png",
        "C:",
        "a?b?c",
        "?t=1",
    ):
        case("image_url", v, dlm._image_url(v))
    for ch_i in range(0x20, 0x7F):
        p = f"C:/a{chr(ch_i)}b"
        case("file_url", p, QtCore.QUrl.fromLocalFile(p).toString())
    for p in (
        "",
        "C:\\x\\y",
        "C:/ü é/ñ.png",
        "/unix/p",
        "//srv/share/f",
        "rel/p.png",
        "C:",
        "C:/a/",
        "C:\\\\x",
        "a\\b/c",
    ):
        case("file_url", p, dlm.DeviceLibraryModel.fileUrl(None, p))
    for at in ("", None, "2026-10-02T14:20:00", "2026", "ü" * 20, "2026-10-02T14:20"):
        case("date", at, dlm._date(at))
        case("date_time", at, dlm._date_time(at))
    for counts in (
        {},
        None,
        {"buttons": 32, "axes": 6, "hats": 1},
        {"buttons": 1, "axes": 1, "hats": 1},
        {"buttons": 0},
        {"axes": 2, "hats": None},
        {"buttons": "5"},
        {"hats": 0, "axes": 0, "buttons": 0},
    ):
        case("inputs_text", counts, dlm.inputs_text(counts))
    for g in (
        "{AAAA-0001}",
        "",
        None,
        "ab cd-ef_gh!ij",
        "{6F1D2B61-D5A0}",
        "ü12345678901",
        "xyz",
        "ßéǆabcdefg",
        "ﬃxyz12345",
        "ŉǰΐẖ-q",
        "ꭰꭱ ıiİ",
        "٣²Ⅰ½",
        12,
        1.5,
        True,
        False,
        [1, "a"],
        {"k": "v"},
        0,
        *ODD_VALUES,
    ):
        case("short_id", g, dlm._short_id(g))
    for v in ODD_VALUES:
        case("py_str", v, str(v))
    for d in ({"name": o, "guid": "{abc}"} for o in ODD_VALUES):
        case(
            "twin_label",
            {"dev": d, "names": [str(d["name"]).casefold()] * 2},
            dlm._twin_label(d, [str(d["name"]).casefold()] * 2),
        )
    for v in (
        {
            "1": 1.0,
            "2": True,
            "3": False,
            "4": 1.5,
            "5": None,
            "6": "x",
            "7": [1],
            "8": 0,
        },
        {"1": 1},
    ):
        case("vjoy_text", v, dlm._vjoy_text(v))
    for counts in (
        {"buttons": 2.7, "axes": True, "hats": 1.0},
        {"buttons": "7", "axes": False},
    ):
        case("inputs_text", counts, dlm.inputs_text(counts))
    names = ["stick", "stick", "other"]
    for d in (
        {"name": "Stick", "guid": "{aaaa-1111}"},
        {"name": "Other", "guid": "{bbbb}"},
        {"name": "STICK", "guid": ""},
        {"name": "stick"},
        {"guid": "{ab}"},
    ):
        case("twin_label", {"dev": d, "names": names}, dlm._twin_label(d, names))
    for words in (["a"], ["a", "b"], ["a", "b", "c"], ["a", "b", "c", "d"]):
        case("and_words", words, dlm._and(words))
    rows_cases = [
        [],
        [{"name": "Left stick", "vjoy": 2, "to": 1}],
        [
            {"name": "Left stick", "vjoy": 2, "to": 1},
            {"name": "Right", "vjoy": 2, "to": 1},
        ],
        [
            {"name": "A", "vjoy": 2, "to": 1},
            {"name": "B", "vjoy": 3, "to": 4},
            {"name": "A", "vjoy": 2, "to": 1},
        ],
        [{"name": "", "vjoy": 1, "to": 2}],
        [{"name": "A", "vjoy": "x", "to": 1}, {"name": "B", "vjoy": "3", "to": "4"}],
        [
            {"name": "A", "vjoy": None, "to": None},
            {"name": "B", "vjoy": 2.9, "to": True},
        ],
        [{"vjoy": 1, "to": 2}, {"name": "A", "vjoy": [1], "to": 1}],
        [
            {"name": "A", "vjoy": 1, "to": 2},
            {"name": "B", "vjoy": 1, "to": 2},
            {"name": "C", "vjoy": 1, "to": 2},
        ],
    ]
    for r in rows_cases:
        case("also_move_text", r, dlm.also_move_text(r))
    for s in (
        {},
        {"origin": "pack"},
        {"origin": "pack", "reason": "R"},
        {"origin": "autosave"},
        {"origin": "autosave", "own": True},
        {"origin": "user"},
        {"origin": "other"},
        {"origin": "autosave", "own": 0},
    ):
        case("setup_sub", s, dlm._setup_sub(s))
        case("is_autosave", s, dlm._is_autosave(s))
    for v in (
        {},
        {"1": 38},
        {"2": 4, "1": 1},
        {"10": 2, "2": 1, "3": 0},
        {"1": 1, "2": 2, "3": 3},
    ):
        case("vjoy_text", v, dlm._vjoy_text(v))
    for url in (
        "C:/x/a.gmap",
        "C:/x/a.GMAP",
        "C:/x/a",
        "C:\\x\\a.txt",
        "file:///C:/x%20y/a.gmap",
        "file:///C:/x/b",
        "file://srv/share/q",
        "  C:/x/a.gmap  ",
        "file:///C:/x#f.gmap",
        "file:C:/x/c",
        "C:/x/",
        "C:/x//y",
        "/u/p",
        "rel/a",
        "a",
        "a.gmap.gmap",
        ".gmap",
        "C:/x/a.",
        "file:///C:/ü%20é/ñ",
        "file:///C:/p%3Fq",
        "file:///C:/p?q=1/z",
    ):
        try:
            out = str(dlm._export_dest(url))
        except ValueError:
            out = None
        case("export_dest", url, out)
    for value in (
        {"ok": False, "error": "bad"},
        {},
        {"ok": True, "warnings": ["w"], "notes": None, "x": 1},
        {"warnings": "ab", "notes": ("t",)},
        {"op": "other", "error": None},
        True,
        False,
        None,
        0,
        [],
        [1],
        "",
        "text",
        3,
        0.0,
    ):
        v = value
        case(
            "result",
            {"op": "save", "value": v if not isinstance(v, tuple) else list(v)},
            dlm._result("save", value),
        )
    for share in (0.0, 0.1, 0.15, 0.54, 0.85, 0.9, 1.0, -3.0, 0.3333333333333333, 12):
        case(
            "clamp_split", share, min(dlm._SPLIT_MAX, max(dlm._SPLIT_MIN, float(share)))
        )
    # Model slots that clean their input.
    for values in (
        {},
        {"keep": 0},
        {"keep": "7"},
        {"keep": -4},
        {"keep": 3.9},
        {"default_parts": ["bindings", "x", "setup"]},
        {"default_parts": []},
        {"folder": ""},
        {"folder": "file:///C:/Lib%20x"},
        {"folder": "C:/a//b/"},
        {"folder": "C:\\Lib"},
        {"keep": 2, "default_parts": ["setup"], "folder": "/u/x"},
    ):
        sc = {
            "settings": {"keep": 10, "default_parts": [], "folder": ""},
            "search": {},
            "set_settings": [],
            "inputs": {},
            "photos": {},
            "thumbs": {},
        }
        model, lib = make_model([], sc)
        model._start = lambda _op, fn, *_a, **_k: fn()
        model.setSettings(values)
        case("clean_settings", values, sc["set_settings"][0])
    for mv in ({}, {"1": 2}, {1: 2, "3": "4"}, {"x": 1}, {"1": None}):
        try:
            out = {str(k): v for k, v in dlm.DeviceLibraryModel._moves(mv).items()}
        except (TypeError, ValueError):
            out = None
        case("moves", mv, out)
    # profilesUsing rows.
    for row, found, always in (
        (None, [], False),
        ({"path": "C:/o.xml", "actions": 0, "name": "o"}, [], False),
        ({"path": "C:/o.xml", "actions": 0, "name": "o"}, [], True),
        (
            {"path": "C:/o.xml", "actions": 3, "name": "o"},
            [{"path": "C:/a.xml", "name": "a", "actions": 1}],
            False,
        ),
        (
            {"actions": 3, "name": "open"},
            [{"name": "a"}, {"path": None, "name": "b"}],
            False,
        ),
        (None, [{"path": "C:/a.xml", "name": "a", "actions": 1}], True),
        ({"path": "", "actions": None, "name": "n"}, [], True),
    ):
        sc = {
            "settings": {},
            "search": {},
            "set_settings": [],
            "inputs": {},
            "photos": {},
            "thumbs": {},
            "open_row": row,
            "saved_rows": found,
        }
        model, lib = make_model([], sc)
        captured = []
        model._start = lambda op, fn, *a, **k: captured.append((op, k)) or fn()
        guids_in = ["{G1}", "", "{G2}"]
        res = model.profilesUsing(guids_in, always)
        case(
            "profiles_using",
            {"row": row, "found": found, "always": always, "guids": guids_in},
            res,
        )
    return f


def main() -> None:
    data = {"functions": functions(), "scenarios": scenarios()}
    text = json.dumps(data, ensure_ascii=False, separators=(",", ":"))
    (HERE / "golden.json").write_text(text, encoding="utf-8", newline="\n")
    print(
        "wrote golden.json",
        len(text),
        "bytes;",
        len(data["functions"]),
        "function cases;",
        len(data["scenarios"]),
        "scenarios",
    )


if __name__ == "__main__":
    main()
