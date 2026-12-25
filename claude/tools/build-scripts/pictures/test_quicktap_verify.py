# QUICKTAP-VERIFY 2026-12-24. Scratch only. Own fixture, reuses piccmp helpers.
import json, time, os
from pathlib import Path
import test_piccmp_stage1 as S
from test_piccmp_stage1 import c, shot, editor_title, _start, _end, vj, EMPTY_V17, _status
import pytest
from parity_ui.harness import Ui
from parity_ui import wtools

OUT = Path("E:/RustBuild/tmp/quicktap-out")
S.OUT = OUT
R = {}

def pressed(o):
    v = o["vjoy"]["1"]
    return {"buttons": v["buttons"], "changes_nonfalse": [x for x in v["changes"] if x["value"] not in (False, 0.0)]}

def test_all():
    home = Path("E:/RustBuild/tmp/quicktap-home") / time.strftime("h%H%M%S")
    home.mkdir(parents=True)
    p = _start(home)
    ui = Ui(p)
    try:
        prof = home / "Gremlin Platforms" / "profiles" / "qt.xml"
        prof.parent.mkdir(parents=True, exist_ok=True)
        prof.write_text(EMPTY_V17, encoding="utf-8")
        c(p, "profile.load", path=str(prof))
        dev = c(p, "test.plug", name="T.16000M", axes=4, buttons=16, hats=1, settle=True)["device"]
        hexid = dev.replace("-", "").upper()
        base = home / "Gremlin Platforms" / "modules" / "T.16000M"
        base.mkdir(parents=True, exist_ok=True)
        (base / "device.json").write_text(json.dumps({"format": 1, "id": hexid, "name": "T.16000M"}))
        (base / "module.json").write_text(json.dumps({"kind": "control.hardware", "device": "T.16000M", "direction": "source",
            "boundGuidLocal": hexid, "claim": {"buttons": list(range(1, 17)), "axes": [1, 2, 3, 4], "hats": [1], "keys": []}, "nodes": []}))
        time.sleep(1.5); c(p, "wait.idle", timeout_s=10)
        t = c(p, "bindings.add", device=dev, input={"type": "button", "id": 3}, mode="Default",
              action={"type": "tempo", "settings": {"threshold": 0.3, "activate-on": "press"}})
        st = c(p, "bindings.connect", **{"from": t["box"], "point": "short", "action": {"type": "smart-toggle"}})
        c(p, "bindings.connect", **{"from": st["box"], "point": "out", "action": vj("button", 5)})
        c(p, "bindings.add", device=dev, input={"type": "button", "id": 1}, mode="Default", action=vj("button", 1))
        c(p, "profile.save")
        c(p, "window.open", id="tools.bindingFlowEditor", args={"device": dev, "control": "button 3", "mode": "Default"})
        ed = editor_title(p)
        wtools.resize(ui, ed, 2600, 800)
        c(p, "action.run", window=ed, action="flowEditor.setup.select", args={"row": dev + "/"})
        time.sleep(1)
        c(p, "run.start"); time.sleep(1.0)
        c(p, "test.read_outputs")  # clear changes

        def snd(btn, val):
            return c(p, "test.send_input", device=dev, kind="button", id=btn, value=val)

        def case(name, btn, gap_ms):
            r = {}
            t0 = time.monotonic()
            snd(btn, True)
            if gap_ms is None:
                pass
            else:
                c(p, "test.step_clock", ms=gap_ms)
            snd(btn, False)
            r["call_gap_real_ms"] = round((time.monotonic() - t0) * 1000, 1)
            r["outputs"] = pressed(c(p, "test.read_outputs"))
            time.sleep(0.25)
            r["status"] = _status(ui, ed)
            shot(ui, ed, name + ".png", size=None)
            R[name] = r
            time.sleep(3.0)

        case("c1-b3-quick-first", 3, None)
        case("c2-b3-quick-second", 3, None)
        case("c3-b1-quick", 1, None)
        case("c4-b1-300ms", 1, 300)
        case("c4b-b3-300ms", 3, 300)
        c(p, "run.stop")
        (OUT / "results.json").write_text(json.dumps(R, indent=1, ensure_ascii=False), encoding="utf-8")
        print("RESULTS", json.dumps(R, ensure_ascii=True))
    finally:
        _end(p)
