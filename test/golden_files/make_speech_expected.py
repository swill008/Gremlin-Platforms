# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Builds test/golden_files/speech_expected.json (Rust port stage J1 group C), read
by native/crates/os_win/src/speech/tests.rs.

The real `gremlin.tts.TTSManager` is run over a fake `QTextToSpeech` (no Windows
speech engine is made, nothing is synthesised or said). The fake follows Qt's
documented states: `say` makes it Speaking, `stop` makes it Ready, and (the
assumption this file pins, as the Rust port's engine seam does) `stop` emits
`stateChanged(Ready)` before it returns when it was not Ready. For each scenario
the file keeps the engine calls in order and the warnings logged.

Update the file ONLY when the behaviour changes on purpose:

    poetry run python test/golden_files/make_speech_expected.py

Run it with a temporary USERPROFILE; it never loads real vJoy.
"""

from __future__ import annotations

import json
import logging
import os
import sys
import tempfile
from collections.abc import Callable
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
os.environ["USERPROFILE"] = tempfile.mkdtemp(prefix="speech_expected_")
sys.path.insert(0, str(ROOT))

from PySide6 import QtCore  # noqa: E402

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import tts  # noqa: E402
from gremlin.common import SingletonMetaclass  # noqa: E402
from gremlin.config import Configuration  # noqa: E402

LOG: list[str] = []
ENGINES: list[FakeEngine] = []
ENGINE_LISTED = True


class _State:
    Ready = "Ready"
    Speaking = "Speaking"
    Error = "Error"


class _Signal:
    def __init__(self) -> None:
        self.slots: list = []

    def connect(self, slot: Callable[..., None]) -> None:
        self.slots.append(slot)

    def disconnect(self, slot: Callable[..., None]) -> None:
        self.slots.remove(slot)

    def emit(self, *args: str) -> None:
        for slot in list(self.slots):
            slot(*args)


class _Voice:
    def __init__(self, name: str) -> None:
        self._name = name

    def name(self) -> str:
        return self._name


class FakeEngine(QtCore.QObject):
    State = _State

    def __init__(self, engine_name: str) -> None:
        super().__init__()
        LOG.append("engine new")
        self._state = _State.Ready
        self.stateChanged = _Signal()  # type: ignore[assignment]
        self.rate = self.volume = self.pitch = 0.0
        ENGINES.append(self)

    @staticmethod
    def availableEngines() -> list[str]:
        return ["winrt"] if ENGINE_LISTED else ["other"]

    def availableVoices(self) -> list[_Voice]:
        return [_Voice("Anna"), _Voice("Bob")]

    def setVoice(self, voice: _Voice) -> None:
        LOG.append(f"voice {voice.name()}")

    def state(self) -> str:
        return self._state

    def stop(self) -> None:
        LOG.append("stop")
        if self._state != _State.Ready:
            self._state = _State.Ready
            self.stateChanged.emit(_State.Ready)

    def setRate(self, rate: float) -> None:
        self.rate = rate

    def setVolume(self, volume: float) -> None:
        self.volume = volume

    def setPitch(self, pitch: float) -> None:
        self.pitch = pitch

    def say(self, text: str) -> None:
        LOG.append(f"say {text} {self.rate!r} {self.volume!r} {self.pitch!r}")
        self._state = _State.Speaking

    def deleteLater(self) -> None:
        pass

    def end(self) -> None:
        """The speech ends on its own."""
        LOG.append("end")
        self._state = _State.Ready
        self.stateChanged.emit(_State.Ready)


class Collect(logging.Handler):
    def __init__(self) -> None:
        super().__init__()
        self.lines: list[str] = []

    def emit(self, record: logging.LogRecord) -> None:
        self.lines.append(record.getMessage())


def voices_note(m: tts.TTSManager) -> str:
    return "voices " + ",".join(v.name() for v in m.available_voices())


def request(
    text: str, rate: float = 0.0, volume: float = 1.0, pitch: float = 0.0
) -> tts.TTSRequest:
    return tts.TTSRequest(text=text, rate=rate, volume=volume, pitch=pitch)


def scenario(voice: str, listed: bool, body: Callable[[tts.TTSManager], None]) -> dict:
    global ENGINE_LISTED
    ENGINE_LISTED = listed
    LOG.clear()
    ENGINES.clear()
    SingletonMetaclass._instances.clear()
    Configuration().set("action", "text-to-speech", "voice", voice)
    handler = Collect()
    logger = logging.getLogger("system")
    logger.addHandler(handler)
    try:
        body(tts.TTSManager())
    finally:
        logger.removeHandler(handler)
    return {
        "voice": voice,
        "engine_listed": listed,
        "log": list(LOG),
        "warnings": handler.lines,
    }


Q = tts.TTSQueueMode


def queue_back(m: tts.TTSManager) -> None:
    m.start()
    for text in "ABC":
        m.enqueue(request(text), Q.QueueBack)
    ENGINES[0].end()
    ENGINES[0].end()


def queue_front(m: tts.TTSManager) -> None:
    m.start()
    m.enqueue(request("A"), Q.QueueBack)
    m.enqueue(request("B"), Q.QueueBack)
    m.enqueue(request("C"), Q.QueueFront)
    ENGINES[0].end()
    ENGINES[0].end()


def interrupt_empty_queue(m: tts.TTSManager) -> None:
    m.start()
    m.enqueue(request("A", 0.5, 0.8, -0.25), Q.QueueBack)
    m.enqueue(request("X", -1.0, 0.0, 1.0), Q.Interrupt)


def interrupt_with_queue(m: tts.TTSManager) -> None:
    m.start()
    m.enqueue(request("A"), Q.QueueBack)
    m.enqueue(request("B"), Q.QueueBack)
    m.enqueue(request("X"), Q.Interrupt)
    ENGINES[0].end()


def stop_clears(m: tts.TTSManager) -> None:
    m.start()
    m.enqueue(request("A"), Q.QueueBack)
    m.enqueue(request("B"), Q.QueueBack)
    m.stop()
    m.enqueue(request("C"), Q.QueueBack)
    ENGINES[0].end()


def outside_a_run(m: tts.TTSManager) -> None:
    m.enqueue(request("A"), Q.QueueBack)
    m.start()
    m.stop()
    m.enqueue(request("B"), Q.QueueBack)
    m.start()
    m.enqueue(request("C"), Q.QueueBack)


def voice_saved_and_changed(m: tts.TTSManager) -> None:
    m.start()
    LOG.append(voices_note(m))
    Configuration().set("action", "text-to-speech", "voice", "Anna")
    m.update_voice("Anna")
    m.enqueue(request("A"), Q.QueueBack)
    m.enqueue(request("B"), Q.QueueBack)
    Configuration().set("action", "text-to-speech", "voice", "Nope")
    m.update_voice("Nope")
    LOG.append(f"after-default {len(ENGINES)}")


def voices_before_start(m: tts.TTSManager) -> None:
    LOG.append(voices_note(m))
    m.prepare_engine()
    LOG.append(voices_note(m))
    m.update_voice("Anna")


def unavailable(m: tts.TTSManager) -> None:
    LOG.append("available yes" if m.speech_available() else "available no")
    LOG.append("available yes" if m.speech_available() else "available no")
    m.start()


def close_then_enqueue(m: tts.TTSManager) -> None:
    m.start()
    m.enqueue(request("A"), Q.QueueBack)
    m.close()
    m.enqueue(request("B"), Q.QueueBack)


def main() -> None:
    tts.QTextToSpeech = FakeEngine  # type: ignore[misc]
    data = {
        "queue_back": scenario("", True, queue_back),
        "queue_front": scenario("", True, queue_front),
        "interrupt_empty_queue": scenario("", True, interrupt_empty_queue),
        "interrupt_with_queue": scenario("", True, interrupt_with_queue),
        "stop_clears": scenario("", True, stop_clears),
        "outside_a_run": scenario("", True, outside_a_run),
        "voice_saved_and_changed": scenario("Bob", True, voice_saved_and_changed),
        "voices_before_start": scenario("Nope", True, voices_before_start),
        "unavailable": scenario("", False, unavailable),
        "close_then_enqueue": scenario("", True, close_then_enqueue),
    }
    target = ROOT / "test" / "golden_files" / "speech_expected.json"
    target.write_text(
        json.dumps(data, indent=1, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    print(f"wrote {target}")


if __name__ == "__main__":
    main()
