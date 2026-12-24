# ONE-TIME (cfix-ga, checkpoint C, the lead's condition_golden item, U1 a), after cfix_ga_condition_mode_shift.py.
# Usage: python -I cfix_ga_condition_take.py native/crates/ui/src/action_editors/testdata/condition_golden.json <capture json>
# Under 16 S41 (the lead): takes (A) the `add 6` steps' answer (effects, error, state: the Current Mode test is made)
# and (B) every later step whose captured result is the saved one plus the added Current Mode test(s) in the state
# (and `n` counting them); nothing else. A step that differs in any other way keeps its saved answer: a FAULT, listed.
import json, sys


def dump_lines(v):
    """The editors' goldens: one token per line, no indent (forms_a_trim_goldens.py's)."""
    if isinstance(v, dict):
        if not v:
            return "{}"
        return "{\n" + ",\n".join(json.dumps(k, ensure_ascii=False) + ": " + dump_lines(x)
                                  for k, x in v.items()) + "\n}"
    if isinstance(v, list):
        if not v:
            return "[]"
        return "[\n" + ",\n".join(dump_lines(x) for x in v) + "\n]"
    return json.dumps(v, ensure_ascii=False)


def without_mode(state):
    conds = [c for c in state["conds"] if c.get("type") != "current_mode"]
    return dict(state, conds=conds, n=len(conds)) if "n" in state else dict(state, conds=conds)


p, cap_p = sys.argv[1:3]
raw = open(p, encoding="utf-8", newline="").read()
golden = json.loads(raw)
end_nl = raw.endswith("\n")
assert dump_lines(golden) + ("\n" if end_nl else "") == raw, "format does not round-trip"
cap = {(c["scenario"], c["n"]): c for c in json.load(open(cap_p, encoding="utf-8"))}
same = a = b = 0
faults = []
for sc in golden:
    for k, (step, res) in enumerate(zip(sc["steps"], sc["results"])):
        c = cap[(sc["name"], k)]
        got = {"effects": c["effects"], "error": c["error"], "ret": c["ret"], "state": c["state"],
               "connected": c["connected"]}
        want = {key: res[key] for key in got}
        if got == want:
            same += 1
            continue
        if step[0] == "add" and step[1] == 6:
            assert c["error"] is None and c["effects"] == ["program:actionsChanged", "sig:conditionsChanged"], (sc["name"], k)
            assert without_mode(c["state"]) == res["state"] and c["ret"] == res["ret"] and c["connected"] == res["connected"]
            res["effects"], res["error"], res["state"] = c["effects"], c["error"], c["state"]
            a += 1
            print("A %s step %d %s" % (sc["name"], k, json.dumps(step)))
            continue
        rest_same = all(got[key] == want[key] for key in ("effects", "error", "ret", "connected"))
        if rest_same and without_mode(c["state"]) == res["state"]:
            res["state"] = c["state"]
            b += 1
            continue
        diff = [key for key in got if got[key] != want[key]]
        faults.append((sc["name"], k, json.dumps(step), diff))
text = dump_lines(golden) + ("\n" if end_nl else "")
open(p, "w", encoding="utf-8", newline="").write(text)
print(f"same {same}, A {a}, B {b}, FAULT {len(faults)}")
for f in faults:
    print("FAULT %s step %d %s: %s differ" % f)
