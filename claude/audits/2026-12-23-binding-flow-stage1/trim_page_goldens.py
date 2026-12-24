# ONE-TIME
# Trims the five binding-page replays recorded from the old Python program
# (native/crates/ui/src/binding_pages/*/testdata/golden.json) to what Stage 1 keeps
# (user's answer 3 a, 2026-12-23): the action pane's calls, the child-row Delete, the pane's draft
# fakes and the page-Undo-only states go; everything else stays as recorded. A record, not program
# code: run once by ROWS-RUST on bf/rows-rust; the VM then rewrites the values the program now
# gives (GOLDEN_WRITE=1, U1 a)'s diff rule).
#
# Rules:
# - Steps whose op is a pane call (beginPane, beginNewAction, paneDirty, commitPane, discardPane,
#   endPane), the child-row Delete (deleteAction, 16 S124: no action rows), the pane's draft fakes
#   (draft_append, draft_clear) or drop_steps (the page's own Undo list, now the profile's) go; so
#   does a "repeat" of one of them. Every other step stays, after them too (the lead's S5 answer:
#   the steps whose own operations the spec keeps are kept and regenerated at the VM check).
# - set_state loses "waits" and "outdated" (the pane's states); a set_state left empty goes.
# - The props "paneDirty" and "paneKey" go (no pane).
#
# Usage: python -I trim_page_goldens.py <binding_pages folder>

import json
import sys
from pathlib import Path

PAGES = ["control_layout", "hardware_layout", "keyboard_layout", "logical_layout", "osc_layout"]
PANE_OPS = {"beginPane", "beginNewAction", "paneDirty", "commitPane", "discardPane", "endPane",
            "deleteAction", "draft_append", "draft_clear", "drop_steps"}
PANE_STATE = {"waits", "outdated"}
PANE_PROPS = {"paneDirty", "paneKey"}


def op_name(step):
    op = step["op"]
    return op["call"] if op["op"] == "repeat" else op["op"]


def trim(golden):
    report = {"steps_dropped": 0}
    for scenario in golden["scenarios"]:
        kept = []
        for step in scenario["steps"]:
            name = op_name(step)
            if name in PANE_OPS:
                report["steps_dropped"] += 1
                continue
            if step["op"]["op"] == "set_state":
                state = {k: v for k, v in step["op"]["state"].items() if k not in PANE_STATE}
                if not state:
                    report["steps_dropped"] += 1
                    continue
                step["op"]["state"] = state
            for prop in PANE_PROPS:
                step.get("props", {}).pop(prop, None)
            kept.append(step)
        scenario["steps"] = kept
    return report


def main(folder):
    for page in PAGES:
        path = Path(folder) / page / "testdata" / "golden.json"
        golden = json.loads(path.read_text(encoding="utf-8"))
        report = trim(golden)
        steps = sum(len(s["steps"]) for s in golden["scenarios"])
        text = json.dumps(golden, separators=(",", ":"), ensure_ascii=False) + "\n"
        path.write_text(text, encoding="utf-8", newline="\n")
        print(f"{page}: {steps} steps kept, {report['steps_dropped']} dropped")


if __name__ == "__main__":
    main(sys.argv[1])
