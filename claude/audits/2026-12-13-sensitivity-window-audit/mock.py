"""Mock-ups of the cleaned-up Sensitivity window, cut from real screenshots."""
from PIL import Image, ImageDraw, ImageFont

D = r"C:/Users/Stacie/AppData/Local/Temp/claude/s/403537963759/scratchpad/sens/"
F = r"C:/Windows/Fonts/"
BLUE = (62, 101, 255)
BTN = (51, 51, 51)
WHITE = (255, 255, 255)
MUTED = (161, 161, 170)
ORANGE = (255, 128, 16)
NBLUE = (80, 110, 255)
GOLD = (250, 204, 21)
AMBER = (245, 180, 60)
W, H = 1670, 1808


def font(size, bold=False):
    return ImageFont.truetype(F + ("segoeuib.ttf" if bold else "segoeui.ttf"), size)


def paste(dst, src, box, at):
    dst.paste(src.crop(box), at)


def seg(d, x, y, labels, picked, colors=None, h=48):
    """A row of joined buttons; the picked one filled blue."""
    f = font(23)
    for i, text in enumerate(labels):
        w = int(d.textlength(text, font=f)) + 36
        fill = BLUE if i == picked else BTN
        d.rectangle([x, y, x + w, y + h], fill=fill)
        col = WHITE if colors is None or i == picked else colors[i]
        d.text((x + 18, y + h / 2), text, font=f, fill=col, anchor="lm")
        x += w + 2
    return x


def step(d, src, x, y, n_box, label):
    """The numbered circle cut from the screenshot, then a bold label."""
    d._image.paste(src.crop(n_box), (x, y))
    d.text((x + 60, y + 25), label, font=font(30, True), fill=WHITE, anchor="lm")


def toggle(d, x, y, on, text):
    d.rounded_rectangle([x, y, x + 64, y + 34], radius=17,
                        fill=BLUE if on else None, outline=None if on else MUTED, width=3)
    cx = x + 47 if on else x + 17
    d.ellipse([cx - 9, y + 8, cx + 9, y + 26], fill=WHITE if on else MUTED)
    d.text((x + 80, y + 17), text, font=font(23), fill=WHITE, anchor="lm")


def base(src):
    im = Image.new("RGB", (W, H), (0, 0, 0))
    paste(im, src, (0, 0, 374, 1710), (0, 0))          # axis list column
    paste(im, src, (374, 0, W, 96), (374, 0))          # header
    paste(im, src, (0, 1705, W, H), (0, 1705))         # bottom bar
    d = ImageDraw.Draw(im)
    d.text((24, 1760), "Save writes every edited axis.", font=font(21), fill=MUTED, anchor="lm")
    return im, d


def summary(d, text):
    d.rectangle([560, 30, 1360, 75], fill=(0, 0, 0))
    d.text((564, 52), text, font=font(22), fill=MUTED, anchor="lm")


def basic():
    s = Image.open(D + "12_now.png").convert("RGB")
    im, d = base(s)
    summary(d, "Center stick · Basic curve · Precision on (toggle)")
    paste(im, s, (374, 108, W, 162), (374, 108))       # 1 Control style
    step(d, s, 405, 180, (405, 232, 455, 282), "Curve")
    seg(d, 768, 181, ["Basic", "Advanced"], 0)
    d.text((1160, 205), "Editing", font=font(23), fill=MUTED, anchor="lm")
    seg(d, 1250, 181, ["Normal", "Precision"], 1, colors=[NBLUE, ORANGE])
    paste(im, s, (765, 233, 1246, 283), (768, 250))    # presets
    paste(im, s, (465, 168, 1075, 212), (465, 315))    # Gentle at
    paste(im, s, (460, 290, 1640, 770), (460, 370))    # chart, bars, table
    paste(im, s, (460, 795, 1640, 910), (460, 860))    # Curvature, Output range
    step(d, s, 405, 1005, (405, 1055, 455, 1100), "Precision mode")
    toggle(d, 775, 1013, True, "On")
    paste(im, s, (760, 1172, 1400, 1222), (760, 1075)) # Precision button
    paste(im, s, (760, 1240, 1080, 1285), (760, 1140)) # Hold / Toggle
    im.save(D + "mock_1_basic.png")


def advanced():
    s = Image.open(D + "13_now.png").convert("RGB")
    im, d = base(s)
    paste(im, s, (374, 108, W, 162), (374, 108))
    step(d, s, 405, 180, (405, 230, 455, 280), "Curve")
    seg(d, 768, 181, ["Basic", "Advanced"], 1)
    d.text((1160, 205), "Editing", font=font(23), fill=MUTED, anchor="lm")
    seg(d, 1250, 181, ["Normal", "Precision"], 1, colors=[NBLUE, ORANGE])
    paste(im, s, (505, 895, 1135, 948), (768, 250))    # curve type, Invert, Symmetric
    # Chart block: the square starts 10 px lower in this screenshot than in 12_now.
    paste(im, s, (460, 285, 1640, 765), (460, 375))
    # The ball fix: filled gold on the curve in use (Precision on), hollow grey on the other.
    dy = 375 - 285
    fx, fy = 614, 605 + dy
    d.ellipse([fx - 11, fy - 11, fx + 11, fy + 11], fill=GOLD, outline=(0, 0, 0), width=2)
    hx, hy = 614, 507 + dy
    d.ellipse([hx - 9, hy - 9, hx + 9, hy + 9], outline=MUTED, width=3)
    paste(im, s, (470, 950, 1150, 1162), (465, 860))   # Chosen Point, Deadzone
    step(d, s, 405, 1100, (405, 1180, 455, 1228), "Precision mode")
    toggle(d, 775, 1108, True, "On")
    paste(im, s, (760, 1298, 1400, 1348), (760, 1170))
    paste(im, s, (760, 1365, 1080, 1410), (760, 1235))
    im.save(D + "mock_2_advanced.png")


basic()
advanced()


def unfinished():
    """Mock 1 with no precision button yet: the reason Save is grey, shown where it is seen."""
    im = Image.open(D + "mock_1_basic.png").convert("RGB")
    d = ImageDraw.Draw(im)
    d.rectangle([956, 1081, 1276, 1120], fill=(0, 0, 0))
    d.text((970, 1100), "None", font=font(23), fill=MUTED, anchor="lm")
    d.text((1410, 1100), "Needed to save", font=font(22), fill=AMBER, anchor="lm")
    d.rectangle([0, 1735, 400, 1790], fill=(0, 0, 0))
    d.text((24, 1762), "Y Axis: set a precision button to save.", font=font(21), fill=AMBER, anchor="lm")
    d.rectangle([1512, 1736, 1646, 1784], fill=BTN)
    d.text((1579, 1760), "Save", font=font(24, True), fill=(110, 110, 110), anchor="mm")
    im.save(D + "mock_3_unfinished.png")


unfinished()
