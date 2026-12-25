# Trial 9 picture compare shots (PICFIX, 2026-12-24). Scratch only, never the repo.
# Runs after test_piccmp_stage1.py in the "stage1" mode of run_picture_compare.sh (same OUT folder, own program).
# The deployed exe is started ONLY through test/behaviour/harness.py Program via test_piccmp_stage1._start
# (test mode via --test-home, Qt offscreen, temp USERPROFILE under PICCMP_HOME_ROOT on E:, marker, real-data guard).
#
# Two kinds of test, told apart by name (piccmp_verdict.py reads the names):
#   test_s2_*  Stage 2 pictures 09 (insert flow), 10 (save flow), 11 (Action Library window). Strict on every deploy.
#   test_t9_*  NEEDS T9: the two approved no-bands pictures (mock-1, mock-2, question 13 "approved", ~16:08 by
#              the file's clock) and the shots for the user's eyes (Show Only a Mode, View/Insert menus, one mode).
#              Frames, no bands and Show Only a Mode are on no deploy before trial 9, so on an older deploy these
#              fail with a message that starts "NEEDS T9:"; the verdict counts that as expected only with
#              --allow-needs T9 (the smoke). On the trial 9 deploy they are strict like the rest.
# Each test takes its shot first where the window can show it, then checks what it must show, so a NEEDS T9
# failure still leaves the shot to look at (except the frame shots: no frame, no shot).
# Ids: flowEditor.frame.add/select/delete (pf9/t9c qml/flow_frames.js), flowEditor.show.mode/allModes
# (pf9/modeqml), flowEditor.flow.save/insert, insert.cancel, message.save/cancel, tools.actionLibrary,
# actionLibrary.select (pf9/t9wn); call shapes as box/e2e test_flow_frames.py, test_binding_flow_make_flows.py,
# test_action_library.py. Outputs: vJoy 1 (and vJoy 9 for the warning box, never run) and Key F24 only.
import json
import re
import sys
import time
from pathlib import Path

import pytest
from parity_ui import wtools
from parity_ui.harness import Ui

# pytest 9 imports this file as pictures.test_piccmp_t9 (no sys.path entry for its folder), so the folder goes on
# sys.path here; the stage1 module runs in its own pytest process, so importing it again is harmless.
sys.path.insert(0, str(Path(__file__).resolve().parent))
import test_piccmp_stage1 as s1  # noqa: E402
from test_piccmp_stage1 import EDITOR, EMPTY_V17, OUT, TAG, TMP, W, H, boxes, c, editor_title, menu, rows_of, shot, vj

FX: dict = {}
GLAD_R = "VKBsim Gladiator EVO R"
LIBRARY = "Action Library"
MINE_NAME = "Short toggles, long repeats"
BOX_W, BOX_H, PAD = 160, 56, 24


@pytest.fixture(scope="module")
def program():
    home = TMP / (TAG + "-t9-" + time.strftime("%H%M%S"))
    home.mkdir(parents=True)
    p = s1._start(home)
    FX["main"] = p
    yield p
    FX["s1_call_errors"] = s1.FX.get("errors", [])
    try:
        (OUT / "t9-notes.json").write_text(json.dumps({k: v for k, v in FX.items() if k != "main"},
                                                      indent=1, ensure_ascii=False, default=str), encoding="utf-8")
    finally:
        s1._end(p)


@pytest.fixture
def ui(program):
    return Ui(program)


# ---------- helpers ----------

def needs(cond, what):
    assert cond, "NEEDS T9: " + what


def chart(ui, t):
    """The editor's chart JSON (window.read's `flowEditor` key, box/flowread, question 35 a), or {}."""
    try:
        a = ui.call("window.read", window=t)
    except Exception as e:  # noqa: BLE001
        FX.setdefault("errors", []).append(f"chart read: {e}")
        return {}
    return dict(a.get("flowEditor") or {}) if isinstance(a, dict) else {}


def item_names(ui, t):
    try:
        return [str(i.get("name", "")) for i in ui.call("window.read", window=t, details=True)["items"]]
    except Exception:  # noqa: BLE001
        return []


def save_json(name, data):
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / name).write_text(json.dumps(data, indent=1, ensure_ascii=False, default=str), encoding="utf-8")


def rects(ch):
    """Every drawn place in the chart JSON as (x, y, w, h) world points (nobands-json.md shape, read loosely)."""
    lay = (ch.get("layout") or {}).get("box") or {}
    bw, bh = int(lay.get("w", BOX_W)), int(lay.get("h", BOX_H))
    out = []

    def walk(v):
        if isinstance(v, dict):
            pl = v.get("place")
            if isinstance(pl, dict) and isinstance(pl.get("x"), (int, float)) and isinstance(pl.get("y"), (int, float)):
                size = v.get("size") if isinstance(v.get("size"), dict) else {}
                w = v.get("w") or size.get("w") or bw
                h = v.get("h") or (v.get("control") or {}).get("h") or size.get("h") or bh
                out.append((int(pl["x"]), int(pl["y"]), int(w), int(h)))
            gp = v.get("gate_places")
            if isinstance(gp, dict):
                for p in gp.values():
                    if isinstance(p, dict) and "x" in p and "y" in p:
                        out.append((int(p["x"]), int(p["y"]), bw, bh))
            for k, x in v.items():
                if k not in ("place", "gate_places", "layout", "bounds"):
                    walk(x)
        elif isinstance(v, list):
            for x in v:
                walk(x)

    walk(ch)
    return out


def tags(ch):
    return [b.get("tag") for b in ch.get("bindings", []) if isinstance(b, dict)]


def open_editor(p, ui, device, control, mode="Default"):
    c(p, "window.open", id="tools.bindingFlowEditor", args={"device": device, "control": control, "mode": mode})
    t = editor_title(p)
    wtools.resize(ui, t, W, H)
    time.sleep(0.5)
    return t


def new_windows(p, before):
    return [w["title"] for w in p.call("window.list") if w.get("visible") and w["title"] not in before]


def shoot_extra(p, ui, before, name):
    """A box that opened as its own window, shot alone when the API can address it (best effort, not a pair)."""
    for extra in new_windows(p, before):
        try:
            shot(ui, extra, name, size=None)
        except Exception as e:  # noqa: BLE001
            FX.setdefault("extra_windows", []).append(f"{extra}: {e}")


def visible_titles(p):
    return [w["title"] for w in p.call("window.list") if w.get("visible")]


def start_of(p, device, button, mode):
    for r in rows_of(p, device):
        if r["mode"] == mode and r["input"]["type"] == "button" and r["input"]["id"] == button:
            return r["id"]
    return None


def write_claims(p, name, device, axes, buttons, hats):
    hexid = device.replace("-", "").upper()
    base = p.home / "Gremlin Platforms" / "modules" / name
    base.mkdir(parents=True, exist_ok=True)
    (base / "device.json").write_text(json.dumps({"format": 1, "id": hexid, "name": name}), encoding="utf-8")
    (base / "module.json").write_text(json.dumps({
        "kind": "control.hardware", "device": name, "direction": "source", "boundGuidLocal": hexid,
        "claim": {"buttons": list(range(1, buttons + 1)), "axes": list(range(1, axes + 1)),
                  "hats": list(range(1, hats + 1)), "keys": []}, "nodes": []}, indent=2), encoding="utf-8")


def imported_flow(folder: Path, name: str) -> Path:
    """One imported flow file in the shape the build saves (a Mine file read back in the debug run, 18:16):
    Smart Toggle -> Map to vJoy on vJoy 4, which no test home has, so inserting it opens Before you insert
    ("vJoy 4 isn't on this PC", picture 09 legend 2). Built-in Mode shift does not ask (debug run: inserted at once)."""
    def prop(t, n, v):
        return f'<property type="{t}"><name>{n}</name><value>{v}</value></property>'
    text = ('<?xml version="1.0" ?><gremlin-flow format="1" program="2.0.7">'
            f"<name>{name}</name><description>In mode Landing, a short press toggles vJoy 4 Button 1 (made on another PC).</description>"
            "<level>advanced</level><origin>imported</origin><saved>1766534400</saved>"
            '<open-end n="1" to="b0"/><boxes>'
            # TRACE11 item 4: picture 09's 3 boxes; the first tests the mode Landing, which no test profile has,
            # so Before you insert shows "It tests the mode Landing ..." with Create ticked (16 S196).
            '<action id="b0" type="condition"><condition>' + prop("string", "condition-type", "current_mode")
            + '<modes><mode>Landing</mode></modes></condition><connect id="c0" point="true" to="b1"/></action>'
            '<action id="b1" type="smart-toggle">' + prop("float", "delay", "0.5")
            + prop("string", "action-label", "Smart Toggle") + prop("activation-mode", "activation-mode", "disallowed")
            + '<connect id="c1" point="out" to="b2"/></action>'
            '<action id="b2" type="map-to-vjoy">' + prop("int", "vjoy-device-id", "4") + prop("int", "vjoy-input-id", "1")
            + prop("input_type", "vjoy-input-type", "button") + prop("bool", "button-inverted", "False")
            + prop("string", "action-label", "Map to vJoy") + prop("activation-mode", "activation-mode", "both")
            + "</action></boxes></gremlin-flow>")
    path = folder / f"{name}.gflow"
    path.write_text(text, encoding="utf-8")
    return path


# ---------- the fixture: Gladiator R Button 1 as in mock-1, T.16000M as in pictures 09 / 10 ----------

def test_a_fixture(program, ui):
    p = program
    prof = p.home / "Gremlin Platforms" / "profiles" / "piccmp t9.xml"
    prof.parent.mkdir(parents=True, exist_ok=True)
    prof.write_text(EMPTY_V17, encoding="utf-8")
    c(p, "profile.load", path=str(prof))
    FX["profile"] = str(prof)
    FX["t16"] = c(p, "test.plug", name="T.16000M", axes=4, buttons=16, hats=1, settle=True)["device"]
    c(p, "test.plug", name="VKBSim NXT SEM THQ FSM.GA", axes=3, buttons=56, hats=0, settle=True)
    c(p, "test.plug", name="VKBsim Gladiator EVO OT L", axes=6, buttons=29, hats=1, settle=True)
    FX["glad"] = c(p, "test.plug", name=GLAD_R, axes=6, buttons=29, hats=1, settle=True)["device"]
    # Module Setup claims for every device: without them the editor answers "No control button 1 on VKBsim Gladiator
    # EVO R." (debug run 18:16), so the Claim gate reads "claimed: ..." where mock-1 says "not claimed" (EXPECTED-DIFFS).
    write_claims(p, "T.16000M", FX["t16"], 4, 16, 1)
    write_claims(p, GLAD_R, FX["glad"], 6, 29, 1)
    # the imported flow of pictures 09 and 11, written before the editor or the library first reads the folder
    paths = p.call("test.paths")
    FX["library_folder"] = paths.get("actionLibrary", "")
    assert FX["library_folder"], ("test.paths names no actionLibrary folder", sorted(paths))
    Path(FX["library_folder"]).mkdir(parents=True, exist_ok=True)
    imported_flow(Path(FX["library_folder"]), "Toggle by mode")
    time.sleep(1.5)
    c(p, "wait.idle", timeout_s=10)
    c(p, "modes.add", name="Combat", parent="Default")
    g = FX["glad"]
    # mock-1: Button 1 -> Map to vJoy, and a second path Tempo (500 ms) short -> Change Mode (Default),
    # long -> Map to vJoy on vJoy 9 (not on this PC: the warning box). vJoy 1 stands for the mock's vJoy 2.
    # One binding whose start forks (the mock's "2" on the Claim gate): Map to vJoy first, then Tempo from the same
    # start (debug run 18:18: a second bindings.add drew a second control box instead).
    tempo = {"type": "tempo", "settings": {"threshold": 0.5, "activate-on": "press"}}
    c(p, "bindings.add", device=g, input={"type": "button", "id": 1}, mode="Default", action=vj("button", 1))
    st = start_of(p, g, 1, "Default")
    t = c(p, "bindings.connect", **{"from": st, "point": "out", "action": tempo}) if st else None
    FX["mock1_fork"] = t is not None
    if t is None:
        t = c(p, "bindings.add", device=g, input={"type": "button", "id": 1}, mode="Default", action=tempo)
    if t:
        # Change Mode has no 'target-mode' setting in the API (smoke 18:21: "it has: change-type, action-label,
        # activation-mode"); left at its default it reads "Switch to Default", the mock's "Default".
        c(p, "bindings.connect", **{"from": t["box"], "point": "short", "action": {"type": "change-mode"}})
        far = c(p, "bindings.connect", **{"from": t["box"], "point": "long",
                                          "action": {"type": "map-to-vjoy",
                                                     "settings": {"vjoy-device-id": 9, "vjoy-input-id": 30,
                                                                  "vjoy-input-type": "button"}}})
        FX["mock1_vjoy9"] = far is not None
        if far is None:   # debug run 18:18: refused; the warning box is then not reproduced (EXPECTED-DIFFS)
            c(p, "bindings.connect", **{"from": t["box"], "point": "long", "action": vj("button", 30)})
    # Combat's own Button 2 on Gladiator R (the whole-device shot: tags Default and Combat on separate rows)
    c(p, "bindings.add", device=g, input={"type": "button", "id": 2}, mode="Combat", action=vj("button", 2))
    # T.16000M: the picture-03/10 paths (Tempo on Button 3 with Smart Toggle / Wait / Key, Condition on 2, X axis, Combat 4)
    s1.build_paths(p, FX["t16"], 3, 2, 1, combat_btn=4, loop=False)
    c(p, "profile.save")
    FX["glad_rows"] = rows_of(p, g)
    save_json("t9-fixture-bindings.json",
              {d: [p.call("bindings.get", id=r["id"]) for r in rows_of(p, FX[d])] for d in ("glad", "t16")})
    assert len([r for r in FX["glad_rows"] if r["input"]["id"] == 1]) >= 1, FX["glad_rows"]
    assert rows_of(p, FX["t16"]), "no T.16000M bindings were made"


# ---------- Stage 2: pictures 10 (save flow), 09 (insert flow), 11 (Action Library window) ----------

def test_s2_10_save_flow(program, ui):
    """Picture 10: five boxes selected, the Save as Flow box (Name, Description, Level, Saved to, open end), and the
    clash question (Replace / Keep Both / Cancel, 16 S183). Mine already holds one flow (legend 4)."""
    p = program
    t = open_editor(p, ui, FX["t16"], "button 3")
    c(p, "action.run", window=t, action="flowEditor.setup.select", args={"row": FX["t16"] + "/"})
    time.sleep(0.8)
    got = boxes(p, FX["t16"], "button", 3)
    ids = [b for k, v in got.items() if k not in ("start", "conns") for b in v]
    FX["s2_10_boxes"] = got
    assert ids, got
    # one saved first, so Mine (1) shows in the docked panel and the second Save asks about the name
    for i, b in enumerate(ids):
        c(p, "action.run", window=t, action="flowEditor.select.box", args={"box": b, "add": i > 0})
    first = c(p, "action.run", window=t, action="flowEditor.flow.save", args={"name": MINE_NAME})
    FX["s2_10_first_save"] = first
    assert first and first.get("ran") is True, first
    for i, b in enumerate(ids):
        c(p, "action.run", window=t, action="flowEditor.select.box", args={"box": b, "add": i > 0})
    before = visible_titles(p)
    opened = c(p, "action.run", window=t, action="flowEditor.flow.save")       # no name: the box opens (Name filled)
    FX["s2_10_open"] = opened
    time.sleep(1.0)
    FX["s2_10_actions"] = [a["id"] for a in ui.actions(t)]
    try:
        shot(ui, t, "S2-10-save-flow.png", popups=True)
        shoot_extra(p, ui, before, "S2-10-save-flow-box-alone.png")
        assert "message.save" in FX["s2_10_actions"], ("the Save as Flow box did not open", opened)
    finally:
        c(p, "action.run", window=t, action="message.cancel")
        time.sleep(0.5)
    # the clash: the same name again asks (Replace / Keep Both / Cancel)
    for i, b in enumerate(ids):
        c(p, "action.run", window=t, action="flowEditor.select.box", args={"box": b, "add": i > 0})
    asked = c(p, "action.run", window=t, action="flowEditor.flow.save", args={"name": MINE_NAME})
    FX["s2_10_clash"] = asked
    time.sleep(0.8)
    try:
        shot(ui, t, "S2-10b-save-flow-clash.png", popups=True)
        assert asked and asked.get("asked"), ("no clash question", asked)
    finally:
        for _ in range(2):
            ids_now = [a["id"] for a in ui.actions(t)]
            if "message.cancel" not in ids_now:
                break
            c(p, "action.run", window=t, action="message.cancel")
            time.sleep(0.4)


def test_s2_09_insert_flow(program, ui):
    """Picture 09: the imported flow "Toggle by mode" dropped on Combat's Button 4 lands at once on the chart
    (G3, 16 S194-S196: the Before you insert box is gone; the insert uses its defaults, one Undo step)."""
    p = program
    t = editor_title(p)
    c(p, "action.run", window=t, action="flowEditor.setup.select", args={"row": FX["t16"] + "/"})
    time.sleep(0.6)
    onto = start_of(p, FX["t16"], 4, "Combat")
    FX["s2_09_onto"] = onto
    assert onto, rows_of(p, FX["t16"])
    before = visible_titles(p)
    asked = c(p, "action.run", window=t, action="flowEditor.flow.insert", args={"item": "Toggle by mode", "onto": onto})
    FX["s2_09_insert"] = asked
    time.sleep(1.0)
    try:
        shot(ui, t, "S2-09-insert-flow.png", popups=True)
        shoot_extra(p, ui, before, "S2-09-insert-flow-box-alone.png")
        res = (asked or {}).get("result") if isinstance(asked, dict) else None
        said = json.dumps(asked)
        assert "Before you insert" not in said, ("the Before you insert box is gone (G3)", asked, res)
        assert isinstance(res, dict) and res.get("boxes"), ("the flow did not land on the chart at once", asked, res)
    finally:
        c(p, "action.run", window=t, action="flowEditor.undo")  # one step takes the insert back
        time.sleep(0.5)


def test_s2_11_action_library_window(program, ui):
    """Picture 11: the Action Library window, four folding groups (Plain actions, Built-in flows, Mine, Imported),
    Find, Show, Level, Fits, Import Flow...; a built-in selected shows its four text parts and Use in Flow Editor."""
    p = program
    c(p, "window.open", id="tools.actionLibrary")
    deadline = time.monotonic() + 15
    lib = None
    while time.monotonic() < deadline and lib is None:
        lib = next((x for x in visible_titles(p) if LIBRARY in x and EDITOR not in x), None)
        time.sleep(0.2)
    assert lib, ("the Action Library window did not open", visible_titles(p))
    FX["s2_11_title"] = lib
    FX["s2_11_actions"] = [a["id"] for a in ui.actions(lib)]
    sel = c(p, "action.run", window=lib, action="actionLibrary.select", args={"row": "Hold to repeat a key"})
    FX["s2_11_select"] = sel
    time.sleep(0.8)
    try:
        shot(ui, lib, "S2-11-action-library-window.png")
        shown = " | ".join(str(i.get("text", "")) for i in ui.read(lib))
        FX["s2_11_texts"] = shown[:3000]
        # the state the picture needs (groups, the selected built-in's text parts); the buttons are compared by eye
        for want in ("Built-in flows", "Mine (1)", "Imported (1)", "Hold to repeat a key", "What it does",
                     "Where to use it", "How it flows"):
            assert want in shown, (want, shown[:1500])
        FX["s2_11_use_in_flow_editor"] = "Use in Flow Editor" in shown
        print("S2-11 FINDING: 'Use in Flow Editor' shown:", FX["s2_11_use_in_flow_editor"])
    finally:
        c(p, "window.close", window=lib)
        time.sleep(0.4)
    # the second way in (legend 1): Open Library from the editor's docked panel, on the row
    t = editor_title(p)
    c(p, "action.run", window=t, action="flowEditor.library.open", args={"row": "Hold to repeat a key"})
    time.sleep(1.0)
    lib = next((x for x in visible_titles(p) if LIBRARY in x and EDITOR not in x), None)
    if lib:
        try:
            shot(ui, lib, "S2-11b-action-library-from-editor.png")
            FX["s2_11b_use_in_flow_editor"] = "Use in Flow Editor" in " | ".join(str(i.get("text", "")) for i in ui.read(lib))
            print("S2-11b FINDING: 'Use in Flow Editor' shown:", FX["s2_11b_use_in_flow_editor"])
        finally:
            c(p, "window.close", window=lib)
            time.sleep(0.4)


# ---------- NEEDS T9: the approved no-bands pictures and the shots for the user's eyes ----------

def test_t9_1_no_bands_grid_tag(program, ui):
    """mock-1: no mode band or lane title; the Mapping Editor's grid and rulers; the mode tag "Default" above the
    control box (2+ modes; answer 38 a: just the mode's name); Setup and Action Library docked; Stopped."""
    p = program
    t = open_editor(p, ui, FX["glad"], "button 1")
    FX["editor_title"] = t
    shot(ui, t, "T9-1-no-bands-grid-tag.png")
    ch = chart(ui, t)
    save_json("T9-1-chart.json", ch)
    names = item_names(ui, t)
    FX["t9_1_lane_items"] = [n for n in names if n.startswith("flowLane")][:10]
    needs(ch, "window.read has no flowEditor chart (box/flowread)")
    needs("lanes" not in ch and not FX["t9_1_lane_items"], f"the chart still has bands: lanes={'lanes' in ch}, "
                                                           f"items={FX['t9_1_lane_items']}")
    needs("Default" in tags(ch), f"no mode tag 'Default' on the control box: tags={tags(ch)}")


def test_t9_2_labelled_frame(program, ui):
    """mock-2: a labelled frame "Throttle" drawn round every box of the chart, selected (8 handles, label tab)."""
    p = program
    t = editor_title(p)
    c(p, "action.run", window=t, action="flowEditor.show.control", args={"device": FX["glad"], "control": "button 1",
                                                                          "mode": "Default"})
    time.sleep(0.5)
    ch = chart(ui, t)
    rs = rects(ch)
    FX["t9_2_rects"] = rs
    if rs:
        x0, y0 = min(r[0] for r in rs) - PAD, min(r[1] for r in rs) - PAD
        x1, y1 = max(r[0] + r[2] for r in rs) + PAD, max(r[1] + r[3] for r in rs) + PAD
    else:
        x0, y0, x1, y1 = 0, 0, 1300, 400
    ids = {a["id"] for a in ui.actions(t)}
    needs("flowEditor.frame.add" in ids, "the editor declares no flowEditor.frame.add (pf9/frames)")
    added = c(p, "action.run", window=t, action="flowEditor.frame.add",
              args={"x": x0, "y": y0, "width": x1 - x0, "height": y1 - y0, "label": "Throttle"})
    FX["t9_2_add"] = added
    needs(added and added.get("ran") is True, f"flowEditor.frame.add did not run: {added}")
    frame = str(added["result"]["frame"])
    FX["frame"] = frame
    sel = c(p, "action.run", window=t, action="flowEditor.frame.select", args={"frame": frame})
    FX["t9_2_select"] = sel
    time.sleep(0.6)
    shot(ui, t, "T9-2-labelled-frame.png")
    labels = [str(i.get("text", "")) for i in ui.call("window.read", window=t, details=True)["items"]
              if i.get("name") == "flowFrameLabel"]
    FX["t9_2_labels"] = labels
    needs("Throttle" in labels, f"no frame label 'Throttle' drawn: {labels}")


def test_t9_2b_frame_with_show_only_a_mode(program, ui):
    """For the user's eyes (no picture): View > Show Only a Mode > Combat with the frame on the chart: the frame
    stays normal, the other modes are dimmed (answers 24 a, 28 a); status bar " · Combat only, other modes dimmed"."""
    p = program
    t = editor_title(p)
    try:
        c(p, "action.run", window=t, action="flowEditor.setup.select", args={"row": FX["glad"] + "/"})
        time.sleep(0.5)
        ids = {a["id"] for a in ui.actions(t)}
        needs("flowEditor.show.mode" in ids, "the editor declares no flowEditor.show.mode (pf9/modeqml)")
        needs(FX.get("frame"), "no frame was drawn (test_t9_2)")
        r = c(p, "action.run", window=t, action="flowEditor.show.mode", args={"mode": "Combat"})
        FX["t9_2b_show_mode"] = r
        time.sleep(0.8)
        shot(ui, t, "T9-2b-frame-show-only-combat.png")
        shown = " | ".join(str(i.get("text", "")) for i in ui.read(t))
        needs("Combat only, other modes dimmed" in shown, "the status bar does not say ' · Combat only, other modes dimmed'")
    finally:
        if "flowEditor.show.allModes" in {a["id"] for a in ui.actions(t)}:
            c(p, "action.run", window=t, action="flowEditor.show.allModes")
        if FX.get("frame"):
            c(p, "action.run", window=t, action="flowEditor.frame.delete", args={"frame": FX["frame"]})
        time.sleep(0.4)


def test_t9_1c_whole_device_two_modes(program, ui):
    """For the user's eyes: Gladiator R's whole device after Tidy Everything: tags Default and Combat on separate rows
    from the top left, one empty row between modes (answer 17 a)."""
    p = program
    t = editor_title(p)
    c(p, "action.run", window=t, action="flowEditor.setup.select", args={"row": FX["glad"] + "/"})
    c(p, "action.run", window=t, action="flowEditor.tidy.everything")
    time.sleep(0.8)
    shot(ui, t, "T9-1c-whole-device-two-modes.png")
    ch = chart(ui, t)
    save_json("T9-1c-chart.json", ch)
    needs("lanes" not in ch and ch, "the chart still has bands (or no chart read)")
    needs({"Default", "Combat"} <= set(tags(ch)), f"tags are {tags(ch)}, not Default and Combat")


def test_t9_3_view_menu_grid(program, ui):
    """For the user's eyes: View with the new rows (Show Guides, Clear Guides, Grid >, Snap to Grid, Snap to Entities,
    Show Only a Mode >) and the Grid submenu (Show Grid, Size >)."""
    p = program
    t = editor_title(p)
    menu(ui, t, "View", "T9-3-view-menu.png")
    menu(ui, t, "View", "T9-3b-view-grid-submenu.png", sub="Grid")
    rows = s1.FX.get("menus", {}).get("T9-3-view-menu.png", [])
    sub = s1.FX.get("menus", {}).get("T9-3b-view-grid-submenu.png", [])
    FX["t9_3_rows"], FX["t9_3_grid_rows"] = rows, sub
    for want in ("Show Guides", "Clear Guides", "Snap to Grid", "Snap to Entities"):
        assert any(want in r for r in rows), (want, rows)
    assert any("Show Grid" in r for r in sub), sub
    needs(any("Show Only a Mode" in r for r in rows), f"no Show Only a Mode row in View: {rows}")


def test_t9_4_insert_menu_frame(program, ui):
    """For the user's eyes: Insert with the Frame row (question 13: "a labelled frame you draw (Insert > Frame)")."""
    p = program
    t = editor_title(p)
    menu(ui, t, "Insert", "T9-4-insert-menu.png")
    rows = s1.FX.get("menus", {}).get("T9-4-insert-menu.png", [])
    FX["t9_4_rows"] = rows
    needs(any(re.search(r"\bFrame\b", r) for r in rows), f"no Frame row in Insert: {rows}")


def test_t9_1b_one_mode_no_tag(program, ui):
    """For the user's eyes: a one-mode profile shows NO mode tag (16 S69, answer 9 a). Loads its own profile last."""
    p = program
    t = editor_title(p)
    c(p, "window.close", window=t)
    if p.call("state").get("unsaved"):
        c(p, "profile.save")
    prof = p.home / "Gremlin Platforms" / "profiles" / "piccmp t9 one mode.xml"
    prof.write_text(EMPTY_V17, encoding="utf-8")
    c(p, "profile.load", path=str(prof))
    time.sleep(0.8)
    c(p, "bindings.add", device=FX["glad"], input={"type": "button", "id": 1}, mode="Default", action=vj("button", 1))
    t = open_editor(p, ui, FX["glad"], "button 1")
    shot(ui, t, "T9-1b-one-mode-no-tag.png")
    ch = chart(ui, t)
    save_json("T9-1b-chart.json", ch)
    needs(ch and "lanes" not in ch, "the chart still has bands (or no chart read)")
    needs(not any(tags(ch)), f"a one-mode profile shows tags: {tags(ch)}")
