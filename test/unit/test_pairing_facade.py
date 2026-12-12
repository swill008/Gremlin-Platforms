# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Stage J1-D1: `gremlin.pairing` is a facade over the Rust owner
(core::pairing). The same fixed scenarios as before the move (the calls it makes
outside itself, its results, the notices and the log lines, in order) give the record
made by the frozen Python module (test/golden_files/pairing_expected.json)."""

from __future__ import annotations

import json
import sys
from pathlib import Path
from types import SimpleNamespace

import pytest

sys.path.append(".")

from gremlin import pairing

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "golden_files"))
import make_pairing_expected as golden  # noqa: E402


def test_the_owner_is_the_rust_one() -> None:
    owner = pairing._notice()
    assert type(owner).__name__ == "RustPairing"


def test_the_scenarios_give_the_record_made_before_the_move(tmp_path: Path) -> None:
    # A process of its own: the run emits the program's real signals, which the other
    # tests' listeners would answer.
    import proc_tree  # type: ignore[import-not-found]

    out = tmp_path / "record.json"
    done = proc_tree.run(
        [sys.executable, str(Path(golden.__file__)), "--out", str(out)],
        cwd=Path(golden.ROOT),
        timeout=120,
        text=True,
        encoding="utf-8",
    )
    assert out.exists(), (done.stdout or "") + (done.stderr or "")
    expected = json.loads(golden.EXPECTED.read_text(encoding="utf-8"))
    got = json.loads(out.read_text(encoding="utf-8"))
    assert [s["name"] for s in got] == [s["name"] for s in expected]
    for scenario, want in zip(got, expected, strict=True):
        events, wanted = scenario["events"], want["events"]
        for index, (have, expect) in enumerate(zip(events, wanted, strict=False)):
            assert have == expect, f"{scenario['name']}: event {index}"
        assert len(events) == len(wanted), scenario["name"]


def test_a_fact_that_raises_stops_the_labels_at_that_ref(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    from gremlin.modules import output

    asked: list[int] = []

    def module_name(vjoy_id: int) -> str:
        asked.append(vjoy_id)
        raise RuntimeError("no module list")

    monkeypatch.setattr(output, "vjoy_module_name", module_name)
    refs = [
        SimpleNamespace(
            usage=SimpleNamespace(
                role="sends-output", own=True, action_tag="map-to-vjoy"
            ),
            target=("vjoy", n, 3, 1),
        )
        for n in (1, 2, 3)
    ]
    with pytest.raises(RuntimeError, match="no module list"):
        pairing._labels_of(refs)
    assert asked == [1]
