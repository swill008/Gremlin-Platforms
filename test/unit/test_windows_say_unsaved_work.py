# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Audit M3: a QML window that asks before it closes must also tell `program.exit`.

`program.exit` asks every window `hasUnsavedWork()` (or `displayUnsaved()` on the main
window,
native/crates/ui_shim/src/window_tools.cpp `unsaved_windows_json`). A window whose
`onClosing`
refuses the close to ask a question (`accepted = false`) but defines none of those loses
its
edits silently when the program quits. These tests read the QML source.

Fails on the code before the fix: SensitivityWindow.qml asked on close through
`_model.unsaved`
and defined no `hasUnsavedWork()`.
"""

from __future__ import annotations

import pathlib
import re

QML = pathlib.Path(__file__).resolve().parents[2] / "qml"

# A window that refuses its close to ask a question: its onClosing sets `<arg>.accepted
# = false`.
ASKS = re.compile(r"onClosing:[^\n]*\n(?:(?!\n    \S).)*?\.accepted\s*=\s*false", re.S)
# busyReason(): a window that can't let the program end now (13 S61), whatever is
# discarded.
SAYS = re.compile(r"function\s+(hasUnsavedWork|displayUnsaved|busyReason)\s*\(")

# Windows that ask but are answered for elsewhere, or are known gaps outside this fix.
# DialogDeviceMappingEditor: the main window's `deviceMappingEditorNeedsLeave()` is
# asked
# for it (checked below).
COVERED_BY_MAIN = {
    "DialogDeviceMappingEditor.qml": "function deviceMappingEditorNeedsLeave("
}
# Windows known to ask without telling program.exit (none: WindowDeviceLibrary was the
# last, fixed 2026-12-20). A name here must still be a gap: the test insists.
KNOWN_GAPS: set[str] = set()


def _asking_windows() -> list[str]:
    names = []
    for path in sorted(QML.glob("*.qml")):
        if ASKS.search(path.read_text(encoding="utf-8")):
            names.append(path.name)
    return names


def test_the_guard_finds_the_windows_that_ask_before_closing() -> None:
    names = _asking_windows()
    for expected in (
        "SensitivityWindow.qml",
        "DialogCalibration.qml",
        "DialogConfigureModule.qml",
    ):
        assert expected in names, names


def test_every_window_that_asks_before_closing_tells_program_exit() -> None:
    main = (QML / "Main.qml").read_text(encoding="utf-8")
    missing = []
    for name in _asking_windows():
        text = (QML / name).read_text(encoding="utf-8")
        if SAYS.search(text):
            assert name not in KNOWN_GAPS, (
                f"{name} now answers: drop it from KNOWN_GAPS"
            )
            continue
        if name in KNOWN_GAPS:
            continue
        if name in COVERED_BY_MAIN:
            assert COVERED_BY_MAIN[name] in main, name
            continue
        missing.append(name)
    assert not missing, (
        f"{missing} ask before closing but define no "
        "hasUnsavedWork()/displayUnsaved()/busyReason(): program.exit would drop their edits "
        "without a word"
    )


def test_the_sensitivity_window_answers_with_its_models_unsaved() -> None:
    text = (QML / "SensitivityWindow.qml").read_text(encoding="utf-8")
    body = re.search(r"function hasUnsavedWork\(\)\s*\{([^}]*)\}", text)
    assert body and "_model.unsaved" in body.group(1)


def test_the_update_window_answers_busy_while_it_converts() -> None:
    """16 S294, 13 S61: the update window refuses its close while it converts, so it tells
    program.exit the same thing through busyReason(), which discard: true doesn't
    override, in the conversion's own words. It has no unsaved work, so no
    hasUnsavedWork(). Fails on the old code: ConvertFilesWindow.qml answered through
    hasUnsavedWork(), so the words were "Unsaved changes in ..." and discard: true ended
    the program in the middle of a conversion."""
    text = (QML / "ConvertFilesWindow.qml").read_text(encoding="utf-8")
    assert "ConvertFilesWindow.qml" in _asking_windows()
    body = re.search(r"function busyReason\(\)\s*\{([^}]*)\}", text)
    assert body, "ConvertFilesWindow.qml defines no busyReason()"
    assert body.group(1).strip() == (
        'return _files.canClose ? "" : "The files are being converted."'
    ), body.group(1)
    assert "function hasUnsavedWork(" not in text
    refuse = re.search(r"onClosing:[^\n]*\n\s*if \(!_files\.canClose\)", text)
    assert refuse, "the close is refused on the same rule"


def test_the_device_pack_window_does_not_refuse_its_close() -> None:
    # DialogDevicePack's onClosing only keeps the import and drops the preview: it asks
    # nothing,
    # so it needs no hasUnsavedWork() (audit M3 check).
    assert "DialogDevicePack.qml" not in _asking_windows()
