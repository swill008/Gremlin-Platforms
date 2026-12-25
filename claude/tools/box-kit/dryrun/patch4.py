s=open("dryrun.py").read()
# 1
s=s.replace('''    d.text((x0 + 14 + int(font(14, True).getlength("WOULD SEND")) + 8, y0 + 18), "(nothing was sent)", fill=(235, 225, 205), font=font(14), anchor="lm")\n''','')
# 4
s=s.replace('wm = menu([("pad", "Start Loop"), ("pad", "Stop Loop")], minw=130)','wm = menu([("pad", "Start Loop")], minw=130)')
# 3
s=s.replace(', ((1298, 300), "1")','')
s=s.replace("stops before the Stop Point.","stops before the Stop Point box, which does not run.")
# 2 menu tick support
s=s.replace('''        if r[0] == "sub":
            m.paste(ARROW''','''        if r[0] == "tick":
            if r[2]:
                dm.text((9, y + 2), "✓", fill=MTEXT, font=sym(14))
            dm.text((26, y + 3), r[1], fill=MTEXT, font=f)
        elif r[0] == "sub":
            m.paste(ARROW''')
i=s.index("# ======================= D6"); j=s.index("ims = [d1()")
d6='''# ======================= D6 =======================
def d6():
    a = base(False)
    a.paste(Image.new("RGB", (80, 32), MHL), (290, 0))
    d = ImageDraw.Draw(a)
    d.text((330, 16), "Options", fill=(245, 245, 248), font=font(14), anchor="mm")
    m = menu([("pad", "Switch the Map to the Control You Move"), ("sub", "Text Size"), ("pad", "Reset Text Sizes"),
              ("sub", "Leader Defaults"), ("sep",), ("sub", "Default Layout"), ("sep",), ("sub", "Dry Run")], hl="Dry Run", minw=300)
    mx, my = 296, 32
    a.paste(m, (mx, my))
    sm = menu([("tick", "Play Sounds and Speech", True), ("tick", "Run Commands", True), ("tick", "Send OSC", False)], minw=210)
    sx, sy = mx + m.width - 2, my + m.tops["Dry Run"] - 4
    a.paste(sm, (sx, sy))
    # hover note beside the first row
    t = ["In Dry Run, sound and speech boxes really play,", "so you can hear them. Off: they are only listed."]
    f = font(13)
    w = max(int(f.getlength(x)) for x in t) + 20
    nx, ny = sx + sm.width + 8, sy + 2
    d = ImageDraw.Draw(a)
    d.rectangle([nx, ny, nx + w, ny + 52], fill=(55, 55, 60), outline=MBORDER)
    for k, x in enumerate(t):
        d.text((nx + 10, ny + 15 + k * 20), x, fill=(225, 225, 228), font=f, anchor="lm")
    return save(a, "D6-options-dryrun.png")


'''
s=s[:i]+d6+s[j:]
open("dryrun.py","w").write(s)
