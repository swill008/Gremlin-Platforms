# ruff: noqa: ANN001, ANN002, ANN003, ANN201, ANN202, ANN205, E501, E731
"""Golden for device_map/labels.rs: runs the real gremlin/ui/device_map_labels.py over fake profile
objects built from a plain description (the same description the Rust test reads).

    <venv python> -I gen_labels.py <repo root> labels_golden.json
"""

import json
import sys
import types
import uuid

sys.path.insert(0, sys.argv[1])
import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin.types import InputType  # noqa: E402
from gremlin.ui import device_map_labels as dl  # noqa: E402

NS = types.SimpleNamespace
GUID = "0a1b2c3d-4e5f-6071-8293-a4b5c6d7e8f9"
OTHER = "ffffffff-0000-0000-0000-000000000001"


def act(tag, **kw):
    return {"tag": tag, **kw}


def build_action(spec):
    a = NS(tag=spec["tag"])
    if "description" in spec:
        a.description = spec["description"]
    if "keys" in spec:
        a.keys = [NS(name=k) for k in spec["keys"]]
    if "change_type" in spec:
        a.change_type = NS(name=spec["change_type"])
    if "target_modes" in spec:
        a.target_modes = spec["target_modes"]
    if "text" in spec:
        a.text = spec["text"]
    a.dest = spec.get("dest_label", "")
    return a


KINDS = {
    "btn": InputType.JoystickButton,
    "axis": InputType.JoystickAxis,
    "hat": InputType.JoystickHat,
    "key": InputType.Keyboard,
}


def build_item(spec):
    seqs = []
    for seq in spec["sequences"]:
        if seq is None:
            seqs.append(NS(root_action=None))
        else:
            seqs.append(NS(root_action=NS(walk=[build_action(a) for a in seq])))
    item_id = spec["input_id"]
    return NS(
        mode=spec["mode"],
        input_type=KINDS[spec["kind"]],
        input_id=item_id,
        action_sequences=seqs,
    )


def build_profile(spec):
    if spec.get("modes") is None:
        modes = None
    else:
        nodes = {}
        for m in spec["modes"]:
            nodes[m["value"]] = NS(value=m["value"], parent=None)
        for m in spec["modes"]:
            if m["parent"]:
                nodes[m["value"]].parent = nodes.get(m["parent"]) or NS(
                    value=m["parent"], parent=None
                )

        def find_mode(name):
            if name not in nodes:
                raise KeyError(name)
            return nodes[name]

        modes = NS(mode_list=lambda: list(nodes.values()), find_mode=find_mode)
    inputs = {
        uuid.UUID(g): [build_item(i) for i in items]
        for g, items in spec["inputs"].items()
    }
    return NS(modes=modes, inputs=inputs)


dl.walk_actions = lambda root: root.walk
dl.wiring = NS(dest_label=lambda action, short=False: action.dest)

K = lambda tag, keys: act("map-to-keyboard", keys=keys)  # noqa: E731
PROFILES = {
    "tree": {
        "modes": [
            {"value": "Default", "parent": ""},
            {"value": "Zed", "parent": ""},
            {"value": "Child B", "parent": "Default"},
            {"value": "Child A", "parent": "Default"},
            {"value": "Grand", "parent": "Child A"},
            {"value": "Orphan", "parent": "Nope"},
        ],
        "inputs": {
            GUID: [
                {
                    "mode": "Default",
                    "kind": "btn",
                    "input_id": 1,
                    "sequences": [
                        [
                            act("root"),
                            act("description", description="  Gear up  "),
                            act("map-to-keyboard", keys=["ctrl", "", "g"]),
                        ]
                    ],
                },
                {
                    "mode": "Default",
                    "kind": "btn",
                    "input_id": 2,
                    "sequences": [
                        [act("root"), act("map-to-keyboard", keys=["a"])],
                        [act("map-to-vjoy", dest_label="V1 B3")],
                    ],
                },
                {
                    "mode": "Default",
                    "kind": "axis",
                    "input_id": 1,
                    "sequences": [[act("root"), act("response-curve")]],
                },
                {
                    "mode": "Default",
                    "kind": "hat",
                    "input_id": 1,
                    "sequences": [
                        [
                            act("root"),
                            act(
                                "change-mode",
                                change_type="Cycle",
                                target_modes=["A", "B"],
                            ),
                        ]
                    ],
                },
                {
                    "mode": "Child A",
                    "kind": "btn",
                    "input_id": 2,
                    "sequences": [
                        [
                            act("root"),
                            act("change-mode", change_type="Previous", target_modes=[]),
                        ]
                    ],
                },
                {
                    "mode": "Child A",
                    "kind": "btn",
                    "input_id": 1,
                    "sequences": [[act("root")]],
                },
                {
                    "mode": "Child A",
                    "kind": "axis",
                    "input_id": 1,
                    "sequences": [[act("root"), act("deadzone")]],
                },
                {
                    "mode": "Grand",
                    "kind": "hat",
                    "input_id": 1,
                    "sequences": [
                        [act("root"), act("change-mode", change_type="Unwind")]
                    ],
                },
                {
                    "mode": "Grand",
                    "kind": "btn",
                    "input_id": 3,
                    "sequences": [
                        [
                            act("root"),
                            act("change-mode", change_type="Cycle", target_modes=[]),
                        ]
                    ],
                },
                {
                    "mode": "Grand",
                    "kind": "btn",
                    "input_id": 4,
                    "sequences": [
                        [
                            act("root"),
                            act(
                                "change-mode",
                                change_type="Switch",
                                target_modes=["Zed", "Y"],
                            ),
                        ]
                    ],
                },
                {
                    "mode": "Grand",
                    "kind": "btn",
                    "input_id": 5,
                    "sequences": [
                        [
                            act("root"),
                            act("change-mode", change_type="Switch", target_modes=[]),
                        ]
                    ],
                },
                {
                    "mode": "Grand",
                    "kind": "btn",
                    "input_id": 6,
                    "sequences": [
                        [act("root"), act("text-to-speech", text=" hello ")],
                        [act("text-to-speech", text="  ")],
                    ],
                },
                {
                    "mode": "Default",
                    "kind": "btn",
                    "input_id": 7,
                    "sequences": [
                        None,
                        [
                            act("map-to-mouse"),
                            act("macro"),
                            act("load-profile"),
                            act("run-command"),
                            act("play-sound"),
                            act("pause-resume"),
                            act("map-to-logical-device"),
                            act("send-osc"),
                            act("unknown-thing"),
                        ],
                    ],
                },
                {
                    "mode": "Default",
                    "kind": "btn",
                    "input_id": 8,
                    "sequences": [
                        [
                            act("map-to-keyboard", keys=["x"]),
                            act("map-to-keyboard", keys=["x"]),
                            act("map-to-xbox", dest_label="Xbox A"),
                            act("description", description="D1"),
                            act("description", description="D2"),
                        ]
                    ],
                },
                {
                    "mode": "Default",
                    "kind": "key",
                    "input_id": 9,
                    "sequences": [[act("map-to-keyboard", keys=["x"])]],
                },
                {
                    "mode": "Default",
                    "kind": "btn",
                    "input_id": "x",
                    "sequences": [[act("map-to-keyboard", keys=["x"])]],
                },
                {
                    "mode": "Default",
                    "kind": "btn",
                    "input_id": 1,
                    "sequences": [
                        [act("root"), act("map-to-keyboard", keys=["override"])]
                    ],
                },
                {
                    "mode": "Orphan",
                    "kind": "btn",
                    "input_id": 1,
                    "sequences": [[act("map-to-keyboard", keys=["orphan"])]],
                },
            ],
            OTHER: [
                {
                    "mode": "Default",
                    "kind": "btn",
                    "input_id": 1,
                    "sequences": [[act("map-to-keyboard", keys=["other"])]],
                }
            ],
        },
    },
    "no_modes": {
        "modes": None,
        "inputs": {
            GUID: [
                {
                    "mode": "Default",
                    "kind": "btn",
                    "input_id": 1,
                    "sequences": [[act("map-to-keyboard", keys=["z"])]],
                }
            ]
        },
    },
    "empty": {"modes": [], "inputs": {}},
}
GUID_FORMS = [
    GUID,
    "{" + GUID + "}",
    " {" + GUID.upper() + "} ",
    GUID.replace("-", ""),
    "urn:uuid:" + GUID,
    "",
    "junk",
    GUID[:-1],
    OTHER,
    "{{" + GUID + "}}",
]
QUERIES = []
for name in PROFILES:
    for mode in [
        "Default",
        "Child A",
        "Child B",
        "Grand",
        "Zed",
        "Orphan",
        "Missing",
        "",
    ]:
        for prefer in (True, False):
            for join in (False, True):
                QUERIES.append((name, GUID, mode, prefer, join))
    for form in GUID_FORMS:
        QUERIES.append((name, form, "Grand", True, True))

built = {name: build_profile(spec) for name, spec in PROFILES.items()}
cases = []
for name, guid, mode, prefer, join in QUERIES:
    cases.append(
        {
            "profile": name,
            "guid": guid,
            "mode": mode,
            "prefer": prefer,
            "join": join,
            "labels": [
                [k, v]
                for k, v in dl.action_labels(
                    built[name], guid, mode, prefer, join
                ).items()
            ],
        }
    )
cases.append(
    {
        "profile": None,
        "guid": GUID,
        "mode": "Default",
        "prefer": True,
        "join": False,
        "labels": [
            [k, v]
            for k, v in dl.action_labels(None, GUID, "Default", True, False).items()
        ],
    }
)
orders = {name: dl.mode_order(built[name]) for name in PROFILES}
orders["none"] = dl.mode_order(None)
texts = []
for spec in PROFILES["tree"]["inputs"][GUID]:
    for seq in spec["sequences"]:
        for a in seq or []:
            texts.append({"action": a, "text": dl.action_text(build_action(a))})

with open(sys.argv[2], "w", encoding="utf-8") as fh:
    fh.write(
        json.dumps(
            {"profiles": PROFILES, "cases": cases, "orders": orders, "texts": texts},
            indent=1,
            ensure_ascii=False,
        )
        + chr(10)
    )
