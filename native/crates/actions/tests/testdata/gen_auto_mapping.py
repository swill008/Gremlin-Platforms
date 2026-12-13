# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
"""Writes auto_mapping.json: what `gremlin.auto_mapping_tool.AutoMappingTool.generate_module_mappings`
answers for each case (the result line, the Map to vJoy actions it made, each input's number of
bindings after, the claims it wrote). The profile is a small fake (inputs by key); the module lists,
the driver limits and the plugged-in devices are the case's data.

Run from the repo root with the project's Python and a temporary USERPROFILE:
    python native/crates/actions/tests/testdata/gen_auto_mapping.py
"""
from __future__ import annotations

import json
import pathlib
import sys
import tempfile
import os
import uuid
from types import SimpleNamespace
from unittest import mock

os.environ["USERPROFILE"] = tempfile.mkdtemp(prefix="automap_up_")
HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[4]
sys.path.insert(0, str(ROOT))

from unittest.mock import MagicMock  # noqa: E402

# Only the pure mapper is run: the program's stacks (the driver wrapper, the profile, the
# registry, the store, the output layer, the Map to vJoy plugin) are stubs; `gremlin.types`,
# `gremlin.modules.claim` and the module owner's `merge_claim_into_output` are the real ones.
for _name in (
    "dill", "action_plugins", "action_plugins.map_to_vjoy", "gremlin.device_initialization",
    "gremlin.profile", "gremlin.modules.output", "gremlin.modules.registry",
    "gremlin.modules.store",
):
    sys.modules[_name] = MagicMock()

from gremlin import auto_mapping_tool as amt  # noqa: E402
from gremlin import types  # noqa: E402
from gremlin.auto_mapping_tool import AutoMappingTool, AutoMappingToolOptions  # noqa: E402

DEV1 = "11111111-1111-4111-8111-111111111111"
DEV2 = "22222222-2222-4222-8222-222222222222"
DEV3 = "33333333-3333-4333-8333-333333333333"
T = {"axis": types.InputType.JoystickAxis, "button": types.InputType.JoystickButton,
     "hat": types.InputType.JoystickHat}


def rng(a, b):
    return list(range(a, b + 1))


def src(slug, name, guid, claim, folder_devices=None):
    return {"slug": slug, "name": name, "guid": guid, "dir": f"M/{slug}",
            "claim": {"buttons": claim.get("buttons", []), "axes": claim.get("axes", []),
                      "hats": claim.get("hats", []), "friendly": claim.get("friendly", {})},
            "folder_devices": folder_devices or []}


def dst(slug, name, vid, claim):
    return {"slug": slug, "name": name, "vjoyId": vid,
            "claim": {"buttons": claim.get("buttons", []), "axes": claim.get("axes", []),
                      "hats": claim.get("hats", []), "friendly": claim.get("friendly", {})}}


def lim(axes=(), buttons=(), hats=()):
    return {"axes": list(axes), "buttons": list(buttons), "hats": list(hats)}


FULL = lim(rng(1, 8), rng(1, 128), rng(1, 4))

CASES = [
    {"name": "claimed_and_driver_limits",
     "sources": [src("nxt", "NXT", DEV1, {"buttons": rng(1, 60)})],
     "dests": [dst("vjoy_3", "vJoy 3", 3, {"buttons": rng(1, 56)})],
     "limits": {"3": lim(buttons=rng(1, 58))},
     "select": [["nxt"], ["vjoy_3"]], "options": {"mode": "Default"}},
    {"name": "claim_outputs_first",
     "sources": [src("nxt", "NXT", DEV1, {"buttons": rng(1, 60), "friendly": {"button:1": "Fire"}})],
     "dests": [dst("vjoy_3", "vJoy 3", 3, {"buttons": rng(1, 56), "friendly": {"button:2": "Two"}})],
     "limits": {"3": lim(buttons=rng(1, 58))},
     "select": [["nxt"], ["vjoy_3"]], "options": {"mode": "Default", "claim_outputs": True}},
    {"name": "claim_outputs_write_refused",
     "sources": [src("nxt", "NXT", DEV1, {"buttons": rng(1, 4)})],
     "dests": [dst("vjoy_1", "vJoy 1", 1, {"buttons": rng(1, 2)})],
     "limits": {"1": FULL}, "write_ok": False,
     "select": [["nxt"], ["vjoy_1"]], "options": {"mode": "Default", "claim_outputs": True}},
    {"name": "all_kinds_toolbar_mode",
     "sources": [src("evo", "EVO", DEV1, {"axes": [1, 2, 9], "buttons": [1, 2, 3], "hats": [1]})],
     "dests": [dst("vjoy_1", "vJoy 1", 1, {"axes": [1, 2, 9], "buttons": [1, 2, 3], "hats": [1]})],
     "limits": {"1": FULL},
     "select": [["evo"], ["vjoy_1"]], "options": {"mode": "Flight", "toolbar_mode": "Default"}},
    {"name": "toolbar_same_mode",
     "sources": [src("evo", "EVO", DEV1, {"buttons": [1]})],
     "dests": [dst("vjoy_1", "vJoy 1", 1, {"buttons": [1]})],
     "limits": {"1": FULL},
     "select": [["evo"], ["vjoy_1"]], "options": {"mode": "Default", "toolbar_mode": "Default"}},
    {"name": "second_module_left_without_output",
     "sources": [src("nxt", "NXT", DEV1, {"buttons": [1]}), src("evo", "EVO", DEV2, {"buttons": [1]}),
                 src("pedals", "", DEV3, {"axes": [1]})],
     "dests": [dst("vjoy_1", "vJoy 1", 1, {"buttons": [1], "axes": [1]})],
     "limits": {"1": FULL},
     "select": [["nxt", "evo", "pedals"], ["vjoy_1"]], "options": {"mode": "Default"}},
    {"name": "combine_onto_selected_outputs",
     "sources": [src("nxt", "NXT", DEV1, {"buttons": [1, 2]}), src("evo", "EVO", DEV2, {"buttons": [1, 2]}),
                 src("pedals", "Pedals", DEV3, {"axes": [1]})],
     "dests": [dst("vjoy_1", "vJoy 1", 1, {"buttons": [1, 2], "axes": [1]}),
               dst("vjoy_2", "vJoy 2", 2, {"buttons": [1, 2], "axes": [1]})],
     "limits": {"1": FULL, "2": FULL},
     "select": [["nxt", "evo", "pedals"], ["vjoy_1", "vjoy_2"]],
     "options": {"mode": "Default", "repeat_vjoy_inputs": True}},
    {"name": "nothing_claimed_says_so",
     "sources": [src("nxt", "NXT", DEV1, {"buttons": [1, 2, 3]})],
     "dests": [dst("vjoy_1", "vJoy 1", 1, {})],
     "limits": {"1": FULL},
     "select": [["nxt"], ["vjoy_1"]], "options": {"mode": "Default"}},
    {"name": "nothing_the_driver_has",
     "sources": [src("nxt", "NXT", DEV1, {"buttons": [1, 2, 3]})],
     "dests": [dst("vjoy_1", "vJoy 1", 1, {"buttons": [1, 2, 3]})],
     "limits": {"1": lim()},
     "select": [["nxt"], ["vjoy_1"]], "options": {"mode": "Default"}},
    {"name": "vjoy_read_back_as_input",
     "sources": [src("nxt", "NXT", DEV1, {"buttons": [1, 2, 3, 7], "axes": [1]})],
     "dests": [dst("vjoy_1", "vJoy 1", 1, {"buttons": [1, 2, 3, 7], "axes": [1]})],
     "limits": {"1": None},
     "select": [["nxt"], ["vjoy_1"]], "options": {"mode": "Default"}},
    {"name": "inputs_with_actions_are_kept_and_used_outputs_skipped",
     "sources": [src("nxt", "NXT", DEV1, {"buttons": [1, 2, 3, 4]}), src("evo", "EVO", DEV2, {"buttons": [1, 2]})],
     "dests": [dst("vjoy_1", "vJoy 1", 1, {"buttons": [1, 2, 3, 4]}),
               dst("vjoy_2", "vJoy 2", 2, {"buttons": [1, 2]})],
     "limits": {"1": FULL, "2": FULL},
     "existing": [
         {"device": DEV1, "type": "button", "id": 1, "mode": "Default", "vjoy": [1, "button", 1]},
         {"device": DEV2, "type": "button", "id": 1, "mode": "Default", "vjoy": [1, "button", 3]},
         {"device": DEV1, "type": "button", "id": 2, "mode": "Other", "vjoy": [1, "button", 2]},
     ],
     "select": [["nxt", "evo"], ["vjoy_1", "vjoy_2"]], "options": {"mode": "Default"}},
    {"name": "overwrite_removes_and_remakes",
     "sources": [src("nxt", "NXT", DEV1, {"buttons": [1, 2, 3]})],
     "dests": [dst("vjoy_1", "vJoy 1", 1, {"buttons": [1, 2, 3]})],
     "limits": {"1": FULL},
     "existing": [
         {"device": DEV1, "type": "button", "id": 1, "mode": "Default", "vjoy": [1, "button", 1]},
         {"device": DEV2, "type": "button", "id": 5, "mode": "Default", "vjoy": [1, "button", 3]},
     ],
     "select": [["nxt"], ["vjoy_1"]], "options": {"mode": "Default", "overwrite_used_inputs": True}},
    {"name": "overwrite_with_nothing_to_make_still_notes_unsaved",
     "sources": [src("nxt", "NXT", DEV1, {"buttons": [1]})],
     "dests": [dst("vjoy_1", "vJoy 1", 1, {"buttons": [1]})],
     "limits": {"1": FULL}, "can_create": False,
     "existing": [{"device": DEV1, "type": "button", "id": 1, "mode": "Default", "vjoy": [2, "button", 1]}],
     "select": [["nxt"], ["vjoy_1"]], "options": {"mode": "Default", "overwrite_used_inputs": True}},
    {"name": "no_vjoy_output_to_make_an_action_on",
     "sources": [src("nxt", "NXT", DEV1, {"buttons": [1, 2]})],
     "dests": [dst("vjoy_1", "vJoy 1", 1, {"buttons": [1, 2]})],
     "limits": {"1": FULL}, "can_create": False,
     "select": [["nxt"], ["vjoy_1"]], "options": {"mode": "Default"}},
    {"name": "source_by_folder_one_device_and_unreadable_id",
     "sources": [src("a", "A", "", {"buttons": [1]}, folder_devices=[DEV1]),
                 src("b", "B", "", {"buttons": [1]}, folder_devices=[DEV2, DEV3]),
                 src("c", "C", "not-an-id", {"buttons": [1]})],
     "dests": [dst("vjoy_1", "vJoy 1", 1, {"buttons": [1]}), dst("vjoy_2", "vJoy 2", 2, {"buttons": [1]}),
               dst("vjoy_3", "vJoy 3", 3, {"buttons": [1]})],
     "limits": {"1": FULL, "2": FULL, "3": FULL},
     "select": [["a", "b", "c"], ["vjoy_1", "vjoy_2", "vjoy_3"]], "options": {"mode": "Default"}},
    {"name": "no_input_module_selected",
     "sources": [src("nxt", "NXT", DEV1, {"buttons": [1]})],
     "dests": [dst("vjoy_1", "vJoy 1", 1, {"buttons": [1]})],
     "limits": {"1": FULL}, "select": [[], ["vjoy_1"]], "options": {"mode": "Default"}},
    {"name": "no_output_module_selected",
     "sources": [src("nxt", "NXT", DEV1, {"buttons": [1]})],
     "dests": [dst("vjoy_1", "vJoy 1", 1, {"buttons": [1]})],
     "limits": {"1": FULL}, "select": [["nxt"], []], "options": {"mode": "Default"}},
]


class Item:
    def __init__(self, key):
        self.key = key
        self.input_type = T[key[1]]
        self.action_sequences = []


class FakeProfile:
    def __init__(self):
        self.items = {}
        self.library = SimpleNamespace(release=lambda roots: None)

    def get_input_item(self, guid, input_type, input_id, mode, create_if_missing=False):
        key = (str(guid), input_type.name.replace("Joystick", "").lower(), int(input_id), mode)
        if key not in self.items:
            self.items[key] = Item(key)
        return self.items[key]

    def roots_of(self, items):
        return []

    def vjoy_outputs_used(self, mode):
        used = []
        for key, item in self.items.items():
            if key[3] == mode:
                for target in item.action_sequences:
                    used.append(target)
        return used


def run_case(case):
    profile = FakeProfile()
    for ex in case.get("existing", []):
        item = profile.get_input_item(uuid.UUID(ex["device"]), T[ex["type"]], ex["id"], ex["mode"], True)
        vid, vtype, vinput = ex["vjoy"]
        item.action_sequences.append(types.VjoyInput(vid, T[vtype], vinput))
    written = []
    created = []
    dests = [dict(d, claim=dict(d["claim"])) for d in case["dests"]]
    srcs = [dict(s) for s in case["sources"]]
    by_dir = {s["dir"]: s["folder_devices"] for s in srcs}

    def merge(dest, claim):
        if case.get("write_ok", True):
            out = real_merge(dest, claim)
            written.append({"slug": dest["slug"], "buttons": out["buttons"], "axes": out["axes"], "hats": out["hats"]})
            return out
        return dest["claim"]

    def source_uuid(self, source):
        text = str(source.get("guid") or "").strip()
        if text:
            try:
                return uuid.UUID(text)
            except ValueError:
                return None
        users = by_dir.get(source.get("dir"), [])
        return uuid.UUID(users[0]) if len(users) == 1 else None

    def create_new_mapping(self, item, target):
        if not case.get("can_create", True):
            return False
        item.action_sequences.append(target)
        created.append([str(item.key[0]), item.key[1], item.key[2], item.key[3],
                        target.vjoy_id, target.input_type.name.replace("Joystick", "").lower(), target.input_id])
        self._created_mappings.append(target)
        return True

    def vjoy_limits(self, vjoy_id):
        entry = case["limits"].get(str(vjoy_id), {"axes": [], "buttons": [], "hats": []})
        if entry is None:
            return None
        return {k: set(v) for k, v in entry.items()}

    mapper = AutoMappingTool(profile)
    options = AutoMappingToolOptions(
        mode=case["options"].get("mode", "Default"),
        repeat_vjoy_inputs=case["options"].get("repeat_vjoy_inputs", False),
        overwrite_used_inputs=case["options"].get("overwrite_used_inputs", False),
        claim_outputs=case["options"].get("claim_outputs", False),
        toolbar_mode=case["options"].get("toolbar_mode", ""),
    )
    with (
        mock.patch.object(amt.auto_mapping_tool, "input_modules", return_value=srcs),
        mock.patch.object(amt.auto_mapping_tool, "output_modules", return_value=dests),
        mock.patch.object(amt.auto_mapping_tool, "merge_claim_into_output", merge),
        mock.patch.object(AutoMappingTool, "_vjoy_limits", vjoy_limits),
        mock.patch.object(AutoMappingTool, "_source_uuid", source_uuid),
        mock.patch.object(AutoMappingTool, "_create_new_mapping", create_new_mapping),
    ):
        report = mapper.generate_module_mappings(case["select"][0], case["select"][1], options)
    after = sorted(
        [[k[0], k[1], k[2], k[3], len(i.action_sequences)] for k, i in profile.items.items()]
    )
    return {"name": case["name"], "report": report, "created": created, "after": after, "written": written}


real_merge = amt.auto_mapping_tool.merge_claim_into_output


def main():
    out = {"cases": [{**c, **{"expected": run_case(c)}} for c in CASES]}
    path = HERE / "auto_mapping.json"
    path.write_text(json.dumps(out, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
    print("wrote", path)


if __name__ == "__main__":
    main()
