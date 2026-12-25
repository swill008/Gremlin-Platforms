# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The vJoy Viewer / Output View / Auto Mapping Tool complaint (to-do 211,
claude/audits/2026-12-20-vjoy-viewer-complaint/README.md) rebuilt end to
end: the other person's three sticks, four vJoy output modules and profile,
copied at run time from his exported data, then every complaint point read
on the new build through the program's own window calls.

His data is never committed and never run: the files are read as data and
copied into the test program's TEMPORARY user folder (the harness's, never
the real Gremlin Platforms folder). The tests skip with a reason when the
folders below are missing.

Where it lives: the `ui` fixture (window reads) is test/parity_ui's, so this
file is here and not in test/behaviour.

RIG LIMIT (reported, not worked around): test mode provides vJoy 1 only
(native/crates/app/src/test_mode.rs `VJOY_IDS = [1]`). His profile sends to
vJoy 2, 3 and 4, so the tests that need those devices (`needs_vjoys`) skip
with that reason until the rig can provide vJoy 2-4. Everything else (his
sticks, his four output module files, vJoy 1 without a module, Save
Diagnostics, Appearance) runs now.
"""

from __future__ import annotations

import json
import re
import shutil
import xml.etree.ElementTree as ElementTree
import zipfile
from collections.abc import Iterator
from pathlib import Path
from typing import Any

import pytest
from behaviour.harness import (  # pyright: ignore[reportMissingImports]
    AnotherCopyOpen,
    Program,
)

from . import card_helpers as ch
from . import pack_helpers as ph
from . import window_tools as wt
from . import wtools
from .harness import Item, Ui, exit_program, named, need, texts

# His exports, kept for this test on the user's word (2026-12-20); never committed.
TMP = Path("E:/RustBuild/testdata/vjoy-complaint-2026-12-20")
STICKS = TMP / "gmap-2026-12-20"
VJOYS = TMP / "gmap-2026-12-20-vjoy"
BUNDLE = TMP / "diag-2026-12-20-0744"
PROFILE = BUNDLE / "profile" / "New Expanded Test Profile.xml"

pytestmark = pytest.mark.skipif(
    not (STICKS.is_dir() and VJOYS.is_dir() and PROFILE.is_file()),
    reason=(
        f"the other person's exported data is not on this PC "
        f"({STICKS}, {VJOYS}, {BUNDLE})"
    ),
)

# folder in STICKS, shown name, id in his devices.json, (axes, buttons, hats)
SOURCES = {
    "EVO L": (
        "VKBsim_Gladiator_EVO_L",
        "VKBsim Gladiator EVO L",
        "476DE2E0-9D7E-11F1-8001-444553540000",
        (6, 128, 1),
    ),
    "EVO R": (
        "VKBsim_Gladiator_EVO_R",
        "VKBsim Gladiator EVO R",
        "942437C0-215E-11F1-8001-444553540000",
        (8, 128, 1),
    ),
    "S-TECS": (
        "S-TECS_SPACE-L_THROTTLE_MINI_PLUS",
        "S-TECS SPACE-L THROTTLE MINI PLUS",
        "F64D25A0-EFDC-11F0-8011-444553540000",
        (5, 128, 1),
    ),
}
VIEWER = "vJoy Viewer"
AUTO = "Auto Mapping Tool"
SECTION, TITLE, CLAIM = "notClaimedSection", "notClaimedTitle", "claimNotClaimed"
NOT_CLAIMED = "\u26a0 Bound but not claimed, so not sent ({n})"


class Rig:
    """What the fixture made: plugged sticks by short name (id, shown name)."""

    def __init__(self, program: Program) -> None:
        self.program = program
        self.sticks: dict[str, tuple[str, str]] = {}
        self.vjoys_present = False
        self.profile = program.home / "Gremlin Platforms" / "profiles" / "complaint.xml"


def _set_ids(text: str, ids: dict[str, str]) -> str:
    for old, new in ids.items():
        text = re.sub(re.escape(old), new.lower(), text, flags=re.IGNORECASE)
    return text


def _plug_all(program: Program) -> dict[str, tuple[str, str]]:
    found: dict[str, tuple[str, str]] = {}
    for short, (_, shown, _, (axes, buttons, hats)) in SOURCES.items():
        got = program.call(
            "test.plug", name=shown, axes=axes, buttons=buttons, hats=hats, settle=True
        )
        assert got["listed"], got
        found[short] = (str(got["device"]).strip("{}"), shown)
    return found


# His four vJoys, as in his devices.json (id:axes:buttons:hats; 13 S114).
VJOYS_ENV = "1:8:128:1,2:8:52:1,3:8:53:1,4:8:66:1"


UPDATE_TITLE = "Update your files for the Binding Flow Editor"


def _update_files(program: Program) -> None:
    """Answers the program's Update Files window over the private home: the zip of the
    originals goes inside the home, the file is converted and checked, the new files are
    kept (the actions of test/behaviour/test_binding_flow.py)."""
    view = Ui(program)
    title = next(
        (
            str(w["title"])
            for w in need(program, "window.list")
            if UPDATE_TITLE in str(w["title"]) and w.get("visible")
        ),
        None,
    )
    assert title is not None, "no Update Files window at the start"
    view.act(title, "convert.chooseZip", path=str(program.home / "originals.zip"))
    view.act(title, "convert.saveZipAndConvert")
    view.wait_for(title, text="converted and checked", timeout_s=60.0)
    view.act(title, "convert.keepThem")
    view.wait_for(title, gone=True)


@pytest.fixture(scope="module")
def program(tmp_path_factory: pytest.TempPathFactory) -> Iterator[Program]:
    """This file's program only: started with his four vJoys (the other files keep
    the default rig)."""
    with pytest.MonkeyPatch.context() as patch:
        patch.setenv("GREMLIN_TEST_VJOYS", VJOYS_ENV)
        started = Program(tmp_path_factory.mktemp("complaint-home"))
        try:
            # His profile is in the old file layout, which the program refuses
            # ("This file uses the old layout. Update it to open it."). The copy goes into
            # this private home before the start, so the program's own Update Files window
            # shows at the start; it is answered with the window's own declared actions.
            # The originals under TMP are only read.
            found = started.home / "Gremlin Platforms" / "profiles"
            found.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(PROFILE, found / "complaint.xml")
            try:
                started.start()
            except AnotherCopyOpen as e:
                pytest.skip(str(e))
            _update_files(started)
            yield started
        finally:
            if started.client is not None:
                exit_program(started)
            started.stop()


@pytest.fixture(scope="module")
def rig(program: Program) -> Iterator[Rig]:
    """His sticks plugged in, his module files copied in (sticks bound to the
    plugged ids, the four vJoy output modules as exported), then his profile
    with the stick ids swapped for the plugged ones, loaded and running when
    the vJoy devices exist."""
    made = Rig(program)
    made.sticks = _plug_all(program)
    ids: dict[str, str] = {}
    root = ph.modules(program)
    for short, (folder, shown, his_id, _) in SOURCES.items():
        new_id = made.sticks[short][0]
        ids[his_id] = new_id
        doc = json.loads((STICKS / folder / "module.json").read_text(encoding="utf-8"))
        doc["boundGuidLocal"] = "{" + new_id.upper() + "}"
        target = root / shown
        target.mkdir(parents=True, exist_ok=True)
        (target / "device.json").write_text(
            json.dumps({"format": 1, "id": ph.device_hex(new_id), "name": shown}),
            encoding="utf-8",
        )
        (target / "module.json").write_text(json.dumps(doc, indent=2), encoding="utf-8")
    for n in (1, 2, 3, 4):
        target = root / f"vJoy {n}"
        target.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(VJOYS / f"vjoy{n}" / "module.json", target / "module.json")
    program.call("devices.rescan")
    names = [str(d.get("name", "")) for d in program.call("devices.info")["devices"]]
    made.vjoys_present = sum("vJoy" in n for n in names) >= 4
    # The private copy, already converted by the Update Files window (see `program`).
    made.profile.write_text(
        _set_ids(made.profile.read_text(encoding="utf-8"), ids), encoding="utf-8"
    )
    if made.vjoys_present:
        program.call("profile.load", path=str(made.profile))
        program.call("run.start")
        program.call("modes.switch", mode="Run", wait=True)
    yield made


@pytest.fixture
def needs_vjoys(rig: Rig) -> Rig:
    if not rig.vjoys_present:
        pytest.skip(
            "test mode provides vJoy 1 only (test_mode.rs VJOY_IDS); his profile "
            "sends to vJoy 2, 3 and 4, so this point can't be rebuilt yet"
        )
    return rig


@pytest.fixture
def ui_clean(ui: Ui, rig: Rig) -> Iterator[Ui]:
    # An Output View left open by the test before replaces Home: go back to it.
    main = ch.main_title(rig.program)
    if ui.find(main, "outputAppearanceButton"):
        ui.call("command.run", id="view.home")
        ui.wait_for(main, item="statusCard")
    yield ui
    ui.close_all()


# what the profile says (read as data) -------------------------------------------------


def _held_mode(rig: Rig, short: str, button: int = 5) -> str:
    """The mode the profile's Change Mode on this stick's button holds."""
    sid = rig.sticks[short][0].lower()
    tree = ElementTree.parse(rig.profile).getroot()
    actions = {a.get("id"): a for a in tree.iter("action")}
    for inp in tree.iter("input"):
        if (inp.findtext("device-id") or "").lower() != sid:
            continue
        if inp.findtext("input-type") != "button" or inp.findtext("input-id") != str(
            button
        ):
            continue
        for leaf_id in (c.get("to") for c in inp.iter("connect")):
            leaf = actions.get(leaf_id)
            if leaf is not None and leaf.get("type") == "change-mode":
                value = leaf.find("./target-mode/property/value")
                assert value is not None
                return str(value.text)
    raise AssertionError(f"no Change Mode on {short} button {button}")


def _card(items: list[Item], short: str) -> list[Item]:
    """The viewer items of one device's card: from its title to the next card's."""
    shown = SOURCES[short][1]
    titles = [
        i
        for i, it in enumerate(items)
        if str(it.get("text", "")).strip() in {s[1] for s in SOURCES.values()}
    ]
    for pos, start in enumerate(titles):
        if str(items[start].get("text", "")).strip() == shown:
            end = titles[pos + 1] if pos + 1 < len(titles) else len(items)
            return items[start:end]
    raise AssertionError(f"no card for {shown}: {texts(items)}")


def _chips(items: list[Item]) -> list[tuple[str, str]]:
    lefts = [i["text"] for i in items if i.get("name") == "chipLeftText"]
    rights = [i["text"] for i in items if i.get("name") == "chipRightText"]
    return list(zip(lefts, rights, strict=False))


def _open_viewer(ui: Ui) -> None:
    # The profile starts in "Last Active": always begin from Run.
    ui.program.call("modes.switch", mode="Run", wait=True)
    ui.open("tools.vjoyViewer", VIEWER)
    ui.wait_for(VIEWER, item="vjoyViewerChip")


def _hold(program: Program, short: str, button: int, down: bool) -> None:
    program.call(
        "test.send_input",
        device=SOURCES[short][1],
        kind="button",
        id=button,
        value=down,
    )


# 1. the vJoy Viewer -------------------------------------------------------------------


def test_run_card_names_the_mode_and_the_run_targets(
    needs_vjoys: Rig, ui_clean: Ui
) -> None:
    # Fails on the old viewer: no mode badge, only the first target of every mode.
    _open_viewer(ui_clean)
    card = _card(ui_clean.read(VIEWER), "EVO R")
    assert any("Mode: Run" in str(i.get("text", "")) for i in card), texts(card)
    axis_out = [str(i["text"]) for i in card if i.get("name") == "vjoyViewerAxisOutput"]
    assert axis_out and all("vJoy 3" in t for t in axis_out), axis_out


def test_holding_the_extra_button_shows_extra_and_slider_one(
    needs_vjoys: Rig, ui_clean: Ui
) -> None:
    # Fails on the old viewer: axis 2 kept showing its Run target (Y) whatever the mode.
    rig = needs_vjoys
    holder = next(s for s in ("EVO R", "EVO L") if _held_mode(rig, s) == "Extra")
    _open_viewer(ui_clean)
    _hold(rig.program, holder, 5, True)
    try:
        ui_clean.wait_for(VIEWER, text="Mode: Extra (held)")
        card = _card(ui_clean.read(VIEWER), "EVO R")
        outputs = [
            str(i["text"]) for i in card if i.get("name") == "vjoyViewerAxisOutput"
        ]
        assert any("vJoy 3" in t and "S1" in t for t in outputs), outputs
    finally:
        _hold(rig.program, holder, 5, False)


def test_holding_the_power_button_shows_the_v2_30_to_49_chips(
    needs_vjoys: Rig, ui_clean: Ui
) -> None:
    # Fails on the old viewer: the chips kept reading the Run targets ("v3 n").
    rig = needs_vjoys
    holder = next(s for s in ("EVO R", "EVO L") if _held_mode(rig, s) == "Power")
    _open_viewer(ui_clean)
    _hold(rig.program, holder, 5, True)
    try:
        ui_clean.wait_for(VIEWER, text="Mode: Power (held)")
        rights = {r for _, r in _chips(_card(ui_clean.read(VIEWER), "EVO R"))}
        wanted = {f"v2 {n}" for n in range(30, 50)}
        assert wanted <= rights, sorted(wanted - rights)
    finally:
        _hold(rig.program, holder, 5, False)


def test_a_change_mode_chip_names_the_target_mode_and_hats_have_a_row(
    needs_vjoys: Rig, ui_clean: Ui
) -> None:
    # Fails on the old viewer: no row for a Change Mode and no Mapped hats section.
    rig = needs_vjoys
    _open_viewer(ui_clean)
    card = _card(ui_clean.read(VIEWER), "EVO R")
    target = _held_mode(rig, "EVO R")
    assert target in {r for _, r in _chips(card)}, _chips(card)
    assert any(i.get("text") == "Mapped hats" for i in card), texts(card)
    assert any(i.get("name") == "vjoyViewerHatOutput" for i in card)


# 2. the Output View -------------------------------------------------------------------


def _open_output_view(ui: Ui, program: Program, name: str) -> str:
    """The card's own "Output View" link (a click on the card's picture opens
    nothing)."""
    main = ch.main_title(program)
    ch.wait_card(ui, program, name)
    ui.act(main, "home.card.outputView", row=name)
    ui.wait_for(main, item="outputAppearanceButton")
    return main


def _claim_path(program: Program, n: int) -> Path:
    return ph.modules(program) / f"vJoy {n}" / "module.json"


@pytest.mark.parametrize("n", [2, 3])
def test_everything_he_claimed_is_claimed(
    needs_vjoys: Rig, ui_clean: Ui, n: int
) -> None:
    # Fails on the old view: nothing to show; here: no not-claimed section for
    # a full claim.
    program = needs_vjoys.program
    main = _open_output_view(ui_clean, program, f"vJoy {n}")
    ui_clean.wait_for(main, stable=True)
    assert named(wt.rows(ui_clean, main), SECTION) is None


def test_unclaiming_button_30_shows_the_section_and_claim_puts_it_back_in_history(
    needs_vjoys: Rig, ui_clean: Ui
) -> None:
    # Fails on the old view: no "Bound but not claimed" section and no Claim button.
    program = needs_vjoys.program
    path = _claim_path(program, 2)
    original = path.read_text(encoding="utf-8")
    doc = json.loads(original)
    doc["claim"]["buttons"] = [b for b in doc["claim"]["buttons"] if b != 30]
    path.write_text(json.dumps(doc, indent=2), encoding="utf-8")
    try:
        program.call("profile.load", path=str(needs_vjoys.profile))
        program.call("run.start")
        before = len(program.call("history.list")["entries"])
        main = _open_output_view(ui_clean, program, "vJoy 2")
        ui_clean.wait_for(main, item=SECTION)
        title = named(wt.rows(ui_clean, main), TITLE)
        assert title is not None and str(title["text"]).startswith(
            "\u26a0 Bound but not claimed"
        )
        assert NOT_CLAIMED.format(n=1) in str(title["text"])
        ui_clean.act(main, "outputView.claim")
        ui_clean.wait_for(main, item=SECTION, gone=True)
        assert 30 in json.loads(path.read_text(encoding="utf-8"))["claim"]["buttons"]
        ui_clean.idle()
        assert len(program.call("history.list")["entries"]) == before + 1
    finally:
        path.write_text(original, encoding="utf-8")


# 3. the Home vJoy card ----------------------------------------------------------------


def test_vjoy_1_without_a_module_and_nothing_sending_is_grey_no_output_module_yet(
    rig: Rig, ui_clean: Ui
) -> None:
    # Fails on the old card: it said nothing about a missing module.
    program = rig.program
    path = _claim_path(program, 1)
    original = path.read_text(encoding="utf-8")
    path.unlink()
    try:
        # A file removed outside the program is not noticed by the cards
        # (03 S127); the module files notice is what makes them read it again;
        # loading the profile does that.
        program.call("profile.load", path=str(rig.profile))
        program.call("run.start")
        ui_clean.wait_for(ch.main_title(program), text="No output module yet")
        assert not any(
            t.startswith("\u00b7") for t in ch.card_texts(ui_clean, program, "vJoy 1")
        )
    finally:
        path.write_text(original, encoding="utf-8")


# 4. the Auto Mapping Tool -------------------------------------------------------------


def test_the_auto_mapping_output_list_has_every_vjoy_also_one_without_a_module(
    rig: Rig, ui_clean: Ui
) -> None:
    # Fails on the old tool: the list held only vJoy devices that had an output
    # module file.
    program = rig.program
    path = _claim_path(program, 1)
    original = path.read_text(encoding="utf-8")
    path.unlink()
    try:
        ui_clean.idle()
        ui_clean.open("tools.autoMappingTool", AUTO)
        seen = texts(wtools.read(ui_clean, AUTO))
        for n in range(1, 5 if rig.vjoys_present else 2):
            assert any(f"vJoy {n}" in t for t in seen), (n, seen)
    finally:
        path.write_text(original, encoding="utf-8")


# 5. Save Diagnostics ------------------------------------------------------------------


def program_history(program: Program) -> list[Any]:
    """History's entries now (a fresh test home has none, and then the zip has
    no History file)."""
    return list(program.call("history.list")["entries"])


def test_the_diagnostics_zip_holds_modules_exports_history_and_the_vjoy_report(
    rig: Rig, tmp_path: Path
) -> None:
    # Fails on the old bundle: no module files, exports, history or vJoy report.
    answer: dict[str, Any] = rig.program.call(
        "support.bundle", name=f"{tmp_path.name}.zip"[-60:]
    )
    with zipfile.ZipFile(Path(answer["path"])) as zf:
        names = zf.namelist()
    assert any(re.fullmatch(r"modules/[^/]+/module\.json", n) for n in names), names
    assert any(n.startswith("exports/") and n.endswith(".gmap") for n in names), names
    if program_history(rig.program):
        assert any("history" in n.lower() for n in names), names
    assert "vjoy-report.txt" in names, names


# 6. no Button style -------------------------------------------------------------------


def test_the_output_view_has_no_button_style_choice(rig: Rig, ui_clean: Ui) -> None:
    # Fails on the old view: Tile / LED + number / Compact.
    program = rig.program
    main = _open_output_view(ui_clean, program, "vJoy 1")
    ui_clean.wait_for(main, item="outputAppearanceButton")
    if not ui_clean.find(main, "Output View \u2014 Appearance"):
        ui_clean.act(main, "main.outputAppearance.toggle")
    ui_clean.wait_for(main, text="Output View \u2014 Appearance")
    shown = [str(i.get("text", "")) for i in wt.rows(ui_clean, main)]
    for word in ("Button style", "LED + number", "Compact"):
        assert word not in shown
