s=open("dryrun.py").read()
s=s.replace("l, m, r = BTN.crop((0, 0, 4, BTN.height)), BTN.crop((10, 0, 11, BTN.height)),","l, m, r = BTN.crop((0, 0, 4, BTN.height)), BTN.crop((3, 0, 4, BTN.height)),")
s=s.replace('r.paste(dropdown("Overview", 94), (42, 4))','r.paste(dropdown("Overview", 112), (38, 4))')
s=s.replace('d.text((146, 12), "Dry Run"','d.text((158, 12), "Dry Run"').replace("r.paste(toggle(dry), (208, 10))","r.paste(toggle(dry), (216, 10))")
s=s.replace("ext = a.crop((258, 1178 - 512 - 63 + 0, 1630, 1178 - 512))","ext = a.crop((258, 1178 - 384, 1630, 1178 - 384 + 63))")
s=s.replace('((1090, 118), "on"), ','').replace('((1090, 170), "long")','((1090, 170), "1")')
# glyph pills
s=s.replace('''def pill(d, xy, text, bg, fg, f=None, pad=6, h=18, anchor="lm"):
    f = f or font(12, True)
    w = int(f.getlength(text)) + pad * 2
    x, y = xy
    d.rounded_rectangle([x, y, x + w, y + h], radius=h // 2 if h < 22 else 6, fill=bg)
    d.text((x + pad, y + h // 2), text, fill=fg, font=f, anchor="lm")
    return w''','''def pill(d, xy, text, bg, fg, f=None, pad=6, h=18, anchor="lm", glyph=None):
    f = f or font(12, True)
    gw = 14 if glyph else 0
    w = int(f.getlength(text)) + pad * 2 + gw
    x, y = xy
    d.rounded_rectangle([x, y, x + w, y + h], radius=h // 2 if h < 22 else 6, fill=bg)
    cy = y + h // 2
    if glyph == "flag":
        d.polygon([(x + pad, cy - 5), (x + pad, cy + 5), (x + pad + 8, cy)], fill=fg)
    elif glyph == "stop":
        d.rectangle([x + pad, cy - 4, x + pad + 8, cy + 4], fill=fg)
    d.text((x + pad + gw, cy), text, fill=fg, font=f, anchor="lm")
    return w''')
s=s.replace('"▶ Start Point", CYAN, (10, 25, 30), f=font(12, True), h=20)','"Start Point", CYAN, (10, 25, 30), f=font(12, True), h=20, glyph="flag")')
s=s.replace('"■ Stop Point", MAGENTA, (255, 255, 255), f=font(12, True), h=20)','"Stop Point", MAGENTA, (255, 255, 255), f=font(12, True), h=20, glyph="stop")')
open("dryrun.py","w").write(s)
