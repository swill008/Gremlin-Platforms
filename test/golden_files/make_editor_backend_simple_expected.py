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
    "axis_delta": ["change_threshold"],
    "smart_toggle": ["delay"],
    "load_profile": ["profile_filename"],
    "description": ["description"],
    "pause_resume": ["operation"],
    "split_axis": ["split_value"],
    "double_tap": ["threshold", "activate_on"],
    "tempo": ["threshold", "activate_on"],
    "play_sound": ["sound_filename", "sound_volume"],
    "run_command": ["executable", "arguments"],
    "text_to_speech": [
        "text",
        "queue_mode",
        "playback_rate",
        "playback_volume",
        "playback_pitch",
    ],
    "map_to_mouse": [
        "mode",
        "button",
        "direction",
        "min_speed",
        "max_speed",
        "time_to_max_speed",
    ],
    "axis_sensitivity": ["shape", "gentle_end", "curvature", "output_range"],
    "dual_axis_deadzone": ["inner_deadzone", "label", "outer_deadzone"],
    "change_mode": ["change_type", "target_modes"],
    "chain": ["timeout", "chain_sequences"],
    "hat_buttons": ["button_count"],
    "map_to_vjoy": [
        "vjoy_device_id",
        "vjoy_input_id",
        "vjoy_input_type",
        "axis_mode",
        "axis_scaling",
        "button_inverted",
    ],
    "map_to_xbox": ["xbox_device_id", "button_inverted", "trigger_range"],
    "merge_axis": ["label", "operation"],
    "map_to_logical_device": [
        "logical_input_type",
        "axis_mode",
        "axis_scaling",
        "button_inverted",
        "logical_input_id",
    ],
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
    # dropAction: can_move, then the move; then removeAction of the new
    # Description (the Tempo stays for its writes).
    root = c.record(model, 0)
    c.call(steps, f"{key}#0", root, "can_move", 1, 3, None)
    c.call(steps, f"{key}#0", root, "can_move", 0, 1, None)
    c.call(steps, f"{key}#0", root, "can_move", 2, 3, "short")
    c.call(steps, f"{key}#0", root, "binding.move_action", "1,3,None")
    after(steps[-1], model, root.data)
    root = c.record(model, 0)
    c.call(steps, f"{key}#0", root, "binding.remove_action", "5")
    after(steps[-1], model, root.data)
    return model


# Per table-driven action type: the writes, in order (simple_write's dict, or
# a tag call as ("call", name, args)), on its first action in actions_all.xml.
WRITES: dict[str, list[Any]] = {
    "axis-delta": [{"change_threshold": 0.25}],
    "smart-toggle": [{"delay": 0.5}],
    "load-profile": [{"profile_filename": "D:\\other <one> & two.xml"}],
    "pause-resume": [{"operation": "Resume"}, {"operation": "Pause"}],
    "split-axis": [{"split_value": 0.5}],
    "double-tap": [{"threshold": 0.4, "activate_on": "exclusive"}],
    "tempo": [{"threshold": 0.6}, {"activate_on": "release"}],
    "play-sound": [{"sound_filename": "E:\\a & b.wav", "sound_volume": 30}],
    "run-command": [{"executable": "x <y>.exe", "arguments": ""}],
    "text-to-speech": [
        {"text": "Gear <up>", "queue_mode": "queue-back", "playback_rate": 0.25},
        {"playback_volume": 0.5, "playback_pitch": -0.5},
    ],
    "map-to-mouse": [
        ("call", "buttonNames", [[{"identifier": [2]}, {"identifier": [10]}]]),
        {"mode": "Motion"},
        {"direction": 90, "min_speed": 5, "max_speed": 20},
        {"time_to_max_speed": 2.5},
        {"mode": "Button"},
        {"button": "WheelUp"},
    ],
    "axis-sensitivity": [
        {"shape": "center", "gentle_end": "start"},
        {"curvature": 60, "output_range": 100},
    ],
    "dual-axis-deadzone": [
        {"inner_deadzone": 0.2, "label": "New <label>"},
        {"outer_deadzone": 0.9},
    ],
    "change-mode": [
        {"change_type": "Cycle"},
        {"target_modes": ["Default", "Combat"]},
        {"change_type": "Previous"},
        {"target_modes": ["Default"]},
        {"change_type": "Temporary"},
        {"target_modes": ["Combat", "Landing"]},
        {"target_modes": ["Landing"]},
    ],
    "chain": [
        {"timeout": 1.5},
        ("chain", [2, 0]),
        # Keeps the Play Sound and Run Command written next; lets the Map to
        # Logical Device go from the Chain (another input still uses it).
        ("chain", [0]),
    ],
    "hat-buttons": [
        ("call", "actionsDroppedBy", [8]),
        ("call", "setButtonCount", [8]),
        ("call", "setButtonCount", [8]),
        ("call", "actionsDroppedBy", [4]),
        ("call", "setButtonCount", [4]),
    ],
    "map-to-vjoy": [
        {"vjoy_device_id": 2, "vjoy_input_id": 3},
        {"vjoy_input_type": "axis"},
        {"axis_mode": "relative", "axis_scaling": 0.5},
        {"vjoy_input_type": "button"},
        {"button_inverted": False},
    ],
    "map-to-xbox": [
        {"xbox_device_id": 2},
        {"button_inverted": False, "trigger_range": "upper"},
    ],
    "merge-axis": [{"label": "Merged <x>"}, {"operation": "average"}],
    "map-to-logical-device": [
        {"axis_mode": "relative", "axis_scaling": 2.0},
        {"button_inverted": False},
        {"logical_input_type": "axis", "logical_input_id": 2},
    ],
}


def chain_write(rec: Any, order: list[int]) -> dict[str, Any]:  # noqa: ANN401
    """Chain's sequences as the editor writes them: these, by their place."""
    now = [[str(a.id) for a in seq] for seq in rec.data.chain_sequences]
    return {"chain_sequences": [now[i] for i in order]}


_DONE: set[str] = set()


def writes(steps: list[dict[str, Any]], models: list[tuple[str, Any]]) -> None:
    """Each table-driven type's writes on its first action, then its state."""
    for key, model in models:
        for sidx in sorted(model._index_lookup):
            rec = c.record(model, sidx)
            if rec.tag in _DONE or rec.tag not in WRITES:
                continue
            _DONE.add(rec.tag)
            who = f"{key}#{sidx}"
            fields = FIELDS[rec.tag.replace("-", "_")]
            for entry in WRITES[rec.tag]:
                if isinstance(entry, tuple) and entry[0] == "call":
                    c.call(steps, who, rec, entry[1], *entry[2])
                elif isinstance(entry, tuple) and entry[0] == "chain":
                    values = chain_write(rec, entry[1])
                    c.call(steps, who, rec, "simple_write", values, ["chain_sequences"])
                    c.call(steps, who, rec, "library.release", "")
                else:
                    c.call(steps, who, rec, "simple_write", entry, [], False)
                after(steps[-1], model, rec.data)
                c.call(steps, who, rec, "simple_state", fields)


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
    models = []
    for i, binding in enumerate(c.bindings(profile)):
        model = c.binding_model(binding)
        steps: list[dict[str, Any]] = []
        key = str(binding.root_action.id)
        models.append((key, model))
        reads(steps, key, model)
        if i == 0:
            edits(steps, key, model)
        result["bindings"].append({"root": key, "steps": steps})
    # The writes, after every read (shared actions change), as entries of their own.
    for key, model in models:
        steps = []
        writes(steps, [(key, model)])
        if steps:
            result["bindings"].append({"root": key, "steps": steps})
    print(f"{len(result['bindings'])} bindings")
    c.write(OUT / "simple.json", result)


if __name__ == "__main__":
    sys.path.insert(0, str(c.ROOT / "test" / "golden_files"))
    try:
        main()
    except BaseException:
        import traceback

        traceback.print_exc()
    finally:
        sys.stdout.flush()
        sys.stderr.flush()
        c.os._exit(1)
