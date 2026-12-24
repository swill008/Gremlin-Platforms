# Proposal C-5b and C-5c: the vJoy button list with the user's answers 5 and 6
# (claude/plans/2026-12-24-questions-0855-editing.md). Same snapshot, helpers and
# look as draw_proposal_c_4_to_8.py; only its helper part is run (no picture is redrawn).
D = "E:/RustBuild/wt/act-stage2/claude/plans/2026-12-24-edit-on-screen-mockups/"
with open(D + "draw_proposal_c_4_to_8.py", encoding="utf-8") as f:
    exec(f.read().split("# ---------------- C-4")[0])

# The program's own tokens (qml/Style.qml, dark): menuHover, fgMuted, fgDisabled, danger,
# and the tooltip's surface (theme/Gremlin/Menus/MenuSurface.qml: menuBg, menuLine, menuRadius 6).
HOVER = (47, 75, 107); GREY = (161, 161, 170); DIM = (113, 113, 122); DANGER = (220, 38, 38)
TIP_BG = (39, 39, 42); TIP_LINE = (82, 82, 91); TIP_TEXT = (228, 228, 231)
STATUS = "Editing: Map to vJoy · Button (Enter keeps it, Esc cancels; one Undo step)"
ROW_H, LIST_W = 24, 250


def button_list(img, x, y, hover=None):
    """Button 1 to Button 8: Button 6 ticked (today's), Button 2 used by another control
    (grey, still choosable), Button 7 not claimed (dim, red marker, not choosable)."""
    from PIL import ImageFilter
    h = 6 + ROW_H * 8 + 6
    shadow = Image.new("RGBA", (LIST_W + 16, h + 16), (0, 0, 0, 0))
    ImageDraw.Draw(shadow).rounded_rectangle([8, 10, LIST_W + 8, h + 10], radius=6, fill=(0, 0, 0, 150))
    shadow = shadow.filter(ImageFilter.GaussianBlur(5))
    under = img.crop((x - 8, y - 8, x + LIST_W + 8, y + h + 8)).convert("RGBA"); under.alpha_composite(shadow)
    img.paste(under.convert("RGB"), (x - 8, y - 8))
    rbox(img, x, y, LIST_W, h, 4, POPUP, POP_BORDER, 1)
    d = ImageDraw.Draw(img)
    rows = {}
    for n in range(1, 9):
        yy = y + 6 + ROW_H * (n - 1)
        rows[n] = (x + 4, yy, x + LIST_W - 4, yy + ROW_H)
        if n == hover and n != 7:              # Button 7 never lights up
            rbox(img, x + 4, yy, LIST_W - 8, ROW_H, 3, HOVER, HOVER, 1)
        if n == 6:
            check(img, x + 11, yy + 8, ACCENT)
        label, mark, label_col, mark_col = "Button %d" % n, None, ITEM, None
        if n == 2:
            label_col, mark, mark_col = GREY, "used by Test Stick · Button 3", GREY
        if n == 7:
            label_col, mark, mark_col = DIM, "(not claimed)", DANGER
        d.text((x + 30, yy + 16), label, font=F12, fill=label_col, anchor="ls")
        if mark:
            d.text((x + 30 + F12.getlength(label) + 10, yy + 16), mark, font=F11, fill=mark_col, anchor="ls")
    return rows


def tooltip(img, x, y, text):
    """The program's one tooltip look: the menus' surface, menu text, 8 px padding (5 top, 7 bottom)."""
    w = int(F12.getlength(text)) + 16
    from PIL import ImageFilter
    shadow = Image.new("RGBA", (w + 16, 44), (0, 0, 0, 0))
    ImageDraw.Draw(shadow).rounded_rectangle([8, 10, w + 8, 38], radius=6, fill=(0, 0, 0, 140))
    shadow = shadow.filter(ImageFilter.GaussianBlur(4))
    under = img.crop((x - 8, y - 8, x + w + 8, y + 36)).convert("RGBA"); under.alpha_composite(shadow)
    img.paste(under.convert("RGB"), (x - 8, y - 8))
    rbox(img, x, y, w, 28, 6, TIP_BG, TIP_LINE, 1)
    ImageDraw.Draw(img).text((x + 8, y + 18), text, font=F12, fill=TIP_TEXT, anchor="ls")


def chart():
    img, sp, tops, ctop = base(selected=(5,), status=STATUS)
    s = sp[(5, "button")]
    open_value(img, s); redraw_text(img, s, "Button 6")
    return img, s, tops


# ---------------- C-5b: the approved list, pointer on Button 2 ----------------
img, s, tops = chart()
rows = button_list(img, int(s[0]) - 8, s[2] + 8, hover=2)
x0, y0, x1, y1 = rows[2]
cursor(img, x1 - 16, y0 + 7)
tooltip(img, x1 - 14, y1 + 6, "vJoy 1 Button 2 is used by Test Stick · Button 3. Two controls may overwrite each other.")
note(img, 1236, tops[5][0] - 128, [
    ("A click on \u201cButton 6\u201d opens the list right at the value.", True),
    ("Type a number or use \u2191 \u2193 to move; Enter keeps it, Esc cancels.", False),
    ("The pick is one Undo step. The tick marks the box's button now.", False),
    ("Grey: another control already sends to that button (Button 2).", False),
    ("It can still be picked; its tooltip says what may happen.", False),
    ("Red (not claimed): the vJoy output module doesn't claim it (Button 7).", False),
    ("It can't be picked here; the full settings card can still pick it, as today.", False)],
    lead=(int(s[1]) + 8, s[2] - 4))
img.save(D + "proposal-C-5b-pick-from-a-list-approved.png")

# ---------------- C-5c: pointer on Button 7, the not-claimed tooltip ----------------
img, s, tops = chart()
rows = button_list(img, int(s[0]) - 8, s[2] + 8, hover=7)
x0, y0, x1, y1 = rows[7]
cursor(img, x1 - 40, y0 + 7)
tooltip(img, x1 - 38, y1 + 6, "vJoy 1 Button 7 isn't claimed. Claim it in Output Module Setup first.")
note(img, 1236, tops[5][0] - 128, [
    ("The pointer is on Button 7, which the vJoy output module doesn't claim.", True),
    ("The row stays dim and doesn't light up under the pointer;", False),
    ("it can't be picked from this list.", False),
    ("The tooltip says why and where to fix it.", False),
    ("The full settings card can still pick it, as today.", False)])
img.save(D + "proposal-C-5c-not-claimed-tooltip.png")
print("saved C-5b and C-5c; vJoy box top", tops[5][0])
