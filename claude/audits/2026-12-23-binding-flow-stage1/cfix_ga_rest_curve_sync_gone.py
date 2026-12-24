# ONE-TIME (cfix-ga, checkpoint C item B, U1 a). Usage: python -I cfix_ga_rest_curve_sync_gone.py native/crates/ui/src/action_editor_backend/testdata/rest_curve.json
# 69a42b5a#2 step 23's rc_state takes the program's answer, null: the old recording's answer (the whole curve) came
# from the binding.sync_data before it, which rebuilt the binding's data as a new object; forms_a_trim_goldens.py
# dropped that call, and the program has no such call (no golden_call arm; binding data gone in v17). With nothing
# changing the box after the editor's own write and read, rc_state answers null (response_curve.rs:454-496).
import json, sys
p = sys.argv[1]
raw = open(p, encoding="utf-8", newline="").read()
d = json.loads(raw)
assert json.dumps(d, indent=1, ensure_ascii=False) + "\n" == raw, "format does not round-trip"
b = d["bindings"][1]
st = b["steps"][23]
assert b["root"].startswith("69a42b5a") and st["who"].endswith("#2") and st["name"] == "rc_state", st["name"]
prev = b["steps"][21:23]
assert [s["name"] for s in prev] == ["rc_write", "rc_state"] and prev[1]["answer"] is None
assert isinstance(st["answer"], dict) and "curve" in st["answer"]
st["answer"] = None
open(p, "w", encoding="utf-8", newline="").write(json.dumps(d, indent=1, ensure_ascii=False) + "\n")
print("rest_curve binding 1 step 23 rc_state -> null")
