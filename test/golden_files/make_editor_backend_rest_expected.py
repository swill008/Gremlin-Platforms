# -*- coding: utf-8; -*-
# ruff: noqa: ANN401 - fakes standing in for Qt objects take anything
# SPDX-License-Identifier: GPL-3.0-only

"""Builds native/crates/ui/src/action_editor_backend/testdata/rest_a.json,
rest_reference.json and rest_curve.json: the tag-specific editor calls of
family 4 of ACT-HOSTS part 2 (Map to Keyboard, Send OSC, Map to Xbox, Map to
Logical Device, Merge Axis and Dual Axis Deadzone's axis pair calls, Reference,
Response Curve), answered by today's Python
(`gremlin/ui/rust_action_editors.py` and each action's model.py) over
test/golden_files/profile/actions_all.xml. editor_backend_common.py says what
is recorded. The Rust backend (`action_editor_backend::rest_tests`) replays the
same calls and must answer and send the same.

The program around the calls is replaced by fixed answers the Rust tests' fakes
give too (`world` in each file): a US-style key layout, the OSC targets, the Xbox
pads, the identifier and list objects (addresses from fixed counters).

Update the files ONLY when the behaviour changes on purpose (spec change):

    poetry run python test/golden_files/make_editor_backend_rest_expected.py

Run it with a temporary USERPROFILE (set by editor_backend_common); it never loads
real vJoy, sends no OSC and installs no hook.
"""

from __future__ import annotations

# isort: off
import editor_backend_common as c  # noqa: I001 - first: the hooks go off before any program module

# isort: on
import gremlin.windows_event_hook  # noqa: E402

# editor_backend_common already switched the hooks off; said again for the guard.
gremlin.windows_event_hook.enabled = False
import importlib  # noqa: E402
import itertools  # noqa: E402
import json  # noqa: E402
import sys  # noqa: E402
import types  # noqa: E402
from typing import Any  # noqa: E402

from gremlin import keyboard, references  # noqa: E402
from gremlin.modules import output  # noqa: E402
from gremlin.types import InputType  # noqa: E402
from gremlin.ui import axis_pair_view, input_identifier  # noqa: E402

OUT = c.ROOT / "native" / "crates" / "ui" / "src" / "action_editor_backend" / "testdata"

# ---- the fixed world ------------------------------------------------------

ROWS = [(0x10, "qwertyuiop"), (0x1E, "asdfghjkl"), (0x2C, "zxcvbnm")]


def build_layout() -> dict[str, Any]:
    scan_to_vk: dict[int, int] = {}
    vk_to_scan: dict[int, int] = {}
    to_unicode: dict[int, str] = {}
    for first, letters in ROWS:
        for i, ch in enumerate(letters):
            vk = ord(ch.upper())
            scan_to_vk[first + i] = vk
            vk_to_scan[vk] = first + i
            to_unicode[vk] = ch
    for i, ch in enumerate("1234567890"):
        vk = ord(ch)
        scan_to_vk[2 + i] = vk
        vk_to_scan[vk] = 2 + i
        to_unicode[vk] = ch
    # A scan code Windows has no key for, and one with no translation.
    scan_to_vk[0x7E] = 0xFF
    scan_to_vk[0x7D] = 0x70
    scan_to_vk[0xE000 | 0x4F] = 0x23
    to_unicode[0x23] = "end"
    return {
        "scan_to_vk": {str(k): v for k, v in sorted(scan_to_vk.items())},
        "to_unicode": {str(k): v for k, v in sorted(to_unicode.items())},
    }


LAYOUT = build_layout()


def install_layout() -> None:
    scan_to_vk = {int(k): v for k, v in LAYOUT["scan_to_vk"].items()}
    to_unicode = {int(k): v for k, v in LAYOUT["to_unicode"].items()}

    def map_virtual_key_ex(value: Any, mode: Any, _layout: Any) -> Any:  # noqa: ANN401
        assert mode == 3
        return scan_to_vk.get(value, 0)

    def to_unicode_ex(
        vk: Any, _s: Any, _st: Any, out: Any, _n: Any, _f: Any, _l: Any
    ) -> Any:  # noqa: ANN401
        ch = to_unicode.get(vk)
        if ch is None:
            return 0
        out.value = ch
        return 1

    keyboard._get_keyboard_layout = lambda _thread: 0
    keyboard._map_virtual_key_ex = map_virtual_key_ex
    keyboard._to_unicode_ex = to_unicode_ex


TARGETS = [
    {
        "id": "296f02b125fa584ea2f77f94cd8de38d",
        "name": "Default",
        "host": "127.0.0.1",
        "port": 9000,
    },
    {"id": "t2", "name": "Second & <b>", "host": "10.0.0.2", "port": 9001},
]
XBOX_PADS = [1, 2]

# Fake identifier and list objects: their addresses come from counters.
REG: dict[int, Any] = {}
_pre = itertools.count(7000)
_runtime = itertools.count(7100)
_lists = itertools.count(3000)


class Ident:
    def __init__(
        self, guid: Any = None, kind: Any = None, number: Any = None, pre: bool = False
    ) -> None:  # noqa: ANN401
        self.addr = next(_pre if pre else _runtime)
        self.fields = (guid, kind, number)
        REG[self.addr] = self


class FakeList:
    """LabelValueSelectionModel without Qt: its entries and selection."""

    def __init__(
        self,
        labels: Any,
        values: Any,
        bootstrap: Any = [],
        icons: Any = [],
        parent: Any = None,
    ) -> None:  # noqa: ANN401, B006
        self._labels = labels
        self._values = values
        self._bootstrap = bootstrap
        self._current_index = 0
        self.addr = next(_lists)
        self.deleted = False

    def deleteLater(self) -> None:  # noqa: N802
        self.deleted = True


def fake_fields(obj: Any) -> Any:  # noqa: ANN401
    if isinstance(obj, Ident):
        return obj.fields
    return (
        getattr(obj, "device_guid", None),
        getattr(obj, "input_type", None),
        getattr(obj, "input_id", None),
    )


def install_world() -> None:
    install_layout()
    # Send OSC: the device file's targets and the can't-send text.
    osc = importlib.import_module("action_plugins.send_osc")
    osc_model = importlib.import_module("action_plugins.send_osc.model")
    osc._targets = lambda: [dict(t) for t in TARGETS]
    osc_model._targets = osc._targets
    output.osc_cant_send_text = lambda target_id, settings=None, name="": (  # type: ignore[assignment]
        f"cant:{target_id}|{name}" if target_id == "gone" else None
    )
    # Map to Xbox: the output layer.
    output.xbox_pads_on = lambda: list(XBOX_PADS)  # type: ignore[assignment]
    output.xbox_pad_label = lambda pad: f"Xbox 360 {pad}"  # type: ignore[assignment]
    output.xbox_cant_send_text = lambda pad: (  # type: ignore[assignment]
        None
        if int(pad) in XBOX_PADS
        else f"Xbox 360 {pad} is off in Xbox Setup (pads 1-2 on)."
    )
    # Identifier objects and list models.
    input_identifier.make = lambda guid=None, kind=None, number=None, parent=None: (
        Ident(guid, kind, number)
    )  # type: ignore[assignment]
    input_identifier.fields = fake_fields  # type: ignore[assignment]
    input_identifier.same = lambda a, b: fake_fields(a) == fake_fields(b)  # type: ignore[assignment]

    def set_fields(obj: Any, guid: Any, kind: Any, number: Any) -> None:  # noqa: ANN401
        obj.fields = (guid, kind, number)

    input_identifier.set_fields = set_fields  # type: ignore[assignment]
    axis_pair_view.shiboken6 = types.SimpleNamespace(wrapInstance=lambda a, _c: REG[a])  # type: ignore[assignment]
    axis_pair_view._address = lambda obj: obj.addr  # type: ignore[assignment]
    c.ui.LabelValueSelectionModel = FakeList  # type: ignore[assignment,misc]
    merge = importlib.import_module("action_plugins.merge_axis.model")
    merge._address = lambda obj: obj.addr  # type: ignore[assignment]
    mld = importlib.import_module("action_plugins.map_to_logical_device.model")
    mld._address = lambda obj: obj.addr  # type: ignore[assignment]
    mld._object = lambda address: REG.get(address) if address else None  # type: ignore[assignment]
    c.ed._TAG_CALLS["map-to-logical-device"]["controlPicker"] = lambda rec: (
        9000 + rec.index.index
    )
    # Response Curve: the live feed of the input module is the world's.
    c.ed._TAG_CALLS["response-curve"]["rc_connect_feed"] = lambda rec: None
    ref = importlib.import_module("action_plugins.reference.model")
    ref.rust_action_editors.address_of = lambda obj: obj.addr  # type: ignore[assignment]
    ref.LabelValueSelectionModel = FakeList  # type: ignore[assignment,misc]
    references.device_name = lambda guid: f"Device {str(guid)[:8]}"  # type: ignore[assignment]

    def input_label(kind: Any, ident: Any, guid: Any = None) -> str:
        # A key's number is the one the profile model keeps: extended << 8 | scan code.
        number = ident[1] << 8 | ident[0] if isinstance(ident, tuple) else ident
        return f"{InputType.to_string(kind)} {number}"

    references.input_label = input_label  # type: ignore[assignment]


def rec_of(model: Any, sidx: int) -> Any:  # noqa: ANN401
    """The editor's record, with the Qt object lists and identifiers hang on."""
    rec = c.record(model, sidx)
    if rec.qobject is None:
        rec.qobject = types.SimpleNamespace()
    return rec


def dump(path: Any, result: dict[str, Any]) -> None:  # noqa: ANN401
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(
        json.dumps(result, indent=1, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    print("written", path)


def after(step: dict[str, Any], model: Any, *actions: Any) -> None:  # noqa: ANN401
    step["tree"] = c.tree(model)
    # An action the rules call invalid isn't written (to_xml is None).
    step["props"] = {str(a.id): c.props(a) for a in actions if a.to_xml() is not None}


def nodes(models: list[tuple[str, Any]], tag: str) -> list[tuple[str, Any, int]]:
    """Every editor of the type: (binding key, binding model, sequence index)."""
    return [
        (key, model, sidx)
        for key, model in models
        for sidx in sorted(model._index_lookup)
        if rec_of(model, sidx).tag == tag
    ]


def run(
    steps: list[dict[str, Any]], key: str, model: Any, sidx: int, calls: list[Any]
) -> None:  # noqa: ANN401
    """Backend calls on one editor: (name, *args), the data recorded after each."""
    who = f"{key}#{sidx}"
    for entry in calls:
        name, args = entry[0], list(entry[1:])
        rec = rec_of(model, sidx)
        c.call(steps, who, rec, name, *args)
        after(steps[-1], model, rec.data)


# ---- Map to Keyboard ------------------------------------------------------


def keyboard_steps(steps: list[dict[str, Any]], models: list[tuple[str, Any]]) -> None:
    found = nodes(models, "map-to-keyboard")
    for key, model, sidx in found:
        run(steps, key, model, sidx, [("kb_keys",)])
    key, model, sidx = found[0]
    run(
        steps,
        key,
        model,
        sidx,
        [
            (
                "kb_resolve",
                [[0x1E, False], [0x2A, False], [0x1D, True], [0x10, 0], [0x03, 1]],
            ),
            ("kb_resolve", []),
            ("kb_resolve", [[0x7E, False]]),
            ("kb_resolve", [[0x7D, False]]),
            ("kb_resolve", [[0x4F, True]]),
            ("kb_write", [[0x10, False], [0x1D, 1], [0x2A, 0]]),
            ("kb_keys",),
            ("kb_write", [[0x7E, False]]),
            ("kb_keys",),
            ("kb_write", [[0x4F, True], [0x11, False]]),
            ("kb_keys",),
            ("kb_write", []),
            ("kb_keys",),
            ("kb_resolve", [[0x11, False]]),
        ],
    )


# ---- Send OSC -------------------------------------------------------------


def osc_steps(steps: list[dict[str, Any]], models: list[tuple[str, Any]]) -> None:
    key, model, sidx = nodes(models, "send-osc")[0]
    run(
        steps,
        key,
        model,
        sidx,
        [
            ("osc_state",),
            ("osc_targets",),
            ("osc_cant_send",),
            ("osc_write", {"address": "/new/addr"}),
            ("osc_state",),
            (
                "osc_write",
                {
                    "values": [
                        {"source": "input", "value": None, "type": "int"},
                        "junk",
                        {"source": "other", "value": 5, "type": "bogus"},
                        {"value": 'café "q"', "type": ""},
                        {"source": "fixed", "value": 1.5, "type": "float"},
                    ]
                },
            ),
            ("osc_state",),
            ("osc_write", {"values": "not a list"}),
            ("osc_state",),
            ("osc_write", {"input_min": 0.25, "input_max": 2}),
            ("osc_state",),
            ("osc_write", {"input_min": "abc"}),
            ("osc_write", {"target": "t2"}),
            ("osc_state",),
            ("osc_cant_send",),
            ("osc_write", {"target": "t2"}),
            ("osc_write", {"target": "reply"}),
            ("osc_state",),
            ("osc_write", {"target": "gone"}),
            ("osc_state",),
            ("osc_cant_send",),
            ("osc_write", {"target_name": "Renamed"}),
            ("osc_state",),
            ("osc_cant_send",),
            (
                "osc_write",
                {
                    "target": "296f02b125fa584ea2f77f94cd8de38d",
                    "address": "/x",
                    "input_max": 3.5,
                },
            ),
            ("osc_state",),
            ("osc_write", {}),
            ("osc_state",),
        ],
    )


# ---- Map to Xbox ----------------------------------------------------------


def xbox_steps(steps: list[dict[str, Any]], models: list[tuple[str, Any]]) -> None:
    found = nodes(models, "map-to-xbox")
    reads = [
        ("xboxTarget",),
        ("xboxTargetKind",),
        ("targetChoices",),
        ("padChoices",),
        ("cantSendText",),
        ("padLabel",),
    ]
    for key, model, sidx in found:
        run(steps, key, model, sidx, reads)
    key, model, sidx = found[0]
    run(
        steps,
        key,
        model,
        sidx,
        [
            ("setXboxTarget", "b"),
            ("xboxTarget",),
            ("setXboxTarget", "b"),
            ("setXboxTarget", " Left-Trigger "),
            ("xboxTarget",),
            ("xboxTargetKind",),
            ("targetChoices",),
            ("setXboxTarget", "bogus"),
            ("xboxTarget",),
            ("simple_write", {"xbox_device_id": 4}, [], False),
            ("padChoices",),
            ("cantSendText",),
            ("padLabel",),
            ("simple_write", {"xbox_device_id": 2}, [], False),
            ("padChoices",),
            ("cantSendText",),
        ],
    )


# ---- Map to Logical Device ------------------------------------------------


def mld_steps(steps: list[dict[str, Any]], models: list[tuple[str, Any]]) -> None:
    found = nodes(models, "map-to-logical-device")
    for key, model, sidx in found:
        run(steps, key, model, sidx, [("controlPicker",), ("logicalInputIdentifier",)])
    key, model, sidx = found[0]
    data_kind = rec_of(model, sidx).data.logical_input_type
    data_id = rec_of(model, sidx).data.logical_input_id
    guid = importlib.import_module("gremlin.logical_device").LogicalDevice.device_guid
    other = Ident(guid, InputType.JoystickAxis, 3, pre=True)
    foreign = Ident(
        c.uuid.UUID("11111111-1111-4111-8111-111111111111"),
        InputType.JoystickAxis,
        3,
        pre=True,
    )
    keyed = Ident(guid, InputType.Keyboard, (30, False), pre=True)
    same = Ident(guid, data_kind, data_id, pre=True)
    run(
        steps,
        key,
        model,
        sidx,
        [
            ("identifierFields", other.addr),
            ("identifierFields", foreign.addr),
            ("identifierFields", keyed.addr),
            ("identifierFields", same.addr),
            ("setIdentifier", same.addr),
            ("setIdentifier", 0),
            ("setIdentifier", foreign.addr),
            ("simple_state", ["logical_input_type", "logical_input_id"]),
            ("setIdentifier", other.addr),
            ("simple_state", ["logical_input_type", "logical_input_id"]),
            ("logicalInputIdentifier",),
            ("setIdentifier", other.addr),
        ],
    )
    return None


# ---- Merge Axis and Dual Axis Deadzone ------------------------------------


def axis_pair_steps(steps: list[dict[str, Any]], models: list[tuple[str, Any]]) -> None:
    guid = "44444444-4444-4444-8444-444444444444"
    for tag in ("dual-axis-deadzone", "merge-axis"):
        key, model, sidx = nodes(models, tag)[0]
        rec = rec_of(model, sidx)
        run(
            steps,
            key,
            model,
            sidx,
            [
                ("ap_state",),
                ("ap_view_address", 1),
                ("ap_view_address", 2),
                ("ap_view_write", 1, [guid, "JoystickAxis", 5]),
                ("ap_state",),
                ("ap_axis_write", 1, [guid, "JoystickAxis", 5]),
                ("ap_axis_write", 2, [guid, "JoystickAxis", 6]),
                ("ap_state",),
                ("ap_axis_write", 2, [guid, "JoystickAxis", 7]),
                ("ap_state",),
                # An axis taken off (the switch rule clears the old instance's input).
                ("ap_axis_write", 1, [None, None, None]),
                ("ap_state",),
                ("ap_axis_write", 1, [guid, "JoystickAxis", 5]),
            ],
        )
        view = REG[c.ed.Backend().call(rec.handle, "ap_view_address", 1)]
        run(steps, key, model, sidx, [("ap_axis_of", view.addr), ("ap_axis_of", 0)])
        run(steps, key, model, sidx, [("ap_switch_facts", str(rec.data.id))])
        run(steps, key, model, sidx, [("ap_new_instance",)])
        made = steps[-1]["answer"]
        run(
            steps,
            key,
            model,
            sidx,
            [("ap_pick_list",), ("ap_pick_list",), ("ap_switch_facts", made)],
        )
        facts = steps[-1]["answer"]
        assert facts["same"] is False
        # The switch rule: this input comes off the old instance, then the picked one is
        # put in its place.
        run(
            steps,
            key,
            model,
            sidx,
            [
                ("library.used_elsewhere", ""),
                ("library.get_action", made),
                ("library.adopt", ""),
                ("binding.append_action", str(sidx)),
            ],
        )
        rec = rec_of(model, sidx)
        c.call(steps, f"{key}#{sidx}", rec, "binding.remove_action", str(sidx))
        after(steps[-1], model)
        # The old editor goes with the tree made again; the new one asks.
        c.call(
            steps, f"{key}#{sidx}", rec_of(model, sidx), "binding.rootActionChanged", ""
        )
        if tag == "merge-axis":
            sidx = nodes([(key, model)], tag)[0][2]
            run(
                steps,
                key,
                model,
                sidx,
                [
                    ("ap_operation_list",),
                    ("ap_operation_list",),
                    ("simple_state", ["label", "operation"]),
                    (
                        "simple_write",
                        {"operation": "maximum-deflection", "label": "Both"},
                        [],
                        False,
                    ),
                    ("simple_state", ["label", "operation"]),
                    ("simple_write", {"operation": "Closest to Center"}, [], False),
                    ("simple_write", {"operation": "bogus"}, [], False),
                    ("simple_state", ["label", "operation"]),
                ],
            )


def reset_fakes() -> None:
    """The fakes' counters start again for each file (the Rust fakes' do)."""
    global _pre, _runtime, _lists  # noqa: PLW0603
    _pre = itertools.count(7000)
    _runtime = itertools.count(7100)
    _lists = itertools.count(3000)
    REG.clear()


# ---- Reference ------------------------------------------------------------


def make_reference(steps: list[dict[str, Any]], key: str, model: Any) -> int:  # noqa: ANN401
    """Appends a new Reference to the binding (library_create, insert, sync)."""
    root = rec_of(model, 0)
    made = c.call(steps, f"{key}#0", root, "library_create", "Reference")
    c.call(steps, f"{key}#0", root, "data.insert_action", f"{made['id']},children")
    c.call(steps, f"{key}#0", root, "binding.sync_data", "")
    after(steps[-1], model, root.data)
    return max(sorted(model._index_lookup))


def reference_steps(steps: list[dict[str, Any]], models: list[tuple[str, Any]]) -> None:
    key, model = models[7]
    ids = [str(a) for a in list(c.profile.library._actions)]
    some = [*ids[:4], ids[10], "00000000-0000-4000-8000-0000000000ff"]
    sidx = make_reference(steps, key, model)
    new_copy = [
        ("ref_state",),
        ("ref_pick", some),
        ("ref_pick", []),
        ("ref_listing", ["A", "B"], ids[:2], ["x", "y"], False, 0),
        ("ref_state",),
        ("ref_listing", ["A", "B"], ids[:2], ["x", "y"], True, 1),
        ("ref_listing", ["A", "B"], ids[:2], ["x", "y"], False, 1),
        ("ref_state",),
        ("ref_listing", ["C"], ids[2:3], ["z"], True, 0),
        ("ref_exists", ids[3]),
        ("ref_exists", "bogus"),
        ("ref_exists", "00000000-0000-4000-8000-0000000000ff"),
        ("ref_prepare_duplicate", "bogus"),
        ("ref_prepare_duplicate", "00000000-0000-4000-8000-0000000000ff"),
        ("library.get_action", "00000000-0000-4000-8000-0000000000ff"),
        ("library.adopt", ""),
        ("library.get_action", "bogus"),
        ("library.adopt", ""),
        ("library.get_action", ids[3]),
        ("library.adopt", ""),
        ("binding.append_action", "x"),
    ]
    run(steps, key, model, sidx, new_copy)
    c.call(
        steps, f"{key}#{sidx}", rec_of(model, sidx), "binding.remove_action", str(sidx)
    )
    after(steps[-1], model)
    # The duplicate flow, on another Reference.
    sidx = make_reference(steps, key, model)
    run(
        steps,
        key,
        model,
        sidx,
        [
            ("ref_prepare_duplicate", ids[3]),
            ("library.duplicate", ids[3]),
            ("binding.append_action", "x"),
        ],
    )
    c.call(
        steps, f"{key}#{sidx}", rec_of(model, sidx), "binding.remove_action", str(sidx)
    )
    after(steps[-1], model)
    # A pick list over what the library holds now.
    sidx = make_reference(steps, key, model)
    run(steps, key, model, sidx, [("ref_state",), ("ref_pick", some)])


# ---- Response Curve -------------------------------------------------------


def curve_steps(steps: list[dict[str, Any]], models: list[tuple[str, Any]]) -> None:
    key, model = models[4]
    sidx = nodes(models, "response-curve")[0][2]
    dead = [-0.9, -0.1, 0.1, 0.9]

    def write(curve: dict[str, Any], deadzone: list[float], replace: bool) -> Any:  # noqa: ANN401
        return ("rc_write", {"curve": curve, "deadzone": deadzone}, replace)

    run(steps, key, model, sidx, [("rc_connect_feed",), ("rc_state",), ("rc_state",)])
    first = steps[-2]["answer"]
    curve = {k: v for k, v in first["curve"].items() if k != "lookup"}
    run(
        steps,
        key,
        model,
        sidx,
        [
            write(curve, dead, False),
            ("rc_state",),
            # Points given out of order: the fit sorts them.
            write(
                {
                    "kind": "Cubic Spline",
                    "symmetric": True,
                    "points": [
                        [0.5, 0.3],
                        [-1.0, -1.0],
                        [1.0, 1.0],
                        [-0.5, -0.3],
                        [0, 0],
                    ],
                },
                dead,
                False,
            ),
            ("rc_state",),
            write(
                {
                    "kind": "Piecewise Linear",
                    "symmetric": False,
                    "points": [[0.9, 0.5], [-1.0, -1.0], [0.0, 0.1], [1.0, 1.0]],
                },
                dead,
                True,
            ),
            ("rc_state",),
            ("rc_state",),
            write(
                {
                    "kind": "Cubic Bezier Spline",
                    "symmetric": False,
                    "knots": [
                        [[-1.0, -1.0], None, [-0.7, -0.8]],
                        [[0.0, 0.0], [-0.3, -0.2], [0.3, 0.2]],
                        [[1.0, 1.0], [0.7, 0.8], None],
                    ],
                    "fits": True,
                },
                [-1.0, 0.0, 0.0, 1.0],
                True,
            ),
            ("rc_state",),
            write(
                {
                    "kind": "Cubic Bezier Spline",
                    "symmetric": False,
                    "knots": [
                        [[1.0, 1.0], [0.7, 0.9], None],
                        [[-1.0, -1.0], None, [-0.7, -0.8]],
                        [[0.0, 0.05], [-0.3, -0.2], [0.3, 0.2]],
                    ],
                    "fits": True,
                },
                [-1.0, 0.0, 0.0, 1.0],
                False,
            ),
            ("rc_state",),
            ("rc_state",),
            write({"kind": "Bogus", "symmetric": False, "points": []}, dead, True),
            ("rc_state",),
            ("dispose",),
        ],
    )
    # A new editor of the same action (the tree made again): the data as it was written.
    c.call(steps, f"{key}#0", rec_of(model, 0), "binding.sync_data", "")
    after(steps[-1], model, rec_of(model, sidx).data)
    run(steps, key, model, sidx, [("rc_state",), ("rc_state",), ("rc_connect_feed",)])
    # A curve written with an int zero point (a symmetric mirror makes them).
    run(
        steps,
        key,
        model,
        sidx,
        [
            write(
                {
                    "kind": "Piecewise Linear",
                    "symmetric": True,
                    "points": [
                        [-1.0, -1.0],
                        [-0.4, -0.2],
                        [0, 0],
                        [0.4, 0.2],
                        [1.0, 1.0],
                    ],
                },
                dead,
                True,
            ),
            ("rc_state",),
        ],
    )
    # A new editor of the same action (the tree made again): Python's data kept
    # the int 0 the write made, so the state shows [0, 0] (not [0.0, 0.0]) until the
    # profile is loaded again.
    # loaded again.
    c.call(steps, f"{key}#0", rec_of(model, 0), "binding.sync_data", "")
    after(steps[-1], model, rec_of(model, sidx).data)
    run(steps, key, model, sidx, [("rc_state",)])


# ---- the files ------------------------------------------------------------


def start(name: str) -> tuple[dict[str, Any], list[tuple[str, Any]]]:
    """A fresh profile, its binding models and the world's facts."""
    reset_fakes()
    profile = c.load(name)
    c.profile = profile  # type: ignore[attr-defined]
    c.take()
    world = c.world()
    world["layout"] = LAYOUT
    world["osc_targets"] = TARGETS
    world["xbox_pads"] = XBOX_PADS
    models = [(str(b.root_action.id), c.binding_model(b)) for b in c.bindings(profile)]
    return world, models


def finish(world: dict[str, Any], steps: list[dict[str, Any]]) -> dict[str, Any]:
    """The file's content: runs of steps on one binding, in the order they ran (the
    fakes' counters run on)."""
    bindings: list[dict[str, Any]] = []
    for step in steps:
        root = step["who"].split("#")[0]
        if not bindings or bindings[-1]["root"] != root:
            bindings.append({"root": root, "steps": []})
        bindings[-1]["steps"].append(step)
    print(f"{len(steps)} steps")
    return {"world": world, "bindings": bindings}


def build_a() -> dict[str, Any]:
    world, models = start("actions_all.xml")
    steps: list[dict[str, Any]] = []
    # The first library_create: the id source the Rust replay continues from.
    key0, model0 = models[0]
    c.call(steps, f"{key0}#0", rec_of(model0, 0), "library_create", "Description")
    keyboard_steps(steps, models)
    osc_steps(steps, models)
    xbox_steps(steps, models)
    mld_steps(steps, models)
    axis_pair_steps(steps, models)
    # The identifier objects made before the calls (the counters start after).
    world["idents"] = {
        str(addr): [
            None if o.fields[0] is None else str(o.fields[0]),
            None if o.fields[1] is None else o.fields[1].name,
            list(o.fields[2]) if isinstance(o.fields[2], tuple) else o.fields[2],
        ]
        for addr, o in REG.items()
        if addr < 7100
    }
    return finish(world, steps)


def build_curve() -> dict[str, Any]:
    world, models = start("actions_all.xml")
    steps: list[dict[str, Any]] = []
    # The first library_create: the id source the Rust replay continues from.
    key0, model0 = models[0]
    c.call(steps, f"{key0}#0", rec_of(model0, 0), "library_create", "Description")
    curve_steps(steps, models)
    return finish(world, steps)


def build_reference() -> dict[str, Any]:
    world, models = start("actions_all.xml")
    steps: list[dict[str, Any]] = []
    reference_steps(steps, models)
    return finish(world, steps)


def main() -> None:
    install_world()
    files = {
        "rest_a.json": build_a(),
        "rest_reference.json": build_reference(),
        "rest_curve.json": build_curve(),
    }
    *first, last = files.items()
    for name, result in first:
        dump(OUT / name, result)
    c.write(OUT / last[0], last[1])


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
