# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The Device Library's Swap backup and the places of the boxes, end to end
(SWAPBK-E2E; Spec: 16 S97 and 10 S87 as 36 a changes them, 08 S80, S148 and the
answers 36 a and 2a of the user, 2026-12-24 ~17:07 PC clock: "the Swap's automatic
backup puts its boxes back where they were, like a restore. Configurations from
another profile still land as one block, as in your 2a." Restore Import keeps places
either way).

The program in test mode on a test copy, driven only through the control API and the
declared ids (`library.*` of `WindowDeviceLibrary.qml`, `devicePack.*` of
`DialogDevicePack.qml`, `flowEditor.*` of `qml/flow_actions.js`). Nothing here imports
the program's code. The Device Library's own helpers are the ones of
`test/parity_ui/library_helpers.py` and `pack_helpers.py`.

What each test proves, and how it fails on a build without 36 a:

- Swap, then Make Active of the stick's automatic backup (an "autosave" of the Swap):
  the boxes are back where they were. Without 36 a the Library ignores places (10 S87,
  F18.C1), so the boxes land as ONE BLOCK below everything at the left edge.
- A configuration saved under ANOTHER profile, made active here: one block below
  everything (2a). It must not take the places it had in the other profile.
- A Swap backup made under another profile and made active in this one: the same
  one block, not the old places (a place belongs to the plane of its own profile).
- Device Pack import, then Restore Import: the boxes are back where they were (kept
  either way). This one is a guard: it passes on a build before 36 a too, and fails
  on any build whose restore lays the boxes out again.

How the chart is read. Only the seam `chart()`, the same as in test_flow_no_bands.py
(the chart JSON of `nobands-json.md`): world points of `bindings[].place`, no zoom and
no window pixel. Snap to Grid is off in every test, so a place is exact.

Needs:
- NOT YET MERGED (nobands 7954723e5, box/nobands-core, ab37b1908): a Swap's
  automatic backup keeps the places of its
  boxes and Make Active of it puts them back (the places test); the block's landing
  below everything (`Laid::next_row`, `arrival_shift`; box/nobands-core).
- NOT YET BUILT (box/flowread): `window.read` answering the chart JSON as its
  `flowEditor` key (the seam `chart()`).
- NOT YET MERGED (grid, box/grid): `flowEditor.snap.grid {on?}`,
  `flowEditor.grid.size {size}` (13 S169); both are used by `snapped_off`.
- On 2d460a1f1: `flowEditor.box.move`, `flowEditor.show.everything`,
  `library.select`, `library.toggle`, `library.swap`, `library.makeActive`,
  `library.save`, `library.page.target`, `library.page.part`, `library.page.accept`,
  `devicePack.chooseFile`, `devicePack.import`, `devicePack.warn.confirm`,
  `devicePack.restoreImport`, `test.plug`, `test.unplug`.
"""

from __future__ import annotations

import time
import uuid
from collections.abc import Iterator
from contextlib import contextmanager
from pathlib import Path
from typing import Any

import pytest
from parity_ui import library_helpers as lh
from parity_ui import pack_helpers as ph
from parity_ui.harness import POLL_S, WAIT_S, Ui, exit_program, need

from .harness import STICK, STICK_ID, AnotherCopyOpen, Program

EDITOR = "Binding Flow Editor"
OTHER = "Swap Backup Other"  # the second stick
LEFT = 24  # flow_layout::LEFT
UNDER_ROW = 52  # flow_layout::UNDER_ROW (kept, NOBANDS-CONTRACT line 280)

PROFILE = """<?xml version="1.0" ?>
<profile version="17">
    <inputs/>
    <settings>
        <startup-mode>Default</startup-mode>
        <macro-default-delay>0.05</macro-default-delay>
    </settings>
    <library/>
    <modes>
        <mode>Default</mode>
    </modes>
    <scripts/>
    <devices/>
</profile>
"""

# Where the tests put the boxes: the stick's two high up and right (not the laid-out
# places, which are at the left edge), the second stick's far down (the lowest).
PLACES = {"a1": (600, 300), "a2": (600, 500), "b1": (300, 900)}


# -- fixtures -----------------------------------------------------------------


@pytest.fixture(scope="module")
def program(tmp_path_factory: pytest.TempPathFactory) -> Iterator[Program]:
    started = Program(tmp_path_factory.mktemp("swap-backup-home"))
    try:
        try:
            started.start()
        except AnotherCopyOpen as e:
            pytest.skip(str(e))
        yield started
    finally:
        if started.client is not None:
            exit_program(started)
        started.stop()


@pytest.fixture
def ui(program: Program) -> Iterator[Ui]:
    view = Ui(program)
    yield view
    try:
        need(program, "run.stop")
    finally:
        view.close_all()


class Rig:
    """The loaded main profile: the stick's Buttons 1 and 2 and the second stick's
    Button 1 (start ids by name a1, a2, b1), and the second stick's id."""

    def __init__(self, path: Path, starts: dict[str, str], other: str) -> None:
        self.path = path
        self.starts = starts
        self.other = other
        self.tmp = path.parent


def _add(program: Program, device: str, number: int, out: int) -> str:
    need(
        program,
        "bindings.add",
        device=device,
        input={"type": "button", "id": number},
        mode="Default",
        action={
            "type": "map-to-vjoy",
            "settings": {"vjoy-device-id": 1, "vjoy-input-id": out},
        },
    )
    rows = need(
        program,
        "bindings.list",
        device=device,
        input={"type": "button", "id": number},
    )["bindings"]
    assert len(rows) == 1, rows
    return str(rows[0]["id"])


def _load(program: Program, path: Path, text: str) -> None:
    path.write_text(text, encoding="utf-8")
    need(program, "run.stop")
    if need(program, "state").get("unsaved"):
        need(program, "profile.save")
    need(program, "profile.load", path=str(path))


@pytest.fixture
def rig(program: Program, tmp_path: Path) -> Iterator[Rig]:
    """A profile with the stick's Buttons 1 and 2 and the second stick's Button 1."""
    path = tmp_path / "Swap Backup Main.xml"
    _load(program, path, PROFILE)
    plugged = need(
        program, "test.plug", name=OTHER, axes=1, buttons=4, hats=0, settle=True
    )
    other = str(plugged["device"])
    starts = {
        "a1": _add(program, STICK_ID, 1, 1),
        "a2": _add(program, STICK_ID, 2, 2),
        "b1": _add(program, other, 1, 3),
    }
    need(program, "profile.save")
    try:
        yield Rig(path, starts, other)
    finally:
        try:
            need(program, "run.stop")
        finally:
            need(program, "test.unplug", device=other)


# -- the chart (the same seam as test_flow_no_bands.py) -----------------------


def open_editor(ui: Ui, control: str = "button 1") -> str:
    """The editor opened on the stick's `control` (Button 1), then Show Everything."""
    ui.call(
        "window.open",
        id="tools.bindingFlowEditor",
        args={"device": STICK_ID, "control": control, "mode": "Default"},
    )
    deadline = time.monotonic() + WAIT_S
    while True:
        found = [t for t in ui.shown_titles() if EDITOR in t]
        if found:
            title = found[0]
            break
        assert time.monotonic() < deadline, f"no shown window titled '{EDITOR}'"
        time.sleep(POLL_S)
    ui.act(title, "flowEditor.show.everything")
    return title


def chart(ui: Ui, title: str) -> dict[str, Any]:
    """The chart JSON. NOT YET BUILT (box/flowread): `window.read` on the Binding
    Flow Editor answers one `flowEditor` key with it (the user, question 35 a)."""
    answer = ui.call("window.read", window=title)
    assert "flowEditor" in answer, f"no flowEditor chart in the read: {list(answer)}"
    return answer["flowEditor"]


Rect = tuple[int, int, int, int]  # world x, y, width, height


def drawn(ui: Ui, title: str) -> dict[str, Rect]:
    """Every drawn control box, gate, box and central gate from the chart JSON
    (nobands-json.md); a binding is keyed by its start, the others by kind:id."""
    c = chart(ui, title)
    box_w, box_h = c["layout"]["box"]["w"], c["layout"]["box"]["h"]
    out: dict[str, Rect] = {}
    for b in c["bindings"]:
        key = b["start"] or str(b.get("free", "pending"))
        # `control.h` only on a binding (control_json with a binding, chart.rs); a
        # pending or free control box has none, so the box height stands for it.
        high = (b.get("control") or {}).get("h", box_h)
        out[key] = (b["place"]["x"], b["place"]["y"], box_w, high)
        for gate, p in (b.get("gate_places") or {}).items():
            out[f"gate:{b['start']}/{gate}"] = (p["x"], p["y"], box_w, box_h)
    for box in c.get("boxes", []):
        out[f"box:{box['id']}"] = (
            box["place"]["x"],
            box["place"]["y"],
            box_w,
            box.get("h", box_h),  # box_lines::put sets `h` with the lines
        )
    for g in c["central"]:
        out[f"central:{g['id']}"] = (
            g["place"]["x"],
            g["place"]["y"],
            g["size"]["w"],
            g["size"]["h"],
        )
    return out


@contextmanager
def snapped_off(ui: Ui, title: str) -> Iterator[None]:
    """Snap to Grid off, then back to the default (on, 8)."""
    ui.act(title, "flowEditor.snap.grid", on=False)  # NOT YET MERGED: box/grid
    ui.act(title, "flowEditor.grid.size", size="8")  # NOT YET MERGED: box/grid
    try:
        yield
    finally:
        ui.act(title, "flowEditor.snap.grid", on=True)


def move_to(ui: Ui, title: str, start: str, x: int, y: int) -> None:
    moved = ui.act(title, "flowEditor.box.move", box=start, x=x, y=y)
    assert moved["ran"] is True, moved


def start_of(program: Program, device: str, number: int) -> str | None:
    """The start id of the binding of a device's button now, or None."""
    rows = need(
        program,
        "bindings.list",
        device=device,
        input={"type": "button", "id": number},
    )["bindings"]
    assert len(rows) <= 1, rows
    return str(rows[0]["id"]) if rows else None


def places_of(
    ui: Ui, title: str, program: Program, device: str, numbers: tuple[int, ...]
) -> dict[int, tuple[int, int]]:
    """The control boxes' places of a device's buttons, waiting (bounded) until each
    has a binding that is drawn. Show Everything is run again first: the chart is
    made again after a Library change."""
    deadline = time.monotonic() + WAIT_S
    while True:
        ui.act(title, "flowEditor.show.everything")
        now = drawn(ui, title)
        found: dict[int, tuple[int, int]] = {}
        for n in numbers:
            start = start_of(program, device, n)
            if start is not None and start in now:
                found[n] = (now[start][0], now[start][1])
        if len(found) == len(numbers):
            return found
        assert time.monotonic() < deadline, f"not drawn: {numbers}, got {found}"
        time.sleep(POLL_S)


def arrange(ui: Ui, title: str, rig: Rig) -> dict[str, tuple[int, int]]:
    """Moves the three control boxes to PLACES (the second stick's far down); the
    places read back from the chart, which must be what was asked for."""
    for name, (x, y) in PLACES.items():
        move_to(ui, title, rig.starts[name], x, y)
    now = drawn(ui, title)
    got = {n: (now[s][0], now[s][1]) for n, s in rig.starts.items()}
    assert got == PLACES, got
    return got


def lowest_bottom_without(ui: Ui, title: str, leave: set[str]) -> int:
    """The bottom of the lowest drawn item, leaving out the named bindings and their
    gates (the ones a Make Active takes away)."""
    return max(
        y + h
        for key, (_x, y, _w, h) in drawn(ui, title).items()
        if key not in leave and not any(key.startswith(f"gate:{s}/") for s in leave)
    )


def assert_one_block_below(
    arrived: dict[int, tuple[int, int]], below: int, old: dict[int, tuple[int, int]]
) -> None:
    """The arrived control boxes are ONE block below everything: the leftmost at LEFT,
    the topmost at `below + UNDER_ROW`, none above that; none at its old place."""
    assert arrived, "nothing arrived"
    left = min(x for x, _ in arrived.values())
    top = min(y for _, y in arrived.values())
    assert left == LEFT, (left, arrived)
    assert top == below + UNDER_ROW, (top, below, arrived)
    assert not set(arrived.values()) & set(old.values()), (arrived, old)


# -- the Device Library -------------------------------------------------------


def _choices(ui: Ui, action: str) -> list[str]:
    """The choices an open page's action declares (read from the window's actions)."""
    declared = {a["id"]: a for a in ui.actions(lh.LIBRARY)}
    assert action in declared, sorted(declared)
    return [str(c) for c in declared[action]["args"][0]["choices"]]


def swap_with_other(ui: Ui, program: Program) -> None:
    """Pane > Swap with Another Stick…: the other stick, the bindings part ticked,
    Swap. Waits for the page to close."""
    lh.open_library(ui)
    lh.select_device(ui, STICK)
    lh.press_button(ui, "swap")
    lh.wait_page(ui, "swap")
    # Exact (7954723e5): connected_sticks labels a stick by its name (no twin, no description).
    target = [c for c in _choices(ui, "library.page.target") if c == OTHER]
    assert len(target) == 1, target
    ran = ui.act(lh.LIBRARY, "library.page.target", value=target[0])
    assert ran["ran"] is True, ran
    # PART_LABELS in consts.rs gives "Bindings".
    parts = [c for c in _choices_part(ui) if c == "Bindings"]
    assert len(parts) == 1, parts
    ran = ui.act(lh.LIBRARY, "library.page.part", part=parts[0], checked=True)
    assert ran["ran"] is True, ran
    lh.wait_not_shown(ui, "Checking…", "the Swap page's checks")
    lh.press_button(ui, "main")
    lh.wait_page_closed(ui, "swap", WAIT_S * 3)


def _choices_part(ui: Ui) -> list[str]:
    return _choices(ui, "library.page.part")


def swap_backup_key(program: Program, known: set[str]) -> str:
    """The key of the stick's new automatic backup (an autosave not in `known`);
    exactly one, waiting (bounded)."""
    lh.wait_until(
        "the Swap's automatic backup",
        lambda: (
            len(
                [
                    s
                    for s in lh.autosaves(lh.record_of(program, STICK_ID))
                    if s["key"] not in known
                ]
            )
            == 1
        ),
    )
    fresh = [
        s["key"]
        for s in lh.autosaves(lh.record_of(program, STICK_ID))
        if s["key"] not in known
    ]
    return str(fresh[0])


def known_autosaves(program: Program) -> set[str]:
    """The keys of the stick's autosaves so far. Before the first Swap there is no
    autosave and no stored Library record for the stick (10 S72): the empty set."""
    try:
        record = lh.record_of(program, STICK_ID)
    except AssertionError:
        return set()
    return {str(s["key"]) for s in lh.autosaves(record)}


def make_active_autosave(ui: Ui, program: Program, key: str) -> None:
    """Library: the stick's row opened, its Autosaved fold opened, the backup chosen,
    Make Active (the edits question, if it is asked, answered "drop")."""
    lh.open_library(ui)
    dev = lh.select_device(ui, STICK)
    lh.open_fold(ui, dev, key)
    lh.select_setup(ui, dev, key)
    lh.make_active(ui, "drop")


def _buttons_of(program: Program) -> list[int]:
    rows = need(program, "bindings.list", device=STICK_ID)["bindings"]
    return sorted(int(r["input"]["id"]) for r in rows if r["input"]["type"] == "button")


# -- the tests ----------------------------------------------------------------


def test_make_active_of_the_swap_backup_puts_the_boxes_back_at_their_places(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """36 a (16 S97, 10 S87): after a Swap, Make Active of the stick's automatic
    backup puts the stick's two control boxes back at the places they had before the
    Swap (like a restore). Checked: the places before are not the left edge and not
    below everything (so a block would differ); the Swap ran (the stick lost Button 2,
    one backup is new); Make Active ran (Button 2 is back). Fails on a build without
    36 a: the Library ignores places, so Buttons 1 and 2 land as one block at LEFT,
    below the second stick's far-down box, not at (600, 300) and (600, 500)."""
    title = open_editor(ui)
    with snapped_off(ui, title):
        arrange(ui, title, rig)
        before = places_of(ui, title, program, STICK_ID, (1, 2))
        assert before == {1: PLACES["a1"], 2: PLACES["a2"]}, before
        floor = lowest_bottom_without(ui, title, {rig.starts["a1"], rig.starts["a2"]})
        assert min(x for x, _ in before.values()) != LEFT
        assert max(y for _, y in before.values()) < floor + UNDER_ROW

        known = known_autosaves(program)
        swap_with_other(ui, program)
        backup = swap_backup_key(program, known)
        # The Swap ran: the second stick had only Button 1, so the stick has none of 2.
        lh.wait_until("the Swap", lambda: _buttons_of(program) == [1])

        make_active_autosave(ui, program, backup)
        lh.wait_until("the backup's Button 2", lambda: _buttons_of(program) == [1, 2])
        after = places_of(ui, title, program, STICK_ID, (1, 2))
    assert after == before, (after, before)


def test_a_configuration_from_another_profile_lands_as_one_block_below_everything(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """2a, 36 a (10 S87): a configuration of the stick saved while ANOTHER profile was
    open (its Buttons 5 and 6, placed at (700, 200) and (860, 360) there) and made
    active in this profile lands as ONE block: leftmost at LEFT, topmost at the next
    free row below everything that stays (the second stick's far-down box, plus
    UNDER_ROW), and neither box at the place it had in the other profile. Checked:
    the configuration was saved (the stick's record has it), Make Active ran
    (Buttons 5 and 6 are in, 1 and 2 are out). Fails on a build that carries the
    other profile's places over (the boxes at (700, 200) and (860, 360)) or lays
    them out from the top again (the topmost y is not below the second stick's box).
    A guard, not a 36 a test: an "own" configuration never keeps places (`keep_places`
    is for an autosave only), so it also passes on a build before 36 a that has the
    no-bands landing; it guards 2a against the 36 a change leaking into it."""
    other_places = {5: (700, 200), 6: (860, 360)}
    # The other profile: the stick's Buttons 5 and 6, placed; saved as a configuration.
    path = rig.tmp / "Swap Backup Elsewhere.xml"
    _load(program, path, PROFILE)
    e5 = _add(program, STICK_ID, 5, 5)
    e6 = _add(program, STICK_ID, 6, 6)
    need(program, "profile.save")
    title = open_editor(ui)
    with snapped_off(ui, title):
        move_to(ui, title, e5, *other_places[5])
        move_to(ui, title, e6, *other_places[6])
    need(program, "profile.save")
    ui.close_all()
    lh.open_library(ui)
    lh.select_device(ui, STICK)
    name = f"From Elsewhere {uuid.uuid4().hex[:8]}"  # the Library outlives a test
    lh.save_configuration(ui, name)
    saved = lh.key_named(lh.record_of(program, STICK_ID), name)

    # This profile, arranged; the configuration made active.
    need(program, "profile.load", path=str(rig.path))
    ui.close_all()
    # Save Configuration made the "elsewhere" one the stick's ACTIVE configuration,
    # and Make Active is greyed for the active one (WindowDeviceLibrary.qml): save
    # this profile's own configuration first, so that one is the active one.
    lh.open_library(ui)
    lh.select_device(ui, STICK)
    lh.save_configuration(ui, f"Main {uuid.uuid4().hex[:8]}")
    ui.close_all()
    title = open_editor(ui)
    with snapped_off(ui, title):
        arrange(ui, title, rig)
        gone = {rig.starts["a1"], rig.starts["a2"]}
        floor = lowest_bottom_without(ui, title, gone)
        lh.open_library(ui)
        dev = lh.select_device(ui, STICK)
        lh.select_setup(ui, dev, saved)
        lh.make_active(ui, "drop")
        lh.wait_until(
            "the configuration's buttons", lambda: _buttons_of(program) == [5, 6]
        )
        arrived = places_of(ui, title, program, STICK_ID, (5, 6))
    assert_one_block_below(arrived, floor, other_places)


def test_a_swap_backup_made_under_another_profile_lands_as_one_block(
    ui: Ui, program: Program, rig: Rig
) -> None:
    """36 a with 2a: the Swap's backup keeps the places of ITS profile only. Made under
    the main profile (boxes at (600, 300) and (600, 500)), then another profile is
    loaded (the stick's Button 7 and the second stick's Button 1, the second stick's
    box far down) and the backup is made active there: the boxes land as one block
    below everything that stays, not at the main profile's places. Checked: the Swap
    ran and made one new backup; Make Active ran (Buttons 1 and 2 are in, 7 is out).
    EXPECTED TO FAIL on 7954723e5 (reported to main): `keep_places` there is
    `setup.origin == "autosave"` (library_copy/active.rs, plan.rs), with no check of the
    profile the backup was made under, so the old places are applied here. Fails on a
    build whose backup applies its places in any profile: the boxes land
    at (600, 300) and (600, 500), which are not below the second stick's box."""
    title = open_editor(ui)
    with snapped_off(ui, title):
        arrange(ui, title, rig)
        old = places_of(ui, title, program, STICK_ID, (1, 2))
    known = known_autosaves(program)
    swap_with_other(ui, program)
    backup = swap_backup_key(program, known)
    lh.wait_until("the Swap", lambda: _buttons_of(program) == [1])
    ui.close_all()

    path = rig.tmp / "Swap Backup Second Profile.xml"
    _load(program, path, PROFILE)
    seven = _add(program, STICK_ID, 7, 7)
    low = _add(program, rig.other, 1, 3)
    need(program, "profile.save")
    # This profile has the stick's Button 7 only: the editor opens on it (the
    # program refused Button 1 here; unproven that this alone was the cause).
    title = open_editor(ui, "button 7")
    with snapped_off(ui, title):
        move_to(ui, title, seven, 120, 200)
        move_to(ui, title, low, *PLACES["b1"])
        floor = lowest_bottom_without(ui, title, {seven})
        make_active_autosave(ui, program, backup)
        lh.wait_until("the backup's buttons", lambda: _buttons_of(program) == [1, 2])
        arrived = places_of(ui, title, program, STICK_ID, (1, 2))
    assert_one_block_below(arrived, floor, old)


def test_restore_import_keeps_the_places(
    ui: Ui, program: Program, rig: Rig, tmp_path: Path
) -> None:
    """08 S80, S148, 16 S97 (kept either way): Export Device of the stick, move its
    two control boxes, import the file over the stick (Replace), then Restore Import:
    the boxes are back where they were before the import. Checked: the import ran
    ("Replaced ..." and the Restore Import link) and moved them (a block below
    everything, 2a), so the restore is not trivially true; the restore ran
    ("Restored ..."). A guard, not a 36 a test: it passes on a build before 36 a
    too and fails on any build whose Restore Import lays the boxes out again (they
    would be at LEFT, not at (600, 300) and (600, 500))."""
    folders = set(ph.folders(program))
    try:
        ph.open_window(ui)
        ph.choose_device(ui, STICK)
        packed = tmp_path / "swapbk.gmap"
        shown = ph.export_to(ui, program, packed)
        assert shown["text"].startswith("Wrote "), shown
        ui.close(ph.TITLE)

        title = open_editor(ui)
        with snapped_off(ui, title):
            arrange(ui, title, rig)
            before = places_of(ui, title, program, STICK_ID, (1, 2))
            assert before == {1: PLACES["a1"], 2: PLACES["a2"]}, before

            ph.open_window(ui)
            ph.open_file(ui, program, packed)
            ph.press_import(ui)
            ui.act(ph.TITLE, "devicePack.warn.confirm")
            done = ph.wait_message(ui, "the import", lambda m: "Replaced" in m["text"])
            assert done["link"] == "Restore Import", done
            imported = places_of(ui, title, program, STICK_ID, (1, 2))
            assert imported != before, imported  # 2a: the import's block moved them

            ui.act(ph.TITLE, "devicePack.restoreImport")
            ph.wait_message(
                ui, "the restore", lambda m: m["text"].startswith("Restored")
            )
            after = places_of(ui, title, program, STICK_ID, (1, 2))
        assert after == before, (after, before)
    finally:
        ui.close_all()
        ph.restore_seed(program, folders)
