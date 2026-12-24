# ONE-TIME
"""FORMS-A (Stage 1 wave 2): trims the Python-recorded replays of the action editors' backend and
rule engines of what the spec removed (child lists, the Root and Reference kinds, `inputItemChanged`,
the pick lists), and gives each backend step the box it is for.

    python3 forms_a_trim_goldens.py <repo root>

Run once, on the files as they were at bf/stage1 (92d2c9243); the trimmed files are the commit.
Nothing is regenerated here: the answers are the recorded ones, only dropped or reshaped where the
call itself lost a part (L14, L6). Whether the new code answers the rest the same is for the
fixture run to say (U1 a): a diff there that is not an old-layout part is a fault.

What it does, by file (paths under native/crates/ui/src/):
- action_editors/testdata/base_golden.json: drops the append, drop and remove steps, the `root`
  pair of each `compat` list and the `later:inputItemChanged` effects; drops `is_root` and
  `enumeration_index` from the scenarios.
- action_editors/testdata/simple_golden.json: drops the Chain and Root scenarios, the
  `inputItemChanged` effects and `enumeration_index`.
- action_editor_backend/testdata/{simple,rest_a,rest_curve,macro,detached}.json: each step of a
  binding gets `box`, the box id of its `who` (the old `<root>#<node>`), found by walking the old
  tree (breadth first, as `action_tree` did) over `test/golden_files/profile/actions_all.xml` and
  following each step's recorded `tree`; steps for a node that is not a box of that file (a
  created action) or of the Root or Reference kind are dropped, so are the steps of the removed
  calls; `base_state` loses `is_root` and `enumeration_index`; `simple_state` loses
  `enumeration_index`; `setXboxTarget` answers true or false; `controlPicker` answers the number
  the test world now gives; `tree` goes; `inputItemChanged` lines go from the logs.
"""
import json
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

KNOWN = {
    "axis-delta", "axis-sensitivity", "chain", "change-mode", "condition", "description",
    "double-tap", "dual-axis-deadzone", "hat-buttons", "load-profile", "macro", "map-to-keyboard",
    "map-to-logical-device", "map-to-mouse", "map-to-vjoy", "map-to-xbox", "merge-axis",
    "pause-resume", "play-sound", "reference", "response-curve", "root", "run-command",
    "send-osc", "smart-toggle", "split-axis", "tempo", "text-to-speech",
}
FIXED = {
    "axis-delta": [("positive", "positive-actions"), ("negative", "negative-actions")],
    "condition": [("true", "true-actions"), ("false", "false-actions")],
    "double-tap": [("single", "single-actions"), ("double", "double-actions")],
    "dual-axis-deadzone": [("first", "output1-actions"), ("second", "output2-actions")],
    "merge-axis": [("children", "actions")],
    "root": [("children", "actions")],
    "smart-toggle": [("children", "actions")],
    "split-axis": [("lower", "lower-actions"), ("upper", "upper-actions")],
    "tempo": [("long", "long-actions"), ("short", "short-actions")],
}
HAT_4 = ["North", "East", "South", "West", "Center"]
HAT_8 = ["North", "North-East", "East", "South-East", "South", "South-West", "West",
         "North-West", "Center"]

DROP_CALLS = {
    "get_actions", "library_create", "data.insert_action", "binding.sync_data",
    "binding.move_action", "binding.remove_action", "library.release", "can_move",
    "compatible_inputs", "actionsDroppedBy", "setButtonCount", "item_changed",
    "binding.rootActionChanged", "ap_switch_facts", "ap_new_instance", "ap_pick_list",
    "library.used_elsewhere", "library.get_action", "library.adopt", "binding.append_action",
}
DROP_PROPS = {"sequenceIndex", "rootActionId", "lastInContainer"}
GONE_KINDS = {"root", "reference"}


def dump_lines(v):
    """The editors' goldens: one token per line, no indent."""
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


def dump_backend(v):
    return json.dumps(v, indent=1, ensure_ascii=False) + "\n"


# ---- the old action tree (core/action_tree.rs before wave 1), breadth first ---------------------

def prop_value(a, name):
    for p in a.findall("property"):
        n = p.find("name")
        if n is not None and (n.text or "").strip() == name:
            v = p.find("value")
            return (v.text or "").strip() if v is not None else None
    return None


def chain_slots(a):
    out = []
    for e in a:
        if e.tag.startswith("chain-") and e.tag[6:].isdigit():
            out.append((int(e.tag[6:]), e))
    return [e for _, e in sorted(out, key=lambda t: t[0])]


def selectors(a):
    tag = a.get("type")
    if tag in FIXED:
        return [s for s, _ in FIXED[tag]]
    if tag == "chain":
        return [str(i) for i in range(max(len(chain_slots(a)), 1))]
    if tag == "hat-buttons":
        count = prop_value(a, "button-count")
        names = list(HAT_8 if count == "8" else HAT_4)
        for e in a:
            if e.tag != "property" and e.find("action-id") is not None and e.tag not in names:
                names.append(e.tag)
        return names
    if tag in KNOWN:
        return []
    return ["children"]


def all_ids(e, out):
    for c in e:
        if c.tag == "action-id":
            out.append((c.text or "").strip())
        else:
            all_ids(c, out)


def container_ids(lib, a, sel):
    if sel not in selectors(a):
        return None
    live = lambda ids: [i for i in ids if i in lib]
    tag = a.get("type")
    if tag not in KNOWN:
        ids = []
        all_ids(a, ids)
        return live(ids)
    if tag == "chain":
        slots = chain_slots(a)
        el = slots[int(sel)] if int(sel) < len(slots) else None
    else:
        want = dict(FIXED.get(tag, [])).get(sel, sel)
        el = next((c for c in a if c.tag == want and not c.attrib), None)
    if el is None:
        return []
    return live([(c.text or "").strip() for c in el if c.tag == "action-id"])


def build_tree(lib, root):
    nodes = []
    queue = [(root, [])]
    while queue:
        action, above = queue.pop(0)
        nodes.append(action)
        if action in above:
            continue
        path = above + [action]
        a = lib.get(action)
        if a is None:
            continue
        for sel in selectors(a):
            for child in container_ids(lib, a, sel) or []:
                queue.append((child, path))
    return nodes


# ---- the trims ----------------------------------------------------------------------------------

def trim_base(path):
    d = json.loads(path.read_text())
    for sc in d:
        sc.pop("is_root", None)
        sc.pop("enumeration_index", None)
        steps, results = [], []
        for st, r in zip(sc["steps"], sc["results"]):
            if st[0] in ("append", "drop", "remove"):
                continue
            if st[0] == "compat":
                st[2] = [pr for pr in st[2] if pr[1] != "root"]
            r["effects"] = [e for e in r["effects"] if not e.startswith("later:inputItemChanged")]
            steps.append(st)
            results.append(r)
        sc["steps"], sc["results"] = steps, results
    path.write_text(dump_lines(d))


def trim_simple(path):
    d = json.loads(path.read_text())
    out = []
    for sc in d:
        if sc["model"] in ("chain", "root"):
            continue
        sc.pop("enumeration_index", None)
        for r in sc["results"]:
            r["effects"] = [e for e in r["effects"] if "inputItemChanged" not in e]
        out.append(sc)
    path.write_text(dump_lines(out))


def fix_answer(step, box):
    name = step["name"]
    ans = step.get("answer")
    if name == "base_state" and isinstance(ans, list) and len(ans) == 6:
        step["answer"] = [ans[0], ans[1], ans[4], ans[5]]
    elif name == "simple_state" and isinstance(ans, dict):
        ans.pop("enumeration_index", None)
    elif name == "setXboxTarget" and "error" not in step:
        step["answer"] = isinstance(ans, dict) and "item" in ans
    elif name == "controlPicker" and isinstance(ans, int):
        step["answer"] = 9000 + sum(box.encode()) % 1000
    step["log"] = [line for line in step.get("log", []) if "inputItemChanged" not in line]
    step.pop("tree", None)


def trim_backend(path, lib, bindings_only=True):
    d = json.loads(path.read_text())
    kept = dropped = 0
    for b in d.get("bindings", []):
        tree = build_tree(lib, b["root"])
        steps = []
        for st in b["steps"]:
            node = int(st["who"].rsplit("#", 1)[1])
            box = tree[node] if node < len(tree) else None
            new_tree = st.get("tree")
            drop = (
                st["name"] in DROP_CALLS
                or (st["name"] == "base_get" and st["args"] and st["args"][0] in DROP_PROPS)
                or box is None
                or box not in lib
                or lib[box].get("type") in GONE_KINDS
            )
            if new_tree is not None:
                tree = new_tree
            if drop:
                dropped += 1
                continue
            st["box"] = box
            fix_answer(st, box)
            if "props" in st:
                st["props"] = {k: v for k, v in st["props"].items()
                               if k in lib and lib[k].get("type") not in GONE_KINDS}
            steps.append(st)
            kept += 1
        b["steps"] = steps
    for sc in d.get("scenarios", []):
        steps = []
        for st in sc["steps"]:
            if st["name"] in DROP_CALLS or (
                st["name"] == "base_get" and st["args"] and st["args"][0] in DROP_PROPS
            ):
                dropped += 1
                continue
            fix_answer(st, "")
            steps.append(st)
            kept += 1
        sc["steps"] = steps
    path.write_text(dump_backend(d))
    print(f"{path.name}: {kept} steps kept, {dropped} dropped")


def main(root):
    root = Path(root)
    ui = root / "native/crates/ui/src"
    trim_base(ui / "action_editors/testdata/base_golden.json")
    trim_simple(ui / "action_editors/testdata/simple_golden.json")
    text = (root / "test/golden_files/profile/actions_all.xml").read_text(encoding="utf-8-sig")
    lib = {a.get("id"): a for a in ET.fromstring(text).find("library")}
    for name in ("simple", "rest_a", "rest_curve", "macro", "detached"):
        trim_backend(ui / f"action_editor_backend/testdata/{name}.json", lib)


if __name__ == "__main__":
    main(sys.argv[1])
