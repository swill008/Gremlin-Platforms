# ONE-TIME (cfix-ga, checkpoint C, the lead's condition_golden item, U1 a).
# Usage: python -I cfix_ga_condition_mode_shift.py native/crates/ui/src/action_editors/testdata/condition_golden.json
# Since 16 S41 `add 6` makes a Current Mode test (the old program refused 6), appended at the end of the list. The
# recording addresses tests by position, so each later position-addressed step (remove, and every step whose second
# item is a test's index) is moved to the position its recorded test has now: its index grows by the number of
# Current Mode tests added before that test in the list (none for a test above them). A `remove` from the end keeps
# its form (-1 -> -2 past one Current Mode test); an index past the old list stays past the new one (unchanged
# when it already is). The old list's
# changes are read from the recorded states (`n`), so an `add` that added nothing moves nothing.
import json, sys

INDEXED = {"lower", "upper", "pressed", "test", "hat", "vdev", "vid", "vtype", "kb", "joy", "osc", "logical"}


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


p = sys.argv[1]
raw = open(p, encoding="utf-8", newline="").read()
golden = json.loads(raw)
assert dump_lines(golden) + "\n" == raw or dump_lines(golden) == raw, "format does not round-trip"
end_nl = raw.endswith("\n")
moved = []
for sc in golden:
    n_old = sc["state0"]["n"]
    new = list(range(n_old))  # each new slot: the old test it holds (an int id), or None for a Current Mode test
    ids = list(range(n_old))  # the old list, as ids
    next_id = n_old
    for k, (step, res) in enumerate(zip(sc["steps"], sc["results"])):
        op = step[0]
        n_after = res["state"]["n"]

        def new_index(i):
            if i < 0:
                if -i > len(ids):
                    return i - (len(new) - len(ids))  # out of range before, out of range now
                pos = new.index(ids[i])
                return pos - len(new)
            if i >= len(ids):  # out of range before: kept out of range now
                return i if i >= len(new) else i + (len(new) - len(ids))
            return new.index(ids[i])

        if op in INDEXED or op == "remove":
            i = step[1]
            j = new_index(i)
            if j != i:
                moved.append((sc["name"], k, json.dumps(step), j))
                step[1] = j
        if op == "add":
            if step[1] == 6:
                assert n_after == len(ids), (sc["name"], k)  # the old program refused it
                new.append(None)
            elif n_after == len(ids) + 1:
                ids.append(next_id); new.append(next_id); next_id += 1
        elif op == "remove" and n_after == len(ids) - 1:
            # the old step removed its index (the moved one names the same test now)
            gone = new[step[1]]
            assert gone is not None, (sc["name"], k)
            ids.remove(gone)
            new.remove(gone)
        assert n_after == len(ids), (sc["name"], k, op, n_after, len(ids))
text = dump_lines(golden) + ("\n" if end_nl else "")
open(p, "w", encoding="utf-8", newline="").write(text)
for m in moved:
    print("MOVED %s step %d %s -> index %d" % m)
print(len(moved), "steps moved")
