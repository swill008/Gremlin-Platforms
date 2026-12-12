# ruff: noqa: ANN001, ANN201, E501
"""Golden for dest_text.rs: runs the real gremlin/modules/wiring.py (`vjoy_dest` and
`xbox_dest` with short=True) and gremlin/modules/claim.py (`claim_ids`, `claim_allows`) over
fake output modules described in plain data the Rust tests read too.

    USERPROFILE=<temp dir> <venv python> -I gen_dest_text.py <repo root> golden.json
"""

import json
import logging
import sys

sys.path.insert(0, sys.argv[1])
import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin.modules import claim, output, wiring  # noqa: E402
from gremlin.types import InputType  # noqa: E402

CLAIMS = [
    {},
    {
        "buttons": [
            3,
            1,
            "2",
            3,
            0,
            -1,
            "x",
            2.7,
            True,
            None,
            " 4 ",
            "1_0",
            "1__1",
            "٣",
            [5],
            {},
        ]
    },
    {"buttons": 5},
    {"buttons": 2.5},
    {"buttons": True},
    {"buttons": 0},
    {"buttons": False},
    {"buttons": None},
    {"buttons": ""},
    {"buttons": "1290"},
    {"buttons": {"7": 1, "x": 2, "3": 0}},
    {"axes": [1, 2, 8], "hats": "12"},
    {"hats": 3},
    {"keys": [5, 5, 1]},
    {
        "buttons": [
            2**70,
            "123456789012345678901234",
            1e30,
            2**64 + 1,
            -(2**70),
            float("nan"),
            3,
        ]
    },
    {"buttons": [1, float("inf")]},
    {"buttons": 2**70},
    {"buttons": float("nan")},
]
KINDS = ["button", "axis", "hat", "key", "", "other"]

cases = {"claims": CLAIMS, "claim_ids": [], "vjoy": [], "xbox": []}
for index, c in enumerate(CLAIMS):
    for kind in KINDS:
        try:
            cases["claim_ids"].append(
                {"claim": index, "kind": kind, "ids": claim.claim_ids(c, kind)}
            )
        except Exception as exc:  # noqa: BLE001
            cases["claim_ids"].append(
                {"claim": index, "kind": kind, "raised": [type(exc).__name__, str(exc)]}
            )

MODULES = {1: ("vJoy Out", 1), 2: ("", 0), 3: ("Bad Claim", 2), 4: ("Axes", 11)}
output.vjoy_module_name = lambda vid: MODULES.get(int(vid), ("", 0))[0]
output.vjoy_claim = lambda vid: CLAIMS[MODULES.get(int(vid), ("", 0))[1]]
cases["modules"] = {str(k): {"name": v[0], "claim": v[1]} for k, v in MODULES.items()}
for vid in (1, 2, 3, 4, 9):
    for input_type in InputType:
        for control in (0, 1, 2, 3, 4, 8, 9, 12):
            try:
                text = wiring.vjoy_dest(vid, input_type, control, short=True)
                cases["vjoy"].append(
                    {
                        "id": vid,
                        "type": input_type.value,
                        "control": control,
                        "text": text,
                    }
                )
            except Exception as exc:  # noqa: BLE001
                cases["vjoy"].append(
                    {
                        "id": vid,
                        "type": input_type.value,
                        "control": control,
                        "raised": [type(exc).__name__, str(exc)],
                    }
                )
LOGGED: list = []
logging.getLogger("system").exception = lambda msg, *a, **k: LOGGED.append(str(msg))
TARGETS = [
    "a",
    "LEFT_TRIGGER",
    "dpad",
    "Dpad_Up",
    "lx",
    "",
    "zzzz",
    "Ünïcode",
    "left-thumb",
    "guide",
]
for pad in (1, 2, 4, 7):
    for target in TARGETS:
        LOGGED.clear()
        text = wiring.xbox_dest(pad, target, short=True)
        cases["xbox"].append(
            {"pad": pad, "target": target, "text": text, "logged": list(LOGGED)}
        )

with open(sys.argv[2], "w", encoding="utf-8") as fh:
    json.dump(cases, fh, ensure_ascii=False, indent=1)
    fh.write("\n")
