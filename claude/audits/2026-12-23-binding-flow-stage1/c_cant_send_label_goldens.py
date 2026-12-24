# ONE-TIME (job 69, checkpoint C, after GP2 8fd35a6ca).
"""cantsend.py OLD OUT: the can't-send vJoy label in its new form (GP2, 8fd35a6ca): "vJoy N <control>" (no " · ") becomes
"vJoy N · <control>", with the module's name in front where the same top-level record's sendable chips already show
"<name> vJoy N · ...". Only those strings change; the counts are printed for the U1 a) list."""
import json, re, sys, collections
CTL = r'(Button \d+|Hat \d+|[XYZ] Axis|[XYZ] Rotation|Slider \d+|Dial \d+)'
OLD = re.compile(r'(⚠ |Map to vJoy: )vJoy (\d+) ' + CTL)
NAMED = re.compile(r'([A-Z][\w-]*(?: [A-Z][\w-]*)*) vJoy (\d+) · ')
count = collections.Counter(); examples = {}
def fix_text(s, names):
    def rep(m):
        pre, n, ctl = m.group(1), m.group(2), m.group(3)
        new = pre + (names[n] + ' ' if n in names else '') + f'vJoy {n} · {ctl}'
        key = (m.group(0), new); count[key] += 1
        return new
    return OLD.sub(rep, s)
def names_in(node):
    t = json.dumps(node, ensure_ascii=False)
    return {m.group(2): m.group(1) for m in NAMED.finditer(t) if m.group(1) not in ('Map to', 'Map')}
def walk(node, names):
    if isinstance(node, dict): return {k: walk(v, names) for k, v in node.items()}
    if isinstance(node, list): return [walk(v, names) for v in node]
    if isinstance(node, str): return fix_text(node, names)
    return node
src, out = sys.argv[1:3]
raw = open(src, encoding='utf-8', newline='').read(); crlf = '\r\n' in raw; d = json.loads(raw.replace('\r\n', '\n'))
def top_units(d):
    # the unit whose own sendable chips name the module: each run (it names its scenario), else each top-level value
    out = {}
    for k, val in d.items():
        if k == 'runs':
            out[k] = [walk(v, names_in(v)) for v in val]
        elif isinstance(val, dict) and k in ('index', 'packs'):
            out[k] = walk(val, names_in(val))
        else:
            out[k] = walk(val, {})
    return out
new = top_units(d)
dump = lambda o, i, e, sep: json.dumps(o, indent=i, ensure_ascii=e, separators=sep)
fmt = [(i, e, nl, sep) for i in (None, 0, 1, 2) for e in (True, False) for nl in ('', '\n') for sep in (None, (',', ':')) if dump(d, i, e, sep) + nl == raw.replace('\r\n', '\n')]
assert fmt, 'format unknown'
i, e, nl, sep = fmt[0]; text = dump(new, i, e, sep) + nl
open(out, 'w', encoding='utf-8', newline='').write(text.replace('\n', '\r\n') if crlf else text)
print(src, 'format', fmt[0], 'crlf' if crlf else 'lf', 'strings changed', sum(count.values()))
for (a, b), c in count.most_common(12): print(f'  {c:4d}  {a!r} -> {b!r}')
