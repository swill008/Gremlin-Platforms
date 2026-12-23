import sys, os, json, pathlib, time
R = pathlib.Path("E:/RustBuild/wt/act-stage2")
sys.path[:0] = [str(R), str(R/"tools"/"gremlin_mcp"), str(R/"tools"), str(R/"test")]
os.environ["GREMLIN_BEHAVIOUR_PROGRAM"] = "C:/Users/Stacie/AppData/Local/Programs/Gremlin-Platforms/gremlin_platforms.exe"
from behaviour.harness import Program, Gremlin, STICK, STICK_ID
OUT = pathlib.Path("E:/RustBuild/mem/impact/explain")
home = OUT / "home"; home.mkdir(exist_ok=True)
(OUT/"prof").mkdir(exist_ok=True)
p = Program(home)
def dump(name, obj): (OUT/name).write_text(json.dumps(obj, indent=1), encoding="utf-8")
try:
    p.start()
    print("pid", p._tree.process.pid, flush=True)
    print("paths", json.dumps(p.call("program.paths"))[:700], flush=True)
    g = Gremlin(p, OUT/"prof")
    g.load("condition_untimed.xml")
    ex_up = p.call("binding.explain", device=STICK, control="button 1", value=1)
    dump("explain-button2-up.json", ex_up); print("UP", json.dumps(ex_up), flush=True)
    g.press(2)
    ex_dn = p.call("binding.explain", device=STICK, control="button 1", value=1)
    g.release(2)
    dump("explain-button2-down.json", ex_dn); print("DOWN", json.dumps(ex_dn), flush=True)
    print(p.call("window.open", id="debug.liveLog"), flush=True)
    wl = p.call("window.list"); print("WL", json.dumps(wl), flush=True)
    title = next(w["title"] for w in (wl["windows"] if isinstance(wl, dict) else wl) if "live" in w["title"].lower())
    print("TITLE", title)
    print(p.call("window.resize", window=title, width=1600, height=1000), flush=True)

    ctl = {"device": STICK_ID, "kind": "button", "id": 1}
    p.call("trace.set", rows={"path": True}, controls=[{**ctl, "on": True}])
    p.call("trace.on")
    g.press(1); g.release(1)
    g.press(2); g.press(1); g.release(1); g.release(2)
    r = p.call("trace.read", points=["PATH"]); dump("trace-read.json", r)
    for l in r["lines"]: print("LINE", l, flush=True)
    print(p.call("window.click", window=title, at="traceTab"), flush=True); time.sleep(2)
    print(json.dumps(p.call("window.read", window=title, details=True))[:3000], flush=True)
    print(p.call("window.screenshot", window=title, path=str(OUT/"trace-path.png")), flush=True)
    dump("window-details.json", p.call("window.read", window=title, details=True))
    p.call("run.stop"); p.call("trace.off")
finally:
    p.stop()
    print("stopped", flush=True)
