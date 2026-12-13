# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Condition's editor (UI side; registered by gremlin.ui.action_models).

The editor models are Rust (`ConditionModel`, one editor for each kind of
condition, one for each kind of comparator and the hat list, in the Rust UI
module, H24 part b); the rules are in
native/crates/ui/src/action_editors/condition.rs. This keeps the data's side:
the conditions as the rules read them, the world they ask about (sticks, OSC,
Logical Device, vJoy, keys), what they changed written back, and the notices
that tell editors about a change made on the condition itself.

Writing back goes through the objects' `__dict__` (uncounted) and then
`note_edit()` once for each counted edit the rule listed, so the title's edit
count moves exactly as the Python editor's own assignments moved it."""

from __future__ import annotations

from typing import TYPE_CHECKING, Any, cast

import shiboken6
from PySide6 import QtCore

import action_plugins.condition as cond_mod
from action_plugins.condition import condition as ca
from action_plugins.condition.comparator import (
    DirectionComparator,
    PressedComparator,
    RangeComparator,
)
from gremlin import error
from gremlin.edits import edit_count, note_edit
from gremlin.keyboard import key_from_code
from gremlin.logical_device import LogicalDevice
from gremlin.modules import output
from gremlin.signal import signal
from gremlin.types import (
    ConditionType,
    HatDirection,
    InputType,
    LogicalOperator,
)
from gremlin.ui import input_identifier, rust_action_editors

if TYPE_CHECKING:
    from gremlin.ui.rust_action_editors import _Record

# The kinds a new vJoy condition can start on, in the order looked at.
_VJOY_KINDS = [InputType.JoystickButton, InputType.JoystickAxis, InputType.JoystickHat]

_CLASSES: dict[str, type[ca.AbstractCondition]] = {
    "joystick": ca.JoystickCondition,
    "keyboard": ca.KeyboardCondition,
    "current_input": ca.CurrentInputCondition,
    "vjoy": ca.VJoyCondition,
    "logical_device": ca.LogicalDeviceCondition,
}


def _qml_path(_rec: object) -> str:
    return (
        "file:///"
        + QtCore.QFile("core_plugins:condition/ConditionAction.qml").fileName()
    )


def _it(name: str) -> InputType:
    return InputType.to_enum(name)


def _kind(cond: ca.AbstractCondition) -> str:
    return ConditionType.to_string(cond.condition_type)


# ---- the conditions as the rules read them ---------------------------------


def _comparator_json(comparator: object) -> dict | None:
    if comparator is None:
        return None
    if isinstance(comparator, RangeComparator):
        return {"type": "range", "lower": comparator.lower, "upper": comparator.upper}
    if isinstance(comparator, PressedComparator):
        return {
            "type": "pressed",
            "is_pressed": comparator.is_pressed,
            "test": comparator.test,
        }
    assert isinstance(comparator, DirectionComparator)
    return {
        "type": "direction",
        "directions": [d.name for d in comparator.directions],
    }


def _state_json(state: object) -> dict:
    if isinstance(state, ca.VJoyCondition.State):
        return {
            "k": "vjoy",
            "id": state.vjoy_id,
            "t": InputType.to_string(state.input_type),
            "input": state.input_id,
        }
    if isinstance(state, ca.KeyboardCondition.State):
        key = state.key
        return {
            "k": "key",
            "scan": key.scan_code,
            "ext": bool(key.is_extended),
            "name": key.name,
        }
    if isinstance(state, ca.JoystickCondition.State):
        return {
            "k": "joy",
            "guid": str(state.device_uuid),
            "t": InputType.to_string(state.input_type),
            "input": state.input_id,
            "osc_uid": state.osc_uid,
            "joystick": state.joystick is not None,
            "lookup": state.device_lookup is not None,
        }
    if isinstance(state, ca.LogicalDeviceCondition.State):
        return {
            "k": "logical",
            "t": InputType.to_string(state.input_type),
            "input": state.input_id,
            "uid": state.uid,
            "present": state.input is not None,
        }
    return {"k": "current"}


def _cond_json(cond: ca.AbstractCondition) -> dict:
    return {
        "key": id(cond),
        "kind": _kind(cond),
        "comparator": _comparator_json(cond.comparator),
        "comparator_key": id(cond.comparator) if cond.comparator is not None else 0,
        "states": [_state_json(s) for s in cond._states],  # noqa: SLF001
    }


def _conds(rec: _Record) -> dict[int, ca.AbstractCondition]:
    """Every condition an editor was made for, kept while this editor lives
    (a removed condition's editor keeps working on it)."""
    return cast("dict[int, ca.AbstractCondition]", rec.extra.setdefault("conds", {}))


def _cmps(rec: _Record) -> dict[int, object]:
    """Every comparator an editor was made for (its editor keeps reading the
    one it was made for, as the Python editor did)."""
    return cast("dict[int, object]", rec.extra.setdefault("cmps", {}))


def _behavior_name(rec: _Record) -> str:
    return InputType.to_string(rec.data.behavior_type)  # type: ignore[attr-defined]


def _list(rec: _Record) -> dict:
    data = cast(cond_mod.ConditionData, rec.data)
    found = []
    for cond in data.conditions:
        _conds(rec)[id(cond)] = cond
        if cond.comparator is not None:
            _cmps(rec)[id(cond.comparator)] = cond.comparator
        found.append(_cond_json(cond))
    return {
        "op": data.logical_operator.value,
        "behavior": _behavior_name(rec),
        "conds": found,
    }


def _one(rec: _Record, key: int) -> dict | None:
    cond = _conds(rec).get(key)
    if cond is None:
        return None
    if cond.comparator is not None:
        _cmps(rec)[id(cond.comparator)] = cond.comparator
    return {
        "op": 2,
        "behavior": _behavior_name(rec),
        "cond": _cond_json(cond),
    }


def _comparator_of(rec: _Record, key: int) -> dict | None:
    """What a comparator's editor reads: its comparator and its kind of test."""
    comparator = _cmps(rec).get(key)
    if comparator is None:
        return None
    return {"cmp": _comparator_json(comparator)}


# ---- the world the rules ask about ----------------------------------------


def _pair(ident: Any) -> list | None:  # noqa: ANN401
    if ident is None:
        return None
    if isinstance(ident, tuple):
        return [InputType.to_string(ident[0]), int(ident[1])]
    return [InputType.to_string(ident.type), int(ident.id)]


def _env(_rec: _Record, name: str, *args: Any) -> Any:  # noqa: ANN401
    from action_plugins.map_to_logical_device import resolve_logical_reference
    from gremlin import common, device_aliases, osc_persist
    from gremlin.ui.rust_action_editors import uuid_of

    match name:
        case "logical_controls":
            return [
                [InputType.to_string(c.type), c.id]
                for c in LogicalDevice().inputs_of_type()
            ]
        case "logical_resolve":
            uid, kind, number = args
            ident, found = resolve_logical_reference(uid, _it(kind), number)
            return [_pair(ident), found]
        case "logical_label":
            ident, _ = resolve_logical_reference(None, _it(args[0]), args[1])
            return LogicalDevice()[ident].label if ident is not None else None
        case "logical_guid":
            return str(LogicalDevice().device_guid)
        case "first_claimed_output":
            found = output.first_claimed_output(_VJOY_KINDS)
            if found is None:
                return None
            return [int(found[0]), InputType.to_string(found[1]), int(found[2])]
        case "vjoy_module_name":
            return output.vjoy_module_name(args[0]) or None
        case "key_name":
            return key_from_code(args[0], args[1]).name
        case "joystick_present":
            with error.quiet():
                try:
                    ca.Joystick()[uuid_of(args[0])]
                except error.GremlinError:
                    return False
            return True
        case "has_mapping":
            return ca.DeviceDatabase().get_mapping_by_uuid(uuid_of(args[0])) is not None
        case "input_name":
            mapping = ca.DeviceDatabase().get_mapping_by_uuid(uuid_of(args[0]))
            return mapping.input_name((_it(args[1]), args[2]))
        case "ui_string":
            return common.input_to_ui_string(_it(args[0]), args[1])
        case "shown_name":
            return device_aliases.shown_name(uuid_of(args[0])) or ""
        case "osc_resolve":
            uid, kind, number = args
            ident, found = osc_persist.resolve_osc_reference(uid, _it(kind), number)
            return [_pair(ident), found]
        case "osc_identifier":
            return _pair(osc_persist.osc_rows().identifier_of_uid(args[0]))
        case "osc_label":
            row = osc_persist.osc_rows().by_uid(args[0])
            return row.label if row is not None else None
        case "osc_rows":
            return [
                [r.uid, r.label, InputType.to_string(r.input_type)]
                for r in osc_persist.osc_rows().rows()
            ]
    raise KeyError(name)


# ---- writing back ----------------------------------------------------------


def _make_comparator(cj: dict) -> object:
    match cj["type"]:
        case "range":
            return RangeComparator(cj["lower"], cj["upper"])
        case "pressed":
            return PressedComparator(cj["is_pressed"], cj["test"])
    return DirectionComparator([HatDirection[n] for n in cj["directions"]])


def _write_comparator(comparator: object, cj: dict) -> None:
    """The comparator's fields as the rule left them, in place (the editors
    hold the object): a direction list keeps being the same list."""
    fields = vars(comparator)
    match cj["type"]:
        case "range":
            # Only what changed (an int read from a profile stays an int).
            for name in ("lower", "upper"):
                if fields[name] != cj[name]:
                    fields[name] = cj[name]
        case "pressed":
            fields["is_pressed"], fields["test"] = cj["is_pressed"], cj["test"]
        case "direction":
            fields["directions"][:] = [HatDirection[n] for n in cj["directions"]]


def _make_state(sj: dict) -> object:
    from gremlin.ui.rust_action_editors import uuid_of

    match sj["k"]:
        case "vjoy":
            return ca.VJoyCondition.State(sj["id"], _it(sj["t"]), sj["input"])
        case "key":
            return ca.KeyboardCondition.State(sj["scan"], sj["ext"])
        case "logical":
            return ca.LogicalDeviceCondition.State(_it(sj["t"]), sj["input"], sj["uid"])
        case "current":
            return ca.CurrentInputCondition.State()
    # A stick's state without the constructor: it logs a missing stick and the
    # rule already did.
    made = ca.JoystickCondition.State.__new__(ca.JoystickCondition.State)
    guid = uuid_of(sj["guid"])
    joystick = None
    if sj["joystick"]:
        with error.quiet():
            try:
                joystick = ca.Joystick()[guid]
            except error.GremlinError:
                joystick = None
    vars(made).update(
        device_uuid=guid,
        input_type=_it(sj["t"]),
        input_id=sj["input"],
        osc_uid=sj["osc_uid"],
        joystick=joystick,
        device_lookup=ca.DeviceDatabase().get_mapping_by_uuid(guid)
        if sj["lookup"]
        else None,
    )
    return made


def _write_cond(cond: ca.AbstractCondition, cj: dict) -> None:
    """The condition's comparator and states as the rule left them."""
    fields = vars(cond)
    new = cj["comparator"]
    held = cond.comparator
    if new is None:
        fields["_comparator"] = None
    elif held is None or _comparator_json(held)["type"] != new["type"]:  # type: ignore[index]
        fields["_comparator"] = _make_comparator(new)
    else:
        _write_comparator(held, new)
    old_states = cond._states  # noqa: SLF001
    states: list[object] = []
    for n, sj in enumerate(cj["states"]):
        if n < len(old_states) and _state_json(old_states[n]) == sj:
            states.append(old_states[n])
        else:
            states.append(_make_state(sj))
    fields["_states"] = states


def _topped_up(before: int, expected: int) -> None:
    """The counted edits the rule listed, moved onto the title's edit count."""
    for _ in range(expected - (edit_count() - before)):
        note_edit()


def _apply_one(rec: _Record, key: int, cj: dict, expected: int) -> None:
    before = edit_count()
    _write_cond(_conds(rec)[key], cj)
    _topped_up(before, expected)


def _apply_comparator(rec: _Record, key: int, cj: dict, expected: int) -> None:
    before = edit_count()
    _write_comparator(_cmps(rec)[key], cj)
    _topped_up(before, expected)


def _set_operator(rec: _Record, value: int, expected: int) -> None:
    before = edit_count()
    vars(cast(cond_mod.ConditionData, rec.data))["logical_operator"] = LogicalOperator(
        value
    )
    _topped_up(before, expected)


def _append(rec: _Record, kind: str, cj: dict, expected: int) -> int:
    """A new condition of the rule's making goes onto the list."""
    before = edit_count()
    cls = _CLASSES[kind]
    cond = cls.__new__(cls)
    vars(cond).update(
        _condition_type=next(
            c for c in ConditionType if ConditionType.to_string(c) == kind
        ),
        _comparator=None,
        _states=[],
        _watchers=[],
    )
    _write_cond(cond, cj)
    cast(cond_mod.ConditionData, rec.data).conditions.append(cond)
    _conds(rec)[id(cond)] = cond
    _topped_up(before, expected)
    return id(cond)


def _note(_rec: _Record, expected: int) -> None:
    """Counted edits the rule listed that changed no data (an add that raised)."""
    _topped_up(edit_count(), expected)


def _remove(rec: _Record, index: int, expected: int) -> int:
    """The condition at `index` leaves the list; its key, so its editor can
    stop following anything."""
    before = edit_count()
    conditions = cast(cond_mod.ConditionData, rec.data).conditions
    removed = conditions[index]
    del conditions[index]
    _topped_up(before, expected)
    return id(removed)


# ---- editors told about changes, and the device-name followers -------------


class _Watcher:
    """Tells a condition's Rust editor about a change made on the condition
    itself (a new input kind), and follows device names for a Joystick one."""

    def __init__(self, rec: _Record, key: int, address: int, joystick: bool) -> None:
        self.rec = rec
        self.key = key
        self.address = address
        self.joystick = joystick
        self.connected = False
        cast("dict[int, _Watcher]", rec.extra.setdefault("watchers", {}))[key] = self
        _conds(rec)[key].watch(self.changed)
        if joystick:
            signal.deviceNamesChanged.connect(self.follow)
            self.connected = True

    def _live(self) -> bool:
        qobject = self.rec.qobject
        if qobject is None or not shiboken6.isValid(qobject):
            return False
        return self.rec.handle in rust_action_editors.records()

    def changed(self, what: str) -> None:
        if self._live():
            rust_action_editors.invoke_address(self.address, "conditionChanged", what)

    def follow(self) -> None:
        if self._live():
            rust_action_editors.invoke_address(self.address, "followNames")
        else:
            self.dispose()

    def dispose(self) -> None:
        if self.connected:
            self.connected = False
            signal.deviceNamesChanged.disconnect(self.follow)


def _created(rec: _Record, key: int, address: int, joystick: bool) -> None:
    """A condition's editor was made: it follows the condition (and, for a
    Joystick one, device names), in the order editors were made."""
    _Watcher(rec, key, address, bool(joystick))


def _dispose(rec: _Record, key: int) -> None:
    """The condition left the list: its editor stops following anything."""
    watcher = cast("dict[int, _Watcher]", rec.extra.get("watchers", {})).get(key)
    if watcher is not None:
        watcher.dispose()


def _notice(rec: _Record, name: str) -> None:
    """The program's notices; `showNotification:<title>:<text>` carries both."""
    if name.startswith("showNotification:"):
        _, title, text = name.split(":", 2)
        signal.showNotification.emit(title, text)
        return
    getattr(signal, name).emit()


def _identifier_made(rec: _Record, parent: int, kind: str, number: int) -> int:
    """A new InputIdentifier of the logical control, owned by the QObject at
    `parent`; its address."""
    owner = cast(QtCore.QObject, shiboken6.wrapInstance(parent, QtCore.QObject))
    made = input_identifier.make(LogicalDevice().device_guid, _it(kind), number, owner)
    return int(shiboken6.getCppPointer(made)[0])


def _identifier_read(_rec: _Record, address: int) -> list:
    found = shiboken6.wrapInstance(address, QtCore.QObject)
    _guid, kind, number = input_identifier.fields(found)
    return [InputType.to_string(kind), int(number)]


def _register(rec: _Record, cond: ca.AbstractCondition) -> None:
    """A condition with no list: the record knows it by its key."""
    _conds(rec)[id(cond)] = cond


rust_action_editors.register_tag(
    "condition",
    {
        "qml_path": _qml_path,
        "cond_list": _list,
        "cond_one": _one,
        "cond_cmp": _comparator_of,
        "cond_env": _env,
        "cond_apply": _apply_one,
        "cond_apply_cmp": _apply_comparator,
        "cond_set_operator": _set_operator,
        "cond_append": _append,
        "cond_note": _note,
        "cond_remove": _remove,
        "cond_register": _register,
        "cond_kind": lambda _rec, cond: _kind(cond),
        "cond_created": _created,
        "cond_dispose": _dispose,
        "cond_identifier": _identifier_made,
        "cond_identifier_read": _identifier_read,
        "program": _notice,
    },
)

model = rust_action_editors.RustModel("condition", "ConditionModel")


def comparator_model(comparator: object) -> Any:  # noqa: ANN401
    """A new editor of a comparator that is in no condition."""
    kind = _comparator_json(comparator)["type"]  # type: ignore[index]
    return rust_action_editors.solo_comparator_editor("condition", comparator, kind)


def condition_model(
    cond: ca.AbstractCondition, parent: QtCore.QObject | None = None
) -> Any:  # noqa: ANN401
    """A new editor of a condition that is in no list (the Rust editor of the
    condition, its own record); the condition's editors by kind."""
    return rust_action_editors.solo_condition_editor("condition", cond, parent)
