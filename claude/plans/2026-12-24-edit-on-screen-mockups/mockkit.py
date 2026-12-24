"""mockkit: draw Binding Flow Editor mock-ups on a real snapshot in a few lines.

    import mockkit as mk
    k = mk.load('today-1-editor')        # PNG + JSON from this folder
    k.box(k.rect('flowBox:send1').with_h(70), 'Send OSC', ['Mixer', '/mixer/fader1'], selected=True)
    k.tag('Proposal C'); k.save('out.png')

Colours are constants in STYLE (sampled once from the snapshots). All shapes are
anti-aliased (drawn 4x, reduced). Text is placed by baseline; use tw()/fit()/wrap()
to measure so labels never clip. See KIT.md.
"""
import json
import os
import re
from PIL import Image, ImageDraw, ImageFilter, ImageFont

HERE = os.path.dirname(os.path.abspath(__file__)).replace('\\', '/') + '/'

# --------------------------------------------------------------------------- style
STYLE = dict(
    canvas=(9, 9, 11),            # chart background, gate fill
    lane=(17, 17, 19),            # lane background
    panel=(24, 24, 27),           # panels, cards, boxes
    panel_raised=(39, 39, 42),    # panel header, chips, selected row, tooltips
    box_fill=(24, 24, 27),
    box_border=(82, 82, 91),
    gate_border=(82, 82, 91),     # drawn dashed
    selected=(62, 101, 255),      # selected blue
    selected_fill=(31, 36, 58),   # faint blue behind a picked value
    text_title=(244, 244, 245),
    text=(228, 228, 231),
    text_value=(212, 212, 216),
    text_dim=(161, 161, 170),     # dim text, notes, dots
    note_grey=(161, 161, 170),
    warn=(251, 191, 36),          # warning yellow
    warn_fill=(53, 46, 31),       # warn on a panel at 14 percent
    error=(220, 38, 38),          # error red (buttons, borders)
    error_text=(248, 113, 113),   # error red text
    wire=(164, 164, 168),
    field=(0, 0, 0),              # field black
    field_border=(51, 51, 51),
    menu=(24, 24, 27),
    menu_border=(116, 116, 118),
    band=(13, 13, 15),            # pass-through band inside a shared gate
    white=(255, 255, 255),
)
S = STYLE
SS = 4                            # supersampling factor
LINE_H = 16                       # value line spacing inside a box
VAL_TOP = 33                      # cap top of the first value line, from box top

# --------------------------------------------------------------------------- fonts
_FONTS = {}


def font(size=11, bold=False):
    key = (size, bold)
    if key not in _FONTS:
        _FONTS[key] = ImageFont.truetype(
            'C:/Windows/Fonts/segoeuib.ttf' if bold else 'C:/Windows/Fonts/segoeui.ttf', size)
    return _FONTS[key]


for _s in (11, 12, 13, 15):
    font(_s); font(_s, True)


def tw(text, size=11, bold=False):
    """Width of text in px."""
    return font(size, bold).getlength(text)


def fit(text, max_w, size=11, bold=False):
    """text, shortened with an ellipsis so it is at most max_w wide."""
    if tw(text, size, bold) <= max_w:
        return text
    while text and tw(text + '\u2026', size, bold) > max_w:
        text = text[:-1]
    return text + '\u2026'


def wrap(text, max_w, size=11, bold=False):
    """Breaks text into lines no wider than max_w (words kept whole)."""
    out = []
    for para in text.split('\n'):
        cur = ''
        for word in para.split(' '):
            trial = (cur + ' ' + word).strip()
            if cur and tw(trial, size, bold) > max_w:
                out.append(cur); cur = word
            else:
                cur = trial
        out.append(cur)
    return out


# --------------------------------------------------------------------------- rectangles
class Rect:
    def __init__(self, x, y, w, h):
        self.x, self.y, self.w, self.h = x, y, w, h

    x1 = property(lambda s: s.x + s.w)
    y1 = property(lambda s: s.y + s.h)
    cx = property(lambda s: s.x + s.w / 2)
    cy = property(lambda s: s.y + s.h / 2)

    def with_h(self, h): return Rect(self.x, self.y, self.w, h)
    def with_w(self, w): return Rect(self.x, self.y, w, self.h)
    def at(self, x=None, y=None): return Rect(self.x if x is None else x, self.y if y is None else y, self.w, self.h)
    def grow(self, dx, dy=None):
        dy = dx if dy is None else dy
        return Rect(self.x - dx, self.y - dy, self.w + 2 * dx, self.h + 2 * dy)
    def moved(self, dx, dy): return Rect(self.x + dx, self.y + dy, self.w, self.h)
    def tuple(self): return (self.x, self.y, self.x + self.w, self.y + self.h)
    def __iter__(self): return iter((self.x, self.y, self.w, self.h))
    def __repr__(self): return 'Rect(%s, %s, %s, %s)' % (self.x, self.y, self.w, self.h)


def _rect(r):
    return r if isinstance(r, Rect) else Rect(*r)


_ALIASES = [(r'^Send OSC$', 'send'), (r'^Map to Logical Device$', 'logical'), (r'^Change Mode$', 'mode'),
            (r'^Map to vJoy$', 'vjoy'), (r'^.* \u00b7 Button (\d+)$', 'input')]


def _build_rects(data):
    rects, counts = {}, {}
    for it in data['items']:
        r = Rect(it['x'], it['y'], it['width'], it['height'])
        name = it['name']
        if name:
            rects.setdefault(name, r)
        if name.startswith('flowBox:'):
            for pat, key in _ALIASES:
                m = re.match(pat, it['text'])
                if m:
                    if key == 'input':
                        rects['flowBox:input' + m.group(1)] = r
                    else:
                        counts[key] = counts.get(key, 0) + 1
                        rects['flowBox:%s%d' % (key, counts[key])] = r
                    break
        elif name.startswith('flowGate:'):
            tail = name.rsplit('/', 1)[-1]
            counts['gate' + tail] = counts.get('gate' + tail, 0) + 1
            rects['flowGate:%d/%s' % (counts['gate' + tail], tail)] = r
    return rects


# --------------------------------------------------------------------------- the kit
class Kit:
    def __init__(self, img, data):
        self.img = img
        self.d = ImageDraw.Draw(img)         # plain draw handle (pixel-exact things)
        self.data = data
        self.rects = _build_rects(data)

    # ---- lookup
    def rect(self, rid):
        """Rectangle by id: exact JSON name, or an alias such as flowBox:send1, flowBox:input3,
        flowBox:logical1, flowBox:mode1, flowBox:vjoy1, flowGate:2/mode, flowGate:1/claim."""
        if rid in self.rects:
            return self.rects[rid]
        hits = [k for k in self.rects if k.startswith(rid)]
        if len(hits) == 1:
            return self.rects[hits[0]]
        raise KeyError('%s (%d matches); try one of: %s' % (rid, len(hits), ', '.join(list(self.rects)[:12])))

    # ---- supersampled layer
    def _layer(self, bbox, fn):
        x0, y0, x1, y1 = [int(round(v)) for v in bbox]
        x0, y0 = max(x0, 0), max(y0, 0)
        x1, y1 = min(x1, self.img.width), min(y1, self.img.height)
        L = Image.new('RGBA', ((x1 - x0) * SS, (y1 - y0) * SS), (0, 0, 0, 0))
        fn(ImageDraw.Draw(L), x0, y0)
        L = L.resize((x1 - x0, y1 - y0), Image.BOX)
        base = self.img.crop((x0, y0, x1, y1)).convert('RGBA')
        base.alpha_composite(L)
        self.img.paste(base.convert('RGB'), (x0, y0))

    def _rrect(self, r, radius, fill, outline=None, width=1):
        x, y, w, h = _rect(r)

        def fn(d, x0, y0):
            X, Y = (x - x0) * SS, (y - y0) * SS
            if outline is not None:
                d.rounded_rectangle([X, Y, X + w * SS - 1, Y + h * SS - 1], radius=radius * SS, fill=outline)
                k = width * SS
                d.rounded_rectangle([X + k, Y + k, X + w * SS - 1 - k, Y + h * SS - 1 - k],
                                    radius=max(radius * SS - k, 0), fill=fill)
            else:
                d.rounded_rectangle([X, Y, X + w * SS - 1, Y + h * SS - 1], radius=radius * SS, fill=fill)
        self._layer((x - 3, y - 3, x + w + 3, y + h + 3), fn)

    def _shadow(self, r, radius=6, blur=5, alpha=150, dy=3):
        x, y, w, h = _rect(r)
        m = blur * 3
        layer = Image.new('L', (int(w) + 2 * m, int(h) + 2 * m), 0)
        ImageDraw.Draw(layer).rounded_rectangle((m, m + dy, m + w, m + h + dy), radius=radius, fill=alpha)
        layer = layer.filter(ImageFilter.GaussianBlur(blur))
        self.img.paste(Image.new('RGB', layer.size, (0, 0, 0)), (int(x) - m, int(y) - m), layer)

    def text(self, xy, s, size=11, color=None, bold=False, top=False):
        """Text with its baseline at xy[1] (top=True: its top at xy[1]). Returns its width."""
        ImageDraw.Draw(self.img).text(xy, s, font=font(size, bold), fill=color or S['text_value'],
                                      anchor='la' if top else 'ls')
        return tw(s, size, bold)

    # ---- drawing pieces
    def paint_over(self, rect, bg='lane'):
        """Wipes a rectangle with the lane background (bg='canvas' for the chart background)."""
        self.d.rectangle(_rect(rect).tuple(), fill=S[bg])

    def box(self, rect, title, lines=(), selected=False, kind='action', dot_y=None):
        """A chart box. lines: strings (values) or lists of (text, 'v'|'n') segments ('n' = dim joiner).
        The box grows downward to hold its lines. kind='action' has its dot on the left, 'input' on the right.
        Returns the Rect actually drawn."""
        r = _rect(rect)
        need = 56 + LINE_H * max(len(lines) - 1, 0)
        r = r.with_h(max(r.h, need))
        self.paint_over(r.grow(4, 4).moved(0, 0))
        y = r.y
        self._rrect(r, 28, S['box_fill'], S['selected'] if selected else S['box_border'], 2 if selected else 1)
        dy = y + 28 if dot_y is None else dot_y
        if kind == 'action':
            self.d.rectangle([r.x - 10, dy - 1, r.x, dy], fill=S['wire'])
            self.dot((r.x - 0.5, dy + 0.5))
        else:
            self.d.rectangle([r.x1, dy - 1, r.x1 + 10, dy], fill=S['wire'])
            self.dot((r.x1 - 0.5, dy + 0.5))
        self.text((r.x + 17, y + 9), fit(title, r.w - 34, 13, True), 13, S['text_title'], True, top=True)
        for i, ln in enumerate(lines):
            x = r.x + 17
            segs = [(ln, 'v')] if isinstance(ln, str) else ln
            for t, kd in segs:
                x += self.text((x, self.line_base(r, i)), t, 11, S['text_value'] if kd == 'v' else S['text_dim'])
        return r

    @staticmethod
    def line_base(box_rect, i):
        """Baseline y of value line i in a box."""
        return box_rect.y + VAL_TOP + font(11).getbbox('H', anchor='ls')[1] * -1 + LINE_H * i

    @staticmethod
    def span(box_rect, i, before, text):
        """Rect around `text` on value line i when `before` is the text left of it on that line."""
        x = box_rect.x + 17 + tw(before)
        return Rect(x, Kit.line_base(box_rect, i) - 11, tw(text), 15)

    def gate(self, rect, title, sub='', dashed=True):
        """A gate: canvas-coloured box with a dashed border, title (bold) over sub (dim)."""
        r = _rect(rect)
        self._dashed(r, 8, S['gate_border'], fill=S['canvas'], dashed=dashed)
        t = fit(title, r.w - 20, 13, True)
        self.text((r.x + 10, r.y + (24 if sub else 33)), t, 13, S['text_title'], True)
        if sub:
            self.text((r.x + 10, r.y + 43), fit(sub, r.w - 20, 11), 11, S['text_dim'])

    def shared_gate(self, rect, title, sub, rows=()):
        """A tall dashed gate shared by several paths: a pass-through band down the middle and one
        numbered in-port (left) and out-port (right) per row y."""
        r = _rect(rect)
        self._dashed(r, 8, S['gate_border'], fill=S['canvas'])
        bw = 26
        self.d.rectangle([r.cx - bw / 2, r.y + 8, r.cx + bw / 2, r.y1 - 8], fill=S['band'])
        self.text((r.x + 10, r.y + 24), fit(title, r.w - 20, 13, True), 13, S['text_title'], True)
        if sub:
            self.text((r.x + 10, r.y + 43), fit(sub, r.w - 20, 11), 11, S['text_dim'])
        for n, y in enumerate(rows, 1):
            self.d.line([(r.x - 10, y), (r.x, y)], fill=S['wire'], width=2)
            self.d.line([(r.x1, y), (r.x1 + 10, y)], fill=S['wire'], width=2)
            self.d.line([(r.x + 14, y), (r.x1 - 14, y)], fill=S['box_border'], width=1)
            for px, label in ((r.x + 8, 'in %d' % n), (r.x1 - 8, 'out %d' % n)):
                self.dot((px, y), 3)
            self.text((r.x + 14, y - 4), str(n), 11, S['text_dim'])
            self.text((r.x1 - 14 - tw(str(n)), y - 4), str(n), 11, S['text_dim'])

    def _dashed(self, r, radius, color, fill=None, dashed=True, dash=5, gap=4):
        x, y, w, h = _rect(r)
        import math
        pts = []
        def arc(cx, cy, a0):
            for i in range(0, 10):
                a = math.radians(a0 + 9 * i)
                pts.append((cx + radius * math.cos(a), cy + radius * math.sin(a)))
        pts.append((x + radius, y)); pts.append((x + w - radius, y)); arc(x + w - radius, y + radius, -90)
        pts.append((x + w, y + h - radius)); arc(x + w - radius, y + h - radius, 0)
        pts.append((x + radius, y + h)); arc(x + radius, y + h - radius, 90)
        pts.append((x, y + radius)); arc(x + radius, y + radius, 180)
        pts.append((x + radius, y))
        pts = [(px - 0.5 + 0.5, py) for px, py in pts]

        def fn(d, x0, y0):
            P = [((px - x0) * SS, (py - y0) * SS) for px, py in pts]
            if fill is not None:
                d.polygon(P, fill=fill)
            on, acc = True, 0.0
            lim = dash * SS
            for a, b in zip(P, P[1:]):
                seg = math.hypot(b[0] - a[0], b[1] - a[1])
                if seg == 0:
                    continue
                pos = 0.0
                while pos < seg:
                    step = min((lim if on else gap * SS) - acc, seg - pos)
                    if on:
                        p0 = (a[0] + (b[0] - a[0]) * pos / seg, a[1] + (b[1] - a[1]) * pos / seg)
                        p1 = (a[0] + (b[0] - a[0]) * (pos + step) / seg, a[1] + (b[1] - a[1]) * (pos + step) / seg)
                        d.line([p0, p1], fill=color if dashed else color, width=SS)
                    elif not dashed:
                        pass
                    pos += step; acc += step
                    if acc >= (lim if on else gap * SS) - 1e-6:
                        on = not on if dashed else True
                        acc = 0.0
        self._layer((x - 3, y - 3, x + w + 3, y + h + 3), fn)

    def line(self, points, lit=False):
        """A wire through points; lit=True draws it in the selected blue."""
        col = S['selected'] if lit else S['wire']
        pts = list(points)

        def fn(d, x0, y0):
            d.line([((px - x0) * SS, (py - y0) * SS) for px, py in pts], fill=col, width=2 * SS, joint='curve')
        xs = [p[0] for p in pts]; ys = [p[1] for p in pts]
        self._layer((min(xs) - 3, min(ys) - 3, max(xs) + 4, max(ys) + 4), fn)

    def dot(self, xy, r=4.5, lit=False):
        """A connection dot centred at xy."""
        cx, cy = xy
        col = S['selected'] if lit else S['text_dim']

        def fn(d, x0, y0):
            d.ellipse([(cx - r - x0) * SS, (cy - r - y0) * SS, (cx + r - x0) * SS, (cy + r - y0) * SS], fill=col)
        self._layer((cx - r - 2, cy - r - 2, cx + r + 3, cy + r + 3), fn)

    def tooltip(self, xy, text):
        """A small one-line tooltip with its top-left at xy. Returns its Rect."""
        r = Rect(xy[0], xy[1], tw(text) + 16, 20)
        self._shadow(r, 3, 3, 120, 2)
        self._rrect(r, 3, S['panel_raised'], S['box_border'])
        self.text((r.x + 8, r.y + 14), text, 11, S['text_value'])
        return r

    def note(self, xy, text, kind='grey', bold_first=False, width=None):
        """Explanation text, baseline at xy[1]; \\n or `width` (px) wraps. kind: grey | warn | error.
        Returns the bottom y."""
        col = {'grey': S['note_grey'], 'warn': S['warn'], 'error': S['error_text']}[kind]
        lines = wrap(text, width, 12) if width else text.split('\n')
        for i, ln in enumerate(lines):
            b = bold_first and i == 0
            self.text((xy[0], xy[1] + 18 * i), ln, 12, S['text'] if b else col, b)
        return xy[1] + 18 * len(lines)

    def field(self, rect, text, caret=True, selected=False, error=False, size=11):
        """An edit field: black, thin border (blue; red when error). selected=True shows the text
        highlighted; caret=True a caret after it."""
        r = _rect(rect)
        self._rrect(r, 2, S['field'], S['error'] if error else S['selected'], 1)
        x = r.x + 4
        base = r.y + r.h - 5
        w = tw(text, size)
        if selected:
            self.d.rectangle([x - 1, r.y + 3, x + w, r.y1 - 4], fill=S['selected'])
        self.text((x, base), text, size, S['white'] if selected else S['text_value'])
        if caret:
            cx = int(round(x + w)) + 1
            self.d.line([(cx, r.y + 3), (cx, r.y1 - 4)], fill=S['white'], width=1)

    def pick_list(self, xy, items, row_h=24, width=None, highlight=None):
        """A drop list at xy. items: str, or (text, state, side_note); state is 'normal' | 'ticked' |
        'grey-used' | 'red-unclaimed'. Returns its Rect."""
        rows = [(i, 'normal', '') if isinstance(i, str) else
                (i[0], i[1] if len(i) > 1 else 'normal', i[2] if len(i) > 2 else '') for i in items]
        need = max(30 + tw(t) + (10 + tw(n) if n else 0) + 12 for t, _, n in rows)
        w = int(width or need)
        h = 12 + row_h * len(rows)
        R = Rect(xy[0], xy[1], w, h)
        self._shadow(R)
        self._rrect(R, 4, S['menu'], S['menu_border'])
        for i, (t, st, nt) in enumerate(rows):
            y = xy[1] + 6 + row_h * i
            hi = i == highlight
            if hi:
                self._rrect((xy[0] + 4, y, w - 8, row_h), 3, S['selected'], S['selected'])
            col = {'normal': S['text'], 'ticked': S['text'], 'grey-used': S['text_dim'],
                   'red-unclaimed': S['error_text']}[st]
            if hi:
                col = S['white']
            if st == 'ticked':
                self.check((xy[0] + 11, y + 8), S['white'] if hi else S['selected'])
            self.text((xy[0] + 30, y + 16), t, 12, col)
            if nt:
                ncol = S['white'] if hi else (S['error_text'] if st == 'red-unclaimed' else S['text_dim'])
                self.text((xy[0] + 30 + tw(t, 12) + 10, y + 16), nt, 11, ncol)
        return R

    def menu(self, xy, items, highlight=None, row_h=26, width=None):
        """A context menu at xy. items: strings; '-' is a separator. highlight: index among the strings.
        Returns its Rect."""
        w = int(width or max(tw(t, 12) for t in items if t != '-') + 40)
        h = 12 + sum(9 if t == '-' else row_h for t in items)
        R = Rect(xy[0], xy[1], w, h)
        self._shadow(R)
        self._rrect(R, 4, S['menu'], S['menu_border'])
        y, n = xy[1] + 6, 0
        for t in items:
            if t == '-':
                self.d.line([(xy[0] + 8, y + 4), (xy[0] + w - 9, y + 4)], fill=S['box_border']); y += 9
                continue
            if n == highlight:
                self._rrect((xy[0] + 4, y, w - 8, row_h), 3, S['selected'], S['selected'])
            self.text((xy[0] + 16, y + row_h - 9), t, 12, S['white'] if n == highlight else S['text'])
            y += row_h; n += 1
        return R

    def card(self, rect, pointer_to=None):
        """A floating card (panel colour, shadow, thin border). pointer_to=(x, y) adds a notch on the
        edge nearest that point. Returns the Rect; put note()/text() inside it."""
        r = _rect(rect)
        self._shadow(r)
        self._rrect(r, 5, S['panel_raised'], S['box_border'])
        if pointer_to:
            px, py = pointer_to
            if py <= r.y:
                tri = [(px - 6, r.y + 1), (px + 6, r.y + 1), (px, r.y - 6)]; edge = [tri[0], tri[2], tri[1]]
            elif py >= r.y1:
                tri = [(px - 6, r.y1 - 1), (px + 6, r.y1 - 1), (px, r.y1 + 6)]; edge = [tri[0], tri[2], tri[1]]
            elif px < r.x:
                tri = [(r.x + 1, py - 6), (r.x + 1, py + 6), (r.x - 6, py)]; edge = [tri[0], tri[2], tri[1]]
            else:
                tri = [(r.x1 - 1, py - 6), (r.x1 - 1, py + 6), (r.x1 + 6, py)]; edge = [tri[0], tri[2], tri[1]]
            self.d.polygon(tri, fill=S['panel_raised'])
            self.d.line(edge, fill=S['box_border'], width=1)
        return r

    def tag(self, label, where='canvas'):
        """The grey proposal tag: where='canvas' (bottom right of the chart) or 'bar' (menu bar)."""
        w = int(tw(label, 12) + 20)
        if where == 'bar':
            r = Rect(1936 - w, 6, w, 20)
        else:
            r = Rect(1688 - w, 1144, w, 24)
        self._rrect(r, 6, S['panel_raised'], S['box_border'])
        self.text((r.x + 10, r.y + r.h - 7), label, 12, S['note_grey'])

    def check(self, xy, col):
        x, y = xy
        pts = [(x, y + 4), (x + 3, y + 7), (x + 9, y - 1)]

        def fn(d, x0, y0):
            d.line([((px - x0) * SS, (py - y0) * SS) for px, py in pts], fill=col, width=int(1.6 * SS))
        self._layer((x - 3, y - 4, x + 13, y + 11), fn)

    def cursor(self, xy):
        """A mouse pointer with its tip at xy."""
        x, y = xy
        pts = [(x + a, y + b) for a, b in [(0, 0), (0, 17), (4, 13), (7, 19.5), (9.6, 18.4), (6.8, 12.2), (12, 12)]]

        def fn(d, x0, y0):
            d.polygon([((px - x0) * SS, (py - y0) * SS) for px, py in pts], fill=(255, 255, 255),
                      outline=(0, 0, 0), width=SS)
        self._layer((x - 3, y - 3, x + 16, y + 24), fn)

    def save(self, path):
        """Saves the PNG; a bare file name goes into this folder."""
        if not re.match(r'^([A-Za-z]:|/)', path):
            path = HERE + path
        self.img.save(path)
        return path


def load(name):
    """Opens snapshot `name` (e.g. 'today-1-editor'; .png/.json optional) from this folder."""
    base = re.sub(r'\.(png|json)$', '', name)
    img = Image.open(HERE + base + '.png').convert('RGB')
    with open(HERE + base + '.json', encoding='utf-8') as f:
        data = json.load(f)
    return Kit(img, data)
