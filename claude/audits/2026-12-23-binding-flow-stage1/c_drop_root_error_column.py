# ONE-TIME (job 69, checkpoint C, U1 a): drops the root_error column (the third item) from every recorded
# `base_state` answer of the action editors' replays, because C cleanup 14 (29eedd157) removed root_error with
# the root action (16 S127-S131: no root box); the answer is now [activation, label, detached].
# Nothing else is touched; the replay test then compares every other leaf against the program.
# Usage: python -I c_drop_root_error_column.py <testdata json> ... (rewrites each in place; indent 1, final newline, the file's own line endings)
import json
import sys

for path in sys.argv[1:]:
    raw = open(path, encoding='utf-8', newline='').read()
    crlf = '\r\n' in raw
    raw = raw.replace('\r\n', '\n')
    golden = json.loads(raw)
    assert json.dumps(golden, indent=1, ensure_ascii=False) + '\n' == raw, path
    dropped = []

    def walk(node):
        if isinstance(node, dict):
            answer = node.get('answer')
            if node.get('name') == 'base_state' and isinstance(answer, list) and len(answer) == 4:
                dropped.append(answer.pop(2))
            for value in node.values():
                walk(value)
        elif isinstance(node, list):
            for value in node:
                walk(value)

    walk(golden)
    text = json.dumps(golden, indent=1, ensure_ascii=False) + '\n'
    open(path, 'w', encoding='utf-8', newline='').write(text.replace('\n', '\r\n') if crlf else text)
    print(path, len(dropped), sorted(set(map(str, dropped))))
