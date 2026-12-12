# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""10 S53-S55 (D-10-UNDO-REDO): runs the real Device Library window off-screen
over the stand-in Library of library_builtin_section_smoke.py (sticks plus
Keyboard and OSC) and the program's Rust model, whose Undo steps are made to
order (`seams.setSteps`, `seams.stepsList`: real steps with the titles asked
for; putting one back is recorded instead of History's Restore) so the
window's side is seen on its own: Edit's Undo and Redo items and their keys,
the Undo / Redo buttons beside the right-click menu's title, the message
line's Undo link after Remove, and the Delete key.
Keys and clicks are real Qt events. test_library_undo_ui.py runs it.

    python test/unit/library_undo_ui_smoke.py <out_dir>
"""

from __future__ import annotations

import importlib.util
import json
import sys
from pathlib import Path

_HERE = Path(__file__).resolve().parent
_spec = importlib.util.spec_from_file_location(
    "library_builtin_section_smoke", _HERE / "library_builtin_section_smoke.py"
)
assert _spec and _spec.loader
builtin = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(builtin)
menus = builtin.menus

from PySide6 import QtCore, QtQml  # noqa: E402

from gremlin.ui import rust_install  # noqa: E402

_CALLS: list[str] = []


class StepsBackend(rust_install._DeviceLibraryBackend):  # noqa: SLF001
    """The program's backend with History's part standing in: each step the
    seams note records one entry with the title asked for; putting a step
    back records "undo" or "redo" (the seams' own are not recorded)."""

    def __init__(self, api: object) -> None:
        super().__init__(api)  # type: ignore[arg-type]
        self.pending: list[str] = []
        self.clock = 0.0
        self.count = 0
        self.silent = 0
        # A saved setup an undo takes away; how long an undo takes (ms).
        self.gone = ""
        self.slow_ms = 0

    def started(self) -> float:
        self.clock += 1.0
        return self.clock

    def recorded_since(self, since: float) -> list[dict]:
        if not self.pending:
            return []
        self.count += 1
        title = self.pending.pop(0)
        return [
            {"id": f"e{self.count}", "kind": "library", "title": title, "at": since}
        ]

    def put_back(self, ids: list[str], which: str, title: str) -> dict:
        if self.silent:
            self.silent -= 1
        else:
            _CALLS.append("undo" if which == "before" else "redo")
        if self.slow_ms:
            # The Library's file work: the event loop keeps going meanwhile.
            loop = QtCore.QEventLoop()
            QtCore.QTimer.singleShot(self.slow_ms, loop.quit)
            loop.exec()
        if self.gone and which == "before":
            self.api.library.delete(self.gone)
            self.gone = ""
        return {"ok": True}


class StepSeams(QtCore.QObject):
    """`seams` in QML: the model's Undo and Redo steps made to order."""

    def __init__(
        self, model: QtCore.QObject, backend: StepsBackend, engine: object
    ) -> None:
        super().__init__()
        self._model = model
        self._backend = backend
        self._engine = engine

    def _run(self, code: str) -> object:
        expression = QtQml.QQmlExpression(self._engine.rootContext(), None, code)  # type: ignore[attr-defined]
        value, _ = expression.evaluate()
        return value

    def _note(self, title: str) -> None:
        # A quick write (nothing changes) that History "recorded" under title.
        self._backend.pending.append(title)
        self._run("deviceLibrary.describe('', '')")

    def _lists(self, done: list[str], undone: list[str]) -> None:
        rust_install._library_history_cleared()  # noqa: SLF001
        for title in done:
            self._note(title)
        assert len(undone) <= 1, "one step to redo at most"
        for title in undone:
            self._note(title)
            self._backend.silent += 1
            self._run("deviceLibrary.undo()")

    @QtCore.Slot(str, str)
    def setSteps(self, undo: str, redo: str) -> None:
        """Undo <undo> and Redo <redo> ("" for none); the step runner waits
        for !deviceLibrary.busy (the redo's undo runs on the next turn)."""
        self._lists(
            [undo.removeprefix("Undo ")] if undo else [],
            [redo.removeprefix("Redo ")] if redo else [],
        )

    @QtCore.Slot("QVariant", "QVariant")
    def stepsList(self, done: object, undone: object) -> None:
        """Steps to undo (newest last) and at most one to redo, by title."""

        def titles(value: object) -> list[str]:
            if isinstance(value, QtQml.QJSValue):
                value = value.toVariant()
            return [str(t) for t in value or []]  # type: ignore[union-attr]

        self._lists(titles(done), titles(undone))

    @QtCore.Slot(str)
    def noteStep(self, title: str) -> None:
        """A new change titled title (it clears Redo)."""
        self._note(title)

    @QtCore.Slot(result=str)
    def stepCalls(self) -> str:
        return json.dumps(_CALLS)

    @QtCore.Slot(int, result=bool)
    def waited(self, turns: int) -> bool:
        """True once asked turns times in a row (each ask is one more turn of
        the event loop): the status bar has been laid out again."""
        self._turns = getattr(self, "_turns", 0) + 1
        if self._turns >= turns:
            self._turns = 0
            return True
        return False


menus.BACKEND = StepsBackend
menus.SEAMS = StepSeams
menus._KEYS.update(
    {
        "ctrl+z": (QtCore.Qt.Key.Key_Z, QtCore.Qt.KeyboardModifier.ControlModifier),
        "ctrl+y": (QtCore.Qt.Key.Key_Y, QtCore.Qt.KeyboardModifier.ControlModifier),
        "delete": (QtCore.Qt.Key.Key_Delete, QtCore.Qt.KeyboardModifier.NoModifier),
    }
)

_EDIT = (
    "JSON.stringify((function() { _editMenu.open(); var d = _editMenu.describe();"
    " _editMenu.close(); return d })())"
)
_CALLS_JS = "JSON.parse(seams.stepCalls())"
_UNDO = "Undo Remove HID Remapper ACHB"
_REDO = "Redo Copy to Another Stick"
_DLG = (
    "JSON.stringify({open: !!_lib.asking,"
    " title: _lib.asking ? _lib.asking.titleText : ''})"
)
_IDLE = "!deviceLibrary.busy"
# Idle, and a few turns of the event loop later (the status bar laid out again).
_SETTLED = _IDLE + " && seams.waited(3)"


def _del_key(select: str, focus: str = "_list") -> str:
    return (
        "(_lib.asking && _lib.asking.cancel()); deviceLibrary.setAllOpen(true);"
        f" deviceLibrary.select('{select}'); {focus}.forceActiveFocus();"
        " _bridge.key('delete')"
    )


menus.STEPS = [
    ("edit-none", "seams.setSteps('', '')", "!deviceLibrary.busy", _EDIT),
    ("edit-undo", f"seams.setSteps('{_UNDO}', '')", _IDLE, _EDIT),
    ("edit-both", f"seams.setSteps('{_UNDO}', '{_REDO}')", _IDLE, _EDIT),
    # Each Undo / Redo runs on the next turn: the next key waits for it.
    (
        "keys-z",
        "deviceLibrary.select('dev-00000001'); _list.forceActiveFocus();"
        " _bridge.key('ctrl+z')",
        _IDLE,
        "seams.stepCalls()",
    ),
    (
        "keys",
        "_list.forceActiveFocus(); _bridge.key('ctrl+y')",
        _IDLE,
        "seams.stepCalls()",
    ),
    (
        "keys-in-search",
        "_search.focusField(); _bridge.key('ctrl+z'); _bridge.key('ctrl+y')",
        _IDLE,
        "seams.stepCalls()",
    ),
    (
        "header",
        "_list.forceActiveFocus();"
        " _bridge.click('libraryRow_dev-00000001', 'right', '')",
        "_rowMenu.opened",
        "JSON.stringify({title: _rowMenu.model.title, header:"
        " _rowMenu.model.header.map(h => [h.label, h.enabled])})",
    ),
    (
        "header-run-undo",
        "_rowMenu.model.header[0].run()",
        _IDLE,
        "seams.stepCalls()",
    ),
    (
        "header-run",
        "_rowMenu.model.header[1].run(); _rowMenu.close()",
        _IDLE,
        "seams.stepCalls()",
    ),
    (
        "header-none",
        "seams.setSteps('', ''); _bridge.click('libraryRow_dev-0000000b', 'right', '')",
        "_rowMenu.opened",
        "JSON.stringify(_rowMenu.model.header.map(h => [h.label, h.enabled]))",
    ),
    (
        "del-key-setup",
        "_rowMenu.close();" + _del_key("set-00000001"),
        "!!_lib.asking",
        _DLG,
    ),
    ("del-key-not-connected", _del_key("dev-00000004"), "!!_lib.asking", _DLG),
    ("del-key-connected", _del_key("dev-00000001"), "", _DLG),
    ("del-key-builtin", _del_key("dev-0000000b"), "", _DLG),
    ("del-key-in-search", _del_key("set-00000001", "_search.field"), "", _DLG),
    (
        "remove-link",
        "(_lib.asking && _lib.asking.cancel());"
        " seams.setSteps('Undo Remove Old stick', '');"
        " _bridge.click('libraryRow_dev-00000003', 'right', '');"
        " _rowMenu.activate('Remove from Library…'); _lib.asking.accept()",
        "!deviceLibrary.busy && deviceLibrary.rows.every(r => r.key !== 'dev-00000003')"
        " && _lib.message.length > 0",
        "JSON.stringify({message: _lib.message,"
        " link: _bridge.item('messageUndo') !== null"
        " && _bridge.item('messageUndo').visible})",
    ),
    (
        "remove-link-click",
        "_bridge.clickIn('messageUndo', 'left', -1, -1)",
        _IDLE,
        "JSON.stringify({calls: " + _CALLS_JS + ", link:"
        " _bridge.item('messageUndo').visible})",
    ),
    (
        "export-no-link",
        "deviceLibrary.exportCurrent('dev-00000001', 'file:///C:/x/Left%20throttle')",
        "!deviceLibrary.busy && _lib.message.indexOf('Current setup exported') === 0",
        "_bridge.item('messageUndo').visible",
    ),
]
# S53a (D-10-STATUS-LAST): Edit's tooltips and the status bar's last change.
_TIPS = (
    "JSON.stringify({items: (function() { _editMenu.open();"
    " var d = _editMenu.describe(); _editMenu.close(); return d })(),"
    " undo: _undoItem.ToolTip.text, redo: _redoItem.ToolTip.text})"
)
_LAST = (
    "(function() { var l = _bridge.item('undoBarText');"
    " return JSON.stringify({text: l.text, shown: l.visible,"
    " cut: l.truncated, width: l.width,"
    " full: l.implicitWidth, tip: l.ToolTip.text,"
    " tipShown: l.ToolTip.toolTip.visible"
    " && l.ToolTip.toolTip.text === l.text}) })()"
)
_Z = "_list.forceActiveFocus(); _bridge.key('ctrl+z')"
_Y = "_list.forceActiveFocus(); _bridge.key('ctrl+y')"
_LONG = "Copy to Another Stick" + " with a very long name" * 12
menus.STEPS += [
    ("edit-tips", f"seams.setSteps('{_UNDO}', '{_REDO}')", _IDLE, _TIPS),
    ("status-none", "seams.setSteps('', '')", _SETTLED, _LAST),
    ("status-change", f"seams.setSteps('{_UNDO}', '')", _SETTLED, _LAST),
    # Two changes; real Undo, Undo, Redo, then a new change after an Undo.
    (
        "status-two",
        "seams.stepsList(['Rename Left throttle', 'Remove HID Remapper ACHB'], [])",
        _SETTLED,
        _LAST,
    ),
    ("status-undone", _Z, _SETTLED, _LAST),
    ("status-undone-older", _Z, _SETTLED, _LAST),
    ("status-redone", _Y, _SETTLED, _LAST),
    ("status-new-after-undo-z", _Z, _SETTLED, _LAST),
    (
        "status-new-after-undo",
        "seams.noteStep('Rename Right stick')",
        _SETTLED,
        _LAST,
    ),
    (
        "status-long",
        f"seams.setSteps('Undo {_LONG}', ''); _bridge.hover('undoBarText')",
        "_bridge.item('undoBarText').ToolTip.toolTip.visible",
        _LAST,
    ),
]
menus.SHOTS = {
    "header": "undo_header",
    "remove-link": "undo_link",
    "status-long": "status_last_long",
}

if __name__ == "__main__":
    sys.argv = sys.argv[:2]
    menus.main()
