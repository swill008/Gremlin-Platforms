# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Builds test/golden_files/sound_expected.json (Rust port stage J1 group C), read
by native/crates/os_win/src/sound.rs tests.

Two parts, both from today's Python:

* `decode_errors`: the text `miniaudio.decode_file` raises for a file that is
  not audio, an empty file and a missing file (the text Play Sound's warning
  shows). Nothing is played.
* `scenarios`: the real `gremlin.audio_player.AudioPlayer` run over a fake
  `AudioSample` (no audio device, nothing is decoded or played): the order of
  open / start / cancel / close calls and the warnings logged, for the three
  playback modes, Stop with sounds queued, requests with no Run on, and a file
  that cannot be opened.

Update the file ONLY when the behaviour changes on purpose:

    poetry run python test/golden_files/make_sound_expected.py

Run it with a temporary USERPROFILE; it never loads real vJoy.
"""

from __future__ import annotations

import json
import logging
import os
import sys
import tempfile
import threading
import time
from collections.abc import Callable
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
WORK = Path(tempfile.mkdtemp(prefix="sound_expected_"))
os.environ["USERPROFILE"] = str(WORK)
sys.path.insert(0, str(ROOT))

import miniaudio  # noqa: E402

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import audio_player, log_once  # noqa: E402
from gremlin.common import SingletonMetaclass  # noqa: E402

LOG: list[str] = []
LOG_LOCK = threading.Lock()
SAMPLES: dict[str, FakeSample] = {}


def note(text: str) -> None:
    with LOG_LOCK:
        LOG.append(text)


class FakeSample:
    """AudioSample without a device: it ends when finish() is called or it is
    cancelled."""

    def __init__(self, sound_file: str, play_volume: int) -> None:
        if sound_file.startswith("bad"):
            raise RuntimeError("boom")
        self.name = sound_file
        self.done = threading.Event()
        self.closed = False
        SAMPLES[sound_file] = self
        note(f"open {sound_file} {play_volume}")

    def play(self) -> None:
        note(f"start {self.name}")

    def finish(self) -> None:
        self.done.set()

    def block(self, still_wanted: Callable[[], bool]) -> None:
        while not self.done.wait(0.5):
            if not still_wanted():
                return

    def cancel(self) -> None:
        note(f"cancel {self.name}")
        self.done.set()

    def close_if_done(self) -> bool:
        if self.done.is_set():
            self.close()
        return self.closed

    def close(self, timeout: float = 0.5) -> None:
        self.done.wait(max(timeout, 0.0))
        if not self.closed:
            self.closed = True
            note(f"close {self.name}")


class Collect(logging.Handler):
    def __init__(self) -> None:
        super().__init__()
        self.lines: list[str] = []

    def emit(self, record: logging.LogRecord) -> None:
        self.lines.append(record.getMessage())


def wait_for(text: str, timeout: float = 5.0) -> None:
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        with LOG_LOCK:
            if text in LOG:
                return
        time.sleep(0.005)
    raise AssertionError(f"timed out waiting for {text!r}; log {LOG}")


def player(mode: str) -> audio_player.AudioPlayer:
    SingletonMetaclass._instances.clear()
    instance = audio_player.AudioPlayer()
    instance._playback_mode = mode
    return instance


def scenario(
    name: str, mode: str, body: Callable[[audio_player.AudioPlayer], None]
) -> dict:
    LOG.clear()
    SAMPLES.clear()
    log_once.reset()
    handler = Collect()
    logger = logging.getLogger("user")
    logger.addHandler(handler)
    logger.setLevel(logging.DEBUG)
    try:
        body(player(mode))
    finally:
        logger.removeHandler(handler)
    return {"mode": mode, "log": list(LOG), "warnings": handler.lines}


def sequential(p: audio_player.AudioPlayer) -> None:
    p.start()
    p.enqueue("a", 80)
    p.enqueue("b", 50)
    wait_for("start a")
    time.sleep(0.2)
    note(
        "check: b not opened yet" if "open b 50" not in LOG else "check: b opened early"
    )
    SAMPLES["a"].finish()
    wait_for("start b")
    SAMPLES["b"].finish()
    wait_for("close b")
    p.stop()


def interrupt(p: audio_player.AudioPlayer) -> None:
    p.start()
    p.enqueue("a", 100)
    wait_for("start a")
    p.enqueue("b", 100)
    wait_for("start b")
    wait_for("close a")
    p.stop()


def overlap(p: audio_player.AudioPlayer) -> None:
    p.start()
    p.enqueue("a", 100)
    p.enqueue("b", 30)
    wait_for("start a")
    wait_for("start b")
    SAMPLES["a"].finish()
    SAMPLES["b"].finish()
    wait_for("close a")
    wait_for("close b")
    p.stop()


def stop_clears(p: audio_player.AudioPlayer) -> None:
    p.start()
    p.enqueue("a", 100)
    p.enqueue("b", 100)
    p.enqueue("c", 100)
    wait_for("start a")
    p.stop()
    time.sleep(0.1)


def outside_a_run(p: audio_player.AudioPlayer) -> None:
    p.enqueue("a", 100)
    p.start()
    time.sleep(0.1)
    p.stop()
    p.enqueue("b", 100)
    p.start()
    time.sleep(0.1)
    p.stop()


def unreadable(p: audio_player.AudioPlayer) -> None:
    p.start()
    p.enqueue("bad1", 100)
    p.enqueue("ok", 100)
    p.enqueue("bad1", 100)
    wait_for("start ok")
    SAMPLES["ok"].finish()
    wait_for("close ok")
    time.sleep(0.1)
    p.stop()


def decode_errors() -> dict:
    junk = WORK / "junk.wav"
    junk.write_text("junk", encoding="utf-8")
    empty = WORK / "empty.wav"
    empty.write_bytes(b"")
    missing = WORK / "missing.wav"
    out = {}
    for name, path in (("junk", junk), ("empty", empty), ("missing", missing)):
        try:
            miniaudio.decode_file(str(path))
        except Exception as exc:
            text = str(exc).replace(str(path), "<PATH>")
            out[name] = {"type": type(exc).__name__, "text": text}
    return out


def main() -> None:
    audio_player.AudioSample = FakeSample  # type: ignore[misc]
    data = {
        "decode_errors": decode_errors(),
        "scenarios": {
            "sequential": scenario("sequential", "Sequential", sequential),
            "interrupt": scenario("interrupt", "Interrupt", interrupt),
            "overlap": scenario("overlap", "Overlap", overlap),
            "stop_clears": scenario("stop_clears", "Sequential", stop_clears),
            "outside_a_run": scenario("outside_a_run", "Sequential", outside_a_run),
            "unreadable": scenario("unreadable", "Sequential", unreadable),
        },
    }
    target = ROOT / "test" / "golden_files" / "sound_expected.json"
    target.write_text(
        json.dumps(data, indent=1, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    print(f"wrote {target}")


if __name__ == "__main__":
    main()
