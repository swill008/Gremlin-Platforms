# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Builds native/crates/ui/src/action_editor_backend/testdata/macro.json: Macro's
own backend calls (`action_plugins/macro/model.py`'s `register_tag`) answered by
today's Python over the macro of test/golden_files/profile/actions_all.xml
(ACT-HOSTS part 2, family 3, ED-MACRO). The Rust `MacroTag`
(`action_editor_backend/macro_tag.rs`) replays the same calls and must answer,
write and send the same; editor_backend_common.py says what is recorded.

The world around the macro is replaced by fixed answers the Rust test's fake
`MacroWorld` gives too (below): the Logical Device and OSC lists, the claimed
output, the key tables (a fake keyboard layout), the clocks, the settings, the
input listeners (a fake event source: nothing reads input, no hook runs) and
the highlight hold. Their side effects are logged as
`trace:macro-world|<what>` lines. A queued recorder event is seeded into the
editor's record (`pre.seed`) as the listener's callable would have left it.

Per step the generator adds `edits`: how many edits Python noted.

Update the file ONLY when the behaviour changes on purpose (spec change):

    poetry run python test/golden_files/make_editor_backend_macro_expected.py

Run with a temporary USERPROFILE (set by editor_backend_common); it never loads
real vJoy, reads no input and installs no hook.
"""

from __future__ import annotations

# isort: off
import editor_backend_common as c  # noqa: I001 - first: the hooks go off before any program module

# isort: on
import sys
import time
import types as pytypes
import uuid
from typing import Any

import gremlin.windows_event_hook  # noqa: E402

# editor_backend_common already switched the hooks off; said again for the guard.
gremlin.windows_event_hook.enabled = False
import action_plugins.macro.model as mm  # noqa: E402
from gremlin import (  # noqa: E402
    clock,
    edits,
    event_handler,
    keyboard,
    mode_manager,
    osc,
    shared_state,
    windows_event_hook,
)
from gremlin import macro as gmacro  # noqa: E402
from gremlin.types import Event as GEvent  # noqa: E402
from gremlin.types import HatDirection, InputType, MouseButton  # noqa: E402

OUT = c.ROOT / "native" / "crates" / "ui" / "src" / "action_editor_backend" / "testdata"
WORLD = "macro-world"


def note(text: str) -> None:
    c.LOG.append(f"trace:{WORLD}|{text}")


# ---- the fixed world (the Rust fake gives the same answers) ----

STATE: dict[str, Any] = {"ld_first": None, "osc": [], "claimed": None}


def _fake_vk(value: int) -> int:
    low = value & 0xFF
    if low >= 100:
        return 0xFF
    return 0x20 + low + (0x80 if value > 0xFF else 0)


keyboard._scan_code_to_virtual_code = lambda scan, ext: _fake_vk(  # type: ignore[assignment]
    (0xE0 << 8 | scan) if ext else scan
)
keyboard._virtual_input_to_unicode = lambda vk: f"K{vk}"  # type: ignore[assignment]


class _Ident:
    def __init__(self, t: InputType, i: int, value: Any = None) -> None:  # noqa: ANN401
        self.type, self.id, self._value = t, i, value


class FakeLD:
    device_guid = uuid.UUID(int=7)
    Input = pytypes.SimpleNamespace(Identifier=lambda t, i: _Ident(t, i))

    def uid_of(self, t: InputType, i: int) -> str | None:
        return f"ld-{InputType.to_string(t)}-{i}"

    def identifier_of_uid(self, uid: str) -> Any:  # noqa: ANN401
        if not uid.startswith("ld-"):
            return None
        _, t, i = uid.split("-", 2)
        return _Ident(InputType.to_enum(t), int(i))

    def inputs_of_type(self) -> list:
        first = STATE["ld_first"]
        return [] if first is None else [first]

    def exists(self, ident: Any) -> bool:  # noqa: ANN401
        return True


class FakeOsc:
    class _Rows:
        def rows(self) -> list:
            return STATE["osc"]

        def by_uid(self, uid: str) -> Any:  # noqa: ANN401
            return None

    rows = _Rows()


def _resolve(uid: str | None, t: Any, i: Any) -> tuple:  # noqa: ANN401
    ld = FakeLD()
    if uid:
        return ld.identifier_of_uid(uid), uid
    if t is None or i is None:
        return None, None
    return _Ident(t, int(i)), ld.uid_of(t, int(i))


gmacro.resolve_logical_reference = _resolve  # type: ignore[assignment]
mm.LogicalDevice = FakeLD  # type: ignore[assignment]
gmacro.LogicalDevice = FakeLD  # type: ignore[assignment]
mm.OscDevice = FakeOsc  # type: ignore[assignment]
gmacro.OscDevice = FakeOsc  # type: ignore[assignment]
mm.common.joystick_label = (
    lambda guid, t, i: (  # type: ignore[assignment]
        f"Joy {str(guid)[:8]} {InputType.to_string(t)} {i}"
    )
)
mm.output.first_claimed_output = lambda kinds: STATE["claimed"]  # type: ignore[assignment]
mode_manager.ModeManager = lambda: None  # type: ignore[assignment]

_ticks = {"m": 0, "n": 0}


def _monotonic() -> float:
    _ticks["m"] += 1
    return 100.0 + 0.5 * _ticks["m"]


def _monotonic_ns() -> int:
    _ticks["n"] += 1
    return 1_000_000_000 * _ticks["n"]


clock.monotonic = _monotonic  # type: ignore[assignment]
mm.ui_util.time = pytypes.SimpleNamespace(  # type: ignore[assignment]
    monotonic_ns=_monotonic_ns, **{k: getattr(time, k) for k in ("sleep", "time")}
)


class FakeConfig:
    VALUES = {
        "axis-minimum-change-amount": 0.05,
        "axis-minimum-time-interval": 0.01,
        "record-event-types": ["axis", "button", "hat"],
        "record-timings": False,
    }

    def value(self, section: str, group: str, name: str) -> Any:  # noqa: ANN401
        return self.VALUES[name]

    def set(self, section: str, group: str, name: str, value: Any) -> None:  # noqa: ANN401
        note(f"config.set {name}={value!r}")


mm.Configuration = FakeConfig  # type: ignore[assignment]
mm.ui_util.Configuration = FakeConfig  # type: ignore[assignment]


class _Sig:
    def __init__(self, kind: str) -> None:
        self.kind = kind
        self.connected: list = []

    def connect(self, cb: Any) -> None:  # noqa: ANN401
        note(f"listener.connect {self.kind}")
        self.connected.append(cb)

    def disconnect(self, cb: Any) -> None:  # noqa: ANN401
        note(f"listener.disconnect {self.kind}")
        if cb not in self.connected:
            raise RuntimeError("not connected")
        self.connected.remove(cb)


class FakeListener:
    _signals: dict[str, _Sig] = {}

    def __getattr__(self, name: str) -> Any:  # noqa: ANN401
        if name.endswith("_event") and name[:-6] in (
            "joystick",
            "keyboard",
            "mouse",
            "virtual",
        ):
            kind = name[:-6]
            return self._signals.setdefault(kind, _Sig(kind))
        raise AttributeError(f"'EventListener' object has no attribute '{name}'")


event_handler.EventListener = FakeListener  # type: ignore[assignment]


class FakeMouseHook:
    def acquire(self) -> None:
        note("mouse_hook.acquire")

    def release(self) -> None:
        note("mouse_hook.release")


windows_event_hook.MouseHook = FakeMouseHook  # type: ignore[assignment]


class FakeOscRuntime:
    def add_recorder(self, cb: Any) -> bool:  # noqa: ANN401
        note("osc.add_recorder")
        return True

    def remove_recorder(self, cb: Any) -> None:  # noqa: ANN401
        note("osc.remove_recorder")


osc.OscRuntime = FakeOscRuntime  # type: ignore[assignment]
shared_state.hold_input_highlighting = lambda holder: note(  # type: ignore[assignment]
    f"highlight.hold {holder}"
)
shared_state.release_input_highlighting = lambda holder, delay=0: note(  # type: ignore[assignment]
    f"highlight.release {holder}"
)


def open_macro(rec: Any) -> None:  # noqa: ANN401
    """What `_MacroRustModel.__call__` did once the record was made."""
    holder = f"record-{next(mm.ui_util._holder_ids)}"
    cfg = FakeConfig()
    events = [
        InputType.to_string(InputType.to_enum(s))
        for s in cfg.value("action", "macro", "record-event-types")
    ]
    timings = bool(cfg.value("action", "macro", "record-timings"))
    rec.extra["config"] = {"events": events, "timings": timings, "holder": holder}
    rec.extra["recorder"] = mm._Recorder(rec.handle)


# ---- the generator -------------------------------------------------------------


class Run:
    def __init__(self, key: str, rec: Any, model: Any) -> None:  # noqa: ANN401
        self.key, self.rec, self.model = key, rec, model
        self.who = f"{key}#{rec.index.index}"
        self.steps: list[dict[str, Any]] = []

    def call(self, name: str, *args: Any, pre: dict | None = None) -> Any:  # noqa: ANN401
        before = edits.edit_count()
        if pre is not None:
            if "seed" in pre:
                seed(self.rec, pre["seed"])
            if "state" in pre:
                set_state(pre["state"])
        answer = c.call(self.steps, self.who, self.rec, name, *args)
        step = self.steps[-1]
        if pre is not None:
            step["pre"] = pre
        if name in ("macro_write", "step_write"):
            step["edits"] = edits.edit_count() - before
        step["tree"] = c.tree(self.model)
        step["props"] = {str(self.rec.data.id): c.props(self.rec.data)}
        return answer


def event_of(plain: dict) -> Any:  # noqa: ANN401
    kind = InputType.to_enum(plain["kind"])
    guid = uuid.UUID(plain["guid"])
    if kind == InputType.Keyboard:
        return GEvent(
            kind, (plain["scan"], plain["ext"]), guid, "m", is_pressed=plain["pressed"]
        )
    if kind == InputType.Mouse:
        return GEvent(
            kind,
            MouseButton.to_enum(plain["button"]),
            guid,
            "m",
            is_pressed=plain["pressed"],
        )
    if kind == InputType.JoystickButton:
        return GEvent(kind, plain["id"], guid, "m", is_pressed=plain["pressed"])
    if kind == InputType.JoystickAxis:
        return GEvent(kind, plain["id"], guid, "m", value=plain["value"])
    return GEvent(
        kind, plain["id"], guid, "m", value=HatDirection.to_enum(plain["value"])
    )


def set_state(state: dict) -> None:
    """The Logical Device, OSC and claimed-output answers from here on."""
    first = state["ld_first"]
    STATE["ld_first"] = (
        None
        if first is None
        else _Ident(InputType.to_enum(first[0]), first[1], first[2])
    )
    STATE["osc"] = [
        pytypes.SimpleNamespace(uid=u, label=lab, input_type=InputType.to_enum(t))
        for u, lab, t in state["osc"]
    ]
    claimed = state["claimed"]
    STATE["claimed"] = (
        None
        if claimed is None
        else (claimed[0], InputType.to_enum(claimed[1]), claimed[2])
    )


def seed(rec: Any, pre: dict) -> None:  # noqa: ANN401
    """What the listener's callable left for the editor to take (a token's event)."""
    events = rec.extra.setdefault("events", {})
    if "event" in pre:
        events[pre["token"]] = ("event", event_of(pre["event"]))
    else:
        uid, kind, value = pre["osc"]
        events[pre["token"]] = ("osc", uid, kind, value)


GUID = "11111111-2222-3333-4444-555555555555"


def create(tag: str, **f: Any) -> dict:  # noqa: ANN401
    return {"make": "create", "tag": tag, "f": f}


def drive(run: Run) -> None:
    call = run.call
    call("macro_init")
    call("macro_config")
    call("macro_read")
    keys = call("macro_steps")
    for key, _tag in keys:
        call("step_read", key)
    # what the rules read from outside
    call("macro_world", "label", GUID, "button", 3)
    call("macro_world", "logical_uid", "axis", 2)
    call("macro_world", "logical_ident", "ld-axis-4")
    call("macro_world", "logical_ident", "gone")
    call("macro_world", "logical_first")
    call("macro_world", "osc_rows")
    call("macro_world", "first_claimed")
    call("macro_world", "key", "record", 30, False)
    call("macro_world", "key", "step", 30, True)
    call("macro_world", "key", "record", 150, False)
    call("macro_world", "key", "step", 150, True)
    call("macro_world", "no_such")
    call("macro_clock", "monotonic")
    call("macro_clock", "monotonic")
    call("macro_clock", "monotonic_ns")
    call("macro_clock", "monotonic_ns")
    # the macro's own settings
    call("macro_write", {"repeat_mode": "Hold", "count": 5}, [], 2)
    call("macro_read")
    call(
        "macro_write",
        {"delay": 0.5, "is_exclusive": False, "is_preemptive": False},
        [],
        0,
    )
    call("macro_write", {"count": 5}, [], 3)
    call("macro_write", {}, [], 0)
    call("macro_write", {"repeat_mode": "Bad"}, [], 1)
    call("macro_write", {"repeat_mode": "Count", "count": 3, "delay": 0.25}, [], 0)
    call("macro_read")
    # new steps: every kind, appended through the pending list
    specs = [
        create(
            "joystick",
            device_guid="00000000-0000-0000-0000-000000000000",
            input_type="button",
            input_id=0,
            value=True,
            axis_mode="absolute",
        ),
        create("key", key=None, is_pressed=True),
        create(
            "logical-device",
            _input_type="button",
            _input_id=None,
            _uid=None,
            value=True,
            axis_mode="absolute",
        ),
        create("osc", uid=None, input_type="button", value=True),
        create("mouse-button", button="Left", is_pressed=True),
        create("mouse-motion", dx=0, dy=0),
        {"make": "pause", "duration": 0.75},
        create(
            "vjoy",
            vjoy_id=2,
            input_type="axis",
            input_id=3,
            value=0.5,
            axis_mode="relative",
        ),
        create("key", key=["x", 30, False], is_pressed=False),
        create(
            "joystick",
            device_guid=GUID,
            input_type="hat",
            input_id=1,
            value={"hat": "north-east"},
            axis_mode="absolute",
        ),
    ]
    call("macro_write", {}, specs, 4)
    for row in (0, 99, 3, -1, 2, 0, 5, 1, 4, 8):
        made = call("macro_insert", row)
        if made:
            call("step_read", made[0])
    call("macro_insert", 0)  # nothing pending any more
    call("macro_read")
    keys = call("macro_steps")
    for key, _tag in keys:
        call("step_read", key)
    # a Logical Device and an OSC step on existing controls
    state = {
        "ld_first": ["axis", 4, 0.25],
        "osc": [["osc-a", "Osc A", "axis"], ["osc-b", "Osc B", "button"]],
        "claimed": [3, "axis", 2],
    }
    call("macro_world", "logical_first", pre={"state": state})
    call("macro_world", "osc_rows")
    call("macro_world", "first_claimed")
    call(
        "macro_write",
        {},
        [
            create(
                "logical-device",
                _input_type="axis",
                _input_id=4,
                _uid="ld-axis-4",
                value=0.25,
                axis_mode="absolute",
            ),
            create("osc", uid="osc-a", input_type="axis", value=0.0),
            create("osc", uid="osc-b", input_type="button", value=True),
            create(
                "vjoy",
                vjoy_id=3,
                input_type="axis",
                input_id=2,
                value=0.0,
                axis_mode="absolute",
            ),
            create("pause", duration=0.0),
        ],
        0,
    )
    for row in (0, 1, 2, 3, 4):
        made = call("macro_insert", row)
        call("step_read", made[0])
    # edits of single steps
    keys = [k for k, _ in call("macro_steps")]
    tags = {key: call("step_read", key)["tag"] for key in keys}

    def first(tag: str) -> int:
        return next(key for key in keys if tags[key] == tag)

    kk, kj = first("key"), first("joystick")
    call("step_write", kk, {"is_pressed": False}, 1)
    call("step_write", kk, {"is_pressed": False}, 0)
    call("step_write", kk, {"key": ["a", 31, False]}, 1)
    call("step_write", kk, {"key": ["a", 150, False]}, 0)
    call("step_write", kk, {"key": None}, 0)
    call("step_write", kk, {"key": ["a", 31, True]}, 0)
    for key in keys:
        call("step_write", key, {}, 1)
    call("step_write", kj, {"device_guid": GUID}, 1)
    call(
        "step_write",
        kj,
        {"input_type": "axis", "value": 0.5, "axis_mode": "relative"},
        3,
    )
    call("step_write", kj, {"input_type": "hat", "value": {"hat": "south"}}, 2)
    call("step_write", kj, {"input_type": "key", "value": True}, 2)
    call("step_write", kj, {"input_type": "button", "value": False, "input_id": 9}, 3)
    call("step_write", kj, {"input_type": "bogus"}, 1)
    call("step_write", kj, {"device_guid": "nope"}, 1)
    call("step_write", kj, {"device_guid": "00000000-0000-0000-0000-000000000000"}, 1)
    for key in keys:
        call("step_read", key)
    # the other kinds' fields
    for key, _tag in call("macro_steps"):
        tag = call("step_read", key)["tag"]
        if tag == "mouse-button":
            call("step_write", key, {"button": "Wheel Up", "is_pressed": False}, 2)
            call("step_write", key, {"button": "Nope"}, 1)
        elif tag == "mouse-motion":
            call("step_write", key, {"dx": 12, "dy": -4}, 2)
        elif tag == "pause":
            call("step_write", key, {"duration": 1.5}, 1)
        elif tag == "vjoy":
            call(
                "step_write",
                key,
                {"vjoy_id": 4, "input_id": 7, "axis_mode": "absolute"},
                3,
            )
            call("step_write", key, {"axis_mode": "sideways"}, 1)
        elif tag == "osc":
            call("step_write", key, {"uid": None}, 1)
            call(
                "step_write",
                key,
                {"uid": "osc-b", "input_type": "button", "value": False},
                3,
            )
        elif tag == "logical-device":
            call(
                "step_write",
                key,
                {
                    "_input_type": "hat",
                    "_input_id": 2,
                    "_uid": "ld-hat-2",
                    "value": {"hat": "west"},
                },
                4,
            )
            call("step_write", key, {"_input_id": None, "_uid": None}, 2)
            call("step_write", key, {"value": {"nohat": 1}}, 1)
            call("step_write", key, {"value": {"hat": "up"}}, 1)
        call("step_read", key)
    call("step_read", 999999)
    call("step_write", 999999, {}, 0)
    # moves and removals
    n = call("macro_read")["steps"]
    call("macro_move", 0, 3)
    call("macro_move", 3, 0)
    call("macro_move", 2, 2)
    call("macro_move", n - 1, 0)
    call("macro_move", 1, n)
    call("macro_move", 99, 0)
    keys = [k for k, _ in call("macro_steps")]
    call("macro_remove", 1)
    call("macro_remove", 99)
    call("macro_remove", -1)
    call("step_read", keys[1])
    call("step_write", keys[1], {"is_pressed": True}, 1)
    call("step_read", keys[1])
    call("macro_read")
    for key, _tag in call("macro_steps"):
        call("step_read", key)
    # the recorder's steps: events a listener queued
    ev = [
        (
            101,
            {
                "event": {
                    "kind": "key",
                    "guid": GUID,
                    "synthetic": False,
                    "scan": 30,
                    "ext": False,
                    "pressed": True,
                }
            },
        ),
        (
            102,
            {
                "event": {
                    "kind": "key",
                    "guid": GUID,
                    "synthetic": False,
                    "scan": 200,
                    "ext": False,
                    "pressed": True,
                }
            },
        ),
        (
            103,
            {
                "event": {
                    "kind": "mouse",
                    "guid": GUID,
                    "synthetic": False,
                    "button": "Right",
                    "pressed": False,
                }
            },
        ),
        (
            104,
            {
                "event": {
                    "kind": "button",
                    "guid": GUID,
                    "synthetic": False,
                    "id": 6,
                    "pressed": True,
                }
            },
        ),
        (
            105,
            {
                "event": {
                    "kind": "axis",
                    "guid": GUID,
                    "synthetic": False,
                    "id": 2,
                    "value": -0.5,
                }
            },
        ),
        (
            106,
            {
                "event": {
                    "kind": "hat",
                    "guid": GUID,
                    "synthetic": False,
                    "id": 1,
                    "value": "south-west",
                }
            },
        ),
        (107, {"osc": ["osc-a", "axis", 0.75]}),
        (108, {"osc": ["osc-b", "button", True]}),
        (109, {"osc": ["osc-b", "button", False]}),
    ]
    for token, entry in ev:
        pre = {"seed": {"token": token, **entry}}
        call("macro_write", {}, [{"make": "recorded", "token": token}], 0, pre=pre)
    call("macro_write", {}, [{"make": "recorded", "token": 4242}], 0)
    call("macro_write", {}, [{"make": "pause", "duration": 0.123}], 0)
    for row in range(9):
        made = call("macro_insert", 99)
        call("step_read", made[0])
    call("macro_insert", 0)
    call("macro_read")
    # the recorder's plumbing
    call("highlight.hold", "record-1")
    for kind in ("keyboard", "mouse", "joystick", "virtual"):
        call("listener.connect", kind)
    call("listener.connect", "bogus")
    call("mouse_hook.acquire", "")
    call("osc.add_recorder", "")
    for kind in ("keyboard", "mouse", "joystick", "virtual", "keyboard"):
        call("listener.disconnect", kind)
    call("mouse_hook.release", "")
    call("osc.remove_recorder", "")
    call("highlight.release", "record-1")
    call("config.set", "record-event-types=['axis', 'hat']")
    call("config.set", "record-event-types=['axis', \"button\"]")
    call("config.set", "record-timings=True")
    call("config.set", "record-timings=False")
    call("config.set", "nothing")
    call("showNotification", "Macro|Recording needs a step type.")
    call("showNotification", "Macro")
    call("ident_fields", 0)
    call("macro_orphaned")
    call("no_such_call")


def main() -> None:
    profile = c.load("actions_all.xml")
    c.profile = profile  # type: ignore[attr-defined]
    c.take()
    result: dict[str, Any] = {"world": c.world(), "bindings": []}
    result["world"]["feedback"] = {}
    done = False
    for binding in c.bindings(profile):
        model = c.binding_model(binding)
        key = str(binding.root_action.id)
        steps: list[dict[str, Any]] = []
        for sidx in sorted(model._index_lookup):
            rec = c.record(model, sidx)
            if rec.tag == "macro" and not done:
                done = True
                open_macro(rec)
                run = Run(key, rec, model)
                run.steps = steps
                drive(run)
        if steps:
            result["bindings"].append({"root": key, "steps": steps})
    assert done, "no macro in the golden profile"
    c.write(OUT / "macro.json", result)


if __name__ == "__main__":
    sys.path.insert(0, str(c.ROOT / "test" / "golden_files"))
    try:
        main()
    finally:
        sys.stdout.flush()
