# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Fast control calls with interruptions, on the real program (13 S9; audit
2026-12-20 H4).

`window.resize`, `state` and `program.ping` in a tight loop for about 20 s,
while a second thread raises an exception into the calling thread now and then,
as the test stall watch (test/hang_trace, TestStalled) and Ctrl-C do.

Before the fix a call interrupted while it waited kept its connection with
its overlapped read still posted: the next call's read queued behind it, the
stray read took the late answer's length and the client gave up
(StoppedAnswering), and a call interrupted between its request and its answer
left that answer for the next call to read as its own. Either way the next
call was sent and ran on the program although its answer was lost. So: every
answer must be its own call's, and after an interruption inside a call the
next call on that client must not reach the program at all (its log line is
looked for at the end).
"""

from __future__ import annotations

import ctypes
import random
import threading
import time
import traceback
from typing import Any

import mcp_ctl_client as ctl  # pyright: ignore[reportMissingImports]  (tools/gremlin_mcp/)

from .harness import Program

RUN_S = 20.0
# The loop gives up past this, so a hung call fails the test instead of hanging it.
LIMIT_S = 90.0
PROBE = "h4-after-interrupt-"


class _Interrupt(BaseException):
    """Raised into the calling thread, like TestStalled."""


class _Injector:
    """Raises _Interrupt into one thread at a random moment while it is armed."""

    def __init__(self, target: int) -> None:
        self.target = target
        self.lock = threading.Lock()
        self.armed = False
        self.fired = False
        self.stop = threading.Event()
        self.rng = random.Random(20261220)
        self.thread = threading.Thread(
            target=self._run, name="h4-injector", daemon=True
        )
        self.thread.start()

    def _run(self) -> None:
        while not self.stop.is_set():
            # Most calls answer in about a millisecond: a short random wait
            # lands in the request, the wait for the answer or the read.
            self.stop.wait(self.rng.uniform(0.0, 0.004))
            with self.lock:
                if self.armed and self.rng.random() < 0.15:
                    ctypes.pythonapi.PyThreadState_SetAsyncExc(
                        ctypes.c_ulong(self.target), ctypes.py_object(_Interrupt)
                    )
                    self.armed = False
                    self.fired = True

    def arm(self) -> None:
        with self.lock:
            self.armed = True
            self.fired = False

    def disarm(self) -> bool:
        """Disarms; True when an interruption was raised (it may not have
        landed yet)."""
        with self.lock:
            self.armed = False
            return self.fired

    def close(self) -> None:
        self.stop.set()
        self.thread.join(5.0)


def _own(name: str, answer: Any) -> bool:  # noqa: ANN401
    """The answer is this call's own (not another call's left behind)."""
    if not isinstance(answer, dict):
        return False
    if name == "program.ping":
        return "api_ms" in answer and "main" in answer
    if name == "state":
        return "health" in answer and "api_ms" not in answer
    return "health" not in answer and "api_ms" not in answer


def _inside_call(error: BaseException) -> bool:
    return any(
        frame.f_code is ctl.Client.call.__code__
        for frame, _ in traceback.walk_tb(error.__traceback__)
    )


def test_fast_calls_with_interruptions_never_lose_or_swap_an_answer(
    program: Program,
) -> None:
    assert program.client is not None
    title = str(program.call("window.list")[0]["title"])
    start = int(program.call("log.mark", text="h4 load start")["mark"])
    injector = _Injector(threading.get_ident())
    calls = 0
    interrupted = 0
    probes = 0
    began = time.monotonic()
    try:
        while time.monotonic() - began < RUN_S:
            assert time.monotonic() - began < LIMIT_S, "the calls stopped answering"
            name, args = [
                ("window.resize", {"window": title, "width": 800 + calls % 40,
                                   "height": 600 + calls % 30}),
                ("state", {}),
                ("program.ping", {}),
            ][calls % 3]
            client = program.client
            assert client is not None
            client.call_timeout_s = 15.0
            try:
                injector.arm()
                answer = client.call(name, **args)
                fired = injector.disarm()
                assert _own(name, answer), f"{name} got another call's answer: {answer}"
                calls += 1
                # A raised interruption lands at the next bytecode: let it
                # land inside this try.
                deadline = time.monotonic() + 1.0
                while fired and time.monotonic() < deadline:
                    time.sleep(0.001)
            except _Interrupt as error:
                injector.disarm()
                if not _inside_call(error):
                    continue
                interrupted += 1
                # The next call on this client must not reach the program.
                probes += 1
                try:
                    client.call("log.mark", text=f"{PROBE}{probes}")
                except ctl.ClientError:
                    pass
                client.close()
                program.client = ctl.connect(endpoint=program.endpoint)
    finally:
        injector.close()
        if program.client is not None:
            program.client.call_timeout_s = ctl.DEFAULT_CALL_TIMEOUT_S
    assert calls > 100, f"only {calls} calls answered in {RUN_S:.0f} s"
    assert interrupted > 0, "no interruption landed inside a call"
    sent = program.call("log.since", after=start, contains=PROBE)["lines"]
    assert not sent, (
        f"{len(sent)} log lines of calls made after an interruption (of "
        f"{interrupted}) reached the program, e.g. {sent[:2]}"
    )
