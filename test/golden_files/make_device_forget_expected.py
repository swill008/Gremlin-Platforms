# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
# ruff: noqa: E501, ANN202

"""Golden record of `gremlin.device_forget` for stage J1-D1: fixed cases of
`forget_device(name, guid)` over a faked world (the settings, the device names, the card
key, the History, the notice), recording every call the module makes outside itself, in
order.

`device_forget_expected.json` was made by the Python `gremlin/device_forget.py` of
commit 0cb392b4 (before the facade):

    set USERPROFILE=%TEMP%\\gs
    python test/golden_files/make_device_forget_expected.py --old

`--old` loads that commit's file with `git show`. Without it the run uses the current
`gremlin.device_forget`; test/unit/test_device_forget_facade.py compares that run with
the golden file and the Rust test (core/src/device_forget/tests.rs) replays the same
cases. Never run with the real data folder.
"""

from __future__ import annotations

import importlib.util
import json
import sys
import tempfile
import uuid
from pathlib import Path
from types import ModuleType
from typing import Any

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
EXPECTED = HERE / "device_forget_expected.json"
OLD_COMMIT = "0cb392b4"

DEV = "ABCDEF01-2345-6789-ABCD-EF0123456789"
OTHER = "11111111-2222-3333-4444-555555555555"
DEFAULT = [-32768, 0, 0, 32767, True]

CARD = {
    "display/status/hidden-slugs": "stick-a,other,stick-a-pro",
    "display/status/card-order": "other, stick-a ,third",
    "display/status/kept-stubs": "stick-a",
    "display/status/card-sizes": "stick-a=2x1,other=1x1,stick-a-pro=3x3",
    "display/status/card-stacks": "stick-a+other+third|stick-a-pro+x|y+stick-a",
}

CASES = [
    {
        "name": "everything of one device is forgotten",
        "device": "Stick A",
        "guid": DEV,
        "config": dict(CARD),
        "calibration": {
            DEV: {"1": [-100, 0, 0, 100, False], "2": DEFAULT, "3": [0, 1, 2, 3, True]},
            OTHER: {"1": [5, 5, 5, 5, False]},
        },
        "aliases": [[DEV, "Mine"], [OTHER, "Theirs"], ["keyboard", "K"]],
    },
    {
        "name": "no name: only the alias and the calibration",
        "device": "  ",
        "guid": "{" + DEV.lower() + "}",
        "config": dict(CARD),
        "calibration": {DEV: {"1": [-1, 0, 0, 1, True]}},
        "aliases": [[DEV, "Mine"]],
    },
    {
        "name": "no id: only the card settings",
        "device": "Stick A",
        "guid": "not an id",
        "config": dict(CARD),
        "calibration": {DEV: {"1": [-1, 0, 0, 1, True]}},
        "aliases": [[DEV, "Mine"]],
    },
    {
        "name": "nothing to forget gives no History entry",
        "device": "Nobody",
        "guid": OTHER,
        "config": dict(CARD),
        "calibration": {DEV: {"1": [-1, 0, 0, 1, True]}},
        "aliases": [[DEV, "Mine"]],
    },
    {
        "name": "settings that are not there are skipped",
        "device": "Stick A",
        "guid": DEV,
        "config": {"display/status/hidden-slugs": "stick-a"},
        "calibration": {},
        "aliases": [],
    },
    {
        "name": "a calibration equal to the default by Python equality stays",
        "device": "",
        "guid": DEV.replace("-", ""),
        "config": {},
        "calibration": {
            DEV: {
                "1": [-32768, 0.0, 0, 32767.0, 1],
                "2": [],
                "3": [-32768, 0, 0, 32767, True, 1],
                "4": None,
            }
        },
        "aliases": [],
    },
    {
        "name": "stored values that are not text",
        "device": "Stick A",
        "guid": "",
        "config": {
            "display/status/hidden-slugs": None,
            "display/status/card-order": 0,
            "display/status/card-sizes": ["stick-a=1x1"],
            "display/status/card-stacks": "stick-a",
        },
        "calibration": {},
        "aliases": [],
    },
    {
        "name": "a stack left with one card ends, an empty list stays empty",
        "device": "Stick A",
        "guid": "",
        "config": {
            "display/status/card-stacks": "stick-a+other|a+b+c|stick-a+stick-a+other",
            "display/status/hidden-slugs": "",
            "display/status/kept-stubs": " stick-a , ",
        },
        "calibration": {},
        "aliases": [],
    },
]


def load_old() -> ModuleType:
    """The module as it was before the facade."""
    sys.path.insert(0, str(ROOT / "test"))
    import proc_tree  # type: ignore[import-not-found]

    text = proc_tree.run(
        ["git", "show", f"{OLD_COMMIT}:gremlin/device_forget.py"],
        cwd=ROOT,
        timeout=60,
        text=True,
        encoding="utf-8",
    ).stdout
    folder = Path(tempfile.mkdtemp(prefix="old_forget_"))
    path = folder / "old_gremlin_device_forget.py"
    path.write_text(text, encoding="utf-8")
    spec = importlib.util.spec_from_file_location("old_gremlin_device_forget", path)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    sys.modules["old_gremlin_device_forget"] = module
    spec.loader.exec_module(module)
    return module


def _json(value: object) -> object:
    return json.loads(json.dumps(value, default=str))


def run_case(module: ModuleType, case: dict) -> list:
    """One case's events, in order."""
    import gremlin.config
    from gremlin import device_aliases, history
    from gremlin.modules import store
    from gremlin.signal import signal

    out: list = []
    config: dict[str, Any] = json.loads(json.dumps(case["config"]))
    calibration = json.loads(json.dumps(case["calibration"]))
    alias_key = "devices/display/aliases"
    config[alias_key] = json.loads(json.dumps(case["aliases"]))

    for device, axes in calibration.items():
        for axis, value in axes.items():
            config[f"calibration/{device}/{axis}"] = value

    class FakeConfiguration:
        def exists(self, section: str, group: str, name: str) -> bool:
            out.append(["cfg", "exists", f"{section}/{group}/{name}"])
            return f"{section}/{group}/{name}" in config

        def value(self, section: str, group: str, name: str) -> object:
            out.append(["cfg", "value", f"{section}/{group}/{name}"])
            return json.loads(json.dumps(config[f"{section}/{group}/{name}"]))

        def entries(self, section: str, group: str, only_exposed: bool = True) -> list:
            out.append(["cfg", "entries", section, group, only_exposed])
            if section == "calibration":
                return list(calibration.get(group, {}))
            return []

        def set(self, section: str, group: str, name: str, value: object) -> None:
            out.append(["cfg", "set", f"{section}/{group}/{name}", _json(value)])
            config[f"{section}/{group}/{name}"] = json.loads(json.dumps(value))

    def ensure() -> None:
        out.append(["alias", "ensure"])

    def forget(gone: Any) -> bool:  # noqa: ANN401
        rows = config[alias_key]
        kept = []
        dropped = []
        for row in rows:
            try:
                uid = str(uuid.UUID(str(row[0]).strip().strip("{}"))).upper()
            except ValueError:
                kept.append(row)
                continue
            if gone(uid):
                dropped.append(uid)
            else:
                kept.append(row)
        out.append(["alias", "forget", dropped])
        if len(kept) == len(rows):
            return False
        config[alias_key] = kept
        return True

    def card_key(name: str) -> str:
        out.append(["store", "card_key", name])
        return "-".join(name.lower().split()) or "device"

    def title(keys: list) -> str:
        out.append(["title", list(keys)])
        return "Settings: " + ", ".join(keys)

    def record(
        kind: str, text: str, subject: object, before: object, after: object
    ) -> None:
        out.append(["history", kind, text, _json(subject), _json(before), _json(after)])

    patches = [
        (module, "Configuration", FakeConfiguration),
        (device_aliases, "_ensure", ensure),
        (device_aliases, "forget", forget),
        (store, "card_key", card_key),
        (gremlin.config, "settings_history_title", title),
        (history, "record", record),
    ]
    saved = [(obj, name, getattr(obj, name)) for obj, name, _ in patches]
    for obj, name, value in patches:
        setattr(obj, name, value)

    def on_config() -> None:
        out.append(["notice", "configChanged"])

    signal.configChanged.connect(on_config)
    try:
        out.append(["op", "forget_device", case["device"], case["guid"]])
        try:
            module.forget_device(case["device"], case["guid"])
        except Exception as e:  # noqa: BLE001
            out.append(["raised", type(e).__name__, str(e)])
        out.append(["after", _json(config)])
    finally:
        signal.configChanged.disconnect(on_config)
        for obj, name, value in saved:
            setattr(obj, name, value)
    return out


def run(module: ModuleType) -> list:
    """Every case: the case with its "events"."""
    return [{**case, "events": run_case(module, case)} for case in CASES]


def main() -> None:
    sys.path.insert(0, str(ROOT))

    import gremlin.windows_event_hook as _hooks  # noqa: E402

    # No keyboard or mouse hook on this PC, whatever the modules start on import.
    _hooks.enabled = False
    if "--old" in sys.argv:
        module = load_old()
    else:
        from gremlin import device_forget as module
    record = run(module)
    EXPECTED.write_text(
        json.dumps(record, indent=1, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    print(f"wrote {len(record)} cases to {EXPECTED}")


if __name__ == "__main__":
    main()
