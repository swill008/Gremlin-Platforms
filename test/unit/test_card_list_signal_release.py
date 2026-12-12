"""A Home card list leaves no program-wide connection behind once deleted
(FLK-SWAP): inputItemChanged was connected through a lambda, which held the
list and could never be dropped, so every list ever made kept reloading.
Driven by now follows bindingsChanged (D-01-OWNER-NOTICES). The Rust lists
(module_model.rs) share one connection made at start-up; a deleted list
leaves the registry and a later notice reaches nothing of it."""

import gc

from PySide6 import QtCore
from rust_modules import (
    ModuleListModel,  # pyright: ignore[reportMissingImports]  (test/)
)

from gremlin.signal import signal

_SIGNAL = QtCore.SIGNAL("bindingsChanged()")


def _make_and_delete() -> None:
    model = ModuleListModel()
    model.deleteLater()
    del model
    QtCore.QCoreApplication.sendPostedEvents(None, QtCore.QEvent.Type.DeferredDelete)
    gc.collect()


def test_a_deleted_card_list_drops_its_bindings_connection(qtbot) -> None:  # noqa: ANN001
    _make_and_delete()
    before = signal.receivers(_SIGNAL)
    model = ModuleListModel()
    # One connection for every list: making one adds none.
    assert signal.receivers(_SIGNAL) == before
    model.deleteLater()
    del model
    QtCore.QCoreApplication.sendPostedEvents(None, QtCore.QEvent.Type.DeferredDelete)
    gc.collect()
    assert signal.receivers(_SIGNAL) <= before
    # The notice reaches no deleted list.
    signal.bindingsChanged.emit()
