# Several configurations per device in the Device Library: plan (2026-12-19)

Status: BUILT on cfg/base and fixed after three reviews, a look check, a speed check and a Help check; the final fixes are done (2026-12-19; reviews: `claude/audits/2026-12-19-library-configurations/REVIEWS.md`). Left: install, merge into rust-port; no push or release without the user's word (user, 2026-12-19: "use the small button row ... go ahead and build it"). Decision name: D-LIB-CONFIGS. Pictures beside this file.

## The user's answers
- Local only, no GitHub repository of devices for now.
- "the date as you have, description, and I can add/edit as necessary on the import or when I save to the library. one is my active device and the rest are stored". No version numbers.
- "I want items and configurations in the library to be dedicated intentional operation."
- Switching the active one asks about edits: save as new, replace, don't save.
- An import asks which of the user's sticks it is for, or a separate device. It is only stored, never active by itself.
- Make Active puts the bindings into the open profile and says which modes are replaced.
- Autosaves: "Autosaved Configurations", "a sub/child of the parent and keep it foldable". Folded at the start; the Autosaves chip and View item go.
- "configuration" replaces "saved setup" everywhere (program, Help, glossary).
- One save makes one configuration, from one profile.
- A short name (up to 40 characters; the date when there is none) in the list, the description in the pane.
- The popups open in the side pane: Save, Import, Make Active, Copy, Swap, Change vJoy Output, Tidy, Settings. Only short delete questions stay boxes. Leaving a page with typed text asks first.
- The pane is redesigned to match the list, with tabs Overview, Bindings, Device Map, Compare; for looking only.

- Editing: "use the Edit Bindings button that opens Device Bindings". The active one opens at once; a stored one offers Make Active first; then it is saved back to the Library. Editing a stored file inside the Library was not chosen (not-chosen-editing-in-library.png).

- Buttons: "use the small button row". One row along the bottom of the pane, sized to the words: the main one blue on the left, less-used ones under More, the red one far right. Device: Save Configuration to Library…, Edit Bindings…, Copy to Another Stick…, Export…, More (Swap, Change vJoy Output), Remove from Library…. Configuration: Make Active, Edit Bindings…, Copy…, Export…, More (Change vJoy Output), Delete…; the active one has Save Configuration to Library… in place of Make Active. Autosaved: Make Active, Edit Bindings…, Save Configuration to Library…, Export…, Delete…. Pages: the main button and Cancel. Narrow window: what doesn't fit goes under More.
- "ensure you do a full code analysis of each function to check how and what everthing does, updating the program map and all living documents."

## Not part of it
Editing a stored file inside the Library, an online repository of devices, a push, a release.
