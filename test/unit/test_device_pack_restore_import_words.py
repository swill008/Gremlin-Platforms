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
# The window and its pieces (DevicePack*.qml): the words are in all of them.
_PIECES = (
    "DevicePackExportPage",
    "DevicePackImportPage",
    "DevicePackWarnDialog",
    "DevicePackMark",
)


def _source() -> str:
    return "\n".join(
        [_QML.read_text(encoding="utf-8")]
        + [(_ROOT / "qml" / f"{n}.qml").read_text(encoding="utf-8") for n in _PIECES]
    )


_EXISTING = (
    "You can restore the device as it was with Restore Import until an "
    "import changes something, you open another file or you close this window."
)
_NEW = (
    "You can remove the new device with Restore Import until an import "
    "changes something, you open another file or you close this window."
)


def _shown_strings() -> list[str]:
    # Quoted strings, minus objectNames, the dialog's settings name and the
    # action ids (actionId, action declarations' id, _act's first argument,
    # the window key), which are names for programs, not words on screen.
    text = _source()
    text = re.sub(r"(objectName|name|actionId|id):\s*\"[^\"]*\"", "", text)
    text = re.sub(r"(_act\(|openWindow\(_win, )\"[^\"]*\"", "", text)
    text = re.sub(r"^import .*$", "", text, flags=re.M)
    text = "\n".join(ln.split("//")[0] for ln in text.splitlines())
    return re.findall(r"\"([^\"]*)\"", text)


def test_the_page_says_restore_import_and_file() -> None:
    text = _source()
    assert '"Replace with This File?"' in text
    assert 'text: "Restore Import"' in text
    assert '"Restore Import?", info.error || "", "Restore Import"' in text
    assert _NEW in text
    assert _EXISTING in text
    shown = _shown_strings()
    assert not [s for s in shown if "pack" in s.lower()], shown
    assert not [s for s in shown if "undo" in s.lower()], shown


def test_a_failed_open_empties_the_window_and_names_the_file() -> None:
    # Gripe 14: the list empties, Import is off, the message names the file.
    text = _source()
    fail = text[text.index("var info = _parse(_hw.peekPackZip(fileUrl))") :]
    fail = fail[: fail.index('mode = "import"')]
    assert 'fileUrl = ""' in fail
    assert "loadPack({})" in fail
    # D-XI-FIXES 1: with the reason the core gives.
    assert "info.error" in fail
    assert "Nothing is open." in fail


def test_an_import_that_changes_nothing_opens_import_ignored() -> None:
    # Gripe 11: a popup instead of the Replace question; no import runs.
    text = _source()
    ask = text[text.index("function askImport()") :]
    ask = ask[: ask.index("_warn.open()")]
    assert "p.unchanged === true" in ask
    assert '_ignored.inform("Import Ignored",' in ask
    assert "matches what's already on " in text


def test_choosing_the_imported_file_again_keeps_restore_import() -> None:
    # Gripe 11: the same file isn't another file (08 S82); only another one ends it.
    text = _source()
    opened = text[text.index("function openFile(url)") :]
    opened = opened[: opened.index("canUndo = _hw.canUndoPackImport()")]
    assert "if (fileUrl !== _importedUrl)" in opened
    assert "_hw.keepPackImport()" in opened
    assert "_importedUrl = String(url)" in text


def test_a_file_that_cannot_be_opened_does_not_end_restore_import() -> None:
    # D-XI-FIXES 22: peek first; only a file that opens ends the import before it.
    # Fails on the old code, which called keepPackImport before the peek.
    text = _source().replace("\r\n", "\n")
    opened = text[text.index("function openFile(url)") :]
    opened = opened[: opened.index('mode = "import"')]
    peek = opened.index("var info = _parse(_hw.peekPackZip(fileUrl))")
    keep = opened.index("_hw.keepPackImport()")
    assert peek < keep
    assert "if (info.ok) {" in opened[peek:keep]
    # The failed branch (after the peek) never calls it.
    failed = opened[opened.index("if (!info.ok) {") :]
    assert "keepPackImport" not in failed
