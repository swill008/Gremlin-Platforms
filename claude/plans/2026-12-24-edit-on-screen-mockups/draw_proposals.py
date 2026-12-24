# Draws the edit-on-screen proposals on the real Binding Flow Editor screenshot.
# Every control is either cut from the program's own screenshots or drawn with the
# program's measured colours, fonts and sizes.
from PIL import Image, ImageDraw, ImageFont

D = 'E:/RustBuild/wt/act-stage2/claude/plans/2026-12-24-edit-on-screen-mockups/'
R = 'C:/Windows/Fonts/segoeui.ttf'
B = 'C:/Windows/Fonts/segoeuib.ttf'

BASE = Image.open(D + 'today-1-editor.png').convert('RGB')
# today-1 was taken before the Change Mode box was set to Combat (today-4 set it); its
# summary line is brought up to date so every picture shows the same profile.
_bd = ImageDraw.Draw(BASE)
_bd.rectangle((924, 440, 1010, 455), fill=(0x18, 0x18, 0x1B))
_f = ImageFont.truetype('C:/Windows/Fonts/segoeui.ttf', 11)
_bd.text((926, 443 - _f.getbbox('H')[1]), 'Combat', font=_f, fill=(0xD4, 0xD4, 0xD8))
S2 = Image.open(D + 'today-2-box-settings-send-osc.png').convert('RGB')
S3 = Image.open(D + 'today-3-box-settings-logical.png').convert('RGB')
S4 = Image.open(D + 'today-4-box-settings-change-mode.png').convert('RGB')

# Colours sampled from the screenshots (they match qml/Style.qml's dark scheme).
BG_CARD = (0x18, 0x18, 0x1B)      # panels, box settings card, boxes
BG_RAISED = (0x27, 0x27, 0x2A)    # panel header
BG_PAGE = (0x11, 0x11, 0x13)      # lanes
BG_WELL = (0x09, 0x09, 0x0B)      # canvas
LINE = (0x3F, 0x3F, 0x46)
LINE_STRONG = (0x52, 0x52, 0x5B)
FG = (0xE4, 0xE4, 0xE7)
FG_STRONG = (0xF4, 0xF4, 0xF5)
FG_MUTED = (0xA1, 0xA1, 0xAA)
ACCENT = (0x3E, 0x65, 0xFF)
SELECTED = (0x1F, 0x2A, 0x37)
FIELD_BORDER = (0x85, 0x85, 0x85)
COMBO_BORDER = (0x74, 0x74, 0x76)
COMBO_FILL = (0x0E, 0x0E, 0x10)
BUTTON = (0x46, 0x46, 0x49)
WHITE = (0xFF, 0xFF, 0xFF)
WARN = (0xFB, 0xBF, 0x24)         # Style.warn (dark)
LINK = (0x60, 0xA5, 0xFA)         # Style.infoText (dark)


def mix(a, b, t):
    return tuple(round(a[i] * (1 - t) + b[i] * t) for i in range(3))


WARN_FILL = mix(BG_CARD, WARN, 0.14)   # Style.alpha(Style.warn, 0.14) on a card


def font(size, bold=False):
    return ImageFont.truetype(B if bold else R, size)


def text(d, x, captop, s, size, fill, bold=False, centre_w=None):
    """Draws s with its capital-letter top at captop; returns its width."""
    f = font(size, bold)
    top = f.getbbox('H')[1]
    w = f.getlength(s)
    if centre_w is not None:
        x = x + (centre_w - w) / 2
    d.text((x, captop - top), s, font=f, fill=fill)
    return w


def width(s, size, bold=False):
    return font(size, bold).getlength(s)


def paste_stretch(dst, src, rect, xy, new_w, right=40):
    """Pastes a control cut from src, made wider or narrower in its plain middle."""
    x, y, w, h = rect
    keep = min(w, new_w) - right
    dst.paste(src.crop((x, y, x + keep, y + h)), xy)
    col = src.crop((x + keep - 1, y, x + keep, y + h))
    for i in range(keep, new_w - right):
        dst.paste(col, (xy[0] + i, xy[1]))
    dst.paste(src.crop((x + w - right, y, x + w, y + h)), (xy[0] + new_w - right, xy[1]))


def paste_crop(dst, src, box, xy):
    dst.paste(src.crop(box), xy)


def field(d, x, y, w, s, h=32):
    """A text field as the program draws it: black, 2 px #858585 border, 15 px text."""
    d.rectangle((x, y, x + w - 1, y + h - 1), fill=(0, 0, 0))
    d.rectangle((x, y, x + w - 1, y + h - 1), outline=FIELD_BORDER, width=2)
    text(d, x + 12, y + 10, s, 15, WHITE)


ARROW = S2.crop((1240 - 40, 483, 1240, 515))  # the drop-down's own chevron and right border


def combo(img, d, x, y, w, s, h=32):
    d.rectangle((x, y, x + w - 1, y + h - 1), fill=COMBO_FILL)
    d.rectangle((x, y, x + w - 1, y + h - 1), outline=COMBO_BORDER, width=2)
    img.paste(ARROW, (x + w - 40, y))
    text(d, x + 12, y + 10, s, 15, WHITE)


def button(d, x, y, s, h=32, pad=9):
    w = round(width(s, 15) + 2 * pad)
    d.rectangle((x, y, x + w - 1, y + h - 1), fill=BUTTON)
    text(d, x, y + 11, s, 15, WHITE, centre_w=w)
    return w


def label(d, x, y, s):
    """A form's row label, beside a 32 px field at y."""
    text(d, x, y + 11, s, 15, FG)


def warn_note(d, x, y, w, s, h=28):
    d.rounded_rectangle((x, y, x + w - 1, y + h - 1), radius=4, fill=WARN_FILL, outline=WARN, width=1)
    text(d, x + 9, y + 9, s, 13, WARN)


def group(d, x, y, w, h, heading):
    d.rounded_rectangle((x, y, x + w - 1, y + h - 1), radius=6, fill=BG_PAGE, outline=LINE, width=1)
    text(d, x + 10, y + 10, heading, 12, FG_MUTED, bold=True)


def tag(d, s):
    """The small grey corner tag in the menu bar, left of "Stopped"."""
    w = round(width(s, 12, True) + 16)
    x1 = 1936
    d.rounded_rectangle((x1 - w, 6, x1, 26), radius=4, fill=LINE)
    text(d, x1 - w, 12, s, 12, FG, bold=True, centre_w=w)


# ---- chart selection ---------------------------------------------------------------

SEL = BASE.crop((906, 86, 1074, 150))      # Send OSC 1, selected
UNSEL = BASE.crop((906, 166, 1074, 230))   # Send OSC 2, the same box not selected


def move_selection(img, box_y):
    """Takes the blue selection off Send OSC 1 and puts it on the box at (910, box_y)."""
    img.paste(UNSEL, (906, 86))
    px = img.load()
    for yy in range(SEL.height):
        for xx in range(SEL.width):
            p = SEL.getpixel((xx, yy))
            if p[2] - p[0] > 40:
                px[906 + xx, box_y - 4 + yy] = p


def move_tree_highlight(img, row):
    """Moves the Setup tree's picked row from Button 1 to Button <row> (24 px rows)."""
    def recolour(y0, old, new, mask_round):
        x0, x1, h = 9, 251, 24
        m = Image.new('L', (x1 - x0, h), 0)
        ImageDraw.Draw(m).rounded_rectangle((0, 0, x1 - x0 - 1, h - 1), radius=3, fill=255)
        px = img.load()
        for yy in range(h):
            for xx in range(x1 - x0):
                if mask_round and m.getpixel((xx, yy)) == 0:
                    continue
                p = px[x0 + xx, y0 + yy]
                t = max(0.0, min(1.0, (p[1] - old[1]) / (FG[1] - old[1])))
                px[x0 + xx, y0 + yy] = mix(new, FG, t)
    recolour(216, SELECTED, BG_CARD, False)
    recolour(216 + 24 * (row - 1), BG_CARD, SELECTED, True)


# ---- Proposal A: the docked Settings panel -----------------------------------------

PX0, PX1 = 1300, 1700          # the panel's left border column and the Library's border
CX, CR = PX0 + 10, PX1 - 10    # content left and right


def panel(img):
    d = ImageDraw.Draw(img)
    # The canvas now ends at the panel: its right edge (lane corners, shadow) moves with it.
    img.paste(BASE.crop((1676, 50, 1700, 1178)), (PX0 - 24, 50))
    px = img.load()
    for i, k in enumerate((0.89, 0.78, 0.75, 0.67, 0.56)):   # the 5 px shadow on the ruler
        for y in range(32, 50):
            p = px[PX0 - 5 + i, y]
            px[PX0 - 5 + i, y] = tuple(round(c * k) for c in p)
    # Panel body, header and borders, as the Setup and Library panels are drawn.
    layer = Image.new('RGB', (PX1 - PX0 + 20, 1178 - 32), BG_CARD)
    ld = ImageDraw.Draw(layer)
    ld.rectangle((0, 0, layer.width, layer.height), fill=BG_WELL)
    ld.rounded_rectangle((0, 0, layer.width + 10, layer.height - 1), radius=5, fill=BG_RAISED,
                         outline=LINE_STRONG, width=1)
    ld.rectangle((1, 28, layer.width, layer.height - 2), fill=BG_CARD)
    ld.line((1, 27, layer.width, 27), fill=LINE)
    img.paste(layer.crop((0, 0, PX1 - PX0, layer.height)), (PX0, 32))
    # Where the panel meets the Library: a square joint instead of the Library's round corner.
    for y in range(32, 39):
        for x in range(PX1, PX1 + 6):
            px[x, y] = LINE_STRONG if (x == PX1 or y == 32) else BG_RAISED
    text(d, PX0 + 11, 43, 'Settings', 12, FG, bold=True)
    img.paste(BASE.crop((1950, 36, 1996, 58)), (PX1 - 50, 36))       # pin and fold, as the Library's
    text(d, PX0 + 10, 1158, 'Select a box on the chart to edit it here.', 11, FG_MUTED)
    return d


def titles(d, action, where):
    text(d, CX, 72, action, 13, FG_STRONG, bold=True)
    text(d, CX, 91, where, 12, FG_MUTED)


def label_and_checks(img, d, src):
    label(d, CX, 108, 'Label')
    paste_stretch(img, src, (804, 407, 436, 32), (CX + 44, 108), CR - (CX + 44))
    paste_crop(img, src, (804, 443, 957, 475), (CX + 44, 144))
    paste_crop(img, src, (969, 443, 1135, 475), (CX + 44 + 157, 144))


def footer(d, y):
    d.line((CX, y, CR - 1, y), fill=LINE)
    text(d, CX, y + 11, 'No OK or Cancel: each change applies at once', 12, FG_MUTED)
    text(d, CX, y + 29, 'and is one Undo step (Edit › Undo, Ctrl+Z).', 12, FG_MUTED)


def proposal_a1():
    img = BASE.copy()
    d = panel(img)
    titles(d, 'Send OSC', 'T.16000M · Button 1 · Mode Default')
    label_and_checks(img, d, S2)
    label(d, CX, 184, 'Target')
    paste_stretch(img, S2, (845, 483, 395, 32), (CX + 85, 184), CR - (CX + 85))
    # The target's own fields, under Target.
    gy = 224
    group(d, CX, gy, CR - CX, 182, 'OSC target · Mixer')
    for i, (name, value, w) in enumerate((('Name', 'Mixer', None), ('Host', '192.168.1.20', None),
                                           ('Port', '9000', 90))):
        y = gy + 28 + 37 * i
        label(d, CX + 10, y, name)
        field(d, CX + 70, y, w or (CR - 10 - (CX + 70)), value)
    warn_note(d, CX + 10, gy + 142, CR - CX - 20, 'Used by 3 boxes. A change here changes all 3.')
    ay = gy + 182 + 10
    label(d, CX, ay, 'Address')
    paste_stretch(img, S2, (845, 520, 395, 32), (CX + 85, ay), CR - (CX + 85))
    # Values, as the form has them (rows cut from the program's own form).
    vy = ay + 32
    paste_crop(img, S2, (756, 552, 1054, 696), (CX - 4, vy))
    paste_crop(img, S2, (1105, 580, 1244, 616), (CR + 4 - 139, vy + 28))
    footer(d, vy + 144 + 14)
    tag(d, 'Proposal A')
    img.save(D + 'proposal-A-1-settings-panel-send-osc.png')


def proposal_a2():
    img = BASE.copy()
    move_selection(img, 330)
    move_tree_highlight(img, 4)
    d = panel(img)
    titles(d, 'Map to Logical Device', 'T.16000M · Button 4 · Mode Default')
    label_and_checks(img, d, S3)
    paste_stretch(img, S3, (760, 483, 480, 32), (CX, 184), CR - CX)
    gy = 224
    group(d, CX, gy, CR - CX, 136, 'Logical Device input · Button 1')
    label(d, CX + 10, gy + 28, 'Name')
    field(d, CX + 70, gy + 28, CR - 10 - (CX + 70), 'Gear lever')
    label(d, CX + 10, gy + 65, 'Kind')
    combo(img, d, CX + 70, gy + 65, 150, 'Button')
    text(d, CX + 10, gy + 110, 'Used by 1 box (this one).', 12, FG_MUTED)
    iy = gy + 136 + 10
    paste_crop(img, S3, (756, 525, 932, 555), (CX - 4, iy))
    footer(d, iy + 30 + 14)
    tag(d, 'Proposal A')
    img.save(D + 'proposal-A-2-settings-panel-logical.png')


def proposal_a3():
    img = BASE.copy()
    move_selection(img, 410)
    move_tree_highlight(img, 5)
    d = panel(img)
    titles(d, 'Change Mode', 'T.16000M · Button 5 · Mode Default')
    label_and_checks(img, d, S4)
    paste_crop(img, S4, (756, 481, 992, 517), (CX - 4, 182))
    my = 224
    combo(img, d, CX, my, 176, 'Combat')
    bx = CX + 176 + 6
    bx += button(d, bx, my, 'Rename…') + 6
    button(d, bx, my, 'New Mode…')
    text(d, CX, my + 44, 'Rename… renames Combat in the whole profile;', 12, FG_MUTED)
    text(d, CX, my + 62, 'New Mode… adds a mode and picks it here.', 12, FG_MUTED)
    footer(d, my + 62 + 26)
    tag(d, 'Proposal A')
    img.save(D + 'proposal-A-3-settings-panel-change-mode.png')


# ---- Proposal B: a card on the box ------------------------------------------------

def proposal_b1():
    img = BASE.copy()
    # Dim the chart (canvas and rulers), all but the selected box.
    cv = (260, 32, 1700, 1178)
    region = img.crop(cv)
    region = Image.blend(region, Image.new('RGB', region.size, (0, 0, 0)), 0.45)
    img.paste(region, cv[:2])
    keep = BASE.crop((906, 86, 1074, 150))
    m = Image.new('L', keep.size, 0)
    ImageDraw.Draw(m).rounded_rectangle((3, 3, keep.width - 4, keep.height - 4), radius=29, fill=255)
    img.paste(keep, (906, 86), m)
    d = ImageDraw.Draw(img)
    # The card, attached under the box with a notch pointing at it.
    # 320 high so it ends in the gap above Button 6's row, not across a box's text.
    x0, y0, w = 910, 158, 430
    x1 = x0 + w - 1
    cx, cr = x0 + 10, x1 - 9
    h = 320
    d.rounded_rectangle((x0, y0, x1, y0 + h - 1), radius=6, fill=BG_CARD, outline=LINE_STRONG, width=1)
    nx = 990
    d.polygon([(nx - 9, y0 + 1), (nx, y0 - 8), (nx + 9, y0 + 1)], fill=BG_CARD)
    d.line([(nx - 9, y0), (nx, y0 - 9), (nx + 9, y0)], fill=LINE_STRONG, width=1)
    text(d, cx, y0 + 13, 'Send OSC', 13, FG_STRONG, bold=True)
    text(d, cx + width('Send OSC', 13, True) + 6, y0 + 14, 'Button 1 · Mode Default', 12, FG_MUTED)
    more = 'All settings…'
    text(d, cr - width(more, 12), y0 + 14, more, 12, LINK)
    ty = y0 + 40
    label(d, cx, ty, 'Target')
    paste_stretch(img, S2, (845, 483, 395, 32), (cx + 70, ty), cr - (cx + 70))
    gy = ty + 32 + 10
    gw = cr - (cx + 70)
    group(d, cx + 70, gy, gw, 116, 'OSC target · Mixer')
    gx = cx + 80
    label(d, gx, gy + 28, 'Host')
    field(d, gx + 40, gy + 28, 160, '192.168.1.20')
    label(d, gx + 214, gy + 28, 'Port')
    field(d, gx + 250, gy + 28, cr - 10 - (gx + 250), '9000')
    warn_note(d, gx, gy + 72, gw - 20, 'Used by 3 boxes. A change here changes all 3.')
    ay = gy + 116 + 12
    label(d, cx, ay, 'Address')
    paste_stretch(img, S2, (845, 520, 395, 32), (cx + 70, ay), cr - (cx + 70))
    fy = ay + 32 + 16
    d.line((cx, fy, cr - 1, fy), fill=LINE)
    text(d, cx, fy + 12, 'Each change is one Undo step. Esc or a click on the chart', 12, FG_MUTED)
    text(d, cx, fy + 30, 'closes the card; All settings… opens the whole form.', 12, FG_MUTED)
    tag(d, 'Proposal B')
    img.save(D + 'proposal-B-1-on-the-box.png')
    return fy + 30 + 12 - y0


if __name__ == '__main__':
    proposal_a1()
    proposal_a2()
    proposal_a3()
    need = proposal_b1()
    print('card height needed', need)
    for s, sz, b in (('OSC target · Mixer', 12, True), ('Used by 3 boxes. A change here changes all 3.', 13, False),
                     ('No OK or Cancel: each change applies at once', 12, False),
                     ('Each change is one Undo step. Esc or a click on the chart', 12, False),
                     ('Map to Logical Device', 13, True), ('Rename…', 15, False), ('New Mode…', 15, False)):
        print(repr(s), round(width(s, sz, b)))
