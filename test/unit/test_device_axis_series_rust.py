# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""DeviceAxisSeries is a Rust model made by QML (H25 part b): it follows the
device, stores hardware axis events only, and fills a chart's QLineSeries the
way the Python class did (a flat line while there are fewer than two points,
else a stepped line in seconds before now)."""

from __future__ import annotations

from collections.abc import Iterator

import pytest
from PySide6 import QtCore, QtQml

from gremlin import device_initialization, shared_state
from gremlin.profile import Profile
from gremlin.ui import device_models
from test.unit.conftest import get_fake_device_guid

_QML = b"""
import QtQuick
import QtCharts
import Gremlin.Backend

Item {
    id: root
    property QtObject modelObject: m
    property QtObject lineObject: s
    DeviceAxisSeries { id: m }
    ChartView {
        LineSeries { id: s }
    }
    signal go()
    onGo: m.updateSeries(s, 0)
}
"""


@pytest.fixture
def host(qapp: object) -> Iterator[QtCore.QObject]:
    saved = shared_state.current_profile
    shared_state.current_profile = Profile()
    device_initialization.joystick_devices_initialization()
    device_models.install()
    engine = QtQml.QQmlEngine()
    component = QtQml.QQmlComponent(engine)
    component.setData(_QML, QtCore.QUrl())
    root = component.create()
    assert root is not None, component.errorString()
    yield root
    root.deleteLater()
    engine.deleteLater()
    shared_state.current_profile = saved


def test_follows_the_device_and_fills_the_series(host: QtCore.QObject) -> None:
    from gremlin import clock
    from gremlin.rust_ui import load

    model = host.property("modelObject")
    assert model is not None
    guid = str(get_fake_device_guid(False))
    assert model.property("guid") == ""
    model.setProperty("guid", guid)
    assert model.property("guid") == guid
    assert model.property("axisCount") > 0
    assert model.property("windowSize") == 20

    # Fewer than two points: a flat line over the window.
    QtCore.QMetaObject.invokeMethod(host, "go")
    line = host.property("lineObject")
    assert line is not None
    assert line.property("count") == 2

    # Hardware events are stored, program-made ones are not.
    module = load()
    for value, synthetic in ((0.5, False), (0.25, True), (0.75, False)):
        module.registry_axis_event(guid, 1, 1, value, synthetic)
    QtCore.QMetaObject.invokeMethod(host, "go")
    # Two stored points give 2 steps + 2 end points.
    assert line.property("count") == 4
    assert clock.monotonic() > 0
