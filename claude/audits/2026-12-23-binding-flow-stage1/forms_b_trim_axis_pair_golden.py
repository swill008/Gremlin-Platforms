# ONE-TIME: drops the "switch" steps (the instance pick list, 16 S16) from ui/action_editors/testdata/axis_pair_golden.json and recomputes the later states; usage: script <golden> <out>
import json, sys
path = sys.argv[1]
raw = open(path, "rb").read()
text = raw.decode("utf8")
crlf = "\r\n" in text
d = json.loads(text)
def dump(o):
    s = json.dumps(o, indent=0, ensure_ascii=False)
    return s.replace("\n", "\r\n") if crlf else s
print("roundtrip same:", dump(d) == text or dump(d) + "\n" == text, "crlf", crlf)
def sim(sc, drop_switch):
    axes = [list(sc["axis1"]), list(sc["axis2"])]
    views = [[None]*3, [None]*3]
    here = sc["here"]
    steps, results = [], []
    ok = True
    for step, want in zip(sc["steps"], sc["results"]):
        op = step[0]
        eff = []
        if op == "show":
            i = step[1]-1
            if views[i] != axes[i]:
                views[i] = list(axes[i]); eff.append("sig:axis%dView.changed" % step[1])
        elif op == "set":
            i = step[1]-1
            if step[2] != axes[i]:
                axes[i] = list(step[2]); eff += ["edit_noted", "program:actionsChanged", "sig:modelChanged"]
        elif op == "switch":
            if drop_switch: continue
            uuid, same, used = step[1], step[2], step[3]
            if not same:
                eff.append("backend:library.used_elsewhere:")
                if not used:
                    for a in axes:
                        if a == here:
                            if a != [None]*3: eff.append("edit_noted")
                            a[:] = [None]*3
                eff += ["backend:library.get_action:"+uuid, "backend:library.adopt:", "backend:binding.append_action:0", "backend:binding.remove_action:0", "backend:binding.rootActionChanged:"]
        res = {"effects": eff, "state": {"axis1": axes[0], "axis2": axes[1], "view1": views[0], "view2": views[1]}}
        if not drop_switch and res != want:
            ok = False; print("MISMATCH", sc["name"], step, res, want)
        steps.append(step); results.append(res)
    return steps, results, ok
allok = True
for sc in d:
    _, _, ok = sim(sc, False); allok &= ok
print("simulator reproduces original:", allok)
if allok and len(sys.argv) > 2:
    out = []
    for sc in d:
        steps, results, _ = sim(sc, True)
        n = dict(sc); n["steps"] = steps; n["results"] = results
        out.append(n)
    # report which result fields changed vs the original for kept steps
    open(sys.argv[2], "wb").write(dump(out).encode("utf8"))
    print("wrote", sum(len(s["steps"]) for s in out), "steps")
