# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Computes the expected results for the Rust scripts owner (WIRE5-SCRIPTS).

python test/golden_files/make_scripts_owner_expected.py <repo root> test/golden_files/scripts_owner_expected.json
(run with the Poetry venv's Python; it makes a temporary USERPROFILE itself; no hook thread is
started: the generator turns the event hook off before any program module loads and asserts it;
it ends with os._exit(0) so nothing else runs).
Replayed by native/crates/app/src/script_owner_tests.rs.

Python's `_ScriptsBackend` (gremlin/ui/rust_install.py) over the real `profile.ScriptManager`
and `user_script.Script` objects, loading the fixture scripts of
test/golden_files/scripts_owner_fixtures (they only declare variables: nothing sends input,
installs a hook or touches a device) with a fake Logical Device (counting uids), a few OSC
inputs, a fake key layout and the profile's two modes. The profile's saved scripts start
(`from_xml`); then a list of calls of the backend, in order. After each call: its answer (or the
exception's class and text), the scripts as the page shows them while a start may still run and
once every start ended, and the `<scripts>` element a save would write (`now` only when it
differs from `after`, `after` only when it differs from the step before).

Not here: `physical_label` and the two identifier objects (they read the device names and
Qt objects; the Rust side has its own tests).
"""

import json
import os
import pathlib
import re
import sys
import tempfile
import threading
import types
from xml.etree import ElementTree as ET

ROOT = pathlib.Path(sys.argv[1]).resolve()
OUT = pathlib.Path(sys.argv[2])
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="scripts-owner-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

# Before any program module: no event hook (incident 2026-12-12).
import gremlin.windows_event_hook  # noqa: E402

gremlin.windows_event_hook.enabled = False

from PySide6 import QtGui  # noqa: E402

_app = QtGui.QGuiApplication.instance() or QtGui.QGuiApplication([])
assert QtGui.QGuiApplication.platformName() == "offscreen"

from gremlin import keyboard, logical_device as ld, osc_rows, profile, shared_state  # noqa: E402
from gremlin import user_script  # noqa: E402
from gremlin.osc import OscDevice  # noqa: E402
from gremlin.types import InputType  # noqa: E402
from gremlin.ui import rust_install  # noqa: E402

FIXTURES = ROOT / "test" / "golden_files" / "scripts_owner_fixtures"
F = str(FIXTURES)
assert not threading.enumerate()[1:] or all(
    "hook" not in t.name.lower() for t in threading.enumerate()
)

# ---- the fake key layout (the same tables the Rust test builds its layout from) ---------

LAYOUT_VK = {0x1E: 0x41, 0x39: 0x20, 0x30: 0x42, 0xE04B: 0x25, 0x1D: 0xA2}
LAYOUT_TEXT = {0x41: "a", 0x42: "b", 0x20: " "}


def fake_scan_to_virtual(scan_code, is_extended):
    value = (0xE0 << 8 | scan_code) if is_extended else scan_code
    return LAYOUT_VK.get(value, 0xFF)


def fake_virtual_to_text(virtual_code):
    text = LAYOUT_TEXT.get(virtual_code)
    return text.upper() if text is not None else hex(virtual_code)


keyboard._scan_code_to_virtual_code = fake_scan_to_virtual
keyboard._virtual_input_to_unicode = fake_virtual_to_text

# ---- the Logical Device: counting uids ---------------------------------------------------

counter = [0]


def fake_uuid4():
    counter[0] += 1
    return types.SimpleNamespace(hex=f"{counter[0]:032x}")


ld.uuid = types.SimpleNamespace(uuid4=fake_uuid4)
rows = ld.LogicalRows()
ld.LogicalDevice().bind(rows)
CONTROLS = [
    ["axis", 1],
    ["axis", 2],
    ["button", 1],
    ["button", 2],
    ["hat", 1],
]
for kind, _ in CONTROLS:
    rows.create(InputType.to_enum(kind))
uid_of = {
    (c[0], c[1]): rows.uid_of(InputType.to_enum(c[0]), c[1]) for c in CONTROLS
}

# ---- OSC's inputs -------------------------------------------------------------------------

OSC_INPUTS = [
    {"uid": "osc-fire", "type": "button", "id": 1, "label": "/fire"},
    {"uid": "osc-throttle", "type": "axis", "id": 1, "label": "/Throttle"},
    {"uid": "osc-alpha", "type": "button", "id": 2, "label": "/alpha"},
]
OscDevice().rows.load_dict({"inputs": OSC_INPUTS})

# ---- the profile ---------------------------------------------------------------------------

STICK = "11111111-1111-4111-8111-111111111111"
current = profile.Profile()
current.modes.add_mode("Second")
shared_state.current_profile = current
MODES = list(current.modes.mode_names())
FIRST_MODE = current.modes.first_mode

user_script.start_notifier.started.connect(lambda: None)


def prop(kind, name, value):
    return (
        f'<property type="{kind}"><name>{name}</name><value>{value}</value></property>'
    )


def variable(kind, name, props, uid=None):
    extra = f' uid="{uid}"' if uid else ""
    body = prop("string", "name", name) + "".join(props)
    return f'<variable type="{kind}"{extra}>{body}</variable>'


GOOD = [
    variable("bool", "Flag", [prop("bool", "value", "True")]),
    variable("float", "Gain", [prop("float", "value", "1.5")]),
    variable("int", "Count", [prop("int", "value", "7")]),
    variable("string", "Label", [prop("string", "value", "saved text")]),
    variable("selection", "Choice", [prop("int", "index", "2")]),
    variable("mode", "Mode", [prop("string", "value", "Second")]),
    variable(
        "keyboard",
        "Key",
        [prop("int", "scan-code", "30"), prop("bool", "is-extended", "False")],
    ),
    variable(
        "logical-device",
        "Logical",
        [prop("input_type", "input-type", "button"), prop("int", "input-id", "2")],
        uid=uid_of[("button", 2)],
    ),
    variable("osc-input", "Osc", [], uid="osc-throttle"),
    variable(
        "physical-input",
        "Stick",
        [
            prop("uuid", "device-guid", STICK),
            prop("input_type", "input-type", "axis"),
            prop("int", "input-id", "3"),
        ],
    ),
    variable(
        "vjoy",
        "Out",
        [
            prop("int", "vjoy-id", "2"),
            prop("input_type", "input-type", "button"),
            prop("int", "input-id", "5"),
        ],
    ),
    variable("int", "Gone", [prop("int", "value", "1")]),
]
MISSING_REFS = [
    variable(
        "logical-device",
        "Logical",
        [prop("input_type", "input-type", "axis"), prop("int", "input-id", "1")],
        uid="deadbeef" * 4,
    ),
    variable("osc-input", "Osc", [], uid="osc-gone"),
    variable("mode", "Mode", [prop("string", "value", "Gone Mode")]),
]
MISMATCH = [variable("int", "Flag", [prop("int", "value", "1")])]
CORRUPT = [variable("int", "Count", [prop("int", "value", "abc")])]


def script(path, name, sid, variables):
    return (
        f'<script id="{sid}">'
        + prop("path", "path", path)
        + prop("string", "name", name)
        + "".join(variables)
        + "</script>"
    )


SCRIPTS = [
    ["$F\\all_kinds.py", "Instance 1", GOOD],
    ["$F\\all_kinds.py", "Instance 2", MISSING_REFS],
    ["$F\\all_kinds.py", "Instance 3", MISMATCH],
    ["$F\\all_kinds.py", "Instance 4", CORRUPT],
    ["$F\\broken.py", "Instance 1", []],
    ["$F\\missing.py", "Instance 1", []],
    ["$F\\second.py", "Instance 1", []],
    ["$F\\syntax_bad.py", "Instance 1", []],
]


def profile_scripts_text():
    parts = []
    for n, (path, name, variables) in enumerate(SCRIPTS):
        sid = f"00000000-0000-4000-8000-{n + 1:012}"
        parts.append(script(path.replace("$F", F), name, sid, variables))
    return "<profile><scripts>" + "".join(parts) + "</scripts></profile>"


# ---- the calls -----------------------------------------------------------------------------


def V(row, name):
    return ["var", row, name]


ALL = [
    "Flag",
    "Gain",
    "Count",
    "Label",
    "Choice",
    "Mode",
    "Key",
    "Logical",
    "Osc",
    "Stick",
    "Out",
]
STEPS = [["script_count"]]
for r in range(8):
    STEPS += [
        ["script_text", r, "path"],
        ["script_text", r, "name"],
        ["script_text", r, "load_error"],
        ["script_starting", r],
        ["script_variables", r],
    ]
for n in ALL:
    STEPS += [["kind", V(0, n)], ["info", V(0, n)], ["is_valid", V(0, n)]]
for n in ["Flag", "Gain", "Count", "Label", "Choice", "Mode"]:
    STEPS += [["value", V(0, n)]]
STEPS += [
    ["range", V(0, "Gain")],
    ["range", V(0, "Count")],
    ["options", V(0, "Choice")],
    ["valid_types", V(0, "Logical")],
    ["valid_types", V(0, "Osc")],
    ["valid_types", V(0, "Stick")],
    ["valid_types", V(0, "Out")],
    ["key_name", V(0, "Key")],
    ["ld_label", V(0, "Logical")],
    ["ld_shown", V(0, "Logical")],
    ["osc_choices", V(0, "Osc")],
    ["osc_is_missing", V(0, "Osc")],
    ["osc_uid", V(0, "Osc")],
    ["virtual_type", V(0, "Out")],
    ["virtual_input_id", V(0, "Out")],
    ["vjoy_id", V(0, "Out")],
    # a class that has no such property
    ["range", V(0, "Flag")],
    ["options", V(0, "Flag")],
    ["valid_types", V(0, "Flag")],
    ["osc_uid", V(0, "Flag")],
    ["osc_is_missing", V(0, "Flag")],
    ["osc_choices", V(0, "Flag")],
    ["ld_shown", V(0, "Flag")],
    ["virtual_type", V(0, "Flag")],
    ["virtual_input_id", V(0, "Flag")],
    ["vjoy_id", V(0, "Flag")],
    ["info", ["var", 99, "Flag"]],
    # instance 2: references the Logical Device and OSC no longer have
    ["is_valid", V(1, "Logical")],
    ["is_valid", V(1, "Osc")],
    ["is_valid", V(1, "Mode")],
    ["ld_shown", V(1, "Logical")],
    ["osc_is_missing", V(1, "Osc")],
    ["osc_choices", V(1, "Osc")],
    ["value", V(1, "Mode")],
    ["set_osc_uid", V(1, "Osc"), "osc-fire"],
    ["osc_is_missing", V(1, "Osc")],
    ["ld_choose", V(1, "Logical"), "axis", 2],
    ["is_valid", V(1, "Logical")],
    ["set_value", V(1, "Mode"), {"t": "str", "v": "Second"}],
    # values
    ["set_value", V(0, "Flag"), {"t": "bool", "v": True}],
    ["set_value", V(0, "Flag"), {"t": "bool", "v": False}],
    ["set_value", V(0, "Gain"), {"t": "float", "v": 9.9}],
    ["set_value", V(0, "Gain"), {"t": "int", "v": -5}],
    ["set_value", V(0, "Gain"), {"t": "float", "v": 0.25}],
    ["set_value", V(0, "Gain"), {"t": "int", "v": 1}],
    ["set_value", V(0, "Gain"), {"t": "str", "v": "x"}],
    ["value", V(0, "Gain")],
    ["set_value", V(0, "Count"), {"t": "int", "v": 99}],
    ["set_value", V(0, "Count"), {"t": "int", "v": -4}],
    ["set_value", V(0, "Count"), {"t": "int", "v": 7}],
    ["set_value", V(0, "Count"), {"t": "float", "v": 3.5}],
    ["is_valid", V(0, "Count")],
    ["set_value", V(0, "Count"), {"t": "int", "v": 4}],
    ["set_value", V(0, "Label"), {"t": "str", "v": ""}],
    ["is_valid", V(0, "Label")],
    ["set_value", V(0, "Label"), {"t": "str", "v": "new text"}],
    ["set_value", V(0, "Choice"), {"t": "str", "v": "c"}],
    ["set_value", V(0, "Choice"), {"t": "str", "v": "zzz"}],
    ["value", V(0, "Choice")],
    ["set_value", V(0, "Mode"), {"t": "str", "v": "Nope"}],
    ["is_valid", V(0, "Mode")],
    ["set_value", V(0, "Mode"), {"t": "str", "v": "Default"}],
    # keys
    ["set_key", V(0, "Key"), [57, 0]],
    ["key_name", V(0, "Key")],
    ["set_key", V(0, "Key"), [75, 1]],
    ["key_name", V(0, "Key")],
    ["set_key", V(0, "Key"), [153, 0]],
    ["key_name", V(0, "Key")],
    # logical device
    ["ld_choose", V(0, "Logical"), "axis", 2],
    ["ld_label", V(0, "Logical")],
    ["ld_choose", V(0, "Logical"), "hat", 1],
    ["ld_shown", V(0, "Logical")],
    ["ld_choose", V(0, "Logical"), "axis", 99],
    ["ld_shown", V(0, "Logical")],
    ["ld_label", V(0, "Logical")],
    ["is_valid", V(0, "Logical")],
    ["ld_choose", V(0, "Logical"), "nope", 1],
    ["ld_choose", V(0, "Logical"), "button", 1],
    # OSC
    ["set_osc_uid", V(0, "Osc"), "osc-fire"],
    ["osc_uid", V(0, "Osc")],
    ["osc_is_missing", V(0, "Osc")],
    ["set_osc_uid", V(0, "Osc"), "osc-nope"],
    ["osc_is_missing", V(0, "Osc")],
    ["is_valid", V(0, "Osc")],
    ["set_osc_uid", V(0, "Osc"), ""],
    ["osc_uid", V(0, "Osc")],
    ["set_osc_uid", V(0, "Osc"), "osc-alpha"],
    # physical input
    ["set_physical", V(0, "Stick"), STICK.upper(), "button", 4],
    ["set_physical", V(0, "Stick"), "{" + STICK + "}", "axis", 1],
    ["set_physical", V(0, "Stick"), "zz", "axis", 1],
    ["set_physical", V(0, "Stick"), STICK, "nope", 1],
    ["set_physical", V(0, "Stick"), STICK, "hat", 2],
    ["is_valid", V(0, "Stick")],
    ["set_physical", V(0, "Stick"), STICK, "button", 6],
    ["canonical_input_type", "Button"],
    ["canonical_input_type", "nope"],
    # vJoy input
    ["set_virtual_type", V(0, "Out"), "axis"],
    ["virtual_type", V(0, "Out")],
    ["set_virtual_type", V(0, "Out"), "hat"],
    ["is_valid", V(0, "Out")],
    ["set_virtual_type", V(0, "Out"), "nope"],
    ["set_virtual_type", V(0, "Out"), "button"],
    ["set_virtual_input_id", V(0, "Out"), 7],
    ["virtual_input_id", V(0, "Out")],
    ["set_vjoy_id", V(0, "Out"), 3],
    ["vjoy_id", V(0, "Out")],
    # the list: add, name, index, rename, remove
    ["add_script", "$F\\second.py"],
    ["script_count"],
    ["index_of", "$F\\second.py", "Instance 2"],
    ["index_of", "$F\\second.py", "Instance 9"],
    ["rename_script", "$F\\second.py", "Instance 2", "Zed"],
    ["rename_script", "$F\\second.py", "Zed", "Instance 1"],
    ["rename_script", "$F\\second.py", "Nobody", "Other"],
    ["set_value", V(7, "Name"), {"t": "str", "v": "typed"}],
    ["set_value", V(7, "Count"), {"t": "int", "v": 2}],
    ["add_script", "$F\\second.py"],
    ["add_script", "$F\\nothing.py"],
    ["add_script", "$F\\broken.py"],
    ["remove_script", "$F\\second.py", "Instance 1"],
    ["remove_script", "$F\\second.py", "Instance 77"],
    ["remove_script", "$F\\all_kinds.py", "Instance 3"],
    ["script_count"],
]


def enc(value):
    if isinstance(value, bool):
        return {"t": "bool", "v": value}
    if isinstance(value, int):
        return {"t": "int", "v": value}
    if isinstance(value, float):
        return {"t": "float", "v": value}
    if isinstance(value, str):
        return {"t": "str", "v": value}
    if value is None:
        return None
    if isinstance(value, (list, tuple)):
        return [enc(v) for v in value]
    return {"t": "other", "v": str(value)}


def dec(arg):
    if isinstance(arg, dict):
        return arg["v"]
    return arg


def element_json(node):
    children = list(node)
    return [
        node.tag,
        [[k, v] for k, v in node.attrib.items()],
        [element_json(c) for c in children] if children else (node.text or ""),
    ]


sid_names = {}


def norm_text(text):
    text = text.replace(F, "$F")
    text = re.sub(r" at 0x[0-9A-Fa-f]+", "", text)
    return text


def norm_json(value):
    if isinstance(value, str):
        text = norm_text(value)
        if re.fullmatch(r"[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[0-9a-f]{4}-[0-9a-f]{12}", text):
            return sid_names.setdefault(text, f"SID{len(sid_names) + 1}")
        return text
    if isinstance(value, list):
        return [norm_json(v) for v in value]
    return value


def main():
    mgr = profile.ScriptManager(current)
    backend = rust_install._ScriptsBackend(manager=lambda: mgr)
    mgr.from_xml(ET.fromstring(profile_scripts_text()))

    def settle():
        for s in mgr.scripts:
            s.load_error  # waits for a start still going

    def state():
        out = []
        for r in range(backend.script_count()):
            names = []
            for h in backend.script_variables(r):
                names.append(backend.info(h)[1])
            out.append(
                {
                    "path": norm_text(backend.script_text(r, "path")),
                    "name": backend.script_text(r, "name"),
                    "load_error": norm_text(backend.script_text(r, "load_error")),
                    "starting": backend.script_starting(r),
                    "vars": names,
                }
            )
        return {
            "rows": out,
            "xml": norm_json(element_json(mgr.to_xml())),
        }

    def handle(spec):
        _, row, name = spec
        for h in backend.script_variables(row):
            if backend.info(h)[1] == name:
                return h
        raise KeyError(f"no variable {name} in row {row}")

    initial_now = state()
    settle()
    initial = state()
    results = []
    last_after = [initial]
    for step in STEPS:
        method, args = step[0], step[1:]
        call = []
        for a in args:
            if isinstance(a, list) and a and a[0] == "var":
                try:
                    call.append(handle(a))
                except Exception:  # a row that is not there: an unknown handle
                    call.append(10**6)
            elif isinstance(a, dict):
                call.append(dec(a))
            elif isinstance(a, str):
                call.append(a.replace("$F", F))
            else:
                call.append(a)
        try:
            answer = getattr(backend, method)(*call)
            if method == "script_variables":
                answer = [backend.info(h)[1] for h in answer]
            if method == "kind":
                answer = int(answer)
            result = {"ok": enc(answer) if method == "value" else norm_json(plain(answer))}
        except Exception as e:  # noqa: BLE001
            text = e.value if hasattr(e, "value") else str(e)
            result = {"error": [type(e).__name__, norm_text(str(text))]}
        now = state()
        settle()
        after = state()
        entry = {"step": step, "result": result}
        # `now` only when the page showed other than it does once the starts ended; `after`
        # only when it differs from the step before (the first one from `initial`).
        if now != after:
            entry["now"] = now
        if after != last_after[0]:
            entry["after"] = after
        last_after[0] = after
        results.append(entry)

    layout = {
        "vk": {str(k): v for k, v in LAYOUT_VK.items()},
        "text": {str(k): v for k, v in LAYOUT_TEXT.items()},
    }
    doc = {
        "modes": MODES,
        "first_mode": FIRST_MODE,
        "controls": CONTROLS,
        "osc_inputs": OSC_INPUTS,
        "layout": layout,
        "scripts": [[p, n, v] for p, n, v in SCRIPTS],
        "profile_scripts": profile_scripts_text().replace(F, "$F"),
        "initial_now": initial_now,
        "initial": initial,
        "steps": results,
    }
    OUT.write_text(
        json.dumps(doc, separators=(",", ":"), ensure_ascii=False), encoding="utf-8"
    )
    assert not [t for t in threading.enumerate() if "hook" in t.name.lower()]
    sys.stdout.write(f"wrote {OUT} ({len(results)} steps)\n")
    sys.stdout.flush()


def plain(value):
    return json.loads(json.dumps(value, default=str))


status = 0
try:
    main()
except BaseException:  # noqa: BLE001
    import traceback

    traceback.print_exc()
    status = 1
finally:
    sys.stdout.flush()
    sys.stderr.flush()
    os._exit(status)
