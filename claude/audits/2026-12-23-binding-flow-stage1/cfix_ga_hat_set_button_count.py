# ONE-TIME (cfix-ga, checkpoint C item C3, U1 a). Usage: python -I cfix_ga_hat_set_button_count.py <simple.json> <simple.json as at 92d2c9243> <actions_all.xml as at 7940da71a^> forms_a_trim_goldens.py
# The Hat binding (13) gets back its three recorded setButtonCount steps, which forms_a_trim_goldens.py dropped
# (DROP_CALLS); setButtonCount is still a call (hat_set_button_count), so the replay drives it. Each step is trimmed
# the way that script trims a kept step. actionsDroppedBy stays out: the program has no such call any more.
import copy, json, sys, importlib.util, xml.etree.ElementTree as ET
p, orig_p, xml_p, trim_p = sys.argv[1:5]
spec = importlib.util.spec_from_file_location("t", trim_p); t = importlib.util.module_from_spec(spec); spec.loader.exec_module(t)
lib = {a.get("id"): a for a in ET.fromstring(open(xml_p, encoding="utf-8-sig").read()).find("library")}
raw = open(p, encoding="utf-8", newline="").read()
d = json.loads(raw)
assert json.dumps(d, indent=1, ensure_ascii=False) + "\n" == raw
orig = json.load(open(orig_p, encoding="utf-8"))["bindings"][13]["steps"]
cur = d["bindings"][13]["steps"]
assert [s["name"] for s in orig] == ["actionsDroppedBy", "simple_state", "setButtonCount", "simple_state",
    "setButtonCount", "simple_state", "actionsDroppedBy", "simple_state", "setButtonCount", "simple_state"]
assert len(cur) == 5 and all(s["name"] == "simple_state" for s in cur)
box = cur[0]["box"]
assert box.startswith("3b09ef63") and all(s["box"] == box for s in cur)
out = []
for s in orig:
    if s["name"] == "actionsDroppedBy":
        continue  # no such call any more (gone with the action lists)
    if s["name"] == "simple_state":
        out.append(cur.pop(0)); continue
    st = copy.deepcopy(s)
    st["box"] = box
    t.fix_answer(st, box)
    if "props" in st:
        st["props"] = {k: v for k, v in st["props"].items() if k in lib and lib[k].get("type") not in t.GONE_KINDS}
    out.append(st)
assert not cur
d["bindings"][13]["steps"] = out
open(p, "w", encoding="utf-8", newline="").write(json.dumps(d, indent=1, ensure_ascii=False) + "\n")
print("binding 13:", [s["name"] for s in out])
