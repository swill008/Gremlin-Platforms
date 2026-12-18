# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Writes golden.json: what the real Python Xbox models (gremlin/ui/xbox_device_model.py,
xbox_output_list.py, xbox_viewer.py) answer over fakes, for xbox_device_window's tests.

Run from the repo root with the Poetry Python and a temporary USERPROFILE:
    python native/crates/ui/src/xbox_device_window/testdata/gen_golden.py

The Python models moved to Rust (H19); frozen/ holds their last Python text.
"""

from __future__ import annotations

import json
import os
import sys
import tempfile
from pathlib import Path
from types import SimpleNamespace

os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
home = tempfile.mkdtemp(prefix="xbox_golden_")
os.environ["USERPROFILE"] = home
os.environ["HOME"] = home
ROOT = Path(__file__).resolve().parents[6]
sys.path.insert(0, str(ROOT))

from PySide6 import QtCore  # noqa: E402

app = QtCore.QCoreApplication.instance() or QtCore.QCoreApplication([])

# The Python models moved to Rust; their frozen copies (the last commit that held them) are
# loaded under their old module names.
import importlib.util  # noqa: E402

_FROZEN = Path(__file__).with_name("frozen")
for _name in ("xbox_device_model", "xbox_output_list", "xbox_viewer"):
    _spec = importlib.util.spec_from_file_location(
        f"gremlin.ui.{_name}", _FROZEN / f"{_name}.py"
    )
    _mod = importlib.util.module_from_spec(_spec)
    sys.modules[f"gremlin.ui.{_name}"] = _mod
    _spec.loader.exec_module(_mod)

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import pairing, shared_state, usages  # noqa: E402
from gremlin.modules import output  # noqa: E402
from gremlin.types import InputType  # noqa: E402
from gremlin.ui import xbox_device_model as dm  # noqa: E402
from gremlin.ui import xbox_output_list as ol  # noqa: E402
from gremlin.ui import xbox_viewer as xv  # noqa: E402
from vigem.xbox import XboxTarget  # noqa: E402

LABELS: dict[str, str] = {}
dm.xbox_maps_for_item = lambda item: list(item.maps)
xv.xbox_maps_for_item = lambda item: list(item.maps)
fake_label = lambda guid: LABELS.get(str(guid), str(guid))  # noqa: E731
dm.device_label = fake_label
ol.device_label = fake_label
pairing.device_label = fake_label
xv.threads.assert_main = lambda *a, **k: None
output.xbox_pad_label = lambda pad: f"Xbox 360 {int(pad)}"
XBOX_STATE: dict[int, dict] = {}
output.xbox_state = lambda pad: dict(XBOX_STATE.get(int(pad), {}))
PADS_ON: list[int] = [1]
output.xbox_pads_on = lambda: list(PADS_ON)
KIND = {
    "axis": InputType.JoystickAxis,
    "button": InputType.JoystickButton,
    "hat": InputType.JoystickHat,
    "key": InputType.Keyboard,
}


class _Sig:
    def connect(self, *a, **k):
        pass


xv.InputModuleRuntime = lambda: SimpleNamespace(event=_Sig())


def make_profile(spec: list[dict]):
    inputs = {}
    for dev in spec:
        LABELS[dev["guid"]] = dev["name"]
        items = []
        for it in dev["items"]:
            items.append(
                SimpleNamespace(
                    input_type=KIND[it["kind"]],
                    input_id=it["id"],
                    maps=[(p, t) for p, t in it["maps"]],
                )
            )
        inputs[dev["guid"]] = items
    shared_state.current_profile = SimpleNamespace(inputs=inputs)


def rust_devices(spec: list[dict]) -> list[dict]:
    """The backend's hand-over: what Rust's `Device`s are made from."""
    out = []
    for dev in spec:
        items = []
        for it, real in zip(dev["items"], shared_state.current_profile.inputs[dev["guid"]]):
            items.append(
                {
                    "kind": it["kind"],
                    "id": it["id"] if isinstance(it["id"], int) else None,
                    "text": dm._input_text(dev["guid"], real),
                    "maps": it["maps"],
                }
            )
        out.append({"guid": dev["guid"], "name": dev["name"], "items": items})
    return out


PROFILES = {
    "empty": [],
    "two_devices": [
        {
            "guid": "{AAAA1111-0000-0000-0000-000000000001}",
            "name": "Stick Alpha",
            "items": [
                {"kind": "axis", "id": 1, "maps": [[1, "left_stick_x"]]},
                {"kind": "axis", "id": 2, "maps": [[1, "left_stick_y"], [2, "right_stick_y"]]},
                {"kind": "axis", "id": 9, "maps": [[1, "left_trigger"]]},
                {"kind": "button", "id": 1, "maps": [[1, "a"]]},
                {"kind": "button", "id": 2, "maps": [[1, "a"], [1, "b"]]},
                {"kind": "button", "id": 3, "maps": [[2, "x"]]},
                {"kind": "hat", "id": 1, "maps": [[1, "dpad"]]},
                {"kind": "button", "id": 4, "maps": []},
                {"kind": "key", "id": 30, "maps": [[1, "start"]]},
                {"kind": "axis", "id": "odd", "maps": [[1, "right_trigger"]]},
            ],
        },
        {
            "guid": "{bbbb2222-0000-0000-0000-000000000002}",
            "name": "pedals Beta",
            "items": [
                {"kind": "axis", "id": 3, "maps": [[1, "right_trigger"]]},
                {"kind": "axis", "id": 3, "maps": [[1, "right_trigger"]]},
                {"kind": "button", "id": 12, "maps": [[1, "left_shoulder"], [3, "guide"]]},
                {"kind": "hat", "id": 2, "maps": [[1, "dpad_up"]]},
            ],
        },
        {
            "guid": "{cccc3333-0000-0000-0000-000000000003}",
            "name": "Zeta Pad",
            "items": [{"kind": "button", "id": 7, "maps": [[4, "back"]]}],
        },
    ],
    # two_devices plus one more device on pad 1 and 2: the same pads, new header facts.
    "two_devices_extra": [
        *[],
        {
            "guid": "{dddd4444-0000-0000-0000-000000000004}",
            "name": "Omega Throttle",
            "items": [{"kind": "button", "id": 5, "maps": [[1, "y"], [2, "x"]]}],
        },
    ],
    "same_names": [
        {
            "guid": "g1",
            "name": "Twin",
            "items": [{"kind": "button", "id": 1, "maps": [[1, "a"]]}],
        },
        {
            "guid": "g2",
            "name": "twin",
            "items": [
                {"kind": "button", "id": 1, "maps": [[1, "a"]]},
                {"kind": "axis", "id": 8, "maps": [[1, "left_stick_x"]]},
            ],
        },
    ],
}

PROFILES["two_devices_extra"] = PROFILES["two_devices"] + PROFILES["two_devices_extra"]

FILTERS = [
    ("", "all", False),
    ("", "", False),
    ("", "stick", False),
    ("", "trigger", False),
    ("", "button", False),
    ("", "dpad", False),
    ("", "all", True),
    ("  stick   alpha ", "all", False),
    ("DPAD", "all", False),
    ("left", "stick", True),
    ("beta 12", "all", True),
    ("zzz", "all", False),
    ("b", "button", False),
]


def profiles_out() -> dict:
    out = {}
    for pname, spec in PROFILES.items():
        make_profile(spec)
        out[pname] = rust_devices(spec)
    return out


from gremlin.ui.xbox_output_list import _ROLES as _DEF  # noqa: E402


def role_names(model) -> list[str]:
    return [bytes(model.roles[k]).decode() for k in sorted(model.roles)]


def list_cases() -> list[dict]:
    cases = []
    for pname, spec in PROFILES.items():
        make_profile(spec)
        devices = rust_devices(spec)
        for pad in (0, 1, 2, 4, 9):
            model = ol.XboxOutputListModel()
            model.setProperty("padId", pad)
            for search, tname, sending in FILTERS:
                model.setFilter(search, tname, sending)
                rows = [{k: v for k, v in r.items() if v != _DEF[k]} for r in model._rows]
                cases.append(
                    {
                        "profile": pname,
                        "pad_arg": pad,
                        "pad": model._pad_id,
                        "filter": [search, tname, sending],
                        "rows": rows,
                        "parentCount": model.parentCount,
                        "keys": [model.keyAt(i) for i in range(-1, len(rows) + 1)],
                    }
                )
    return cases


def chips_cases() -> list[dict]:
    cases = []
    for pname, spec in PROFILES.items():
        make_profile(spec)
        devices = rust_devices(spec)
        for pad in range(1, 5):
            rows = xv.pad_chips(pad)
            cases.append(
                {
                    "profile": pname,
                    "pad": pad,
                    "pad_label": output.xbox_pad_label(pad),
                    "rows": rows,
                    "axisLines": sum(1 for r in rows if r["axes"]),
                    "buttonLines": sum(1 for r in rows if r["buttons"]),
                }
            )
    return cases


def section_cases() -> list[dict]:
    """A sequence of reloads on one model: rows and what happened to the model."""
    global PADS_ON
    cases = []
    for pname, spec in PROFILES.items():
        if pname == "same_names":
            continue  # Python's set order of 'Twin'/'twin' is random per run
        make_profile(spec)
        for pads in ([1], [1, 2], [1, 2, 3, 4], [2, 4], []):
            PADS_ON = pads
            refs = []
            for dev in spec:
                for it in dev["items"]:
                    for pad, target in it["maps"]:
                        refs.append([pad, dev["guid"], dev["name"], target])
            model = ol.XboxPadSectionsModel()
            events: list[str] = []
            model.modelReset.connect(lambda: events.append("reset"))
            model.dataChanged.connect(lambda *a: events.append("data"))
            cases.append(
                {
                    "profile": pname,
                    "pads_on": pads,
                    "bound": refs,
                    "rows": [dict(r) for r in model._rows],
                }
            )
            # Then a reload with another profile state: what the model does.
            for other in PROFILES:
                if other == "same_names":
                    continue
                make_profile(PROFILES[other])
                events.clear()
                before = [dict(r) for r in model._rows]
                model.reload()
                orefs = []
                for dev in PROFILES[other]:
                    for it in dev["items"]:
                        for pad, target in it["maps"]:
                            orefs.append([pad, dev["guid"], dev["name"], target])
                cases.append(
                    {
                        "profile": other,
                        "pads_on": pads,
                        "bound": orefs,
                        "before": before,
                        "rows": [dict(r) for r in model._rows],
                        "event": events[0] if events else "none",
                    }
                )
            make_profile(spec)
    PADS_ON = [1]
    return cases


def install_usage_fake():
    """pad_bindings reads usages; feed it the fake refs."""

    def fake_iter(profile):
        for dev_guid, items in profile.inputs.items():
            for it in items:
                for pad, target in it.maps:
                    yield SimpleNamespace(
                        target=("xbox", pad, target),
                        usage=SimpleNamespace(device_guid=dev_guid),
                    )

    usages.iter_usages = fake_iter
    pairing.map_refs = lambda refs: refs


def list_live_cases() -> list[dict]:
    XBOX_STATE.clear()
    make_profile(PROFILES["two_devices"])
    seqs = [
        [("pad", 2), ("live", True), ("snap", {"left_trigger": 0.5, "a": 1.0, "dpad": 8.0}),
         ("snap", {"left_trigger": 0.5, "a": 1.0, "dpad": 8.0}), ("snap", {"right_trigger": 1.0}),
         ("pad", 2), ("pad", 9), ("pad", -3), ("live", False), ("live", False), ("live", True),
         ("snap", {}), ("live", False)],
    ]
    cases = []
    for seq in seqs:
        model = ol.XboxOutputListModel()
        steps = []
        for op, arg in seq:
            if op == "pad":
                model.setProperty("padId", arg)
            elif op == "live":
                XBOX_STATE[model._pad_id] = {}
                model.setProperty("liveActive", arg)
            else:
                XBOX_STATE[model._pad_id] = arg
                model._poll_once()
            steps.append(
                {
                    "op": op,
                    "arg": arg,
                    "pad": model._pad_id,
                    "live": model._live_active,
                    "stamp": model.stamp,
                    "polling": model._poll.isActive(),
                    "values": [model.valueAt(i) for i in range(-1, 24)],
                    "kinds": [model.kindAt(i) for i in range(-1, 24)],
                }
            )
        cases.append({"seq": [[o, a] for o, a in seq], "steps": steps})
    return cases


def pad_live_cases() -> list[dict]:
    XBOX_STATE.clear()  # the fake output module starts empty
    seqs = [
        [
            ("event", {"guid": "{AAAA-1}", "id": 1, "kind": "axis", "value": 0.25}),
            ("active", True),
            ("event", {"guid": "{AAAA-1}", "id": 1, "kind": "axis", "value": 0.25}),
            ("event", {"guid": "{AAAA-1}", "id": 2, "kind": "axis", "value": -0.5}),
            ("event", {"guid": "aaaa1", "id": 4, "kind": "button", "pressed": True}),
            ("event", {"guid": "{AAAA-1}", "id": None, "kind": "button", "pressed": True}),
            ("event", {"guid": "{AAAA-1}", "id": 6, "kind": "hat", "value": 1.0}),
            ("event", {"guid": "{AAAA-1}", "id": 7, "kind": "axis", "value": None}),
            ("flush", None),
            ("flush", None),
            ("snap", {"a": 1.0, "left_stick_x": -0.5}),
            ("snap", {"a": 1.0, "left_stick_x": -0.5}),
            ("pad", 2),
            ("snap", {"b": 1.0}),
            ("pad", 2),
            ("active", True),
            ("event", {"guid": "{AAAA-1}", "id": 1, "kind": "axis", "value": 0.75}),
            ("active", False),
            ("active", False),
            ("pad", 3),
        ]
    ]
    cases = []
    for seq in seqs:
        live = xv.XboxPadLive()
        steps = []
        for op, arg in seq:
            if op == "event":
                ev = SimpleNamespace(
                    identifier=arg["id"],
                    device_guid=arg["guid"],
                    event_type=KIND[arg["kind"]],
                    value=arg.get("value"),
                    is_pressed=arg.get("pressed", False),
                )
                live._on_event(ev)
            elif op == "flush":
                live._axis_timer.stop()  # the timer fired: it is no longer active
                live._flush_axes()
            elif op == "snap":
                XBOX_STATE[live._pad_id] = arg
                live._poll_once()
            elif op == "pad":
                XBOX_STATE[arg] = XBOX_STATE.get(arg, {})
                live.setProperty("padId", arg)
            elif op == "active":
                XBOX_STATE[live._pad_id] = XBOX_STATE.get(live._pad_id, {})
                live.setProperty("active", arg)
            steps.append(
                {
                    "pad": live._pad_id,
                    "active": live._active,
                    "axisStamp": live._axis_stamp,
                    "buttonStamp": live._button_stamp,
                    "xboxStamp": live._xbox_stamp,
                    "axisTimer": live._axis_timer.isActive(),
                    "polling": live._poll.isActive(),
                    "hwAxis": [
                        live.hwAxis(g, i)
                        for g in ("{AAAA-1}", "aaaa1")
                        for i in (1, 2, 4, 7)
                    ],
                    "hwButton": [
                        live.hwButton(g, i) for g in ("{AAAA-1}", "aaaa1") for i in (1, 4, 6)
                    ],
                    "xbox": [
                        live.xboxValue(p, t)
                        for p in (1, 2, 3)
                        for t in ("a", " B ", "left-stick-x", "nope")
                    ],
                }
            )
        cases.append({"seq": [[o, a] for o, a in seq], "steps": steps})
    return cases


def driver_cases() -> list[dict]:
    cases = []
    for installed in (True, False):
        for problem in (
            ("", ""),
            ("ViGEmBus isn't installed.", "Install ViGEmBus 1.22 from the Nefarius releases"),
            ("ViGEmBus is installed but isn't running.", "Restart Windows"),
        ):
            output.xbox_driver_installed = lambda i=installed: i
            output.xbox_driver_version = lambda: "1.22.0.0"
            output.xbox_driver_problem = lambda p=problem: p
            st = dm.XboxDriverStatus()
            cases.append(
                {
                    "installed": installed,
                    "version_given": "1.22.0.0",
                    "problem": list(problem),
                    "out": {
                        "installed": st._installed,
                        "ready": st._ready,
                        "version": st._version,
                        "status": st._get_status(),
                        "hint": st._get_hint(),
                    },
                }
            )
    return cases


def main() -> None:
    install_usage_fake()
    probe = ol.XboxOutputListModel()
    targets = []
    for t in XboxTarget:
        targets.append(
            {
                "value": t.value,
                "label": t.label,
                "kind": t.kind,
                "type": ol.type_of(t),
                "list_kind": ol.kind_of(t),
            }
        )
    chip_names = [t.value for t in XboxTarget] + ["", "Left-Stick-X", "weird_name", "ab", "-"]
    chips = {n: xv._chip(n) for n in chip_names}
    roles = role_names(probe)
    from gremlin.ui.xbox_output_list import _ROLES

    golden = {
        "roles": roles,
        "role_defaults": {k: v for k, v in _ROLES.items()},
        "type_choices": ol.TYPE_CHOICES,
        "filters": ol.FILTERS,
        "poll_ms": ol.POLL_MS,
        "targets": targets,
        "chips_short": chips,
        "axis_short": {str(n): xv.short_name(n) for n in range(0, 12)},
        "guid_keys": {
            g: xv.guid_key(g)
            for g in ("{AAAA-1}", " {Bb-cC} ", "abc", "", "{{X}}", "a-b-c")
        },
        "profiles": profiles_out(),
        "list": list_cases(),
        "chips": chips_cases(),
        "sections": section_cases(),
        "list_live": list_live_cases(),
        "pad_live": pad_live_cases(),
        "driver": driver_cases(),
    }
    sel = ol.XboxOutputListModel()
    sel.setSelection(["parent:a:1", "child:a:0", "parent:b", "x", "child:parent:"])
    golden["selection"] = {
        "in": ["parent:a:1", "child:a:0", "parent:b", "x", "child:parent:"],
        "out": sel.selected(),
    }
    out = Path(__file__).with_name("golden.json")
    out.write_text(json.dumps(golden, separators=(',', ':')), encoding="utf-8")
    print("wrote", out, out.stat().st_size, "bytes")


if __name__ == "__main__":
    main()
