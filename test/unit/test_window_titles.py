# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""01 S57: every title bar starts with the program name and version, then
the window's own title, and the name shows once. The rule and the
application's Show filter are Rust/C++ (H26, native/crates/ui/src/
window_plumbing*); these drive them through rust_install."""

from __future__ import annotations

import json
import pathlib
import sys

from PySide6 import QtGui

_ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(_ROOT / "test"))

import qt_app  # noqa: E402

from gremlin.ui import rust_install  # noqa: E402

_VERSION = json.loads((_ROOT / "version.json").read_text(encoding="utf-8"))["version"]
_PROGRAM = f"Gremlin-Platforms R2 {_VERSION}"


def test_the_program_comes_first_then_the_window() -> None:
    qt_app.app()
    assert rust_install.program_title() == _PROGRAM
    assert rust_install.format_title("* Flight.xml") == f"{_PROGRAM} - * Flight.xml"
    assert rust_install.format_title("Untitled") == f"{_PROGRAM} - Untitled"
    library = rust_install.format_title("Device Library")
    assert library == f"{_PROGRAM} - Device Library"
    assert (
        rust_install.format_title("Help — Device Mapping Editor")
        == f"{_PROGRAM} - Help — Device Mapping Editor"
    )


def test_the_name_shows_once() -> None:
    qt_app.app()
    assert rust_install.format_title("") == _PROGRAM
    assert rust_install.format_title(_PROGRAM) == _PROGRAM
    assert rust_install.format_title("Gremlin-Platforms R2") == _PROGRAM
    # A title written the old way keeps only its own part.
    old = f"Flight.xml - Gremlin-Platforms R2 {_VERSION}"
    assert rust_install.format_title(old) == f"{_PROGRAM} - Flight.xml"


def test_a_watched_window_follows_its_title() -> None:
    # watch() is what the app's Show filter calls for every window. An
    # off-screen window; the bars only keep the text (native=False).
    app = qt_app.app()
    bars = rust_install.new_title_bars(app, native=False, watch_shown=False)
    window = QtGui.QWindow()
    window.setTitle("Device Library")
    rust_install.title_bars_watch(bars, window)
    assert rust_install.title_bars_last(bars) == f"{_PROGRAM} - Device Library"
    window.setTitle("Options")
    assert rust_install.title_bars_last(bars) == f"{_PROGRAM} - Options"
    window.deleteLater()
    bars.deleteLater()


def test_a_shown_window_is_watched_by_the_filter() -> None:
    # The application filter: a Show event of a window watches it.
    app = qt_app.app()
    bars = rust_install.new_title_bars(app, native=False, watch_shown=True)
    window = QtGui.QWindow()
    window.setTitle("Options")
    window.show()
    try:
        assert rust_install.title_bars_last(bars) == f"{_PROGRAM} - Options"
        window.setTitle("Device Library")
        assert rust_install.title_bars_last(bars) == f"{_PROGRAM} - Device Library"
    finally:
        window.hide()
        window.deleteLater()
        bars.deleteLater()


def test_a_window_closed_while_watched_is_forgotten() -> None:
    # Race: the window goes away; the bars must not touch it afterwards.
    app = qt_app.app()
    bars = rust_install.new_title_bars(app, native=False, watch_shown=False)
    window = QtGui.QWindow()
    window.setTitle("Gone")
    rust_install.title_bars_watch(bars, window)
    import shiboken6

    shiboken6.delete(window)
    other = QtGui.QWindow()
    other.setTitle("Next")
    rust_install.title_bars_watch(bars, other)
    assert rust_install.title_bars_last(bars) == f"{_PROGRAM} - Next"
    other.deleteLater()
    bars.deleteLater()


def test_nothing_is_changed_off_windows() -> None:
    # The tests run off-screen: no title bar to write.
    assert rust_install.install_title_bars(qt_app.app()) is None
