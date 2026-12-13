# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
"""Writes golden.json: what Python's `osc_persist.osc_label` and `references.input_label`
answer, so the Rust main facts (main_facts.rs) can be compared with them.

Run from the repo root with the Poetry interpreter and a temporary USERPROFILE:
    python native/crates/app/src/main_facts/testdata/gen_golden.py

The fakes (the Rust test repeats them): OSC's rows hold button 1 "/fire" and axis 2
"/throttle"; the mapping names an input "<type> <id> (db)" and raises for id 99.
"""

from __future__ import annotations

import json
import os
import pathlib
import sys
from types import SimpleNamespace

ROOT = pathlib.Path(__file__).resolve().parents[6]
sys.path.insert(0, str(ROOT))

from PySide6 import QtCore  # noqa: E402

app = QtCore.QCoreApplication.instance() or QtCore.QCoreApplication([])

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import osc_persist, references  # noqa: E402
from gremlin.types import InputType  # noqa: E402

OUT = pathlib.Path(__file__).with_name("golden.json")


class Rows:
    def by_number(self, input_type: InputType, input_id: int):  # noqa: ANN201
        if (input_type, input_id) == (InputType.JoystickButton, 1):
            return SimpleNamespace(label="/fire")
        if (input_type, input_id) == (InputType.JoystickAxis, 2):
            return SimpleNamespace(label="/throttle")
        return None


class Mapping:
    def input_name(self, key: tuple) -> str:
        input_type, input_id = key
        if input_id == 99:
            raise KeyError(input_id)
        return f"{InputType.to_string(input_type)} {input_id} (db)"


def main() -> None:
    osc_persist.osc_rows = lambda: Rows()  # type: ignore[assignment]
    osc = []
    for t, i in [
        (InputType.JoystickButton, 1),
        (InputType.JoystickAxis, 2),
        (InputType.JoystickButton, 7),
        (InputType.JoystickHat, 3),
        (InputType.JoystickAxis, 9),
    ]:
        osc.append(
            {"type": InputType.to_string(t), "id": i, "label": osc_persist.osc_label(t, i)}
        )
    labels = []
    for t in (
        InputType.JoystickAxis,
        InputType.JoystickButton,
        InputType.JoystickHat,
        InputType.Mouse,
        InputType.VirtualButton,
    ):
        for i in (1, 3, 7, 9, 99):
            for with_mapping in (False, True):
                got = references.input_label(
                    t, i, mapping=Mapping() if with_mapping else None
                )
                labels.append(
                    {
                        "type": InputType.to_string(t),
                        "id": i,
                        "mapping": with_mapping,
                        "label": got,
                    }
                )
    OUT.write_text(
        json.dumps({"osc": osc, "labels": labels}, indent=1, ensure_ascii=False) + "\n",
        encoding="utf-8",
    )
    print(f"wrote {OUT} ({len(osc)} osc, {len(labels)} labels)")


if __name__ == "__main__":
    main()
    sys.stdout.flush()
    os._exit(0)
