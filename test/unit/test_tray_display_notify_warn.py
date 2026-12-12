"""01 S176: a refused display power report registration warns once per
program start, with the Windows error (the tray made without `native`; the
registration's answer and error are set for the next tray)."""

from __future__ import annotations

from collections.abc import Iterator

import fake_tray  # pyright: ignore[reportMissingImports]  (test/)
import pytest

from gremlin import window_state
from gremlin.ui import rust_install


@pytest.fixture
def warnings(monkeypatch: pytest.MonkeyPatch) -> Iterator[list[str]]:
    seen: list[str] = []
    rust_install.system_tray_poke_next("forget_warning", 0)
    monkeypatch.setattr(window_state, "warn", seen.append)
    yield seen
    rust_install.system_tray_poke_next("forget_warning", 0)


def _made(monkeypatch: pytest.MonkeyPatch, handle: int) -> fake_tray.Tray:
    rust_install.system_tray_poke_next("display_handle", handle)
    rust_install.system_tray_poke_next("last_error", 1234)
    return fake_tray.make(monkeypatch, real_warn=True)


def test_failure_warns_once_with_the_windows_error(
    monkeypatch: pytest.MonkeyPatch, warnings: list[str]
) -> None:
    first = _made(monkeypatch, 0)
    assert first.state("display") == 0
    assert len(warnings) == 1
    assert "1234" in warnings[0]
    assert "until the next start" in warnings[0]
    second = _made(monkeypatch, 0)
    assert len(warnings) == 1
    for t in (first, second):
        t.release()


def test_success_does_not_warn(
    monkeypatch: pytest.MonkeyPatch, warnings: list[str]
) -> None:
    t = _made(monkeypatch, 77)
    assert t.state("display") == 77
    assert warnings == []
    t.release()
    assert [c for c in t.calls() if c["call"] == "unregister_display"]
