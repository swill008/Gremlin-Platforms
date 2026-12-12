# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Screen Saver Mode S21-S27: the journal and the disable/enable flows
(gremlin/device_disable.py). Every Windows seam is faked: no device is
disabled or enabled, nothing is elevated, no helper starts."""

from __future__ import annotations

import json
import os
import threading
from collections.abc import Callable, Iterator
from pathlib import Path
from typing import IO

import pytest

from gremlin import device_disable as dd
from gremlin import device_helper_protocol as protocol
from gremlin import pipe_wire

KB = "HID\\VID_046D&PID_C52B&MI_00\\7&1A2B3C4D&0&0000"
PAD = "HID\\VID_045E&PID_0B13\\8&2222&0&0000"
WHEEL = "HID\\VID_346E&PID_0006\\9&3333&0&0000"
OTHER = "HID\\VID_1234&PID_5678\\1&4444&0&0000"


class FakeConn:
    """The helper's side: applies allowed requests to the fake Windows
    status, recording the journal file as it was when each request came."""

    def __init__(self, windows: FakeWindows, journal_file: str) -> None:
        self.windows = windows
        self.journal_file = journal_file
        self.requests: list[dict] = []
        self.journal_at_request: list[dict] = []
        self.answer: dict | None = None
        self.fail_ids: set[str] = set()
        # (op, id) -> the helper's answer; Windows' status is left alone.
        self.said: dict[tuple[str, str], str] = {}
        self.closed = False
        self.silent = False

    def send(self, req: dict) -> None:
        if self.closed:
            raise OSError("closed")
        self.requests.append(req)
        try:
            # Read as the program does: retried while a swap is under way.
            journal = dd.Journal(self.journal_file)._read()
        except FileNotFoundError:
            journal = {}
        self.journal_at_request.append(journal)
        if self.silent:
            self.answer = None
            return
        allowed, results = protocol.check_request(req, journal)
        for device_id in allowed:
            if (req["op"], device_id) in self.said:
                results[device_id] = self.said[(req["op"], device_id)]
                continue
            if device_id in self.fail_ids:
                results[device_id] = "error: pnputil exit code 1"
                continue
            self.windows.status[device_id] = (
                dd.DISABLED if req["op"] == "disable" else dd.ENABLED
            )
            results[device_id] = "done"
        self.answer = {"ok": True, "results": results}

    def recv(self, timeout: float | None) -> dict:
        answer, self.answer = self.answer, None
        if answer is None:
            raise pipe_wire.PipeError("timeout", "no answer in time")
        return answer

    def close(self) -> None:
        self.closed = True


class FakeListener:
    """A pipe_wire.Listener stand-in. Without a connection, accept() waits
    for its stop event (bounded) and returns None, as the real one does."""

    def __init__(self, conn: FakeConn | None) -> None:
        self.conn = conn
        self.closed = threading.Event()
        self.accepts: list[tuple[float | None, int | None]] = []
        self.stop: threading.Event | None = None

    def accept(
        self,
        stop: threading.Event,
        timeout: float | None = None,
        expect_pid: int | None = None,
    ) -> FakeConn | None:
        self.stop = stop
        self.accepts.append((timeout, expect_pid))
        if self.conn is None:
            stop.wait(5)
            return None
        return self.conn

    def close(self) -> None:
        self.closed.set()


class FakeProcess:
    def __init__(self, pid: int | None = 4321) -> None:
        self.alive = True
        self.pid = pid

    def running(self) -> bool:
        return self.alive

    def close(self) -> None:
        pass


class FakeWindows:
    def __init__(self) -> None:
        self.status: dict[str, str] = {}
        self.launches: list[tuple[str, str]] = []
        self.refuse = False
        self.connect = True
        self.conn: FakeConn | None = None
        self.listener: FakeListener | None = None
        self.listener_address = ""

    def read(self, device_id: str) -> str:
        return self.status.get(device_id, dd.NOT_PRESENT)

    def launch(self, file: str, parameters: str) -> FakeProcess:
        self.launches.append((file, parameters))
        if self.refuse:
            raise dd.Refused()
        return FakeProcess()

    def listen(self, address: str, authkey: bytes) -> FakeListener:
        assert address.startswith(protocol.PIPE_PREFIX)
        self.listener_address = address
        assert len(authkey) >= 16
        self.listener = FakeListener(self.conn if self.connect else None)
        return self.listener


Env = tuple[dd.DeviceDisabler, FakeWindows, str]


@pytest.fixture
def env(tmp_path: Path) -> Iterator[Env]:
    windows = FakeWindows()
    journal_file = str(tmp_path / "screen saver mode" / "devices.json")
    windows.conn = FakeConn(windows, journal_file)
    disabler = dd.DeviceDisabler(
        journal_file=journal_file,
        key_file=str(tmp_path / "screen saver mode" / "helper.key"),
        launcher=windows.launch,
        listener_factory=windows.listen,
        status_reader=windows.read,
        connect_timeout_s=1.0,
    )
    yield disabler, windows, journal_file
    disabler.stop_helper()


def _start(disabler: dd.DeviceDisabler) -> tuple[bool, str]:
    got: list[tuple[bool, str]] = []
    done = threading.Event()

    def on_done(ok: bool, error: str) -> None:
        got.append((ok, error))
        done.set()

    disabler.start_helper(on_done)
    assert done.wait(10), "start_helper never called on_done"
    return got[0]


def _journal(path: str) -> dict:
    with open(path, encoding="utf-8") as fh:
        return json.load(fh)


def _settle(disabler: dd.DeviceDisabler) -> None:
    assert disabler.wait_idle(10)


# The helper ----------------------------------------------------------------


def test_start_helper_connects_and_pings(env: Env) -> None:
    disabler, windows, _ = env
    assert _start(disabler) == (True, "")
    assert disabler.helper_running()
    assert disabler.status_text() == ""
    assert windows.conn.requests == [protocol.make_request("ping", [])]
    file, params = windows.launches[0]
    for arg in ("--pipe", "--journal", "--key", "--parent"):
        assert arg in params
    assert file and params


def test_key_file_holds_the_authkey(env: Env, tmp_path: Path) -> None:
    disabler, windows, _ = env
    seen: list[bytes] = []
    real_listen = windows.listen

    def listen(address: str, authkey: bytes) -> FakeListener:
        seen.append(authkey)
        return real_listen(address, authkey)

    disabler._listener_factory = listen
    _start(disabler)
    assert (tmp_path / "screen saver mode" / "helper.key").read_bytes() == seen[0]
    pipe_arg = windows.launches[0][1].split("--pipe ")[1].split()[0].strip('"')
    assert protocol.PIPE_PREFIX + pipe_arg == windows.listener_address


def test_refused_reports_false_and_status_text(env: Env) -> None:
    disabler, windows, _ = env
    windows.refuse = True
    ok, error = _start(disabler)
    assert not ok
    assert "refused" in error
    assert not disabler.helper_running()
    text = disabler.status_text()
    assert text.startswith(dd.HELPER_NOT_RUNNING_TEXT)
    assert "refused" in text
    assert windows.listener.closed.is_set()


def test_no_connection_times_out(env: Env) -> None:
    disabler, windows, _ = env
    windows.connect = False
    ok, error = _start(disabler)
    assert not ok and error == dd.NO_CONNECTION_TEXT
    assert disabler.status_text().startswith(dd.HELPER_NOT_RUNNING_TEXT)


def test_status_text_empty_when_not_wanted(env: Env) -> None:
    disabler, windows, _ = env
    assert disabler.status_text() == ""
    windows.refuse = True
    _start(disabler)
    disabler.stop_helper()
    assert disabler.status_text() == ""


def test_stop_helper_sends_quit(env: Env) -> None:
    disabler, windows, _ = env
    _start(disabler)
    disabler.stop_helper()
    assert windows.conn.requests[-1] == protocol.make_request("quit", [])
    assert not disabler.helper_running()


# Disable -------------------------------------------------------------------


def test_disable_journal_written_before_the_request(env: Env) -> None:
    disabler, windows, journal_file = env
    windows.status.update({KB: dd.ENABLED, PAD: dd.ENABLED})
    _start(disabler)
    disabler.disable([("Keyboard", KB), ("Pad", PAD)])
    _settle(disabler)
    req = windows.conn.requests[-1]
    assert req == protocol.make_request("disable", [KB, PAD])
    at_request = windows.conn.journal_at_request[-1]
    assert at_request[KB]["state"] == "to be disabled"
    assert at_request[PAD]["state"] == "to be disabled"
    assert at_request[KB]["name"] == "Keyboard"
    after = _journal(journal_file)
    assert after[KB]["state"] == "disabled"
    assert after[PAD]["state"] == "disabled"
    assert after[KB]["time"]


def test_disable_failure_and_partial(env: Env) -> None:
    disabler, windows, journal_file = env
    windows.status.update({KB: dd.ENABLED, PAD: dd.ENABLED})
    windows.conn.fail_ids = {PAD}
    _start(disabler)
    disabler.disable([("Keyboard", KB), ("Pad", PAD)])
    _settle(disabler)
    after = _journal(journal_file)
    assert after[KB]["state"] == "disabled"
    assert after[PAD]["state"] == "disable failed"
    assert "pnputil" in after[PAD]["result"]
    assert "enabled" in after[PAD]["result"]


def test_disable_state_comes_from_windows_not_the_helper(env: Env) -> None:
    disabler, windows, journal_file = env
    windows.status[KB] = dd.ENABLED
    _start(disabler)
    real_send = windows.conn.send

    def lying_send(req: dict) -> None:
        real_send(req)
        if req["op"] == "disable":
            windows.status[KB] = dd.ENABLED  # "done" but Windows says no

    windows.conn.send = lying_send
    disabler.disable([("Keyboard", KB)])
    _settle(disabler)
    assert _journal(journal_file)[KB]["state"] == "disable failed"


def test_disable_skips_device_disabled_outside_gremlin(env: Env) -> None:
    disabler, windows, journal_file = env
    windows.status.update({KB: dd.ENABLED, OTHER: dd.DISABLED})
    _start(disabler)
    disabler.disable([("Keyboard", KB), ("Other", OTHER)])
    _settle(disabler)
    assert OTHER not in _journal(journal_file)
    assert OTHER not in windows.conn.requests[-1]["ids"]


def test_disable_skips_bad_ids_and_absent_devices(env: Env) -> None:
    disabler, windows, journal_file = env
    windows.status[KB] = dd.ENABLED
    _start(disabler)
    disabler.disable([("Bad", 'USB\\X" & del'), ("Gone", WHEEL), ("Keyboard", KB)])
    _settle(disabler)
    assert set(_journal(journal_file)) == {KB}
    assert windows.conn.requests[-1]["ids"] == [KB]


def test_disable_does_nothing_without_the_helper(env: Env) -> None:
    disabler, windows, journal_file = env
    windows.status[KB] = dd.ENABLED
    disabler.disable([("Keyboard", KB)])
    _settle(disabler)
    assert not os.path.exists(journal_file)
    assert windows.status[KB] == dd.ENABLED


def test_helper_gone_mid_request_marks_failed_and_drops(env: Env) -> None:
    disabler, windows, journal_file = env
    windows.status[KB] = dd.ENABLED
    _start(disabler)
    windows.conn.silent = True
    disabler.disable([("Keyboard", KB)])
    _settle(disabler)
    assert _journal(journal_file)[KB]["state"] == "disable failed"
    assert not disabler.helper_running()


# Enable --------------------------------------------------------------------


def _disabled(
    disabler: dd.DeviceDisabler, windows: FakeWindows, *devices: tuple[str, str]
) -> None:
    for _name, device_id in devices:
        windows.status[device_id] = dd.ENABLED
    _start(disabler)
    disabler.disable(list(devices))
    _settle(disabler)


def test_enable_only_journal_ids(env: Env) -> None:
    disabler, windows, journal_file = env
    _disabled(disabler, windows, ("Keyboard", KB), ("Pad", PAD))
    windows.status[OTHER] = dd.DISABLED  # the user's own
    disabler.enable_pending()
    _settle(disabler)
    req = windows.conn.requests[-1]
    assert req["op"] == "enable"
    assert sorted(req["ids"]) == sorted([KB, PAD])
    for sent in windows.conn.requests:
        assert OTHER not in sent["ids"]
    at_request = windows.conn.journal_at_request[-1]
    assert at_request[KB]["state"] == "to be enabled"
    after = _journal(journal_file)
    assert after[KB]["state"] == after[PAD]["state"] == "enabled"
    assert windows.status[OTHER] == dd.DISABLED


def test_enable_skips_already_enabled_entries(env: Env) -> None:
    disabler, windows, _ = env
    _disabled(disabler, windows, ("Keyboard", KB))
    disabler.enable_pending()
    _settle(disabler)
    count = len(windows.conn.requests)
    disabler.enable_pending()
    _settle(disabler)
    assert len(windows.conn.requests) == count


def test_not_present_stays_pending_and_arrival_retries(env: Env) -> None:
    disabler, windows, journal_file = env
    _disabled(disabler, windows, ("Keyboard", KB), ("Wheel", WHEEL))
    windows.status[WHEEL] = dd.NOT_PRESENT  # unplugged while off
    disabler.enable_pending()
    _settle(disabler)
    after = _journal(journal_file)
    assert after[KB]["state"] == "enabled"
    assert after[WHEEL]["state"] == "to be enabled"
    assert WHEEL not in windows.conn.requests[-1]["ids"]
    windows.status[WHEEL] = dd.DISABLED  # plugged in again
    disabler.on_device_arrival()
    _settle(disabler)
    assert windows.conn.requests[-1] == protocol.make_request("enable", [WHEEL])
    assert _journal(journal_file)[WHEEL]["state"] == "enabled"


def test_arrival_does_nothing_when_nothing_pending(env: Env) -> None:
    disabler, windows, _ = env
    _disabled(disabler, windows, ("Keyboard", KB))
    disabler.enable_pending()
    _settle(disabler)
    count = len(windows.conn.requests)
    disabler.on_device_arrival()
    _settle(disabler)
    assert len(windows.conn.requests) == count


def test_enable_failure_is_recorded_and_retried(env: Env) -> None:
    disabler, windows, journal_file = env
    _disabled(disabler, windows, ("Keyboard", KB))
    windows.conn.fail_ids = {KB}
    disabler.enable_pending()
    _settle(disabler)
    assert _journal(journal_file)[KB]["state"] == "enable failed"
    windows.conn.fail_ids = set()
    disabler.enable_pending()
    _settle(disabler)
    assert _journal(journal_file)[KB]["state"] == "enabled"


# Recovery at start (S24) -----------------------------------------------------


def _write(journal_file: str, entries: dict) -> None:
    os.makedirs(os.path.dirname(journal_file), exist_ok=True)
    with open(journal_file, "w", encoding="utf-8") as fh:
        json.dump(entries, fh)


def _entry(name: str, state: str) -> dict:
    return {"name": name, "state": state, "time": "", "result": ""}


def test_recover_at_start_enables_everything_not_enabled(env: Env) -> None:
    disabler, windows, journal_file = env
    _write(
        journal_file,
        {
            KB: _entry("Keyboard", "to be disabled"),
            PAD: _entry("Pad", "disabled"),
            WHEEL: _entry("Wheel", "enabled"),
        },
    )
    windows.status.update({KB: dd.DISABLED, PAD: dd.DISABLED, WHEEL: dd.ENABLED})
    windows.status[OTHER] = dd.DISABLED
    disabler.recover_at_start()
    for _ in range(100):
        if disabler.helper_running() and windows.conn.requests[-1]["op"] == "enable":
            break
        threading.Event().wait(0.05)
    _settle(disabler)
    assert windows.launches
    enables = [r for r in windows.conn.requests if r["op"] == "enable"]
    assert len(enables) == 1
    assert sorted(enables[0]["ids"]) == sorted([KB, PAD])
    after = _journal(journal_file)
    assert all(e["state"] == "enabled" for e in after.values())
    assert windows.status[OTHER] == dd.DISABLED


def test_recover_at_start_does_nothing_when_all_enabled(env: Env) -> None:
    disabler, windows, journal_file = env
    _write(journal_file, {KB: _entry("Keyboard", "enabled")})
    disabler.recover_at_start()
    _settle(disabler)
    assert windows.launches == []


def test_recover_refused_leaves_journal_and_says_so(env: Env) -> None:
    disabler, windows, journal_file = env
    _write(journal_file, {KB: _entry("Keyboard", "disabled")})
    windows.refuse = True
    disabler.recover_at_start()
    for _ in range(100):
        if disabler.status_text():
            break
        threading.Event().wait(0.05)
    assert "refused" in disabler.status_text()
    assert _journal(journal_file)[KB]["state"] == "disabled"


# The journal ---------------------------------------------------------------


def test_journal_states_are_the_protocol_states(tmp_path: Path) -> None:
    journal = dd.Journal(str(tmp_path / "j.json"))
    with pytest.raises(ValueError):
        journal.set(KB, "Keyboard", "off")
    for state in protocol.STATES:
        journal.set(KB, "Keyboard", state)
        journal.save()
        assert dd.Journal(journal.path).load().state(KB) == state


def test_atomic_save_survives_crash_mid_write(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    path = str(tmp_path / "j.json")
    journal = dd.Journal(path)
    journal.set(KB, "Keyboard", "disabled")
    journal.save()

    def broken_dump(obj: object, fh: IO[str], **kwargs: object) -> None:
        fh.write('{"half": ')
        raise OSError("power cut")

    monkeypatch.setattr(dd.json, "dump", broken_dump)
    journal.set(KB, "Keyboard", "to be enabled")
    with pytest.raises(OSError):
        journal.save()
    monkeypatch.undo()
    assert dd.Journal(path).load().state(KB) == "disabled"


def test_atomic_save_survives_crash_before_replace(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    path = str(tmp_path / "j.json")
    journal = dd.Journal(path)
    journal.set(KB, "Keyboard", "disabled")
    journal.save()

    def no_replace(src: str, dst: str) -> None:
        raise OSError("crash")

    monkeypatch.setattr(dd.os, "replace", no_replace)
    journal.set(KB, "Keyboard", "to be enabled")
    with pytest.raises(OSError):
        journal.save()
    monkeypatch.undo()
    assert dd.Journal(path).load().state(KB) == "disabled"


def test_a_journal_busy_for_a_moment_is_read_again_not_set_aside(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """Windows refuses a read (PermissionError) while another thread swaps
    the file in; that is not a damaged journal: read again, keep the file."""
    path = tmp_path / "j.json"
    journal = dd.Journal(str(path))
    journal.set(KB, "Keyboard", "disabled")
    journal.save()
    real_open = open
    refused = [2]

    def busy_open(file: object, *args: object, **kwargs: object) -> IO[str]:
        if file == str(path) and refused[0]:
            refused[0] -= 1
            raise PermissionError(13, "Permission denied")
        return real_open(file, *args, **kwargs)  # type: ignore[call-overload]

    monkeypatch.setattr("builtins.open", busy_open)
    assert dd.Journal(str(path)).load().state(KB) == "disabled"
    monkeypatch.undo()
    assert path.exists()
    assert not (tmp_path / "j.json.bad").exists()


def test_unreadable_journal_is_kept_aside(tmp_path: Path) -> None:
    path = tmp_path / "j.json"
    path.write_text("{not json", encoding="utf-8")
    assert dd.Journal(str(path)).load().entries == {}
    assert (tmp_path / "j.json.bad").exists()


# Nothing real ----------------------------------------------------------------


def test_real_seams_refuse_under_pytest() -> None:
    with pytest.raises(dd.RealCallBlocked):
        dd.device_status(KB)
    with pytest.raises(dd.RealCallBlocked):
        dd._real_launcher("x.exe", "")
    with pytest.raises(dd.RealCallBlocked):
        dd._pipe_listener(protocol.PIPE_PREFIX + "test", b"k" * 32)


def test_manager_is_one_instance_with_real_seams() -> None:
    one = dd.manager()
    assert one is dd.manager()
    assert one._launcher is dd._real_launcher
    assert one._status is dd.device_status
    assert one._listener_factory is dd._pipe_listener


def test_helper_command_from_source_runs_the_script() -> None:
    file, params = dd.helper_command("ab", "J", "K")
    assert file == dd.sys.executable
    assert dd.HELPER_SCRIPT in params
    assert f"--parent {os.getpid()}" in params


def test_helper_command_frozen_uses_the_exe(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setattr(dd.sys, "frozen", True, raising=False)
    file, params = dd.helper_command("ab", "J", "K")
    assert os.path.basename(file) == dd.HELPER_EXE
    assert dd.HELPER_SCRIPT not in params


# ----- the accept wait: only the launched helper, woken by its stop event


def test_accept_expects_the_launched_helpers_pid(env: Env) -> None:
    disabler, windows, _ = env
    assert _start(disabler) == (True, "")
    assert windows.listener is not None
    assert windows.listener.accepts == [(disabler._connect_timeout_s, 4321)]


def test_no_connection_sets_the_stop_event_without_a_self_connect(
    env: Env,
) -> None:
    """The waiting accept is woken by its stop event; nothing connects to
    the pipe to wake it (the old self-connect hung quitting, 2026-11-16)."""
    disabler, windows, _ = env
    windows.connect = False
    assert _start(disabler) == (False, dd.NO_CONNECTION_TEXT)
    assert windows.listener is not None and windows.listener.stop is not None
    assert windows.listener.stop.is_set()
    assert windows.listener.closed.is_set()


def test_another_process_is_turned_away_and_the_wait_goes_on(env: Env) -> None:
    """A process other than the launched helper (wrong pid or wrong key) is
    refused by pipe_wire; the disabler keeps waiting for the helper."""
    disabler, windows, _ = env
    real_listen = windows.listen

    def listen(address: str, authkey: bytes) -> FakeListener:
        listener = real_listen(address, authkey)
        errors = [
            pipe_wire.PipeError("wrong_process", "not the helper"),
            pipe_wire.PipeError("auth_failed", "wrong key"),
        ]
        real_accept = listener.accept

        def accept(
            stop: threading.Event,
            timeout: float | None = None,
            expect_pid: int | None = None,
        ) -> FakeConn | None:
            if errors:
                raise errors.pop(0)
            return real_accept(stop, timeout, expect_pid)

        listener.accept = accept  # type: ignore[method-assign]
        return listener

    disabler._listener_factory = listen
    assert _start(disabler) == (True, "")
    assert disabler.helper_running()


def test_a_failed_handshake_from_the_helper_is_reported(env: Env) -> None:
    disabler, windows, _ = env
    real_listen = windows.listen

    def listen(address: str, authkey: bytes) -> FakeListener:
        listener = real_listen(address, authkey)

        def accept(*args: object, **kwargs: object) -> None:
            raise pipe_wire.PipeError("closed", "the helper hung up")

        listener.accept = accept  # type: ignore[method-assign]
        return listener

    disabler._listener_factory = listen
    ok, error = _start(disabler)
    assert not ok and error.startswith("The helper did not connect (")


def test_launched_venv_python_has_no_pid_to_check(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """A virtual environment's python.exe only starts the real interpreter
    as a child: its pid is not the one that connects."""
    venv = r"C:\venv\Scripts\python.exe"
    monkeypatch.setattr(dd.sys, "executable", venv)
    monkeypatch.setattr(
        dd.sys, "_base_executable", r"C:\Python\python.exe", raising=False
    )
    assert not dd._connects_itself(venv)
    assert dd._connects_itself(r"C:\Program\Gremlin Device Helper.exe")
    monkeypatch.setattr(dd.sys, "_base_executable", venv, raising=False)
    assert dd._connects_itself(venv)


# Restart-pending disables and enables (S34, D-12-SSM-PENDING-RESTART) -------

MIC = "HID\\VID_352F&PID_0100&MI_03&COL01\\8&2B&0&0000"
OLD_USB = "USB\\VID_28DE&PID_1205\\ABC123"
EXIT_3010 = "error: pnputil exit 3010: System reboot is needed to complete changes."


def test_disable_targets_the_listed_part_only(env: Env) -> None:
    disabler, windows, journal_file = env
    windows.status[KB] = dd.ENABLED
    _start(disabler)
    disabler.disable([("Keyboard", KB)])
    _settle(disabler)
    assert windows.conn.requests[-1] == protocol.make_request("disable", [KB])
    assert set(_journal(journal_file)) == {KB}
    assert not hasattr(disabler, "set_protected")
    assert not hasattr(dd, "physical_parent")


def test_disable_answered_3010_is_undone_at_once(env: Env) -> None:
    disabler, windows, journal_file = env
    windows.status[MIC] = dd.ENABLED
    windows.status[PAD] = dd.ENABLED
    _start(disabler)
    windows.conn.said[("disable", MIC)] = EXIT_3010
    disabler.disable([("Mic", MIC), ("Pad", PAD)])
    _settle(disabler)
    ops = [(r["op"], r["ids"]) for r in windows.conn.requests[1:]]
    assert ops == [("disable", [MIC, PAD]), ("enable", [MIC])]
    entries = _journal(journal_file)
    assert entries[MIC]["state"] == dd.DISABLE_FAILED
    assert entries[MIC]["result"] == "Windows wanted a restart, undone"
    assert entries[PAD]["state"] == dd.DISABLED


def test_disable_3010_undo_failure_is_recorded(env: Env) -> None:
    disabler, windows, journal_file = env
    windows.status[MIC] = dd.ENABLED
    _start(disabler)
    windows.conn.said[("disable", MIC)] = EXIT_3010
    windows.conn.said[("enable", MIC)] = "error: pnputil exit 1: no"
    disabler.disable([("Mic", MIC)])
    _settle(disabler)
    entry = _journal(journal_file)[MIC]
    assert entry["state"] == dd.DISABLE_FAILED
    assert entry["result"] == (
        "Windows wanted a restart, undo failed: error: pnputil exit 1: no"
    )


def test_enable_sends_for_a_flagged_device_still_running(env: Env) -> None:
    """The mic: journal "disabled", Windows runs it but its disabled flag is
    set (device_status says disabled): it must be enabled, not skipped."""
    disabler, windows, journal_file = env
    _write(journal_file, {MIC: _entry("Mic", dd.DISABLED)})
    windows.status[MIC] = dd.DISABLED
    _start(disabler)
    disabler.enable_pending()
    _settle(disabler)
    assert windows.conn.requests[-1] == protocol.make_request("enable", [MIC])
    assert _journal(journal_file)[MIC]["state"] == dd.ENABLED


def test_enable_never_skips_a_disable_failed_entry(env: Env) -> None:
    disabler, windows, journal_file = env
    _write(journal_file, {MIC: _entry("Mic", dd.DISABLE_FAILED)})
    windows.status[MIC] = dd.ENABLED
    _start(disabler)
    disabler.enable_pending()
    _settle(disabler)
    assert windows.conn.requests[-1] == protocol.make_request("enable", [MIC])
    entry = _journal(journal_file)[MIC]
    assert entry["state"] == dd.ENABLED and entry["result"] == "done"


def test_enable_refused_pending_reboot_stays_to_be_enabled(env: Env) -> None:
    disabler, windows, journal_file = env
    _write(journal_file, {MIC: _entry("Mic", dd.DISABLED)})
    windows.status[MIC] = dd.DISABLED
    _start(disabler)
    said = "error: pnputil exit 1: Failed to enable device: pending system reboot."
    windows.conn.said[("enable", MIC)] = said
    disabler.enable_pending()
    _settle(disabler)
    entry = _journal(journal_file)[MIC]
    assert entry["state"] == dd.TO_BE_ENABLED
    assert entry["result"] == said


def test_old_usb_journal_entries_are_still_enabled(env: Env) -> None:
    disabler, windows, journal_file = env
    _write(
        journal_file,
        {
            OLD_USB: _entry("Steam Controller", dd.DISABLED),
            KB: _entry("Keyboard", dd.DISABLE_FAILED),
        },
    )
    windows.status[OLD_USB] = dd.DISABLED
    windows.status[KB] = dd.DISABLED
    disabler.recover_at_start()
    for _ in range(100):
        if disabler.helper_running() and windows.conn.requests[-1]["op"] == "enable":
            break
        threading.Event().wait(0.05)
    _settle(disabler)
    assert windows.conn.requests[-1]["op"] == "enable"
    assert set(windows.conn.requests[-1]["ids"]) == {OLD_USB, KB}
    entries = _journal(journal_file)
    assert entries[OLD_USB]["state"] == dd.ENABLED
    assert entries[KB]["state"] == dd.ENABLED


def _put(ref: object, value: int) -> None:
    """Writes through a ctypes.byref() argument."""
    getattr(ref, "_obj").value = value  # noqa: B009 - private ctypes attribute


class _FakeFn:
    def __init__(self, body: Callable[..., int]) -> None:
        self.body = body
        self.argtypes: object = None
        self.restype: object = None

    def __call__(self, *args: object) -> int:
        return self.body(*args)


class _FakeCfg:
    """cfgmgr32 for device_status: a present device, running with no
    problem, whose ConfigFlags hold the given value."""

    def __init__(self, flags: int | None) -> None:
        self.flags = flags
        self.CM_Locate_DevNodeW = _FakeFn(self._locate)
        self.CM_Get_DevNode_Status = _FakeFn(self._status)
        self.CM_Get_DevNode_Registry_PropertyW = _FakeFn(self._property)

    def _locate(self, devinst: object, _id: str, _flags: int) -> int:
        _put(devinst, 7)
        return 0

    def _status(self, status: object, problem: object, _dev: object, _f: int) -> int:
        _put(status, 0x0000000A)  # DN_DRIVER_LOADED | DN_STARTED
        _put(problem, 0)
        return 0

    def _property(
        self,
        _dev: object,
        prop: int,
        _type: object,
        buf: object,
        _size: object,
        _f: int,
    ) -> int:
        assert prop == 0x0B  # CM_DRP_CONFIGFLAGS (cfgmgr32.h; 0x0A is CM_DRP_DRIVER)
        if self.flags is None:
            return 0x25  # CR_NO_SUCH_VALUE
        _put(buf, self.flags)
        return 0


@pytest.mark.parametrize(
    ("flags", "expected"),
    [(0x1, dd.DISABLED), (0x401, dd.DISABLED), (0x400, dd.ENABLED), (None, dd.ENABLED)],
)
def test_device_status_reads_the_disabled_flag(
    monkeypatch: pytest.MonkeyPatch, flags: int | None, expected: str
) -> None:
    """Only cfgmgr32 is faked (no Windows call is made)."""
    import ctypes

    cfg = _FakeCfg(flags)
    monkeypatch.setattr(dd, "_under_test", lambda: False)
    monkeypatch.setattr(ctypes, "WinDLL", lambda name: cfg, raising=False)
    assert dd.device_status(MIC) == expected


def test_device_status_reads_the_configflags_property() -> None:
    """12 S34: a device counts as disabled by its ConfigFlags disabled bit, so the
    status read asks Windows for CM_DRP_CONFIGFLAGS (cfgmgr32.h: 0x0B), not
    CM_DRP_DRIVER (0x0A)."""
    from gremlin import device_disable

    assert device_disable.CM_DRP_CONFIGFLAGS == 0x0B
