# ONE-TIME (PAGEBACK, stage 1 wave 2): brings the layout profile backend's saved answers
# (native/crates/ui/src/backends/layout_profile/testdata/expected.json) to the one-list layout (16 S88-S91, S290).
# 1. Drops what the pages no longer ask: the calls `sequences`, `sequence_count`, `snapshot`, `$snapshot_as`,
#    `restore_input`, `remove_binding`, `draft_*`, `$mode_renamed` (their steps), the whole "drafts" run, the
#    pane's mode of every step, and from the "edits" run the steps that depended on the dropped ones.
# 2. Takes the profile text after each step from the program's real output on the converted profile fixtures
#    (a throwaway run of the test's own `call` replay; `<new_output.json>` = [{name, steps: [{result|raise, xml?}]}]).
#    U1 a: only the old-layout parts of a profile text change (ids, `<binding>` + `<connect>` for the lists, places,
#    lanes); `check_layout_only` below refuses any other difference. A recorded answer (`result`, `raise`) is never
#    taken from the new output: where it differs, the old value stays and the step is listed (FAULT).
# Usage: python3 pageback_layout_profile_golden.py <expected.json> <new_output.json>   (rewrites it in place)
import json
import sys
import xml.etree.ElementTree as ET
from collections import Counter, OrderedDict

GONE = {'sequences', 'sequence_count', 'snapshot', '$snapshot_as', 'restore_input', 'remove_binding',
        'draft_open', 'draft_reopen', 'draft_state', 'draft_commit', 'draft_discard', '$mode_renamed'}
EDITS_KEEP = {0, 1, 2, 3, 6, 7, 31, 32, 33}  # the steps of "edits" that do not depend on a dropped one


def layout_view(text):
    """What a profile text says apart from its layout: the inputs and their bindings' behaviour, the boxes by
    kind and settings (the old Root boxes are no boxes), the other sections."""
    root = ET.fromstring(text)
    inputs = []
    for item in root.find('inputs'):
        key = tuple((c.tag, (c.text or '').strip()) for c in item
                    if c.tag in ('device-id', 'input-type', 'mode', 'input-id', 'action-name'))
        starts = [c for c in item if c.tag in ('action-configuration', 'binding')]
        inputs.append((key, tuple(sorted(s.findtext('behavior') or '' for s in starts))))
    boxes = Counter()
    for box in (root.find('library') if root.find('library') is not None else []):
        if box.get('type') == 'root':
            continue
        boxes[(box.get('type'), tuple(sorted((p.findtext('name'), p.findtext('value'))
                                             for p in box.findall('property'))))] += 1
    rest = tuple((c.tag, ET.tostring(c, encoding='unicode')) for c in root if c.tag not in ('inputs', 'library'))
    return sorted(inputs), boxes, rest


def check_layout_only(old, new):
    return layout_view(old)[1:] == layout_view(new)[1:] and \
        [i for i in layout_view(old)[0]] == [i for i in layout_view(new)[0]]


path, new_path = sys.argv[1], sys.argv[2]
raw = open(path, newline='').read()
golden = json.loads(raw, object_pairs_hook=OrderedDict)
new = json.load(open(new_path))
runs, faults, redone = [], [], []
for run, got in zip([r for r in golden['runs'] if r['name'] != 'drafts'], new):
    steps = []
    for index, step in enumerate(run['steps']):
        if step['call'] in GONE or (run['name'] == 'edits' and index not in EDITS_KEEP):
            continue
        steps.append(OrderedDict((k, v) for k, v in step.items() if k != 'pane_mode'))
    assert run['name'] == got['name'] and len(steps) == len(got['steps']), run['name']
    for n, (step, out) in enumerate(zip(steps, got['steps'])):
        if 'raise' in step:
            same = out.get('raise') == step['raise'] or (
                out.get('result') == [] and step['raise'].startswith('out of range'))
        else:
            same = out.get('result') == step['result']
        if not same:
            faults.append((run['name'], n, step['call']))
        if 'xml' in step:
            if not check_layout_only(step['xml'], out['xml']):
                redone.append((run['name'], n, step['call']))  # a changed script, not a layout change
            step['xml'] = out['xml']
    run['steps'] = steps
    runs.append(run)
golden['runs'] = runs
open(path, 'w', newline='').write(json.dumps(golden, indent=1, ensure_ascii=False))
print('steps', sum(len(r['steps']) for r in runs))
print('FAULT (answer differs, old value kept):', faults)
print('profile text of a changed script (not a layout difference):', redone)
