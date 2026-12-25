# vJoy Viewer / Home vJoy card / Output View shots on the OTHER PERSON'S setup (to-do 211, BUILT 2026-12-20).
# Uses test_vjoy_viewer_complaint.py's rig (his 3 sticks + 4 vJoys via GREMLIN_TEST_VJOYS, profile), which reads
# E:/RustBuild/testdata/vjoy-complaint-2026-12-20 (kept, never committed). Skips when that folder is gone.
# NOT RUN. Pictures: claude/audits/2026-12-20-vjoy-viewer-complaint/mockups/*.png (crops of cards, not windows).
import json
import os
import time
from pathlib import Path

import pytest
from parity_ui import card_helpers as ch
from parity_ui import wtools
from parity_ui.test_vjoy_viewer_complaint import (  # noqa: F401  (fixtures by name)
    PROFILE, STICKS, VIEWER, VJOYS, Rig, SECTION, _claim_path, _held_mode, _hold, _open_output_view,
    _open_viewer, needs_vjoys, program, rig, ui_clean,
)
from parity_ui.conftest import ui  # noqa: F401  (the fixture ui_clean builds on)

pytestmark = pytest.mark.skipif(not (STICKS.is_dir() and VJOYS.is_dir() and PROFILE.is_file()), reason="his data is not on this PC")
OUT = Path(os.environ.get("PICCMP_OUT", "E:/RustBuild/tmp/piccmp-run"))
W, H = int(os.environ.get("PICCMP_W", "2000")), int(os.environ.get("PICCMP_H", "1200"))


def shot(ui, title, name):
    OUT.mkdir(parents=True, exist_ok=True)
    try:
        wtools.resize(ui, title, W, H)
    except Exception:
        pass
    time.sleep(1.0)
    ui.screenshot(title, str(OUT / name))


def test_viewer_run(needs_vjoys, ui_clean):                  # V1 mode-normal, V13 (q9 row kept dimmed in Run), V18 all-recommended-run, G66 long names (approx.)
    _open_viewer(ui_clean)
    shot(ui_clean, VIEWER, "VJ-viewer-run.png")


def test_viewer_extra_held(needs_vjoys, ui_clean):           # V3 mode-held, V5 with trigger, V12 hats+mode chip, V14 lit in Extra, V19
    rig = needs_vjoys
    holder = next(s for s in ("EVO R", "EVO L") if _held_mode(rig, s) == "Extra")
    _open_viewer(ui_clean)
    _hold(rig.program, holder, 5, True)
    try:
        ui_clean.wait_for(VIEWER, text="Mode: Extra (held)")
        shot(ui_clean, VIEWER, "VJ-viewer-extra-held.png")
    finally:
        _hold(rig.program, holder, 5, False)


def test_viewer_power_held(needs_vjoys, ui_clean):           # V17 his setup, EVO L button 5 holds Power
    rig = needs_vjoys
    holder = next(s for s in ("EVO R", "EVO L") if _held_mode(rig, s) == "Power")
    _open_viewer(ui_clean)
    _hold(rig.program, holder, 5, True)
    try:
        ui_clean.wait_for(VIEWER, text="Mode: Power (held)")
        shot(ui_clean, VIEWER, "VJ-viewer-power-held.png")
    finally:
        _hold(rig.program, holder, 5, False)


def test_home_vjoy_cards(rig, ui_clean):                      # V8 not claimed (vJoy 2), V9 no module (vJoy 2 fed), V10 no module unused (vJoy 1)
    program = rig.program
    main = ch.main_title(program)
    p2, p1 = _claim_path(program, 2), _claim_path(program, 1)
    o2, o1 = p2.read_text(encoding="utf-8"), p1.read_text(encoding="utf-8")
    try:
        # V10: vJoy 1, no module, nothing sending (as test_vjoy_1_without_a_module...)
        p1.unlink()
        program.call("profile.load", path=str(rig.profile)); program.call("run.start")
        ui_clean.wait_for(main, text="No output module yet")
        shot(ui_clean, main, "VJ-home-V10-no-module-unused.png")
        p1.write_text(o1, encoding="utf-8")
        # V9: vJoy 2 is fed by the profile: take its module away
        p2.unlink()
        program.call("profile.load", path=str(rig.profile)); program.call("run.start")
        ui_clean.idle()
        shot(ui_clean, main, "VJ-home-V9-no-module-fed.png")
        # V8: vJoy 2 module without button 30 claimed
        doc = json.loads(o2); doc["claim"]["buttons"] = [b for b in doc["claim"]["buttons"] if b != 30]
        p2.write_text(json.dumps(doc, indent=2), encoding="utf-8")
        program.call("profile.load", path=str(rig.profile)); program.call("run.start")
        ui_clean.idle()
        shot(ui_clean, main, "VJ-home-V8-not-claimed.png")
    finally:
        p1.write_text(o1, encoding="utf-8"); p2.write_text(o2, encoding="utf-8")
        program.call("profile.load", path=str(rig.profile)); program.call("run.start")


def test_output_view_not_claimed(needs_vjoys, ui_clean):     # V11 (button 30 of vJoy 2 unclaimed)
    program = needs_vjoys.program
    path = _claim_path(program, 2)
    original = path.read_text(encoding="utf-8")
    doc = json.loads(original); doc["claim"]["buttons"] = [b for b in doc["claim"]["buttons"] if b != 30]
    path.write_text(json.dumps(doc, indent=2), encoding="utf-8")
    try:
        program.call("profile.load", path=str(needs_vjoys.profile)); program.call("run.start")
        main = _open_output_view(ui_clean, program, "vJoy 2")
        ui_clean.wait_for(main, item=SECTION)
        shot(ui_clean, main, "VJ-output-view-V11-not-claimed.png")
    finally:
        path.write_text(original, encoding="utf-8")
