# -*- coding: utf-8; -*-
# ruff: noqa: ANN001, E501

# SPDX-License-Identifier: GPL-3.0-only

"""Writes the golden PROFILE samples with today's Python writer.

Run from the repository root (re-runnable, rewrites the samples):

    python test/golden_files/profile/make_samples.py

It sets a temporary USERPROFILE before the program loads, uses the fake
joystick/vJoy driver (never real vJoy) and builds each profile from XML
seeds plus the program's own objects, then lets ``Profile.to_xml`` write
the file. The seeds only set values (non-default settings for every
built-in action); the layout, order and number text are the writer's.

Ids are fixed (uuid5 from a label) so a re-run gives identical bytes.

The samples written:

  actions_all.xml    every built-in action with non-default settings,
                     nested containers, modes, floats
  devices_mixed.xml  several devices (stick, throttle, keyboard, vJoy,
                     Logical Device), virtual buttons, scripts and script
                     variables of the types that need no hardware, odd text
  raw_xml.xml        an action of an unknown type and unreadable macro steps
                     kept as raw XML
  empty.xml          a new, empty profile
"""

from __future__ import annotations

import importlib
import importlib.util
import os
import pathlib
import sys
import tempfile
import uuid
from xml.etree import ElementTree

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[2]

# A temporary data folder before anything of the program loads.
_TEMP = tempfile.mkdtemp(prefix="golden-profile-")
os.environ["USERPROFILE"] = _TEMP
sys.path.insert(0, str(ROOT))


def _fake_hardware() -> None:
    """The unit tests' fake joystick driver and vJoy (no real devices)."""
    spec = importlib.util.spec_from_file_location(
        "golden_fake_hardware", ROOT / "test" / "fake_hardware.py"
    )
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    module.install(vjoy_ids=(1,))


_fake_hardware()

import dill  # noqa: E402
sys.path.insert(0, str(ROOT / "test" / "golden_files"))
import golden_boot  # noqa: E402,F401  (the start-up of the removed joystick_gremlin.py; makes the data folder)
from gremlin import (  # noqa: E402
    keyboard,
    plugin_manager,  # noqa: E402
    shared_state,
)
from gremlin import macro as gmacro  # noqa: E402
from gremlin.profile import (  # noqa: E402
    InputItem,
    InputItemBinding,
    Profile,
    VirtualAxisButton,
    VirtualHatButton,
)
from gremlin.types import (  # noqa: E402
    AxisButtonDirection,
    AxisMode,
    HatDirection,
    InputType,
    MouseButton,
)
from gremlin.user_script import (  # noqa: E402
    BoolVariable,
    FloatVariable,
    IntegerVariable,
    KeyboardVariable,
    ModeVariable,
    Script,
    SelectionVariable,
    StringVariable,
)

NS = uuid.UUID("5b0a1d3e-0000-4000-8000-00000000601d")
STICK = uuid.UUID("11111111-1111-4111-8111-111111111111")
THROTTLE = uuid.UUID("22222222-2222-4222-8222-222222222222")
PEDALS = uuid.UUID("33333333-3333-4333-8333-333333333333")

AXIS, BUTTON, HAT, KEY = (
    InputType.JoystickAxis,
    InputType.JoystickButton,
    InputType.JoystickHat,
    InputType.Keyboard,
)


_counter = [0]
_MODES = ["press", "release", "both", "deactivated"]


def aid(label: str) -> uuid.UUID:
    """A fixed action id for a label."""
    return uuid.uuid5(NS, label)


def tag_class(tag: str) -> type:
    return plugin_manager.PluginManager().tag_map[tag]


def action(
    tag: str,
    input_type: InputType,
    label: str,
    props: dict[str, object] | None = None,
    lists: dict[str, list[str]] | None = None,
    prepare=None,
) -> ElementTree.Element:
    """An action as library XML, from its default state.

    props: <property> values by name, as text (set exactly as given).
    lists: id-list elements by tag, each a list of labels (their ids).
    prepare: called with the new object before it is turned into XML.
    """
    obj = tag_class(tag)(input_type)
    if prepare is not None:
        prepare(obj)
    node = obj.to_xml(keep_invalid=True)
    node.set("id", str(aid(label)))
    # Every action but a root gets a label and an activation mode of its own.
    all_props = dict(props or {})
    if tag != "root":
        _counter[0] += 1
        all_props.setdefault("action-label", f"Label {label} & <{_counter[0]}>")
        all_props.setdefault("activation-mode", _MODES[_counter[0] % len(_MODES)])
    for name, text in all_props.items():
        found = [p for p in node.iter("property") if p.findtext("name") == name]
        assert found, f"{tag}: no property {name}"
        for prop in found[:1]:
            value = prop.find("value")
            value.text = str(text)
    for list_tag, labels in (lists or {}).items():
        holder = node.find(list_tag)
        if holder is None and list_tag.startswith("chain-"):
            holder = ElementTree.SubElement(node, list_tag)
        assert holder is not None, f"{tag}: no list {list_tag}"
        for old in list(holder):
            holder.remove(old)
        for child in labels:
            entry = ElementTree.SubElement(holder, "action-id")
            entry.text = str(aid(child))
    return node


def root_of(
    label: str, input_type: InputType, children: list[str]
) -> ElementTree.Element:
    return action("root", input_type, label, lists={"actions": children})


def seed_profile(
    library: list[ElementTree.Element],
    modes_xml: list[tuple[str, str | None]],
) -> Profile:
    """A profile whose library holds these actions and modes."""
    profile = Profile(bind=False)
    shared_state.current_profile = profile
    root = ElementTree.Element("profile")
    lib = ElementTree.SubElement(root, "library")
    for node in library:
        lib.append(node)
    profile.library.from_xml(root)
    modes = ElementTree.SubElement(root, "modes")
    for name, parent in modes_xml:
        mode = ElementTree.SubElement(modes, "mode")
        mode.text = name
        if parent:
            mode.set("parent", parent)
    profile.modes.from_xml(root)
    return profile


def add_input(
    profile: Profile,
    device: uuid.UUID,
    input_type: InputType,
    input_id,
    mode: str,
    root_label: str,
    behavior: InputType | None = None,
    virtual_button=None,
    name: str = "",
) -> InputItem:
    item = InputItem(profile.library)
    item.device_id = device
    item.input_type = input_type
    item.input_id = input_id
    item.mode = mode
    item.action_name = name
    binding = InputItemBinding(item)
    binding.root_action = profile.library.get_action(aid(root_label))
    binding.behavior = behavior or input_type
    binding.virtual_button = virtual_button
    item.action_sequences.append(binding)
    profile.inputs.setdefault(device, []).append(item)
    return item


def save(profile: Profile, name: str) -> None:
    path = HERE / name
    profile.to_xml(path)
    print("wrote", path.relative_to(ROOT), path.stat().st_size, "bytes")


# --------------------------------------------------------------- actions_all


def begin() -> None:
    """A current profile (some actions read the modes while being made)."""
    shared_state.current_profile = Profile(bind=False)


def build_actions_all() -> Profile:
    begin()
    import action_plugins.merge_axis as merge  # noqa: F401

    lib: list[ElementTree.Element] = []

    def lib_add(node: ElementTree.Element) -> None:
        lib.append(node)

    def guid(obj_axis, device, number) -> None:
        obj_axis.device_guid = device
        obj_axis.input_id = number

    # --- leaf actions on buttons -------------------------------------
    lib_add(
        action(
            "description",
            BUTTON,
            "desc",
            {"description": "Fire <1> & \"quote\" 'it'\tTab\nNew line"},
        )
    )
    lib_add(
        action(
            "map-to-vjoy",
            BUTTON,
            "vjoy-b",
            {"vjoy-input-id": 12, "button-inverted": True},
        )
    )
    lib_add(
        action(
            "map-to-vjoy",
            AXIS,
            "vjoy-a",
            {
                "vjoy-input-id": 3,
                "axis-mode": "relative",
                "axis-scaling": "-0.30000000000000004",
            },
        )
    )
    lib_add(action("map-to-vjoy", HAT, "vjoy-h", {"vjoy-input-id": 2}))
    lib_add(action("map-to-vjoy", KEY, "vjoy-k", {"vjoy-input-id": 5}))
    lib_add(
        action(
            "map-to-logical-device",
            BUTTON,
            "ld-b",
            {"logical-input-id": 4, "button-inverted": True},
        )
    )
    lib_add(
        action(
            "map-to-logical-device",
            AXIS,
            "ld-a",
            {"logical-input-id": 2, "axis-scaling": "1e-05"},
        )
    )
    lib_add(action("map-to-logical-device", HAT, "ld-h", {"logical-input-id": 2}))
    lib_add(
        action(
            "map-to-xbox",
            BUTTON,
            "xbox-b",
            {"xbox-target": "b", "button-inverted": True},
        )
    )
    lib_add(
        action(
            "map-to-xbox",
            AXIS,
            "xbox-a",
            {"xbox-target": "right_trigger", "trigger-range": "upper"},
        )
    )
    lib_add(action("map-to-xbox", HAT, "xbox-h"))
    lib_add(action("map-to-mouse", BUTTON, "mouse-b", {"button": "Right"}))
    lib_add(
        action(
            "map-to-mouse",
            AXIS,
            "mouse-a",
            {
                "direction": 90,
                "min-speed": 5,
                "max-speed": 4000,
                "time-to-max-speed": "2.5",
            },
        )
    )

    def keys(obj) -> None:
        obj.keys = [
            keyboard.key_from_code(0x1E, False),
            keyboard.key_from_code(0x1D, True),
        ]

    lib_add(action("map-to-keyboard", BUTTON, "keys", prepare=keys))
    lib_add(action("pause-resume", BUTTON, "pause", {"operation": "Toggle"}))
    lib_add(
        action(
            "change-mode",
            BUTTON,
            "mode-sw",
            prepare=lambda o: setattr(o, "_target_modes", ["Combat"]),
        )
    )

    def cycle(obj) -> None:
        from action_plugins.change_mode import ChangeType

        obj._change_type = ChangeType.Cycle
        obj._target_modes = ["Default", "Combat", "Landing"]

    lib_add(action("change-mode", BUTTON, "mode-cycle", prepare=cycle))
    lib_add(
        action(
            "load-profile",
            BUTTON,
            "load",
            {"load-profile": "C:\\Profiles\\other & more.xml"},
        )
    )
    lib_add(
        action(
            "play-sound",
            BUTTON,
            "sound",
            {"filename": "C:\\Sounds\\alert.wav", "volume": 75},
        )
    )
    lib_add(
        action(
            "run-command",
            BUTTON,
            "run",
            {
                "executable": "C:\\Tools\\tool.exe",
                "arguments": '--flag "two words" <x>',
            },
        )
    )
    lib_add(
        action(
            "text-to-speech",
            BUTTON,
            "tts",
            {
                "text": "Gear down & locked",
                "queue-mode": "queue-front",
                "playback-rate": "-0.5",
                "playback-volume": "0.25",
                "playback-pitch": "1e-05",
            },
        )
    )
    lib_add(
        action(
            "send-osc",
            BUTTON,
            "osc",
            {
                "address": "/gear/down",
                "values": '[{"source": "input", "value": "", "type": "auto"}, {"source": "fixed", "value": "1.0", "type": "float"}]',
                "input-min": "-1.0",
                "input-max": "1.0e+16",
            },
        )
    )
    lib_add(
        action(
            "axis-sensitivity",
            AXIS,
            "sens",
            {
                "shape": "one-end",
                "gentle-end": "end",
                "curvature": 40,
                "output-range": 80,
            },
        )
    )
    lib_add(action("axis-delta", AXIS, "delta-leaf-p", {"threshold": "1e-05"}))
    lib_add(
        action(
            "macro",
            BUTTON,
            "macro",
            {
                "is-exclusive": True,
                "is-preemptive": True,
                "repeat-mode": "COUNT",
                "repeat-count": 3,
                "repeat-delay": "0.25",
            },
        )
    )
    # Macro steps are written by the program's own step classes.
    macro_node = lib[-1]
    steps = [
        gmacro.KeyAction(keyboard.key_from_code(0x1E, False), True),
        gmacro.PauseAction(0.125),
        gmacro.KeyAction(keyboard.key_from_code(0x1E, False), False),
        gmacro.MouseButtonAction(MouseButton.Left, True),
        gmacro.MouseMotionAction(5, -7),
        gmacro.VJoyAction(1, BUTTON, 3, True),
        gmacro.VJoyAction(1, AXIS, 2, -0.5, AxisMode.Relative),
        gmacro.VJoyAction(1, HAT, 1, HatDirection.NorthEast),
        gmacro.JoystickAction(STICK, BUTTON, 7, False),
        gmacro.LogicalDeviceAction(BUTTON, 2, True),
    ]
    for step in steps:
        macro_node.append(step.to_xml())

    # Response curve (one of each curve type is not needed: the shape is
    # the same; Cubic Bezier has control handles).
    lib_add(
        action(
            "response-curve",
            AXIS,
            "curve",
            {"curve-type": "CubicSpline", "symmetric": True},
        )
    )
    curve = lib[-1]
    pts = curve.find("control-points")
    for old in list(pts):
        pts.remove(old)
    for x, y in [
        (-1.0, -1.0),
        (-0.5, -0.30000000000000004),
        (0.0, 0.0),
        (0.5, 0.75),
        (1.0, 1.0),
    ]:
        prop = ElementTree.SubElement(pts, "property", {"type": "point2d"})
        ElementTree.SubElement(prop, "name").text = "point"
        ElementTree.SubElement(prop, "value").text = f"{x!r},{y!r}"
    dz = curve.find("deadzone")
    for prop in dz.iter("property"):
        n = prop.findtext("name")
        prop.find("value").text = {
            "low": "-0.95",
            "center-low": "-0.05",
            "center-high": "0.05",
            "high": "0.95",
        }[n]

    # --- containers (children by label) ---------------------------------
    lib_add(
        action(
            "tempo",
            BUTTON,
            "tempo",
            {"threshold": "0.75", "activate-on": "press"},
            {"short-actions": ["vjoy-b"], "long-actions": ["xbox-b", "desc"]},
        )
    )
    lib_add(
        action(
            "double-tap",
            BUTTON,
            "dtap",
            {"threshold": "0.3", "activate-on": "combined"},
            {"single-actions": ["pause"], "double-actions": ["mode-sw"]},
        )
    )
    lib_add(
        action(
            "smart-toggle", BUTTON, "toggle", {"delay": "1e-05"}, {"actions": ["keys"]}
        )
    )
    lib_add(
        action(
            "chain",
            BUTTON,
            "chain",
            {"timeout": "2.0"},
            {"chain-0": ["ld-b"], "chain-1": [], "chain-2": ["sound", "run"]},
        )
    )
    # chain-1 is an empty sequence in the middle: it is kept.
    lib_add(
        action(
            "axis-delta",
            AXIS,
            "delta",
            {"threshold": "0.2"},
            {"positive-actions": ["vjoy-a"], "negative-actions": ["ld-a"]},
        )
    )
    lib_add(
        action(
            "split-axis",
            AXIS,
            "split",
            {"split-value": "-0.25"},
            {"lower-actions": ["mouse-a"], "upper-actions": ["xbox-a"]},
        )
    )
    lib_add(
        action(
            "hat-buttons",
            HAT,
            "hatbtn",
            {"button-count": 4},
            {
                "North": ["vjoy-b"],
                "East": ["ld-b"],
                "South": [],
                "West": ["xbox-b"],
                "Center": ["desc"],
            },
        )
    )

    def dual_prep(obj) -> None:
        obj.label = "Twist & <pitch>"
        obj.inner_deadzone = 0.05
        obj.outer_deadzone = 1e-05
        guid(obj.axis1, STICK, 2)
        guid(obj.axis2, STICK, 3)

    lib_add(
        action(
            "dual-axis-deadzone",
            AXIS,
            "dual",
            lists={"output1-actions": ["vjoy-a"], "output2-actions": ["ld-a"]},
            prepare=dual_prep,
        )
    )

    def merge_prep(obj) -> None:
        from action_plugins.merge_axis import MergeOperation

        obj.label = "Brakes"
        guid(obj.axis_in1, PEDALS, 1)
        guid(obj.axis_in2, PEDALS, 2)
        obj.operation = MergeOperation.Bidirectional

    lib_add(
        action(
            "merge-axis",
            AXIS,
            "merge",
            lists={"actions": ["xbox-a"]},
            prepare=merge_prep,
        )
    )
    lib_add(
        action(
            "condition",
            BUTTON,
            "cond",
            {"logical-operator": "any"},
            {"true-actions": ["vjoy-b"], "false-actions": ["desc"]},
        )
    )
    cond = lib[-1]
    cond_nodes = condition_nodes()
    pos = list(cond).index(cond.find("true-actions"))
    for i, node in enumerate(cond_nodes):
        cond.insert(pos + i, node)

    # --- roots -------------------------------------------------------
    roots = {
        "r-btn1": (BUTTON, ["desc", "vjoy-b", "tempo", "dtap"]),
        "r-btn2": (BUTTON, ["toggle", "chain", "cond", "macro"]),
        "r-btn3": (
            BUTTON,
            [
                "keys",
                "pause",
                "mode-cycle",
                "load",
                "tts",
                "osc",
                "xbox-b",
                "mouse-b",
                "ld-b",
            ],
        ),
        "r-axis1": (AXIS, ["sens", "curve", "delta", "split", "mouse-a"]),
        "r-axis2": (
            AXIS,
            ["dual", "merge", "vjoy-a", "ld-a", "xbox-a", "delta-leaf-p"],
        ),
        "r-hat1": (HAT, ["hatbtn", "vjoy-h", "ld-h", "xbox-h"]),
        "r-key1": (KEY, ["vjoy-k"]),
        "r-btn4": (BUTTON, ["mode-sw"]),
    }
    for label, (it, children) in roots.items():
        lib_add(root_of(label, it, children))

    profile = seed_profile(
        lib,
        [
            ("Default", None),
            ("Combat", "Default"),
            ("Landing", "Combat"),
            ("Cargo & <bay>", "Default"),
        ],
    )
    add_input(profile, STICK, BUTTON, 1, "Default", "r-btn1", name="Trigger")
    add_input(profile, STICK, BUTTON, 2, "Default", "r-btn2")
    add_input(profile, STICK, BUTTON, 3, "Combat", "r-btn3")
    add_input(profile, STICK, BUTTON, 4, "Landing", "r-btn4")
    add_input(profile, STICK, AXIS, 1, "Default", "r-axis1", name='Roll "axis" <x>')
    add_input(profile, STICK, AXIS, 2, "Cargo & <bay>", "r-axis2")
    add_input(profile, STICK, HAT, 1, "Default", "r-hat1")
    add_input(profile, dill.UUID_Keyboard, KEY, (0x1E, False), "Default", "r-key1")

    profile.settings.startup_mode = "Combat"
    profile.settings.macro_default_delay = 1e-05
    profile.settings.vjoy_as_input = {1: True, 3: True}
    profile.settings.vjoy_initial_values = {
        1: {1: 1e-05, 2: -1.0, 3: 0.5},
        2: {1: 0.30000000000000004},
    }
    profile.remember_device(STICK, "Stick \u00e9 & <1>")
    profile.remember_device(THROTTLE, "Throttle")
    return profile


def condition_nodes() -> list[ElementTree.Element]:
    """One condition of each kind the program writes, from its own classes."""
    import action_plugins.condition.comparator as comp
    import action_plugins.condition.condition as cond

    nodes: list[ElementTree.Element] = []

    current = cond.CurrentInputCondition()
    current._comparator = comp.PressedComparator(False)
    nodes.append(current.to_xml())

    joystick = cond.JoystickCondition()
    joystick._states = [cond.JoystickCondition.State(STICK, AXIS, 1)]
    joystick._comparator = comp.RangeComparator(-0.5, float("inf"))
    nodes.append(joystick.to_xml())

    hat = cond.JoystickCondition()
    hat._states = [cond.JoystickCondition.State(THROTTLE, HAT, 1)]
    hat._comparator = comp.DirectionComparator(
        [HatDirection.North, HatDirection.SouthWest]
    )
    nodes.append(hat.to_xml())

    kbd = cond.KeyboardCondition()
    kbd._states = [
        cond.KeyboardCondition.State(0x1E, False),
        cond.KeyboardCondition.State(0x1D, True),
    ]
    kbd._comparator = comp.PressedComparator(True)
    nodes.append(kbd.to_xml())

    vjoy = cond.VJoyCondition()
    vjoy._states = [cond.VJoyCondition.State(1, BUTTON, 4)]
    vjoy._comparator = comp.PressedComparator(True)
    nodes.append(vjoy.to_xml())
    return nodes


# ------------------------------------------------------------ devices_mixed


def build_devices_mixed() -> Profile:
    begin()
    lib: list[ElementTree.Element] = []
    lib.append(action("map-to-vjoy", BUTTON, "v1", {"vjoy-input-id": 1}))
    lib.append(action("map-to-vjoy", AXIS, "v2", {"vjoy-input-id": 2}))
    lib.append(action("map-to-vjoy", HAT, "v3"))
    lib.append(action("map-to-logical-device", BUTTON, "l1", {"logical-input-id": 9}))
    lib.append(action("map-to-xbox", AXIS, "x1", {"xbox-target": "left_stick_y"}))
    lib.append(
        action("description", BUTTON, "d1", {"description": "  leading and trailing  "})
    )
    lib.append(action("description", BUTTON, "d2", {"description": ""}))
    lib.append(
        action(
            "tempo",
            BUTTON,
            "t1",
            {"threshold": "inf"},
            {"short-actions": ["v1"], "long-actions": ["l1"]},
        )
    )
    macro_node = action("macro", BUTTON, "m1", {"repeat-mode": "HOLD"})
    lib.append(macro_node)
    lib.append(root_of("rb1", BUTTON, ["v1", "d1", "t1"]))
    lib.append(root_of("rb2", BUTTON, ["d2", "m1"]))
    lib.append(root_of("ra1", AXIS, ["v2", "x1"]))
    lib.append(root_of("ra2", AXIS, ["v2"]))
    lib.append(root_of("rh1", HAT, ["v3"]))
    lib.append(root_of("rb3", BUTTON, ["l1"]))
    lib.append(root_of("rb4", BUTTON, ["v1"]))
    lib.append(root_of("rk1", KEY, ["v1"]))
    lib.append(root_of("rlb", BUTTON, ["v1"]))
    lib.append(root_of("rla", AXIS, ["v2"]))
    lib.append(root_of("rob", BUTTON, ["v1"]))

    profile = seed_profile(lib, [("Default", None), ("Alt", None), ("Alt two", "Alt")])
    add_input(profile, STICK, BUTTON, 1, "Default", "rb1")
    add_input(profile, STICK, BUTTON, 2, "Alt", "rb2")
    add_input(profile, THROTTLE, AXIS, 1, "Default", "ra1")
    # An axis used as a button, with its limits; a hat used as a button.
    button_from_axis = VirtualAxisButton(-0.30000000000000004, 1e-05)
    button_from_axis.direction = AxisButtonDirection.Below
    add_input(
        profile,
        THROTTLE,
        AXIS,
        2,
        "Default",
        "ra2",
        behavior=BUTTON,
        virtual_button=button_from_axis,
    )
    add_input(
        profile,
        THROTTLE,
        HAT,
        1,
        "Alt two",
        "rh1",
        behavior=BUTTON,
        virtual_button=VirtualHatButton({HatDirection.North, HatDirection.South}),
    )
    add_input(profile, dill.UUID_LogicalDevice, BUTTON, 5, "Default", "rlb")
    add_input(profile, dill.UUID_LogicalDevice, AXIS, 2, "Default", "rla")
    add_input(profile, dill.UUID_Keyboard, KEY, (0x2A, True), "Default", "rk1")
    add_input(profile, PEDALS, BUTTON, 3, "Default", "rb3", name="")
    add_input(
        profile,
        PEDALS,
        BUTTON,
        4,
        "Default",
        "rb4",
        name="Name with \u00fc \u4e2d &amp;",
    )

    profile.settings.startup_mode = "Last Active"
    profile.remember_device(STICK, "Stick")
    profile.remember_device(PEDALS, "Pedals")
    profile.settings.vjoy_as_input = {2: True}

    # Scripts and their settings. The script files are not in the sample's
    # folder: the writer keeps a script's saved settings even when its file
    # can't be loaded, and the load/save test relies on that.
    script_a = Script(pathlib.Path("C:/Scripts/golden_a.py"), "Instance 1")
    script_a._id = aid("script-a")
    mode_var = ModeVariable("fav-mode", "Favourite mode", True)
    mode_var.value = "Alt"
    float_var = FloatVariable("gain", "A gain", True, 0.5, -1e3, 1e3)
    float_var._value = 1e-05
    float_inf = FloatVariable("limit", "A limit", False, 0.5, -1e3, 1e3)
    float_inf._value = float("inf")
    int_var = IntegerVariable("count", "A count", True, 3, 0, 10)
    int_var.value = 7
    sel_var = SelectionVariable("kind", "A kind", False, ["a", "b <c>", "d & e"], 0)
    sel_var.value = "b <c>"
    str_var = StringVariable("title", "A title", True, 'Tom & "Jerry" <1>\n\u00e9')
    key_var = KeyboardVariable("hotkey", "A key", True)
    key_var.value = keyboard.key_from_code(0x1E, False)
    bool_var = BoolVariable("flag", "A flag", True, True)
    script_a._variables = {
        v.name: v
        for v in (
            bool_var,
            float_var,
            float_inf,
            int_var,
            key_var,
            mode_var,
            sel_var,
            str_var,
        )
    }
    script_b = Script(pathlib.Path("C:/Scripts/golden_a.py"), "Instance 2")
    script_b._id = aid("script-b")
    script_b._variables = {"flag": BoolVariable("flag", "A flag", True, False)}
    script_c = Script(pathlib.Path("C:/Scripts/other & more.py"), "Only one")
    script_c._id = aid("script-c")
    script_c._variables = {}
    profile.scripts._scripts = [script_a, script_b, script_c]
    profile.scripts._scripts.sort(key=lambda s: (s.path, s.name))
    return profile


def build_raw_xml() -> Profile:
    """Raw XML the program keeps without understanding it: an action of a
    type it doesn't have, and macro steps it can't use. Re-saving these
    adds blank lines (a writer quirk, see test_golden_profile.py), so this
    sample is held to the meaning check only."""
    begin()
    lib: list[ElementTree.Element] = []
    lib.append(action("map-to-vjoy", BUTTON, "v1", {"vjoy-input-id": 1}))
    # An action of a type this program doesn't have, kept as raw XML. It
    # lists a library action inside; odd attribute order, text and tails.
    unknown = ElementTree.fromstring(
        f'<action id="{aid("unknown")}" type="future-gizmo">'
        '<property type="string"><name>mood</name><value>a &amp; b &lt; c "d"</value></property>'
        '<property type="float"><name>gain</name><value>1e-05</value></property>'
        '<settings zeta="1" alpha="2" mid="3"><deep>text<inner/>tail</deep>\u00e9\u4e2d</settings>'
        f"<targets><action-id>{aid('v1')}</action-id></targets>"
        '<property type="string"><name>action-label</name><value>Gizmo</value></property>'
        '<property type="activation-mode"><name>activation-mode</name><value>both</value></property>'
        "</action>"
    )
    lib.append(unknown)

    # A macro with a step of a type this program doesn't know, and one it
    # can't read: both kept as they were saved.
    macro_node = action("macro", BUTTON, "m1", {"repeat-mode": "HOLD"})
    macro_node.append(gmacro.PauseAction(0.5).to_xml())
    macro_node.append(
        ElementTree.fromstring(
            '<macro-action type="warp-drive" z="1" a="2"><property type="int"><name>factor</name><value>9</value></property></macro-action>'
        )
    )
    macro_node.append(
        ElementTree.fromstring(
            '<macro-action type="pause"><property type="float"><name>duration</name><value>not-a-number</value></property></macro-action>'
        )
    )
    lib.append(macro_node)
    lib.append(root_of("r1", BUTTON, ["unknown", "v1"]))
    lib.append(root_of("r2", BUTTON, ["m1"]))
    profile = seed_profile(lib, [("Default", None)])
    add_input(profile, STICK, BUTTON, 1, "Default", "r1")
    add_input(profile, STICK, BUTTON, 2, "Default", "r2")
    return profile


def main() -> None:
    save(build_actions_all(), "actions_all.xml")
    save(build_devices_mixed(), "devices_mixed.xml")
    save(build_raw_xml(), "raw_xml.xml")
    save(seed_profile([], [("Default", None)]), "empty.xml")


if __name__ == "__main__":
    main()
    # The program's helper threads would keep the process alive.
    sys.stdout.flush()
    os._exit(0)
