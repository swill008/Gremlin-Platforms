# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Reference's editor (UI side; registered by gremlin.ui.action_models).

The editor model is Rust (`ReferenceModel` in the Rust UI module, H24 part b);
the rules are in native/crates/ui/src/action_editors/reference.rs. This keeps
the data's side: the library's actions, inputs and pick list for the model's
list, the list handed to QML (a `LabelValueSelectionModel`, kept while its
entries stay the same) and the lines that replace the placeholder."""

from __future__ import annotations

import uuid
from typing import TYPE_CHECKING, cast

from PySide6 import QtCore

from gremlin import references
from gremlin.base_classes import AbstractActionData
from gremlin.profile import InputItem, Library, Profile
from gremlin.types import InputType
from gremlin.ui import rust_action_editors
from gremlin.ui.profile import LabelValueSelectionModel

if TYPE_CHECKING:
    from gremlin.ui.rust_action_editors import _Record


def _qml_path(_rec: object) -> str:
    return (
        "file:///"
        + QtCore.QFile("core_plugins:reference/ReferenceAction.qml").fileName()
    )


def _library(rec: _Record) -> Library:
    return rec.binding.input_item_binding.library


def _act(action: AbstractActionData) -> dict:
    """An action as the rules read it."""
    return {
        "id": str(action.id),
        "tag": action.tag,
        "behavior": InputType.to_string(action.behavior_type),
        "label": action.action_label,
        "icon": action.icon,
        "children": [str(child.id) for child in action.get_actions()[0]],
    }


def _input(entry: InputItem, item: InputItem | None) -> dict:
    """An input as the rules read it: its shown names and its root actions."""
    mode, device, name = references.place_parts(entry)
    uid = getattr(entry.device_id, "uuid", entry.device_id)
    return {
        "mode": mode,
        "device": device,
        "name": name,
        "uid": str(uid),
        "roots": [str(r.id) for r in Profile.roots_of([entry])],
        "is_item": entry is item,
    }


def _state(rec: _Record) -> dict:
    """What `actions` reads: the editor's own id and behavior, every action of
    the library, the pane's input and the profile's inputs, and the row QML
    selected in the list it holds."""
    library = _library(rec)
    item = rec.binding.input_item_binding.input_item
    held = rec.extra.get("actions")
    selected = None
    if isinstance(held, LabelValueSelectionModel):
        selected = held._current_index  # noqa: SLF001 - the list's own selection
    return {
        "own": str(rec.data.id),
        "behavior": rust_action_editors.behavior_of(rec),
        "acts": [_act(a) for a in library.actions_by_predicate(lambda _x: True)],
        "inputs": [_input(e, item) for e in library._inputs()],  # noqa: SLF001
        "item": None if item is None else _input(item, item),
        "selected": selected,
    }


def _pick(rec: _Record, ids: list[str]) -> list[dict]:
    """The library's pick list over the actions the rules let through."""
    wanted = set(ids)
    item = rec.binding.input_item_binding.input_item
    picked = _library(rec).pick_list(lambda a: str(a.id) in wanted, rec.data, item)
    return [_act(a) for a in picked]


def _listing(
    rec: _Record,
    labels: list[str],
    values: list[str],
    icons: list[str],
    reused: bool,
    selected: int,
) -> int:
    """The list handed to QML: the one held when the rules say it is the same,
    else a new one owned by the editor (the old one is deleted later)."""
    held = rec.extra.get("actions")
    if reused and isinstance(held, LabelValueSelectionModel):
        return rust_action_editors.address_of(held)
    if isinstance(held, LabelValueSelectionModel):
        held.deleteLater()
    assert rec.qobject is not None
    made = LabelValueSelectionModel(labels, values, bootstrap=icons, parent=rec.qobject)
    made._current_index = selected  # noqa: SLF001 - as reuse_or_replace_selection_model
    rec.extra["actions"] = made
    return rust_action_editors.address_of(made)


def _exists(rec: _Record, value: str) -> bool:
    """The action `value` names is in the library (a bad id: the rules raise)."""
    try:
        key = uuid.UUID(value)
    except ValueError:
        return False
    return bool(_library(rec).has_action(key))


def _prepare_duplicate(rec: _Record, value: str) -> str | None:
    """`library.duplicate` of the action (its answer decides the rules' next
    line); the copy waits for the append."""
    library = _library(rec)
    copy = library.duplicate(library.get_action(uuid.UUID(value)))
    rec.extra["ref"] = copy
    return None if copy is None else str(copy.id)


def _get_action(rec: _Record, arg: str) -> None:
    # A missing action is the rules' own logged error: nothing is raised here.
    library = _library(rec)
    key = uuid.UUID(arg)
    rec.extra["found"] = library.get_action(key) if library.has_action(key) else None


def _adopt(rec: _Record, _arg: str) -> None:
    # Shared with the inputs that use it; in a pane it is edited as a copy
    # until OK writes it back into the shared one (A1, A4).
    item = rec.binding.input_item_binding.input_item
    found = cast(AbstractActionData, rec.extra.pop("found"))
    rec.extra["ref"] = _library(rec).adopt(item, found)


def _append(rec: _Record, _arg: str) -> None:
    action = cast(AbstractActionData, rec.extra.pop("ref"))
    rec.binding.append_action(action, rec.index)


def _remove(rec: _Record, _arg: str) -> None:
    rec.binding.remove_action(rec.index)


rust_action_editors.register_tag(
    "reference",
    {
        "qml_path": _qml_path,
        "ref_state": _state,
        "ref_pick": _pick,
        "ref_listing": _listing,
        "ref_exists": _exists,
        "ref_prepare_duplicate": _prepare_duplicate,
        "library.get_action": _get_action,
        "library.adopt": _adopt,
        "library.duplicate": lambda _rec, _arg: None,
        "binding.append_action": _append,
        "binding.remove_action": _remove,
    },
)

model = rust_action_editors.RustModel("reference", "ReferenceModel")
