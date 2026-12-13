# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only
# TEMP (TMP-4): removed at J3 (the switch); hybrid-only, whole file

"""The Python side of the action editor models on Rust (05, Rust port stage H,
H24 part b). An editor model whose action moved is a Rust QObject made by
`gremlin_ui.new_action_editor`; the action's data stays here (the profile
saves it and the run-time code reads it). Each editor has a record under a
handle (data, binding model, sequence indices); the Rust model calls
`Backend.call(handle, name, *args)` to read and write it and for the
program's notices. The binding model keeps a `RustEditor` for each: the
Python view of the editor (`action_data`, `sequence_index`, `dispose`,
`actionBehavior`) whose `qobject` is what QML gets.

UI code: it reads the profile's data and the binding model."""

from __future__ import annotations

import enum
import functools
import itertools
import math
import uuid
from collections.abc import Callable
from typing import TYPE_CHECKING, Any, cast

import shiboken6
from PySide6 import QtCore

from gremlin import rust_ui, shared_state, trace
from gremlin.edits import note_edit
from gremlin.signal import signal
from gremlin.types import ActionActivationMode, InputType

if TYPE_CHECKING:
    from gremlin.base_classes import AbstractActionData
    from gremlin.ui.action_model import SequenceIndex
    from gremlin.ui.profile import InputItemBindingModel

_installed = False
_handles = itertools.count(1)
_records: dict[int, _Record] = {}

# Per action tag: what the editor's own functions are (name -> function of
# the record and the call's arguments), the QML file and the behavior.
_TAG_CALLS: dict[str, dict[str, Callable[..., Any]]] = {}
_TAG_METHODS: dict[str, dict[str, Callable[..., Any]]] = {}


class _Record:
    """One editor's data, binding model and place."""

    def __init__(
        self,
        handle: int,
        tag: str,
        data: AbstractActionData,
        binding: InputItemBindingModel,
        index: SequenceIndex,
        parent_index: SequenceIndex,
    ) -> None:
        self.handle = handle
        self.tag = tag
        self.data = data
        self.binding = binding
        self.index = index
        self.parent_index = parent_index
        # The action appendAction's library.create made, for insert_action.
        self.pending: AbstractActionData | None = None
        self.qobject: QtCore.QObject | None = None
        # The binding model's (or owner's) view of the editor.
        self.view: RustEditor | None = None
        # Editor-specific state the Python side keeps (e.g. the curve last read).
        self.extra: dict[str, object] = {}


def _address(obj: object) -> int:
    """The QObject address of an editor model QML gets (a Python model's
    own, a Rust one's qobject)."""
    return int(shiboken6.getCppPointer(qml_object(obj))[0])


def address_of(obj: object) -> int:
    """The QObject address of a Python or Rust model (for the Rust side)."""
    return _address(obj)


def behavior_of(rec: _Record) -> str:
    """The editor's action behavior (the editor's own or its parent's)."""
    return _behavior(rec)


def records() -> dict[int, _Record]:
    """The editors' records by handle (the live ones)."""
    return _records


def uuid_of(text: str) -> uuid.UUID:
    return uuid.UUID(text)


def invoke_address(address: int, name: str, *args: object) -> object:
    """Calls a Rust editor object's slot by the object's address."""
    return rust_ui.load().editor_invoke(address, name, list(args))


def editor_of(qobject: QtCore.QObject | None) -> RustEditor | None:
    """The RustEditor whose model is `qobject` (what QML or a Qt property
    handed back), None for none."""
    if qobject is None:
        return None
    if isinstance(qobject, RustEditor):
        return qobject
    address = int(shiboken6.getCppPointer(qobject)[0])
    for rec in _records.values():
        if rec.qobject is not None and _address(rec.qobject) == address:
            return rec.view
    return None


def qml_object(model: object) -> QtCore.QObject:
    """What QML gets for an editor: the Rust model's QObject, or the Python
    model itself."""
    if isinstance(model, RustEditor):
        return model.qobject
    assert isinstance(model, QtCore.QObject)
    return model


# ---- the base editor (ActionModel) ---------------------------------------


def _parent_behavior(rec: _Record) -> str:
    """`_action_behavior`: the parent editor's actionBehavior."""
    parent = rec.binding.get_action_model_by_sidx(rec.parent_index.index)
    return str(parent.actionBehavior)


def _behavior(rec: _Record) -> str:
    own = _TAG_CALLS.get(rec.tag, {}).get("behavior")
    return own(rec) if own is not None else _parent_behavior(rec)


def _base_state(rec: _Record) -> list:
    """The base rules' state, the AttributeError text reading the binding's
    root action gives (a detached editor's stand-in binding has none) and
    whether the editor is detached."""
    data, binding = rec.data, rec.binding
    root_error: str | None = None
    try:
        is_root = data == binding.root_action
    except AttributeError as e:
        is_root, root_error = False, str(e)
    parent = binding.parent() if hasattr(binding, "parent") else None
    index = getattr(parent, "enumeration_index", 0) if parent is not None else 0
    own = _TAG_CALLS.get(rec.tag, {}).get("detached")
    detached = bool(own(rec)) if own is not None else False
    return [
        data.activation_mode.name,
        data.action_label,
        bool(is_root),
        int(index),
        root_error,
        detached,
    ]


def _base_get(rec: _Record, name: str) -> object:
    data, binding = rec.data, rec.binding
    if name == "inputType":
        return cast(InputType, binding.behavior_type).value
    if name == "name":
        return data.name
    if name == "qmlPath":
        return _TAG_CALLS[rec.tag]["qml_path"](rec)
    if name == "icon":
        return data.icon
    if name == "userFeedback":
        return [
            {"type": entry.feedback_type.value, "message": entry.message}
            for entry in data.user_feedback()
        ]
    if name == "isValid":
        return bool(data.is_valid())
    if name == "id":
        return str(data.id)
    if name == "sequenceIndex":
        return rec.index.index
    if name == "rootActionId":
        return str(binding.root_action.id)
    if name == "lastInContainer":
        return bool(binding.is_last_action_in_container(rec.index))
    if name == "actionBehavior":
        return _behavior(rec)
    raise KeyError(name)


def _shared_with(rec: _Record) -> list:
    """The other inputs that use the action, as (device or None, control,
    mode) for `input_name`."""
    import dill
    from gremlin import references
    from gremlin.input_monitor import device_name

    item = rec.binding.input_item_binding.input_item
    others = rec.binding.input_item_binding.library.shared_with(rec.data, item)
    found = []
    for other in others or []:
        guid, kind, ident = other.device_id, other.input_type, other.input_id
        if guid is None:
            device = None
        elif guid == dill.UUID_LogicalDevice:
            device = "Logical Device"
        else:
            device = device_name(guid)
        control = str(ident)
        if kind is not None and ident is not None:
            control = references.input_label(kind, ident, guid)
        found.append([device, control, str(other.mode)])
    return found


def _compatible_inputs(rec: _Record) -> list:
    from gremlin.config import Configuration
    from gremlin.plugin_manager import PluginManager

    priority = Configuration().value("action", "general", "action-priorities")
    actions = PluginManager().type_action_map[InputType.to_enum(_behavior(rec))]
    return [_plain(priority), [[e.name, e.tag] for e in actions]]


def _plain(value: object) -> object:
    """A setting as JSON-like values (tuples become lists)."""
    if isinstance(value, (list, tuple)):
        return [_plain(v) for v in value]
    if isinstance(value, dict):
        return {str(k): _plain(v) for k, v in value.items()}
    return value


def _set_label(rec: _Record, value: str) -> None:
    rec.data.action_label = value


def _set_activation(rec: _Record, name: str) -> None:
    rec.data.activation_mode = ActionActivationMode[name]


def _library_create(rec: _Record, name: str) -> dict:
    binding = rec.binding
    behavior = InputType.to_enum(_behavior(rec))
    item = binding.input_item_binding.input_item
    action = binding.input_item_binding.library.create(name, behavior, item=item)
    rec.pending = action
    made: dict[str, object] = {"behavior": InputType.to_string(behavior)}
    if action:
        made["id"] = str(action.id)
        made["start_new"] = callable(getattr(action, "start_new", None))
    return made


def _start_new(rec: _Record, _arg: str) -> None:
    item = rec.binding.input_item_binding.input_item
    start_new = getattr(rec.pending, "start_new")  # noqa: B009 - the action's own hook
    start_new(shared_state.current_profile, item)


def _insert_action(rec: _Record, arg: str) -> None:
    selector = arg.split(",", 1)[1]
    action, rec.pending = rec.pending, None
    assert action is not None
    rec.data.insert_action(action, selector)


def _container(text: str) -> str | None:
    return None if text == "None" else text


def _move_action(rec: _Record, arg: str) -> None:
    source, target, container = arg.split(",", 2)
    rec.binding.move_action(int(source), int(target), _container(container))


def _can_move(rec: _Record, source: int, target: int, container: str | None) -> bool:
    return bool(rec.binding.can_move_action(source, target, container))


def _get_actions(rec: _Record, selector: str) -> list[int]:
    found = rec.binding.get_child_actions(rec.index, selector)
    return [_address(m) for m in found]


def _later(_rec: _Record, name: str, arg: int) -> None:
    # As _emit_input_item_changed_later: after the slot returns.
    QtCore.QTimer.singleShot(0, lambda a=arg: getattr(signal, name).emit(a))


def _log_trace(_rec: _Record, control: str, text: str) -> None:
    trace.window(control, text)


# ---- table-driven editors (action_editors/simple.rs) ----------------------


def _stored_name_enums() -> tuple[type, ...]:
    """The enums the editor's table keeps by their stored (lower-case) text,
    as `to_string` / `to_enum` give it."""
    from action_plugins.merge_axis import MergeOperation
    from gremlin.types import AxisMode

    return (InputType, AxisMode, MergeOperation)


def _field_value(value: object) -> object:
    """A data field as the editor's table holds it: an enum by its stored
    text (InputType, AxisMode, MergeOperation), a text enum by its value, any
    other enum by its name; an action in a list by its id; float("nan") as
    None (no JSON form)."""
    if isinstance(value, _stored_name_enums()):
        return type(value).to_string(value)  # type: ignore[attr-defined]
    if isinstance(value, enum.Enum):
        return value.value if isinstance(value, str) else value.name
    if isinstance(value, float) and math.isnan(value):
        return None
    if isinstance(value, (list, tuple)):
        return [_field_value(v) for v in value]
    if isinstance(value, (bool, int, float, str)) or value is None:
        return value
    return str(getattr(value, "id", value))


def _simple_state(rec: _Record, fields: list[str]) -> dict:
    """The fields of the action the editor's table reads, read now (the
    Python model read them live), with the first mode (Change Mode's "add")
    and the input's enumeration index."""
    data = rec.data
    found = {f: _field_value(getattr(data, f)) for f in fields if hasattr(data, f)}
    try:
        profile = shared_state.current_profile
        first_mode = str(profile.modes.first_mode) if profile is not None else ""
    except AttributeError:
        first_mode = ""
    parent = rec.binding.parent() if hasattr(rec.binding, "parent") else None
    index = getattr(parent, "enumeration_index", 0) if parent is not None else 0
    return {"fields": found, "first_mode": first_mode, "enumeration_index": index}


def _simple_write(
    rec: _Record, values: dict, in_place: list[str], set_again: bool = False
) -> None:
    """The fields the editor's rule changed, back into the data: by
    assignment (EditNoted counts it, as Python's own assignment did), an
    enum by its name, and a list Python changed in place into the same list
    (which counts nothing by itself)."""
    data = rec.data
    for field, value in values.items():
        current = getattr(data, field)
        if isinstance(current, _stored_name_enums()):
            value = type(current).to_enum(value)  # type: ignore[attr-defined]
        elif isinstance(current, enum.Enum) and isinstance(current, str):
            value = type(current)(value)
        elif isinstance(current, enum.Enum):
            value = type(current)[value]
        elif value is None and isinstance(current, float):
            value = math.nan
        elif _holds_actions(current):
            value = _actions_by_id(rec, current, cast(list, value))
        if field in in_place and isinstance(current, list):
            current[:] = cast(list, value)
            if set_again:
                # The same list set back on the data (EditNoted notes it).
                setattr(data, field, current)
        else:
            setattr(data, field, value)


def _holds_actions(value: object) -> bool:
    """A list of lists of actions (Chain's sequences)."""
    return isinstance(value, list) and any(
        isinstance(inner, list) and any(hasattr(a, "id") for a in inner)
        for inner in value
    )


def _actions_by_id(rec: _Record, current: list, ids: list) -> list:
    """The rule's lists of action ids as lists of the actions themselves; the
    actions left out are kept for the release that follows (library.release)."""
    known = {str(a.id): a for inner in current for a in inner}
    # A sequence the rule kept as it was stays the same list object (Python
    # changed the outer list only); a new one is a new list.
    unused = list(current)
    kept = []
    for inner in ids:
        same = next(
            (old for old in unused if [str(a.id) for a in old] == list(inner)), None
        )
        if same is not None:
            unused = [old for old in unused if old is not same]
            kept.append(same)
        else:
            kept.append([known[i] for i in inner])
    left = {i for inner in ids for i in inner}
    rec.extra["released"] = [a for i, a in known.items() if i not in left]
    return kept


def _release(rec: _Record, _ids: str) -> None:
    """`self.library.release(removed)`: the actions a rule took out."""
    removed = cast(list, rec.extra.pop("released", []))
    rec.binding.input_item_binding.library.release(removed)


_BASE_CALLS: dict[str, Callable[..., Any]] = {
    "base_state": _base_state,
    "base_get": _base_get,
    "shared_with": _shared_with,
    "compatible_inputs": _compatible_inputs,
    "set_label": _set_label,
    "set_activation": _set_activation,
    "library_create": _library_create,
    "can_move": _can_move,
    "get_actions": _get_actions,
    "simple_state": _simple_state,
    "simple_write": _simple_write,
    # Lines of the rules: library.create and can_move_action were asked first.
    "library.create": lambda rec, arg: None,
    "binding.can_move_action": lambda rec, arg: None,
    "action.start_new": _start_new,
    "data.insert_action": _insert_action,
    "binding.sync_data": lambda rec, arg: rec.binding.sync_data(),
    "library.release": _release,
    "binding.move_action": _move_action,
    "binding.remove_action": lambda rec, arg: rec.binding.remove_action(int(arg)),
    # The program's notices.
    "actions_changed": lambda rec: signal.actionsChanged.emit(),
    "note_edit": lambda rec: note_edit(),
    "trace": _log_trace,
    "trace_on": lambda rec: trace.window_on(),
    "item_changed": lambda rec, index: signal.inputItemChanged.emit(index),
    "program": lambda rec, name: getattr(signal, name).emit(),
    "later": _later,
}


class Backend:
    """What `gremlin_ui.set_action_editor_backend` calls: one function by
    name for an editor's record."""

    def call(self, handle: int, name: str, *args: object) -> object:
        rec = _records[handle]
        own = _TAG_CALLS.get(rec.tag, {}).get(name)
        function = own if own is not None else _BASE_CALLS[name]
        return function(rec, *args)


def install() -> None:
    """Gives the Rust module the backend (once; models make it on first use)."""
    global _installed
    if not _installed:
        rust_ui.load().set_action_editor_backend(Backend())
        _installed = True


def register_methods(tag: str, methods: dict[str, Callable[..., Any]]) -> None:
    """Python-side methods of an action's RustEditor (called with the editor
    first), e.g. Response Curve's keptCurves."""
    _TAG_METHODS[tag] = methods


def register_tag(tag: str, calls: dict[str, Callable[..., Any]]) -> None:
    """An action's editor-specific backend functions (`qml_path`, `behavior`
    and the editor's own data reads and writes)."""
    _TAG_CALLS[tag] = calls


# ---- the editors as the binding model holds them --------------------------


class RustEditor:
    """The binding model's view of one Rust editor model."""

    def __init__(self, handle: int, qobject: QtCore.QObject) -> None:
        self.handle = handle
        self.qobject = qobject
        rec = _records[handle]
        self._binding = rec.binding
        # As ActionModel.__init__: the binding's behaviorChanged reaches the
        # editor's actionChanged.
        self._behavior_connection = rec.binding.behaviorChanged.connect(
            self._behavior_changed
        )

    def _behavior_changed(self) -> None:
        invoke(self.qobject, "behaviorChanged")

    @property
    def action_data(self) -> AbstractActionData:
        return _records[self.handle].data

    @property
    def sequence_index(self) -> SequenceIndex:
        return _records[self.handle].index

    @property
    def actionBehavior(self) -> str:  # noqa: N802 - the Qt property's name
        return self.qobject.property("actionBehavior")

    def getActions(self, selector: str) -> list:  # noqa: N802 - the slot's name
        """The child editors in the container `selector`, as Python code gets
        them (QML gets their QObjects from the model's own `getActions`)."""
        rec = _records[self.handle]
        return list(rec.binding.get_child_actions(rec.index, selector))

    def dispose(self) -> None:
        """Disconnects from the binding model before being discarded."""
        self._binding.behaviorChanged.disconnect(self._behavior_connection)
        rec = _records.get(self.handle)
        own = _TAG_CALLS.get(rec.tag, {}).get("dispose") if rec is not None else None
        if own is not None and rec is not None:
            own(rec)

    def __getattr__(self, name: str) -> object:
        """The model's Qt properties, signals and slots by name (owners and
        tests use them as they used the Python model's), then QObject's own."""
        if name.startswith("_"):
            raise AttributeError(name)
        qobject = self.__dict__["qobject"]
        meta = qobject.metaObject()
        if meta.indexOfProperty(name) >= 0:
            return _view(qobject.property(name))
        rec = _records.get(self.__dict__["handle"])
        own = _TAG_METHODS.get(rec.tag, {}).get(name) if rec is not None else None
        if own is not None:
            return functools.partial(own, self)
        found = _meta_method(qobject, name)
        if found is not None:
            return found
        return getattr(qobject, name)

    def __setattr__(self, name: str, value: object) -> None:
        if name in {"handle", "qobject"} or name.startswith("_"):
            super().__setattr__(name, value)
            return
        qobject = self.__dict__["qobject"]
        if qobject.metaObject().indexOfProperty(name) < 0:
            raise AttributeError(name)
        qobject.setProperty(name, value)


def _view(value: object) -> object:
    """A property's value for Python code: a Rust sub-object (or a list of
    them, Response Curve's dots) as an ObjectView; an object Python made
    (Map to Logical Device's picker and identifier) as itself."""
    if isinstance(value, QtCore.QObject):
        # An InputIdentifier (Rust, H25 part b) is read by gremlin.ui.input_identifier,
        # which wants the QObject itself.
        if (
            type(value) is not QtCore.QObject
            or value.metaObject().className() == "InputIdentifier"
        ):
            return value
        return ObjectView(value)
    if isinstance(value, list):
        return [ObjectView(v) if isinstance(v, QtCore.QObject) else v for v in value]
    return value


class ObjectView:
    """A Rust sub-object (Response Curve's Deadzone) as Python code reads it:
    properties, signals and slots by name."""

    def __init__(self, qobject: QtCore.QObject) -> None:
        self.__dict__["qobject"] = qobject

    def __getattr__(self, name: str) -> object:
        qobject = self.__dict__["qobject"]
        if qobject.metaObject().indexOfProperty(name) >= 0:
            return _view(qobject.property(name))
        found = _meta_method(qobject, name)
        if found is not None:
            return found
        return getattr(qobject, name)

    def __setattr__(self, name: str, value: object) -> None:
        self.__dict__["qobject"].setProperty(name, value)


class _DynSignal:
    """A signal of a Rust QObject, connected through its signature."""

    def __init__(self, qobject: QtCore.QObject, signature: str) -> None:
        self._qobject = qobject
        self._signature = signature

    def connect(self, slot: Callable[..., object]) -> object:
        return QtCore.QObject.connect(
            self._qobject, QtCore.SIGNAL(self._signature), slot
        )

    def disconnect(self, slot: Callable[..., object]) -> object:
        return QtCore.QObject.disconnect(
            self._qobject, QtCore.SIGNAL(self._signature), slot
        )


def _meta_method(qobject: QtCore.QObject, name: str) -> object:
    """A signal (as a connectable) or a slot / invokable (as a callable) of
    the object's own class, or None."""
    meta = qobject.metaObject()
    for i in range(meta.methodOffset(), meta.methodCount()):
        m = meta.method(i)
        if bytes(m.name().data()).decode() != name:
            continue
        if m.methodType() == QtCore.QMetaMethod.MethodType.Signal:
            return _DynSignal(qobject, bytes(m.methodSignature().data()).decode())
        return functools.partial(invoke, qobject, name)
    return None


def invoke(obj: QtCore.QObject, method: str, *args: object) -> object:
    """Calls a Rust model's slot or invokable at once on this thread (by its
    parameter types, as QML does) and gives its value."""
    address = int(shiboken6.getCppPointer(obj)[0])
    return _objects(rust_ui.load().editor_invoke(address, method, list(args)))


def _objects(value: object) -> object:
    """A slot's value with each QObject (`("__qobject__", address)`) as Python
    code knew it: a Rust editor's view, else the Python object itself."""
    if isinstance(value, list):
        return [_objects(v) for v in value]
    if isinstance(value, tuple) and len(value) == 2 and value[0] == "__qobject__":
        address = int(value[1])
        if not address:
            return None
        qobject = cast(QtCore.QObject, shiboken6.wrapInstance(address, QtCore.QObject))
        return editor_of(qobject) or qobject
    return value


class RustModel:
    """An action's editor that is a Rust model: `model` in its model.py.
    Called as an ActionModel class is, by the binding model."""

    def __init__(self, tag: str, name: str) -> None:
        self.tag = tag
        self.__name__ = name

    def __call__(
        self,
        data: AbstractActionData,
        binding_model: InputItemBindingModel,
        action_index: SequenceIndex,
        parent_index: SequenceIndex,
        parent: QtCore.QObject | None,
    ) -> RustEditor:
        install()
        handle = next(_handles)
        rec = _Record(handle, self.tag, data, binding_model, action_index, parent_index)
        _records[handle] = rec
        parent_address = 0 if parent is None else shiboken6.getCppPointer(parent)[0]
        address = rust_ui.load().new_action_editor(
            self.tag, handle, int(parent_address)
        )
        if not address:
            del _records[handle]
            raise RuntimeError(f"no Rust editor for '{self.tag}'")
        qobject = rust_ui.wrap(address, parent)
        rec.qobject = qobject
        # The record goes with the model (Qt frees it with its parent).
        qobject.destroyed.connect(lambda *_a, h=handle: _released(h))
        view = RustEditor(handle, qobject)
        rec.view = view
        # The editor's own set-up (connections to program notices).
        init = _TAG_CALLS.get(self.tag, {}).get("init")
        if init is not None:
            init(rec)
        return view


class _SoloView(ObjectView):
    """An editor made for Python code to hold (no Qt parent): when it is let go the
    editor goes with it, as a Python model did, and what it connected is released."""

    def __init__(self, qobject: QtCore.QObject, parent: QtCore.QObject | None) -> None:
        super().__init__(qobject)
        self.__dict__["_owned"] = parent is None

    def __del__(self) -> None:
        qobject = self.__dict__.get("qobject")
        if self.__dict__.get("_owned") and qobject is not None:
            if shiboken6.isValid(qobject):
                shiboken6.delete(qobject)


def solo_condition_editor(
    tag: str, cond: object, parent: QtCore.QObject | None = None
) -> ObjectView:
    """The Rust editor of one condition that is in no Condition action's list
    (its own record), as Python code reads it: properties, signals, slots."""
    from types import SimpleNamespace

    from action_plugins import condition as cond_mod

    install()
    handle = next(_handles)
    data = cond_mod.create(InputType.JoystickButton)
    index = cast("SequenceIndex", SimpleNamespace(index=0))
    rec = _Record(
        handle,
        tag,
        data,
        cast("InputItemBindingModel", SimpleNamespace()),
        index,
        index,
    )
    _records[handle] = rec
    _TAG_CALLS[tag]["cond_register"](rec, cond)
    parent_address = 0 if parent is None else int(shiboken6.getCppPointer(parent)[0])
    address = rust_ui.load().new_condition_editor(
        handle, id(cond), _TAG_CALLS[tag]["cond_kind"](rec, cond), parent_address
    )
    if not address:
        del _records[handle]
        raise RuntimeError("no Rust condition editor")
    qobject = rust_ui.wrap(address, parent)
    rec.qobject = qobject
    qobject.destroyed.connect(lambda *_a, h=handle: _released(h))
    return _SoloView(qobject, parent)


def solo_comparator_editor(
    tag: str,
    comparator: object,
    kind: str,
    parent: QtCore.QObject | None = None,
) -> ObjectView:
    """The Rust editor of one comparator that is in no condition."""
    from types import SimpleNamespace

    from action_plugins import condition as cond_mod

    install()
    handle = next(_handles)
    data = cond_mod.create(InputType.JoystickButton)
    index = cast("SequenceIndex", SimpleNamespace(index=0))
    rec = _Record(
        handle,
        tag,
        data,
        cast("InputItemBindingModel", SimpleNamespace()),
        index,
        index,
    )
    _records[handle] = rec
    cast("dict[int, object]", rec.extra.setdefault("cmps", {}))[id(comparator)] = (
        comparator
    )
    parent_address = 0 if parent is None else int(shiboken6.getCppPointer(parent)[0])
    address = rust_ui.load().new_comparator_editor(
        handle, id(comparator), kind, parent_address
    )
    if not address:
        del _records[handle]
        raise RuntimeError("no Rust comparator editor")
    qobject = rust_ui.wrap(address, parent)
    rec.qobject = qobject
    qobject.destroyed.connect(lambda *_a, h=handle: _released(h))
    return _SoloView(qobject, parent)


def _released(handle: int) -> None:
    """An editor's model is gone: its record goes, and what it connected to the
    program's signals (a condition editor's device-name follower) is let go."""
    rec = _records.pop(handle, None)
    if rec is None:
        return
    for watcher in list(cast("dict[int, Any]", rec.extra.get("watchers", {})).values()):
        watcher.dispose()
