# SPDX-License-Identifier: GPL-3.0-only
# ruff: noqa: ANN401
"""Computes the expected Search rows for the Rust usages tests (Stage F groundwork).

    <Poetry venv python> make_usages_expected.py <repo root>

(run with a temporary USERPROFILE; it sets one itself). For each profile fixture and
each scenario (what the program knows now, faked where the Python tests fake it)
it runs gremlin.usages.iter_usages over the profile and gremlin.usages.find for a query
built from every distinct target, and writes expected.json next to this file: the Rust
`usages` module must give the same rows and the same finds, exactly."""

import json
import os
import pathlib
import sys
import tempfile
from types import SimpleNamespace
from typing import Any

ROOT = pathlib.Path(sys.argv[1]).resolve()
HERE = ROOT / "native/crates/core/src/usages/testdata"
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="usages-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

import gremlin.profile  # noqa: E402
from gremlin import (  # noqa: E402
    binding_edit,
    device_aliases,
    logical_device,
    osc_persist,
    shared_state,
    usages,
)
from gremlin.modules import ids, output  # noqa: E402
from gremlin.types import InputType  # noqa: E402

STICK = "11111111-1111-4111-8111-111111111111"
OSC_DEFAULT = "296f02b125fa584ea2f77f94cd8de38d"

FULL_VJOY = {
    "listed": True,
    "claim": {
        "buttons": [1, 2, 3, 4, 5, 6, 7, 8],
        "axes": [1, 2, 3],
        "hats": [1],
        "friendly": {"button:2": "Fire", "button:3": "Gear"},
    },
    "driver": {
        "axes": [1, 2, 3, 4, 5, 6, 7, 8],
        "buttons": list(range(1, 33)),
        "hats": [1, 2],
    },
}
LOGICAL = [
    {"type": t, "id": i, "uid": f"ld-{t}-{i}"}
    for t in ("axis", "button", "hat")
    for i in range(1, 4)
]
OSC_INPUTS = [
    {"uid": "osc-fire", "type": "button", "id": 4, "label": "/fire"},
    {"uid": "osc-throttle", "type": "axis", "id": 2, "label": "/throttle"},
]
NAMES = {
    "11111111111141118111111111111111": "Left Stick",
    "22222222222242228222222222222222": "Throttle",
}

SCENARIOS = {
    "everything_there": {
        "vjoy": {"1": FULL_VJOY, "5": dict(FULL_VJOY)},
        "vjoy_names": {"1": "Gremlin vJoy 1"},
        "xbox": {"count": 4, "available": True},
        "osc": {"enabled": True, "targets": [OSC_DEFAULT], "inputs": OSC_INPUTS},
        "logical": LOGICAL,
        "files": [],
        "unplugged": [],
        "device_names": NAMES,
    },
    "nothing_there": {
        "vjoy": {"1": {"listed": False}},
        "vjoy_names": {},
        "xbox": {"count": 1, "available": False},
        "osc": {"enabled": False, "targets": [], "inputs": []},
        "logical": [],
        "files": [],
        "unplugged": [STICK],
        "device_names": {},
    },
    "partly": {
        "vjoy": {
            "1": {
                "listed": True,
                "claim": {
                    "buttons": [1, 2, 3, 10, 11, 12, 20],
                    "axes": [1],
                    "hats": [],
                    "friendly": {},
                },
                "driver": {"axes": [1, 2], "buttons": list(range(1, 16)), "hats": [1]},
            }
        },
        "vjoy_names": {},
        "xbox": {"count": 2, "available": True},
        "osc": {"enabled": False, "targets": [OSC_DEFAULT], "inputs": OSC_INPUTS},
        "logical": [
            {"type": "button", "id": 1, "uid": ""},
            {"type": "button", "id": 2, "uid": "x"},
        ],
        "files": [],
        "unplugged": [],
        "device_names": {"22222222222242228222222222222222": "Throttle"},
    },
}

# (profile path, scenarios to run it under)
PROFILES = [
    ("test/golden_files/profile/actions_all.xml", list(SCENARIOS)),
    ("test/golden_files/profile/devices_mixed.xml", ["partly"]),
    ("test/golden_files/profile/empty.xml", ["partly"]),
    ("native/crates/core/src/health/testdata/macro_osc.xml", ["everything_there"]),
    ("native/crates/core/tests/testdata/profile_script_variable.xml", ["partly"]),
    ("native/crates/core/src/usages/testdata/usages_extra.xml", list(SCENARIOS)),
    ("native/crates/core/src/usages/testdata/usages_xbox_default.xml", ["partly"]),
    ("test/unit/xml/profile_realistic.xml", ["partly"]),
    ("test/unit/xml/profile_simple.xml", ["partly"]),
    ("test/unit/xml/profile_hierarchy.xml", ["partly"]),
    ("test/unit/xml/profile_mode_hierarchy.xml", ["partly"]),
    ("test/unit/xml/profile_parent_before_child.xml", ["partly"]),
]


def guid_key(value: Any) -> str:
    return ids.guid_key(value)


def install(spec: dict) -> None:
    vjoy = spec["vjoy"]
    output.watch_cant_send = lambda: None
    output._refresh_claims = lambda force=False: None
    output._vjoy_off = {int(k) for k, v in vjoy.items() if not v["listed"]}
    output._vjoy_claims = {int(k): v["claim"] for k, v in vjoy.items() if v["listed"]}
    output._vjoy_names = {int(k): v for k, v in spec["vjoy_names"].items()}

    def driver_ids(vid: Any) -> dict:
        v = vjoy.get(str(int(vid)))
        empty = {"axes": set(), "buttons": set(), "hats": set()}
        if not v or not v["listed"]:
            return empty
        return {k: set(v["driver"][k]) for k in ("axes", "buttons", "hats")}

    output.vjoy_driver_ids = driver_ids
    output.xbox_pad_count = lambda: spec["xbox"]["count"]
    output.xbox_available = lambda: spec["xbox"]["available"]
    output.xbox_modules = lambda: {}
    output.osc_settings = lambda: (
        {"output_enabled": spec["osc"]["enabled"]},
        [{"id": t} for t in spec["osc"]["targets"]],
    )
    from gremlin.osc_rows import OscRows

    osc_loaded = OscRows()
    osc_loaded.load_dict({"inputs": spec["osc"].get("inputs", [])})
    osc_persist.osc_rows = lambda: osc_loaded
    controls = spec["logical"]

    def by_uid(self: Any, uid: str) -> Any:
        for c in controls:
            if c["uid"] == uid:
                return logical_device.LogicalDevice.Input.Identifier(
                    InputType.to_enum(c["type"]), c["id"]
                )
        return None

    def uid_of(self: Any, input_type: Any, input_id: Any) -> Any:
        for c in controls:
            if InputType.to_enum(c["type"]) == input_type and c["id"] == input_id:
                return c["uid"]
        return None

    def exists(self: Any, ident: Any) -> bool:
        return uid_of(self, ident.type, ident.id) is not None

    cls = logical_device.LogicalDevice
    cls.identifier_of_uid = by_uid
    cls.uid_of = uid_of
    cls.exists = exists
    cls.__getitem__ = lambda self, ident: SimpleNamespace(label="control")
    names = spec["device_names"]
    device_aliases.shown_name = lambda uid: names.get(guid_key(uid), "")
    binding_edit.device_name = lambda guid, profile=None: str(
        getattr(guid, "uuid", guid)
    )


def key_names() -> dict:
    from gremlin import keyboard

    found = {}
    for scan in range(1, 0x80):
        for extended in (False, True):
            try:
                found[f"{scan},{extended}"] = keyboard.key_from_code(
                    scan, extended
                ).name
            except Exception:  # noqa: BLE001 - a scan code with no key
                pass
    return found


def id_json(value: Any) -> Any:
    if isinstance(value, (tuple, list)):
        return [int(value[0]), bool(value[1])]
    if isinstance(value, bool):
        return value
    if isinstance(value, int):
        return value if abs(value) < 2**63 else str(value)
    return str(value)


def usage_json(u: Any) -> dict:
    return {
        "device_guid": u.device_guid,
        "device_name": u.device_name,
        "mode": u.mode,
        "input_type": u.input_type,
        "input_id": id_json(u.input_id),
        "input_label": u.input_label,
        "binding_index": u.binding_index,
        "role": u.role,
        "text": u.text,
        "path": list(u.path),
        "not_found": u.not_found,
        "why": u.why,
        "action_tag": u.action_tag,
        "own": u.own,
        "texts": list(u.texts),
    }


def target_json(target: Any) -> list:
    return [id_json(x) if isinstance(x, (tuple, list)) else x for x in target]


def queries_for(target: Any, guid_of: dict) -> list:
    """The queries that should find a use of this target (plus broader ones)."""
    kind = target[0]
    queries = []
    if kind == "mode":
        queries.append({"kind": "mode", "mode": target[1]})
    elif kind == "action":
        queries.append({"kind": "action", "action_tag": target[1]})
    elif kind == "profile":
        queries.append({"kind": "profile", "output_key": target[1]})
    elif kind == "input":
        guid = guid_of.get(target[1], target[1])
        queries.append({"kind": "input", "device_guid": guid})
        queries.append({"kind": "input", "device_guid": guid, "input_type": target[2]})
        queries.append(
            {
                "kind": "input",
                "device_guid": guid,
                "input_type": target[2],
                "input_id": id_json(target[3]),
            }
        )
    elif kind == "vjoy":
        queries.append({"kind": "output", "output": "vjoy", "output_id": target[1]})
        queries.append(
            {
                "kind": "output",
                "output": "vjoy",
                "output_id": target[1],
                "input_type": target[2],
                "input_id": target[3],
            }
        )
    elif kind == "xbox":
        queries.append({"kind": "output", "output": "xbox", "output_id": target[1]})
        queries.append(
            {
                "kind": "output",
                "output": "xbox",
                "output_id": target[1],
                "input_id": target[2],
            }
        )
    elif kind == "osc-out":
        queries.append({"kind": "output", "output": "osc", "output_key": target[1]})
        queries.append(
            {
                "kind": "output",
                "output": "osc",
                "output_key": target[1],
                "input_id": target[2],
            }
        )
    elif kind == "mouse":
        queries.append({"kind": "output", "output": "mouse"})
        queries.append({"kind": "output", "output": "mouse", "input_id": target[1]})
    return queries


def to_query(q: dict) -> Any:
    return usages.Query(
        kind=q["kind"],
        device_guid=q.get("device_guid", ""),
        input_type=InputType(q["input_type"]) if "input_type" in q else None,
        input_id=(
            tuple(q["input_id"])
            if isinstance(q.get("input_id"), list)
            else q.get("input_id")
        ),
        output=q.get("output", ""),
        output_id=q.get("output_id", 0),
        output_key=q.get("output_key", ""),
        mode=q.get("mode", ""),
        action_tag=q.get("action_tag", ""),
    )


def main() -> None:
    names = key_names()
    runs = []
    skipped = []
    for rel, scenarios in PROFILES:
        path = ROOT / rel
        if "profile_script_variable" in rel:
            # The script's file isn't loaded here; the profile text is read as it is.
            pass
        for scenario in scenarios:
            spec = SCENARIOS[scenario]
            profile = gremlin.profile.Profile(bind=False)
            shared_state.current_profile = profile
            # What the program knows is faked before the profile loads: a Map to Logical
            # Device action resolves its control by uid as it is read.
            install(spec)
            try:
                profile.from_xml(path)
            except Exception as error:  # noqa: BLE001 - not every unit fixture is a profile
                skipped.append(f"{rel}: {error!r}"[:160])
                break
            refs = list(usages.iter_usages(profile))
            guid_of = {}
            for ref in refs:
                guid_of[guid_key(ref.usage.device_guid)] = ref.usage.device_guid
            seen = set()
            finds = []
            for ref in refs:
                for q in queries_for(ref.target, guid_of):
                    key = json.dumps(q, sort_keys=True)
                    if key in seen:
                        continue
                    seen.add(key)
                    found = usages.find(profile, to_query(q))
                    finds.append({"query": q, "usages": [usage_json(u) for u in found]})
            runs.append(
                {
                    "profile": rel,
                    "scenario": scenario,
                    "refs": [
                        {"target": target_json(r.target), "usage": usage_json(r.usage)}
                        for r in refs
                    ],
                    "finds": finds,
                }
            )
    result = {
        "scenarios": SCENARIOS,
        "key_names": names,
        "runs": runs,
        "skipped": skipped,
    }
    (HERE / "expected.json").write_text(
        json.dumps(result, indent=1, ensure_ascii=False), encoding="utf-8"
    )
    print(
        "done",
        [
            (r["profile"].rsplit("/", 1)[-1], r["scenario"], len(r["refs"]))
            for r in runs
        ],
    )
    print("skipped", skipped)


try:
    main()
except BaseException:
    import traceback

    traceback.print_exc()
    sys.stdout.flush()
    os._exit(1)

sys.stdout.flush()
os._exit(0)
