# Delegate handlers that delete their own item (2026-12-20, CRASHSCAN)

Why: the installed 2.0.7 crashed twice in Elite Dangerous: Commands. A group
heading's click ran `rebuild()` (clear and refill the list model,
`forceLayout()`), and Qt stopped the program with "Object destroyed while one
of its QML signal handlers is in progress".

## What Qt really does (checked with `probe.py`, Qt 6 through PySide6, offscreen)

| Case (`probe.py <case>`) | Handler does | Result |
|---|---|---|
| `section20` | ListView **section delegate** MouseArea: `ListModel.clear()`, append, `forceLayout()` (20 groups) | **qFatal crash** (exit 127), the Elite crash |
| `section` | the same with 2 groups | survives: Qt keeps up to 5 released headings in a cache, so it only crashes with more groups |
| `lm`, `lm50` | ordinary row delegate: `ListModel.clear()` + `forceLayout()` | survives |
| `row` | ordinary row delegate: new JS array as `model` + `forceLayout()` | survives, but the handler's next line fails (`ReferenceError`): the row's context is cleared at once |
| `rep` | Repeater delegate: `ListModel.clear()` | survives |

So: ordinary ListView/Repeater rows are deleted later (`deleteLater`) and do
not crash; their handler only loses its names after the model change.
ListView **section delegates** are deleted at once when the heading cache
(5) overflows; that is the crash.

## Scan (qml/, theme/, action_plugins/, plugins/*/ui; Elite ui left to ELITEROWS)

Most likely first:

1. `plugins/elite-dangerous/ui/Main.qml` section delegate (~1878): click
   **and** `Keys.onSpacePressed` / `Keys.onReturnPressed` call
   `toggleGroup()`, which rebuilds the model. Real (proven above). Being
   fixed by ELITEROWS; the keyboard path needs the same deferral.
2. `qml/LibraryBindings.qml:220` "+N more / Show less" row MouseArea ->
   `_toggle()` -> `_rows` -> `on_RowsChanged` sets a new model and
   `forceLayout()`. Same shape as the Elite crash, but on an ordinary row
   delegate and the handler ends right after the call: no crash (cases `row`,
   `lm50`). Not changed.
3. `qml/DialogHistory.qml:605`, `qml/WindowDeviceLibrary.qml:1304`: section
   delegates with no handlers. Not a risk.
4. `qml/FoldingList.qml` heading TapHandler -> `toggle()` -> `_sync()`: the
   heading is a row delegate, and `_sync()` keeps the heading's own entry
   (it only removes the folded rows). Not a risk; the component has no users
   outside its own file today.
5. `qml/LibraryCompare.qml` on_RowsChanged: the list is changed only from the
   header's "Only differences" box and from library results, never from a
   delegate. Not a risk.
6. Native side (`native/crates/ui_shim`, `native/crates/ui`): windows and QML
   objects are removed with `deleteLater()`; the only plain `delete` calls are
   for objects just made and never shown. Not a risk.

No other `section.delegate` exists in the scanned folders. Nothing outside the
Elite plugin needed a fix.

Rule for new code: a handler inside a ListView `section.delegate` must not
change the view's model (or anything its sections depend on) directly; defer
it with `Qt.callLater`.

Guard: `test/unit/test_section_delegate_guard.py` scans every .qml file for this rule and fails on an undeferred handler in a `section.delegate` (it fails on the pre-fix Elite Main.qml, aa889ccc1).
