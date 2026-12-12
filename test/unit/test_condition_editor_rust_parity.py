# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""The Rust Condition editor (action_editor_models/condition_model.rs on
action_editors/condition.rs) against its frozen Python model
(testdata/frozen_models/condition.py), driven by the golden generator's own
fake world (sticks, OSC, Logical Device, vJoy, keys) and random steps: the
values every editor shows, the data left in the condition objects after each
step, the signals each editor and comparator sent (and the order), the program's
notices, the logged errors, the edit count, a removed editor no longer following
device names, and the hat list."""

from __future__ import annotations

import importlib.util
import logging
import random
import sys
import uuid
from pathlib import Path
from types import ModuleType
from typing import Any

import pytest
import rust_condition  # pyright: ignore[reportMissingImports]  (test/)
import shiboken6
from PySide6 import QtCore

from action_plugins.condition import condition as ca
from action_plugins.condition import model as rust_model
from action_plugins.condition.comparator import (
    DirectionComparator,
    PressedComparator,
    RangeComparator,
)
from gremlin import device_aliases, edits, osc_persist
from gremlin.signal import signal as program_signal
from gremlin.types import InputType, LogicalOperator
from gremlin.ui import input_identifier
from gremlin.ui.action_model import SequenceIndex
from test.unit.frozen_input_identifier import InputIdentifier as FrozenIdentifier

_GEN = (
    Path(__file__).resolve().parents[2]
    / "native/crates/ui/src/action_editors/testdata/gen_condition.py"
)


def _gen() -> ModuleType:
    """The golden generator as a module (its fake world and helpers)."""
    spec = importlib.util.spec_from_file_location("gen_condition_parity", _GEN)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    sys.modules["gen_condition_parity"] = module
    spec.loader.exec_module(module)
    return module


def _raw(obj: Any) -> Any:  # noqa: ANN401
    return getattr(obj, "__dict__", {}).get("qobject", getattr(obj, "qobject", obj))


class _Restore:
    """What the fake world patches, put back after a run."""

    def __init__(self, gen: ModuleType) -> None:
        import action_plugins.map_to_logical_device as ld_mod
        from gremlin import input_cache

        self.saved = [
            (o, a, getattr(o, a))
            for o, a in [
                (ca, "Joystick"),
                (ca, "DeviceDatabase"),
                (ca, "LogicalDevice"),
                (ca, "output"),
                (ca, "note_edit"),
                (device_aliases, "shown_name"),
                (ld_mod, "resolve_logical_reference"),
                (osc_persist, "osc_rows"),
                (edits, "note_edit"),
                (gen.cm, "LogicalDevice"),
                (gen.cm, "output"),
                (gen.cm, "note_edit"),
                (rust_model, "LogicalDevice"),
                (rust_model, "output"),
                (input_cache, "Joystick"),
            ]
        ]

    def __enter__(self) -> None:
        return None

    def __exit__(self, *_a: object) -> None:
        for obj, name, value in reversed(self.saved):
            setattr(obj, name, value)


def _drive(gen: ModuleType, make: Any, rust: bool, variant: int, seed: int) -> list:  # noqa: ANN401, C901, PLR0912, PLR0915
    rng = random.Random(f"cond-{seed}-{variant}")
    rec: list[str] = []
    logger = logging.getLogger("system")
    old = (logger.handlers, logger.level, logger.propagate)
    logger.setLevel(logging.DEBUG)
    logger.propagate = False
    logger.handlers = [gen._Recorder(rec)]  # noqa: SLF001
    env = gen.make_env(rng, variant)
    real_note = edits.note_edit
    gen.install_fakes(env, rec)
    # Edits are counted, not listed: the real counter stays.
    edits.note_edit = real_note
    gen.cm.note_edit = real_note
    ca.note_edit = real_note
    rust_model.LogicalDevice = gen.cm.LogicalDevice
    rust_model.output = type(
        "O",
        (),
        {
            "first_claimed_output": staticmethod(gen.cm.output.first_claimed_output),
            "vjoy_module_name": staticmethod(ca.output.vjoy_module_name),
        },
    )
    behavior = rng.choice(["axis", "button", "hat", "key", "mouse"])
    data = gen.cond_mod.create(gen.IT[behavior])
    if rng.random() < 0.5:
        data.logical_operator = LogicalOperator.Any
    data.conditions = gen.build_initial(rng, variant, env)
    parent = QtCore.QObject()
    index = SequenceIndex(None, None, 0)
    model = make(data, gen.Binding(), index, index, parent)
    program_signal.actionsChanged.connect(
        lambda *a: rec.append("program:actionsChanged")
    )
    for name in ("conditionsChanged", "logicalOperatorChanged"):
        getattr(model, name).connect(lambda *a, n=name: rec.append(f"sig:{n}"))

    connected: set[int] = set()
    kept: list[Any] = []

    def where(owner: Any) -> str:  # noqa: ANN401
        if rust:
            mine = int(shiboken6.getCppPointer(_raw(owner))[0])
            for i, m in enumerate(model.conditions):
                if int(shiboken6.getCppPointer(_raw(m))[0]) == mine:
                    return str(i)
            return "stale"
        for i, c in enumerate(data.conditions):
            if c is owner.condition:
                return str(i)
        return "stale"

    def hook(obj: Any, owner: Any, prefix: str) -> None:  # noqa: ANN401
        key = int(shiboken6.getCppPointer(_raw(obj))[0])
        if key in connected:
            return
        connected.add(key)
        kept.append(obj)  # no address is made again while the run lasts
        meta = _raw(obj).metaObject()
        for i in range(
            QtCore.QObject.staticMetaObject.methodCount(), meta.methodCount()
        ):
            m = meta.method(i)
            if m.methodType() == QtCore.QMetaMethod.MethodType.Signal:
                name = bytes(m.name().data()).decode()
                if name in ("followNames",):
                    continue
                getattr(obj, name).connect(
                    lambda *a, n=name: rec.append(f"sig:{prefix}{n}[{where(owner)}]")
                )

    def cond_state(m: Any) -> dict:  # noqa: ANN401
        d: dict[str, Any] = {
            "type": m.conditionType,
            "canSwitch": m.canSwitch,
            "isValid": m.isValid,
        }
        mark = len(rec)
        try:
            d["states"] = list(m.states)
        except Exception as e:  # noqa: BLE001
            d["states"] = f"!{type(e).__name__}"
        for line in rec[mark:]:
            # A Rust property read that raised logs it and reads empty.
            if " raised: " in line:
                d["states"] = "!" + line.split(" raised: ", 1)[1].split(":", 1)[0]
        cmp = m.comparator
        if cmp is not None:
            hook(cmp, m, "comparator.")
            d["typeName"] = cmp.typeName
            if cmp.typeName == "direction":
                hook(cmp.model, m, "comparator.hat.")
                d["hats"] = {n: bool(getattr(cmp.model, f"hat{n}")) for n in gen.HATS}
            elif cmp.typeName == "range":
                d["limits"] = [cmp.lowerLimit, cmp.upperLimit]
            else:
                d["pressed"] = [cmp.isPressed, cmp.test]
        if d["type"] == "vjoy":
            d["vjoy"] = [m.vjoyDeviceId, m.vjoyInputId, m.vjoyInputType]
        if d["type"] == "logical_device":
            try:
                ident = m.logicalInputIdentifier
                if ident is None:  # a Rust read that raised logs it and reads null
                    raise IndexError
                guid, kind, number = input_identifier.fields(
                    getattr(ident, "qobject", ident)
                )
                d["logical"] = [InputType.to_string(kind), number, str(guid)]
            except Exception as e:  # noqa: BLE001
                d["logical"] = f"!{type(e).__name__}"
        return d

    def state() -> dict:
        models = model.conditions
        for m in models:
            hook(m, m, "")
        return {
            "op": model.logicalOperator,
            "conds": [cond_state(m) for m in models],
            "data": [gen.cond_json(c) for c in data.conditions],
        }

    results: list = [state()]
    rec.clear()
    ops = [
        "add", "add", "remove", "setop", "lower", "upper", "pressed", "test",
        "hat", "vdev", "vid", "vtype", "kb", "joy", "joy", "joy", "osc", "osc",
        "logical", "plug", "names", "readonly",
    ]  # fmt: skip
    try:
        for _ in range(60):
            op = rng.choice(ops)
            kinds = [gen.ca_kind(c) for c in data.conditions]

            def pick(kind: str | None = None) -> int | None:
                pool = [i for i, k in enumerate(kinds) if kind is None or k == kind]
                return rng.choice(pool) if pool else None

            call: Any = None
            ret: Any = None
            if op == "add":
                v = rng.choice([1, 2, 3, 4, 5, 1, 4, 5, 0, 6])
                call = lambda v=v: model.addCondition(v)  # noqa: E731
            elif op == "remove":
                v = rng.choice([-5, -1, 0, 1, 2, 3, 6])
                call = lambda v=v: model.removeCondition(v)  # noqa: E731
            elif op == "setop":
                v = rng.choice(["1", "2", "3", "0", "x", "", " 2 ", "+1", "1_0", "-1"])
                call = lambda v=v: setattr(model, "logicalOperator", v)  # noqa: E731
            elif op in ("lower", "upper"):
                c = gen.pick_cmp(data, RangeComparator, rng)
                if c is not None:
                    v = rng.choice([0.0, 1.0, -1.0, 0.5, 2.0, -0.25])
                    name = "lowerLimit" if op == "lower" else "upperLimit"
                    call = lambda c=c, v=v, name=name: setattr(  # noqa: E731
                        model.conditions[c].comparator, name, v
                    )
            elif op in ("pressed", "test"):
                c = gen.pick_cmp(data, PressedComparator, rng)
                if c is not None:
                    v = (
                        rng.random() < 0.5
                        if op == "pressed"
                        else rng.choice(["pressed", "switched", "bogus", ""])
                    )
                    name = "isPressed" if op == "pressed" else "test"
                    call = lambda c=c, v=v, name=name: setattr(  # noqa: E731
                        model.conditions[c].comparator, name, v
                    )
            elif op == "hat":
                c = gen.pick_cmp(data, DirectionComparator, rng)
                if c is not None:
                    name = rng.choice(gen.HATS)
                    v = rng.random() < 0.6
                    call = lambda c=c, name=name, v=v: setattr(  # noqa: E731
                        model.conditions[c].comparator.model, f"hat{name}", v
                    )
            elif op in ("vdev", "vid", "vtype"):
                c = pick("vjoy")
                if c is not None:
                    if op == "vdev":
                        v: Any = rng.choice([1, 2, 3, 4])
                        prop = "vjoyDeviceId"
                    elif op == "vid":
                        v = rng.choice([1, 2, 3])
                        prop = "vjoyInputId"
                    else:
                        v = rng.choice(
                            [
                                "axis",
                                "button",
                                "hat",
                                "key",
                                "mouse",
                                "bogus",
                                "Button",
                                "HAT",
                            ]
                        )
                        prop = "vjoyInputType"
                    call = lambda c=c, v=v, prop=prop: setattr(  # noqa: E731
                        model.conditions[c], prop, v
                    )
            elif op in ("kb", "joy"):
                c = pick("keyboard" if op == "kb" else "joystick")
                if c is not None:
                    if op == "kb":
                        kind = rng.choice(["keys", "keys", "none", "joy"])
                        if kind == "none":
                            evs: list[Any] = []
                        elif kind == "joy":
                            evs = [["axis", gen.GUIDS[0], 1]]
                        else:
                            evs = [
                                ["key", *rng.choice(gen.SCANS)]
                                for _ in range(rng.choice([1, 2]))
                            ]
                    else:
                        kind = rng.choice(
                            ["one", "one", "two", "mixed", "none", "mouse"]
                        )
                        t = rng.choice(["axis", "button", "hat"])
                        guids = [*gen.GUIDS, gen.OSC]
                        if kind == "none":
                            evs = []
                        elif kind == "mixed":
                            evs = [
                                ["axis", gen.GUIDS[0], 1],
                                ["button", gen.GUIDS[1], 2],
                            ]
                        elif kind == "mouse":
                            evs = [["mouse", gen.GUIDS[0], 1]]
                        elif kind == "two":
                            evs = [
                                [t, rng.choice(guids), rng.choice([1, 2, 3])]
                                for _ in range(2)
                            ]
                        else:
                            evs = [[t, rng.choice(guids), rng.choice([1, 2, 3])]]
                    events = [gen.make_event(e) for e in evs]
                    payload = rust_condition.plain(events) if rust else events

                    def call(c: int = c, p: Any = payload) -> None:  # noqa: ANN401
                        model.conditions[c].updateFromUserInput(p)

            elif op == "osc":
                c = pick("joystick")
                if c is not None:
                    v = rng.choice(["o-btn", "o-axs", "o-hat", "gone", ""])
                    call = lambda c=c, v=v: model.conditions[c].setOscInput(v)  # noqa: E731
            elif op == "logical":
                c = pick("logical_device")
                if c is not None:
                    t = rng.choice(["axis", "button", "hat"])
                    n = rng.choice([1, 1, 2])
                    ident = (
                        input_identifier.make(uuid.UUID(gen.LD_GUID), gen.IT[t], n)
                        if rust
                        else FrozenIdentifier(uuid.UUID(gen.LD_GUID), gen.IT[t], n)
                    )
                    call = lambda c=c, i=ident: setattr(  # noqa: E731
                        model.conditions[c], "logicalInputIdentifier", i
                    )
            elif op == "plug":
                g = rng.choice(gen.GUIDS)

                def call(g: str = g) -> None:
                    if g in env["connected"]:
                        env["connected"].remove(g)
                    else:
                        env["connected"].append(g)
            elif op == "names":
                call = lambda: program_signal.deviceNamesChanged.emit()  # noqa: E731
            else:

                def call() -> None:
                    nonlocal ret
                    ret = {
                        "ops": [model.logicalOperators, model.conditionOperators],
                        "osc": [
                            m.oscInputs
                            for m in model.conditions
                            if m.conditionType == "joystick"
                        ],
                    }

            if call is None:
                continue
            rec.clear()
            start = edits.edit_count()
            try:
                call()
            except Exception as e:  # noqa: BLE001
                # A Rust slot logs a raise (RUST-H8-SLOT-RAISE) and Python raised it.
                if not rust:
                    rec.append(f"raised:{type(e).__name__}")
            QtCore.QCoreApplication.processEvents()
            effects = list(rec)
            if rust:
                # A Rust slot cannot raise: it logs "<slot> raised: <class>: <text>".
                effects = [
                    "raised:" + e.split(" raised: ", 1)[1].split(":", 1)[0]
                    if " raised: " in e
                    else e
                    for e in effects
                ]
            counted = edits.edit_count() - start
            if op == "plug":
                effects = []
            snapshot = list(effects)
            rec.clear()
            results.append(
                {
                    "op": op,
                    "effects": snapshot,
                    "ret": ret,
                    "edits": counted,
                    "state": state(),
                }
            )
            rec.clear()
    finally:
        model.dispose()
        logger.handlers, logger.level, logger.propagate = old[0], old[1], old[2]
    return results


@pytest.mark.parametrize("seed", [5, 11, 23, 42, 77, 101])
@pytest.mark.parametrize("variant", range(4))
def test_the_rust_condition_editor_does_what_the_python_model_did(
    variant: int, seed: int, qapp: object
) -> None:
    gen = _gen()
    runs = []
    for rust in (False, True):
        with _Restore(gen):
            make = rust_model.model if rust else gen.cm.model
            runs.append(_drive(gen, make, rust, variant, seed))
    py, rs = runs
    assert len(py) == len(rs)
    for n, (want, got) in enumerate(zip(py, rs, strict=True)):
        if got != want and n:
            short = lambda r: (r["op"], r["effects"], r["edits"], r["ret"])  # noqa: E731
            assert short(got) == short(want), f"step {n}"
        assert got == want, f"step {n}"


def test_a_removed_editor_still_reads_its_condition_and_comparator(
    qapp: object,
) -> None:
    """The disposed Python editor kept reading (it only stopped following device
    names); so does the Rust one."""
    import action_plugins.condition as cond_mod

    gen = _gen()
    seen = []
    for rust in (False, True):
        with _Restore(gen):
            data = cond_mod.create(InputType.JoystickAxis)
            data.conditions = [ca.CurrentInputCondition(), ca.CurrentInputCondition()]
            for c in data.conditions:
                c.set_input_type(InputType.JoystickAxis)
            make = rust_model.model if rust else gen.cm.model
            index = SequenceIndex(None, None, 0)
            owner = QtCore.QObject()
            model = make(data, gen.Binding(), index, index, owner)
            editors = list(model.conditions)
            model.removeCondition(0)
            gone = editors[0]
            comparator = gone.comparator
            seen.append(
                (
                    gone.conditionType,
                    gone.isValid,
                    list(gone.states),
                    None if comparator is None else comparator.typeName,
                    None if comparator is None else comparator.lowerLimit,
                    len(model.conditions),
                )
            )
            if rust:
                comparator.lowerLimit = -0.5
                assert comparator.lowerLimit == -0.5
            model.dispose()
    assert seen[0] == seen[1]
    assert seen[0][3] == "range"
