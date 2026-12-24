# ONE-TIME: drops the child-list and root calls (get_actions, compatible_inputs, base_get of
# sequenceIndex / rootActionId / lastInContainer; 16 S129) from the Python-recorded
# ui/action_editor_backend/testdata/condition.json. Read-only calls: no other step changes except
# two old-layout parts: the base_state answer loses is_root and enumeration_index (6 items to 4:
# activation, label, root_error, detached; FORMS-A L1/L6) and the recorded counted-edit numbers
# (`edits`) go to 0 (a box draft counts no edit until OK, 05 S21).
# usage: script <golden> <out>
import json, sys
path, out = sys.argv[1], sys.argv[2]
text = open(path, "rb").read().decode("utf8")
crlf = "\r\n" in text
g = json.loads(text)
def gone(s):
    return s["name"] in ("get_actions", "compatible_inputs") or (
        s["name"] == "base_get" and s["args"][0] in ("sequenceIndex", "rootActionId", "lastInContainer"))
for b in g["bindings"]:
    b["steps"] = [s for s in b["steps"] if not gone(s)]
    for s in b["steps"]:
        s["edits"] = 0
        if s["name"] == "base_state" and isinstance(s.get("answer"), list) and len(s["answer"]) == 6:
            a = s["answer"]
            s["answer"] = [a[0], a[1], a[4], a[5]]
def dump(o):
    s = json.dumps(o, indent=1, ensure_ascii=False)
    return s.replace("\n", "\r\n") if crlf else s
orig = json.loads(text)
print("roundtrip same:", dump(orig) == text or dump(orig) + "\n" == text)
open(out, "wb").write((dump(g) + ("\n" if text.endswith("\n") else "")).encode("utf8"))
print("steps", sum(len(b["steps"]) for b in g["bindings"]))
