# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The Live Log Reader's Debug tab reads the diagnostic logs by entry: the
Rust DebugLog (native/crates/ui live_debug_model.rs) over the real Python
backend. The entry, level and Find rules are golden-tested against the
Python model in live_log_window/tests.rs."""

from __future__ import annotations

from pathlib import Path

import rust_live_log  # pyright: ignore[reportMissingImports]  (test/)

_ROOT = Path(__file__).resolve().parents[2]

_SYSTEM = (
    "2026-10-03 09:12:01       INFO Loaded profile\n"
    "2026-10-03 09:12:02    WARNING vJoy device 2 has 32 buttons\n"
    "2026-10-03 09:12:05      ERROR Invalid button index - vjoy: 3\n"
    "Traceback (most recent call last):\n"
    "IndexError: button 127 out of range\n"
    "2026-10-03 09:12:06      DEBUG Mode changed\n"
)


def test_window_has_config_debug_and_input_monitor_tabs() -> None:
    qml = (_ROOT / "qml" / "DialogLiveLog.qml").read_text(encoding="utf-8")
    assert 'TabButton { text: "Config"' in qml
    assert '"Debug ●" : "Debug"' in qml
    assert '"Input Monitor ●" : "Input Monitor"' in qml
    # The Rust models (Gremlin.Backend), made by the window.
    assert "import Gremlin.Backend" in qml
    for name in ("LiveLog", "DebugLog", "InputMonitor", "TraceView"):
        assert f"readonly property {name} _" in qml and f"{name} {{}}" in qml, name
    # Live on the Debug tab, Monitor on the Input Monitor tab.
    assert 'caption: "Live"' in qml and 'caption: "Monitor"' in qml
    assert '{ text: "All logs", value: "all" }' in qml
    # The write level (same setting as Options) sits under the Debug log.
    assert "OptionLogLevel {" in qml


def _debug_log(folder: Path, name: str) -> rust_live_log.Model:
    """A DebugLog over the logs folder `folder`, showing the `name` log."""
    log = rust_live_log.Model(
        "DebugLog", log={"logs_dir": lambda: str(folder), "logging_on": lambda: True}
    )
    log.file = "user" if name == "system" else "system"
    log.file = name
    return log


def test_load_whole_file(tmp_path: Path) -> None:
    # Only the last 512 KB of a big file is read until Load Whole File.
    count = 3000  # about 700 KB
    (tmp_path / "system.log").write_text("".join(
        f"2026-10-03 09:12:00       INFO {'x' * 200} line {i}\n" for i in range(count)
    ), encoding="utf-8")
    log = _debug_log(tmp_path, "system")
    log.refresh()
    assert log.truncated and 0 < log.totalCount < count
    assert log.tailKilobytes == 512
    log.loadWhole()
    assert not log.truncated and log.totalCount == count


def test_clear_empties_the_file_through_its_handler(tmp_path: Path) -> None:
    import logging

    path = tmp_path / "event.log"
    # The program's own "event" handler has the file open (Clear Log empties
    # it through that handler).
    logger = logging.getLogger("event")
    keep = (logger.propagate, logger.level)
    logger.propagate = False
    handler = logging.FileHandler(path, mode="w", encoding="utf-8")
    logger.addHandler(handler)
    logger.setLevel(logging.INFO)
    try:
        logger.info("before")
        handler.flush()
        log = _debug_log(tmp_path, "event")
        log.refresh()
        assert log.totalCount == 1
        log.clear()
        assert path.read_text(encoding="utf-8") == ""
        assert log.totalCount == 0
        # The handler keeps writing from the start, with no gap.
        logger.info("after")
        handler.flush()
        assert path.read_text(encoding="utf-8") == "after\n"
    finally:
        logger.removeHandler(handler)
        handler.close()
        logger.propagate, _level = keep
        logger.setLevel(_level)


def test_all_logs_merges_every_file_by_time(tmp_path: Path) -> None:
    (tmp_path / "system.log").write_text(
        "2026-10-04 10:00:01       INFO started\n"
        "2026-10-04 10:00:05    WARNING slow\n", encoding="utf-8")
    (tmp_path / "event.log").write_text(
        "2026-10-04 10:00:03 Button 1 pressed\n", encoding="utf-8")
    (tmp_path / "qt.log").write_text(
        "2026-10-04 10:00:02 qrc:/x.qml: a QML warning\n"
        "2026-10-04 10:00:05 later, same second\n", encoding="utf-8")
    log = _debug_log(tmp_path, "all")
    log.refresh()
    texts = log.shown()
    assert texts == [
        "2026-10-04 10:00:01 [System]       INFO started",
        "2026-10-04 10:00:02 [Qt] qrc:/x.qml: a QML warning",
        "2026-10-04 10:00:03 [Events] Button 1 pressed",
        "2026-10-04 10:00:05 [System]    WARNING slow",
        "2026-10-04 10:00:05 [Qt] later, same second",
    ]
    assert log.exists
    # The levels still read: Warning shows only the warning.
    log.setProperty("level", "Warning")
    assert log.shown() == ["2026-10-04 10:00:05 [System]    WARNING slow"]
    # A new line in any file shows on the next refresh.
    with (tmp_path / "user.log").open("a", encoding="utf-8") as f:
        f.write("2026-10-04 10:00:09 ERROR script failed\n")
    log.setProperty("level", "All")
    log.refresh()
    last = log.shown()[-1]
    assert last == "2026-10-04 10:00:09 [Scripts] ERROR script failed"


def test_picking_a_log_after_live_stops_shows_that_log(tmp_path: Path) -> None:
    (tmp_path / "qt.log").write_text(
        "2026-10-04 10:00:02 a Qt line\n", encoding="utf-8"
    )
    log = _debug_log(tmp_path, "all")
    log.setProperty("live", True)
    log.setProperty("live", False)
    assert log.session
    log.setProperty("file", "qt")
    assert not log.session
    assert log.shown() == ["2026-10-04 10:00:02 a Qt line"]
    page = (Path(__file__).parents[2] / "qml" / "DialogLiveLog.qml").read_text(
        encoding="utf-8"
    )
    # The list without Live: All logs and every file, Qt included.
    assert 'model: _debug.live' in page


def test_live_from_all_logs_keeps_what_was_shown(tmp_path: Path) -> None:
    (tmp_path / "system.log").write_text(
        "2026-10-04 10:00:01       INFO started\n", encoding="utf-8")
    (tmp_path / "qt.log").write_text(
        "2026-10-04 10:00:02 a Qt line\n", encoding="utf-8")
    log = _debug_log(tmp_path, "all")
    log.refresh()
    log.setProperty("live", True)
    try:
        texts = log.shown()
        # What All logs showed stays, then the Live divider.
        assert texts[:2] == [
            "2026-10-04 10:00:01 [System]       INFO started",
            "2026-10-04 10:00:02 [Qt] a Qt line",
        ]
        assert "Live started" in texts[2]
        # Each kept row keeps its log: Qt's is not one Live's source list
        # filters (01 S125); the source rules are in live_log_window/tests.rs.
    finally:
        log.setProperty("live", False)
