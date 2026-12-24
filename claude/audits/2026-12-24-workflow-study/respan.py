# Re-cut agent spans: the first transcript line carries the workflow's start time, so use the second line.
import json, glob, os, statistics as st
from datetime import datetime, timedelta
base = 'C:/Users/Stacie/.claude/projects/E--RustBuild-wt-plugins-study/5d59b056-30e8-4cb8-8f95-a2b70ab67a22/subagents/workflows/'
def p(s): return datetime.fromisoformat(s.replace('Z', '+00:00')) - timedelta(hours=6)
rows = []
for wf in glob.glob(base + 'wf_*'):
    for f in glob.glob(wf + '/agent-*.jsonl'):
        mf = f[:-6] + '.meta.json'
        meta = json.load(open(mf, encoding='utf8')) if os.path.exists(mf) else {}
        ts = []
        with open(f, encoding='utf8', errors='replace') as fh:
            for line in fh:
                i = line.find('"timestamp":"')
                if i >= 0: ts.append(line[i+13:i+37])
        if len(ts) < 2: continue
        a0, a1, b = p(ts[0]), p(ts[1]), p(ts[-1])
        rows.append((meta.get('description') or '', meta.get('model') or '', a0, a1, b))
t17 = datetime(2026, 12, 23, 17, 0).astimezone().replace(tzinfo=None)
lab = [r for r in rows if r[0] and r[4].replace(tzinfo=None) >= datetime(2026,12,23,17,0)]
def mins(a, b): return (b - a).total_seconds() / 60
old = sum(mins(r[2], r[4]) for r in lab); new = sum(mins(r[3], r[4]) for r in lab)
print('labelled since 17:00:', len(lab), 'agent-min old', round(old), 'new', round(new))
def kind(l):
    for k in ('RECHECK', 'CHECK', 'REVIEW', 'APPLY'):
        if l.startswith(k): return k
    return 'OTHER'
for k in ('CHECK', 'REVIEW', 'RECHECK', 'APPLY', 'OTHER'):
    o = [mins(r[2], r[4]) for r in lab if kind(r[0]) == k]; n = [mins(r[3], r[4]) for r in lab if kind(r[0]) == k]
    if n: print(k, len(n), 'sum old/new', round(sum(o)), round(sum(n)), 'median old/new', round(st.median(o), 1), round(st.median(n), 1), 'max new', round(max(n), 1))
chk = sum(mins(r[3], r[4]) for r in lab if kind(r[0]) in ('CHECK', 'REVIEW', 'RECHECK'))
print('check share new', round(100 * chk / new), '%')
for m in ('opus', 'sonnet'):
    o = [mins(r[2], r[4]) for r in lab if m in r[1]]; n = [mins(r[3], r[4]) for r in lab if m in r[1]]
    print(m, len(n), 'median old/new', round(st.median(o), 1), round(st.median(n), 1))
print('longest (new spans):')
for r in sorted(lab, key=lambda r: -mins(r[3], r[4]))[:12]:
    print('  ', r[0], r[1], r[3].strftime('%H:%M'), r[4].strftime('%H:%M'), round(mins(r[3], r[4]), 1), '(old', round(mins(r[2], r[4]), 1), ')')
# running agents per minute, 17:00-05:02
start = datetime(2026, 12, 23, 17, 0); T = 722
def run(idx):
    c = [0] * T
    for r in lab:
        a = r[idx].replace(tzinfo=None); b = r[4].replace(tzinfo=None)
        for m in range(T):
            t = start + timedelta(minutes=m)
            if a <= t < b: c[m] += 1
    return c
co, cn = run(2), run(3)
print('min with <=2 running: old', sum(x <= 2 for x in co), 'new', sum(x <= 2 for x in cn), 'of', T)
for h in range(12):
    print('hour', (17 + h) % 24, 'avg old', round(sum(co[h*60:(h+1)*60]) / 60, 1), 'new', round(sum(cn[h*60:(h+1)*60]) / 60, 1), 'peak new', max(cn[h*60:(h+1)*60]))
print('--- named')
for r in sorted(lab, key=lambda r: r[3]):
    if r[0] in ('CONTRACT-REVIEW','ARCHITECT','CHECK-FX-FLOW','CHECK-COMPILE-B','CHECK-EDCANVAS','APPLY-EDCANVAS','APPLY-ROWS-QML','CHECK-ROWS-QML','CONTRACT-CONFIRM','CONTRACT-CONFIRM2'):
        print('  ', r[0], r[3].strftime('%H:%M'), r[4].strftime('%H:%M'), round(mins(r[3], r[4]), 1))
