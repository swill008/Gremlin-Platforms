import json, os, sys, time, glob
sys.stdout.reconfigure(encoding='utf-8', line_buffering=True)
BASE = 'C:/Users/Stacie/.claude/projects/E--RustBuild-wt-plugins-study/25170393-7c3b-4180-bce1-45afec0616b0/subagents'
BOX = 'Z:/projects/program-plugins'
Q = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'READY-QUEUE.md')
def busy():
    now = time.time(); out = []
    for f in glob.glob(BASE + '/**/agent-*.jsonl', recursive=True):
        age = now - os.path.getmtime(f)
        if age < 240:
            meta = f[:-6] + '.meta.json'
            try: label = json.load(open(meta, encoding='utf-8')).get('description', '?')
            except Exception: label = os.path.basename(f)[:14]
            out.append(f'{label} ({int(age)}s)')
    return out
def box_age():
    newest = 0
    for sub in ('src', 'findings', 'review'):
        for f in glob.glob(f'{BOX}/{sub}/*'):
            try: newest = max(newest, os.path.getmtime(f))
            except OSError: pass
    return int((time.time() - newest) / 60) if newest else -1
def box_load():
    try:
        lines = [l.rstrip() for l in open(BOX + '/review/box-load.md', encoding='utf-8') if l.strip()]
    except OSError:
        return 'box-load.md missing'
    keep = [l for l in lines if any(k in l.lower() for k in ('helpers', 'builds', 'free', 'of 14', 'of 4'))][:4]
    return ' | '.join(keep)[:400] or (' | '.join(lines[:3])[:400])
def report():
    b = busy()
    print(time.strftime('%H:%M'), f'SLOT-CHECK: PC agents writing in the last 4 min: {len(b)} of 20: ' + (', '.join(b) or 'none')
          + f'. Box: newest shared-folder file {box_age()} min old. Ask: can more run in parallel on the PC, does the box need work, has any workflow finished or stalled?')
    try: q = [l.rstrip() for l in open(Q, encoding='utf-8') if l.startswith('- [ ]')]
    except OSError: q = []
    print('BOX LOAD: ' + box_load())
    print('READY QUEUE: ' + (str(len(q)) + ' open' if q else 'empty'))
    for l in q[:8]: print(l)
if __name__ == '__main__':
    if '--once' in sys.argv: report(); sys.exit(0)
    while True:
        time.sleep(300); report()
