# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Test mode: the control API calls behaviour tests drive the program with
(claude/plans/rust-port.md, RP-TESTS; spec 13).

Only when the program starts with --test-api or GREMLIN_TEST_API=1
(enable(), before any driver loads). Then nothing reaches the PC: the
joystick driver, vJoy, ViGEm and the key and mouse output are fakes that
remember what the program sent, sound, speech, OSC sends and Run Command
launches are recorded (FakeHostServices) and not performed, and gremlin.clock
is a clock only
test.step_clock moves. In normal mode none of this is installed and the
calls are not registered (control_api answers "unknown_call").

The calls, plain JSON objects in and out (nothing here depends on the
pipe's format):

- test.send_input {device, kind, id, value}: a stick input, handed to the
  joystick driver's callback as dill.dll would (spec 06 S100-S105);
  answers once the input thread has handled what it queued and any macro
  it started has played up to its first Pause or delay (or ended).
- test.read_outputs {}: vJoy devices (with their changes since the last
  test.reset, in order), Xbox pads, and keys and mouse input sent since
  the last test.reset; answers once the keys still being sent have been
  sent.
- test.step_clock {ms}: moves the fake clock; code waiting in
  clock.sleep wakes and the Run's timers (threads.thread_timer and
  main_timer, so run_scope.timer: Tempo, Double Tap, Smart Toggle, pulse
  release, vJoy keep-alive) fire when their time comes, in time order, each
  on the thread that would have run it. Macro Pauses and delays wait in
  clock.wait, so they follow it too; a step answers once each macro waits
  again or has ended.
- test.reset {}: forgets the sent keys and mouse input and puts the fake
  vJoy devices and Xbox pads back at rest.
"""

from __future__ import annotations

import ctypes
import os
import threading
import time
from collections.abc import Callable, Sequence
from typing import Any

ENV = "GREMLIN_TEST_API"
FLAG = "--test-api"

# Run timers that test.step_clock doesn't move: none since the Run's
# timers wait on the fake clock (threads.use_clock). Kept for the answer's
# real_time_kinds.
REAL_TIME_TIMERS: tuple[str, ...] = ()

# The longest a fake sleep waits in real time, so a thread nobody steps
# still ends (bounded waits, AGENTS.md); and the wait for a woken thread
# to sleep again or end, per wake.
SLEEP_LIMIT_S = 5.0
SETTLE_LIMIT_S = 2.0
STEP_LIMIT = 100_000
INPUT_WAIT_S = 5.0
# How often a clock.wait looks at its event (a macro's stop or Stop).
EVENT_POLL_S = 0.005

# The fake devices: the axes (HID usages X, Y, Z, RZ, SL0, SL1), buttons and
# hats of test/fake_hardware's "vJoy Device"; vJoy 2 on gets 8 buttons fewer.
_VJOY_AXIS_USAGES = (0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37)
_ALL_AXIS_USAGES = (0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37)
_VJOY_AXIS_MAX = 32767
_VJOY_HATS = 2
_STICK_NAME = "Test Stick"

_enabled = False
_lock = threading.Lock()


def requested(argv: Sequence[str] | None = None) -> bool:
    """The program was started in test mode (the flag or the variable)."""
    import sys

    args = sys.argv if argv is None else argv
    return FLAG in args or os.environ.get(ENV) == "1"


def enabled() -> bool:
    return _enabled


# --- the fake clock -----------------------------------------------------------


class FakeClock:
    """now / monotonic / sleep for gremlin.clock that only step() moves.

    sleep() waits until step() reaches its time (or SLEEP_LIMIT_S of real
    time pass). Timers (threads.ClockTimer, add_timer) are due at the
    clock's time when made plus their seconds. step() wakes the sleepers and
    fires the due timers in time order (ties: the order they were made),
    and waits, per wake, until that thread sleeps again or ends, and per
    timer, until its function has finished."""

    def __init__(self, start_now: float, start_monotonic: float) -> None:
        self._now0 = start_now
        self._mono0 = start_monotonic
        self._elapsed = 0.0
        self._cond = threading.Condition()
        # thread -> (wake time, which sleep)
        self._sleepers: dict[threading.Thread, tuple[float, int]] = {}
        # thread -> the event that ends its sleep early (clock.wait)
        self._sleep_events: dict[threading.Thread, threading.Event] = {}
        self._seq = 0
        self._timers: list[Any] = []  # threads.ClockTimer
        self.fired = 0  # timers the last step fired
        # Called after each wake in step() (and before the first): waits
        # for threads that aren't sleepers yet, e.g. settle_macros.
        self.settle_hook: Callable[[], object] | None = None

    def _at(self, seconds: float) -> float:
        """The clock's time `seconds` from now, to the microsecond. A sleep's
        length often comes from two monotonic readings (next tick - now);
        their float error would put the wake a hair after a step of exactly
        that length, so it would wake a step late. The caller holds _cond."""
        return round(self._elapsed + float(seconds), 6)

    def now(self) -> float:
        with self._cond:
            return self._now0 + self._elapsed

    def monotonic(self) -> float:
        with self._cond:
            return self._mono0 + self._elapsed

    def elapsed(self) -> float:
        with self._cond:
            return self._elapsed

    def sleep(self, seconds: float) -> None:
        self._sleep(seconds, None)

    def wait(self, event: threading.Event, seconds: float) -> bool:
        """clock.wait: a sleep that event ends at once (looked at every
        EVENT_POLL_S of real time, so a stop never waits for a step)."""
        self._sleep(seconds, event)
        return event.is_set()

    def _sleep(self, seconds: float, event: threading.Event | None) -> None:
        if seconds <= 0 or (event is not None and event.is_set()):
            return
        me = threading.current_thread()
        limit = time.monotonic() + SLEEP_LIMIT_S
        poll = 0.25 if event is None else EVENT_POLL_S
        with self._cond:
            self._seq += 1
            wake_at = self._at(seconds)
            self._sleepers[me] = (wake_at, self._seq)
            if event is not None:
                self._sleep_events[me] = event
            self._cond.notify_all()
            try:
                while self._elapsed < wake_at:
                    if event is not None and event.is_set():
                        break
                    left = limit - time.monotonic()
                    if left <= 0:
                        break
                    self._cond.wait(min(left, poll))
            finally:
                self._sleepers.pop(me, None)
                self._sleep_events.pop(me, None)
                self._cond.notify_all()

    def sleeping(self) -> int:
        with self._cond:
            return len(self._sleepers)

    def is_sleeping(self, thread: threading.Thread) -> bool:
        with self._cond:
            return thread in self._sleepers

    def is_waiting(self, thread: threading.Thread) -> bool:
        """Asleep and staying asleep: not in a clock.wait whose event is
        already set (that thread ends its sleep within EVENT_POLL_S and
        goes on, e.g. a macro switched off in its repeat delay)."""
        with self._cond:
            if thread not in self._sleepers:
                return False
            event = self._sleep_events.get(thread)
            return event is None or not event.is_set()

    def add_timer(self, timer: Any) -> None:  # noqa: ANN401
        """A threads.ClockTimer, due seconds from now."""
        with self._cond:
            self._seq += 1
            timer.due = self._at(timer.seconds)
            timer.order = self._seq
            self._timers = [t for t in self._timers if t.is_alive()]
            self._timers.append(timer)
            self._cond.notify_all()

    def timers(self) -> int:
        """Timers waiting for their time."""
        with self._cond:
            return sum(1 for t in self._timers if t.is_alive())

    def _settle(self, woken: list[tuple[threading.Thread, int]]) -> None:
        """Waits until each woken thread sleeps again (a new sleep) or has
        ended."""
        limit = time.monotonic() + SETTLE_LIMIT_S
        with self._cond:
            while True:
                busy = [
                    t
                    for t, seq in woken
                    if t.is_alive()
                    and (t not in self._sleepers or self._sleepers[t][1] == seq)
                ]
                left = limit - time.monotonic()
                if not busy or left <= 0:
                    break
                self._cond.wait(min(left, 0.02))

    def step(self, seconds: float) -> int:
        """Moves the clock on by seconds; returns how many sleeps ended
        (fired: how many timers ran). A timer made meanwhile that comes due
        within the step fires in it too."""
        woken_total = 0
        fired = 0
        with self._cond:
            target = self._at(max(0.0, float(seconds)))
        if self.settle_hook is not None:
            self.settle_hook()
        for _ in range(STEP_LIMIT):
            with self._cond:
                due = [
                    (at, t, seq)
                    for t, (at, seq) in self._sleepers.items()
                    if at <= target
                ]
                self._timers = [t for t in self._timers if t.is_alive()]
                times = [at for at, _, _ in due]
                times += [t.due for t in self._timers if t.due <= target]
                if not times:
                    break
                self._elapsed = max(self._elapsed, min(times))
                woken = [(t, seq) for at, t, seq in due if at <= self._elapsed]
                firing = sorted(
                    (t for t in self._timers if t.due <= self._elapsed),
                    key=lambda t: (t.due, t.order),
                )
                self._timers = [t for t in self._timers if t not in firing]
                self._cond.notify_all()
            for timer in firing:
                timer.fire(SETTLE_LIMIT_S)
                fired += 1
            woken_total += len(woken)
            self._settle(woken)
            if self.settle_hook is not None:
                self.settle_hook()
        self.fired = fired
        with self._cond:
            self._elapsed = max(self._elapsed, target)
            self._cond.notify_all()
        return woken_total


_clock: FakeClock | None = None


def settle_macros(fake: FakeClock, limit_s: float = SETTLE_LIMIT_S) -> bool:
    """Waits until every playing macro (macro.MacroManager) is in a clock
    wait or has ended, up to limit_s of real time: a macro an input or a
    step started has played its steps up to its first Pause or delay before
    the call answers. A macro whose wait was ended by a stop (released or
    switched off in its repeat delay, 05 S147) is not settled until it
    has ended, so a run waiting behind it has started and played up to its
    first wait too. False if one was still busy at the limit."""
    from gremlin.macro import MacroManager

    limit = time.monotonic() + limit_s
    while True:
        busy = [
            t
            for t in MacroManager().playing_threads()
            if t.is_alive() and not fake.is_waiting(t)
        ]
        if not busy:
            return True
        if time.monotonic() >= limit:
            return False
        time.sleep(0.002)


# Where the fake monotonic clock starts (seconds), see _install_clock.
FAKE_MONOTONIC_START = 1000.0


def _install_clock() -> FakeClock:
    from gremlin import clock

    # The monotonic clock starts at a small round number, not the PC's
    # uptime: at an uptime of days a float keeps only ~1e-10 s, so a 10 ms
    # tick measured as (now - last) came out a hair short and the mouse
    # motion loop sent 1 px where 2 px were due (the Rust app's clock is
    # exact). Every program wait is measured on this clock, so only the
    # starting number changes.
    fake = FakeClock(time.time(), FAKE_MONOTONIC_START)
    clock.now = fake.now  # type: ignore[assignment]
    clock.monotonic = fake.monotonic  # type: ignore[assignment]
    clock.sleep = fake.sleep  # type: ignore[assignment]
    clock.wait = fake.wait  # type: ignore[assignment]
    from gremlin import threads

    threads.use_clock(fake)
    fake.settle_hook = lambda: settle_macros(fake)
    return fake


# --- the fake vJoy driver -----------------------------------------------------


class _Fn:
    """One fake driver function: argtypes and restype can be set, as on a
    ctypes function (vjoy_interface.initialize() sets them)."""

    def __init__(self, name: str, fn: Callable[..., Any]) -> None:
        self.__name__ = name
        self.argtypes: Any = None
        self.restype: Any = None
        self._fn = fn

    def __call__(self, *args: Any) -> Any:  # noqa: ANN401
        return self._fn(*args)


def _set_out(ref: Any, value: int) -> None:  # noqa: ANN401
    """Writes through a ctypes.byref() argument."""
    target = getattr(ref, "_obj", ref)
    target.value = value


class FakeVJoyDriver:
    """vJoyInterface.dll with vJoy devices that remember what was set."""

    def __init__(self, vjoy_ids: Sequence[int]) -> None:
        self._lock = threading.Lock()
        self.ids = tuple(sorted(int(i) for i in vjoy_ids))
        self.owned: dict[int, bool] = {}
        self.axes: dict[int, dict[int, int]] = {}
        self.buttons: dict[int, dict[int, bool]] = {}
        self.hats: dict[int, dict[int, int]] = {}
        # Every write since the last reset, per device, in order.
        self.history: dict[int, list[dict[str, Any]]] = {i: [] for i in self.ids}
        self.reset()

    def button_count(self, vjoy_id: int) -> int:
        if vjoy_id not in self.ids:
            return 0
        return 64 - 8 * self.ids.index(vjoy_id)

    def reset(self) -> None:
        """Every control at rest (axes centred, buttons up, hats centred)."""
        with self._lock:
            for vid in self.ids:
                self._rest(vid)
                self.history[vid] = []

    def _rest(self, vid: int) -> None:
        self.axes[vid] = {u: (_VJOY_AXIS_MAX + 1) // 2 for u in _VJOY_AXIS_USAGES}
        self.buttons[vid] = {}
        self.hats[vid] = {h: -1 for h in range(1, _VJOY_HATS + 1)}

    def functions(self) -> dict[str, Callable[..., Any]]:
        ids = self.ids
        me = os.getpid()

        def status(vid: int) -> int:
            if vid not in ids:
                return 3  # Missing
            return 0 if self.owned.get(vid) else 1  # Owned / Free

        def acquire(vid: int) -> bool:
            if vid not in ids:
                return False
            self.owned[vid] = True
            return True

        def relinquish(vid: int) -> None:
            self.owned[vid] = False

        def reset_vjd(vid: int) -> bool:
            if vid not in ids:
                return False
            with self._lock:
                self._rest(vid)
            return True

        def set_axis(value: int, vid: int, usage: int) -> bool:
            if not self.owned.get(vid) or usage not in _VJOY_AXIS_USAGES:
                return False
            with self._lock:
                self.axes[vid][int(usage)] = int(value)
                self.history[vid].append(
                    {
                        "kind": "axis",
                        "id": _ALL_AXIS_USAGES.index(usage) + 1,
                        "value": _axis_unit(int(value)),
                    }
                )
            return True

        def set_button(pressed: bool, vid: int, button: int) -> bool:
            if not self.owned.get(vid) or not 1 <= button <= self.button_count(vid):
                return False
            with self._lock:
                self.buttons[vid][int(button)] = bool(pressed)
                self.history[vid].append(
                    {"kind": "button", "id": int(button), "value": bool(pressed)}
                )
            return True

        def set_hat(value: int, vid: int, hat: int) -> bool:
            if not self.owned.get(vid) or not 1 <= hat <= _VJOY_HATS:
                return False
            with self._lock:
                self.hats[vid][int(hat)] = int(value)
                self.history[vid].append(
                    {"kind": "hat", "id": int(hat), "value": _hat_xy(int(value))}
                )
            return True

        def axis_min(vid: int, usage: int, ref: Any) -> bool:  # noqa: ANN401
            _set_out(ref, 0)
            return True

        def axis_max(vid: int, usage: int, ref: Any) -> bool:  # noqa: ANN401
            _set_out(ref, _VJOY_AXIS_MAX)
            return True

        return {
            "GetvJoyVersion": lambda: 0x220,
            "vJoyEnabled": lambda: True,
            "GetvJoyProductString": lambda: "vJoy (test mode)",
            "GetvJoyManufacturerString": lambda: "Gremlin-Platforms",
            "GetvJoySerialNumberString": lambda: "test",
            "GetVJDButtonNumber": self.button_count,
            "GetVJDDiscPovNumber": lambda vid: 0,
            "GetVJDContPovNumber": lambda vid: _VJOY_HATS if vid in ids else 0,
            "GetVJDAxisExist": lambda vid, usage: int(
                vid in ids and usage in _VJOY_AXIS_USAGES
            ),
            "GetVJDAxisMax": axis_max,
            "GetVJDAxisMin": axis_min,
            "GetOwnerPid": lambda vid: me if self.owned.get(vid) else 0,
            "AcquireVJD": acquire,
            "RelinquishVJD": relinquish,
            "UpdateVJD": lambda vid, data: vid in ids,
            "GetVJDStatus": status,
            "ResetVJD": reset_vjd,
            "ResetAll": lambda: [reset_vjd(v) for v in ids] and None,
            "ResetButtons": lambda vid: True,
            "ResetPovs": lambda vid: True,
            "SetAxis": set_axis,
            "SetBtn": set_button,
            "SetDiscPov": lambda value, vid, hat: False,
            "SetContPov": set_hat,
        }

    def dll(self) -> Any:  # noqa: ANN401
        """An object shaped like the loaded DLL."""
        holder = type("FakeVJoyDll", (), {})()
        for name, fn in self.functions().items():
            setattr(holder, name, _Fn(name, fn))
        return holder

    def read(self) -> dict[str, Any]:
        with self._lock:
            out: dict[str, Any] = {}
            for vid in self.ids:
                axes = {}
                for usage, raw in sorted(self.axes[vid].items()):
                    number = _ALL_AXIS_USAGES.index(usage) + 1
                    axes[str(number)] = _axis_unit(raw)
                out[str(vid)] = {
                    "owned": bool(self.owned.get(vid)),
                    "axes": axes,
                    "buttons": sorted(b for b, on in self.buttons[vid].items() if on),
                    "hats": {
                        str(h): _hat_xy(v) for h, v in sorted(self.hats[vid].items())
                    },
                    # Every write since the last test.reset, in order (S34).
                    "changes": [dict(c) for c in self.history[vid]],
                }
            return out


def _axis_unit(raw: int) -> float:
    """A vJoy axis value as -1..1."""
    half = _VJOY_AXIS_MAX / 2
    return round((raw - half) / half, 4)


_HAT_XY = {
    -1: (0, 0),
    0: (0, 1),
    4500: (1, 1),
    9000: (1, 0),
    13500: (1, -1),
    18000: (0, -1),
    22500: (-1, -1),
    27000: (-1, 0),
    31500: (-1, 1),
}
_XY_HAT = {xy: raw for raw, xy in _HAT_XY.items()}


def _hat_xy(raw: int) -> list[int]:
    return list(_HAT_XY.get(int(raw), (0, 0)))


def _install_vjoy(driver: FakeVJoyDriver) -> None:
    """vJoyInterface's functions become the fake's; the real DLL never
    loads (when vjoy_interface isn't imported yet, its load gets the fake)."""
    import sys

    if "vjoy.vjoy_interface" not in sys.modules:
        original = ctypes.cdll.LoadLibrary

        def load(name: Any, *args: Any, **kwargs: Any) -> Any:  # noqa: ANN401
            if os.path.basename(os.fspath(name)).lower() == "vjoyinterface.dll":
                return driver.dll()
            return original(name, *args, **kwargs)

        ctypes.cdll.LoadLibrary = load  # type: ignore[method-assign]
        try:
            import vjoy.vjoy_interface  # noqa: F401
        finally:
            ctypes.cdll.LoadLibrary = original  # type: ignore[method-assign]
    from vjoy.vjoy_interface import VJoyInterface

    dll = driver.dll()
    for name in VJoyInterface.api_functions:
        setattr(VJoyInterface, name, getattr(dll, name))
    VJoyInterface.vjoy_dll = dll
    VJoyInterface.vjoy_dll_loaded = True
    vjoy_module = sys.modules.get("vjoy.vjoy")
    if vjoy_module is not None:
        vjoy_module.VJoy._driver_verified = False


# --- the fake ViGEm client ----------------------------------------------------


# The program's ViGEm success code (vigem.xbox.VIGEM_OK); 0 is not success.
_VIGEM_OK = 0x20000000


class FakeViGEm:
    """ViGEmClient.dll: the bus is there, pads plug in, reports are kept."""

    def __init__(self) -> None:
        self._lock = threading.Lock()
        self._next = 0x100
        self.slots: dict[int, int] = {}  # target handle -> pad slot (1-based)
        self.reports: dict[int, dict[str, int]] = {}  # slot -> last report

    def reset(self) -> None:
        with self._lock:
            for slot in self.reports:
                self.reports[slot] = _empty_report()

    def dll(self) -> Any:  # noqa: ANN401
        def alloc_target() -> int:
            with self._lock:
                self._next += 1
                return self._next

        def add(bus: int, target: int) -> int:
            with self._lock:
                taken = set(self.slots.values())
                slot = next(n for n in range(1, len(taken) + 2) if n not in taken)
                self.slots[int(target)] = slot
                self.reports[slot] = _empty_report()
            return _VIGEM_OK

        def remove(bus: int, target: int) -> int:
            with self._lock:
                slot = self.slots.pop(int(target), None)
                if slot is not None:
                    self.reports.pop(slot, None)
            return _VIGEM_OK

        def update(bus: int, target: int, report: Any) -> int:  # noqa: ANN401
            with self._lock:
                slot = self.slots.get(int(target))
                if slot is not None:
                    self.reports[slot] = {
                        name: int(getattr(report, name))
                        for name, _ in report._fields_
                    }
            return _VIGEM_OK

        def user_index(bus: int, target: int, ref: Any) -> int:  # noqa: ANN401
            slot = self.slots.get(int(target))
            if slot is None:
                return 0xE0000001
            _set_out(ref, slot - 1)
            return _VIGEM_OK

        functions: dict[str, Callable[..., Any]] = {
            "vigem_alloc": lambda: 1,
            "vigem_free": lambda bus: None,
            "vigem_connect": lambda bus: _VIGEM_OK,
            "vigem_disconnect": lambda bus: None,
            "vigem_target_x360_alloc": alloc_target,
            "vigem_target_free": lambda target: None,
            "vigem_target_add": add,
            "vigem_target_remove": remove,
            "vigem_target_x360_update": update,
            "vigem_target_is_attached": lambda target: int(target) in self.slots,
            "vigem_target_get_index": lambda target: self.slots.get(int(target), 0),
            "vigem_target_x360_get_user_index": user_index,
            "vigem_target_set_vid": lambda target, vid: None,
            "vigem_target_set_pid": lambda target, pid: None,
        }
        holder = type("FakeViGEmDll", (), {})()
        for name, fn in functions.items():
            setattr(holder, name, _Fn(name, fn))
        return holder

    def read(self) -> dict[str, Any]:
        with self._lock:
            out = {}
            for slot, report in sorted(self.reports.items()):
                out[str(slot)] = dict(report)
            return out


def _empty_report() -> dict[str, int]:
    return {
        "wButtons": 0,
        "bLeftTrigger": 0,
        "bRightTrigger": 0,
        "sThumbLX": 0,
        "sThumbLY": 0,
        "sThumbRX": 0,
        "sThumbRY": 0,
    }


def _install_vigem(fake: FakeViGEm) -> None:
    from vigem import vigem_client

    vigem_client._dll = fake.dll()  # noqa: SLF001
    vigem_client._load_attempted = True  # noqa: SLF001
    vigem_client._load_error = ""  # noqa: SLF001


# --- keys and mouse output ----------------------------------------------------


class SentInput:
    """Keys and mouse input the program sent, in order."""

    def __init__(self) -> None:
        self._lock = threading.Lock()
        self.keys: list[dict[str, Any]] = []
        self.mouse: list[dict[str, Any]] = []

    def reset(self) -> None:
        with self._lock:
            self.keys.clear()
            self.mouse.clear()

    def key(self, scan_code: int, extended: bool, pressed: bool) -> None:
        with self._lock:
            self.keys.append(
                {"scan_code": int(scan_code), "extended": extended, "pressed": pressed}
            )

    def mouse_input(self, entry: dict[str, Any]) -> None:
        with self._lock:
            self.mouse.append(entry)

    def read(self) -> dict[str, list]:
        with self._lock:
            return {"keyboard": list(self.keys), "mouse": list(self.mouse)}


_MOUSE_FLAGS = (
    (0x0001, "move"),
    (0x0002, "left_down"),
    (0x0004, "left_up"),
    (0x0008, "right_down"),
    (0x0010, "right_up"),
    (0x0020, "middle_down"),
    (0x0040, "middle_up"),
    (0x0080, "x_down"),
    (0x0100, "x_up"),
    (0x0800, "wheel"),
)


def _install_input(sent: SentInput) -> None:
    """keybd_event and SendInput stay in the process: a key is remembered
    and handed to the program's keyboard callbacks, as the hook would; mouse
    input is remembered. The PC's keyboard and mouse aren't hooked."""
    import win32api
    import win32con

    from gremlin import sendinput, windows_event_hook

    windows_event_hook.enabled = False

    def keybd_event(
        virtual_code: int, scan_code: int, flags: int, extra: int = 0
    ) -> None:
        pressed = not flags & win32con.KEYEVENTF_KEYUP
        extended = bool(flags & win32con.KEYEVENTF_EXTENDEDKEY)
        sent.key(scan_code, extended, bool(pressed))
        event = windows_event_hook.KeyEvent(
            scan_code & 0xFF, extended, bool(pressed), True
        )
        for callback in list(windows_event_hook.g_keyboard_callbacks):
            callback(event)

    def send_input(*inputs: Any) -> int:  # noqa: ANN401
        for item in inputs:
            mi = item.union.mi
            flags = int(mi.dwFlags)
            events = [name for bit, name in _MOUSE_FLAGS if flags & bit]
            data = ctypes.c_int32(int(mi.mouseData) & 0xFFFFFFFF).value
            sent.mouse_input(
                {
                    "events": events,
                    "dx": int(mi.dx),
                    "dy": int(mi.dy),
                    "data": data,
                }
            )
        return len(inputs)

    win32api.keybd_event = keybd_event
    sendinput._send_input = send_input  # noqa: SLF001


# --- the fake joystick driver -------------------------------------------------


def _guid(seed: int, virtual: bool) -> Any:  # noqa: ANN401
    import dill

    return dill._GUID(  # noqa: SLF001
        Data1=0x7E570000 + seed,
        Data2=seed,
        Data3=0x7E57,
        Data4=(0x7E, 0x57, 1 if virtual else 0, 0, 0, 0, 0, seed & 0xFF),
    )


def _summary(
    name: str, guid: Any, virtual: bool, joystick_id: int, buttons: int  # noqa: ANN401
) -> Any:  # noqa: ANN401
    import dill

    axis_map = (dill._AxisMap * 8)()  # noqa: SLF001
    layout = (
        [(i, i) for i in range(1, 9)]  # vJoy: X, Y, Z, RX, RY, RZ, SL0, SL1
        if virtual
        else [(1, 1), (2, 2), (3, 3), (4, 6), (5, 7), (6, 8), (7, 0), (8, 0)]
    )
    for i, (linear, axis) in enumerate(layout):
        axis_map[i] = dill._AxisMap(linear_index=linear, axis_index=axis)  # noqa: SLF001
    return dill._DeviceSummary(  # noqa: SLF001
        device_guid=guid,
        vendor_id=0x1234 if virtual else 0x7E57,
        product_id=0xBEAD if virtual else 0x0001,
        joystick_id=joystick_id,
        name=name.encode("utf-8"),
        axis_count=8 if virtual else 6,
        button_count=buttons,
        hat_count=2,
        axis_map=axis_map,
    )


class FakeDill:
    """dill.dll with one stick ("Test Stick") and the fake vJoy devices: no
    DirectInput, no thread. The input callback is what test.send_input
    calls."""

    def __init__(self, vjoy: FakeVJoyDriver) -> None:
        self.devices = [_summary(_STICK_NAME, _guid(1, False), False, 0, 64)]
        for n, vid in enumerate(vjoy.ids):
            self.devices.append(
                _summary("vJoy Device", _guid(0x100 + vid, True), True, 1 + n,
                         vjoy.button_count(vid))
            )
        self.input_event_callback: Callable | None = None
        self.device_change_callback: Callable | None = None

    def init(self) -> None:
        pass

    def plug(
        self, name: str, seed: int, axes: int, buttons: int, hats: int
    ) -> Any:  # noqa: ANN401
        """test.plug (13 S47): a stick of `axes` (DirectInput axes 1..axes),
        `buttons` and `hats` joins the list; the driver's "connected" event
        goes to the program's callback. Its GUID."""
        import dill

        guid = _guid(seed, False)
        device = _summary(name, guid, False, len(self.devices), buttons)
        for i in range(8):
            linear = i + 1
            device.axis_map[i] = dill._AxisMap(  # noqa: SLF001
                linear_index=linear, axis_index=linear if linear <= axes else 0
            )
        device.axis_count = axes
        device.hat_count = hats
        self.devices.append(device)
        self._changed(device, 1)
        return guid

    def unplug(self, guid: Any) -> bool:  # noqa: ANN401
        """test.unplug (13 S47): the device leaves the list and its
        "disconnected" event goes to the callback; False when not listed."""
        key = _raw_guid(guid)
        for i, device in enumerate(self.devices):
            if bytes(device.device_guid) == key:
                del self.devices[i]
                self._changed(device, 2)
                return True
        return False

    def _changed(self, device: Any, action: int) -> None:  # noqa: ANN401
        if self.device_change_callback is not None:
            self.device_change_callback(device, action)

    def set_input_event_callback(self, callback: Callable) -> None:
        self.input_event_callback = callback

    def set_device_change_callback(self, callback: Callable) -> None:
        self.device_change_callback = callback

    def get_device_count(self) -> int:
        return len(self.devices)

    def get_device_information_by_index(self, index: int) -> Any:  # noqa: ANN401
        import dill

        if 0 <= index < len(self.devices):
            return self.devices[index]
        return dill._DeviceSummary()  # noqa: SLF001

    def get_device_information_by_guid(self, guid: Any) -> Any:  # noqa: ANN401
        import dill

        for device in self.devices:
            if bytes(device.device_guid) == bytes(guid):
                return device
        return dill._DeviceSummary()  # noqa: SLF001

    def device_exists(self, guid: Any) -> bool:  # noqa: ANN401
        return any(bytes(d.device_guid) == bytes(guid) for d in self.devices)

    def get_axis(self, guid: Any, index: int) -> int:  # noqa: ANN401
        return 0

    def get_button(self, guid: Any, index: int) -> bool:  # noqa: ANN401
        return False

    def get_hat(self, guid: Any, index: int) -> int:  # noqa: ANN401
        return -1


def _install_dill(vjoy: FakeVJoyDriver) -> None:
    """The fake joystick driver, unless one is in place already (the test
    harness's)."""
    import dill

    if dill.DILL.__dict__.get("_dll_handle") is not None:
        return
    dill.DILL._dll = FakeDill(vjoy)  # type: ignore[assignment]  # noqa: SLF001
    dill.DILL._dill_initialized = False  # noqa: SLF001


# --- sound, speech, OSC and commands -----------------------------------------


class FakeHostServices:
    """Sound, speech, OSC sends and Run Command launches, recorded and never
    performed (13 S32, D-13-TEST-MODE-RECORDS). Installed at the owners'
    seams: audio_player, tts, osc_output and the Run Command plugin; what
    each owner does before it (sound and speech dropped with no Run on)
    still happens. No control call reads these; tests read the lists."""

    def __init__(self) -> None:
        self.sounds: list[tuple[str, int]] = []
        self.speech: list[tuple[Any, Any]] = []
        self.osc: list[tuple[str, int, str, list]] = []
        self.commands: list[tuple[str, list[str]]] = []

    def reset(self) -> None:
        self.sounds.clear()
        self.speech.clear()
        self.osc.clear()
        self.commands.clear()

    def play(self, file_name: str, volume: int) -> None:
        self.sounds.append((file_name, volume))

    def speak(self, request: Any, mode: Any) -> None:  # noqa: ANN401
        self.speech.append((request, mode))

    def osc_client(self, host: str, port: int) -> Any:  # noqa: ANN401
        services = self

        class _Client:
            def send_message(self, address: str, args: Any) -> None:  # noqa: ANN401
                services.osc.append((host, port, address, list(args)))

        return _Client()

    def launch(self, executable: str, arguments: list[str]) -> bool:
        self.commands.append((executable, list(arguments)))
        return True


def _install_host_services(fake: FakeHostServices) -> None:
    from action_plugins import run_command
    from gremlin import audio_player, osc_output, tts

    audio_player.set_recorder(fake.play)
    tts.set_recorder(fake.speak)
    osc_output.set_client_factory(fake.osc_client)
    run_command.set_launcher(fake.launch)


# --- test mode ----------------------------------------------------------------


_vjoy: FakeVJoyDriver | None = None
_vigem: FakeViGEm | None = None
_sent: SentInput | None = None
_host: FakeHostServices | None = None


def enable(vjoy_ids: Sequence[int] = (1,)) -> None:
    """Test mode from now on (once; again does nothing): the fakes and the
    fake clock go in. Called at the start, before any driver loads."""
    global _enabled, _vjoy, _vigem, _sent, _clock, _host
    with _lock:
        if _enabled:
            return
        _vjoy = FakeVJoyDriver(vjoy_ids)
        _vigem = FakeViGEm()
        _sent = SentInput()
        _install_dill(_vjoy)
        _install_vjoy(_vjoy)
        _install_vigem(_vigem)
        _install_input(_sent)
        _host = FakeHostServices()
        _install_host_services(_host)
        _clock = _install_clock()
        _enabled = True
    import logging

    logging.getLogger("system").warning(
        "Test mode: fake joystick driver, vJoy, ViGEm, key and mouse output, "
        "sound, speech, OSC and command recorders, and clock (test.* control calls)"
    )


# --- the calls ----------------------------------------------------------------


def _norm(text: str) -> str:
    return "".join(c for c in str(text) if c.isalnum()).upper()


def _find_device(name_or_id: str) -> Any:  # noqa: ANN401
    """The dill GUID of the device with this id or shown name (a twin is
    "<name> (2)"), from the program's device list, else the driver's."""
    from gremlin.control_api import CallError

    wanted = _norm(name_or_id)
    try:
        from gremlin import device_initialization

        for dev in device_initialization.physical_devices():
            guid = dev.device_guid
            if dev.name == name_or_id or _norm(str(guid)) == wanted:
                return guid
    except Exception:
        pass
    import dill

    for index in range(dill.DILL.get_device_count()):
        info = dill.DILL.get_device_information_by_index(index)
        if info.name == name_or_id or _norm(str(info.device_guid)) == wanted:
            return info.device_guid
    raise CallError(f"No device '{name_or_id}' (devices lists them).", "not_found")


def _raw_value(kind: str, value: Any) -> tuple[int, int]:  # noqa: ANN401
    """(dill input type, raw value) for test.send_input's value."""
    from gremlin.control_api import CallError

    if kind == "axis":
        if isinstance(value, bool) or not isinstance(value, (int, float)):
            raise CallError("test.send_input: an axis value is a number.", "bad_args")
        v = max(-1.0, min(1.0, float(value)))
        raw = round(v * 32767) if v >= 0 else round(v * 32768)
        return 1, int(raw)
    if kind == "button":
        if not isinstance(value, (bool, int)) or isinstance(value, float):
            raise CallError(
                "test.send_input: a button value is true or false.", "bad_args"
            )
        return 2, 1 if value else 0
    if (
        not isinstance(value, list)
        or len(value) != 2
        or any(isinstance(v, bool) or v not in (-1, 0, 1) for v in value)
    ):
        raise CallError(
            "test.send_input: a hat value is [x, y], each -1, 0 or 1.", "bad_args"
        )
    return 3, _XY_HAT[(int(value[0]), int(value[1]))]


# Inputs sent that are not at rest: (guid bytes, type, index) -> guid.
# test.reset puts them back through the same callback path (13 S36).
_moved: dict[tuple[bytes, int, int], Any] = {}
_REST = {1: 0, 2: 0, 3: -1}  # axis 0, button up, hat centred


def _deliver(guid: Any, input_type: int, index: int, raw: int) -> bool:  # noqa: ANN401
    """One input through the driver's callback, then the input thread;
    False if the input thread didn't answer in time."""
    import dill
    from gremlin import input_thread
    from gremlin.control_api import CallError, time_left

    callback = dill.DILL.input_event_callback_fn
    if callback is None:
        raise CallError("The joystick driver has no listener yet.", "not_ready")
    data = dill._JoystickInputData(  # noqa: SLF001
        device_guid=guid.ctypes if hasattr(guid, "ctypes") else guid,
        input_type=input_type,
        input_index=index,
        value=raw,
    )
    key = (bytes(data.device_guid), input_type, index)
    if raw == _REST[input_type]:
        _moved.pop(key, None)
    else:
        _moved[key] = guid
    callback(data)
    # The input thread handles what the driver's callback queued before
    # this (one queue, in order).
    handled = True
    if input_thread.is_running() and not input_thread.is_input_thread():
        try:
            input_thread.call_wait(lambda: None, timeout=min(INPUT_WAIT_S, time_left()))
        except TimeoutError:
            handled = False
    return handled


def _send_input(args: dict) -> dict:
    guid = _find_device(args["device"])
    input_type, raw = _raw_value(args["kind"], args["value"])
    handled = _deliver(guid, input_type, int(args["id"]), raw)
    # A macro the input started has played up to its first wait (or
    # ended) before the answer; settled: False if one was still busy.
    settled = handled and _clock is not None and settle_macros(_clock)
    return {"device": str(guid), "raw": raw, "handled": handled, "settled": settled}


def _read_outputs(_args: dict) -> dict:
    assert _vjoy is not None and _vigem is not None and _sent is not None
    # Keys an input sent go out on the keyboard sender thread, after
    # test.send_input answered: wait for them (bounded) before reading.
    _settle_keys()
    sent = _sent.read()
    return {
        "vjoy": _vjoy.read(),
        "xbox": _vigem.read(),
        "keyboard": sent["keyboard"],
        "mouse": sent["mouse"],
    }


def _step_clock(args: dict) -> dict:
    assert _clock is not None
    woken = _clock.step(int(args["ms"]) / 1000.0)
    return {
        "elapsed_ms": round(_clock.elapsed() * 1000),
        "woken": woken,
        "sleeping": _clock.sleeping(),
        "fired": _clock.fired,
        "timers": _clock.timers(),
        "real_time_timers": [],
        "real_time_kinds": list(REAL_TIME_TIMERS),
    }


def _keys_pending() -> bool:
    from gremlin import keyboard

    with keyboard._sender_cond:  # noqa: SLF001
        return bool(keyboard._sender_queue) or keyboard._sender_busy > 0  # noqa: SLF001


def _settle_keys() -> None:
    """Waits (real time, bounded) until every key the program sent has been
    sent, heard by the fake keyboard hook and handled on the input thread,
    including keys that handling sent in turn."""
    from gremlin import input_thread

    limit = time.monotonic() + SETTLE_LIMIT_S
    for _ in range(8):
        while _keys_pending() and time.monotonic() < limit:
            time.sleep(0.002)
        if input_thread.is_running() and not input_thread.is_input_thread():
            try:
                input_thread.call_wait(lambda: None, timeout=INPUT_WAIT_S)
            except TimeoutError:
                return
        if not _keys_pending() or time.monotonic() >= limit:
            return


def _reset(_args: dict) -> dict:
    assert _vjoy is not None and _vigem is not None and _sent is not None
    # The sticks' inputs at rest, through the driver callback as
    # test.send_input does (the program's input state follows); first, so
    # what that writes is cleared with the rest.
    for (_, input_type, index), guid in sorted(
        _moved.items(), key=lambda kv: kv[0][1:]
    ):
        _deliver(guid, input_type, index, _REST[input_type])
    # Keys those rests let go of come back as keyboard input and may write
    # in turn: that is part of what they wrote, so it lands first.
    _settle_keys()
    _sent.reset()
    _vjoy.reset()
    _vigem.reset()
    return {"reset": True}


def register_calls() -> None:
    """The test.* calls join the control API (test mode only)."""
    if not _enabled:
        return
    from gremlin.control_api import Arg, register

    register(
        "test.send_input",
        _send_input,
        summary="Test mode: a stick input {device, kind, id, value}, as the "
        "joystick driver reports it.",
        args={
            "device": Arg("str", required=True, help="The device's id or shown name."),
            "kind": Arg(
                "str", required=True, help="axis, button or hat.",
                choices=("axis", "button", "hat"),
            ),
            "id": Arg("int", required=True, help="The input's number.", min=1, max=255),
            "value": Arg(
                "any", required=True,
                help="axis: -1 to 1; button: true or false; hat: [x, y] (-1, 0, 1).",
            ),
        },
    )
    register(
        "test.read_outputs",
        _read_outputs,
        summary="Test mode: vJoy, Xbox pads, keys and mouse input sent.",
    )
    register(
        "test.step_clock",
        _step_clock,
        timeout_s=30.0,
        summary="Test mode: moves the program's clock on {ms}.",
        args={
            "ms": Arg("int", required=True, help="Milliseconds.", min=0, max=3_600_000)
        },
    )
    register(
        "test.reset",
        _reset,
        summary="Test mode: forgets sent keys and mouse input; fake devices at rest.",
    )
    register(
        "test.clipboard",
        _clipboard,
        main_thread=True,
        summary="Test mode: reads the program's clipboard, or sets it {text?}; "
        "off-screen window system only.",
        args={"text": Arg("str", allow_empty=True, help="The text to put on it.")},
    )
    register(
        "test.plug",
        _plug,
        summary="Test mode: plugs in a fake stick {name, axes, buttons, hats}.",
        args={
            "name": Arg("str", required=True, help="Its shown name."),
            "axes": Arg("int", required=True, help="Axes, 0-8.", min=0, max=8),
            "buttons": Arg(
                "int", required=True, help="Buttons, 0-128.", min=0, max=128
            ),
            "hats": Arg("int", required=True, help="Hats, 0-4.", min=0, max=4),
        },
    )
    register(
        "test.unplug",
        _unplug,
        summary="Test mode: unplugs a device {device} (the Test Stick too).",
        args={
            "device": Arg("str", required=True, help="The device's id or shown name.")
        },
    )
    register(
        "test.set_driver",
        _set_driver,
        summary="Test mode: a driver's state as the driver checks read it "
        "{driver, state}.",
        args={
            "driver": Arg("str", required=True, help="hidhide, vjoy or vigem.",
                          choices=("hidhide", "vjoy", "vigem")),
            "state": Arg("str", required=True, help="installed, missing or old.",
                         choices=("installed", "missing", "old")),
        },
    )  # fmt: skip
    register(
        "test.answer_dialog",
        _answer_dialog,
        summary="Test mode: the answer for the next file, folder or print dialog "
        "{path | cancel}.",
        args={
            "path": Arg("str", help="The full path the dialog answers."),
            "cancel": Arg("bool", help="true: the dialog is cancelled."),
        },
    )
    register(
        "test.fire_timers",
        _fire_timers,
        main_thread=True,
        summary="Test mode: the window's running QML Timers fire now {window, timer?}.",
        args={
            "window": Arg("str", required=True, help="The window's shown title."),
            "timer": Arg("str", help="Only the Timer with this objectName."),
        },
    )
    register(
        "test.read_tray",
        _read_tray,
        main_thread=True,
        summary="Test mode: the tray icon's state: shown, tool tip, menu.",
    )
    _install_dialog_watch()


def _install_dialog_watch() -> None:
    """Each QML file or folder dialog takes the queued answer (13 S48)."""
    from gremlin import rust_ui, threads

    def install() -> None:
        try:
            rust_ui.load().dialog_watch_install()
        except Exception:  # noqa: BLE001 - logged: the dialogs then stay unanswered
            import logging

            logging.getLogger("system").exception("Test mode: no dialog answers")

    if threading.current_thread() is threading.main_thread():
        install()
    else:
        threads.main_call(install)


# --- the test rig, dialogs, timers and tray (13 S46-S49) ----------------------


_next_seed = 2  # the Test Stick is seed 1 (as the Rust test mode)
LIST_WAIT_S = 5.0


def _raw_guid(guid: Any) -> bytes:  # noqa: ANN401
    """A GUID's bytes, from dill's ctypes struct or its GUID wrapper."""
    raw: Any = getattr(guid, "ctypes", guid)
    return bytes(raw)


def _listed(guid: Any) -> bool:  # noqa: ANN401
    from gremlin import device_initialization

    key = _raw_guid(guid)
    return any(
        _raw_guid(d.device_guid) == key
        for d in device_initialization.joystick_devices()
    )


def _wait_listed(guid: Any, present: bool) -> bool:  # noqa: ANN401
    """Until the program's device list (after its hot-plug update) has or
    hasn't the device; bounded by LIST_WAIT_S of real time."""
    pause = threading.Event()
    deadline = time.monotonic() + LIST_WAIT_S
    while True:
        try:
            if _listed(guid) == present:
                return True
        except Exception:  # noqa: BLE001 - the list is being rebuilt: look again
            pass
        if time.monotonic() >= deadline:
            return False
        pause.wait(0.02)


def _fake_dill() -> FakeDill:
    import dill

    fake = dill.DILL._dll  # noqa: SLF001
    if not isinstance(fake, FakeDill):
        from gremlin.control_api import CallError

        raise CallError("The fake joystick driver isn't in place.", "not_ready")
    return fake


def _device_id(guid: Any) -> str:  # noqa: ANN401
    import dill  # noqa: I001

    from gremlin import control_api

    raw = getattr(guid, "ctypes", guid)
    return control_api._device_id(str(dill.GUID(raw)))  # noqa: SLF001


def _plug(args: dict) -> dict:
    """test.plug {name, axes, buttons, hats}: answers once the program lists
    the stick ("listed" false if that wait ran out)."""
    global _next_seed
    with _lock:
        seed = _next_seed
        _next_seed += 1
    guid = _fake_dill().plug(
        str(args["name"]), seed, int(args["axes"]), int(args["buttons"]),
        int(args["hats"]),
    )  # fmt: skip
    return {"device": _device_id(guid), "listed": _wait_listed(guid, True)}


def _unplug(args: dict) -> dict:
    """test.unplug {device}: answers once the program no longer lists it."""
    guid = _find_device(str(args["device"]))
    fake = _fake_dill()
    if not fake.unplug(guid):
        from gremlin.control_api import CallError

        raise CallError(
            f"No device '{args['device']}' (devices lists them).", "not_found"
        )
    return {"device": _device_id(guid), "listed": not _wait_listed(guid, False)}


_DRIVER_KEYS = {"hidhide": "hidhide", "vjoy": "vjoy", "vigem": "vigembus"}


def _set_driver(args: dict) -> dict:
    """test.set_driver {driver, state}: the driver checks (Python's and the
    Rust ones) read this state instead of the PC's registry."""
    from gremlin import drivers, rust_ui

    name, state = str(args["driver"]), str(args["state"])
    key = _DRIVER_KEYS[name]
    drivers.set_test_state(key, state)
    rust_ui.load().driver_set_test_state(key, state)
    return {"driver": name, "state": state}


def _answer_dialog(args: dict) -> dict:
    """test.answer_dialog {path | cancel}: the next file, folder or print
    dialog takes this answer."""
    from pathlib import Path

    from gremlin import rust_ui
    from gremlin.control_api import CallError

    path, cancel = args.get("path"), bool(args.get("cancel"))
    if (path is None) == (not cancel):
        raise CallError("test.answer_dialog takes path or cancel: true.", "bad_args")
    if path is not None and not Path(str(path)).is_absolute():
        raise CallError("Give the full path.", "bad_args")
    rust_ui.load().dialog_answer_push(None if cancel else str(path))
    return {"answer": "cancel" if cancel else str(path)}


def take_dialog_answer(kind: str) -> str | None:
    """A dialog's test-mode answer (the print dialog's hook): a path, or None
    to cancel (logged when none was queued)."""
    from gremlin import rust_ui

    return rust_ui.load().dialog_answer_next(kind)


def _fire_timers(args: dict) -> dict:
    from gremlin.ui import rust_install

    return rust_install.window_tool_call("test.fire_timers", args)


def _read_tray(_args: dict) -> dict:
    """test.read_tray: the tray the test-mode program made without its
    Windows icon (13 S46); nothing shown when there is none."""
    import json

    from PySide6 import QtCore

    from gremlin import rust_ui

    tray = getattr(QtCore.QCoreApplication.instance(), "tray_icon", None)
    if tray is None:
        return {"shown": False, "trayed": False, "tooltip": "", "menu": []}
    from gremlin.ui import rust_install

    return json.loads(
        rust_ui.load().system_tray_read(rust_install._address(tray))  # noqa: SLF001
    )


def _clipboard(args: dict) -> dict:
    """test.clipboard (13 S45): the off-screen window system's own clipboard,
    inside the program; refused on any other (the PC's clipboard is never
    touched). The rule and the Qt step are shared with the Rust program
    (window_plumbing/tools.rs, ui_shim/src/window_tools.cpp)."""
    from gremlin.ui import rust_install

    return rust_install.window_tool_call("test.clipboard", args)
