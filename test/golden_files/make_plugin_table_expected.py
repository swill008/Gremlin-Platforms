# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Golden record of the action types the program offers (`PluginManager`): tag, shown
name and input types in the plugin order, for the Rust twin
`native/crates/actions/src/plugin_table.rs` (ACT-INSTALL: `EditorWorld::actions_for`).

    set USERPROFILE=%TEMP%\\gp
    python test/golden_files/make_plugin_table_expected.py

Writes `test/golden_files/plugin_table_expected.json`: a list of
{"tag", "name", "input_types": [InputType names], "needs_vjoy": bool}. Never imports
`joystick_gremlin`; exits on a USERPROFILE that is not temporary.
"""

import os
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1]))

import gremlin.windows_event_hook as _hook  # noqa: E402

_hook.enabled = False

import json  # noqa: E402

if "temp" not in os.environ.get("USERPROFILE", "").lower():
    print("USERPROFILE must be a temporary folder")
    os._exit(2)

from gremlin.plugin_manager import PluginManager  # noqa: E402

table = [
    {
        "tag": entry.tag,
        "name": entry.name,
        "input_types": [t.name for t in entry.input_types],
        "needs_vjoy": entry.tag == "map-to-vjoy",
    }
    for entry in PluginManager().repository.values()
]
(HERE / "plugin_table_expected.json").write_text(
    json.dumps(table, indent=2) + "\n", encoding="utf-8"
)
print(f"{len(table)} action types")
sys.stdout.flush()
os._exit(0)
