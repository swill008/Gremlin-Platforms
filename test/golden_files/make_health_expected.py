"""Computes the expected Health results for the Rust health tests (R-HEALTH).

python test/golden_files/make_health_expected.py <repo root> <output folder>
(run with a temporary USERPROFILE; it sets one itself).

For each scenario (what the program knows now, faked at the same places the Python
tests fake it) it loads test/golden_files/profile/actions_all.xml, builds the search
rows as the search index does, runs gremlin.health.compute and writes the rows'
findings and gremlin.health.broken_count to <output folder>/expected.json."""

import json
import os
import pathlib
import sys
import tempfile

ROOT = pathlib.Path(sys.argv[1])
OUT = pathlib.Path(sys.argv[2])
OUT.mkdir(parents=True, exist_ok=True)
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="health-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

import gremlin.profile  # noqa: E402
from gremlin import (  # noqa: E402
    health,
    logical_device,
    osc_persist,
    search_index,
    shared_state,
)
from gremlin.modules import output  # noqa: E402
from gremlin.types import InputType  # noqa: E402

PROFILES = ROOT / "test/golden_files/profile"
XML = PROFILES / "actions_all.xml"
HEALTH_DATA = ROOT / "native/crates/core/src/health/testdata"
STICK = "11111111-1111-4111-8111-111111111111"
OSC_DEFAULT = "296f02b125fa584ea2f77f94cd8de38d"

FULL_VJOY = {
    "listed": True,
    "claim": {
        "buttons": [1, 2, 3, 4, 5, 6, 7, 8],
        "axes": [1, 2, 3],
        "hats": [1],
        "friendly": {"button:2": "Fire"},
    },
    "driver": {
        "axes": [1, 2, 3, 4, 5, 6, 7, 8],
        "buttons": list(range(1, 33)),
        "hats": [1, 2],
    },
}

SCENARIOS = {
    "everything_there": {
        "vjoy": {"1": FULL_VJOY, "5": dict(FULL_VJOY)},
        "xbox": {"count": 4, "available": True},
        "osc": {"enabled": True, "targets": [OSC_DEFAULT]},
        "logical": [
            {"type": t, "id": i, "uid": f"ld-{t}-{i}"}
            for t in ("axis", "button", "hat")
            for i in range(1, 9)
        ],
        "files": [],
        "unplugged": [],
    },
    "nothing_there": {
        "vjoy": {"1": {"listed": False}},
        "xbox": {"count": 1, "available": False},
        "osc": {"enabled": False, "targets": []},
        "logical": [],
        "files": [],
        "unplugged": [STICK],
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
        "xbox": {"count": 2, "available": True},
        "osc": {"enabled": False, "targets": [OSC_DEFAULT]},
        "logical": [
            {"type": "button", "id": 1, "uid": ""},
            {"type": "button", "id": 2, "uid": "x"},
        ],
        "files": [],
        "unplugged": [],
    },
    # A macro's OSC steps (macro.OscAction.references): the OSC input rows come from
    # OSC's module file; a step whose uid isn't there, or with no uid, is no reference.
    "macro_osc_steps": {
        "profile": "macro_osc.xml",
        "vjoy": {},
        "xbox": {"count": 1, "available": True},
        "osc": {
            "enabled": True,
            "targets": [OSC_DEFAULT],
            # The module file's "inputs" entries, loaded by OscRows.load_dict:
            # osc-enc: an encoder's type follows its output (axis) and its id 2 is
            # taken, so it gets the lowest free axis (1); osc-noid has no id (the
            # lowest free button, 1); osc-bad's address is refused (skipped).
            "inputs": [
                {"uid": "osc-fire", "type": "button", "id": 4, "label": "/fire"},
                {"uid": "osc-throttle", "type": "axis", "id": 2, "label": "/throttle"},
                {
                    "uid": "osc-enc",
                    "type": "button",
                    "mode": "encoder",
                    "enc_output": "axis",
                    "id": 2,
                    "label": "/enc",
                },
                {"uid": "osc-noid", "type": "button", "label": "/noid"},
                {"uid": "osc-bad", "type": "button", "id": 9, "label": "nope"},
            ],
        },
        "logical": [],
        "files": [],
        "unplugged": [],
    },
}


def install(spec: object) -> None:
    vjoy = spec["vjoy"]
    output.watch_cant_send = lambda: None
    output._refresh_claims = lambda force=False: None
    output._vjoy_off = {int(k) for k, v in vjoy.items() if not v["listed"]}
    output._vjoy_claims = {int(k): v["claim"] for k, v in vjoy.items() if v["listed"]}

    def driver_ids(vid: object) -> dict:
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

    def by_uid(self: object, uid: object) -> object:
        for c in controls:
            if c["uid"] == uid:
                return logical_device.LogicalDevice.Input.Identifier(
                    InputType.to_enum(c["type"]), c["id"]
                )
        return None

    def uid_of(self: object, input_type: object, input_id: object) -> object:
        for c in controls:
            if InputType.to_enum(c["type"]) == input_type and c["id"] == input_id:
                return c["uid"]
        return None

    def exists(self: object, ident: object) -> bool:
        return uid_of(self, ident.type, ident.id) is not None

    cls = logical_device.LogicalDevice
    cls.identifier_of_uid = by_uid
    cls.uid_of = uid_of
    cls.exists = exists
    health._plugged = lambda guid, name: (
        str(guid).strip("{}").lower() not in spec["unplugged"]
    )


def key_names() -> dict:
    """Python's name for each key, as this PC's keyboard layout gives it: the Rust test
    reads them from the expected file instead of asking a layout."""
    from gremlin import keyboard

    names = {}
    for scan in range(1, 0x80):
        for extended in (False, True):
            try:
                names[f"{scan},{extended}"] = keyboard.key_from_code(
                    scan, extended
                ).name
            except Exception:  # noqa: BLE001 - a scan code with no key
                pass
    return names


def main() -> None:
    names = key_names()
    result = {}
    for name, spec in SCENARIOS.items():
        spec = {**spec, "key_names": names}
        xml = (HEALTH_DATA if "profile" in spec else PROFILES) / spec.get(
            "profile", "actions_all.xml"
        )
        profile = gremlin.profile.Profile(bind=False)
        shared_state.current_profile = profile
        profile.from_xml(xml)
        install(spec)
        rows = search_index.profile_rows(profile, "open", xml.stem, str(xml))
        found = health.compute(rows)
        out_rows = []
        for i, row in enumerate(rows):
            findings = found.get(health.row_key(row), ())
            out_rows.append(
                {
                    "action_tag": row.action_tag,
                    "mode": row.mode,
                    "inherited_from": row.inherited_from,
                    "input_type": InputType.to_string(InputType(row.input_type)),
                    "input_id": str(row.input_id),
                    "binding_index": row.binding_index,
                    "targets": list(row.targets),
                    "findings": [[f.check, f.why] for f in findings],
                }
            )
        result[name] = {
            "spec": spec,
            # health.broken_count() over these rows: the open profile's not-found rows.
            "broken_count": sum(
                1
                for r in rows
                if r.source == "open"
                and any(f.check == "notFound" for f in found.get(health.row_key(r), ()))
            ),
            "rows": out_rows,
        }
    (OUT / "expected.json").write_text(
        json.dumps(result, indent=1, ensure_ascii=False), encoding="utf-8"
    )
    print("done", {k: v["broken_count"] for k, v in result.items()})


try:
    main()
except BaseException:
    import traceback

    traceback.print_exc()
    sys.stdout.flush()
    os._exit(1)

# The program's Qt modules can hang a normal exit (DLL unload); end at once.
sys.stdout.flush()
os._exit(0)
