# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Export / Import Device window words (D-TESTLIST-1 items 7 and 8).

Undo Import is Restore Import (button, message-line link, confirm), and the
window says "file", never "pack". The warning and the link are checked on
the running window in test/parity_ui/test_device_pack_window.py; this file
scans the page's own text (a source scan, not a window test).
"""

from __future__ import annotations

import pathlib
import re

_ROOT = pathlib.Path(__file__).parents[2]
_QML = _ROOT / "qml" / "DialogDevicePack.qml"

_EXISTING = (
    "You can restore the device as it was with Restore Import until you "
    "import the file again or close this window."
)
_NEW = (
    "You can remove the new device with Restore Import until you import "
    "the file again or close this window."
)


def _shown_strings() -> list[str]:
    # Quoted strings, minus objectNames and the dialog's settings name.
    text = _QML.read_text(encoding="utf-8")
    text = re.sub(r"(objectName|name):\s*\"[^\"]*\"", "", text)
    text = "\n".join(ln.split("//")[0] for ln in text.splitlines())
    return re.findall(r"\"([^\"]*)\"", text)


def test_the_page_says_restore_import_and_file() -> None:
    text = _QML.read_text(encoding="utf-8")
    assert '"Replace with This File?"' in text
    assert 'text: "Restore Import"' in text
    assert '"Restore Import?", info.error || "", "Restore Import"' in text
    assert _NEW in text
    assert _EXISTING in text
    shown = _shown_strings()
    assert not [s for s in shown if "pack" in s.lower()], shown
    assert not [s for s in shown if "undo" in s.lower()], shown
