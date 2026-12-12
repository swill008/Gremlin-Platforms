# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
"""Writes golden.json: what the real Python Tools class (the frozen copy of
gremlin/ui/tools.py) does for fake collaborators: its result text and every call
it made, in order.

Run from the repo root with the Poetry Python and a temporary USERPROFILE:
    python native/crates/ui/src/tools_window/testdata/gen_golden.py
"""

from __future__ import annotations

import importlib.util
import json
import os
import pathlib
import sys

from PySide6 import QtCore

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[5]
sys.path.insert(0, str(ROOT))

app = QtCore.QCoreApplication.instance() or QtCore.QCoreApplication([])
spec = importlib.util.spec_from_file_location("frozen_tools", HERE / "frozen_tools.py")
assert spec and spec.loader
frozen = importlib.util.module_from_spec(spec)
spec.loader.exec_module(frozen)

LOG: list[str] = []


class Emitter:
    def __init__(self, name: str) -> None:
        self.name = name

    def emit(self) -> None:
        LOG.append(f"emit {self.name}")


class FakeSignal:
    profileChanged = Emitter("profileChanged")
    reloadCurrentInputItem = Emitter("reloadCurrentInputItem")
    configChanged = Emitter("configChanged")


class FakeMapper:
    def __init__(self, profile: object) -> None:
        LOG.append("mapper")

    def generate_module_mappings(self, src: list, dst: list, options: object) -> str:
        LOG.append(
            "generate "
            + json.dumps(
                [src, dst, options.mode, options.repeat, options.overwrite,
                 options.claim_outputs, options.toolbar_mode]
            )
        )
        return "Made 2 actions"


class FakeConfig:
    def __init__(self, remember: object, used: object) -> None:
        self.remember, self.used = remember, used

    def exists(self, *key: str) -> bool:
        LOG.append("exists " + "/".join(key))
        if key[-1] == "remember-overwrite":
            return self.remember is not None
        return self.used is not None

    def value(self, *key: str) -> object:
        LOG.append("value " + "/".join(key))
        return self.remember if key[-1] == "remember-overwrite" else self.used

    def set(self, *args: object) -> None:
        LOG.append("set " + json.dumps(list(args)))


def options(mode: str, repeat: bool, overwrite: bool, claim: bool, tb: str) -> object:
    return type("O", (), dict(mode=mode, repeat=repeat, overwrite=overwrite,
                              claim_outputs=claim, toolbar_mode=tb))


def run(profile: object, remember: object, used: object, call: str, args: list) -> dict:
    LOG.clear()
    frozen.shared_state = type("S", (), {"current_profile": profile})
    frozen.auto_mapping_tool = type(
        "A", (), {"AutoMappingTool": FakeMapper,
                  "AutoMappingToolOptions": options},
    )
    frozen.signal = type("G", (), {"signal": FakeSignal})
    frozen.config = type("C", (), {"Configuration": lambda: FakeConfig(remember, used)})
    tools = frozen.Tools()
    result = getattr(tools, call)(*args)
    return {"result": result, "log": list(LOG)}


CASES = {}
SRC = {"b": True, "a": False, "c": True, "\u00e9": True}
DST = {"v2": True, "v1": True}
for profile in (None, object()):
    for remember in (None, False, True):
        for used in (None, False, True):
            for overwrite in (False, True):
                has = int(profile is not None)
                name = f"p{has}_r{remember}_u{used}_o{int(overwrite)}"
                args = ["Default", list(SRC.items()), list(DST.items()), overwrite,
                        True, True, "tb"]
                CASES["create_" + name] = {
                    "profile": profile is not None,
                    "remember": remember,
                    "used": used,
                    "args": args,
                    **run(profile, remember, used, "createMappings",
                          ["Default", SRC, DST, overwrite, True, True, "tb"]),
                }
for remember, used in (
    (None, None), (True, None), (True, False), (True, True), (None, True)
):
    CASES[f"last_{remember}_{used}"] = {
        "profile": True, "remember": remember, "used": used, "args": [],
        **run(object(), remember, used, "lastOverwriteUsedInputs", []),
    }
CASES["defaults"] = {
    "profile": True, "remember": None, "used": None,
    "args": ["m", [], [], False, False],
    **run(object(), None, None, "createMappings", ["m", {}, {}, False, False]),
}
(HERE / "golden.json").write_text(
    json.dumps(CASES, indent=1, ensure_ascii=True, sort_keys=True) + "\n",
    encoding="utf-8",
)
print("golden.json written:", len(CASES))
sys.stdout.flush()
os._exit(0)
