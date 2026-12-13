# ruff: noqa: ANN001, ANN002, ANN201, ANN202, ANN205, E501, E731
"""Golden for device_map/chips.rs and device_map/delete.rs: runs the real gremlin/pairing.py
(`_mapped_rows`, `_labels_of`), gremlin/ui/input_pairing.py (`destLabel`, its frozen copy frozen_input_pairing.py) and
gremlin/ui/hardware_profile.py (`_output_labels`, `_label_for`, `chips_for_guid`, `chips_key`,
`deviceControls`, `_autosave`, `delete_module_file`, `delete_preview`, `delete_device`) over
fake profile items, a fake store and a fake Device Library, described in plain data the Rust
tests read too.

    USERPROFILE=<temp dir> <venv python> -I gen_chips.py <repo root> chips_golden.json
"""

import json
import shutil
import sys
import tempfile
import types
from pathlib import Path

sys.path.insert(0, sys.argv[1])
from PySide6 import QtCore  # noqa: E402

app = QtCore.QCoreApplication([])
import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

import gremlin.pairing as pairing  # noqa: E402
import gremlin.shared_state as shared_state  # noqa: E402
from gremlin.types import InputType  # noqa: E402


# The Python HardwareProfile / DevicePhotoMaker moved to Rust (H23): their frozen copies.
def _frozen(name):
    import importlib.util

    spec = importlib.util.spec_from_file_location(name, Path(__file__).resolve().parent / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module

hp = _frozen("frozen_hardware_profile")

# gremlin/ui/input_pairing.py moved to Rust (mapped_model.rs); its frozen copy is beside this.
sys.path.insert(0, str(Path(__file__).resolve().parent))
import frozen_input_pairing as ip  # noqa: E402

NS = types.SimpleNamespace
G1 = "0a1b2c3d-4e5f-6071-8293-a4b5c6d7e8f9"
G2 = "ffffffff-0000-0000-0000-000000000001"
G3 = "11111111-2222-3333-4444-555555555555"
G4 = "44444444-0000-0000-0000-000000000004"
G5 = "55555555-0000-0000-0000-000000000005"
G6 = "66666666-0000-0000-0000-000000000006"
TYPES = {
    "button": InputType.JoystickButton,
    "axis": InputType.JoystickAxis,
    "hat": InputType.JoystickHat,
    "key": InputType.Keyboard,
    "mouse": InputType.Mouse,
}


def ref(role="sends-output", own=True, tag="map-to-vjoy", target=None):
    return {"role": role, "own": own, "tag": tag, "target": target}


def vj(i, kind, control):
    return ["vjoy", i, kind, control]


def xb(pad, name):
    return ["xbox", pad, name]


def item(kind, ident, refs=None, seqs=None):
    return {
        "kind": kind,
        "id": ident,
        "refs": refs or [],
        "seqs": seqs if seqs is not None else [],
    }


WORLD = {
    "items": {
        G1: [
            item(
                "button",
                3,
                [
                    ref(target=vj(1, "button", 5)),
                    ref(target=vj(1, "button", 6)),
                    ref(tag="map-to-xbox", target=xb(1, "a")),
                    ref(own=False, target=vj(2, "button", 9)),
                    ref(role="reads-input", target=vj(3, "button", 9)),
                    ref(tag="macro", target=vj(4, "button", 1)),
                ],
                [
                    [
                        ["root", ""],
                        ["description", "Note"],
                        ["map-to-vjoy", "x"],
                        ["response-curve", ""],
                        ["macro", "My macro"],
                        ["tempo", "Tempo"],
                    ],
                    None,
                    [["chain", ""]],
                ],
            ),
            item("button", 3, [ref(target=vj(9, "button", 1))]),
            item(
                "button",
                1,
                [],
                [
                    [
                        ["root", ""],
                        ["pause-resume", ""],
                        ["map-to-keyboard", "Keys"],
                        ["", ""],
                        ["map-to-xbox", "z"],
                    ]
                ],
            ),
            item("button", 2, [ref(target=vj(7, "key", 3))], [[["remap-thing", ""]]]),
            item("button", "x", [ref(target=vj(1, "button", 1))]),
            item("button", 4, [ref(target=vj(1, "bogus", 1))]),
            item("axis", 1, [ref(target=vj(1, "axis", 1))], [[["deadzone", ""]]]),
            item("axis", 9, [ref(target=vj(2, "axis", 2))]),
            item("axis", 2, [ref(tag="map-to-xbox", target=xb(2, "lx"))]),
            item("hat", 1, [ref(target=vj(1, "hat", 1))]),
            item("key", 5, [ref(target=vj(1, "button", 1))]),
            item("mouse", 0, []),
            item("button", 0, [ref(target=vj(1, "button", 7))]),
            item("button", -2, [ref(target=vj(1, "button", 8))]),
        ],
        G2: [item("button", 2, [])],
        G3: [
            item("axis", 1, [ref(target=vj(5, "axis", 1))]),
            item("button", 11, [], [[["description", "Fire"]]]),
            item("hat", 2, []),
            item("button", 4, [ref(target=vj(5, "button", 4))]),
        ],
    },
    "names": {
        G1: "Stick One",
        G2: "Stick Two",
        G3: "Stick Three",
        G4: "Stick Four",
        G5: "Stick Five",
        G6: "Stick Six",
    },
    "docs": {
        "Stick One": {
            "claim": {
                "buttons": [3, 1, "2", 3, 0, -1, "x", 2.7, True, None],
                "axes": [],
                "hats": [1],
            }
        },
        "Stick Two": {"claim": "junk"},
        "Stick Three": {"claim": {"buttons": [], "axes": "no", "hats": []}},
        "Stick Four": {"claim": {"buttons": 5, "axes": [1]}},
        "Stick Five": {"claim": {"buttons": "31", "axes": {"2": 0}, "hats": 0}},
        "Stick Six": {"claim": {"buttons": [2**70, 3], "axes": [1e30]}},
    },
    "reported": {
        G1: [[1, 2, 3, 4], [1, 2], [1]],
        G2: [[], [], []],
        G3: [[1, 2], [5, 6, 7], [2]],
    },
    "connected": {G1: True, G2: False, G3: True},
    "osc": {G1: {"btn:3": "/fire", "axis:1": "/it's", "hat:1": ""}, G2: {}},
    "stamps": {
        "Stick One": [1234567890123, 456],
        "Stick Two": None,
        "Stick Three": [5, 6],
    },
    "vjoy_guids": {"1": "VJ-1", "2": "", "5": "VJ-5", "9": "VJ-9"},
    "vjoy_modules": {"1": "vJoy Out", "2": "Two", "5": "Five", "9": "Nine"},
    "vjoy_claims": {
        "1": {"buttons": [1, 5, 6], "axes": [1], "hats": [1]},
        "2": {"buttons": 9, "axes": [2]},
        "5": {"buttons": [4], "axes": "1"},
    },
    "generation": 7,
}


def build_ref(spec):
    t = spec["target"]
    if t is None:
        target = ("x",)
    elif t[0] == "vjoy":
        target = ("vjoy", t[1], TYPES[t[2]] if t[2] in TYPES else "bogus", t[3])
    else:
        target = ("xbox", t[1], t[2])
    return NS(
        usage=NS(role=spec["role"], own=spec["own"], action_tag=spec["tag"]),
        target=target,
    )


def build_item(spec):
    seqs = []
    for seq in spec["seqs"]:
        if seq is None:
            seqs.append(NS(root_action=None))
        else:
            seqs.append(NS(root_action=NS(walk=[NS(tag=t, name=n) for t, n in seq])))
    ident = spec["id"]
    return NS(
        input_type=TYPES[spec["kind"]],
        input_id=ident,
        action_sequences=seqs,
        refs=[build_ref(r) for r in spec["refs"]],
    )


ITEMS = {g: [build_item(i) for i in items] for g, items in WORLD["items"].items()}


def items_for_guid(guid):
    uid = pairing._guid(guid)
    return list(ITEMS.get(str(uid), []))


import logging  # noqa: E402

from gremlin.modules import output, wiring  # noqa: E402

LOGGED: list = []
logging.getLogger("system").exception = lambda msg, *a, **k: LOGGED.append(str(msg))
output.vjoy_module_name = lambda vid: WORLD["vjoy_modules"].get(str(int(vid)), "")
output.vjoy_claim = lambda vid: WORLD["vjoy_claims"].get(str(int(vid)), {})


pairing.item_refs = lambda item: item.refs
pairing.wiring = wiring
pairing.walk_actions = lambda root: root.walk
pairing._items_for_guid = items_for_guid
pairing._vjoy_guid = lambda vid: WORLD["vjoy_guids"].get(str(vid), "")
pairing.device_name = lambda guid: WORLD["names"].get(guid, str(guid))
ip.watch_bindings = lambda: None


def fake_read(name, guid=""):
    return WORLD["docs"].get(name, {})


class FakePath:
    def __init__(self, name) -> None:
        self.name = name

    def stat(self):
        stamp = WORLD["stamps"].get(self.name)
        if stamp is None:
            raise OSError("gone")
        return NS(st_mtime_ns=stamp[0], st_size=stamp[1])


hp.store = NS(
    read=fake_read,
    module_file=lambda name, guid="": FakePath(name),
    connected_input_ids=lambda guid: (
        None
        if not WORLD["connected"].get(guid)
        else tuple(set(x) for x in WORLD["reported"][guid])
    ),
)
hp._device_input_ids = lambda guid: tuple(
    list(x) for x in WORLD["reported"].get(guid, [[], [], []])
)
hp._osc_names = lambda guid: dict(WORLD["osc"].get(guid, {}))
hp._profile_generation = WORLD["generation"]


def rows_json(rows):
    return rows


cases = {
    "mapped": [],
    "dest": [],
    "labels": [],
    "chips": [],
    "keys": [],
    "controls": [],
}


def add(section, case):
    """One case, with what Python logged while making it."""
    if LOGGED:
        case["logged"] = list(LOGGED)
    LOGGED.clear()
    cases[section].append(case)


GUIDS = [G1, G2, G3, "{" + G1.upper() + "}", "junk", ""]
for guid in GUIDS:
    for kind in ("button", "axis", "hat", "key"):
        try:
            rows = pairing._mapped_rows(guid, TYPES[kind])
            add("mapped", {"guid": guid, "kind": kind, "rows": rows})
        except Exception as exc:  # noqa: BLE001
            add("mapped", {"guid": guid, "kind": kind, "raised": type(exc).__name__})
for kind in ("button", "axis", "hat"):
    rows = pairing._mapped_rows(G3, TYPES[kind])
    for ident in (1, 4, 11, 99, -1):
        add(
            "dest",
            {
                "guid": G3,
                "kind": kind,
                "identifier": ident,
                "text": ip._MappedModel.destLabel(NS(_rows=rows), ident),
            },
        )
for guid in (G1, G3, G2):
    for kind in ("btn", "axis", "hat", "other"):
        for hw in (0, 1, 2, 3, 4, 9, 11):
            add(
                "labels",
                {
                    "guid": guid,
                    "kind": kind,
                    "hw": hw,
                    "text": hp._label_for(guid, kind, hw),
                },
            )
    for it_spec, it in zip(WORLD["items"][guid], ITEMS[guid]):
        try:
            add(
                "labels",
                {
                    "guid": guid,
                    "item": [WORLD["items"][guid].index(it_spec)],
                    "text": hp._output_labels(it),
                },
            )
        except Exception as exc:  # noqa: BLE001
            add(
                "labels",
                {
                    "guid": guid,
                    "item": [WORLD["items"][guid].index(it_spec)],
                    "raised": type(exc).__name__,
                },
            )
for guid in GUIDS + [" " + G3 + " ", G4, G5, G6]:
    try:
        add("chips", {"guid": guid, "rows": hp.chips_for_guid(guid)})
    except Exception as exc:  # noqa: BLE001
        add("chips", {"guid": guid, "raised": [type(exc).__name__, str(exc)]})
    add("keys", {"guid": guid, "key": hp.chips_key(guid), "generation": 7})
    try:
        add(
            "controls",
            {"guid": guid, "controls": hp.HardwareProfile().deviceControls(guid)},
        )
    except Exception as exc:  # noqa: BLE001
        add("controls", {"guid": guid, "raised": [type(exc).__name__, str(exc)]})

hp._profile_generation = 8
cases["keys"].append({"guid": G1, "key": hp.chips_key(G1), "generation": 8})

# --- delete ----------------------------------------------------------------
ROOT = Path(tempfile.mkdtemp(prefix="h23_del_")).resolve()
LOG: list = []
STATE = {
    "running": False,
    "autosave": "ok",
    "delete_error": "",
    "listed": False,
    "unsaved": False,
    "profile": None,
    "left": True,
}
(ROOT / "Has File").mkdir()
(ROOT / "Has File" / "module.json").write_text("{}", encoding="utf-8")


def fake_autosave(name, guid, trigger, reason, profiles):
    LOG.append(
        [
            "autosave",
            name,
            guid,
            trigger,
            reason,
            [
                str(p).replace("\\", "/").replace(ROOT.as_posix(), "<R>")
                for p in profiles
            ],
        ]
    )
    mode = STATE["autosave"]
    if mode == "ok":
        return {"ok": True, "paths": ["<R>/a.gmap", "<R>/b.gmap"]}
    if mode == "ok_nopaths":
        return {"ok": True, "paths": []}
    if mode == "fail":
        return {"ok": False, "error": "disk full"}
    if mode == "fail_prefixed":
        return {"ok": False, "error": "The autosave could not be kept: locked"}
    if mode == "fail_empty":
        return {"ok": False}
    if mode == "raise":
        raise RuntimeError("boom")
    if mode == "raise_empty":
        raise RuntimeError()
    return "not a dict"


def module_file(name, guid=""):
    return ROOT / name / "module.json"


def fake_delete(name, guid, pictures=True, who=""):
    LOG.append(["delete", name, guid, pictures, who])
    if not STATE["delete_error"] and not STATE["left"]:
        (ROOT / name / "module.json").unlink(missing_ok=True)
    return STATE["delete_error"]


import gremlin.device_library as library  # noqa: E402

library.autosave = fake_autosave
hp.store = NS(module_file=module_file, delete=fake_delete)
hp.trace = lambda *a: LOG.append(
    ["trace", *[str(x).replace("\\", "/").replace(ROOT.as_posix(), "<R>") for x in a]]
)
hp._profile_running = lambda: STATE["running"]
hp._device_stays_listed = lambda name, guid: (
    LOG.append(["listed", name]),
    STATE["listed"],
)[1]
hp._drop_profile_wires = lambda name, guid: LOG.append(["drop_wires", name, guid])


def set_profile(spec):
    if spec is None:
        shared_state.current_profile = None
    else:
        shared_state.current_profile = NS(
            fpath=spec.get("fpath"),
            has_unsaved_changes=lambda: (LOG.append(["unsaved?"]), STATE["unsaved"])[1],
        )


DEL_STEPS = [
    # (op, name, guid, state changes)
    ("preview", "Has File", "g", {}),
    ("preview", "  Has   File ", "g", {"running": True}),
    ("preview", "vJoy Device 1", "", {"running": False, "listed": True}),
    ("module_file", "Has File", "g", {"autosave": "ok", "profile": None}),
    ("module_file", "Has File", "g", {"autosave": "fail"}),
    ("module_file", "No File", "g", {"autosave": "fail"}),
    ("module_file", "Has File", "g", {"autosave": "fail_prefixed"}),
    (
        "module_file",
        "Has File",
        "g",
        {"autosave": "ok_nopaths", "delete_error": "locked"},
    ),
    ("delete", "", "g", {"delete_error": ""}),
    ("delete", "Has File", "g", {"running": True}),
    (
        "delete",
        "Has File",
        "g",
        {"running": False, "autosave": "fail", "profile": {"fpath": "<R>/p.xml"}},
    ),
    ("delete", "Has File", "g", {"autosave": "raise", "profile": {"fpath": ""}}),
    ("delete", "Has File", "g", {"autosave": "raise_empty", "profile": None}),
    ("delete", "Has File", "g", {"autosave": "fail_empty"}),
    ("delete", "Has File", "g", {"autosave": "weird"}),
    (
        "delete",
        "Has File",
        "g",
        {
            "autosave": "ok",
            "left": False,
            "unsaved": True,
            "listed": True,
            "profile": {"fpath": "<R>/q.xml"},
        },
    ),
    (
        "delete",
        "Has File",
        "g",
        {
            "autosave": "ok_nopaths",
            "delete_error": "locked",
            "left": True,
            "listed": False,
        },
    ),
    ("delete", "Has File", "g", {"delete_error": "", "left": True}),
    ("delete", "vJoy Device 2", "g", {"left": True}),
    (
        "delete",
        "Gone Dev",
        "g",
        {"left": True, "listed": True, "unsaved": False, "profile": None},
    ),
]
steps = []
for op, name, guid, change in DEL_STEPS:
    for k, v in change.items():
        if k == "profile":
            if isinstance(v, dict) and v.get("fpath", "").startswith("<R>"):
                v = {"fpath": str(ROOT / v["fpath"][4:])}
            set_profile(v)
        else:
            STATE[k] = v
    LOG.clear()
    if op == "preview":
        result = json.loads(hp.delete_preview(name, guid))
    elif op == "module_file":
        result = hp.delete_module_file(name, guid)
    else:
        result = json.loads(hp.delete_device(name, guid))
    # `ok` autosave paths hold "<R>" already.
    steps.append(
        {
            "op": op,
            "name": name,
            "guid": guid,
            "change": change,
            "result": result,
            "log": list(LOG),
        }
    )

OPEN = []
for spec in (None, {"fpath": None}, {"fpath": ""}, {"fpath": str(ROOT / "p.xml")}):
    set_profile(spec)
    got = [
        str(p).replace("\\", "/").replace(ROOT.as_posix(), "<R>")
        for p in hp._open_profile_paths()
    ]
    OPEN.append(
        {
            "profile": None
            if spec is None
            else {
                "fpath": None
                if spec["fpath"] is None
                else str(spec["fpath"])
                .replace("\\", "/")
                .replace(ROOT.as_posix(), "<R>")
            },
            "paths": got,
        }
    )

with open(sys.argv[2], "w", encoding="utf-8") as fh:
    fh.write(
        json.dumps(
            {"world": WORLD, "cases": cases, "delete": steps, "open_paths": OPEN},
            indent=1,
            ensure_ascii=False,
        )
        + chr(10)
    )
shutil.rmtree(ROOT, ignore_errors=True)
