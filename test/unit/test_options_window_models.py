# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The Options window's list models as Rust models (native/crates/ui,
options_window_model.rs; 01 Options): ConfigSectionModel, ConfigGroupModel,
ConfigEntryModel, ActionSequenceOrdering, ProfileAutoLoadingModel,
TTSVoiceSelectionModel and ProcessListModel. The rules are tested in
options_window.rs; here the models run against the real Configuration and
the real QML engine: what the models tell Qt (signals, owners, roles) and what
QML may make."""

from __future__ import annotations

from unittest import mock

import rust_models  # pyright: ignore[reportMissingImports]  (test/)
import shiboken6
from PySide6 import QtCore, QtQml

from gremlin import config

_USER = QtCore.Qt.ItemDataRole.UserRole


def _same_object(a: QtCore.QObject, b: QtCore.QObject) -> bool:
    return shiboken6.getCppPointer(a)[0] == shiboken6.getCppPointer(b)[0]


def test_process_list_is_sorted_refreshed_and_empty_for_a_bad_row() -> None:
    from gremlin import process_monitor

    names = ["zeta.exe", "Alpha.exe", "beta.exe"]
    with mock.patch.object(process_monitor, "list_current_processes", lambda: names):
        model = rust_models.process_model()
        shown = [model.data(model.index(r, 0), 0) for r in range(model.rowCount())]
        assert shown == sorted(names)
        names.append("Aardvark.exe")
        resets: list[int] = []
        model.modelReset.connect(lambda: resets.append(1))
        assert model.rowCount() == 3  # the list is read when the model is made
        rust_models.run(model, "m.refresh()")
        assert resets == [1]
        assert model.data(model.index(0, 0), 0) == "Aardvark.exe"
    # Anything but the display role, and a row that is not there, read as "".
    assert model.data(model.index(0, 0), int(_USER)) == ""
    assert model.data(QtCore.QModelIndex(), 0) == ""
    assert model.data(model.index(99, 0), 0) == ""


def test_section_group_and_entry_models_are_owned_by_the_one_above() -> None:
    section = rust_models.section_model()
    index = section.index(0, 0)
    groups = section.data(index, _USER + 2)
    assert _same_object(groups, section.data(index, _USER + 2))  # one per row
    assert _same_object(groups.parent(), section)
    entries = groups.data(groups.index(0, 0), _USER + 2)
    assert _same_object(entries, groups.data(groups.index(0, 0), _USER + 2))
    assert _same_object(entries.parent(), groups)
    # Rows that are not there, and roles that are not the model's, read as nothing.
    assert section.data(section.index(99, 0), _USER + 1) is None
    assert section.data(index, _USER + 7) is None
    assert groups.data(groups.index(99, 0), _USER + 1) is None
    assert entries.data(entries.index(99, 0), _USER + 1) is None


def test_qml_makes_the_section_model_but_not_its_children() -> None:
    made = rust_models.Made("ConfigSectionModel")
    assert made.m.property("objectName") == ""
    names = [
        made.run(f"m.data(m.index({row}, 0), Qt.UserRole + 1)")
        for row in range(int(made.run("m.rowCount()")))
    ]
    assert names[:3] == ["General", "Interface", "Actions"]
    # The page models are made only by the model above them.
    component = QtQml.QQmlComponent(rust_models._engine)  # noqa: SLF001
    component.setData(
        b"import QtQml\nimport Gremlin.Backend\n"
        b"QtObject { property QtObject m: ConfigGroupModel {} }",
        QtCore.QUrl(),
    )
    assert component.create() is None
    errors = " ".join(e.toString() for e in component.errors()).lower()
    assert "cannot be created" in errors


def test_action_order_tells_views_the_layout_changed_and_the_choice_changed() -> None:
    cfg = config.Configuration()
    key = ("action", "general", "action-priorities")
    old = [list(entry) for entry in cfg.value(*key)]
    cfg.set(*key, [[n, True] for n in "abcd"])
    model = rust_models.ordering_model()
    seen: list[str] = []
    model.layoutAboutToBeChanged.connect(lambda *_a: seen.append("about"))
    model.layoutChanged.connect(lambda *_a: seen.append("changed"))
    changed: list[tuple[int, list[int]]] = []
    model.dataChanged.connect(
        lambda top, _b, roles: changed.append((top.row(), list(roles)))
    )
    resets: list[int] = []
    model.modelReset.connect(lambda: resets.append(1))
    try:
        with mock.patch.object(cfg, "save"):
            rust_models.run(model, "m.move(0, 3)")
            assert seen == ["about", "changed"]
            seen.clear()
            rust_models.run(model, "m.move(1, 1)")  # onto itself: nothing happens
            rust_models.run(model, "m.moveAmong([0, 2], 2, 0)")
            assert seen == ["about", "changed"]
            seen.clear()
            rust_models.run(model, "m.moveAmong([0, 2], 2, -1)")  # already last
            assert seen == []
            rust_models.run(model, "m.setShown(1, false)")
            assert changed == [(1, [int(_USER) + 2])]
            assert model.data(model.index(1, 0), int(_USER) + 2) is False
            assert model.data(model.index(1, 0), int(_USER) + 3) == 1  # its row
            rust_models.run(model, "m.resetDefaults()")
            assert resets == [1]
        # The defaults: no first-three names here, so the rest by name, all offered.
        assert cfg.value(*key) == [[n, True] for n in "abcd"]
    finally:
        cfg.set(*key, old)
    assert rust_models.role_ids(model) == {"name": 257, "visible": 258, "index": 259}


def test_auto_loading_rows_come_and_go_and_edits_tell_nobody() -> None:
    cfg = config.Configuration()
    key = ("profile", "automation", "entries-auto-loading")
    old = [list(entry) for entry in cfg.value(*key)]
    cfg.set(*key, [["a.xml", "a.exe", True]])
    model = rust_models.auto_loading_model()
    events: list[str] = []
    model.rowsInserted.connect(
        lambda _p, first, last: events.append(f"in {first}-{last}")
    )
    model.rowsRemoved.connect(
        lambda _p, first, last: events.append(f"out {first}-{last}")
    )
    model.dataChanged.connect(lambda *_a: events.append("data"))
    try:
        with mock.patch.object(cfg, "save"):
            rust_models.run(model, "m.newEntry()")
            assert model.rowCount() == 2 and events == ["in 1-1"]
            roles = rust_models.role_ids(model)
            assert roles == {"profile": 257, "executable": 258, "isEnabled": 259}
            assert model.setData(model.index(1, 0), "b.xml", roles["profile"])
            assert model.setData(model.index(1, 0), True, roles["isEnabled"])
            assert model.data(model.index(1, 0), roles["profile"]) == "b.xml"
            assert model.data(model.index(1, 0), roles["isEnabled"]) is True
            assert not model.setData(model.index(1, 0), "x", int(_USER) + 9)
            assert events == ["in 1-1"]  # editing a row tells nobody, as before
            rust_models.run(model, "m.removeEntry(0)")
            rust_models.run(model, "m.removeEntry(7)")  # not a row: nothing happens
            assert model.rowCount() == 1 and events == ["in 1-1", "out 0-0"]
            assert cfg.value(*key) == [["b.xml", "", True]]
    finally:
        cfg.set(*key, old)


def test_a_setting_that_is_not_stored_refuses_the_change() -> None:
    # A custom row (the Action list) has no stored value to change.
    model = rust_models.entry_model(
        "action", "general", [("action", "general", "action-list")]
    )
    roles = rust_models.role_ids(model)
    index = model.index(0, 0)
    assert model.data(index, roles["data_type"]) == "meta_option"
    assert not model.setData(index, 1, roles["value"])
    assert not model.setData(index, 1, roles["name"])  # only the value changes
    assert not model.setData(model.index(5, 0), 1, roles["value"])
    assert model.data(QtCore.QModelIndex(), roles["value"]) is None
