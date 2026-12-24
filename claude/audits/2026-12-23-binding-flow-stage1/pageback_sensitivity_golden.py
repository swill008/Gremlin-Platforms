# ONE-TIME (PAGEBACK, stage 1 wave 2): trims the Sensitivity backend's saved answers
# (native/crates/ui/src/backends/sensitivity/testdata/expected.json) of the page asks that no longer exist:
# the pane calls (canDelete, paneDirty, endPane) and the Undo relay (the held reads orderedItems, deviceUuid,
# layoutState and applyEdit of 05 S127, removed by D8: the write records its own step).
# Every other value of every step stays as it was (U1 a, FAULT rule: nothing else may change).
# Usage: python3 pageback_sensitivity_golden.py <expected.json> (rewrites it in place).
import json
import re
import sys
from collections import OrderedDict

GONE = re.compile(r'^(canDelete|paneDirty|endPane|applyEdit)\(')
HELD = ['orderedItems([])', 'deviceUuid([])', 'layoutState([])']


def trim(items):
    out = []
    i = 0
    while i < len(items):
        if items[i:i + 3] == HELD and any(
                s.startswith('applyEdit(') for s in items[i + 3:i + 4]):
            i += 3
            continue
        if isinstance(items[i], str) and GONE.match(items[i]):
            i += 1
            continue
        out.append(items[i])
        i += 1
    return out


def walk(node):
    if isinstance(node, dict):
        for key, value in node.items():
            if isinstance(value, list) and value and all(isinstance(v, str) for v in value):
                node[key] = trim(value)
            elif isinstance(value, list) and not value:
                continue
            else:
                walk(value)
    elif isinstance(node, list):
        for value in node:
            walk(value)


path = sys.argv[1]
raw = open(path, newline='').read()
data = json.loads(raw, object_pairs_hook=OrderedDict)
walk(data)
text = json.dumps(data, indent=1, ensure_ascii=False)
if raw.endswith('\n'):
    text += '\n'
open(path, 'w', newline='').write(text)
