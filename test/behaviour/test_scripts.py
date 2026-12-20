# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""User scripts: the profile's <script> is loaded with its saved variables
at Run, its decorated callbacks answer the inputs they are bound to, its
periodic callbacks run on the clock, and what it asks (vJoy writes, a mode
switch) happens. The script is test/behaviour/scripts/follow_and_tick.py."""

from __future__ import annotations

import pathlib
import time

import mcp_ctl_client as ctl  # pyright: ignore[reportMissingImports]  (tools/gremlin_mcp/)
import pytest

from .harness import PROFILES, Gremlin

SCRIPT = pathlib.Path(__file__).resolve().parent / "scripts" / "follow_and_tick.py"


def _run_script_profile(gremlin: Gremlin) -> None:
    """The profile with the script's path filled in, opened and Run."""
    text = (PROFILES / "script_callbacks.xml").read_text(encoding="utf-8")
    path = gremlin.folder / "script_callbacks.xml"
    path.write_text(text.replace("SCRIPT_PATH", str(SCRIPT)), encoding="utf-8")
    gremlin.program.call("run.stop")
    gremlin.program.call("profile.load", path=str(path))
    gremlin.program.call("test.reset")
    assert gremlin.program.call("run.start") == {"run": "running"}


def _eventually(check, what: str) -> None:  # noqa: ANN001
    """Real time, bounded: the callbacks of a script run on the program's threads."""
    deadline = time.monotonic() + 5
    while not check():
        assert time.monotonic() < deadline, what
        time.sleep(0.02)


def test_a_script_button_callback_drives_vjoy(gremlin: Gremlin) -> None:
    _run_script_profile(gremlin)

    gremlin.press(1)
    assert gremlin.button(7)
    gremlin.release(1)
    assert not gremlin.button(7)


def test_a_script_callback_switches_the_mode(gremlin: Gremlin) -> None:
    _run_script_profile(gremlin)
    assert gremlin.mode() == "Default"

    gremlin.tap(2)
    _eventually(lambda: gremlin.mode() == "Second", "the mode did not change")


def test_a_periodic_callback_runs_on_the_clock(gremlin: Gremlin) -> None:
    _run_script_profile(gremlin)
    assert not gremlin.button(8)

    # A callback runs only once its deadline is strictly past: at exactly one interval
    # (500 ms) nothing has run yet.
    gremlin.step(500)
    time.sleep(0.5)
    assert not gremlin.button(8), "ran at exactly one interval"
    gremlin.step(100)
    _eventually(lambda: gremlin.button(8), "the first tick did not come")
    gremlin.step(600)
    _eventually(lambda: not gremlin.button(8), "the second tick did not come")


GAPS_SCRIPT = pathlib.Path(__file__).resolve().parent / "scripts" / "script_gaps.py"


def _run_gaps_profile(gremlin: Gremlin) -> None:
    """The gap-test profile with the script's path filled in, opened and Run."""
    text = (PROFILES / "script_gaps.xml").read_text(encoding="utf-8")
    path = gremlin.folder / "script_gaps.xml"
    path.write_text(text.replace("SCRIPT_PATH", str(GAPS_SCRIPT)), encoding="utf-8")
    gremlin.program.call("run.stop")
    gremlin.program.call("profile.load", path=str(path))
    gremlin.program.call("test.reset")
    assert gremlin.program.call("run.start") == {"run": "running"}


def test_a_saved_selection_index_is_applied_to_the_script(gremlin: Gremlin) -> None:
    # The profile saves index 2 of ["alpha", "beta", "gamma"].
    _run_gaps_profile(gremlin)

    gremlin.press(3)
    assert gremlin.button(9)
    gremlin.release(3)
    assert not gremlin.button(9)


def test_a_script_hat_callback_gets_the_direction(gremlin: Gremlin) -> None:
    _run_gaps_profile(gremlin)

    gremlin.hat_in(1, (1, 0))
    assert gremlin.button(10)
    assert not gremlin.button(11)
    gremlin.hat_in(1, (-1, 1))
    assert not gremlin.button(10)
    assert gremlin.button(11)
    gremlin.hat_in(1, (0, 0))
    assert not gremlin.button(10)
    assert not gremlin.button(11)


def test_a_script_runs_and_toggles_macros(gremlin: Gremlin) -> None:
    _run_gaps_profile(gremlin)

    gremlin.press(4)
    _eventually(lambda: gremlin.button(12), "the macro did not run")
    gremlin.press(5)
    _eventually(lambda: gremlin.button(13), "the macro did not toggle on")


def test_a_script_without_input_callbacks_runs_macros(gremlin: Gremlin) -> None:
    script = pathlib.Path(__file__).resolve().parent / "scripts" / "periodic_macro.py"
    text = (PROFILES / "script_periodic_macro.xml").read_text(encoding="utf-8")
    path = gremlin.folder / "script_periodic_macro.xml"
    path.write_text(text.replace("SCRIPT_PATH", str(script)), encoding="utf-8")
    gremlin.program.call("run.stop")
    gremlin.program.call("profile.load", path=str(path))
    gremlin.program.call("test.reset")
    assert gremlin.program.call("run.start") == {"run": "running"}
    assert not gremlin.button(14)

    gremlin.step(600)
    _eventually(lambda: gremlin.button(14), "the periodic macro did not run")


def test_a_script_writes_a_vjoy_axis_by_its_place_in_the_axis_list(
    gremlin: Gremlin,
) -> None:
    script = pathlib.Path(__file__).resolve().parent / "scripts" / "linear_axis.py"
    text = (PROFILES / "script_linear_axis.xml").read_text(encoding="utf-8")
    path = gremlin.folder / "script_linear_axis.xml"
    path.write_text(text.replace("SCRIPT_PATH", str(script)), encoding="utf-8")
    gremlin.program.call("run.stop")
    gremlin.program.call("profile.load", path=str(path))
    gremlin.program.call("test.reset")
    assert gremlin.program.call("run.start") == {"run": "running"}
    assert gremlin.axis(3) == 0.0

    gremlin.step(600)
    _eventually(lambda: abs(gremlin.axis(3) - 0.5) < 1e-3, "axis 3 did not move")
    # Place 99 has no axis: nothing else moved.
    assert all(gremlin.axis(n) == 0.0 for n in (1, 2, 4, 5, 6, 7, 8)), (
        gremlin.outputs()["vjoy"]["1"]["axes"]
    )


def test_a_periodic_function_registered_twice_by_name_keeps_the_later(
    gremlin: Gremlin,
) -> None:
    script = pathlib.Path(__file__).resolve().parent / "scripts" / "periodic_twice.py"
    text = (PROFILES / "script_periodic_macro.xml").read_text(encoding="utf-8")
    path = gremlin.folder / "script_periodic_twice.xml"
    path.write_text(text.replace("SCRIPT_PATH", str(script)), encoding="utf-8")
    gremlin.program.call("run.stop")
    gremlin.program.call("profile.load", path=str(path))
    gremlin.program.call("test.reset")
    assert gremlin.program.call("run.start") == {"run": "running"}

    # Past the earlier function's interval: it was replaced, so it does not run.
    gremlin.step(600)
    time.sleep(0.5)
    assert not gremlin.button(15)
    assert not gremlin.button(16)
    gremlin.step(5000)
    _eventually(lambda: gremlin.button(16), "the later function did not run")
    assert not gremlin.button(15)


def test_a_script_that_fails_at_run_stops_the_run_and_names_it(
    gremlin: Gremlin,
) -> None:
    # The script loads at profile load but raises when the Run loads it again (the flag
    # file appears between the two): the Run does not start and the error names the
    # script and the reason (06 S10, S12; gripe 22).
    folder = gremlin.folder / "failing"
    folder.mkdir()
    (folder / "helper_mod.py").write_text("VALUE = 1\n", encoding="utf-8")
    (folder / "broken.py").write_text(
        "import pathlib\n"
        "if pathlib.Path(__file__).with_name('fail.flag').exists():\n"
        "    raise RuntimeError('fails at Run')\n",
        encoding="utf-8",
    )
    good = pathlib.Path(__file__).resolve().parent / "scripts" / "uses_sibling.py"
    text = (PROFILES / "script_periodic_macro.xml").read_text(encoding="utf-8")
    start = text.index("        <script ")
    end = text.index("</script>") + len("</script>\n")
    block = text[start:end]
    broken = (
        block.replace("SCRIPT_PATH", str(folder / "broken.py"))
        .replace(
            "5d2e3f4a-6b7c-4d8e-9f0a-1b2c3d4e5f60",
            "6e3f4a5b-7c8d-4e9f-a0b1-2c3d4e5f6071",
        )
        .replace("Periodic macro", "Broken")
    )
    both = text[:start] + block.replace("SCRIPT_PATH", str(good)) + broken + text[end:]
    path = gremlin.folder / "script_failing.xml"
    path.write_text(both, encoding="utf-8")
    gremlin.program.call("run.stop")
    gremlin.program.call("profile.load", path=str(path))
    gremlin.program.call("test.reset")
    # The script starts loading at profile load without anyone waiting: give it time.
    time.sleep(1.0)
    (folder / "fail.flag").write_text("", encoding="utf-8")
    with pytest.raises(ctl.CallError) as info:
        gremlin.program.call("run.start")
    said = str(info.value)
    assert "Script 'broken.py' couldn't load: RuntimeError: fails at Run" in said


def test_a_script_still_failing_at_run_stops_the_run_and_names_it(
    gremlin: Gremlin,
) -> None:
    # Broken when the profile loads and still broken at Run: the Run does not start and
    # the error names the script and the reason (06 S10, S12; gripe 22).
    folder = gremlin.folder / "broken"
    folder.mkdir()
    (folder / "helper_mod_b.py").write_text("VALUE = 1\n", encoding="utf-8")
    (folder / "broken.py").write_text("def (:\n", encoding="utf-8")
    good = pathlib.Path(__file__).resolve().parent / "scripts" / "uses_sibling_b.py"
    text = (PROFILES / "script_periodic_macro.xml").read_text(encoding="utf-8")
    start = text.index("        <script ")
    end = text.index("</script>") + len("</script>\n")
    block = text[start:end]
    broken = (
        block.replace("SCRIPT_PATH", str(folder / "broken.py"))
        .replace(
            "5d2e3f4a-6b7c-4d8e-9f0a-1b2c3d4e5f60",
            "7f4a5b6c-8d9e-4fa0-b1c2-3d4e5f607182",
        )
        .replace("Periodic macro", "Broken")
    )
    both = text[:start] + block.replace("SCRIPT_PATH", str(good)) + broken + text[end:]
    path = gremlin.folder / "script_still_failing.xml"
    path.write_text(both, encoding="utf-8")
    gremlin.program.call("run.stop")
    gremlin.program.call("profile.load", path=str(path))
    gremlin.program.call("test.reset")
    with pytest.raises(ctl.CallError) as info:
        gremlin.program.call("run.start")
    assert "Script 'broken.py' couldn't load: Syntax error" in str(info.value)


def test_a_script_retried_at_run_runs_its_top_level_code_twice(
    gremlin: Gremlin,
) -> None:
    # Failed when the profile loaded, fixed before Run: Python retries it (a run) and
    # then reloads it (a second run).
    import shutil

    folder = gremlin.folder / "counted"
    folder.mkdir()
    script = folder / "counts_runs.py"
    shutil.copy(
        pathlib.Path(__file__).resolve().parent / "scripts" / "counts_runs.py", script
    )
    flag = folder / "fail.flag"
    flag.write_text("", encoding="utf-8")
    text = (PROFILES / "script_periodic_macro.xml").read_text(encoding="utf-8")
    path = gremlin.folder / "script_counted.xml"
    path.write_text(text.replace("SCRIPT_PATH", str(script)), encoding="utf-8")
    gremlin.program.call("run.stop")
    gremlin.program.call("profile.load", path=str(path))
    gremlin.program.call("test.reset")
    time.sleep(1.0)  # its start at profile load ends in the error
    flag.unlink()
    assert gremlin.program.call("run.start") == {"run": "running"}

    runs = folder / "runs.txt"
    _eventually(lambda: runs.exists() and len(runs.read_text()) >= 2, "no second run")
    time.sleep(0.5)
    assert runs.read_text() == "xx"
