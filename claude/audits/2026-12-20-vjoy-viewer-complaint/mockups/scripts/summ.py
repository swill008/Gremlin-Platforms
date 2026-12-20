import collections
import sys
import xml.etree.ElementTree as ET

t = ET.parse(sys.argv[1]).getroot()
lib = {}
for a in t.find("library"):
    props = {}
    for p in a.findall("property"):
        props[p.findtext("name")] = p.findtext("value")
    kids = [x.text for x in a.iter("action-id")]
    lib[a.get("id")] = (a.get("type"), props, kids, a)


def walk(aid, depth=0, out=None):
    typ, props, kids, el = lib[aid]
    out.append((typ, props))
    # children: action-id elements inside actions
    for c in el.iter("action-id"):
        if c.text in lib and c.text != aid:
            walk(c.text, depth + 1, out)
    return out


targets = collections.Counter()
per = []
for inp in t.find("inputs"):
    dev = inp.findtext("device-id")[:8]
    it = inp.findtext("input-type")
    iid = inp.findtext("input-id")
    mode = inp.findtext("mode")
    root = inp.findtext("action-configuration/root-action")
    acts = walk(root, out=[])
    for typ, props in acts:
        if typ == "map-to-vjoy":
            key = (
                props.get("vjoy-device-id"),
                props.get("vjoy-input-type"),
                props.get("vjoy-input-id"),
            )
            targets[key] += 1
            per.append(
                (
                    dev,
                    mode,
                    it,
                    iid,
                    key,
                    props.get("axis-mode"),
                    props.get("button-inverted"),
                )
            )
        elif typ == "change-mode":
            per.append(
                (
                    dev,
                    mode,
                    it,
                    iid,
                    ("change-mode", props.get("change-type"), props.get("name")),
                    None,
                    None,
                )
            )
print("first action el:")
print(ET.tostring(next(iter(t.find("library"))), encoding="unicode")[:1500])
for p in per:
    print(p)
print("--- targets by vjoy device/type")
bydev = collections.defaultdict(list)
for (d, ty, i), n in sorted(
    targets.items(), key=lambda kv: (str(kv[0][0]), str(kv[0][1]), int(kv[0][2] or 0))
):
    bydev[(d, ty)].append(i if n == 1 else f"{i}x{n}")
for k, v in bydev.items():
    print(k, len(v), ",".join(v))
