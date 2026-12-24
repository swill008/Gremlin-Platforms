# Editing in the Binding Flow Editor: the user's answers, 2026-12-24 08:56 ("approved as recommended")

Mock-ups: claude/plans/2026-12-24-edit-on-screen-mockups/ (A, B, C-1..C-8, drawn on trial build 6's real snapshot). The user's direction before the questions: "I want all boxes that are put into the editor to be able to be edited directly. use a menu when needed for large batches maybe. but in the end, the purpose of the editor is to edit quickly, not to be buried in menus and clicks." and "we show each item or bind on the card, so editing it directly makes sense to me". The answer covers the six open questions (taken as all six; the user may narrow it):

1. C on every box: each box shows its main values as text, and a click on a value edits it right there (Enter keeps it, Esc cancels, one Undo step). Edit Settings... opens today's settings card for the full form and for several selected boxes.
2. A shared item edited from the editor (an OSC target, a Logical Device input, a mode) follows the insert rule (D-Q10 a): changed in memory, the profile shows *, Save writes it, one Undo step in the editor's list.
3. Changing an input's kind while boxes use it is refused, naming the boxes: "Gear lever is used by 2 boxes as a button. Change them first, or make a new input."
4. Built as part of Stage 2, on its own side branch, after the spec is updated with these answers; it doesn't touch Stage 1's install and check.
5. In a box's quick list, a vJoy button another control already sends to is greyed but still choosable, with the tooltip "vJoy 1 Button 2 is used by Test Stick · Button 3. Two controls may overwrite each other."; picking it gives hint 3's mark as today. (The mock-up's red text is replaced: red means "can't send".)
6. A vJoy button the output module doesn't claim shows "(not claimed)" in RED text (the user, straight after: "text can be red in this case"; red is the program's "can't send" colour), not choosable from the quick list, with the tooltip "vJoy 1 Button 9 isn't claimed. Claim it in Output Module Setup first."; the full settings card can still pick it, as today.

Spec changed by these: 16 S83-S85, S87, S92; 05 S26, S194 (OK applies as one Undo step; Cancel changes nothing -> each in-place change is its own Undo step; the settings card stays for the full form).
