# SPDX-License-Identifier: GPL-3.0-only
# ruff: noqa: ANN001, ANN002, ANN201
"""Writes golden.json for binding_pages::live_follow (H24 part 2): the real
gremlin.ui.live_follow driven through a script of calls and a grid of follows() inputs.

Run from the repo root with a temporary USERPROFILE, the venv python, this file.
"""

from __future__ import annotations

import itertools
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[7]))

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

import gremlin.ui.live_follow as lf  # noqa: E402

STATE = {"on": True, "suspended": False, "runtime": False}


class FakeConfig:
    def value(self, *path):
        assert path == ("ui", "general", "input-highlighting")
        return STATE["on"]


lf.Configuration = FakeConfig
lf.shared_state.suspend_input_highlighting = lambda: STATE["suspended"]
lf.shared_state.runtime_active = lambda: STATE["runtime"]


def main() -> None:
    live = lf.LiveInputs()
    script = [
        ["index", "a", ""],
        ["index", "b", "axis"],
        ["index", "b", "button"],
        ["index", "a", "hat"],
        ["known", "a"],
        ["known", "zz"],
        ["value_of", "a"],
        ["kind_at", 0],
        ["kind_at", 1],
        ["kind_at", 9],
        ["set", "a", "button", 1],
        ["set", "c", "axis", -0.25],
        ["value_of", "a"],
        ["value_of", "c"],
        ["kind_at", 2],
        ["value_at", 2],
        ["value_at", 0],
        ["value_at", -1],
        ["index", "c", "button"],
        ["set", "a", "hat", 0],
        ["kind_at", 0],
    ]
    steps = []
    for call in script:
        result = getattr(live, call[0] if call[0] != "set" else "set")(*call[1:])
        steps.append({"call": call, "ret": result})
    grid = []
    for kind, value, was, syn, on, susp, run in itertools.product(
        ["axis", "button", "hat", ""],
        [-1.0, 0.0, 0.5, 0.51, 1.0],
        [0.0, 0.5, 0.6, 1.0],
        [False, True],
        [False, True],
        [False, True],
        [False, True],
    ):
        STATE.update(on=on, suspended=susp, runtime=run)
        grid.append(
            [kind, value, was, syn, on, susp, run, lf.follows(kind, value, was, syn)]
        )
    out = {"steps": steps, "grid": grid}
    target = Path(__file__).with_name("golden.json")
    target.write_text(json.dumps(out, separators=(",", ":")) + "\n", encoding="utf-8")
    print("wrote", target, len(steps), len(grid))


if __name__ == "__main__":
    main()
