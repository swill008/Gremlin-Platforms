# ONE-TIME (cfix-ga, checkpoint C item A, U1 a). Usage: python -I cfix_ga_binding8_box.py native/crates/ui/src/action_editor_backend/testdata/simple.json
# The old recorder ran bindings 8-13 in the same session after 0-7, so binding 8 (root 9f36fc0b) began from binding 0's
# last tree (its step 173 move_action "1,3,None" put the Map to vJoy f5380bc0 at node #1); forms_a_trim_goldens.py
# rebuilt each binding's tree from the file, so binding 8 step 0 got the Description box 0cc10f87.
import json, sys
p = sys.argv[1]
raw = open(p, encoding="utf-8", newline="").read()
d = json.loads(raw)
assert json.dumps(d, indent=1, ensure_ascii=False) + "\n" == raw, "format does not round-trip"
st = d["bindings"][8]["steps"][0]
assert d["bindings"][8]["root"].startswith("9f36fc0b") and st["who"].endswith("#1") and st["name"] == "simple_write"
assert st["box"] == "0cc10f87-1b31-5ea8-b192-176a1a13b743", st["box"]
assert list(st["props"]) == ["f5380bc0-e5c4-525a-a2af-657080a53ac5"]
st["box"] = "f5380bc0-e5c4-525a-a2af-657080a53ac5"
open(p, "w", encoding="utf-8", newline="").write(json.dumps(d, indent=1, ensure_ascii=False) + "\n")
print("binding 8 step 0 box -> f5380bc0")
