# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Expected results for the Rust layout pages' profile questions (J2 wave 3, PG-P).

python test/golden_files/make_layout_profile_expected.py <repo root> <out.json>

Runs `gremlin.ui.rust_install._LayoutProfileBackend` (the Python the Rust
`RustLayoutProfile` replaces, native/crates/ui/src/backends/layout_profile.rs) over
profile fixtures, with the program's state faked as the usages generator fakes it
(native/crates/core/src/usages/testdata/make_usages_expected.py, its SCENARIOS and
`install`), through scripted calls. Each call's answer (or the exception class and
`str(exc)` it raised) and the profile's XML text afterwards are recorded; `uuid.uuid4`
counts from 1 after the profile was loaded (the Rust test sets the same id source).

A key crosses as [device guid, type name, id, mode]; a keyboard key's id is the page's
`key_id` (scan code, extended flag in bit 16)."""

import json
import os
import pathlib
import sys
import uuid

ROOT = pathlib.Path(sys.argv[1]).resolve()
OUT = pathlib.Path(sys.argv[2]).resolve()
# One child process per faked program state: the program's own caches (what an output
# can't send) keep an earlier state's answers inside one process.
GROUPS = {
    "partly": [
        "reads",
        "edits",
        "drafts",
        "summaries_partly",
        "summaries_mixed",
        "notes",
        "no_profile",
    ],
    "everything_there": ["summaries_everything_there"],
    "nothing_there": ["summaries_nothing_there"],
}
if len(sys.argv) == 3:
    sys.path.insert(0, str(ROOT / "test"))
    import proc_tree  # type: ignore[import-not-found]

    merged: dict = {}
    for group in GROUPS:
        part = OUT.with_suffix(f".{group}.tmp")
        done = proc_tree.run(
            [sys.executable, __file__, str(ROOT), str(part), group],
            cwd=ROOT,
            timeout=600,
        )
        if done.returncode:
            raise SystemExit(done.stderr.decode("utf-8", errors="replace"))
        data = json.loads(part.read_text(encoding="utf-8"))
        part.unlink()
        merged.setdefault("scenarios", data["scenarios"])
        merged.setdefault("key_names", data["key_names"])
        merged.setdefault("runs", []).extend(data["runs"])
    OUT.write_text(json.dumps(merged, indent=1, ensure_ascii=False), encoding="utf-8")
    print("done", [(r["name"], len(r["steps"])) for r in merged["runs"]])
    sys.exit(0)
ONLY = GROUPS[sys.argv[3]]
USAGES = ROOT / "native/crates/core/src/usages/testdata/make_usages_expected.py"

source = USAGES.read_text(encoding="utf-8").split("\ndef main() -> None:")[0]
source = source.replace(
    "ROOT = pathlib.Path(sys.argv[1]).resolve()", f"ROOT = pathlib.Path({str(ROOT)!r})"
)
shared: dict = {"__name__": "usages_gen"}
exec(compile(source, str(USAGES), "exec"), shared)  # noqa: S102

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

import gremlin.profile  # noqa: E402
from gremlin import shared_state  # noqa: E402
from gremlin.ui import rust_install  # noqa: E402

STICK = "11111111-1111-4111-8111-111111111111"
THROTTLE = "22222222-2222-4222-8222-222222222222"
PANEL = "33333333-3333-4333-8333-333333333333"
LOGICAL = "f0af472f-8e17-493b-a1eb-7333ee8543f2"
KEYBOARD = "6f1d2b61-d5a0-11cf-bfc7-444553540000"
UNKNOWN = "44444444-4444-4444-8444-444444444444"
EXT_KEY = 42 | 0x10000


def key(guid, kind, number, mode="Default"):
    return [guid, kind, number, mode]


_n = [0]


def counted_uuid4():
    _n[0] += 1
    return uuid.UUID(f"00000000-0000-4000-8000-{_n[0]:012d}")


# ---- the scripts ----------------------------------------------------------------------

READS = [
    ["has_profile", []],
    ["editing_locked", []],
    ["mode_names", []],
    ["device_bound_modes", [STICK]],
    ["device_bound_modes", [THROTTLE]],
    ["device_bound_modes", [UNKNOWN]],
    ["find_input", [STICK, "button", 1, "Default"]],
    ["find_input", [STICK, "button", 1, "Alt"]],
    ["find_input", [STICK, "button", 9, "Default"]],
    ["find_input", [THROTTLE, "hat", 1, "Alt two"]],
    ["find_input", [KEYBOARD, "key", EXT_KEY, "Default"]],
    ["find_input", [KEYBOARD, "key", 42, "Default"]],
    ["find_input", [UNKNOWN, "button", 1, "Default"]],
    ["sequence_count", [key(STICK, "button", 1)]],
    ["sequence_count", [key(STICK, "button", 9)]],
    ["device_inputs", [STICK]],
    ["device_inputs", [THROTTLE]],
    ["device_inputs", [KEYBOARD]],
    ["device_inputs", [UNKNOWN]],
    ["snapshot", [key(STICK, "button", 1)]],
    ["snapshot", [key(STICK, "button", 9)]],
    ["snapshot", [key(KEYBOARD, "key", EXT_KEY)]],
    # the pages' notes (Keyboard's item_note, Device Bindings' item_note and sequence_leaves)
    ["item_note", [key(STICK, "button", 1), None]],
    ["item_note", [key(STICK, "button", 1), [0]]],
    ["item_note", [key(STICK, "button", 1), [3]]],
    ["item_note", [key(STICK, "button", 1), []]],
    ["item_note", [key(THROTTLE, "axis", 1), None]],
    ["item_note", [key(KEYBOARD, "key", EXT_KEY), None]],
    ["item_note", [key(STICK, "button", 9), None]],
    ["item_note", [None, None]],
    ["sequence_leaves", [key(STICK, "button", 1), 0]],
    ["sequence_leaves", [key(THROTTLE, "axis", 2), 0]],
    ["sequence_leaves", [key(THROTTLE, "axis", 2), 4]],
    ["sequence_leaves", [key(STICK, "button", 9), 0]],
]

EDITS = [
    # create, then an empty input has a snapshot of no actions (KBD-REDO-LAST-ACTION)
    ["create_input", [STICK, "button", 9, "Combat"]],
    ["create_input", [STICK, "button", 9, "Combat"]],
    ["create_input", [UNKNOWN, "axis", 3, "Default"]],
    ["create_input", [KEYBOARD, "key", 30 | 0x10000, "Default"]],
    ["snapshot", [key(STICK, "button", 9, "Combat")]],
    ["snapshot", [key(KEYBOARD, "key", 30 | 0x10000)]],
    ["device_inputs", [STICK]],
    ["device_inputs", [UNKNOWN]],
    # Undo of the last action's Delete keeps the input
    ["$snapshot_as", ["first", key(STICK, "button", 1)]],
    ["remove_binding", [key(STICK, "button", 1), 0]],
    ["find_input", [STICK, "button", 1, "Default"]],
    ["snapshot", [key(STICK, "button", 1)]],
    ["sequence_count", [key(STICK, "button", 1)]],
    ["restore_input", [key(STICK, "button", 1), "$first", True]],
    ["restore_input", [key(STICK, "button", 1), "$first", False]],
    ["snapshot", [key(STICK, "button", 1)]],
    ["restore_input", [key(STICK, "button", 1), "$first", False]],
    # an input with no actions, restored from "no actions": taken out
    ["restore_input", [key(STICK, "button", 9, "Combat"), None, False]],
    ["find_input", [STICK, "button", 9, "Combat"]],
    # a mode that is not there, a copy that cannot be read
    ["restore_input", [key(STICK, "button", 1, "Gone"), "$first", False]],
    [
        "restore_input",
        [key(STICK, "button", 1), {"input": "<input/>", "actions": []}, False],
    ],
    [
        "restore_input",
        [
            key(STICK, "button", 1),
            {"input": "<input/>", "actions": ["<action/>"]},
            True,
        ],
    ],
    # another input's snapshot into a key
    ["$snapshot_as", ["second", key(THROTTLE, "axis", 1)]],
    ["restore_input", [key(THROTTLE, "axis", 2), "$second", False]],
    ["snapshot", [key(THROTTLE, "axis", 2)]],
    ["remove_binding", [key(THROTTLE, "axis", 2), 3]],
    ["remove_binding", [key(THROTTLE, "axis", 2), 0]],
    ["remove_binding", [key(STICK, "button", 77), 0]],
    ["sequence_count", [key(THROTTLE, "axis", 2)]],
    # drop
    ["drop_inputs", [THROTTLE, [key(THROTTLE, "axis", 1), key(THROTTLE, "axis", 99)]]],
    ["device_inputs", [THROTTLE]],
    ["drop_inputs", [THROTTLE, []]],
    ["drop_inputs", [PANEL, [key(PANEL, "button", 3), key(STICK, "button", 2, "Alt")]]],
    ["device_inputs", [PANEL]],
    ["find_input", [STICK, "button", 2, "Alt"]],
]

DRAFTS = [
    ["draft_state", []],
    ["draft_discard", []],
    # a draft of every binding, then OK writes it
    ["draft_open", [key(STICK, "button", 1), None, key(STICK, "button", 1), False]],
    ["draft_state", []],
    ["draft_commit", [key(STICK, "button", 1), None]],
    ["draft_state", []],
    ["sequence_count", [key(STICK, "button", 1)]],
    # the same draft cannot be committed twice
    ["draft_commit", [key(STICK, "button", 1), None]],
    # the binding at an index, blank (a new action) and OK at the end
    ["draft_open", [key(STICK, "button", 1), 0, key(STICK, "button", 1), False]],
    ["draft_commit", [key(STICK, "button", 1), 0]],
    ["draft_open", [key(STICK, "button", 1), None, key(STICK, "button", 1), True]],
    ["draft_state", []],
    ["draft_commit", [key(STICK, "button", 1), -1]],
    ["sequence_count", [key(STICK, "button", 1)]],
    # Cancel throws it away
    ["draft_open", [key(STICK, "button", 1), None, key(STICK, "button", 1), True]],
    ["draft_discard", []],
    ["draft_state", []],
    ["draft_discard", []],
    # an input that is not there yet: a draft of the key alone, made at OK
    ["draft_open", [None, None, key(STICK, "button", 20), False]],
    ["draft_commit", [key(STICK, "button", 20), None]],
    ["create_input", [STICK, "button", 20, "Default"]],
    ["draft_commit", [key(STICK, "button", 20), None]],
    ["draft_open", [None, None, key(STICK, "button", 20), False]],
    ["draft_commit", [key(STICK, "button", 20), -1]],
    ["sequence_count", [key(STICK, "button", 20)]],
    ["draft_discard", []],
    # reopen over what OK wrote; an input that is not there
    ["draft_reopen", [key(STICK, "button", 1), 1]],
    ["draft_discard", []],
    ["draft_reopen", [key(STICK, "button", 1), None]],
    ["draft_discard", []],
    ["draft_reopen", [key(STICK, "button", 55), None]],
    # the input changed while the pane was open: OK is refused, the draft stays open
    ["draft_open", [key(STICK, "button", 1), None, key(STICK, "button", 1), False]],
    ["remove_binding", [key(STICK, "button", 1), 0]],
    ["draft_commit", [key(STICK, "button", 1), None]],
    ["draft_state", []],
    ["$mode_renamed", ["Default", "Main"]],
    ["draft_discard", []],
    ["draft_state", []],
    # a keyboard key's draft
    [
        "draft_open",
        [key(KEYBOARD, "key", EXT_KEY), None, key(KEYBOARD, "key", EXT_KEY), False],
    ],
    ["draft_commit", [key(KEYBOARD, "key", EXT_KEY), None]],
    ["sequence_count", [key(KEYBOARD, "key", EXT_KEY)]],
]

NO_PROFILE = [
    ["has_profile", []],
    ["mode_names", []],
    ["device_bound_modes", [STICK]],
    ["find_input", [STICK, "button", 1, "Default"]],
    ["create_input", [STICK, "button", 1, "Default"]],
    ["sequences", [key(STICK, "button", 1)]],
    ["leaves", [key(STICK, "button", 1)]],
    ["scan", [key(STICK, "button", 1)]],
    ["sequence_count", [key(STICK, "button", 1)]],
    ["snapshot", [key(STICK, "button", 1)]],
    ["restore_input", [key(STICK, "button", 1), None, False]],
    ["remove_binding", [key(STICK, "button", 1), 0]],
    ["device_inputs", [STICK]],
    ["drop_inputs", [STICK, [key(STICK, "button", 1)]]],
    ["draft_open", [key(STICK, "button", 1), None, key(STICK, "button", 1), False]],
    ["draft_reopen", [key(STICK, "button", 1), None]],
    ["draft_state", []],
    ["draft_commit", [key(STICK, "button", 1), None]],
    ["draft_discard", []],
]


def load(path):
    profile = gremlin.profile.Profile(bind=False)
    shared_state.current_profile = profile
    profile.from_xml(ROOT / path)
    return profile


def keys_of(profile):
    backend = rust_install._LayoutProfileBackend(lambda: profile)
    out = []
    for guid in profile.inputs:
        out.extend(backend.device_inputs(str(guid)))
    return out


def jsonable(value):
    if isinstance(value, tuple):
        return [jsonable(v) for v in value]
    if isinstance(value, list):
        return [jsonable(v) for v in value]
    if isinstance(value, dict):
        return {str(k): jsonable(v) for k, v in value.items()}
    return value


def as_python(value):
    """A key list as the tuple the Rust side hands over; lists of keys stay lists."""
    if (
        isinstance(value, list)
        and len(value) == 4
        and isinstance(value[0], str)
        and isinstance(value[1], str)
        and isinstance(value[2], int)
    ):
        return tuple(value)
    if isinstance(value, list):
        return [as_python(v) for v in value]
    return value


def run(profile, steps, xml=True):
    """Runs the steps over a backend; each step's answer, the pane's mode and the XML."""
    box = {"profile": profile}
    backend = rust_install._HardwareBackend(lambda: box["profile"])
    held = {}
    out = []
    _n[0] = 0
    for name, args in steps:
        args = [
            held.get(a[1:]) if isinstance(a, str) and a.startswith("$") else a
            for a in args
        ]
        entry = {"call": name, "args": args}
        try:
            if name == "$snapshot_as":
                held[args[0]] = json.loads(backend.snapshot(tuple(args[1])))
                result = None
            elif name == "$mode_renamed":
                backend.mode_renamed(*args)
                result = None
            else:
                call = [as_python(a) for a in args]
                if name == "restore_input" and call[1] is not None:
                    call[1] = json.dumps(call[1])
                result = getattr(backend, name)(*call)
            entry["result"] = jsonable(result)
        except Exception as exc:  # noqa: BLE001
            entry["raise"] = [type(exc).__name__, str(exc)]
        if name == "snapshot" and "result" in entry and entry["result"] is not None:
            entry["result"] = json.loads(entry["result"])
        shadow = backend.pane_shadow
        entry["pane_mode"] = None if shadow is None else str(shadow.mode)
        if xml and box["profile"] is not None:
            entry["xml"] = box["profile"]._xml_text()
        out.append(entry)
    return out


def call_steps(keys, calls):
    return [[c, [k]] for k in keys + [None] for c in calls]


def main():
    uuid.uuid4 = counted_uuid4
    runs = []
    scenarios = shared["SCENARIOS"]

    def add(name, path, scenario, steps_of, xml=True):
        if name not in ONLY:
            return
        spec = scenarios[scenario]
        profile = load(path)
        shared["install"](spec)
        steps = steps_of(profile)
        runs.append(
            {
                "name": name,
                "profile": path,
                "scenario": scenario,
                "steps": run(profile, steps, xml),
            }
        )

    mixed = "test/golden_files/profile/devices_mixed.xml"
    allx = "test/golden_files/profile/actions_all.xml"
    add("reads", mixed, "partly", lambda p: READS)
    add("edits", mixed, "partly", lambda p: EDITS)
    add("drafts", mixed, "partly", lambda p: DRAFTS)
    for scenario in scenarios:
        add(
            f"summaries_{scenario}",
            allx,
            scenario,
            lambda p: (
                call_steps(keys_of(p), ["sequences", "leaves", "scan"])
                + [
                    ["sequences", [key(STICK, "button", 99)]],
                    ["scan", [key(UNKNOWN, "hat", 1)]],
                ]
            ),
            xml=False,
        )
    add(
        "summaries_mixed",
        mixed,
        "partly",
        lambda p: call_steps(keys_of(p), ["sequences", "leaves", "scan"]),
        xml=False,
    )
    add(
        "notes",
        "native/crates/core/src/binding_summary/testdata/shapes.xml",
        "partly",
        lambda p: [
            step
            for k in keys_of(p)
            for step in (
                ["item_note", [k, None]],
                ["item_note", [k, [0]]],
                ["item_note", [k, [1]]],
                ["sequence_leaves", [k, 0]],
                ["sequence_leaves", [k, 1]],
            )
        ],
        xml=False,
    )
    if "no_profile" in ONLY:
        runs.append(
            {
                "name": "no_profile",
                "profile": None,
                "scenario": "partly",
                "steps": run(None, NO_PROFILE),
            }
        )
    result = {
        "scenarios": scenarios,
        "key_names": shared["key_names"](),
        "runs": runs,
    }
    OUT.write_text(json.dumps(result, indent=1, ensure_ascii=False), encoding="utf-8")


try:
    main()
except BaseException:
    import traceback

    traceback.print_exc()
    sys.stdout.flush()
    os._exit(1)
sys.stdout.flush()
os._exit(0)
