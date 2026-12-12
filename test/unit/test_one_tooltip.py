# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""One shared tooltip (01 S136, D-01-ONE-TOOLTIP): no QML file sets its own
tooltip delay. The text scan stays here (it reads source files, no Qt); the
tooltip's behaviour (shown after Style.tooltipDelayMs, wrapped at
Style.tooltipMaxWidth) is test/qml/gremlin_style/tst_one_tooltip.qml, run by
Qt Quick Test (test/qml/test_qml_pieces.py).
"""

from __future__ import annotations

import pathlib
import re

_ROOT = pathlib.Path(__file__).resolve().parents[2]

# A hand-set delay as a number: "ToolTip.delay: 600" on an item, or
# "delay: 400" on a ToolTip / PointerTip (the only QML users of "delay").
_NUMERIC_DELAY = re.compile(r"(?:ToolTip\.|\b)delay\s*:\s*\d")


def test_no_hand_set_tooltip_delays() -> None:
    """No QML file sets its own tooltip delay as a number."""
    found = []
    for top in ("qml", "theme", "action_plugins"):
        for path in sorted((_ROOT / top).rglob("*.qml")):
            for n, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
                if _NUMERIC_DELAY.search(line):
                    rel = path.relative_to(_ROOT).as_posix()
                    found.append(f"{rel}:{n}: {line.strip()}")
    assert found == [], "hand-set tooltip delays:\n" + "\n".join(found)
