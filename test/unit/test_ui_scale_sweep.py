# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""tools/ui_scale_sweep.py: the UI scale sweep (spec 13, "UI scale sweep", to-do 210).
No program is started: the sweep runs against a fake program that answers the control
API calls the tool makes."""

import pathlib
import sys
from pathlib import Path
from typing import Self

import pytest

TOOLS = pathlib.Path(__file__).resolve().parents[2] / "tools"
sys.path.insert(0, str(TOOLS))
sys.path.insert(0, str(TOOLS / "gremlin_mcp"))

import ui_scale_sweep as sweep  # noqa: E402  # pyright: ignore[reportMissingImports]


class FakeProgram:
    """Answers option.set, window.open/list/read/screenshot/close for two windows."""

    def __init__(
        self,
        scale: int = 100,
        narrow_at: int = 150,
        refuse: str = "",
        fixed: bool = False,
    ) -> None:
        self.scale, self.fixed = scale, fixed
        self.calls: list[tuple] = []
        self.shown = ["Gremlin"]
        self.narrow_at, self.refuse = narrow_at, refuse
        self.titles = {"tools.options": "Options", "tools.history": "History"}

    def __call__(self, name: object, **a: object) -> object:
        self.calls.append((name, a))
        if name == "window.list":
            return [{"title": t, "visible": True, "popup": False} for t in self.shown]
        if name == "window.open":
            if a["id"] == self.refuse:
                raise RuntimeError("not_ready")
            self.shown.append(self.titles[a["id"]])
            return {"ran": True}
        if name == "window.read":
            assert a["details"] is True
            wide = 300 if self.scale < self.narrow_at else 700
            side = 400 if self.fixed else 400 * self.scale // 100
            return {
                "title": a["window"],
                "geometry": {"width": 400, "height": side},
                "items": [
                    {
                        "name": "ok",
                        "text": "OK",
                        "x": 10,
                        "y": 10,
                        "width": 50,
                        "height": 20,
                    },
                    {
                        "name": "long",
                        "text": "A long label",
                        "x": 20,
                        "y": 40,
                        "width": wide,
                        "height": 20,
                    },
                ],
            }
        if name == "window.screenshot":
            return {"path": a["path"]}
        if name == "window.close":
            self.shown.remove(a["window"])
            return {}
        raise AssertionError(name)


def test_scales_outside_the_programs_range_are_refused() -> None:
    assert sweep.check_scales(["70", "200"]) == [70, 200]
    for bad in ([69], [201], []):
        with pytest.raises(ValueError):
            sweep.check_scales(bad)


def test_open_targets_read_both_command_shapes_and_skip_ids_with_arguments() -> None:
    rows = [
        {"id": "tools.options", "window": True},
        {"id": "run.start", "window": False},
    ]
    assert sweep.open_targets(rows) == (["tools.options"], [])
    both = {
        "commands": rows,
        "open_ids": [
            {"id": "page.keyboard", "kind": "page", "args": []},
            {"id": "editor.action", "kind": "editor", "args": ["device"]},
            {"id": "tools.options", "kind": "page", "args": []},
        ],
    }
    assert sweep.open_targets(both) == (
        ["tools.options", "page.keyboard"],
        ["editor.action"],
    )


def test_cutoffs_found_for_no_room_and_edge_but_not_ellipsis_hidden_or_bottom() -> None:
    read = {
        "geometry": {"width": 400, "height": 300},
        "items": [
            {
                "name": "a",
                "text": "Some long te\u2026",
                "x": 0,
                "y": 0,
                "width": 90,
                "height": 20,
            },
            {"name": "b", "text": "Zero", "x": 0, "y": 0, "width": 0, "height": 20},
            {
                "name": "c",
                "text": "Too wide",
                "x": 300,
                "y": 0,
                "width": 200,
                "height": 20,
            },
            {
                "name": "d",
                "text": "Hidden...",
                "x": 0,
                "y": 0,
                "width": 50,
                "height": 20,
                "visible": False,
            },
            {
                "name": "e",
                "text": "Scrolled",
                "x": 0,
                "y": 900,
                "width": 50,
                "height": 20,
            },
            {"name": "f", "text": "", "x": 0, "y": 0, "width": 0, "height": 0},
            {"name": "g", "text": "Fine", "x": 5, "y": 5, "width": 60, "height": 20},
        ],
    }
    assert [c["name"] for c in sweep.find_cutoffs(read)] == ["b", "c"]


def test_sweep_opens_each_id_closes_what_it_opened_and_takes_pictures(
    tmp_path: Path,
) -> None:
    fake = FakeProgram(scale=150)
    result = sweep.sweep_scale(fake, ["tools.options", "tools.history"], 150, tmp_path)
    assert not any(
        n == "option.set" for n, _ in fake.calls
    )  # the scale is never set live
    assert fake.shown == ["Gremlin"]  # the main window is never closed
    assert result["windows"] == 2 and len(result["cutoffs"]) == 2
    assert {c["scale"] for c in result["cutoffs"]} == {150}
    assert (tmp_path / "150").is_dir()
    shots = [a["path"] for n, a in fake.calls if n == "window.screenshot"]
    assert len(shots) == 2 and all(p.endswith(".png") for p in shots)


def test_scale_that_did_not_take_effect_fails_loudly() -> None:
    parts = {
        s: sweep.sweep_scale(
            FakeProgram(scale=s, fixed=True), ["tools.options"], s, None
        )
        for s in (100, 200)
    }
    with pytest.raises(sweep.ScaleNotApplied):
        sweep.merge(parts)
    ok = {
        s: sweep.sweep_scale(FakeProgram(scale=s), ["tools.options"], s, None)
        for s in (100, 200)
    }
    assert sweep.merge(ok)["windows"] == 2


def test_write_scale_puts_the_scale_in_the_home_configuration_and_keeps_other_settings(
    tmp_path: Path,
) -> None:
    cfg_path = tmp_path / sweep.test_copy.DATA / "configuration.json"
    sweep.write_scale(tmp_path, 125)
    cfg_path.write_text(
        cfg_path.read_text(encoding="utf-8").replace("{", '{"x": 1,', 1),
        encoding="utf-8",
    )
    sweep.write_scale(tmp_path, 200)
    import json

    cfg = json.loads(cfg_path.read_text(encoding="utf-8"))
    assert cfg["ui"]["general"]["ui-scale"]["value"] == "200" and cfg["x"] == 1


def test_no_pictures_when_out_is_none_and_a_window_that_will_not_open_is_problem() -> (
    None
):
    fake = FakeProgram(refuse="tools.history")
    result = sweep.sweep_scale(fake, ["tools.options", "tools.history"], 100, None)
    assert not any(n == "window.screenshot" for n, _ in fake.calls)
    assert (
        len(result["problems"]) == 1 and result["problems"][0]["id"] == "tools.history"
    )
    assert result["windows"] == 1
    assert sweep.exit_code(result) == 1


def test_a_program_that_stops_answering_ends_the_sweep() -> None:
    def dead(name: object, **a: object) -> object:
        if name == "window.open":
            raise sweep.test_copy.ctl.StoppedAnswering()
        return [] if name == "window.list" else {}

    with pytest.raises(sweep.test_copy.ctl.StoppedAnswering):
        sweep.sweep_scale(dead, ["tools.options"], 100, None)


def test_report_names_each_cutoff_and_the_real_data_check() -> None:
    result = {
        "windows": 2,
        "problems": [],
        "cutoffs": [
            {
                "scale": 150,
                "id": "tools.options",
                "window": "Options",
                "name": "long",
                "text": "A long label",
                "why": "reaches past the window's edge",
            }
        ],
    }
    text = sweep.format_report(result, [100, 150], ["editor.action"])
    assert "CUT OFF  scale 150  tools.options  [Options]" in text
    assert "skipped (need arguments): editor.action" in text
    assert "fingerprinted" in text
    assert sweep.exit_code(result) == 1
    assert sweep.exit_code({"cutoffs": [], "problems": []}) == 0


def test_run_writes_each_scale_then_starts_and_stops_one_copy_per_scale(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path, capsys: pytest.CaptureFixture[str]
) -> None:
    events = []

    class Copy:
        def __init__(self, scale: object) -> None:
            self.fake = FakeProgram(scale=scale)

        def call(self, name: object, args: dict | None = None) -> object:
            if name == "commands":
                return [{"id": "tools.options", "window": True}]
            return self.fake(name, **(args or {}))

        def __enter__(self) -> Self:
            return self

        def __exit__(self, *_: object) -> None:
            events.append("stopped")

    def start(home: Path, **kw: object) -> object:
        import json

        cfg = json.loads(
            (home / sweep.test_copy.DATA / "configuration.json").read_text(
                encoding="utf-8"
            )
        )
        scale = int(cfg["ui"]["general"]["ui-scale"]["value"])
        events.append(("start", scale))
        return Copy(scale)

    monkeypatch.setattr(sweep.test_copy, "start", start)
    code = sweep.run(tmp_path / "home", None, [100, 150])
    assert events == [("start", 100), "stopped", ("start", 150), "stopped"]
    assert code == 1 and "CUT OFF" in capsys.readouterr().out
