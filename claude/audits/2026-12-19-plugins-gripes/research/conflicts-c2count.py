import collections
import itertools
import json
import xml.etree.ElementTree as ET

cmds={c["id"]:c for c in json.load(open(r"E:\RustBuild\wt\act-merge\plugins\elite-dangerous\data\commands.json"))["commands"]}
def load(p):
    r=ET.parse(p).getroot(); out=collections.defaultdict(list)
    for el in r:
        for slot in el:
            if slot.tag in("Primary","Secondary") and slot.get("Device")=="Keyboard" and slot.get("Key"):
                mods=tuple(sorted(m.get("Key") for m in slot.findall("Modifier")))
                out[(slot.get("Key"),mods)].append(el.tag)
    return out
def analyse(p):
    b=load(p); unk=set()
    shared=0; pairs=0; same_area=0; same_group=0; strict=0; gen_only=0
    ex=[]
    for k,cs in b.items():
        cs=sorted(set(cs))
        if len(cs)<2: continue
        shared+=1
        for a,c in itertools.combinations(cs,2):
            if a not in cmds or c not in cmds: unk.update(x for x in(a,c) if x not in cmds); continue
            A,C=cmds[a],cmds[c]; pairs+=1
            if A["area"]==C["area"]: same_area+=1
            if A["area"]==C["area"] and A["group"]==C["group"]: same_group+=1
            # strict: same non-general area, or same general group
            if A["area"]==C["area"] and (A["area"]!="general" or A["group"]==C["group"]): strict+=1
        ex.append((k,cs))
    return b,shared,pairs,same_area,same_group,strict,ex,unk
for name,p in [("default",r"D:\SteamLibrary\steamapps\common\Elite Dangerous\Products\elite-dangerous-odyssey-64\ControlSchemes\KeyboardMouseOnly.binds"),("user",r"E:\RustBuild\testdata\elite-bindings-2026-12-20\Custom.4.2.binds")]:
    b,s,pr,sa,sg,st,ex,unk=analyse(p)
    print(name,"bound keys",len(b),"shared keys",s,"pairs",pr,"same area",sa,"same group",sg,"strict(area non-general / group general)",st,"unknown ids",sorted(unk))
    if name=="default":
        for k,cs in ex[:60]: print(" ",k,[(c,cmds.get(c,{}).get("area"),cmds.get(c,{}).get("group")) for c in cs])
    else:
        for k,cs in ex[:8]: print(" ",k,cs)
