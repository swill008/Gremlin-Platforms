s=open("dryrun.py").read()
i=s.index('    m = menu([("pad", "Switch the Map'); j=s.index("    mx, my = 296, 32")
new='''    m = menu([("tick", "Switch the Map to the Control You Move", True), ("tick", "Auto-Adjust Items While Resizing", True),
              ("tick", "Show Unbound Items", True), ("sep",), ("sub", "Text Size"), ("pad", "Reset Text Sizes"), ("sep",),
              ("sub", "Leader Defaults"), ("sep",), ("sub", "Default Layout"), ("sub", "Dry Run")], hl="Dry Run", minw=300)
'''
s=s[:i]+new+s[j:]
open("dryrun.py","w").write(s)
