# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""The eyedropper's colour at a point that is not a number: the empty answer
(J1H-COLOR-NONFINITE: int(nan) and int(inf) raised out of color_at)."""

from __future__ import annotations

import pytest
from PySide6 import QtGui, QtQuick

from gremlin.ui import hardware_profile
from test.qt_app import app


class _Grabber(QtQuick.QQuickWindow):
    def grabWindow(self) -> QtGui.QImage:  # noqa: N802 - Qt's name
        image = QtGui.QImage(4, 3, QtGui.QImage.Format.Format_RGB32)
        image.fill(QtGui.QColor(0x33, 0x66, 0xCC))
        return image


@pytest.mark.parametrize("value", [float("nan"), float("inf"), float("-inf")])
def test_a_point_that_is_not_finite_gives_the_empty_answer(value: float) -> None:
    app()
    window = _Grabber()
    assert hardware_profile.color_at(window, 1, 1) == "#3366CC"
    assert hardware_profile.color_at(window, value, 1) == ""
    assert hardware_profile.color_at(window, 1, value) == ""
