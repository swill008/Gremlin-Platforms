# ONE-TIME (cfix-ga, checkpoint C item C2, U1 a). Usage: python -I cfix_ga_take_v17_rule_answers.py <simple.json> <capture json> <the merger's FAULT list>
# shared_with, inputType and actionBehavior FAULT steps of the merger's list, except the two that wait for D7
# (the converter's copies: 9f36fc0b#9 step 97, 8645fdd3#1 step 9). Only `answer` changes; a step whose capture
# differs in anything else stops the script.
import json, re, sys
p, cap_p, faults_p = sys.argv[1:4]
raw = open(p, encoding="utf-8", newline="").read()
d = json.loads(raw)
assert json.dumps(d, indent=1, ensure_ascii=False) + "\n" == raw
cap = {(c["b"], c["i"]): c for c in json.load(open(cap_p, encoding="utf-8"))}
WAIT = {("9f36fc0b", "9", 97), ("8645fdd3", "1", 9)}
taken = []
for line in open(faults_p, encoding="utf-8"):
    m = re.match(r"^(\S+)#(\d+) step (\d+) (base_get|shared_with) (.*)$", line.rstrip())
    if not m:
        continue
    root, node, step, name, args = m.group(1), m.group(2), int(m.group(3)), m.group(4), json.loads(m.group(5))
    if name == "base_get" and args[0] not in ("inputType", "actionBehavior"):
        continue
    if (root[:8], node, step) in WAIT:
        continue
    hits = [b for b, bd in enumerate(d["bindings"]) if bd["root"] == root and step < len(bd["steps"])
            and bd["steps"][step]["who"] == f"{root}#{node}" and bd["steps"][step]["name"] == name
            and bd["steps"][step]["args"] == args]
    assert len(hits) == 1, (line, hits)
    b = hits[0]; st = d["bindings"][b]["steps"][step]; c = cap[(b, step)]
    assert "answer" in c and c["answer"] != st["answer"], (b, step)
    assert c["log"] == st["log"] and "props" not in st and c.get("edits", 0) == st.get("edits", 0), (b, step)
    taken.append((b, step, f"{root[:8]}#{node}", name, args, st["answer"], c["answer"]))
    st["answer"] = c["answer"]
open(p, "w", encoding="utf-8", newline="").write(json.dumps(d, indent=1, ensure_ascii=False) + "\n")
for t in taken:
    print("TAKEN b%d s%d %s %s %s: %s -> %s" % (t[0], t[1], t[2], t[3], json.dumps(t[4]), json.dumps(t[5]), json.dumps(t[6])))
print(len(taken), "taken")
