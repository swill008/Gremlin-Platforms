# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Test helper: makes a Rust QML type (Gremlin.Backend, native/crates/ui) the
way a QML page does and drives it through QML expressions. PySide6 cannot
call a Rust slot that takes an int directly (std::int32_t is not a name it
knows), so every call goes through QML, as the pages do."""

from __future__ import annotations

import time

from PySide6 import QtCore, QtGui, QtQml

_engine: QtQml.QQmlEngine | None = None


def app() -> QtCore.QCoreApplication:
    found = QtCore.QCoreApplication.instance()
    if found is None:
        found = QtGui.QGuiApplication(["rust_models"])
    return found


def settle(ms: int = 100) -> None:
    """Runs the event loop so queued refreshes of live models arrive."""
    application = app()
    end = time.monotonic() + ms / 1000
    while time.monotonic() < end:
        application.processEvents(QtCore.QEventLoop.ProcessEventsFlag.AllEvents, 20)


class Made:
    """One Rust QML type made by QML; `m` is the model."""

    def __init__(self, type_name: str) -> None:
        global _engine
        import gremlin.ui.ui_scale_option  # noqa: F401  (installs the option models)
        from gremlin import rust_ui
        from gremlin.ui import rust_install

        rust_ui.load()
        # Every page gets its Python backend wherever it loads, not only under
        # joystick_gremlin.py; a backend a test installed first is kept.
        rust_install.install_defaults()
        app()
        if _engine is None:
            _engine = QtQml.QQmlEngine()
        self._component = QtQml.QQmlComponent(_engine)
        self._component.setData(
            (
                "import QtQml\nimport Gremlin.Backend\n"
                f"QtObject {{ property QtObject m: {type_name} {{}} }}"
            ).encode(),
            QtCore.QUrl(),
        )
        root = self._component.create()
        assert root is not None, [e.toString() for e in self._component.errors()]
        self.root = root
        self.m: QtCore.QObject = root.property("m")

    def prop(self, name: str) -> object:
        return self.m.property(name)

    def run(self, code: str) -> object:
        value, _ = QtQml.QQmlExpression(
            QtQml.QQmlEngine.contextForObject(self.root), self.root, code
        ).evaluate()
        return value

    def call(self, code: str) -> None:
        """`m.name(args)` as a QML expression."""
        self.run(f"m.{code}")
        settle()


# ---- H7: the Options window's list models ------------------------------------------
# ConfigSectionModel, ConfigGroupModel, ConfigEntryModel, ActionSequenceOrdering,
# ProfileAutoLoadingModel, TTSVoiceSelectionModel and ProcessListModel are Rust models.
# Their item-model calls (rowCount, data, setData, index, roleNames) work from Python on
# the wrapped object; a slot (move, newEntry, matchingSections...) goes through QML like
# the pages call it: `run(model, "m.move(0, 2)")`.


def _options_ui() -> object:
    import gremlin.ui.option  # noqa: F401  (installs the Options window backend)
    from gremlin import rust_ui

    app()
    return rust_ui.load()


def _wrap(address: int) -> QtCore.QAbstractListModel:
    import shiboken6

    return shiboken6.wrapInstance(address, QtCore.QAbstractListModel)  # type: ignore[no-any-return]


def section_model() -> QtCore.QAbstractListModel:
    return _wrap(_options_ui().new_config_section_model())  # type: ignore[attr-defined]


def group_model(
    section: str = "", groups: list | None = None
) -> QtCore.QAbstractListModel:
    return _wrap(_options_ui().new_config_group_model(section, groups))  # type: ignore[attr-defined]


def entry_model(
    section: str, group: str, keys: list | None = None
) -> QtCore.QAbstractListModel:
    return _wrap(_options_ui().new_config_entry_model(section, group, keys))  # type: ignore[attr-defined]


def ordering_model() -> QtCore.QAbstractListModel:
    return _wrap(_options_ui().new_action_sequence_ordering())  # type: ignore[attr-defined]


def auto_loading_model() -> QtCore.QAbstractListModel:
    return _wrap(_options_ui().new_profile_auto_loading_model())  # type: ignore[attr-defined]


def voice_model() -> QtCore.QAbstractListModel:
    return _wrap(_options_ui().new_tts_voice_selection_model())  # type: ignore[attr-defined]


def process_model() -> QtCore.QAbstractListModel:
    return _wrap(_options_ui().new_process_list_model())  # type: ignore[attr-defined]


def role_ids(model: QtCore.QAbstractItemModel) -> dict[str, int]:
    """The model's role names mapped to their ids."""
    return {bytes(v.data()).decode(): r for r, v in model.roleNames().items()}


def run(model: QtCore.QObject, code: str) -> object:
    """A QML expression with the model bound as `m` (a slot call, a property)."""
    global _engine
    app()
    if _engine is None:
        _engine = QtQml.QQmlEngine()
    context = _engine.rootContext()
    context.setContextProperty("m", model)
    expression = QtQml.QQmlExpression(context, None, code)
    value, _ = expression.evaluate()
    assert not expression.hasError(), expression.error().toString()
    return value
