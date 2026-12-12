"""FakeVJoy hands out one device object per id, even to two threads at once."""

from __future__ import annotations

import pathlib
import sys
import threading

import pytest

sys.path.insert(0, str(pathlib.Path(__file__).parent))
import _harness  # noqa: E402


def test_two_threads_asking_for_one_id_get_one_device(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    FakeVJoy = _harness.FakeVJoy
    monkeypatch.setattr(FakeVJoy, "vjoy_devices", {})
    monkeypatch.setattr(FakeVJoy, "opened", {})
    # Both threads meet inside the device constructor: with check-then-set
    # and no lock both get that far and each builds its own device. With the
    # lock the second waits outside, the barrier times out and breaks, and
    # the first carries on.
    meet = threading.Barrier(2, timeout=0.5)
    real = _harness.FakeVJoyDevice

    class Slow(real):  # type: ignore[valid-type, misc]
        def __init__(self, vjoy_id: int) -> None:
            try:
                meet.wait()
            except threading.BrokenBarrierError:
                pass
            super().__init__(vjoy_id)

    monkeypatch.setattr(_harness, "FakeVJoyDevice", Slow)
    got: list[object] = []

    def ask() -> None:
        got.append(FakeVJoy()[3])

    threads = [threading.Thread(target=ask) for _ in range(2)]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join(timeout=10)
    assert len(got) == 2
    assert got[0] is got[1]
    assert len(FakeVJoy.opened[3]) == 1
