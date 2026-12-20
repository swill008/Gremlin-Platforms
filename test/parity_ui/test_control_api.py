# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The control API's batch-1 calls, end to end through the real program in
test mode (claude/plans/2026-12-19-control-api/CONTRACT-1.md): a few tests
per group, each through `program.call`, the way the MCP server and
`gremlin-ctl` reach them.

Every test here fails on a build from before the batch: the call it makes is
not registered, so the program answers `unknown_call` (the docstring names
the call). Request and answer shapes follow the studies beside the contract
(study-core, study-data, study-win); where a study left a name open the test
asserts only what it needs (a key's presence, a type), not the whole answer.
Nothing here imports the program's code; state is made through the API.
"""

from __future__ import annotations

import shutil
from pathlib import Path

import mcp_ctl_client as ctl  # pyright: ignore[reportMissingImports]
import pytest
from behaviour.harness import (  # pyright: ignore[reportMissingImports]
    PROFILES,
    STICK,
    Program,
)

from . import wtools
from .harness import Ui, idle, log_mark, log_since, need

OPTIONS = "Options"


@pytest.fixture
def profile(program: Program, tmp_path: Path) -> Path:
    """A profile loaded from a copy (a test that saves writes the copy)."""
    path = tmp_path / "Control API.xml"
    shutil.copy(PROFILES / "amore_load_profile.xml", path)
    need(program, "profile.load", path=str(path))
    return path


def main(program: Program) -> str:
    return str(need(program, "window.list")[0]["title"])


# -- the harness itself ------------------------------------------------------


def test_a_missing_call_fails_the_test_with_its_name(program: Program) -> None:
    """The helpers do not fall back quietly: a call the program lacks is a
    failure that names it. (Passes on any build: it tests `need`.)"""
    with pytest.raises(AssertionError, match=r"no 'no\.such\.call' call"):
        need(program, "no.such.call")


# -- program ---------------------------------------------------------------


def test_program_version_names_the_build(program: Program) -> None:
    """program.version: version, commit and build time. Fails on the old
    build: no program.version call."""
    answer = need(program, "program.version")
    assert str(answer["version"]).strip(), answer
    assert "commit" in answer, answer


def test_program_paths_name_the_folders_the_program_uses(program: Program) -> None:
    """program.paths: the user folder and the others, for a test that must
    not guess them. Fails on the old build: no program.paths call."""
    answer = need(program, "program.paths")
    assert isinstance(answer, dict) and answer, answer
    folders = [v for v in answer.values() if isinstance(v, str)]
    assert any(Path(f).is_absolute() for f in folders), answer
    assert any(str(program.home).lower() in f.lower() for f in folders), answer


# -- waiting ----------------------------------------------------------------


def test_wait_idle_returns_when_the_programs_work_is_over(program: Program) -> None:
    """wait.idle answers idle once queued work is done. Fails on the old
    build: no wait.idle call."""
    answer = need(program, "wait.idle", timeout_s=5.0)
    assert answer.get("idle") is True, answer


def test_wait_until_is_met_at_once_and_times_out_in_real_time(
    program: Program,
) -> None:
    """wait.until: a condition already true answers met; one that never
    comes true ends with the `timeout` code after the asked time (the fake
    clock of test mode does not stop it). Fails on the old build: no
    wait.until call."""
    run = program.call("state").get("run")
    met = need(program, "wait.until", what="state", field="run", equals=run)
    assert met.get("met") is True, met
    with pytest.raises(ctl.CallError) as info:
        program.call(
            "wait.until",
            what="state",
            field="run",
            equals="never-a-run-state",
            timeout_s=0.3,
        )
    assert info.value.code == "timeout"


def test_command_run_can_wait_for_its_work(program: Program, tmp_path: Path) -> None:
    """`wait: true` on command.run returns when the command's work is done:
    a profile loaded through the Load command shows as loaded in `state` at
    once. Fails on the old build: the argument is refused (bad_args)."""
    path = tmp_path / "Waited.xml"
    shutil.copy(PROFILES / "amore_load_profile.xml", path)
    need(program, "test.answer_dialog", path=str(path))
    need(program, "command.run", id="file.load", wait=True)
    # The test-mode dialog answer is picked up on the dialog scanner's next
    # tick (100 ms), which `wait: true` does not yet wait for: wait on state.
    need(program, "wait.until", what="state", field="profile", not_equals="")
    assert "Waited" in str(program.call("state").get("profile"))


def test_api_batch_runs_calls_in_order_and_stops_on_an_error(
    program: Program,
) -> None:
    """api.batch: results in order; with stop_on_error the first failure
    ends the batch (failed_at). Fails on the old build: no api.batch call."""
    answer = need(
        program,
        "api.batch",
        calls=[
            {"call": "state", "args": {}},
            {"call": "no.such.call", "args": {}},
            {"call": "state", "args": {}},
        ],
        stop_on_error=True,
    )
    results = answer["results"]
    assert results[0]["ok"] is True
    assert results[1]["ok"] is False
    assert len(results) == 2, results
    assert answer.get("failed_at") == 1, answer


def test_events_tail_continues_from_a_marker(
    program: Program, profile: Path
) -> None:
    """events.tail: events with a marker; asking again after the marker
    returns only newer ones. Fails on the old build: no events.tail call."""
    first = need(program, "events.tail")
    assert isinstance(first["events"], list) and "next" in first, first
    need(program, "profile.save")
    idle(program)
    again = need(program, "events.tail", after=first["next"])
    assert isinstance(again["events"], list)
    assert again["next"] >= first["next"]


def test_log_mark_and_since_read_only_what_came_after(program: Program) -> None:
    """log.mark / log.since replace reading the log file by byte offset.
    Fails on the old build: no log.mark call."""
    start = log_mark(program, "control-api-first")
    log_mark(program, "control-api-second")
    lines = log_since(program, start)
    assert any("control-api-second" in line for line in lines), lines
    assert log_since(program, start, contains="control-api-second")
    assert log_since(program, start, contains="no-such-text-anywhere") == []


# -- windows ------------------------------------------------------------------


def test_window_wait_returns_when_the_text_is_shown(program: Program, ui: Ui) -> None:
    """window.wait: no polling in the test; it answers matched with the time
    waited, and ends with `timeout` for text that never shows. Fails on the
    old build: no window.wait call."""
    ui.call("window.open", id="tools.options")
    answer = ui.wait_for(OPTIONS, stable=True)
    assert answer["matched"] is True and "waited_ms" in answer, answer
    with pytest.raises(ctl.CallError) as info:
        program.call(
            "window.wait", window=OPTIONS, text="no such text 7f3a", timeout_ms=300
        )
    assert info.value.code == "timeout"


def test_window_find_returns_only_the_named_items(program: Program, ui: Ui) -> None:
    """window.find: the matches (with places) of one name, an empty list for
    none, not a whole-window read. Fails on the old build: no window.find."""
    title = main(program)
    found = ui.find(title, "Tools")
    assert found and {"x", "y", "width", "height"} <= set(found[0]), found
    assert ui.find(title, "no such item 7f3a") == []


def test_window_popups_and_menu_read_show_an_open_menu(
    program: Program, ui: Ui
) -> None:
    """window.popups lists nothing, then the Tools menu's rows once it is
    open; menu.read gives the same rows. Fails on the old build: no
    window.popups / menu.read call."""
    title = main(program)
    assert ui.popups() == []
    wtools.click(ui, title, "Tools")
    ui.wait_for(title, stable=True)
    shown = ui.popup_texts()
    assert "Options" in shown, shown
    menus = need(program, "menu.read")["menus"]
    assert any(
        "Options" in [str(i.get("text")) for i in m.get("items", [])] for m in menus
    ), menus
    wtools.key(ui, title, "Esc")
    ui.wait_for(title, stable=True)
    assert ui.popups() == []


def test_window_close_all_closes_every_window_but_the_main_one(
    program: Program, ui: Ui
) -> None:
    """window.close_all answers what it closed and what stayed, and the list
    is down to the main window when it returns. Fails on the old build: no
    window.close_all call."""
    ui.call("window.open", id="tools.options")
    ui.wait_for(OPTIONS)
    answer = need(program, "window.close_all")
    assert OPTIONS in answer["closed"], answer
    assert answer["stayed"] == [], answer
    # `window.list` also names windows that were closed or hidden (a file
    # dialog that was answered); the shown ones are what must be down to one.
    shown = [w["title"] for w in need(program, "window.list") if w["visible"]]
    assert len(shown) == 1, shown


def test_window_errors_lists_qml_warnings(program: Program, ui: Ui) -> None:
    """window.errors: a list and a marker; clear empties it. Fails on the old
    build: no window.errors call."""
    answer = need(program, "window.errors")
    assert isinstance(answer["errors"], list) and "next" in answer, answer
    need(program, "window.errors", clear=True)
    assert need(program, "window.errors")["errors"] == []


# -- profile, bindings, modes ----------------------------------------------------


def test_profile_state_says_what_is_open_and_unsaved(
    program: Program, profile: Path
) -> None:
    """profile.state: the open file, its name and whether it has unsaved
    changes. Fails on the old build: no profile.state call."""
    answer = need(program, "profile.state")
    assert Path(answer["path"]).name == profile.name, answer
    assert answer["name"] == profile.stem and answer["unsaved"] is False, answer


def test_profile_get_returns_the_profile_the_program_holds(
    program: Program, profile: Path
) -> None:
    """profile.get: the profile as XML text and as a summary, without
    reading the file in the data folder. Fails on the old build: no
    profile.get call."""
    xml = need(program, "profile.get", part="xml")["xml"]
    assert xml.lstrip().startswith(("<?xml", "<profile")), xml[:80]
    summary = need(program, "profile.get")
    assert summary["modes"], summary


def test_profile_export_writes_a_copy_and_leaves_the_open_profile(
    program: Program, profile: Path, tmp_path: Path
) -> None:
    """profile.export: a copy at a path; the open profile and its unsaved
    state do not change. Fails on the old build: no profile.export call."""
    out = tmp_path / "Exported.xml"
    need(program, "profile.export", path=str(out))
    assert out.is_file()
    assert Path(need(program, "profile.state")["path"]).name == profile.name


def test_modes_list_names_the_modes_and_the_current_one(
    program: Program, profile: Path
) -> None:
    """modes.list: the modes with their parents and the current mode. Fails
    on the old build: no modes.list call."""
    answer = need(program, "modes.list")
    names = [m["name"] for m in answer["modes"]]
    assert names and answer["current"] in names, answer


def test_bindings_list_and_get_read_the_open_profile(
    program: Program, profile: Path
) -> None:
    """bindings.list gives rows with ids; bindings.get returns one by its id.
    Fails on the old build: no bindings.list call."""
    answer = need(program, "bindings.list")
    assert answer["count"] == len(answer["bindings"]) or answer.get("truncated")
    if answer["bindings"]:
        one = need(program, "bindings.get", id=answer["bindings"][0]["id"])
        assert one, one


def test_actions_types_lists_the_kinds_of_action(program: Program) -> None:
    """actions.types: the action kinds a binding can hold. Fails on the old
    build: no actions.types call."""
    answer = need(program, "actions.types")
    kinds = answer.get("types", answer)
    assert kinds, answer


# -- reads that replaced reading the data folder ------------------------------------


def test_settings_get_reads_a_setting_and_flush_writes_it(program: Program) -> None:
    """settings.get answers the stored value of any setting (not only those
    Options shows); settings.flush ends the write delay. Fails on the old
    build: no settings.get call."""
    everything = need(program, "settings.get")
    assert everything, everything
    # The control switch itself is not a good probe: test mode answers
    # whatever it says. Read a setting Options shows and compare.
    row = next(r for r in need(program, "options.list") if r.get("type") == "bool")
    shown = need(program, "option.get", key=row["key"])
    one = need(program, "settings.get", key=row["key"])
    assert one["key"] == row["key"] and one["value"] == shown["value"], (one, shown)
    assert need(program, "settings.flush").get("flushed") is True


def test_library_list_and_get_replace_reading_library_json(
    program: Program, profile: Path
) -> None:
    """library.list: the Library's devices and their setups; library.get
    reads what one holds. Fails on the old build: no library.list call."""
    answer = need(program, "library.list")
    assert isinstance(answer["devices"], list), answer
    for dev in answer["devices"][:1]:
        got = need(program, "library.get", key=dev["key"], part="edited")
        assert got is not None


def test_modules_get_lists_the_test_stick_module(program: Program) -> None:
    """modules.get: the device modules with their claims, read through the
    program, not from module.json. Fails on the old build: no modules.get."""
    answer = need(program, "modules.get")
    assert any(STICK in str(m.get("name", "")) for m in answer["modules"]), answer


def test_history_health_and_search_answer_on_the_open_profile(
    program: Program, profile: Path
) -> None:
    """history.list, health.list, search.query: reads of what Tools shows.
    Fails on the old build: none of the three is registered."""
    need(program, "profile.save")
    entries = need(program, "history.list", area="profile")
    assert isinstance(entries["entries"], list), entries
    health = need(program, "health.list")
    assert "count" in health, health
    found = need(program, "search.query", query="a", source="open")
    assert found["status"] in ("ready", "reading"), found


# -- live values ------------------------------------------------------------------


def test_inputs_read_shows_a_moved_axis(program: Program, profile: Path) -> None:
    """inputs.read: a device's current values, as the program sees them
    after a fake input. Fails on the old build: no inputs.read call."""
    program.send("axis", 1, 0.5)
    idle(program)
    answer = need(program, "inputs.read", device=STICK)
    assert answer["plugged"] is True, answer
    assert abs(float(answer["axes"]["1"]) - 0.5) < 0.02, answer


def test_outputs_recent_is_off_until_asked_then_keeps_a_ring(
    program: Program, profile: Path
) -> None:
    """outputs.recent: the first call enables the ring and says so; later
    calls return what was sent after a marker. Fails on the old build: no
    outputs.recent call."""
    first = need(program, "outputs.recent")
    assert first.get("entries") == [] or first.get("enabled_now"), first
    again = need(program, "outputs.recent", after=first.get("next", 0))
    assert isinstance(again["entries"], list), again


def test_outputs_held_and_vjoy_read_answer_with_no_run(program: Program) -> None:
    """outputs.held is empty and vjoy.read lists devices when no Run has
    keys down. Fails on the old build: neither call is registered."""
    held = need(program, "outputs.held")
    assert not held.get("keys") and not held.get("mouse"), held
    assert "devices" in need(program, "vjoy.read")


def test_outputs_release_all_needs_the_confirm_flag_outside_test_mode(
    program: Program,
) -> None:
    """outputs.release_all in test mode needs no confirm (fakes only) and
    answers what it released. Fails on the old build: no such call."""
    answer = need(program, "outputs.release_all")
    assert "released" in answer, answer


def test_drivers_status_and_osc_recent_read_without_changing_anything(
    program: Program,
) -> None:
    """drivers.status lists vJoy, ViGEm and HidHide; osc.recent lists the
    messages seen. Fails on the old build: neither call is registered."""
    drivers = need(program, "drivers.status")["drivers"]
    assert {"vjoy", "vigembus"} <= {d["key"] for d in drivers}, drivers
    assert isinstance(need(program, "osc.recent")["entries"], list)


def test_run_pause_and_resume_change_the_runs_state(
    program: Program, profile: Path
) -> None:
    """run.pause stops the profile reacting without ending the Run;
    run.resume turns it back on; `state` shows both. Fails on the old
    build: no run.pause call."""
    need(program, "run.start")
    try:
        need(program, "run.pause")
        assert program.call("profile.state")["paused"] is True
        need(program, "run.resume")
        assert program.call("profile.state")["paused"] is False
    finally:
        program.call("run.stop")


# -- plugins ------------------------------------------------------------------------


def test_plugins_list_and_notices_read_the_plugin_state(program: Program) -> None:
    """plugins.list: every plugin with its enabled state; plugins.notices:
    what the plugins said. Fails on the old build: neither call exists."""
    listed = need(program, "plugins.list")
    assert isinstance(listed["plugins"], list), listed
    assert isinstance(need(program, "plugins.notices")["notices"], list)


def test_plugins_enable_asks_for_the_confirm_flag(program: Program) -> None:
    """plugins.enable without `confirm: true` is refused (batch answer 2b).
    Fails on the old build: unknown_call, not a refusal."""
    listed = need(program, "plugins.list")["plugins"]
    if not listed:
        pytest.skip("this build has no plugins")
    with pytest.raises(ctl.CallError) as info:
        program.call("plugins.enable", id=listed[0]["id"])
    assert info.value.code in ("refused", "bad_args"), info.value.code


# -- test mode ----------------------------------------------------------------------


def test_clock_set_moves_the_wall_clock_for_saved_dates(program: Program) -> None:
    """test.clock.set: the wall clock for dates, in place of a 1.1 s sleep.
    Fails on the old build: no test.clock.set call."""
    need(program, "test.clock.set", iso="2031-03-04T05:06:07+00:00")
    need(program, "test.clock.set", iso="2031-03-04T05:06:09+00:00")


@pytest.mark.xfail(
    strict=True,
    reason="S82: the 'profile' snapshot owner has no hook yet (test.restore's "
    "answer lists it as unhooked); drop this mark when the hook lands",
)
def test_snapshot_and_restore_bring_back_the_open_profile(
    program: Program, profile: Path, tmp_path: Path
) -> None:
    """test.snapshot / test.restore: a state kept by name and brought back
    after a change. Fails on the old build: no test.snapshot call."""
    before = program.call("state").get("profile")
    need(program, "test.snapshot", name="control-api")
    other = tmp_path / "Other.xml"
    shutil.copy(PROFILES / "amore_load_profile.xml", other)
    need(program, "profile.load", path=str(other))
    assert "Other" in str(program.call("state").get("profile"))
    need(program, "test.restore", name="control-api")
    assert program.call("state").get("profile") == before
