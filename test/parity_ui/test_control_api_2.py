# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The control API's batch-2 calls (Tier 2), end to end through the real
program in test mode (claude/plans/2026-12-19-control-api/CONTRACT-2.md and
the studies study2-diag, study2-dev, study2-data): a few tests per group,
each through `program.call`.

Every test fails on a build from before batch 2: the call it makes is not
registered, so `need` fails with "no '<call>' call" (each docstring names the
call). Where a study left a name open the test asserts only what it needs (a
key's presence, a type). Argument and reply names the studies did not settle
are constants below, so the lead fixes them in one place after the batch
build. Nothing here imports the program's code.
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

from .harness import idle, need

# -- guessed names (fix here after the build) ------------------------------------------

OPTION = "global/general/check-for-updates"  # a boolean option, exposed
TRACE_ROWS = {"window": True}  # trace.set `rows` (study2-diag 1.)
PING_MAIN_KEY = "main"  # program.ping reply: {main: {answered, ms}}
BUNDLE_FILES_KEY = "files"  # support.bundle reply: names in the zip
PROFILE_IN_ZIP = "profile"  # a zip name containing this means a profile
SSM_TITLE = "Screen Saver Mode"  # its window; the switch is `ssmEnabled`
SSM_ACTIONS = ("start", "cancel")  # ssm.test `action`
PACK_DEVICE = STICK  # device.export `device`
NEW_MODE = "Batch Two Mode"
RENAMED_MODE = "Batch Two Renamed"
LIBRARY_COPY_ARGS = {"source": "no-such-configuration", "target": "no-such-device"}


@pytest.fixture
def profile(program: Program, tmp_path: Path) -> Path:
    """A profile loaded from a copy (a test that saves writes the copy)."""
    path = tmp_path / "Control API 2.xml"
    shutil.copy(PROFILES / "amore_load_profile.xml", path)
    if need(program, "profile.state")["unsaved"]:
        # profile.load refuses over unsaved changes (13 S20); an earlier test left some.
        need(program, "profile.save", wait=True)
    need(program, "profile.load", path=str(path))
    return path


def refused(program: Program, call: str, /, **args: object) -> ctl.CallError:
    """The error a call is refused with (not unknown_call, which `need` makes
    a failure that names the missing call)."""
    with pytest.raises(ctl.CallError) as info:
        need(program, call, **args)
    assert info.value.code != "unknown_call", call
    return info.value


# -- diagnostics -----------------------------------------------------------------------


def test_trace_set_then_read_follows_a_running_line_number(program: Program) -> None:
    """trace.set ticks a row, trace.read answers lines with a cursor (`next`)
    that a second read continues from, and writes no History line (13a).
    Fails on the old build: neither call is registered."""
    need(program, "trace.set", rows=TRACE_ROWS)
    controls = need(program, "trace.controls")
    assert "rows" in controls and "devices" in controls, controls
    first = need(program, "trace.read")
    assert isinstance(first["lines"], list) and "next" in first, first
    again = need(program, "trace.read", after=first["next"])
    assert isinstance(again["lines"], list) and again["next"] >= first["next"]


def test_trace_set_refuses_a_number_out_of_range(program: Program) -> None:
    """trace.set validates before it applies: axis_rate 0 is bad_args and the
    old value stays. Fails on the old build: unknown call."""
    before = need(program, "trace.controls")["axis_rate"]
    assert refused(program, "trace.set", axis_rate=0).code == "bad_args"
    assert need(program, "trace.controls")["axis_rate"] == before


def test_perf_response_says_whether_anything_is_measured(program: Program) -> None:
    """perf.response: Response Times as data, with `measuring` so an empty
    list is not mistaken for "fast". Fails on the old build: no call."""
    answer = need(program, "perf.response")
    assert isinstance(answer["measuring"], bool), answer
    assert isinstance(answer["steps"], list), answer


def test_threads_list_and_ping_tell_busy_from_dead(program: Program) -> None:
    """threads.list names the program's threads with the input and window
    beats; program.ping answers from the main loop with a time. Fails on the
    old build: neither call is registered."""
    threads = need(program, "threads.list")
    assert threads["count"] == len(threads["threads"]) and threads["threads"], threads
    assert "input" in threads and "window" in threads, threads
    ping = need(program, "program.ping")
    assert ping["ok"] is True, ping
    assert ping[PING_MAIN_KEY]["answered"] is True, ping


def test_updates_status_and_whatsnew_read_without_a_check(program: Program) -> None:
    """updates.status reads the phase without checking or installing (and
    stays out of the network in test mode); whatsnew.list lists versions and
    whatsnew.get an unknown one is not_found. Fails on the old build: none of
    the three is registered."""
    status = need(program, "updates.status")
    assert "version" in status and "phase" in status, status
    listed = need(program, "whatsnew.list")
    assert isinstance(listed["versions"], list) and "total" in listed, listed
    assert refused(program, "whatsnew.get", version="99.99.99").code == "not_found"
    assert refused(program, "whatsnew.get", version="0.0.0-none").code == "bad_args"


def test_support_bundle_writes_a_zip_and_never_over_a_file(
    program: Program, tmp_path: Path
) -> None:
    """support.bundle writes the diagnostics zip at a path (without the
    profile) and a second call to the same path is refused (10a). Fails on
    the old build: no support.bundle call."""
    name = f"{tmp_path.name}.zip"[-60:]
    answer = need(program, "support.bundle", name=name)
    path = Path(answer["path"])
    assert path.is_file() and path.name == name and answer["bytes"] > 0, answer
    assert answer["profile_included"] is False, answer
    names = [str(n).lower() for n in answer[BUNDLE_FILES_KEY]]
    # history/profile.jsonl is the History log of profile changes (a diagnostics part
    # that exists once an earlier test changed the profile), not the profile file.
    kept = [n for n in names if not n.startswith("history/")]
    assert not any(PROFILE_IN_ZIP in n or n.endswith(".xml") for n in kept), kept
    assert refused(program, "support.bundle", name=name).code == "refused"


def test_support_bundle_with_the_profile_needs_confirm(
    program: Program, profile: Path, tmp_path: Path
) -> None:
    """include_profile without confirm: true is refused and writes nothing;
    with it the zip says the profile is in (10a). Fails on the old build."""
    name = f"p-{tmp_path.name}.zip"[-60:]
    err = refused(program, "support.bundle", name=name, include_profile=True)
    assert err.code in ("refused", "bad_args"), err.code
    answer = need(
        program, "support.bundle", name=name, include_profile=True, confirm=True
    )
    assert answer["profile_included"] is True and Path(answer["path"]).is_file(), answer


# -- options and Help ------------------------------------------------------------------


def test_options_changed_lists_an_option_with_its_default(program: Program) -> None:
    """options.changed: after option.set to the other value the option is
    listed with its stored value and its default, and setting it back removes
    it (the config Entry keeps its default, 11a). Fails on the old build: no
    options.changed call."""
    old = need(program, "option.get", key=OPTION)["value"]
    try:
        need(program, "option.set", key=OPTION, value=not old)
        rows = {r["key"]: r for r in need(program, "options.changed")["changed"]}
        assert OPTION in rows, rows
        assert rows[OPTION]["value"] == (not old) and rows[OPTION]["default"] == old
    finally:
        need(program, "option.set", key=OPTION, value=old)
    again = {r["key"] for r in need(program, "options.changed")["changed"]}
    assert OPTION not in again, again


def test_help_search_finds_a_topic_and_help_get_reads_it(program: Program) -> None:
    """help.search answers topics with snippets (no bodies); help.get gives
    one topic's text (12a, from the real QML book). Fails on the old build:
    no help.search call."""
    found = need(program, "help.search", text="profile")
    topics = found.get("topics", found.get("results"))
    assert topics, found
    topic_id = topics[0]["id"]
    one = need(program, "help.get", topic=topic_id)
    assert str(one.get("body", one.get("text", ""))).strip(), one
    assert refused(program, "help.get", topic="no-such-topic-7f3a").code == "not_found"


# -- devices ---------------------------------------------------------------------------


def test_claims_list_names_the_test_stick(program: Program) -> None:
    """claims.list: each input device with its claims, plus the outputs.
    Fails on the old build: no claims.list call."""
    answer = need(program, "claims.list")
    assert any(STICK in str(d.get("device", "")) for d in answer["inputs"]), answer
    assert "outputs" in answer, answer


def test_devices_info_and_rescan_read_the_device_list(program: Program) -> None:
    """devices.info: one row per device with its names and ids;
    devices.rescan re-reads the list and reports it. Fails on the old build:
    neither call is registered."""
    info = need(program, "devices.info")
    assert any(STICK in str(d.get("name", "")) for d in info["devices"]), info
    assert isinstance(need(program, "devices.rescan"), dict)


def test_hidhide_state_reads_and_changes_nothing(program: Program) -> None:
    """hidhide.state is a read of the driver and the saved setup (5a); no
    call changes HidHide. Fails on the old build: no hidhide.state call."""
    state = need(program, "hidhide.state")
    assert "installed" in state and "in_use" in state, state
    assert need(program, "hidhide.state") == state


def test_ssm_status_reads_and_ssm_test_runs_in_test_mode(program: Program) -> None:
    """ssm.status answers the Screen Saver Mode status in both modes;
    ssm.test (registered in test mode only, 7a) starts and cancels the test
    on the fake layer. Fails on the old build: neither call is registered."""
    status = need(program, "ssm.status")
    assert "status" in status, status
    # Screen Saver Mode is off in a fresh test home and its switch is not an Options
    # key (see the next test), so the sequence cannot start: refused, not unknown.
    assert (
        refused(program, "ssm.test", action=SSM_ACTIONS[0], seconds=60).code
        == "refused"
    )
    assert need(program, "ssm.test", action=SSM_ACTIONS[1])["action"] == SSM_ACTIONS[1]


def test_ssm_test_runs_after_the_window_switch_turns_it_on(program: Program) -> None:
    """Screen Saver Mode's switch is not an Options setting (13 S19), so
    ssm.test's refusal names the window's own switch; clicking it makes the
    test start."""
    assert "window.click" in str(refused(program, "ssm.test", action=SSM_ACTIONS[0]))
    need(program, "window.open", id="tools.screenSaverMode")
    need(program, "window.click", window=SSM_TITLE, at="ssmEnabled")
    try:
        started = need(program, "ssm.test", action=SSM_ACTIONS[0], seconds=60)
        assert started["action"] == SSM_ACTIONS[0], started
        need(program, "ssm.test", action=SSM_ACTIONS[1])
    finally:
        need(program, "window.click", window=SSM_TITLE, at="ssmEnabled")


def test_calibration_set_stages_and_save_writes(program: Program) -> None:
    """calibration.get lists axes; set stages one without writing; save writes
    it, and get shows it saved (8a). Fails on the old build: no
    calibration.get call."""
    got = need(program, "calibration.get", device=STICK)
    assert got["axes"], got
    axis = got["axes"][0]["axis"]
    need(
        program,
        "calibration.set",
        device=STICK,
        axis=axis,
        low=-30000,
        high=30000,
        with_center=False,
    )
    need(program, "calibration.save", device=STICK, axis=axis)
    after = need(program, "calibration.get", device=STICK, axis=axis)
    assert after["axes"][0]["saved"] is True, after


# -- device packs and Library ----------------------------------------------------------


def test_device_export_then_import_preview_changes_nothing(
    program: Program, profile: Path, tmp_path: Path
) -> None:
    """device.export writes a pack and refuses to replace it; device.import
    without confirm only previews (1a): the open profile stays unchanged.
    Fails on the old build: neither call is registered."""
    pack = tmp_path / "Stick.gmap"
    out = need(program, "device.export", device=PACK_DEVICE, path=str(pack))
    assert pack.is_file() and out["bytes"] > 0, out
    # 13 S105: an existing file is refused without overwrite (the test below checks it).
    sibling = (
        tmp_path / "StickPlain"
    )  # no .gmap typed: the export window's own ask applies
    need(program, "device.export", device=PACK_DEVICE, path=str(sibling))
    assert refused(program, "device.export", device=PACK_DEVICE, path=str(sibling)).code
    unsaved = need(program, "profile.state")["unsaved"]
    preview = need(program, "device.import", path=str(pack))
    assert preview.get("applied") is False or "plan" in preview, preview
    assert need(program, "profile.state")["unsaved"] == unsaved


def test_device_export_refuses_an_existing_gmap_path(
    program: Program, tmp_path: Path
) -> None:
    """S105: an existing file is refused unless overwrite: true."""
    pack = tmp_path / "Again.gmap"
    need(program, "device.export", device=PACK_DEVICE, path=str(pack))
    assert refused(program, "device.export", device=PACK_DEVICE, path=str(pack))


def test_library_copy_without_confirm_is_a_preview_or_a_refusal(
    program: Program,
) -> None:
    """library.copy with no confirm never writes: unknown keys are not_found,
    and no Library undo step appears (1a). Fails on the old build: no
    library.copy call."""
    before = need(program, "undo.list").get("library", [])
    err = refused(program, "library.copy", **LIBRARY_COPY_ARGS)
    assert err.code in ("not_found", "bad_args", "refused"), err.code
    assert need(program, "undo.list").get("library", []) == before


# -- profile parts ---------------------------------------------------------------------


def test_profile_settings_set_then_undo(program: Program, profile: Path) -> None:
    """profile.settings reads the Startup Mode and macro delay; set changes
    the macro delay as one Undo step and `undo` brings it back. Fails on the
    old build: no profile.settings call."""
    first = need(program, "profile.settings")
    assert "startup_mode" in first and "macro_delay" in first, first
    new = 0.25 if first["macro_delay"] != 0.25 else 0.5
    need(program, "profile.settings", set={"macro_delay": new})
    assert need(program, "profile.settings")["macro_delay"] == new
    need(program, "undo")
    assert need(program, "profile.settings")["macro_delay"] == first["macro_delay"]


def test_profile_settings_refuses_an_unknown_startup_mode(
    program: Program, profile: Path
) -> None:
    """A Startup Mode that is not a mode is bad_args, not silently Last
    Active. Fails on the old build: no profile.settings call."""
    err = refused(program, "profile.settings", set={"startup_mode": "No Such Mode"})
    assert err.code == "bad_args", err.code


def test_modes_add_rename_remove_and_undo(program: Program, profile: Path) -> None:
    """modes.add / rename / remove each change modes.list; remove of an empty
    mode needs no confirm; undo {scope: modes} brings the removed one back
    (4a). Fails on the old build: none of the three is registered."""

    def names() -> list[str]:
        return [m["name"] for m in need(program, "modes.list")["modes"]]

    need(program, "modes.add", name=NEW_MODE)
    assert NEW_MODE in names()
    need(program, "modes.rename", mode=NEW_MODE, name=RENAMED_MODE)
    assert RENAMED_MODE in names() and NEW_MODE not in names()
    need(program, "modes.remove", mode=RENAMED_MODE)
    assert RENAMED_MODE not in names()
    need(program, "undo", scope="modes")
    assert RENAMED_MODE in names()


def test_modes_remove_with_bindings_needs_confirm(
    program: Program, profile: Path
) -> None:
    """Removing a mode that holds bindings without confirm: true is refused
    and the mode stays (4a). Fails on the old build: no modes.remove call."""
    rows = need(program, "bindings.list")["bindings"]
    if not rows:
        pytest.skip("the test profile has no bindings")
    mode = rows[0].get("mode")
    need(program, "modes.add", name=NEW_MODE)  # a second mode, so one can go
    before = [m["name"] for m in need(program, "modes.list")["modes"]]
    if len(before) < 2 or not mode:
        pytest.skip("needs a second mode to remove")
    err = refused(program, "modes.remove", mode=mode)
    assert err.code in ("refused", "bad_args"), err.code
    assert [m["name"] for m in need(program, "modes.list")["modes"]] == before


def test_scripts_list_reads_and_add_needs_confirm(
    program: Program, profile: Path, tmp_path: Path
) -> None:
    """scripts.list answers a list; scripts.set add without confirm: true is
    refused (2a). Fails on the old build: neither call is registered."""
    assert isinstance(need(program, "scripts.list")["scripts"], list)
    script = tmp_path / "noop.py"
    script.write_text("# nothing\n", encoding="utf-8")
    err = refused(program, "scripts.set", add=str(script))
    assert err.code in ("refused", "bad_args"), err.code


# -- Logical Device and Xbox -----------------------------------------------------------


def test_logical_and_xbox_reads_plug_nothing(program: Program) -> None:
    """logical.read lists the Logical Device's controls; xbox.pads lists pads
    and the driver; xbox.read of pad 1 answers, and the pad list is the same
    after (the read never plugs a pad). Fails on the old build: none of the
    three is registered."""
    assert isinstance(need(program, "logical.read")["controls"], list)
    pads = need(program, "xbox.pads")
    assert pads["count"] >= 1, pads  # the driver is drivers.status' (D6)
    read = need(program, "xbox.read", pad=1)
    assert "plugged" in read, read
    assert need(program, "xbox.pads")["pads"] == pads["pads"]
    assert refused(program, "xbox.read", pad=99).code == "bad_args"


# -- the two closed back doors (6a) ----------------------------------------------------


@pytest.mark.skip(
    reason="6a refuses these outside test mode only; this suite runs in test "
    "mode, where they are allowed. Covered by the spec (13-control-api) and "
    "the Rust tests of ctl_calls."
)
def test_hidhide_saved_setup_and_displays_off_are_refused_outside_test_mode() -> None:
    """option.set of HidHide's saved setup and command.run of "Turn displays
    off now" are refused through the API outside test mode."""


def test_idle_after_all(program: Program) -> None:
    """The program is still answering after every call above (a refused call
    leaves it as it was). Fails on the old build only through `wait.idle`'s
    batch-1 requirement."""
    idle(program)
    assert need(program, "program.ping")["ok"] is True
