# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Program and update problems (3 Oct review, APP6, APP7, APP9, APP10,
APP12, APP14).

- Played sounds stayed in memory with their decoded audio, and decoding ran
  on the event thread (APP6).
- An update that failed left the program closed and said nothing (APP7).
- Every start ran three PowerShell process scans, about 4 seconds (APP9).
- A relative --profile path was read from the install folder, and a missing
  one was ignored without a word (APP10).
- A failed write of the download (a full disk) was reported as a checksum
  mismatch, and a failed rename crashed (APP12).
- Live in the Live Log Reader drew the whole view again for every new line
  and dropped any selection (APP14).
"""

from __future__ import annotations

import sys

import proc_tree  # pyright: ignore[reportMissingImports]  (test/)
import rust_update  # pyright: ignore[reportMissingImports]  (test/)
import smoke_report  # pyright: ignore[reportMissingImports]  (test/)

sys.path.append(".")

import argparse
import json
import os
import pathlib
import threading
from types import SimpleNamespace
from unittest import mock

import pytest
import qt_app  # pyright: ignore[reportMissingImports]  (test/)

_ROOT = pathlib.Path(__file__).parents[2]
_app = qt_app.app()


# APP6 ---------------------------------------------------------------------


class _Sample:
    made: list[str] = []

    def __init__(self, file_name: str, volume: int) -> None:
        _Sample.made.append(file_name)
        self.done = False

    def play(self) -> None:
        pass

    def close_if_done(self) -> bool:
        return bool(self.done)

    def close(self, timeout: float = 0.5) -> None:
        self.cancel()

    def cancel(self) -> None:
        self.done = True

    def block(self, still_wanted: object) -> None:
        pass


@pytest.fixture
def player(monkeypatch: pytest.MonkeyPatch) -> object:
    from gremlin import audio_player

    _Sample.made = []
    monkeypatch.setattr(audio_player, "AudioSample", _Sample)
    p = object.__new__(audio_player.AudioPlayer)
    p._play_list = []
    p._currently_playing = []
    p._playback_mode = "Overlap"
    p._is_ready = True
    p._lock = threading.Lock()
    p._wake = threading.Event()
    return p


def _one_round(player: object, monkeypatch: pytest.MonkeyPatch) -> None:
    def stop(_seconds: float) -> None:
        player._is_ready = False

    monkeypatch.setattr(player._wake, "wait", stop)
    player._is_ready = True
    player._playback()


def test_sounds_are_decoded_on_the_playback_thread(
    player: object, monkeypatch: pytest.MonkeyPatch
) -> None:
    player.enqueue("beep.wav", 80)
    assert _Sample.made == []  # queuing (the event thread) decodes nothing
    _one_round(player, monkeypatch)
    assert _Sample.made == ["beep.wav"]


def test_finished_sounds_are_let_go(
    player: object, monkeypatch: pytest.MonkeyPatch
) -> None:
    # While playing: a sound that ended is closed and goes, with its decoded
    # audio; one still playing stays (the loop's _close_finished step).
    ended, playing = _Sample("a.wav", 80), _Sample("b.wav", 80)
    ended.done = True
    player._currently_playing = [ended, playing]
    player._close_finished()
    assert player._currently_playing == [playing]
    # When the playback thread ends (Stop), every sound is cancelled and
    # closed (B1, upstream 911444dd: closed on the playback thread).
    _one_round(player, monkeypatch)
    assert player._currently_playing == []
    assert playing.done


def test_a_sound_that_cannot_be_decoded_is_logged_once(
    player: object, monkeypatch: pytest.MonkeyPatch
) -> None:
    from gremlin import audio_player

    def bad(file_name: str, volume: int) -> None:
        raise RuntimeError("cannot decode")

    monkeypatch.setattr(audio_player, "AudioSample", bad)
    with mock.patch.object(audio_player, "log_once") as logged:
        player.enqueue("damaged.wav", 80)
        _one_round(player, monkeypatch)
    assert "could not play 'damaged.wav'" in logged.call_args.args[3]
    assert player._currently_playing == []


# APP7 ---------------------------------------------------------------------


@pytest.fixture
def updates(monkeypatch: pytest.MonkeyPatch, tmp_path: pathlib.Path) -> pathlib.Path:
    from gremlin import updater

    monkeypatch.setattr(updater, "updates_dir", lambda: tmp_path)
    return tmp_path


def test_the_update_being_installed_is_noted(
    monkeypatch: pytest.MonkeyPatch, updates: pathlib.Path
) -> None:
    from gremlin import updater
    from gremlin.ui import update_model

    update, backend = rust_update.ready_with_real_settings(updates)
    update.run("updater.setInstallOnExit(true)")
    assert update_model.start_pending_install()
    setup = updates / updater.setup_name("99.0.0")
    assert backend.pending() == ("99.0.0", str(setup))  # type: ignore[attr-defined]
    assert backend._config.value(*update_model._PENDING) == "99.0.0"  # type: ignore[attr-defined]


def test_a_failed_update_is_told_with_try_again(updates: pathlib.Path) -> None:
    from gremlin import updater

    backend = rust_update.real_backend(updates)
    setup = updates / updater.setup_name("99.0.0")
    backend.set_pending("99.0.0", str(setup))  # type: ignore[attr-defined]
    update = rust_update.Update(backend)  # type: ignore[arg-type]
    update.run("updater.startup()")
    # The failure is shown, not a new offer (the check does not run).
    assert update.state == "failed" and update.offers == 1
    assert update.prop("failedVersion") == "99.0.0"
    assert update.prop("failedLog") == str(setup.with_suffix(".log"))
    assert backend.pending() == ("", "")  # type: ignore[attr-defined]  # told once
    # Try Again: the check finds that version; the kept, checked download is
    # used and installed.
    update.run("updater.retryUpdate()")
    update.wait(lambda: update.state == "ready")
    assert update.installs == 1


def test_a_finished_update_is_not_a_failure(updates: pathlib.Path) -> None:
    from gremlin import util

    backend = rust_update.real_backend(updates)
    backend.set_pending(util.get_code_version(), "")  # type: ignore[attr-defined]
    update = rust_update.Update(backend)  # type: ignore[arg-type]
    update.run("updater.startup()")
    assert update.state == "idle" and update.offers == 0


def test_setup_starts_the_previous_version_again_when_an_update_fails() -> None:
    iss = (_ROOT / "installer" / "gremlin_platforms.iss").read_text(encoding="utf-8")
    deinit = iss[iss.index("procedure DeinitializeSetup;"):]
    deinit = deinit[: deinit.index("\nend;") + 5]
    assert "not Finished and" in deinit and "LaunchAfterSilentUpdate" in deinit
    assert "ExecAsOriginalUser(AppExe" in deinit
    assert "AppExe := AppFile('{#MyAppExeName}');" in iss


def test_the_update_dialog_has_the_failed_state() -> None:
    qml = (_ROOT / "qml" / "DialogUpdate.qml").read_text(encoding="utf-8")
    assert 'case "failed":' in qml
    assert "updater.retryUpdate()" in qml


# APP9 ---------------------------------------------------------------------


def test_a_clean_start_runs_no_process_scan(monkeypatch: pytest.MonkeyPatch) -> None:
    import joystick_gremlin as jg

    scans = []
    monkeypatch.setattr(
        jg, "_command_line_process_ids", lambda: scans.append(1) or set()
    )
    monkeypatch.setattr(jg, "acquire_instance_lock", lambda: "lock")
    monkeypatch.setattr(jg, "_gremlin_window_titles", lambda: [])
    assert jg._check_second_copy() == ("lock", True)
    assert scans == []


def test_the_process_scan_runs_once_per_check(monkeypatch: pytest.MonkeyPatch) -> None:
    import joystick_gremlin as jg

    scans = []
    monkeypatch.setattr(
        jg, "_command_line_process_ids", lambda: scans.append(1) or {700}
    )
    monkeypatch.setattr(jg, "_process_image_name", lambda pid: "python.exe")
    monkeypatch.setattr(jg, "acquire_instance_lock", lambda: None)

    def titles() -> list[str]:
        # Two python windows, each asks whether it runs Gremlin.
        assert jg._is_gremlin_process(700) and not jg._is_gremlin_process(800)
        return ["Gremlin-Platforms R2"]

    monkeypatch.setattr(jg, "_gremlin_window_titles", titles)
    monkeypatch.setattr(jg, "_window_process_ids", lambda: {700})
    monkeypatch.setattr(jg, "_this_process_tree", lambda: {os.getpid()})
    monkeypatch.setattr(jg, "_lock_owner_pid", lambda: None)
    prompts = []
    monkeypatch.setattr(
        jg, "_confirm_second_instance",
        lambda held, wins, pids: prompts.append(pids) or "quit",
    )
    assert jg._check_second_copy() == (None, False)
    assert prompts == [[700]] and scans == [1]
    assert jg._scan_cache is None  # outside the check, scans are fresh


# APP10 --------------------------------------------------------------------


def _start_with_profile(
    monkeypatch: pytest.MonkeyPatch, launch: pathlib.Path, profile: str,
    last: pathlib.Path,
) -> tuple[list, list]:
    import joystick_gremlin as jg

    monkeypatch.setattr(jg, "launch_dir", str(launch))
    monkeypatch.setattr(
        jg, "Configuration",
        lambda: SimpleNamespace(value=lambda *key: str(last)),
    )
    loaded: list = []
    told: list = []
    monkeypatch.setattr(
        jg.gremlin.signal, "display_error", lambda *a: told.append(a)
    )
    app = SimpleNamespace(
        backend=SimpleNamespace(
            loadProfile=loaded.append, openLastProfile=loaded.append
        ),
        syslog=mock.Mock(),
    )
    args = argparse.Namespace(profile=profile, enable=False, start_minimized=False)
    jg.JoystickGremlinApp.process_cmd_args(app, args)
    return loaded, told


def test_a_relative_profile_is_read_from_where_the_program_started(
    monkeypatch: pytest.MonkeyPatch, tmp_path: pathlib.Path
) -> None:
    (tmp_path / "profiles").mkdir()
    wanted = tmp_path / "profiles" / "flight.xml"
    wanted.write_text("<profile/>")
    loaded, told = _start_with_profile(
        monkeypatch, tmp_path, "profiles/flight.xml", tmp_path / "last.xml"
    )
    assert loaded == [os.path.normpath(str(wanted))] and told == []


def test_a_missing_profile_is_told_and_the_last_one_opens(
    monkeypatch: pytest.MonkeyPatch, tmp_path: pathlib.Path
) -> None:
    last = tmp_path / "last.xml"
    last.write_text("<profile/>")
    loaded, told = _start_with_profile(monkeypatch, tmp_path, "gone.xml", last)
    assert loaded == [str(last)]
    assert told[0][0] == "Profile not found."
    assert str(tmp_path / "gone.xml") in told[0][1]


# APP12 --------------------------------------------------------------------


def _offered(
    folder: pathlib.Path, fake: "rust_update.FakeBackend"
) -> "rust_update.Update":
    fake.payload = b"data"
    update = rust_update.Update(fake)
    update.tell(rust_update.release_doc("99.0.0", "", setup=True, size=1, sha="a" * 64))
    update.check()
    assert update.state == "available"
    return update


def test_a_full_disk_is_reported_as_one(tmp_path: pathlib.Path) -> None:
    fake = rust_update.FakeBackend(tmp_path)
    fake.outcome = ("write", "There is not enough space on the disk")
    update = _offered(tmp_path, fake)
    update.run("updater.download()")
    update.wait(lambda: update.state == "error")
    text = str(update.prop("errorText"))
    assert text.startswith("Could not save the download")
    assert "not enough space" in text and "checksum" not in text
    assert list(tmp_path.glob("*.part")) == []


def test_a_download_that_cannot_be_renamed_says_so(tmp_path: pathlib.Path) -> None:
    import hashlib

    from gremlin import updater

    fake = rust_update.FakeBackend(tmp_path)
    fake.payload = b"x"
    update = rust_update.Update(fake)
    update.tell(rust_update.release_doc(
        "99.0.0", "", setup=True, size=1, sha=hashlib.sha256(b"x").hexdigest()
    ))
    update.check()
    # Something that cannot be replaced sits where the installer goes.
    blocker = tmp_path / updater.setup_name("99.0.0")
    blocker.mkdir()
    (blocker / "in-use").write_bytes(b"x")
    update.run("updater.download()")
    update.wait(lambda: update.state == "error")
    assert "Could not save the download" in str(update.prop("errorText"))
    assert list(tmp_path.glob("*.part")) == []


def test_an_updates_folder_that_cannot_be_made_says_so(tmp_path: pathlib.Path) -> None:
    (tmp_path / "file").write_bytes(b"x")
    fake = rust_update.FakeBackend(tmp_path / "file" / "updates")
    update = _offered(tmp_path, fake)
    update.run("updater.download()")
    assert update.state == "error"
    assert "Could not save the download" in str(update.prop("errorText"))


# APP14 --------------------------------------------------------------------

_LIVE = r"""
import json, os, sys, time
sys.path.insert(0, '.')
sys.path.insert(0, 'test')
os.environ['QT_QPA_PLATFORM'] = 'offscreen'
from PySide6 import QtCore, QtGui, QtQml, QtQuick
from gremlin import rust_ui
import rust_live_log
app = QtGui.QGuiApplication([])
rust_ui.load()
feed = []
taken = {'seq': 0}
def entries_after(seq):
    new = feed.pop(0) if feed else []
    out = []
    for rank, source, text in new:
        taken['seq'] += 1
        out.append((rank, source, text, taken['seq']))
    return out
rust_live_log.install(log={
    'logging_on': lambda: True, 'start_empty': lambda: True,
    'feed_last_seq': lambda: taken['seq'], 'feed_entries_after': entries_after,
    'feed_start': lambda: None, 'feed_stop': lambda: None,
    'hms': lambda: '12:00:00',
})
engine = QtQml.QQmlApplicationEngine()
engine.loadData(b'''
import QtQuick
import Gremlin.Backend
TextEdit { width: 800; height: 600; textFormat: TextEdit.RichText
  readOnly: true; wrapMode: TextEdit.NoWrap
  property QtObject log: DebugLog {} }
''')
view = engine.rootObjects()[0]
def run(code):
    value, _ = QtQml.QQmlExpression(
        QtQml.QQmlEngine.contextForObject(view), view, code).evaluate()
    return value
run('log.live = true')  # a session, started empty (with its divider)
run('log.attachView(textDocument)')
redraws = []
log = view.property('log')
QtCore.QObject.connect(log, QtCore.SIGNAL('changed()'), lambda: redraws.append(1))
run('text = log.html')
def lines(n, start):
    return [(1 if i % 5 else 3, 'System', f'line {i}') for i in range(start, start + n)]
# 20,051 rows with the divider: the view keeps the last 20,000 (MAX_SESSION).
feed.append(lines(19800, 0))
run('log.refresh()')
holder = view.property('textDocument')
doc = holder.textDocument()
text = doc.toPlainText()
start = text.index('line 1\n')
view.select(start, start + len('line 1'))
times = []
for k in range(10):
    feed.append(lines(25, 19800 + k * 25))
    t = time.perf_counter()
    run('log.refresh()')
    times.append(time.perf_counter() - t)
plain = holder.textDocument().toPlainText().split('\n')
run('log.copyShown()')
shown = QtGui.QGuiApplication.clipboard().text().split('\n')
print(json.dumps({
    'redraws': len(redraws),
    'first': plain[0], 'last': plain[-1], 'count': len(plain),
    'shown': shown[:1] + shown[-1:],
    'selected': view.property('selectedText'),
    'shownCount': run('log.shownCount'), 'total': run('log.totalCount'),
    'red': doc.toHtml().count('#f87171'),
    'slowest_ms': max(times) * 1000,
}))
"""


def test_live_adds_rows_without_drawing_the_view_again() -> None:
    env = dict(os.environ, QT_QPA_PLATFORM="offscreen")
    env.setdefault("QT_QPA_FONTDIR", r"C:\Windows\Fonts")
    done = proc_tree.run(
        [sys.executable, "-c", _LIVE], cwd=_ROOT, env=env,
        text=True, timeout=60,
    )
    assert done.returncode == 0, smoke_report.explain(done)
    out = json.loads(done.stdout.strip().splitlines()[-1])
    assert out["redraws"] == 0  # every Live line was added, none redrawn
    # The divider and 20,050 lines: the view keeps the last 20,000 rows, the
    # top ones (the divider first) dropped off.
    assert out["count"] == 20000 and out["first"] == "line 50"
    assert out["last"] == "line 20049"
    assert out["shown"] == ["line 50", "line 20049"]
    assert out["shownCount"] == 20000 and out["total"] == 20000
    assert out["red"] == 4000  # every fifth line is an error, in color
    assert out["selected"] == "line 1" or out["selected"] == ""
    assert out["slowest_ms"] < 100


def test_the_view_holds_redraws_while_text_is_selected() -> None:
    qml = (_ROOT / "qml" / "DialogLiveLog.qml").read_text(encoding="utf-8")
    assert "if (_view.selectedText.length > 0) {" in qml
    assert "_area.show(_area.source())" in qml
    assert "_debug.attachView(_debugView.document)" in qml
    assert "function onAppended() { _debugView.added() }" in qml
