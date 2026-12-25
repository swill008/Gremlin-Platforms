# BINDING-FLOW Stage 1 picture compare shots (PICCMP-S1, 2026-12-24). Scratch only, never the repo.
# Same pattern as test_piccmp_tour.py / _windows.py, but its own program fixtures: the deployed exe started ONLY
# through test/behaviour/harness.py Program (test mode via --test-home, Qt offscreen, temp USERPROFILE under
# E:/RustBuild/tmp, marker file, real-data guard). One program at a time: the converter test ends the main program
# before it starts its own (old-layout file copied into ITS test home only).
# Fixture built through the control API (bindings.add / bindings.connect / flowEditor.*); outputs only vJoy 1 and
# Key F24 (scan 118), so the Run in test 05 / 07 is allowed. Never presses Delete Old Files.
# Shots: PICCMP_OUT (default E:/RustBuild/tmp/piccmp-stage1), each with a .json of window.read (+ popups) beside it.
import json
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

import pytest
from behaviour.harness import AnotherCopyOpen, Program
from parity_ui import wtools
from parity_ui.harness import Ui, exit_program

OUT = Path(os.environ.get("PICCMP_OUT", "E:/RustBuild/tmp/piccmp-stage1"))
W, H = int(os.environ.get("PICCMP_W", "2000")), int(os.environ.get("PICCMP_H", "1200"))
# S2 2026-12-24: the test homes go under PICCMP_HOME_ROOT (E:/RustBuild/tmp/piccmp-s2-home for trial build 2)
TMP = Path(os.environ.get("PICCMP_HOME_ROOT", "E:/RustBuild/tmp"))
TAG = os.environ.get("PICCMP_TAG", "piccmp-s1")
EDITOR = "Binding Flow Editor"
OLD = Path("E:/RustBuild/tmp/check-stage1/check-stage1-shared-tempo-OLD.xml")
MAKE_BIG = Path("E:/RustBuild/tmp/check-stage1/make_big.py")
F24 = {"keys": [{"scan": 118, "extended": False}]}
FX: dict = {}
EMPTY_V17 = """<?xml version="1.0" ?>
<profile version="17">
    <inputs/>
    <settings>
        <startup-mode>Default</startup-mode>
        <macro-default-delay>0.05</macro-default-delay>
        <macro-delay-source>options</macro-delay-source>
    </settings>
    <library/>
    <modes>
        <mode>Default</mode>
    </modes>
    <scripts/>
    <devices/>
</profile>
"""


def vj(kind, n):
    return {"type": "map-to-vjoy", "settings": {"vjoy-device-id": 1, "vjoy-input-id": n, "vjoy-input-type": kind}}


def _start(home: Path) -> Program:
    p = Program(home)
    try:
        p.start()
    except AnotherCopyOpen as e:
        pytest.skip(str(e))
    print(TAG, "started pid", p._tree.process.pid, "home", home)
    paths = p.call("test.paths")
    assert paths["marker"] is True, paths
    for k, v in paths.items():                     # every data path under the test home (memory: test-copy-data-paths)
        if isinstance(v, str) and k != "home":
            assert Path(v).resolve().is_relative_to(home.resolve()), (k, v)
    # S2: program.paths as well (the program's own named folders), all but the exe under the test home
    prog = p.call("program.paths")
    print("program.paths", json.dumps(prog)[:1200])
    for k, v in prog.items():
        # exe and program_folder are the deployed build itself (res, read only); every data path must be the home's
        if isinstance(v, str) and k not in ("exe", "program_folder") and v:
            assert Path(v).resolve().is_relative_to(home.resolve()), ("program.paths", k, v)
    (home / "piccmp-paths.json").write_text(json.dumps({"test.paths": paths, "program.paths": prog}, indent=1),
                                            encoding="utf-8")
    return p


def _end(p: Program) -> None:
    if p.client is not None:
        exit_program(p)
    p.stop()


@pytest.fixture(scope="module")
def program():
    home = TMP / (TAG + "-main-" + time.strftime("%H%M%S"))
    home.mkdir(parents=True)
    p = _start(home)
    FX["main"] = p
    yield p
    _end(p)


@pytest.fixture
def ui(program):
    return Ui(program)


# ---------- helpers ----------

def c(p, name, /, **a):
    try:
        r = p.call(name, **a)
        print("OK", name, json.dumps(a)[:160], "->", json.dumps(r)[:300])
        return r
    except Exception as e:  # noqa: BLE001
        print("ERR", name, json.dumps(a)[:200], "->", str(e)[:400])
        FX.setdefault("errors", []).append(f"{name} {json.dumps(a)[:200]} -> {str(e)[:300]}")
        return None


def shot(ui, title, name, size=(W, H), popups=False):
    OUT.mkdir(parents=True, exist_ok=True)
    if size:
        try:
            wtools.resize(ui, title, *size)
        except Exception as e:  # noqa: BLE001
            print("resize", title, e)
    try:
        ui.wait_for(title, stable=True)
    except Exception as e:  # noqa: BLE001
        print("stable", title, e)
    time.sleep(0.6)
    ui.screenshot(title, str(OUT / name))
    data = {"title": title, "titles": ui.call("window.list")}
    try:
        data["items"] = ui.read(title)
    except Exception as e:  # noqa: BLE001
        data["items_error"] = str(e)
    if popups:
        data["popups"] = ui.popups()
    (OUT / (name[:-4] + ".json")).write_text(json.dumps(data, indent=1, ensure_ascii=False), encoding="utf-8")
    print("SHOT", name)


def main_title(p):
    return str(p.call("window.list")[0]["title"])


def editor_title(p):
    deadline = time.monotonic() + 15
    while time.monotonic() < deadline:
        for w in p.call("window.list"):
            if w.get("visible") and EDITOR in str(w.get("title", "")):
                return str(w["title"])
        time.sleep(0.2)
    raise AssertionError("the Binding Flow Editor did not open")


def rows_of(p, device):
    r = p.call("bindings.list", device=device)
    return r.get("bindings", r) if isinstance(r, dict) else r


def boxes(p, device, itype, iid, mode="Default"):
    """{kind: [box ids]} of one control's first binding, read now (ids may change after edits)."""
    for r in rows_of(p, device):
        if r["mode"] == mode and r["input"]["type"] == itype and r["input"]["id"] == iid:
            g = p.call("bindings.get", id=r["id"])
            out = {"start": r["id"], "conns": g.get("connections", [])}
            for b in g["boxes"]:
                out.setdefault(b["kind"], []).append(b["id"])
            return out
    return {}


def esc(ui, title):
    try:
        wtools.key(ui, title, "esc")
    except Exception:  # noqa: BLE001
        pass
    time.sleep(0.3)


def menu(ui, title, top, name, sub=None):
    """Opens a menu-bar menu (and a submenu), shoots it, dumps the popup rows, closes it."""
    try:
        wtools.click(ui, title, top)
        time.sleep(0.5)
        if sub:
            wtools.click(ui, title, sub)
            time.sleep(0.6)
        FX.setdefault("menus", {})[name] = ui.popup_texts()
        shot(ui, title, name, size=None, popups=True)
    except Exception as e:  # noqa: BLE001
        FX.setdefault("errors", []).append(f"menu {top}/{sub}: {e}")
        print("menu", top, sub, e)
    finally:
        # re-run 2026-12-24: the old helper pressed Escape twice per menu (12 times after select.box), which cleared the
        # blue outline; now Escape only while a popup is still open, so the box selection survives.
        for _ in range(2):
            try:
                if not ui.popup_texts():
                    break
            except Exception:  # noqa: BLE001
                break
            esc(ui, title)


def build_paths(p, dev, b_tempo, b_cond, axis, combat_btn=None, cond_true_out=7, short_out=5, axis_out=1,
                combat_out=6, loop=True):
    """The picture-03 paths on one device (Tempo / Condition / Response Curve, Combat's own button)."""
    t = c(p, "bindings.add", device=dev, input={"type": "button", "id": b_tempo}, mode="Default",
          action={"type": "tempo", "settings": {"threshold": 0.3, "activate-on": "press"}})
    if t:
        st = c(p, "bindings.connect", **{"from": t["box"], "point": "short", "action": {"type": "smart-toggle"}})
        if st:
            c(p, "bindings.connect", **{"from": st["box"], "point": "out", "action": vj("button", short_out)})
        # Map to Keyboard has no out point (registry), so the drawn "Key F5 -> Wait" order can't be built:
        # long -> Wait -> Key F24, with the loop through a second Wait (a box can't connect to itself).
        w1 = c(p, "bindings.connect", **{"from": t["box"], "point": "long", "action": {"type": "wait"}})
        if w1:
            c(p, "bindings.connect", **{"from": w1["box"], "point": "out", "action": {"type": "map-to-keyboard", "settings": F24}})
            if loop:
                w2 = c(p, "bindings.connect", **{"from": w1["box"], "point": "out", "action": {"type": "wait"}})
                if w2:
                    c(p, "bindings.connect", **{"from": w2["box"], "point": "out", "to": w1["box"]})
    k = c(p, "bindings.add", device=dev, input={"type": "button", "id": b_cond}, mode="Default", action={"type": "condition"})
    if k:
        c(p, "bindings.connect", **{"from": k["box"], "point": "true", "action": vj("button", cond_true_out)})
    if axis:
        r = c(p, "bindings.add", device=dev, input={"type": "axis", "id": axis}, mode="Default", action={"type": "response-curve"})
        if r:
            c(p, "bindings.connect", **{"from": r["box"], "point": "out", "action": vj("axis", axis_out)})
    if combat_btn:
        c(p, "bindings.add", device=dev, input={"type": "button", "id": combat_btn}, mode="Combat", action=vj("button", combat_out))


# ---------- 00: the fixture ----------

def test_00_fixture(program, ui):
    p = program
    prof = p.home / "Gremlin Platforms" / "profiles" / "piccmp stage1.xml"
    prof.parent.mkdir(parents=True, exist_ok=True)
    prof.write_text(EMPTY_V17, encoding="utf-8")
    c(p, "profile.load", path=str(prof))
    FX["profile"] = prof
    FX["t16"] = c(p, "test.plug", name="T.16000M", axes=4, buttons=16, hats=1, settle=True)["device"]
    FX["twcs"] = c(p, "test.plug", name="TWCS Throttle", axes=6, buttons=14, hats=1, settle=True)["device"]
    FX["vkb"] = c(p, "test.plug", name="VKBSim NXT SEM THQ FSM.GA", axes=3, buttons=56, hats=0, settle=True)["device"]
    # Module Setup claims for the fake sticks (as test/behaviour/user's Test Stick folder): without them the
    # Device Bindings page says "No inputs are claimed for this device yet".
    for key, name, axes, buttons, hats in (("t16", "T.16000M", 4, 16, 1), ("twcs", "TWCS Throttle", 6, 14, 1),
                                           ("vkb", "VKBSim NXT SEM THQ FSM.GA", 3, 56, 0)):
        hexid = FX[key].replace("-", "").upper()
        base = p.home / "Gremlin Platforms" / "modules" / name
        base.mkdir(parents=True, exist_ok=True)
        (base / "device.json").write_text(json.dumps({"format": 1, "id": hexid, "name": name}), encoding="utf-8")
        (base / "module.json").write_text(json.dumps({
            "kind": "control.hardware", "device": name, "direction": "source", "boundGuidLocal": hexid,
            "claim": {"buttons": list(range(1, buttons + 1)), "axes": list(range(1, axes + 1)),
                      "hats": list(range(1, hats + 1)), "keys": []}, "nodes": []}, indent=2), encoding="utf-8")
    time.sleep(1.5)
    c(p, "wait.idle", timeout_s=10)
    c(p, "modes.add", name="Combat", parent="Default")
    # T.16000M: pictures 03-05 (Button 3 Tempo, Button 2 Condition, X Axis Response Curve; Combat's Button 4)
    build_paths(p, FX["t16"], 3, 2, 1, combat_btn=4)
    # VKBSim: picture 01 (plain chips, Button 2 Condition, Button 3 Tempo, Button 5 Condition with true/false)
    v = FX["vkb"]
    build_paths(p, v, 3, 2, 1, cond_true_out=2, short_out=3)
    for a in (2, 3):
        c(p, "bindings.add", device=v, input={"type": "axis", "id": a}, mode="Default", action=vj("axis", a))
    for b in (1, 4, 6, 7, 8, 9):
        c(p, "bindings.add", device=v, input={"type": "button", "id": b}, mode="Default", action=vj("button", b))
    k5 = c(p, "bindings.add", device=v, input={"type": "button", "id": 5}, mode="Default", action={"type": "condition"})
    if k5:
        c(p, "bindings.connect", **{"from": k5["box"], "point": "true", "action": vj("button", 5)})
        c(p, "bindings.connect", **{"from": k5["box"], "point": "false", "action": {"type": "map-to-keyboard", "settings": F24}})
    c(p, "profile.save")
    FX["t16_rows"] = rows_of(p, FX["t16"])
    (OUT).mkdir(parents=True, exist_ok=True)
    (OUT / "fixture-bindings.json").write_text(json.dumps(
        {d: [p.call("bindings.get", id=r["id"]) for r in rows_of(p, FX[d])] for d in ("t16", "vkb")},
        indent=1, ensure_ascii=False), encoding="utf-8")
    assert FX["t16_rows"], "no bindings were made"


# ---------- 01 / 02: main window ----------

def _bindings_page(p, ui):
    main = main_title(p)
    c(p, "command.run", id="view.home")
    ui.wait_for(main, text="VKBSim NXT SEM THQ FSM.GA")
    ui.act(main, "home.card.open", row="VKBSim NXT SEM THQ FSM.GA")
    try:
        wtools.resize(ui, main, W, H)
        wtools.wait(ui, main, lambda r: any(str(i.get("text", "")).strip() == "Button 3" for i in r), "the Button 3 row")
    except AssertionError:
        shot(ui, main, "P01-debug-no-rows.png", size=(W, H))
        raise
    FX["row_items"] = [(i.get("name"), i.get("kind"), str(i.get("text", ""))[:60]) for i in ui.read(main)
                       if "Button 3" in str(i.get("text", ""))]
    return main


def _row_point(ui, main, name="Button 3"):
    found = ui.find(main, name)
    FX.setdefault("row_find", found[:4])
    row = found[0]
    if "x" in row:
        return [row["x"] + row["width"] // 2, row["y"] + row["height"] // 2]
    return name


def test_01_device_bindings(program, ui):
    p = program
    main = _bindings_page(p, ui)
    wtools.resize(ui, main, W, H)
    time.sleep(0.5)
    wtools.click(ui, main, _row_point(ui, main))
    time.sleep(0.5)
    FX["main_actions"] = [a["id"] for a in ui.actions(main)]
    shot(ui, main, "P01-main-device-bindings.png")
    # narrow window: the toolbar drops captions (16 S140)
    try:
        got = wtools.resize(ui, main, 640, 900)
        FX["narrow_size"] = got
        shot(ui, main, "P01b-main-narrow.png", size=None)
    finally:
        wtools.resize(ui, main, W, H)


def test_02_ways_in(program, ui):
    p = program
    main = _bindings_page(p, ui)
    wtools.resize(ui, main, W, H)
    pt = _row_point(ui, main)
    wtools.click(ui, main, pt)
    time.sleep(0.3)
    try:
        wtools.click(ui, main, pt, button="right")
        time.sleep(0.6)
        FX.setdefault("menus", {})["row"] = ui.popup_texts()
        shot(ui, main, "P02a-row-menu.png", size=None, popups=True)
    finally:
        esc(ui, main)
    menu(ui, main, "Tools", "P02b-tools-mapping.png", sub="Mapping")
    # Command Palette finds it by "flow" (16 S144)
    try:
        c(p, "command.run", id="view.palette")
        time.sleep(0.8)
        titles = [w["title"] for w in p.call("window.list") if w.get("visible")]
        FX["palette_titles"] = titles
        print("PALETTE titles", titles, "popups", json.dumps(ui.popups())[:800])
        pal = next((t for t in titles if "Palette" in t), main)
        fields = [i for i in ui.read(pal) if i.get("kind") not in ("text", "button")]
        print("PALETTE fields", json.dumps(fields[:12])[:1500])
        try:
            ui.call("window.type", window=pal, text="flow")
        except Exception as e:  # noqa: BLE001
            print("PALETTE type", e)
            for ch_ in "flow":
                wtools.key(ui, pal, ch_)
        time.sleep(0.6)
        shot(ui, pal, "P02c-palette-flow.png", size=None, popups=True)
    except Exception as e:  # noqa: BLE001
        print("PALETTE error", e)
        FX.setdefault("errors", []).append(f"palette: {e}")
    finally:
        esc(ui, main)


# ---------- 03 / 04 / 05: the editor ----------

def _editor(p, ui, control="button 3"):
    c(p, "window.open", id="tools.bindingFlowEditor", args={"device": FX["t16"], "control": control, "mode": "Default"})
    t = editor_title(p)
    wtools.resize(ui, t, W, H)
    return t


def test_03_editor_editing(program, ui):
    p = program
    t = _editor(p, ui)
    FX["editor_title"] = t
    FX["editor_actions"] = [a["id"] for a in ui.actions(t)]
    shot(ui, t, "P03a-editor-one-control.png")
    # the whole device (picture: "Showing: T.16000M (4 controls)")
    c(p, "action.run", window=t, action="flowEditor.setup.select", args={"row": FX["t16"] + "/"})
    time.sleep(0.8)
    tempo = boxes(p, FX["t16"], "button", 3).get("tempo", [None])[0]
    FX["tempo"] = tempo
    if tempo:
        c(p, "action.run", window=t, action="flowEditor.select.box", args={"box": tempo})
    shot(ui, t, "P03-editor-editing.png")
    for top in ("File", "Edit", "View", "Insert", "Arrange", "Help"):
        menu(ui, t, top, f"P03-menu-{top}.png")
    # re-run 2026-12-24: select the Tempo box again after the menus, so the outline is there for P04 ("box stays outlined", S83)
    if tempo:
        c(p, "action.run", window=t, action="flowEditor.select.box", args={"box": tempo})


def test_04_box_settings(program, ui):
    p = program
    t = editor_title(p)
    tempo = boxes(p, FX["t16"], "button", 3).get("tempo", [None])[0]
    # re-run 2026-12-24: select the box first so it is outlined behind the dialog (S83)
    c(p, "action.run", window=t, action="flowEditor.select.box", args={"box": tempo})
    c(p, "action.run", window=t, action="flowEditor.box.edit", args={"box": tempo})
    time.sleep(1.0)
    FX["dialog_titles"] = [w["title"] for w in p.call("window.list")]
    dlg = next((w["title"] for w in p.call("window.list") if w.get("visible") and "Tempo" in w["title"]), t)
    FX["tempo_dialog"] = dlg
    FX["dialog_actions"] = [(a["id"], a.get("enabled"), a.get("reason")) for a in ui.actions(t)]
    shot(ui, t, "P04-tempo-settings.png")
    if dlg != t:
        shot(ui, dlg, "P04-tempo-dialog-alone.png", size=None)
    menu(ui, t, "Edit", "P04-menu-Edit-while-open.png")
    c(p, "action.run", window=t, action="flowEditor.box.cancel")
    time.sleep(0.5)
    # Condition form: current mode is Combat (so the Run in 05 stops on false in Default)
    cond = boxes(p, FX["t16"], "button", 2).get("condition", [None])[0]
    c(p, "action.run", window=t, action="flowEditor.box.edit", args={"box": cond})
    time.sleep(1.0)
    c(p, "action.run", window=t, action="editor.condition.add.condition", args={"kind": "Current Mode"})
    c(p, "action.run", window=t, action="editor.condition.set.mode", args={"row": 1, "mode": "Combat", "on": True})
    c(p, "action.run", window=t, action="editor.condition.set.mode", args={"row": 1, "mode": "Default", "on": False})
    time.sleep(0.5)
    shot(ui, t, "P04b-condition-form.png")
    c(p, "action.run", window=t, action="flowEditor.box.ok")
    time.sleep(0.8)
    shot(ui, t, "P04c-after-ok.png")
    c(p, "profile.save")


def _status(ui, t):
    want = ("flowStatusPressed", "flowStatusNow", "flowStatusRunning", "flowRunWord", "flowBoxFound", "flowGateNote",
            "flowBoxNote")
    return [(i.get("name"), str(i.get("text", ""))) for i in ui.read(t) if i.get("name") in want]


def quick_tap(p, ui, t, dev):
    """S2 2026-12-24: Button 3 pressed and released within one frame (16 S107: the press must still show).
    Both sends go in one api.batch (one main-thread turn, no frame between them), with no test-clock step and
    no sleep; the lights and the status line are read 0.3 s and 1.0 s after. A plain back-to-back pair follows
    as the second variant (two calls, still no clock step)."""
    q = FX.setdefault("quick_tap", {})
    t0 = time.monotonic()
    q["batch"] = c(p, "api.batch", calls=[
        {"call": "test.send_input", "args": {"device": dev, "kind": "button", "id": 3, "value": True}},
        {"call": "test.send_input", "args": {"device": dev, "kind": "button", "id": 3, "value": False}},
    ], stop_on_error=True)
    q["batch_ms"] = round((time.monotonic() - t0) * 1000, 1)
    q["outputs_after_batch"] = c(p, "test.read_outputs")
    time.sleep(0.3)
    q["status_0.3s"] = _status(ui, t)
    shot(ui, t, "P05g-quick-tap-button3.png", size=None)
    time.sleep(0.7)
    q["status_1.0s"] = _status(ui, t)
    shot(ui, t, "P05g2-quick-tap-button3-1s.png", size=None)
    time.sleep(2.6)                                     # let it fade before the second variant
    t1 = time.monotonic()
    c(p, "test.send_input", device=dev, kind="button", id=3, value=True)
    c(p, "test.send_input", device=dev, kind="button", id=3, value=False)
    q["pair_ms"] = round((time.monotonic() - t1) * 1000, 1)
    time.sleep(0.3)
    q["pair_status_0.3s"] = _status(ui, t)
    shot(ui, t, "P05h-quick-tap-pair-button3.png", size=None)
    print("QUICK-TAP", json.dumps(q, ensure_ascii=True)[:2000])
    (OUT / "quick-tap.json").write_text(json.dumps(q, indent=1, ensure_ascii=False), encoding="utf-8")
    time.sleep(2.6)


def test_05_running(program, ui):
    p = program
    t = editor_title(p)
    c(p, "action.run", window=t, action="flowEditor.setup.select", args={"row": FX["t16"] + "/"})
    FX["run"] = c(p, "run.start")
    time.sleep(1.0)
    dev = FX["t16"]

    def ev(kind, n, value, name, wait=0.3):
        if kind == "button" and value is False:
            # re-run 2026-12-24: hold each press at least 0.1 s on the test clock (and in real time, for the 50 ms reader)
            # before its release, so FlowLive's reader sees it (CHECK-PF-VIEW should-fix 2)
            c(p, "test.step_clock", ms=150)
            time.sleep(0.15)
        if kind == "axis":
            # re-run 2026-12-24: step the test clock BEFORE the axis send so the move starts a new axis-rate window
            # (PF-LIGHTS fault 7: the Run-start refresh at fake time T swallowed the move)
            c(p, "test.step_clock", ms=200)
        c(p, "test.send_input", device=dev, kind=kind, id=n, value=value)
        time.sleep(wait)
        if name:
            shot(ui, t, name, size=None)

    ev("button", 3, True, "P05a-press-button3.png")          # lit path, Last press
    FX["outputs_b3"] = c(p, "test.read_outputs")
    FX["running_actions"] = [(a["id"], a.get("enabled"), a.get("reason")) for a in ui.actions(t)]
    menu(ui, t, "Edit", "P05-menu-Edit-running.png")
    ev("button", 3, False, "P05a2-release-button3.png")
    ev("button", 2, True, "P05b-press-button2-condition-false.png")   # red, stopped here
    ev("button", 2, False, "P05b2-release-button2.png")       # S2: N5 (a release must not light the false Condition green)
    ev("axis", 1, 0.42, "P05c-axis-042.png")                # value labels
    time.sleep(2.6)
    shot(ui, t, "P05d-after-fade.png", size=None)
    quick_tap(p, ui, t, dev)
    c(p, "action.run", window=t, action="flowEditor.followPresses", args={"on": True})
    ev("button", 4, True, "P05e-follow-press-button4.png")    # found: you pressed it (16 S105)
    ev("button", 4, False, None)
    c(p, "run.stop")
    time.sleep(0.8)
    shot(ui, t, "P05f-stopped.png", size=None)
    c(p, "action.run", window=t, action="flowEditor.followPresses", args={"on": False})
    # stale-OK refusal (16 S87): open Tempo, change it from outside, then OK
    tempo = boxes(p, FX["t16"], "button", 3).get("tempo", [None])[0]
    c(p, "action.run", window=t, action="flowEditor.box.edit", args={"box": tempo})
    time.sleep(0.8)
    c(p, "bindings.set", id=tempo, settings={"threshold": 0.35})
    time.sleep(0.5)
    FX["stale_ok"] = c(p, "action.run", window=t, action="flowEditor.box.ok")
    time.sleep(0.5)
    shot(ui, t, "P04d-stale-ok.png")
    c(p, "action.run", window=t, action="flowEditor.box.cancel")
    c(p, "bindings.set", id=tempo, settings={"threshold": 0.3})
    c(p, "profile.save")


# ---------- 07: overview on the big fixture ----------

def test_07_overview(program, ui):
    p = program
    devs = [d for d in p.call("devices") if d.get("name") in ("T.16000M", "TWCS Throttle", "VKBSim NXT SEM THQ FSM.GA")]
    dj = p.home / "piccmp-devices.json"
    dj.write_text(json.dumps(devs), encoding="utf-8")
    big = p.home / "Gremlin Platforms" / "profiles" / "piccmp big.xml"
    r = subprocess.run([sys.executable, str(MAKE_BIG), str(dj), str(big)], capture_output=True, text=True, timeout=60)
    print("make_big", r.returncode, r.stdout[-400:], r.stderr[-400:])
    assert big.is_file()
    # FX-4 fixture bug found here: make_big writes axis-mode as type "string"; the program wants "axis_mode"
    # (the Run refused: "The saved value of 'axis-mode' is text, but an axis mode was expected."). Fixed in this copy only.
    import re
    text = big.read_text(encoding="utf-8")
    fixed = re.sub(r'<property type="string">(\s*)<name>axis-mode</name>', r'<property type="axis_mode">\1<name>axis-mode</name>', text)
    FX["big_axis_mode_fixed"] = text.count("axis-mode")
    big.write_text(fixed, encoding="utf-8")
    t = editor_title(p)
    c(p, "window.close", window=t)
    if p.call("state").get("unsaved"):
        c(p, "profile.save")
    c(p, "profile.load", path=str(big))
    time.sleep(1.0)
    c(p, "window.open", id="tools.bindingFlowEditor", args={"device": FX["t16"], "control": "button 3", "mode": "Default"})
    t = editor_title(p)
    wtools.resize(ui, t, W, H)
    c(p, "action.run", window=t, action="flowEditor.show.everything")
    c(p, "action.run", window=t, action="flowEditor.zoom", args={"percent": 35})
    time.sleep(1.0)
    shot(ui, t, "P07a-overview.png")
    menu(ui, t, "Arrange", "P07-menu-Arrange.png")
    run = c(p, "run.start")
    FX["run_big"] = run
    if run:
        # S2 2026-12-24: first with Follow Presses OFF, so the overview stays "Showing: everything" (picture 07 legend 4,
        # S105: bring the path into view, outline, "found: you pressed it"); then with it on as before (P07b)
        time.sleep(0.8)
        c(p, "test.send_input", device=FX["t16"], kind="button", id=3, value=True)
        c(p, "test.step_clock", ms=150)
        time.sleep(0.2)
        c(p, "test.send_input", device=FX["t16"], kind="button", id=3, value=False)
        time.sleep(0.4)
        shot(ui, t, "P07c-overview-found-follow-off.png", size=None)
        time.sleep(2.6)
        c(p, "action.run", window=t, action="flowEditor.followPresses", args={"on": True})
        time.sleep(0.8)
        c(p, "test.send_input", device=FX["t16"], kind="button", id=3, value=True)
        # re-run 2026-12-24: hold the press 0.1 s+ on the test clock and in real time before the release (S105 found)
        c(p, "test.step_clock", ms=150)
        time.sleep(0.2)
        c(p, "test.send_input", device=FX["t16"], kind="button", id=3, value=False)
        time.sleep(0.4)
        shot(ui, t, "P07b-overview-found.png", size=None)
        c(p, "run.stop")


# ---------- 12 / 13 / What's New: own program over an old-layout test home ----------

def _entry(text):
    return {"data_type": "string", "value": text, "properties": {}, "expose": False}


def test_12_13_converter_and_whats_new():
    main = FX.get("main")
    if main is not None:
        _end(main)                                   # one program at a time
        FX["main"] = None
    (OUT / "fx-notes.json").write_text(json.dumps({k: v for k, v in FX.items() if k not in ("main", "profile")},
                                                   indent=1, ensure_ascii=False, default=str), encoding="utf-8")
    home = TMP / (TAG + "-conv-" + time.strftime("%H%M%S"))
    data = home / "Gremlin Platforms"
    (data / "profiles").mkdir(parents=True)
    for name in ("test profile Gremlin Platforms.xml", "HOTAS everyday.xml", "Flight sticks.xml"):
        shutil.copyfile(OLD, data / "profiles" / name)
    # What's New bar: the version that ran last is older than this one (01 S183; key global/internal/last-run-version)
    (data / "configuration.json").write_text(json.dumps({"global": {"internal": {"last-run-version": _entry("2.0.6")}}}),
                                             encoding="utf-8")
    p = _start(home)
    notes = {}
    try:
        ui = Ui(p)
        deadline = time.monotonic() + 20
        conv = None
        while time.monotonic() < deadline and conv is None:
            for w in p.call("window.list"):
                if w.get("visible") and "Update your files" in w["title"]:
                    conv = w["title"]
            time.sleep(0.3)
        notes["titles_at_start"] = p.call("window.list")
        assert conv, notes
        notes["conv_title"] = conv
        notes["conv_actions"] = [(a["id"], a.get("enabled"), a.get("reason")) for a in ui.actions(conv)]
        shot(ui, conv, "P12-converter-before-default-size.png", size=None)
        shot(ui, conv, "P12-converter-before.png", size=(W, H))
        main_t = main_title(p)
        shot(ui, main_t, "PWN-main-while-update-window.png", size=(W, H))
        zip_path = home / "Documents" / "Gremlin Platforms old layout piccmp.zip"
        zip_path.parent.mkdir(parents=True, exist_ok=True)
        notes["choose"] = c(p, "action.run", window=conv, action="convert.chooseZip", args={"path": str(zip_path)})
        time.sleep(0.5)
        items = ui.read(conv)
        shown = [str(i.get("text", "")) for i in items]
        assert not any("Stacie" in s for s in shown), shown  # the zip box must not name the real user folder
        notes["convert"] = c(p, "action.run", window=conv, action="convert.saveZipAndConvert")
        for _ in range(3):
            try:
                wtools.wait(ui, conv, lambda r: any("converted and checked" in str(i.get("text", "")) for i in r), "the report", timeout_s=25)
                break
            except AssertionError as e:
                notes.setdefault("report_wait", []).append(str(e)[:600])
        time.sleep(0.5)
        notes["conv_actions_after"] = [(a["id"], a.get("enabled"), a.get("reason")) for a in ui.actions(conv)]
        shot(ui, conv, "P13-converter-after.png", size=(W, H))
        shot(ui, conv, "P13-converter-after-1500.png", size=(1500, 1000))
        notes["zip_exists"] = zip_path.is_file()
        notes["old_folder"] = [str(x.relative_to(home)) for x in data.rglob("*") if "Old layout" in str(x)][:20]
        # Keep Them (never Delete Old Files)
        notes["keep"] = c(p, "action.run", window=conv, action="convert.keepThem")
        time.sleep(1.5)
        notes["titles_after"] = p.call("window.list")
        main_t = main_title(p)
        shot(ui, main_t, "PWN-main-whats-new-bar.png", size=(W, H))
        try:
            notes["whatsnew_list"] = p.call("whatsnew.list")
        except Exception as e:  # noqa: BLE001
            notes["whatsnew_list"] = str(e)
    finally:
        (OUT / "conv-notes.json").write_text(json.dumps(notes, indent=1, ensure_ascii=False, default=str), encoding="utf-8")
        _end(p)
