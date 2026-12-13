# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
"""Writes golden.json: the rows `gremlin.modules.auto_mapping_tool.input_modules()` and
`output_modules()` give for fake registries (the registry, the store's folder lookup and
the output layer's vJoy modules are replaced by the case's data).

Run from the repo root with the Poetry Python and a temporary USERPROFILE:
    python native/crates/ui/src/backends/auto_mapping/testdata/gen_golden.py
"""

from __future__ import annotations

import json
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[6]
sys.path.insert(0, str(ROOT))

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin.modules import auto_mapping_tool, output, registry, store  # noqa: E402


def module(
    slug: str,
    name: str,
    guid: str = "",
    claim: dict | None = None,
    out: bool = False,
    folder: str | None = None,
) -> dict:
    return {
        "slug": slug,
        "dir": folder if folder is not None else f"M/{slug}",
        "name": name,
        "guid": guid,
        "claim": claim if claim is not None else {"axes": [1]},
        "out": out,
    }


def python_module(data: dict) -> registry.Module:
    return registry.Module(
        slug=data["slug"],
        path=pathlib.Path(data["dir"]) / "module.json",
        doc={},
        name=data["name"],
        bound_guid=data["guid"],
        bound_name="",
        direction="dest" if data["out"] else "source",
        claim=data["claim"],
        dir=pathlib.Path(data["dir"]),
    )


CASES = {
    "empty": {"modules": [], "own": {}, "vjoy": []},
    # No axis, button or hat claim: left out; hats or buttons alone count.
    "claims": {
        "modules": [
            module("a", "Alpha", claim={}),
            module("b", "Beta", claim={"keys": [1]}),
            module("c", "Gamma", claim={"hats": [1]}),
            module("d", "Delta", claim={"buttons": [3]}),
            module("e", "Epsilon", claim={"axes": [2]}),
        ],
        "own": {},
        "vjoy": [],
    },
    # Same name by case and spacing, same id by braces, dashes and case; transitive.
    "same_device": {
        "modules": [
            module("a1", "Warthog  Stick", "{AB-CD}"),
            module("a2", "warthog stick", ""),
            module("b1", "Pedals", "{11-22}"),
            module("b2", "Rudder", "11-22"),
            module("b3", "Rudder", "{99}"),
            module("c1", "Throttle", ""),
            module("c2", "Other", ""),
            module("d1", "", "{}"),
            module("d2", "", ""),
        ],
        "own": {},
        "vjoy": [],
    },
    # The kept folder is the device's own folder; else the first of the group.
    "own_folder": {
        "modules": [
            module("old", "Stick", "AA", folder="M/old"),
            module("own", "stick", "AA", folder="M/own"),
            module("x1", "Quad", "", folder="M/x1"),
            module("x2", "QUAD", "", folder="M/x2"),
        ],
        "own": {"Stick|AA": "M/own", "stick|AA": "M/own", "Quad|": "M/none"},
        "vjoy": [],
    },
    # Sorted by lower-cased name, stable for equal names, Unicode kept.
    "sorted": {
        "modules": [
            module("z", "zeta"),
            module("b", "Beta"),
            module("e", "\u00c9clair"),
            module("a", "alpha"),
            module("n", "\u00e9clair 2"),
            module("s", "Stra\u00dfe"),
            module("t", "STRASSE"),
        ],
        "own": {},
        "vjoy": [],
    },
    "vjoy": {
        "modules": [],
        "own": {},
        "vjoy": [
            [3, module("vjoy_3", "vJoy Device 3", "{CC}", out=True)],
            [1, module("vjoy_1", "vJoy Device 1", "", out=True)],
            [2, module("vjoy_2", "vJoy Device 2", " {BB} ", out=True)],
        ],
    },
}


def rows(found: list[dict]) -> list[list]:
    return [[r["name"], r["slug"], r.get("guid"), r.get("vjoyId")] for r in found]


def run(case: dict) -> dict:
    mods = [python_module(m) for m in case["modules"]]
    registry.inputs = lambda: mods
    own = case["own"]
    store.device_dir = lambda name, guid="": pathlib.Path(
        own.get(f"{name}|{guid}", f"M/unknown/{name}|{guid}")
    )
    vjoy = [(int(i), python_module(m)) for i, m in case["vjoy"]]
    output.vjoy_modules = lambda: sorted(vjoy, key=lambda pair: pair[0])
    return {
        "inputs": rows(auto_mapping_tool.input_modules()),
        "outputs": rows(auto_mapping_tool.output_modules()),
    }


def main() -> None:
    out = {name: {**case, **run(case)} for name, case in CASES.items()}
    (HERE / "golden.json").write_text(
        json.dumps(out, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    print(f"wrote {HERE / 'golden.json'}: {len(out)} cases")


if __name__ == "__main__":
    main()
