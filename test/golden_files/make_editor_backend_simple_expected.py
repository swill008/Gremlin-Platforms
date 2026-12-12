# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Builds native/crates/ui/src/action_editor_backend/testdata/simple.json: the
action editors' backend calls every editor shares (`_BASE_CALLS` of
`gremlin/ui/rust_action_editors.py`) and the table-driven editors' field
reads and writes (`simple_state`, `simple_write`), answered by today's Python
over test/golden_files/profile/actions_all.xml (family 1 of ACT-HOSTS part
2; editor_backend_common.py says what is recorded). The Rust backend
(`action_editor_backend::tests`) replays the same calls and must answer and
send the same.

Update the file ONLY when the behaviour changes on purpose (spec change):

    poetry run python test/golden_files/make_editor_backend_simple_expected.py

Run it with a temporary USERPROFILE (set by editor_backend_common); it never
loads real vJoy and installs no hook.
"""

from __future__ import annotations

# isort: off
import editor_backend_common as c  # noqa: I001 - first: the hooks go off before any program module

# isort: on
import sys
from typing import Any

OUT = c.ROOT / "native" / "crates" / "ui" / "src" / "action_editor_backend" / "testdata"

# The fields each table-driven editor reads (simple.rs MODELS, rule_fields).
FIELDS: dict[str, list[str]] = {
    "description": ["description"],
    "root": [],
}

BASE_GETS = [
    "inputType",
    "name",
    "qmlPath",
    "icon",
    "userFeedback",
    "isValid",
    "id",
    "sequenceIndex",
    "rootActionId",
    "lastInContainer",
    "actionBehavior",
]


def reads(steps: list[dict[str, Any]], key: str, model: Any) -> None:  # noqa: ANN401
    """Every read call of every editor of one binding."""
    for sidx in sorted(model._index_lookup):
        rec = c.record(model, sidx)
        who = f"{key}#{sidx}"
        c.call(steps, who, rec, "base_state")
        for name in BASE_GETS:
            c.call(steps, who, rec, "base_get", name)
        c.call(steps, who, rec, "shared_with")
        c.call(steps, who, rec, "compatible_inputs")
        fields = FIELDS.get(rec.tag.replace("-", "_"))
        if fields is not None:
            c.call(steps, who, rec, "simple_state", fields)
        for sel in rec.data._valid_selectors():
            c.call(steps, who, rec, "get_actions", sel)


def after(step: dict[str, Any], model: Any, *actions: Any) -> None:  # noqa: ANN401
    step["tree"] = c.tree(model)
    step["props"] = {str(a.id): c.props(a) for a in actions}


def edits(steps: list[dict[str, Any]], key: str, model: Any) -> Any:  # noqa: ANN401
    """The writes, on the binding of button 1 (root: [Description, Map to
    vJoy, Tempo, Double Tap])."""
    desc = c.record(model, 1)
    who = f"{key}#1"
    c.TRACE_ON[0] = True
    for name, args in (
        ("set_label", ["New & <label>"]),
        ("set_activation", ["Press"]),
        ("simple_write", [{"description": "Edited <text> & more"}, [], False]),
        ("simple_state", [FIELDS["description"]]),
        ("actions_changed", []),
        ("note_edit", []),
        ("trace", ["Description", "edited"]),
        ("trace_on", []),
        ("item_changed", [5]),
        ("program", ["reloadCurrentInputItem"]),
        ("later", ["inputItemChanged", 5]),
    ):
        c.call(steps, who, desc, name, *args)
        after(steps[-1], model, desc.data)
    c.TRACE_ON[0] = False
    root = c.record(model, 0)
    c.call(steps, f"{key}#0", root, "set_label", "Root label")
    after(steps[-1], model, root.data)
    # appendAction("Description", "children") on the root: create, insert, sync.
    made = c.call(steps, f"{key}#0", root, "library_create", "Description")
    c.call(steps, f"{key}#0", root, "data.insert_action", f"{made['id']},children")
    new = c.profile.library.get_action(c.uuid.UUID(made["id"]))
    after(steps[-1], model, root.data, new)
    c.call(steps, f"{key}#0", root, "binding.sync_data", "")
    after(steps[-1], model, root.data)
    # dropAction: can_move, then the move; then removeAction.
    root = c.record(model, 0)
    c.call(steps, f"{key}#0", root, "can_move", 1, 3, None)
    c.call(steps, f"{key}#0", root, "can_move", 0, 1, None)
    c.call(steps, f"{key}#0", root, "can_move", 2, 3, "short")
    c.call(steps, f"{key}#0", root, "binding.move_action", "1,3,None")
    after(steps[-1], model, root.data)
    root = c.record(model, 0)
    c.call(steps, f"{key}#0", root, "binding.remove_action", "2")
    after(steps[-1], model, root.data)
    return model


def main() -> None:
    profile = c.load("actions_all.xml")
    c.profile = profile  # type: ignore[attr-defined]
    c.take()
    result: dict[str, Any] = {"world": c.world(), "bindings": []}
    # Each action's own warnings (`user_feedback`): the world's answer here; the Rust
    # owner of them comes with the binding warnings (ACT-HOSTS part 3).
    result["world"]["feedback"] = {
        str(a.id): [
            {"type": e.feedback_type.value, "message": e.message}
            for e in a.user_feedback()
        ]
        for a in profile.library._actions.values()
    }
    for i, binding in enumerate(c.bindings(profile)):
        model = c.binding_model(binding)
        steps: list[dict[str, Any]] = []
        key = str(binding.root_action.id)
        reads(steps, key, model)
        if i == 0:
            edits(steps, key, model)
        result["bindings"].append({"root": key, "steps": steps})
    print(f"{len(result['bindings'])} bindings")
    c.write(OUT / "simple.json", result)


if __name__ == "__main__":
    sys.path.insert(0, str(c.ROOT / "test" / "golden_files"))
    try:
        main()
    finally:
        sys.stdout.flush()
        sys.stderr.flush()
        c.os._exit(1)
