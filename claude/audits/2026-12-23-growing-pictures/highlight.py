"""Draws the eye to problem areas in a screenshot: dims everything else, outlines each area in
orange and adds a numbered note. Used for the growing-controls pictures (T26).
Call: highlight(src, out, [(x, y, w, h, "note"), ...], scale=1.0, label_size=None)"""
from PIL import Image, ImageDraw, ImageFont

ORANGE = (251, 191, 36)


def highlight(src, out, areas, scale=1.0, label_size=None, pad=None):
    im = Image.open(src).convert("RGB")
    W, H = im.size
    fs = label_size or max(18, int(W / 70))
    font = ImageFont.truetype("C:/Windows/Fonts/seguisb.ttf", fs)
    pad = pad if pad is not None else max(6, int(W / 400))
    line = max(4, int(W / 500))
    dim = Image.new("RGB", im.size, (0, 0, 0))
    mask = Image.new("L", im.size, 150)  # how much of the black goes on top: dims the rest
    md = ImageDraw.Draw(mask)
    boxes = []
    for (x, y, w, h, note) in areas:
        b = (int(x * scale) - pad, int(y * scale) - pad, int((x + w) * scale) + pad, int((y + h) * scale) + pad)
        boxes.append((b, note))
        md.rounded_rectangle(b, radius=pad * 2, fill=0)
    im = Image.composite(dim, im, mask)
    d = ImageDraw.Draw(im)
    for n, (b, note) in enumerate(boxes, 1):
        d.rounded_rectangle(b, radius=pad * 2, outline=ORANGE, width=line)
        if note:
            tw = d.textlength(note, font=font)
            th = fs + 12
            lx = min(max(b[0], 8), W - tw - 28)
            ly = b[3] + 10 if b[3] + 10 + th < H else b[1] - th - 10
            d.rounded_rectangle((lx, ly, lx + tw + 20, ly + th), radius=8, fill=ORANGE)
            d.text((lx + 10, ly + 4), note, font=font, fill=(0, 0, 0))
    im.save(out)
    return out


if __name__ == "__main__":
    # Case 1: the user's own copy with Raw cleared (physical pixels, measured in the picture).
    highlight(r"E:\RustBuild\mem\tour\points-one-cleared.png",
              r"E:\RustBuild\mem\tour\grow-1-points.png",
              [(1376, 102, 3318 - 1376, 149 - 102,
                "1  Points button lists 18 names: 93 → 1,297 px wide, and the window grew ~1,000 px")],
              label_size=34)
    print("done")
