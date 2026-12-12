# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Stage J1-D1: `gremlin.device_forget` is a facade over the Rust owner
(core::device_forget). The same fixed cases as before the move (the calls it makes
outside itself, in order, and the History entry) give the record made by the frozen
Python module (test/golden_files/device_forget_expected.json)."""

from __future__ import annotations

import json
import sys
from pathlib import Path

sys.path.append(".")

from gremlin import device_forget

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "golden_files"))
import make_device_forget_expected as golden  # noqa: E402


def test_the_cases_give_the_record_made_before_the_move() -> None:
    record = json.loads(json.dumps(golden.run(device_forget)))
    expected = json.loads(golden.EXPECTED.read_text(encoding="utf-8"))
    assert [c["name"] for c in record] == [c["name"] for c in expected]
    for case, want in zip(record, expected, strict=True):
        for index, (have, wanted) in enumerate(
            zip(case["events"], want["events"], strict=False)
        ):
            assert have == wanted, f"{case['name']}: event {index}"
        assert len(case["events"]) == len(want["events"]), case["name"]
