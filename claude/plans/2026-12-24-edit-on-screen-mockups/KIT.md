# mockkit: draw Binding Flow Editor mock-ups in a few lines

`mockkit.py` draws on a real snapshot (`today-N-*.png`) using its JSON for positions. No program code is touched. Demo: `demo_kit.py` -> `demo-kit-C-2.png`.
Run from this folder: `PYTHONUNBUFFERED=1 python mydraw.py`. Colours: `mk.STYLE[...]` (sampled once). All shapes anti-aliased; text by baseline.

## Functions (k = what `load` returns, mk = the module)
- `mk.load(name)`: opens `name.png` + `name.json` (e.g. `'today-1-editor'`); returns the kit `k` (`k.img`, `k.d` = ImageDraw, `k.rects`).
- `k.rect(id)`: Rect (x, y, w, h, x1, y1, cx, cy) by JSON name or alias: `flowBox:send1..3`, `flowBox:input1..6`, `flowBox:logical1`, `flowBox:mode1`, `flowBox:vjoy1`, `flowGate:1/mode`, `flowGate:2/claim`, `flowLane:Default`, panels (`flowSetupSide`...).
- `Rect` helpers: `.with_h(h)`, `.with_w(w)`, `.at(x, y)`, `.grow(dx, dy)`, `.moved(dx, dy)`; `mk.Rect(x, y, w, h)` makes one.
- `mk.STYLE`: dict of colours (canvas, lane, panel, box_border, gate_border, selected, text_title, text_value, text_dim, warn, error, error_text, field, menu ...).
- `mk.tw(text, size=11, bold=False)`: text width in px. `mk.fit(text, max_w, size, bold)`: shortened with an ellipsis. `mk.wrap(text, max_w, size, bold)`: list of lines.
- `k.paint_over(rect, bg='lane')`: wipes a rectangle with the lane (or `'canvas'`) background.
- `k.box(rect, title, lines=[], selected=False, kind='action')`: a chart box; grows down to fit lines (strings, or lists of `(text, 'v'|'n')`); `kind='input'` puts the dot on the right; returns the drawn Rect.
- `k.span(box, line_index, before_text, text)`: Rect around `text` on a box's value line (to put a field or highlight there). `k.line_base(box, i)`: baseline y of line i.
- `k.gate(rect, title, sub, dashed=True)`: a gate box with dashed border, bold title over dim sub.
- `k.shared_gate(rect, title, sub, rows=[y, ...])`: tall dashed gate with a pass-through band and numbered in/out ports at each row y.
- `k.line(points, lit=False)`: a 2 px wire through points (blue when lit). `k.dot(xy, r=4.5, lit=False)`: a connection dot.
- `k.tooltip(xy, text)`: one-line tooltip, top-left at xy; returns Rect.
- `k.note(xy, text, kind='grey'|'warn'|'error', bold_first=False, width=None)`: explanation text (baseline at xy[1], `\n` or `width` wraps); returns bottom y.
- `k.field(rect, text, caret=True, selected=False, error=False)`: black edit field, blue border (red on error), selected text highlighted.
- `k.pick_list(xy, items, highlight=None)`: drop list; item = `'text'` or `(text, state, side_note)`, state `normal|ticked|grey-used|red-unclaimed`; returns Rect.
- `k.menu(xy, items, highlight=None)`: context menu; `'-'` is a separator; returns Rect.
- `k.card(rect, pointer_to=None)`: floating card with shadow and an optional notch pointing at a point; returns Rect (write inside with `k.text`/`k.note`).
- `k.text(xy, s, size=11, color=None, bold=False, top=False)`: plain text at a baseline; returns width. `k.cursor(xy)`: mouse pointer. `k.check(xy, color)`: tick.
- `k.tag(label, where='canvas'|'bar')`: the grey proposal tag (bottom right of the chart, or in the menu bar).
- `k.save(path)`: saves the PNG (bare name goes in this folder); returns the path.

## Example (10 lines)
```python
import mockkit as mk
k = mk.load('today-1-editor')
r = k.rect('flowBox:send1').with_h(70)
b = k.box(r, 'Send OSC', ['Mixer \u00b7 192.168.1.20:9000', '/mixer/fader1'], selected=True)
k.pick_list((b.x, b.y1 + 6), ['Button 1', ('Button 2', 'grey-used', 'used by Test Stick'), ('Button 3', 'ticked')], highlight=0)
k.menu((1150, 120), ['Edit Settings of 3 Boxes\u2026', '-', 'Copy', 'Delete'], highlight=0)
k.card(mk.Rect(1150, 260, 260, 50), pointer_to=(1100, 285))
k.note((1160, 280), 'Used by 3 boxes.', 'warn')
k.tag('Proposal X')
k.save('my-picture.png')
```
