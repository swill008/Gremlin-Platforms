# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""The Rust DeviceMapOptions (H23, Gremlin.Backend,
device_map_options_model.rs) over Python's Configuration (the one owner of
configuration.json): what the Python model shared between windows reaches
every live model at once (signal.configChanged, the panels and favourites
notices), a configChanged a model's own slot sends reaches the other models
at once and that model at the end of its slot, and a settings raise is
logged as the slot's traceback line (RUST-H8-SLOT-RAISE) with the slot's
default returned."""

from __future__ import annotations

import logging
from collections.abc import Iterator

import pytest
import rust_device_map as rdm  # pyright: ignore[reportMissingImports]  (test/)

from gremlin.config import Configuration
from gremlin.signal import signal
from gremlin.ui import device_map_options as bmo
from gremlin.ui import rust_install


@pytest.fixture
def clean() -> Iterator[None]:
    bmo.register()
    bmo._store_styles([])
    yield
    bmo._store_styles([])
    rdm.install()


def test_config_changed_reaches_every_model_at_once(clean: None) -> None:
    a, b = rdm.Options(), rdm.Options()
    seen: list[str] = []
    a.changed.connect(lambda: seen.append("a"))
    b.changed.connect(lambda: seen.append("b"))
    signal.configChanged.emit()
    assert seen == ["a", "b"]


def test_a_slot_sending_config_changed_tells_itself_after_the_others(
    clean: None,
) -> None:
    a, b = rdm.Options(), rdm.Options()
    seen: list[str] = []
    a.changed.connect(lambda: seen.append("a"))
    b.changed.connect(lambda: seen.append("b"))
    assert a.saveStyle("Calm", "line", '{"border": "#00FF00"}') is True
    # Each once; the sender at the end of its own slot.
    assert seen == ["b", "a"]
    assert [s["name"] for s in b.styles] == ["Calm"]


def test_panels_notice_reaches_every_model(clean: None) -> None:
    a, b = rdm.Options(), rdm.Options()
    seen: list[str] = []
    a.panelsChanged.connect(lambda: seen.append("a"))
    b.panelsChanged.connect(lambda: seen.append("b"))
    before = a.printAreaShown()
    a.setPrintAreaShown(not before)
    assert sorted(seen) == ["a", "b"]
    a.setPrintAreaShown(before)


def test_values_and_pane_group_read_pythons_configuration(clean: None) -> None:
    opts = rdm.Options()
    bmo.set_value("undo-steps", 77)
    assert opts.values["undo-steps"] == 77
    opts.set("undo-steps", 81)
    assert bmo.value("undo-steps") == 81
    opts.set_property("paneGroup", "colours")
    assert opts.paneGroup == "colours"
    assert Configuration().value("global", "internal", "device-map-options-group") == (
        "colours"
    )
    opts.set_property("paneGroup", "no-such-group")
    assert opts.paneGroup == "colours"
    bmo.set_value("undo-steps", 80)


class _Raising(rust_install._DeviceMapBackend):
    @staticmethod
    def cfg_value(section: str, group: str, name: str) -> tuple[str, str]:
        from gremlin.error import GremlinError

        raise GremlinError("broken settings")


def test_a_settings_raise_is_logged_and_the_slot_returns_its_default(
    clean: None, caplog: pytest.LogCaptureFixture
) -> None:
    opts = rdm.Options()
    rdm.install(_Raising())
    with caplog.at_level(logging.ERROR):
        assert opts.propsSplit() == 0
    assert any(
        "propsSplit raised: GremlinError: 'broken settings'" in r.getMessage()
        for r in caplog.records
    ), [r.getMessage() for r in caplog.records]
