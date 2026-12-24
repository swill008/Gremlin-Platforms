"""ONE-TIME (job 69 checkpoint C, C regen item E): regenerates test/golden_files/
history_window_backend_expected.json from the program's own output. Never part of a build.

  fixture GOLDEN SNAPSHOTS main|e10   put the snapshots that capture_history_backend_snapshots.patch's
                                      test wrote (ProfileModel::input_snapshot) into the History files
  answers GOLDEN CAPTURE scope|bytes  take the program's answers that capture_history_backend.patch's
                                      test wrote, ONLY for the calls in the scope; any other call that
                                      differs is a FAULT: its old value is kept and it is listed

The file's line endings are kept; every other byte stays as it was."""
import json
import sys

IN_SCOPE = ("e6", "e7", "e10", "e52")  # the 24 detail calls of the review list (item E)


def load(path):
    raw = open(path, "rb").read()
    crlf = b"\r\n" in raw
    text = raw.decode("utf-8").replace("\r\n", "\n")
    doc = json.loads(text)
    assert json.dumps(doc, indent=1, ensure_ascii=False) + "\n" == text, "not the file's own form"
    return doc, crlf


def save(path, doc, crlf):
    text = json.dumps(doc, indent=1, ensure_ascii=False) + "\n"
    if crlf:
        text = text.replace("\n", "\r\n")
    open(path, "wb").write(text.encode("utf-8"))


def fixture(path, snaps_path, which):
    doc, crlf = load(path)
    snaps = json.load(open(snaps_path))
    chain, nothing, unreached = snaps["chain"], snaps["reaches_nothing"], snaps["unreached"]
    changed = []

    def group_sides(entry):
        for side in ("before", "after"):
            for part in entry[side]:
                if isinstance(part, dict) and part.get("title") == "Input A":
                    assert "<root-action>11111111" in part["side"]["input"]
                    assert (side == "before") == bool(part["side"]["actions"])
                    part["side"] = chain if side == "before" else nothing

    for area, text in doc["files"].items():
        lines = text.splitlines()
        for i, line in enumerate(lines):
            entry = json.loads(line)
            assert json.dumps(entry) == line
            eid = entry.get("id")
            if which == "main" and eid == "e6":
                assert len(entry["before"]["actions"]) == 3 and entry["after"]["actions"] == []
                entry["before"], entry["after"] = chain, nothing
            elif which == "main" and eid == "e7":
                assert entry["before"] is None and "99999999" in entry["after"]["input"]
                entry["after"] = unreached
            elif which == "main" and eid in ("e48", "e52"):
                group_sides(entry)
            elif which == "e10" and eid == "e10":
                # The "<broken" block is the case (unreadable on purpose) and stays.
                assert entry["before"]["actions"] == ["<broken"] and "actions" not in entry["after"]
                entry["before"] = {"input": chain["input"], "actions": ["<broken"]}
                entry["after"] = {"input": nothing["input"]}
            else:
                continue
            lines[i] = json.dumps(entry)
            changed.append(eid)
        doc["files"][area] = "".join(line + "\n" for line in lines)
    save(path, doc, crlf)
    print("snapshots changed:", changed)


def answers(path, capture_path, scope):
    doc, crlf = load(path)
    cap = json.load(open(capture_path))
    taken, faults = [], []
    for index, call in enumerate(doc["calls"]):
        method, args, out = call["method"], call["args"], call["out"]
        rust = cap.get(str(index))
        if rust is None or method in ("read", "tags"):
            continue
        if method == "detail":
            new = [json.dumps(v) for v in rust]
            same = [json.loads(o) == v for o, v in zip(out, rust)]
        elif method in ("summary", "clear_all", "restore"):
            value, ok = rust
            new = json.dumps(value) if method != "restore" else [json.dumps(value), ok]
            same = [json.loads(out) == value] if method != "restore" else [
                json.loads(out[0]) == value and out[1] == ok]
        else:
            if method == "visible" and args == ["", ""]:
                continue  # made ids, compared blanked by the test
            new, same = rust, [out == rust]
        if all(same):
            continue
        label = f"{index} {method} {json.dumps(args, ensure_ascii=False)}"
        ok_scope = (
            (scope == "scope" and method == "detail" and args[0] in IN_SCOPE)
            or (scope == "bytes" and method in ("summary", "clear_all"))
        )
        if not ok_scope:
            faults.append(label)
            continue
        if method == "detail":
            call["out"] = [n if not s else o for n, s, o in zip(new, same, out)]
        else:
            call["out"] = new
        taken.append(label)
    save(path, doc, crlf)
    print("TAKEN", len(taken))
    print("\n".join(taken))
    print("FAULT (old kept)", len(faults))
    print("\n".join(faults))


if __name__ == "__main__":
    {"fixture": fixture, "answers": answers}[sys.argv[1]](*sys.argv[2:])
