# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Export / Import Device entry points (D-FIXLIST-B2, 08 S111): Tools ›
Device Setup › Export / Import Device opens the one window on its Export
tab, and a Home card's Export Device… / Import Device… open the same window
(DialogDevicePack.qml) on the matching tab with the card's device. The old
box (DialogDeviceExport.qml, gremlin/ui/device_export.py) is gone.

The off-screen part runs the real program in its own process
(b2_card_smoke.py)."""

from __future__ import annotations

from pathlib import Path

_HERE = Path(__file__).resolve().parent
_ROOT = _HERE.parents[1]


def test_the_old_export_box_is_gone() -> None:
    assert not (_ROOT / "qml" / "DialogDeviceExport.qml").exists()
    assert not (_ROOT / "gremlin" / "ui" / "device_export.py").exists()
    main = (_ROOT / "joystick_gremlin.py").read_text(encoding="utf-8")
    assert "device_export" not in main
    page = (_ROOT / "qml" / "StatusPage.qml").read_text(encoding="utf-8")
    assert "DialogDeviceExport" not in page
