# ONE-TIME (cfix-ga, checkpoint C item A part 2, U1 a). Usage: python -I cfix_ga_copied_boxes.py <simple.json> <capture json>
# D7 accepted the converter's copies (Change Mode and Map to Mouse keep a memory, 16 S307), so the
# steps recorded for the copied place name the copy: button 4 Landing's Change Mode (binding 3, 8645fdd3#1) is
# a81c09e4, and the Map to Mouse under 69a42b5a's Response Curve (#5) is ddfd0160.
import json, sys
p = sys.argv[1]
raw = open(p, encoding="utf-8", newline="").read()
d = json.loads(raw)
assert json.dumps(d, indent=1, ensure_ascii=False) + "\n" == raw
MOVES = {("8645fdd3-8ac8-58b3-a97e-745677ceae69", "1"): ("18ab5d14-88e9-5e8a-b667-25f1885a0912", "a81c09e4-6726-890b-9a1e-adf012f6c331"),
         ("69a42b5a-c478-5b20-8fdd-0336752fa946", "5"): ("2f703ab6-2887-50ae-a0c0-900aa89a057b", "ddfd0160-9ec2-8b87-84f9-50fcc49019e2")}
n = {}
for b, bd in enumerate(d["bindings"]):
    for i, st in enumerate(bd["steps"]):
        root, node = st["who"].rsplit("#", 1)
        mv = MOVES.get((root, node))
        if mv:
            assert st["box"] == mv[0], (b, i, st["box"])
            assert "props" not in st, (b, i)
            st["box"] = mv[1]
            n[(b, node)] = n.get((b, node), 0) + 1
# The answers the copies change, from the U1 a) capture: base_get "id" of the repointed steps, and shared_with of
# the split Change Mode's two places (each copy has one input now). Any other difference stops the script.
cap = {(c["b"], c["i"]): c for c in json.load(open(sys.argv[2], encoding="utf-8"))}
TAKE_SHARED = {("8645fdd3", "1"), ("9f36fc0b", "9")}
taken = []
for b, bd in enumerate(d["bindings"]):
    for i, st in enumerate(bd["steps"]):
        root, node = st["who"].rsplit("#", 1)
        c = cap[(b, i)]
        moved = (root, node) in MOVES
        if "answer" not in st or c.get("answer", "<error>") == st["answer"]:
            continue
        ok = (moved and st["name"] == "base_get" and st["args"] == ["id"]) or (
            st["name"] == "shared_with" and (root[:8], node) in TAKE_SHARED and c["answer"] == [])
        if not ok:
            continue
        assert c["log"] == st["log"], (b, i)
        taken.append((b, i, st["who"], st["name"], st["answer"], c["answer"]))
        st["answer"] = c["answer"]
open(p, "w", encoding="utf-8", newline="").write(json.dumps(d, indent=1, ensure_ascii=False) + "\n")
print(n)
for t in taken:
    print("TAKEN b%d s%d %s %s: %s -> %s" % (t[0], t[1], t[2][:8] + "#" + t[2].rsplit("#", 1)[1], t[3], json.dumps(t[4]), json.dumps(t[5])))
