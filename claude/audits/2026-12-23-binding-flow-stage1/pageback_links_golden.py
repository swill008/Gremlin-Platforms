# ONE-TIME (PAGEBACK, stage 1 wave 2): converts the Logical page links golden (test/golden_files/logical_page_links_expected.json) to the one-list layout:
# the profile becomes version 17 (core converter), the `link_record` steps go, the link records lose the old-layout keys
# (op, binding_index, behavior, alone, child_index, virtual_button, action), `detach_links` answers null, and each step's
# profile text is the program's own output (out/stepNN_new.xml, from a throwaway run of the test's replay; out/profile_v17.xml is the
# converted start profile). Run from the folder that holds out/. Output: out/golden_new.json (CRLF, as the golden is).
import json,re,sys
from collections import OrderedDict
src='/var/tmp/aibox-scratch/master/w2/pageback/repo/test/golden_files/logical_page_links_expected.json'
raw=open(src,newline='').read()
g=json.loads(raw,object_pairs_hook=OrderedDict)
out=OrderedDict()
out['rows']=g['rows']
out['profile']=open('out/profile_v17.xml').read()
drop=('op','binding_index','behavior','alone','child_index','virtual_button','action')
steps=[]
for n,s in enumerate(g['steps']):
    name=s['call'][0]
    if name=='link_record': continue
    s=OrderedDict(s)
    call=list(s['call'])
    if name in('add_link','remove_link'):
        rec=json.loads(call[1],object_pairs_hook=OrderedDict)
        for k in drop: rec.pop(k,None)
        call[1]=json.dumps(rec)
        s['call']=call
    if name=='detach_links':
        s['ok']=None
    if s.get('profile') is not None:
        s['profile']=open('out/step%02d_new.xml'%n).read()
    steps.append(s)
out['steps']=steps
text=json.dumps(out,indent=1,ensure_ascii=True)+'\n'
open('out/golden_new.json','w',newline='').write(text.replace('\n','\r\n'))
print(len(steps))
