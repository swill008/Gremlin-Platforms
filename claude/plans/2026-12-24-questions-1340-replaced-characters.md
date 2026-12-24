# Replaced-characters Save question, 2026-12-24 ~13:40 (pc-lead), answered by the user: "approved as recommended" (1 a)

1. **a)** Saving a profile that was opened with replaced characters asks first: "This file had characters that couldn't
   be read; saving replaces them with a placeholder. Save anyway?" The control API's profile.save and profile.export answer
   refused with that sentence unless the call passes confirm: true. After one confirmed save the flag clears and it stops
   asking. 04 S110 gains "and the open profile's Save asks the same way". (FIX-LIST item 19, CP-18; writer DATA.)
