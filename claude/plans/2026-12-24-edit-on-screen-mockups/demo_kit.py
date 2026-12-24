# Redraws proposal C-2 (address edited in place) with mockkit: ~25 lines.
import mockkit as mk

k = mk.load('today-1-editor')
boxes = []
for i in (1, 2, 3):
    r = k.rect('flowBox:send%d' % i).with_h(70)
    first = i == 1                              # box 1: the address is left out, a field goes there
    head = 'Mixer \u00b7 ' + ('' if first else '192.168.1.20:9000')
    boxes.append(k.box(r, 'Send OSC', [head, '/mixer/fader%d' % i], selected=first))
b = boxes[0]
fr = k.span(b, 0, 'Mixer \u00b7 ', '192.168.1.20:9000')                 # where the address sits
k.field(mk.Rect(fr.x - 2, b.y + 28, fr.w + 7, 19), '192.168.1.20:9000', selected=True)
msg = 'Mixer is used by 3 boxes. Enter changes all 3; Esc cancels.'      # drawn last: it overlaps box 2
c = k.card(mk.Rect(994, b.y1 + 6, mk.tw(msg) + 18, 24), pointer_to=(fr.cx, b.y1 + 6))
k.text((c.x + 9, c.y + 16), msg, 11, mk.STYLE['note_grey'])
k.tag('Proposal C')
print(k.save('demo-kit-C-2.png'))
