s=open("layouts.py").read()
i=s.index("def _chip("); j=s.index("def midchip")
new='''def _chip(src, text, kind):
    tw = int(CF.getlength(text))
    h = src.height
    if kind == "ctrl":
        lc, rc = src.crop((0, 0, 12, h)), src.crop((src.width - 12, 0, src.width, h))
        padl = 13
    else:
        lc = src.crop((0, 0, 16, h))
        rc = src.crop((4, 0, 16, h)).transpose(Image.FLIP_LEFT_RIGHT)
        padl = 17
    w = padl + tw + rc.width
    out = Image.new("RGB", (w, h), BG)
    col = src.crop((40, 0, 41, h))
    fill = src.getpixel((40, 5))
    mid = Image.new("RGB", (1, h))
    for y in range(h):
        mid.putpixel((0, y), col.getpixel((0, y)) if (y < 5 or y >= h - 5) else fill)
    for x in range(lc.width, w - rc.width):
        out.paste(mid, (x, 0))
    out.paste(lc, (0, 0)); out.paste(rc, (w - rc.width, 0))
    ImageDraw.Draw(out).text((padl, h // 2), text, fill=(240, 240, 244), font=CF, anchor="lm")
    return out


def ctrl(text):
    return _chip(CTRL_SRC, text, "ctrl")


def mapchip(text):
    return _chip(MAP_SRC, text, "map")


'''
s=s[:i]+new+s[j:]
s=s.replace('ins = inset_frame(440, 330, "Arrange  ›  Layout")','ins = inset_frame(440, 400, "Arrange  ›  Layout")')
s=s.replace('inset_frame(left - 40, 330,','inset_frame(left - 40, 400,').replace("24 + 330 + 14","24 + 400 + 14").replace("24 + 330 + 38","24 + 400 + 38")
s=s.replace("bh = 40 + toph + 20 + fh + 26","bh = 40 + toph + 20 + fh + 56")
open("layouts.py","w").write(s)
