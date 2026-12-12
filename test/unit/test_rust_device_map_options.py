# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""The Rust DeviceMapOptions (H23, Gremlin.Backend,
device_map_options_model.rs) over Python's Configuration (the one owner of
configuration.json): what the Python model shared between windows reaches
every live model at once in the order they were made (signal.configChanged,
the panels and favourites notices); a configChanged a model's own slot sends
reaches the models made before it at once and it and the models made after
it at the end of its slot (the same overall order as Python's); a whole
number in a float setting reads back as Python's float; and a settings raise is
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


def test_a_slot_sending_config_changed_keeps_pythons_order(clean: None) -> None:
    a, b, c = rdm.Options(), rdm.Options(), rdm.Options()
    seen: list[str] = []
    for name, model in (("a", a), ("b", b), ("c", c)):
        model.changed.connect(lambda n=name: seen.append(n))
    assert b.saveStyle("Calm", "line", '{"border": "#00FF00"}') is True
    # Each once, in the order the models were made, as Python's connected slots ran.
    assert seen == ["a", "b", "c"]
    assert [s["name"] for s in c.styles] == ["Calm"]


def test_panels_and_favourites_notices_keep_the_order(clean: None) -> None:
    a, b, c = rdm.Options(), rdm.Options(), rdm.Options()
    seen: list[str] = []
    for name, model in (("a", a), ("b", b), ("c", c)):
        model.panelsChanged.connect(lambda n=name: seen.append(f"p{n}"))
        model.favouritesChanged.connect(lambda n=name: seen.append(f"f{n}"))
    before = b.printAreaShown()
    b.setPrintAreaShown(not before)
    assert seen == ["pa", "pb", "pc"]
    seen.clear()
    c.toggleFavourite("edit.cut")
    assert seen == ["fa", "fb", "fc"]
    c.removeFavourite("edit.cut")
    b.setPrintAreaShown(before)


def test_a_whole_number_in_a_float_setting_reads_as_python_reads_it(
    clean: None,
) -> None:
    opts = rdm.Options()
    # Configuration keeps a float setting a float (an int is refused): 1.0 reads 1.0.
    bmo.set_value("bm-bg-opacity", 1.0)
    value = opts.values["bm-bg-opacity"]
    assert value == 1.0 and type(value) is type(bmo.value("bm-bg-opacity")) is float
    opts.set("bm-bg-opacity", 1)  # the slot makes it float(1), as Python's did
    value = opts.values["bm-bg-opacity"]
    assert value == 1.0 and type(value) is float
    assert opts.values["undo-steps"] == bmo.value("undo-steps")
    assert type(opts.values["undo-steps"]) is int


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
