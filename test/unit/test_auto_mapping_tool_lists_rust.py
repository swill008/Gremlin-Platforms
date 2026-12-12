# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""The Auto Mapping Tool's two lists are Rust (H18, 08 S90, S91): the roles,
the count, the reload slot, the notices that re-read them, and the Python
owner behind them (gremlin.ui.rust_install._AutoMappingToolBackend).
Their rules are checked against the real Python model in the Rust tests
(native/crates/ui/src/auto_mapping_tool_window)."""

from __future__ import annotations

import sys
from pathlib import Path

import pytest
from PySide6 import QtCore

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import rust_auto_mapping  # noqa: E402  # pyright: ignore[reportMissingImports]
import rust_models  # noqa: E402  # pyright: ignore[reportMissingImports]

from gremlin.signal import signal  # noqa: E402

INPUTS = [
    ("Alpha Stick", "alpha-stick", "AB-CD", None),
    ("Gamma", "gamma", None, None),
]
OUTPUTS = [
    ("vJoy Device 1", "vjoy-1", "", 1),
    ("vJoy Device 2", "vjoy-2", None, 2),
]


def test_the_lists_show_the_owners_rows_by_role() -> None:
    inputs, outputs, _ = rust_auto_mapping.lists(INPUTS, OUTPUTS)
    assert inputs.count == 2 and outputs.count == 2
    assert inputs.rows() == [
        ("Alpha Stick", "alpha-stick", "AB-CD", 0),
        ("Gamma", "gamma", "", 0),
    ]
    assert outputs.rows() == [
        ("vJoy Device 1", "vjoy-1", "", 1),
        ("vJoy Device 2", "vjoy-2", "", 2),
    ]
    names = {bytes(v).decode() for v in inputs.item.roleNames().values()}
    assert names == set(rust_auto_mapping.ROLES)


def test_reload_reads_again_and_counts_once_per_reset() -> None:
    inputs, _, owner = rust_auto_mapping.lists(INPUTS, OUTPUTS)
    resets: list[int] = []
    counts: list[int] = []
    inputs.item.modelReset.connect(lambda: resets.append(1))
    QtCore.QObject.connect(
        inputs.m, QtCore.SIGNAL("countChanged()"), lambda: counts.append(inputs.count)
    )
    owner.inputs = INPUTS[:1]
    inputs.reload()
    assert inputs.count == 1
    assert (len(resets), counts) == (1, [1])


@pytest.mark.parametrize(
    "notice",
    [
        lambda: signal.profileChanged,
        lambda: signal.configChanged,
        lambda: signal.moduleFilesChanged,
    ],
)
def test_each_notice_reads_both_lists_once(notice: object) -> None:
    inputs, outputs, owner = rust_auto_mapping.lists(INPUTS, OUTPUTS)
    resets = {"in": 0, "out": 0}
    inputs.item.modelReset.connect(lambda: resets.__setitem__("in", resets["in"] + 1))
    outputs.item.modelReset.connect(
        lambda: resets.__setitem__("out", resets["out"] + 1)
    )
    owner.outputs = OUTPUTS[:1]
    rust_models.settle(40)
    notice().emit()  # type: ignore[operator]
    rust_models.settle(80)
    assert resets == {"in": 1, "out": 1}
    assert outputs.count == 1


def test_a_loader_that_raises_keeps_the_rows_and_logs(
    caplog: pytest.LogCaptureFixture,
) -> None:
    inputs, _, owner = rust_auto_mapping.lists(INPUTS, OUTPUTS)
    owner.raises = KeyError("slug")
    inputs.reload()
    assert inputs.count == 2
    assert any("reload raised: KeyError" in r.getMessage() for r in caplog.records)


def test_the_python_owner_gives_the_module_rows(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    from gremlin.modules import auto_mapping_tool as owner
    from gremlin.ui import rust_install

    monkeypatch.setattr(
        owner,
        "input_modules",
        lambda: [{"name": "S", "slug": "s", "guid": "G", "vjoyId": 0, "dir": "d"}],
    )
    monkeypatch.setattr(
        owner,
        "output_modules",
        lambda: [{"name": "V", "slug": "v", "guid": "", "vjoyId": 3}],
    )
    backend = rust_install._AutoMappingToolBackend()
    assert backend.input_modules() == [("S", "s", "G", 0)]
    assert backend.output_modules() == [("V", "v", "", 3)]
