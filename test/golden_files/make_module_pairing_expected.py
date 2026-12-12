# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Computes the expected results for the Rust lists of the vJoy Viewer and the Device Mapping
Editor (LIB-VIEW): core::module_pairing.

python test/golden_files/make_module_pairing_expected.py <repo root> <output json>
(run with the Poetry venv Python; a temporary USERPROFILE is set here; needs the built
gremlin_ui.pyd).

It rebuilds the module-folder layout of `native/crates/app/src/library_store/testdata/library_store.json`
(two sticks, a twin pair, a vJoy, the Keyboard, a gone stick, a damaged file; the device list is
faked), loads the profile `e2e_in.xml` (Left stick's bindings send to vJoy 1 and 2) and runs the
frozen `gremlin.ui.module_pairing.device_rows`, `_module_pair_rows` and
`gremlin.ui.viewer_devices.device_rows` in four worlds (a profile open or not, a vJoy output
module there or not, an alias, an OSC claim). Every seam the functions read (the device lists,
the module files, the output modules, the Home cards' names, the device classes, the pairing's
items and refs) is wrapped, and what it answered for each call is recorded with the answers,
so the Rust test can answer the same calls and compare."""

import json
import os
import pathlib
import sys
import tempfile
import types

ROOT = pathlib.Path(sys.argv[1])
OUT = pathlib.Path(sys.argv[2])
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="modpair-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
import gremlin.windows_event_hook  # noqa: E402

# No keyboard or mouse hook, ever (as test/conftest.py).
gremlin.windows_event_hook.enabled = False
import gremlin.profile  # noqa: E402
from gremlin import device_aliases, device_initialization, pairing, shared_state, util  # noqa: E402
from gremlin.modules import claim, device_class, hardware, output, registry, store  # noqa: E402
from gremlin.modules.ids import guid_key  # noqa: E402
from gremlin.ui import module_pairing, viewer_devices  # noqa: E402

LAYOUT = json.loads(
    (ROOT / "native/crates/app/src/library_store/testdata/library_store.json").read_text("utf-8")
)["layout"]
modules = tmp / "modules"
modules.mkdir()
for f in LAYOUT:
    p = modules / f["path"]
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_bytes(bytes.fromhex(f["data"]))
util.modules_dir = lambda: modules

LEFT_ID = "97b77b40-07d8-11f0-8028-444553540000"
RIGHT_ID = "12345678-1234-1234-1234-1234567890ab"
TWIN_A = "aaaaaaaa-0000-0000-0000-000000000001"
TWIN_B = "aaaaaaaa-0000-0000-0000-000000000002"
VJOY_ID = "33333333-3333-3333-3333-333333333333"


def dev(name, guid, virtual=False, vjoy_id=0):
    import uuid

    return types.SimpleNamespace(
        name=name, device_guid=uuid.UUID(guid), is_virtual=virtual, vjoy_id=vjoy_id,
        button_count=4, axis_count=2, hat_count=0, axis_map=[],
    )


STICKS = [
    dev("Left stick", LEFT_ID), dev("Right stick", RIGHT_ID), dev("Twin stick", TWIN_A),
    dev("Twin stick", TWIN_B),
]
VJOYS = [dev("vJoy Device", VJOY_ID, True, 1)]
KEYBOARD = [dev("Keyboard", "6f1d2b61-d5a0-11cf-bfc7-444553540000")]

# ---- the recorder ----
REC: dict = {}


def jkey(args):
    return json.dumps(list(args), default=str)


def recorded(table, fn, as_json=lambda v: v):
    """fn wrapped: what it answers for each call is kept under `table`."""

    def wrapper(*args):
        value = fn(*args)
        REC.setdefault(table, {})[jkey(args)] = as_json(value)
        return value

    return wrapper


def devlist(getter):
    def listing():
        found = list(getter())
        return found

    return listing


def pair_of(device):
    return [str(getattr(device, "device_guid", "")), str(getattr(device, "name", ""))]


def as_pairs(lst):
    return [pair_of(d) for d in lst]


ORIG = {}


def patch(owner, name, wrapper_for):
    ORIG[(id(owner), name)] = (owner, name, getattr(owner, name))
    setattr(owner, name, wrapper_for(getattr(owner, name)))


def install_seams(physical, inputs, joystick):
    device_initialization.physical_devices = lambda: list(physical)
    device_initialization.input_devices = lambda: list(inputs)
    device_initialization.joystick_devices = lambda: list(joystick) + list(VJOYS)
    device_initialization.vjoy_devices = lambda: list(VJOYS)
    names = {str(d.device_guid): d.name for d in STICKS + VJOYS + KEYBOARD}
    device_initialization.device_name = lambda uid: names.get(str(uid), "")
    REC["physical"] = as_pairs(physical)
    REC["input_devices"] = as_pairs(inputs)
    REC["joystick"] = as_pairs(list(joystick) + list(VJOYS))
    REC["internal"] = [[str(g), n] for g, (n, _s) in device_class.INTERNAL_INPUTS.items()]


_orig = {
    "device_kind": device_class.device_kind,
    "home_key": device_class.home_key,
    "class_of_kind": device_class.class_of_kind,
    "display_name": device_class.display_name,
    "exists": store.exists,
    "read": store.read,
    "output_for_vjoy": registry.output_for_vjoy,
    "alias": device_aliases.display_name,
    "builtin": module_pairing._builtin_label,
    "osc_uid": claim._osc_uid,
    "vjoy_guid": pairing._vjoy_guid,
    "vjoy_module_name": output.vjoy_module_name,
    "vjoy_claim": output.vjoy_claim,
}


def seams_on():
    internal = device_class.DeviceClass.INTERNAL_INPUT

    def device_kind(guid, name="", module=None):
        v = _orig["device_kind"](guid, name, module)
        if module is None:
            REC.setdefault("device_kind", {})[jkey([str(guid), name])] = v
        return v

    def home_key(kind):
        v = _orig["home_key"](kind)
        REC.setdefault("home_key", {})[jkey([kind])] = v or ""
        return v

    def class_of_kind(kind):
        v = _orig["class_of_kind"](kind)
        REC.setdefault("internal_kind", {})[jkey([kind])] = v is internal
        return v

    def display_name(kind):
        v = _orig["display_name"](kind)
        REC.setdefault("kind_display_name", {})[jkey([kind])] = v
        return v

    def exists(name, guid=""):
        v = _orig["exists"](name, guid)
        REC.setdefault("store_exists", {})[jkey([name, guid])] = bool(v)
        return v

    def read(name, guid=""):
        v = _orig["read"](name, guid)
        REC.setdefault("store_read", {})[jkey([name, guid])] = v or None
        return v

    def output_for_vjoy(vid):
        v = _orig["output_for_vjoy"](vid)
        REC.setdefault("output_module", {})[jkey([int(vid)])] = None if v is None else {"doc": v.doc}
        return v

    def alias(key, default):
        v = _orig["alias"](key, default)
        REC.setdefault("display_name", {})[jkey([key, default])] = v
        return v

    def builtin(kind, input_type, hid):
        v = _orig["builtin"](kind, input_type, hid)
        REC.setdefault("builtin_label", {})[jkey([kind, int(input_type.value), int(hid)])] = v
        return v

    def osc_uid(kind, number):
        v = _orig["osc_uid"](kind, number)
        REC.setdefault("osc_uid", {})[jkey([kind, int(number)])] = v
        return v

    def vjoy_guid(vid):
        v = _orig["vjoy_guid"](vid)
        REC.setdefault("vjoy_guid", {})[jkey([int(vid)])] = v
        return v

    def vjoy_module_name(vid):
        v = _orig["vjoy_module_name"](vid)
        REC.setdefault("vjoy_module_name", {})[jkey([int(vid)])] = v
        return v

    def vjoy_claim(vid):
        v = _orig["vjoy_claim"](vid)
        REC.setdefault("vjoy_claim", {})[jkey([int(vid)])] = v
        return v

    device_class.device_kind = device_kind
    device_class.home_key = home_key
    device_class.class_of_kind = class_of_kind
    device_class.display_name = display_name
    store.exists = exists
    store.read = read
    registry.output_for_vjoy = output_for_vjoy
    device_aliases.display_name = alias
    module_pairing._builtin_label = builtin
    claim._osc_uid = osc_uid
    pairing._vjoy_guid = vjoy_guid
    output.vjoy_module_name = vjoy_module_name
    output.vjoy_claim = vjoy_claim


def seams_off():
    device_class.device_kind = _orig["device_kind"]
    device_class.home_key = _orig["home_key"]
    device_class.class_of_kind = _orig["class_of_kind"]
    device_class.display_name = _orig["display_name"]
    store.exists = _orig["exists"]
    store.read = _orig["read"]
    registry.output_for_vjoy = _orig["output_for_vjoy"]
    device_aliases.display_name = _orig["alias"]
    module_pairing._builtin_label = _orig["builtin"]
    claim._osc_uid = _orig["osc_uid"]
    pairing._vjoy_guid = _orig["vjoy_guid"]
    output.vjoy_module_name = _orig["vjoy_module_name"]
    output.vjoy_claim = _orig["vjoy_claim"]


def pairing_world(guids):
    """The open profile's items and refs of each guid (what `PairingPort::items` and
    `item_refs` answer), and the names `device_label` reads."""
    items = {}
    refs = {}
    for guid in guids:
        rules = pairing._Rules()
        rows = json.loads(rules.items(guid))
        items[guid] = rows
        refs[guid] = [json.loads(rules.item_refs(i)) for i in range(len(rows))]
    return items, refs


def names_world(guids):
    out = {"init_device_name": {}, "internal_name": {}, "shown_name": {}}
    rules = pairing._Rules()
    for guid in guids:
        uid = pairing._guid(guid)
        if uid is None:
            continue
        text = str(uid)
        for key, fn in (
            ("init_device_name", rules.init_device_name),
            ("internal_name", rules.internal_name),
            ("shown_name", rules.shown_name),
        ):
            try:
                out[key][text] = fn(text)
            except Exception as exc:  # noqa: BLE001
                out[key][text] = {"raised": f"{type(exc).__name__}: {exc}"}
    return out


def jsonable(value):
    if value is None or isinstance(value, (bool, int, str, float)):
        return value
    if isinstance(value, dict):
        return {str(k): jsonable(v) for k, v in value.items()}
    if isinstance(value, (list, tuple, set)):
        return [jsonable(v) for v in value]
    return str(value)


SCENARIOS = []


def scenario(name, profile, physical, inputs, joystick, setup=None):
    REC.clear()
    shared_state.current_profile = profile
    install_seams(physical, inputs, joystick)
    if setup:
        setup()
    seams_on()
    try:
        REC["profile_devices"] = None if profile is None else [str(k) for k in profile.inputs]
        rows = module_pairing.device_rows()
        pair = []
        for row in rows:
            for t in (gremlin.types.InputType.JoystickAxis, gremlin.types.InputType.JoystickButton):
                pair.append(
                    {
                        "guid": row["guid"], "deviceName": row["deviceName"], "type": t.value,
                        "rows": module_pairing._module_pair_rows(row["guid"], row["deviceName"], t),
                    }
                )
        # A module with no wires, a name that is no module and the built-ins.
        for guid, dname in [(LEFT_ID, "Right stick"), (RIGHT_ID, "Right stick"), ("not an id", "x")]:
            for t in (gremlin.types.InputType.JoystickAxis, gremlin.types.InputType.JoystickHat):
                pair.append(
                    {
                        "guid": guid, "deviceName": dname, "type": t.value,
                        "rows": module_pairing._module_pair_rows(guid, dname, t),
                    }
                )
        viewer = viewer_devices.device_rows()
        guids = set(REC["physical"][i][0] for i in range(len(REC["physical"])))
        guids |= {g for g, _ in REC["input_devices"]} | {g for g, _ in REC["internal"]}
        guids |= set(REC["profile_devices"] or [])
        guids |= {r["guid"] for r in rows} | {r["guid"] for r in viewer}
        guids |= {p["guid"] for p in pair}
        # Anything the functions asked of the pairing now, with the guid texts they used.
        for table in ("device_kind", "store_exists", "store_read"):
            for key in REC.get(table, {}):
                a = json.loads(key)
                if a[-1] and table != "device_kind":
                    guids.add(a[-1])
                if table == "device_kind":
                    guids.add(a[0])
        items, refs = pairing_world(sorted(guids))
        names = names_world(sorted(guids))
    finally:
        seams_off()
    world = {**{k: jsonable(v) for k, v in REC.items()}, "items": items, "refs": refs, **names}
    SCENARIOS.append(
        {
            "name": name,
            "world": world,
            "device_rows": jsonable(rows),
            "pair_rows": jsonable(pair),
            "viewer_rows": jsonable(viewer),
        }
    )


import gremlin.types  # noqa: E402

XML = ROOT / "native/crates/app/src/library_store/testdata/e2e_in.xml"
profile = gremlin.profile.Profile(bind=False)
profile.from_xml(XML)

scenario("profile open", profile, STICKS, KEYBOARD, STICKS[:2])
scenario("no profile open", None, STICKS, KEYBOARD, STICKS)
scenario("no keyboard, one stick gone", profile, STICKS[1:], [], STICKS[1:3])


def give_alias():
    names = {LEFT_ID: "My left stick"}
    device_aliases.display_name = lambda key, default: names.get(str(key).lower(), default)
    _orig["alias"] = device_aliases.display_name


scenario("an alias", profile, STICKS, KEYBOARD, STICKS, setup=give_alias)


def claim_vjoy_one():
    vjoy_file = modules / "vJoy 1" / "module.json"
    vjoy_file.write_text(
        json.dumps(
            {
                "kind": "control.hardware", "device": "Output one", "direction": "dest",
                "claim": {"buttons": [1, 2], "axes": [1], "friendly": {"button:1": "Fire"}},
            }
        ),
        encoding="utf-8",
    )


scenario("a claimed vJoy 1", profile, STICKS, KEYBOARD, STICKS, setup=claim_vjoy_one)

OUT.write_text(json.dumps({"scenarios": SCENARIOS}, indent=1), encoding="utf-8")
print("ok", len(SCENARIOS), "scenarios", OUT)
sys.stdout.flush()
os._exit(0)
