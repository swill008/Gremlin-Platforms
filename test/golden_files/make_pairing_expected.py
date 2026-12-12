# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
# ruff: noqa: E501, ANN202

"""Golden record of `gremlin.pairing` for stage J1-D1 (what drives what moves to Rust,
D-RUST-J-HANDOVER): fixed scenarios over a faked world (the open profile's inputs and their
refs, the vJoy claims and module names, the device names), recording every call the module
makes outside itself, its results, the notices it sends and the log lines, in order.

`pairing_expected.json` was made by the Python `gremlin/pairing.py` of commit 0cb392b4
(before the facade):

    set USERPROFILE=%TEMP%\\gs
    python test/golden_files/make_pairing_expected.py --old

`--old` loads that commit's file with `git show`; `--out FILE` writes there instead. Without
`--old` the run uses the current
`gremlin.pairing`; test/unit/test_pairing_facade.py compares that run with the golden file
and the Rust test (core/src/pairing/tests.rs) replays the same scenarios. Never run with the
real data folder.

A scenario is {"name", "app", "world", "ops"}. Ops: "mapped_rows" (guid, input type),
"device_label" (guid), "device_name" (guid), "labels" / "maps" / "map_refs" (a list of ref
rows [role, own, tag, target, labelled]), "watch", "notify", "emit" (a signal name),
"vjoy_guid" (id).
"""

from __future__ import annotations

import importlib.util
import json
import logging
import sys
import tempfile
import uuid
from pathlib import Path
from types import ModuleType, SimpleNamespace
from typing import Any

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
EXPECTED = HERE / "pairing_expected.json"
OLD_COMMIT = "0cb392b4"

STICK = "11111111-1111-1111-1111-111111111111"
PAD = "22222222-2222-2222-2222-222222222222"
KEYS = "33333333-3333-3333-3333-333333333333"
VJOY1 = "44444444-4444-4444-4444-444444444444"
UNKNOWN = "99999999-9999-9999-9999-999999999999"


def ref(role: str, own: bool, tag: str, target: list, labelled: bool = False) -> list:
    return [role, own, tag, target, labelled]


def vjoy(vid: int, kind: int, control: int, **kw: bool) -> list:
    return ref("sends-output", True, "map-to-vjoy", ["vjoy", vid, kind, control], **kw)


def xbox(pad: int, target: str, labelled: bool = False) -> list:
    return ref("sends-output", True, "map-to-xbox", ["xbox", pad, target], labelled)


WORLD = {
    "profile": {
        STICK: [
            {"type": 2, "id": 1, "refs": [vjoy(1, 2, 3)]},
            {"type": 2, "id": 2, "refs": [vjoy(1, 3, 4), vjoy(2, 2, 1)]},
            {"type": 2, "id": 2, "refs": [vjoy(1, 2, 9)]},
            {"type": 2, "id": 7, "refs": [xbox(1, "left_trigger")]},
            {
                "type": 2,
                "id": 9,
                "refs": [ref("sends-output", False, "macro", ["vjoy", 1, 3, 2])],
            },
            {"type": 2, "id": "5", "refs": [vjoy(3, 3, 1)]},
            {"type": 2, "id": "x", "refs": [vjoy(1, 3, 1)]},
            {
                "type": 3,
                "id": 1,
                "refs": [vjoy(1, 3, 5), xbox(2, "a"), xbox(1, "mystery")],
            },
            {"type": 3, "id": 4, "refs": [vjoy(1, 1, 6)]},
            {"type": 3, "id": 6, "refs": [xbox(1, "", False)]},
            {
                "type": 3,
                "id": 8,
                "refs": [xbox(1, "dpad_up", True), xbox(1, "weird", True)],
            },
            {"type": 4, "id": 1, "refs": [vjoy(1, 4, 1)]},
            {
                "type": 4,
                "id": 2,
                "refs": [ref("reads-input", True, "map-to-vjoy", ["vjoy", 1, 4, 1])],
            },
            {"type": 4, "id": 3, "refs": []},
            {"type": 3, "id": 11, "refs": [vjoy(1, 3, 99), vjoy(5, 3, 1)]},
        ],
        KEYS: [{"type": 3, "id": 1, "refs": [vjoy(1, 3, 1)]}],
    },
    "modules": {"1": "vJoy Module One", "2": "", "3": "Module Three"},
    "claims": {
        "1": {"buttons": [1, 5, 6], "axes": [1, 2, 3, 9], "hats": [1]},
        "2": {"buttons": [1], "axes": [1]},
        "3": {"buttons": [1, 2], "axes": []},
    },
    "vjoy_guids": {"1": VJOY1},
    "names": {STICK: "Stick Driver Name", PAD: "", KEYS: "Keys"},
    "internal": {KEYS: "Keyboard"},
    "shown": {STICK: "Shown Stick", PAD: "", KEYS: "Shown Keys", VJOY1: "RAISE"},
}

ROWS = [
    ["mapped_rows", STICK, 2],
    ["mapped_rows", STICK, 3],
    ["mapped_rows", STICK, 4],
    ["mapped_rows", STICK, 1],
    ["mapped_rows", "{" + STICK.upper() + "}", 2],
    ["mapped_rows", KEYS, 3],
    ["mapped_rows", UNKNOWN, 2],
    ["mapped_rows", "not an id", 2],
    ["device_label", STICK],
    ["device_label", KEYS],
    ["device_label", PAD],
    ["device_label", VJOY1],
    ["device_label", "not an id"],
    ["device_label", UNKNOWN],
    ["device_name", STICK],
    ["device_name", PAD],
    ["device_name", UNKNOWN],
    ["device_name", "not an id"],
    ["vjoy_guid", 1],
    ["vjoy_guid", 2],
]

SCENARIOS = [
    {
        "name": "rows, labels and names over an open profile",
        "app": False,
        "world": WORLD,
        "ops": ROWS,
    },
    {
        "name": "no profile open",
        "app": False,
        "world": dict(WORLD, profile=None),
        "ops": [["mapped_rows", STICK, 2], ["device_label", STICK]],
    },
    {
        "name": "the vJoy list cannot be read",
        "app": False,
        "world": dict(WORLD, vjoy_guids=None),
        "ops": [["mapped_rows", STICK, 2], ["vjoy_guid", 1]],
    },
    {
        "name": "refs: the sends of Map actions only, their maps and labels",
        "app": False,
        "world": WORLD,
        "ops": [
            [
                "map_refs",
                [
                    vjoy(1, 3, 1),
                    ref("sends-output", True, "macro", ["vjoy", 1, 3, 1]),
                    ref("sends-output", False, "map-to-vjoy", ["vjoy", 1, 3, 1]),
                    ref("reads-input", True, "map-to-xbox", ["xbox", 1, "a"]),
                    xbox(2, "b"),
                ],
            ],
            ["maps", [vjoy(1, 3, 1), xbox(2, "b"), vjoy(2, 1, 7)]],
            [
                "labels",
                [
                    vjoy(1, 3, 1),
                    xbox(2, "b"),
                    vjoy(2, 1, 7),
                    vjoy(1, 99, 7),
                    vjoy("x", 3, 7),
                    xbox("y", "b"),
                    xbox(1, "unknown thing"),
                    xbox(1, "LEFT-TRIGGER"),
                    xbox(1, ""),
                ],
            ],
            ["maps", [vjoy(1, 99, 1)]],
        ],
    },
    {
        "name": "no application: the notice goes out at once and nothing listens",
        "app": False,
        "world": WORLD,
        "ops": [["watch"], ["notify"], ["notify"], ["emit", "profileChanged"]],
    },
    {
        "name": "application: the nine signals and notify give one notice per burst",
        "app": True,
        "world": WORLD,
        "ops": [
            ["watch"],
            ["emit", "profileChanged"],
            ["emit", "actionsChanged"],
            ["emit", "inputItemChanged"],
            ["emit", "logicalDeviceModified"],
            ["emit", "logicalDeviceReloaded"],
            ["emit", "oscDeviceModified"],
            ["emit", "oscDeviceReloaded"],
            ["emit", "modesChanged"],
            ["emit", "modeDeleted"],
            ["emit", "uiScaleChanged"],
            ["notify"],
            ["emit", "profileChanged"],
            ["emit", "profileChanged"],
            ["notify"],
            ["watch"],
        ],
    },
]


def load_old() -> ModuleType:
    """The pairing module as it was before the facade."""
    sys.path.insert(0, str(ROOT / "test"))
    import proc_tree  # type: ignore[import-not-found]

    text = proc_tree.run(
        ["git", "show", f"{OLD_COMMIT}:gremlin/pairing.py"],
        cwd=ROOT,
        timeout=60,
        text=True,
        encoding="utf-8",
    ).stdout
    folder = Path(tempfile.mkdtemp(prefix="old_pairing_"))
    path = folder / "old_gremlin_pairing.py"
    path.write_text(text, encoding="utf-8")
    spec = importlib.util.spec_from_file_location("old_gremlin_pairing", path)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    sys.modules["old_gremlin_pairing"] = module
    spec.loader.exec_module(module)
    return module


class _Lines(logging.Handler):
    def __init__(self, sink: list) -> None:
        super().__init__(logging.DEBUG)
        self.sink = sink

    def emit(self, record: logging.LogRecord) -> None:
        self.sink.append(["log", record.levelname, record.getMessage()])


def _json(value: object) -> object:
    return json.loads(json.dumps(value, default=str))


def reset(module: ModuleType) -> None:
    """The module as freshly imported (the facade: a new owner)."""
    if hasattr(module, "_owner"):
        module._owner = None  # type: ignore[attr-defined]
        return
    module._bindings = module.BurstNotice(
        module.signal.bindingsChanged.emit, module._listen_bindings
    )


def run_scenario(module: ModuleType) -> list:
    from gremlin import device_aliases, device_initialization, shared_state, usages
    from gremlin.modules import device_class, output
    from gremlin.signal import signal
    from gremlin.types import InputType

    scenario = module.__scenario__
    world = json.loads(json.dumps(scenario["world"]))
    out: list = []

    class Inputs(dict):
        def get(self, key: object, default: object = None) -> object:
            out.append(["items", str(key)])
            return super().get(key, default)

    def make_ref(row: list) -> SimpleNamespace:
        role, own, tag, target, labelled = row
        target = list(target)
        if labelled and target[0] == "xbox":
            # An XboxTarget-like value: it has its own label.
            target[2] = SimpleNamespace(value=target[2], label="Some Label")
        return SimpleNamespace(
            usage=SimpleNamespace(role=role, own=own, action_tag=tag),
            target=tuple(target),
        )

    items: dict = Inputs()
    if world["profile"] is not None:
        for guid, rows in world["profile"].items():
            items[uuid.UUID(guid)] = [
                SimpleNamespace(
                    input_type=InputType(r["type"]), input_id=r["id"], _refs=r["refs"]
                )
                for r in rows
            ]
        profile: Any = SimpleNamespace(inputs=items)
    else:
        profile = None

    def item_usages(_target: object, item: object) -> list:
        out.append(["refs", item.input_id])  # type: ignore[attr-defined]
        return [make_ref(r) for r in item._refs]  # type: ignore[attr-defined]

    def vjoy_module_name(vjoy_id: int) -> str:
        out.append(["output", "module_name", vjoy_id])
        return world["modules"].get(str(vjoy_id), "")

    def vjoy_claim(vjoy_id: int) -> dict:
        out.append(["output", "claim", vjoy_id])
        return world["claims"].get(str(vjoy_id), {})

    def vjoy_devices() -> list:
        out.append(["dev", "vjoy_devices"])
        if world["vjoy_guids"] is None:
            raise RuntimeError("no vJoy list")
        return [
            SimpleNamespace(vjoy_id=int(i), device_guid=uuid.UUID(g))
            for i, g in world["vjoy_guids"].items()
        ]

    def device_name(uid: object) -> str:
        out.append(["dev", "device_name", str(uid)])
        return world["names"][str(uid)]

    def shown_name(uid: object) -> str:
        out.append(["alias", "shown_name", str(uid)])
        text = world["shown"][str(uid)]
        if text == "RAISE":
            raise RuntimeError("no name")
        return text

    patches = [
        (shared_state, "current_profile", profile),
        (usages, "item_usages", item_usages),
        (output, "vjoy_module_name", vjoy_module_name),
        (output, "vjoy_claim", vjoy_claim),
        (device_initialization, "vjoy_devices", vjoy_devices),
        (device_initialization, "device_name", device_name),
        (device_aliases, "shown_name", shown_name),
    ]
    saved = [(obj, name, getattr(obj, name)) for obj, name, _ in patches]
    for obj, name, value in patches:
        setattr(obj, name, value)
    internal = dict(device_class.INTERNAL_INPUTS)
    for guid, label in world["internal"].items():
        device_class.INTERNAL_INPUTS[uuid.UUID(guid)] = (label, "slug")

    system = logging.getLogger("system")
    handler = _Lines(out)
    old_level, old_propagate = system.level, system.propagate
    system.setLevel(logging.DEBUG)
    system.propagate = False
    system.addHandler(handler)

    def on_bindings() -> None:
        out.append(["notice", "bindingsChanged"])

    signal.bindingsChanged.connect(on_bindings)
    reset(module)
    if not scenario["app"] and hasattr(module, "_app_instance"):
        saved.append((module, "_app_instance", module._app_instance))
        module._app_instance = lambda: None

    from PySide6 import QtCore

    def settle() -> None:
        if scenario["app"]:
            for _ in range(3):
                QtCore.QCoreApplication.processEvents()

    def call(name: str, function: Any, *args: Any) -> None:  # noqa: ANN401
        out.append(["op", name, *[_json(a) for a in args]])
        try:
            result = function()
        except Exception as e:  # noqa: BLE001
            out.append(["raised", type(e).__name__])
        else:
            out.append(["result", _json(result)])
        settle()

    try:
        for op in scenario["ops"]:
            kind, args = op[0], op[1:]
            if kind == "mapped_rows":
                call(
                    kind,
                    lambda a=args: module._mapped_rows(a[0], InputType(a[1])),
                    *args,
                )
            elif kind == "device_label":
                call(kind, lambda a=args: module.device_label(a[0]), *args)
            elif kind == "device_name":
                call(kind, lambda a=args: module.device_name(a[0]), *args)
            elif kind == "vjoy_guid":
                call(kind, lambda a=args: module._vjoy_guid(a[0]), *args)
            elif kind in ("labels", "maps", "map_refs"):
                refs = [make_ref(r) for r in args[0]]
                if kind == "labels":
                    call(kind, lambda r=refs: module._labels_of(r), args[0])
                elif kind == "maps":
                    call(
                        kind,
                        lambda r=refs: [
                            [m[0], None if m[1] is None else m[1].value, m[2]]
                            for m in module._maps_of(r)
                        ],
                        args[0],
                    )
                else:
                    call(
                        kind,
                        lambda r=refs: [r.index(x) for x in module.map_refs(r)],
                        args[0],
                    )
            elif kind == "watch":
                call(kind, lambda: module.watch_bindings() is not None)
            elif kind == "notify":
                call(kind, lambda: module.notify_bindings())
            elif kind == "emit":
                out.append(["op", "emit", args[0]])
                getattr(signal, args[0]).emit(
                    *(
                        [0]
                        if args[0] == "inputItemChanged"
                        else [""]
                        if args[0] == "modeDeleted"
                        else []
                    )
                )
                settle()
    finally:
        signal.bindingsChanged.disconnect(on_bindings)
        system.removeHandler(handler)
        system.setLevel(old_level)
        system.propagate = old_propagate
        for obj, name, value in saved:
            setattr(obj, name, value)
        device_class.INTERNAL_INPUTS.clear()
        device_class.INTERNAL_INPUTS.update(internal)
    return out


def run(module: ModuleType) -> list:
    """Every scenario: the scenario with its "events"."""
    from PySide6 import QtCore

    record = []
    app = None
    for scenario in SCENARIOS:
        if scenario["app"] and app is None:
            app = QtCore.QCoreApplication.instance() or QtCore.QCoreApplication([])
        module.__scenario__ = scenario  # type: ignore[attr-defined]
        record.append({**scenario, "events": run_scenario(module)})
    return record


def main() -> None:
    sys.path.insert(0, str(ROOT))

    import gremlin.windows_event_hook as _hooks  # noqa: E402

    # No keyboard or mouse hook on this PC, whatever the modules start on import.
    _hooks.enabled = False
    module = (
        load_old()
        if "--old" in sys.argv
        else __import__("gremlin.pairing", fromlist=["x"])
    )
    record = run(module)
    target = (
        Path(sys.argv[sys.argv.index("--out") + 1]) if "--out" in sys.argv else EXPECTED
    )
    target.write_text(
        json.dumps(record, indent=1, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    print(f"wrote {len(record)} scenarios to {target}")


if __name__ == "__main__":
    main()
