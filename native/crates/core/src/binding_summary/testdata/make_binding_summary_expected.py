# SPDX-License-Identifier: GPL-3.0-only
# ruff: noqa: ANN001, ANN002, ANN201, ANN202, ANN401, E501
"""Golden record of `gremlin.binding_summary` (and the `gremlin.sensitivity_shape` row
summary it uses) for stage J1-D2 (`core/src/binding_summary.rs`).

    git archive 4cb9187a gremlin action_plugins dill vigem vjoy | tar -x -C <old>
    <Poetry venv python> make_binding_summary_expected.py <repo root> <old>

(it sets a temporary USERPROFILE itself). The program's state is faked as the usages
generator fakes it (`../../usages/testdata/make_usages_expected.py`, its SCENARIOS and
`install`, run with the old Python). `shapes.xml` (the Sensitivity window's pieces: a
Basic or Advanced curve alone or before other actions, a held or toggled Precision on a
stick button or a key, and shapes that are not the window's) is written here by that
Python from its own action objects, then read back like the other fixtures. For each
input of each profile: `sequences_for_item`, `item_note` (all, and binding 0 only),
`item_leaves`, `binding_targets`, `action_types`, `sequence_is_simple` for each index and
two out of range; and `type_filter_names()`, `summarize_action` of every library action.
"""

import json
import os
import pathlib
import sys
import uuid

ROOT = pathlib.Path(sys.argv[1]).resolve()
OLD = pathlib.Path(sys.argv[2]).resolve()
HERE = ROOT / "native/crates/core/src/binding_summary/testdata"
USAGES = ROOT / "native/crates/core/src/usages/testdata/make_usages_expected.py"

source = USAGES.read_text(encoding="utf-8").split("\ndef main() -> None:")[0]
source = source.replace(
    "ROOT = pathlib.Path(sys.argv[1]).resolve()", f"ROOT = pathlib.Path({str(ROOT)!r})"
)
source = source.replace(
    "sys.path.insert(0, str(ROOT))", f"sys.path.insert(0, {str(OLD)!r})"
)
source = source.replace("os.chdir(ROOT)", f"os.chdir({str(OLD)!r})")
shared: dict = {"__name__": "usages_gen"}
exec(compile(source, str(USAGES), "exec"), shared)  # noqa: S102

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

import gremlin.profile  # noqa: E402
from action_plugins.axis_sensitivity import AxisSensitivityData  # noqa: E402
from action_plugins.condition import ConditionData  # noqa: E402
from action_plugins.condition.comparator import PressedComparator  # noqa: E402
from action_plugins.condition.condition import (  # noqa: E402
    JoystickCondition,
    KeyboardCondition,
)
from action_plugins.description import DescriptionData  # noqa: E402
from action_plugins.map_to_vjoy import MapToVjoyData  # noqa: E402
from action_plugins.response_curve import ResponseCurveData  # noqa: E402
from action_plugins.root import RootData  # noqa: E402
from gremlin import binding_summary, shared_state  # noqa: E402
from gremlin.modules.ids import OSC  # noqa: E402
from gremlin.types import InputType  # noqa: E402

AXIS = InputType.JoystickAxis
STICK = uuid.UUID("11111111-1111-4111-8111-111111111111")


def sens(curvature: int = 0, output: int = 100):
    data = AxisSensitivityData(AXIS)
    data.curvature = curvature
    data.output_range = output
    return data


def vjoy(device: int = 1, control: int = 1):
    data = MapToVjoyData(AXIS)
    data.vjoy_device_id = device
    data.vjoy_input_id = control
    data.vjoy_input_type = AXIS
    return data


def button_check(
    button=5,
    test=None,
    pressed=True,
    device=STICK,
    kind=InputType.JoystickButton,
    states=1,
):
    cond = JoystickCondition()
    cond._states = [
        JoystickCondition.State(device, kind, button + n) for n in range(states)
    ]
    comparator = PressedComparator(is_pressed=pressed)
    if test is not None:
        comparator.test = test
    cond._comparator = comparator
    return cond


def key_check(test=None):
    cond = KeyboardCondition()
    cond._states = [KeyboardCondition.State(0x2A, False)]
    comparator = PressedComparator()
    if test is not None:
        comparator.test = test
    cond._comparator = comparator
    return cond


def precision(check, true=None, false=None):
    data = ConditionData(AXIS)
    data.conditions = [check] if not isinstance(check, list) else check
    data.true_actions = true if true is not None else [sens(80, 40)]
    data.false_actions = false if false is not None else [sens(40, 100)]
    return data


def root(*children, label=None):
    data = RootData(AXIS)
    data.children = list(children)
    if label is not None:
        data.action_label = label
    return data


def write_shapes(path: pathlib.Path) -> None:
    """The Sensitivity window's shapes, one axis binding each (index = axis number)."""
    shapes = [
        [root(sens(40), vjoy(1, 1), DescriptionData(AXIS))],
        [root(precision(button_check(5)), vjoy(1, 2))],
        [root(precision(key_check("switched")))],
        [root(precision(button_check(3, test="pressed")), label="Fine aim")],
        [root(ResponseCurveData(AXIS)), root(vjoy(1, 3), label="Root")],
        [root(precision(button_check(5), true=[ResponseCurveData(AXIS)]), vjoy(1, 4))],
        [root(precision(button_check(5), false=[ResponseCurveData(AXIS)]))],
        [root(vjoy(1, 5), sens())],
        [root(precision(button_check(5, pressed=False)))],
        [root(precision(button_check(5, test="released")))],
        [root(precision(button_check(5, device=OSC)))],
        [root(precision(button_check(5, kind=InputType.JoystickHat)))],
        [root(precision(button_check(5, states=2)))],
        [root(precision([button_check(5), key_check()]))],
        [root(precision(button_check(5), true=[vjoy(1, 6)]))],
        [root(precision(button_check(5), true=[sens(), sens()]))],
        [root()],
        [root(sens()), root(vjoy(1, 7), label="Second")],
    ]
    profile = gremlin.profile.Profile(bind=False)
    for number, bindings in enumerate(shapes, start=1):
        item = profile.get_input_item(STICK, AXIS, number, "Default", True)
        for top in bindings:
            stack = [top]
            while stack:
                action = stack.pop()
                profile.library.add_action(action)
                kids, _containers = action.get_actions()
                stack.extend(kids)
            binding = gremlin.profile.InputItemBinding(item)
            binding.root_action = top
            binding.behavior = AXIS
            item.action_sequences.append(binding)
    profile.to_xml(path, prune=False)


PROFILES = [
    (
        "test/golden_files/profile/actions_all.xml",
        ["everything_there", "nothing_there", "partly"],
    ),
    ("native/crates/core/src/usages/testdata/usages_extra.xml", ["everything_there"]),
    (
        "native/crates/core/src/binding_summary/testdata/shapes.xml",
        ["everything_there", "partly"],
    ),
]


def leaves_json(leaves):
    return [list(leaf) for leaf in leaves]


def main() -> None:
    names = shared["key_names"]()
    write_shapes(HERE / "shapes.xml")
    runs = []
    for rel, scenarios in PROFILES:
        for scenario in scenarios:
            spec = shared["SCENARIOS"][scenario]
            profile = gremlin.profile.Profile(bind=False)
            shared_state.current_profile = profile
            shared["install"](spec)
            profile.from_xml(ROOT / rel)
            inputs = []
            for items in profile.inputs.values():
                for item in items:
                    count = len(item.action_sequences)
                    leaves = binding_summary.item_leaves(item)
                    inputs.append(
                        {
                            "device": str(item.device_id),
                            "type": InputType.to_string(item.input_type),
                            "id": item.input_id
                            if not isinstance(item.input_id, tuple)
                            else (item.input_id[1] << 8) | item.input_id[0],
                            "mode": item.mode,
                            "sequences": [
                                list(s)
                                for s in binding_summary.sequences_for_item(item)
                            ],
                            "note": binding_summary.item_note(item),
                            "note_first": binding_summary.item_note(item, [0]),
                            "leaves": leaves_json(leaves),
                            "targets": binding_summary.binding_targets(leaves),
                            "types": binding_summary.action_types(leaves),
                            "simple": [
                                binding_summary.sequence_is_simple(item, i)
                                for i in range(-1, count + 1)
                            ],
                        }
                    )
            library = [
                {
                    "id": str(aid),
                    "summary": list(binding_summary.summarize_action(action)),
                }
                for aid, action in profile.library._actions.items()
            ]
            runs.append(
                {
                    "profile": rel,
                    "scenario": scenario,
                    "inputs": inputs,
                    "library": library,
                }
            )
    result = {
        "type_filter_names": binding_summary.type_filter_names(),
        "scenarios": shared["SCENARIOS"],
        "key_names": names,
        "runs": runs,
    }
    (HERE / "expected.json").write_text(
        json.dumps(result, indent=1, ensure_ascii=False), encoding="utf-8"
    )
    print(
        "done",
        [
            (r["profile"].rsplit("/", 1)[-1], r["scenario"], len(r["inputs"]))
            for r in runs
        ],
    )


try:
    main()
except BaseException:
    import traceback

    traceback.print_exc()
    sys.stdout.flush()
    os._exit(1)
sys.stdout.flush()
os._exit(0)
