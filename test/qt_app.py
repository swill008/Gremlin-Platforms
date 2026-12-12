# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Test helper: the one place a test process gets its Qt application.

A process has one application for its whole life. A plain QCoreApplication
left by an early test makes the Rust windows' tests crash (clipboard and
QtQuick need a QGuiApplication), so tests never make a QCoreApplication:
they call app(), which returns the existing application or makes a
QApplication (the platform is "offscreen", set in test/conftest.py): QML
charts (QtCharts) need a QApplication, and the app made first is the one every
later test in the process gets, the qapp fixture's too.
test/unit/test_no_bare_core_application.py fails on a bare QCoreApplication.
"""

from __future__ import annotations

from PySide6 import QtCore, QtWidgets


def app() -> QtCore.QCoreApplication:
    """The process's application; a QApplication when none exists yet."""
    found = QtCore.QCoreApplication.instance()
    if found is None:
        found = QtWidgets.QApplication(["tests"])
    return found
