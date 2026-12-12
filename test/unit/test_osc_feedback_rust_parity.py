# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The Rust OscFeedbackModel (the real Qt model, Gremlin.Backend) over the real OSC file
answers like the Python OscFeedbackModel that OscLayoutModel still uses for its choices:
the same steps on both, the same answers, rows, messages and file. The Rust rules are
also proven step by step against the old model in
native/crates/ui/src/osc_feedback_window/tests.rs."""

from __future__ import annotations

from pathlib import Path

import pytest
import rust_osc  # pyright: ignore[reportMissingImports]  (test/)

from gremlin import osc_device_file as odf
from gremlin.ui import osc_feedback_model as fbm


@pytest.fixture
def osc_file(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    file = tmp_path / "osc.json"
    monkeypatch.setattr(odf, "path", lambda: file)
    monkeypatch.setattr(fbm, "_vjoy_ids", lambda: [2, 3])
    return file


_STEPS: list[tuple[str, tuple]] = [
    ("addRow", ()),
    ("setSetting", ("feedback_rate", "0")),
    ("setSetting", ("feedback_rate", "20")),
    ("setSetting", ("sync_address", "bad")),
    ("setSetting", ("sync_address", "/sync")),
    ("setSetting", ("resend_run", False)),
    ("setRowValue", (0, "address", "no")),
    ("setRowValue", (0, "address", "/fire")),
    ("setRowValue", (0, "kind", "vjoy_button")),
    ("setRowValue", (0, "input", "7")),
    ("setRowValue", (0, "min", "1,5")),
    ("setRowValue", (0, "on_value", "3")),
    ("setRowValue", (0, "off_value", "#abc123")),
    ("setRowValue", (0, "type", "bool")),
    ("addTemplateRow", ("companion_text", {"page": "1", "row": "2", "column": "3"})),
    ("addTemplateRow", ("companion_color", {"off": "zz"})),
    ("addTemplateRow", ("companion_variable", {"name": "m"})),
    ("removeRow", (0,)),
    ("removeRow", (9,)),
]


def _look(model: object) -> dict:
    get = model.property  # type: ignore[attr-defined]
    return {
        "rows": [dict(r) for r in get("rows")],
        "message": get("message"),
        "targetChoices": [dict(c) for c in get("targetChoices")],
        "vjoyChoices": [dict(c) for c in get("vjoyChoices")],
        "rate": get("feedbackRate"),
        "sync": get("syncAddress"),
        "resendRun": get("resendRun"),
    }


def _ids(look: dict) -> dict:
    """Row and target ids are made new on each run: targets compare by their text."""
    names = {c["value"]: c["text"] for c in look["targetChoices"]}
    out = dict(look)
    out["rows"] = [
        {
            k: (names.get(v, v) if k == "target" else v)
            for k, v in r.items()
            if k != "id"
        }
        for r in look["rows"]
    ]
    out["targetChoices"] = [c["text"] for c in look["targetChoices"]]
    return out


def _run(make: object, file: Path) -> list[tuple]:
    file.unlink(missing_ok=True)
    model = make()  # type: ignore[operator]
    seen = []
    for name, args in _STEPS:
        answer = getattr(model, name)(*args)
        look = _ids(_look(model))
        seen.append((name, answer, look))
    ids = {t["id"]: t["name"] for t in odf.read_targets()}
    file_rows = [
        {
            k: (ids.get(v, v) if k == "target" else v)
            for k, v in r.items()
            if k != "id"
        }
        for r in odf.read_feedback()
    ]
    seen.append(("file", file_rows, {}))
    return seen


def test_the_rust_model_answers_like_the_python_model(osc_file: Path) -> None:
    from PySide6 import QtCore

    if QtCore.QCoreApplication.instance() is None:
        QtCore.QCoreApplication([])
    python = _run(lambda: fbm.OscFeedbackModel(), osc_file)
    rust = _run(lambda: rust_osc.OscFeedbackModel(), osc_file)
    assert len(python) == len(rust)
    for step, (p, r) in enumerate(zip(python, rust, strict=True)):
        assert p == r, f"step {step}: {p[0]}"


def test_a_write_reloads_the_model_inside_the_write(osc_file: Path) -> None:
    """Python's handler for the file's change notice ran inside the write: `changed`
    comes twice for one edit, as it did from the Python model."""
    from PySide6 import QtCore

    if QtCore.QCoreApplication.instance() is None:
        QtCore.QCoreApplication([])
    for make in (lambda: fbm.OscFeedbackModel(), lambda: rust_osc.OscFeedbackModel()):
        osc_file.unlink(missing_ok=True)
        model = make()
        seen: list[str] = []
        model.changed.connect(lambda seen=seen: seen.append("changed"))
        assert model.addRow() is True
        assert seen == ["changed", "changed"], make
        seen.clear()
        assert model.setSetting("resend_run", False) is True
        assert seen == ["changed", "changed"], make


def test_inf_and_nan_raise_in_whole_number_fields_and_wide_numbers_stay(
    osc_file: Path, caplog: pytest.LogCaptureFixture
) -> None:
    from PySide6 import QtCore

    if QtCore.QCoreApplication.instance() is None:
        QtCore.QCoreApplication([])
    model = rust_osc.OscFeedbackModel()
    before = _look(model)
    with caplog.at_level("ERROR"):
        assert model.setSetting("feedback_rate", "inf") is False
        assert model.setSetting("feedback_rate", "nan") is False
    texts = [r.getMessage() for r in caplog.records]
    assert any(
        "OscFeedbackModel.setSetting raised: OverflowError: cannot convert float "
        "infinity to integer" in t
        for t in texts
    ), texts
    assert any("ValueError: cannot convert float NaN to integer" in t for t in texts)
    assert _look(model) == before
    big = "99999999999999999999"
    # Python reads the whole number through a float (`int(float(text))`): 10**20.
    assert model.setSetting("feedback_rate", big) is True
    assert odf.read_server()["feedback_rate"] == int(float(big))
    assert model.property("feedbackRate") == str(int(float(big)))


def _order(make: object, file: Path) -> list[str]:
    """Two models made one after the other; what each says, in order, for a write by the
    first, a write by the second and a write by neither."""
    file.unlink(missing_ok=True)
    first = make()  # type: ignore[operator]
    second = make()  # type: ignore[operator]
    seen: list[str] = []
    first.changed.connect(lambda: seen.append("A"))
    second.changed.connect(lambda: seen.append("B"))
    first.addRow()
    seen.append("|")
    second.setSetting("resend_run", False)
    seen.append("|")
    outside = dict(odf.read_server())
    outside["sync_enabled"] = False
    odf.write_server(outside, "test")
    return seen


def test_two_models_hear_a_notice_in_the_order_python_ran_their_handlers(
    osc_file: Path,
) -> None:
    """Python ran every model's handler inside the write, in the order the models were
    made, the writer's own nested among them; the Rust models say the same things in the
    same order, each at once (none waits for the end of the step)."""
    from PySide6 import QtCore

    if QtCore.QCoreApplication.instance() is None:
        QtCore.QCoreApplication([])
    python = _order(lambda: fbm.OscFeedbackModel(), osc_file)
    rust = _order(lambda: rust_osc.OscFeedbackModel(), osc_file)
    # The first model writes: its handler (nested), the second's, then its own reload.
    assert python[:4] == ["A", "B", "A", "|"], python
    assert rust == python, (rust, python)
