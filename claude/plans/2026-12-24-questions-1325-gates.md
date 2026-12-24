# Gates question, 2026-12-24 ~13:25 (pc-lead), answered by the user

The user: "I want all boxes to be movable and selectable. when we get to stage 2 I want the right click menu to allow me to
chage the mode box into a central box. but I guess we will have to do that for stage 2. But in stage one we can make it
selectable in this run? or next? thoughts?"; then answer **1 a)** (this run: gates selectable and movable, each move one
Undo step, the place saved with the binding; 16 S72 to read "The gates should be drawn dashed, from the profile's modes,
the claims in Module Setup and the state of the profile. They can be selected and moved like boxes (each move one Undo
step, the place saved with its binding); they can't be deleted or given connections. Double-clicking a Claim gate should
open Module Setup for that device."), and: "we also need an autoarrange. I want the user to be able to move any item on
the map and that will be stored."

- Stage 1 (this fix round, FIX-LIST item 43, writer GATES-MOVE): every chart item (boxes, gates, inherited chips)
  selectable and movable with a stored place; Arrange > Tidy Everything (16 S100, the existing auto-arrange) and Align
  include gates and chips.
- Stage 2 change request (FIX-LIST item 44): the Mode box's right-click turns it into a central box (the approved D-6 of
  09:26 draws shared gates as one central box automatically). Settle with the user at the Stage 2 merge.
- The user, ~13:35: "i want to select the auto arrange, not for it to fire on its own." So the auto-arrange is only the
  chosen commands (Tidy Everything / Tidy Selection); 16 S99 changes: an item with no place is laid out once when first
  shown and then moves only when the person moves it or chooses Tidy; adding, connecting or deleting other items never
  moves it; those first places are kept at the next save without marking the profile changed; an inserted box takes the
  place just right of the box it follows (lead's detail, sent to GATES-MOVE).
- The user, ~14:00: "1, what about this: a free control box is placed where you drop it, and you can move it. It becomes a
  saved binding with its first connection. it is saved in the layout file but has no connection." and, asked whether to
  build it in this run: "yes". Built by GATES-MOVE (FIX-LIST item 47): a Setup control dropped on empty chart places a free
  control box, saved in the profile file as a layout entry (no binding; 04 S68 unchanged) until its first connection makes
  it a binding in one Undo step; it travels and is skipped like places (16 S97); 16 S63 changes (D-16-FREE-CONTROL).
