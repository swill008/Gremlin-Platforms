import mockkit as mk
from PIL import Image
k = mk.load('today-1-editor')
SH = 48                                    # rows 4-6 pushed down so the grown box 3 does not overlap row 4
img = k.img
under = img.crop((286, 326, 1700, 1092))
img.paste(img.crop((286, 312, 1700, 316)).resize((1414, SH + 14)), (286, 322))  # plain lane in the gap
img.paste(under, (286, 326 + SH))
r = k.rect('flowBox:input3')
N = lambda t: [(t, 'n')]
b = k.box(r.with_h(56 + 16 * 3), 'T.16000M \u00b7 Axis 3',
          [N('your control'), 'Treat as Button', '-1.000 to -0.500 \u00b7 from Anywhere', 'gear'],
          selected=True, kind='input', dot_y=r.y + 28)
sp = k.span(b, 1, '', 'Treat as Button')
k.d.line([(sp.x, sp.y + 14), (sp.x + sp.w, sp.y + 14)], fill=mk.STYLE['text_dim'])
pl = k.pick_list((sp.x - 8, sp.y + 20), [('Button', 'ticked'), 'Axis'], highlight=1)
k.cursor((pl.x + 40, pl.y + pl.h - 14))
c = k.card(mk.Rect(pl.x1 + 14, pl.y - 14, 330, 78), pointer_to=(pl.x1 + 2, pl.y + 30))
k.note((c.x + 10, c.y + 18), 'Treating Axis 3 as an axis takes away 2 connections that only a button has. Change it?', 'warn', width=c.w - 20)
for i, (t, hot) in enumerate([('Change', True), ('Cancel', False)]):
    w = mk.tw(t) + 22; x = c.x + 10 + i * 78
    k.d.rounded_rectangle([x, c.y + 50, x + w, c.y + 70], radius=4, fill=mk.STYLE['selected'] if hot else mk.STYLE['field'], outline=mk.STYLE['selected'] if hot else mk.STYLE['box_border'])
    k.text((x + 11, c.y + 64), t, 11, (255, 255, 255) if hot else mk.STYLE['text_value'])
k.note((1236, 270), "C-9 (question 5 a): a control box keeps its two lines and adds one line per value; a click on a value edits it in place. Changing Treat as asks first when connections would go.", 'grey', width=420)
k.tag('Proposal C')
print(k.save('proposal-C-9-control-box-in-place.png'))
