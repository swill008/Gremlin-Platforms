# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""The Rust mapped-control models (H23: MappedAxisModel, MappedButtonModel,
MappedHatModel, Gremlin.Backend, mapped_model.rs) read like the Python ones
of gremlin/ui/input_pairing.py: the roles in order, the rows of
pairing._mapped_rows, destLabel, the guid/stamp signals, and
signal.bindingsChanged reaching every live model at once, in the order they
were made. The races: the notice arriving while a model is reading its rows
(that model reads again one event-loop turn later, the others at once), and
the notice after a model was deleted."""

from __future__ import annotations

from collections.abc import Iterator

import pytest
import rust_device_map as rdm  # pyright: ignore[reportMissingImports]  (test/)
import rust_models  # pyright: ignore[reportMissingImports]  (test/)

from gremlin.signal import signal

G = "0a1b2c3d-4e5f-6071-8293-a4b5c6d7e8f9"


@pytest.fixture
def backend() -> Iterator[rdm.FakeBackend]:
    fake = rdm.FakeBackend()
    fake.modules = {1: "vJoy Out", 2: "Two"}
    fake.claims = {1: {"buttons": [5, 6], "axes": [1]}, 2: {"buttons": 9}}
    fake.vjoy_guids = {1: "VJ-1"}
    fake.items[G] = [
        (3, 3, [rdm.vjoy_ref(1, 3, 5), rdm.vjoy_ref(1, 3, 6)], []),
        (3, 1, [rdm.xbox_ref(1, "a")], []),
        (3, 2, [rdm.vjoy_ref(2, 3, 9)], []),
        (3, 7, [rdm.vjoy_ref(9, 3, 1)], []),
        (3, 4, [], []),
        (2, 1, [rdm.vjoy_ref(1, 2, 1), rdm.xbox_ref(2, "lx")], []),
        (4, 2, [rdm.vjoy_ref(1, 4, 1)], []),
    ]
    rdm.install(fake)
    yield fake
    rdm.install()


def test_roles_are_the_python_ones_in_order(backend: rdm.FakeBackend) -> None:
    made = rdm.mapped("button")
    names = rdm.item_model(made.m).roleNames()
    assert [bytes(names[0x100 + 1 + i]).decode() for i in range(6)] == list(rdm.ROLES)
    made.root.deleteLater()


def test_rows_match_python_mapped_rows(backend: rdm.FakeBackend) -> None:
    made = rdm.mapped("button")
    told: list[str] = []
    made.m.guidChanged.connect(lambda: told.append("guid"))
    made.m.stampChanged.connect(lambda: told.append("stamp"))
    made.m.setProperty("guid", G)
    # Python's _set_guid: the reload (stampChanged) before guidChanged.
    assert told == ["stamp", "guid"]
    assert rdm.rows(made.m) == [
        {
            "identifier": 1,
            "label": "1",
            "vjoyId": 0,
            "vjoyInput": 0,
            "vjoyLabel": "Xbox 1 A",
            "vjoyGuid": "",
        },
        {
            "identifier": 2,
            "label": "2",
            "vjoyId": 2,
            "vjoyInput": 9,
            "vjoyLabel": "",
            "vjoyGuid": "",
        },
        {
            "identifier": 3,
            "label": "3",
            "vjoyId": 1,
            "vjoyInput": 5,
            "vjoyLabel": "vJoy 1 B5 + vJoy 1 B6",
            "vjoyGuid": "VJ-1",
        },
        {
            "identifier": 7,
            "label": "7",
            "vjoyId": 9,
            "vjoyInput": 1,
            "vjoyLabel": "vJoy 9 B1 (no output module)",
            "vjoyGuid": "",
        },
    ]
    assert made.run("m.destLabel(3)") == "vJoy 1 B5 + vJoy 1 B6"
    assert made.run("m.destLabel(99)") == ""
    # The same guid again: no reload, no signal.
    made.m.setProperty("guid", G)
    assert told == ["stamp", "guid"]
    made.root.deleteLater()


def test_axis_and_hat_rows_and_unknown_xbox_target_is_logged(
    backend: rdm.FakeBackend,
) -> None:
    axes, hats = rdm.mapped("axis"), rdm.mapped("hat")
    axes.m.setProperty("guid", G)
    hats.m.setProperty("guid", G)
    assert [(r["label"], r["vjoyLabel"]) for r in rdm.rows(axes.m)] == [
        ("X", "vJoy 1 X + Xbox 2 lx")
    ]
    assert [(r["label"], r["vjoyLabel"]) for r in rdm.rows(hats.m)] == [
        ("H2", "vJoy 1 H1 (not claimed)")
    ]
    # XboxTarget.from_string's XboxError for "lx" was logged, as in Python.
    assert backend.errors == ["Unknown Xbox target 'lx'"]
    axes.root.deleteLater()
    hats.root.deleteLater()


def test_each_model_starts_the_bindings_notice(backend: rdm.FakeBackend) -> None:
    before = backend.watched
    made = [rdm.mapped(kind) for kind in ("axis", "button", "hat")]
    assert backend.watched == before + 3
    for m in made:
        m.root.deleteLater()


def test_bindings_changed_reaches_every_model_at_once_in_order(
    backend: rdm.FakeBackend,
) -> None:
    made = [rdm.mapped(kind) for kind in ("hat", "button", "axis")]
    for m in made:
        m.m.setProperty("guid", G)
    order: list[str] = []
    for kind, m in zip(("hat", "button", "axis"), made):
        m.m.stampChanged.connect(lambda k=kind: order.append(k))
    signal.bindingsChanged.emit()
    assert order == ["hat", "button", "axis"]
    for m in made:
        m.root.deleteLater()


def test_notice_while_a_model_reads_its_rows_reaches_it_one_turn_later(
    backend: rdm.FakeBackend,
) -> None:
    first, second = rdm.mapped("button"), rdm.mapped("axis")
    second.m.setProperty("guid", G)
    stamps = {"first": [], "second": []}
    first.m.stampChanged.connect(lambda: stamps["first"].append(first.prop("stamp")))
    second.m.stampChanged.connect(lambda: stamps["second"].append(second.prop("stamp")))
    fired = []

    def mid_read(guid: str) -> None:
        if not fired:
            fired.append(guid)
            signal.bindingsChanged.emit()

    backend.on_items = mid_read
    first.m.setProperty("guid", G)  # reads rows; the notice goes out mid-read
    backend.on_items = None
    # The other model took it at once; the reading one finished its own read.
    assert len(stamps["second"]) == 1
    assert len(stamps["first"]) == 1
    rust_models.settle(50)
    # ...and read again one turn later.
    assert len(stamps["first"]) == 2
    first.root.deleteLater()
    second.root.deleteLater()


def test_notice_after_a_model_was_deleted_is_safe(backend: rdm.FakeBackend) -> None:
    gone, kept = rdm.mapped("button"), rdm.mapped("hat")
    gone.root.deleteLater()
    gone.m.deleteLater()
    rust_models.settle(50)
    before = kept.prop("stamp")
    signal.bindingsChanged.emit()
    assert kept.prop("stamp") == before + 1
    kept.root.deleteLater()


def test_real_backend_reads_no_profile_as_no_rows() -> None:
    rdm.install()
    made = rdm.mapped("button")
    made.m.setProperty("guid", G)
    assert rdm.rows(made.m) == []
    made.root.deleteLater()
