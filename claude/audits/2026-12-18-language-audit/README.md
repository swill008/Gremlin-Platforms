# Language audit, 2026-12-18 (combined report)

Every line the reader sees, checked against `claude/writing-guide.md`
(approved 2026-12-18). Read-only: nothing in the program, Help or
release-notes/ was changed. Brief: `BRIEF.md`. 10 agents (Sonnet), about
25 minutes.

## Counts

| Area | File | Findings | New texts | Notes |
|---|---|---|---|---|
| Window text, QML files 1-90 | QML-1.md | 110 | 6 | multi-word strings; Main.qml, Device Mapping Editor read in context |
| Window text, QML files 91-181 | QML-2.md | 126 | 5 | one-word buttons not read one by one |
| Rust UI crate | RS-UI.md | 65 | 0 | strings built in `*_model.rs` from pieces not checked |
| Rust core crate | RS-CORE.md | 88 | 2 | ~210 of ~890 literals reach a window |
| Other Rust crates | RS-REST.md | 88 | 2 | search-based; `ctl` crate (gremlin-ctl help) not covered |
| Help: Device Bindings, Device Mapping Editor, Getting started | HELP-1.md | 169 rows (several hundred sentences) | 3 | all three files need topic rewrites |
| Help: Tools, OSC | HELP-2.md | 199 | 0 | ~14 topics to redo whole |
| Help: Device Library, Home, Options, Logical Device, Modes | HELP-3.md | 192 | 0 | "Import a device file" to split in 3 |
| What's New (18 versions) | NEWS.md + whats-new/ | 436 entries redrafted, 4 summaries | 0 | proposed copies only |
| Glossary and style papers | GLOSS.md | 27 | 0 | 7 questions |

Window and message text: 477 lines to reword, 15 new texts proposed.
Help: 560 rows, about 30 topics to rewrite whole, 3 new texts.

## Patterns (in order of how often they occur)

1. Clipped fragments: "Label: fragment" bullets, "Not written.", "Saved at once."
2. Colons and semicolons used to join two sentences.
3. The program or a passive as subject where "you" fits ("Checks on this
   screen are not saved" → "You haven't saved the ticks on this screen").
4. "goes / go with it" for "is removed" in delete confirmations (~25 places).
5. Messages and errors with no next step ("Export failed.", "This file
   can't be read.").
6. Help topics that open with a definition instead of why you'd use it
   (~80 topics), and "Good to know" sections of 8-15 loose bullets.
7. Very long sentences in Help (up to ~110 words).
8. Word drift: "checked" for ticked, "the Library" for Device Library,
   "built-in input" for internal input, "pictures" for images, "Configure
   vJoy" for Tools › Drivers, grey/gray and colour/color mixed.

## Lead checks (verified, 2026-12-18)

- "wires" is on screen: qml/DialogDevicePack.qml:98, 585 and others;
  about 14 core messages; Help home_devices.js. Confirmed.
- Glossary table broken by a blank line: confirmed (claude/glossary.md, the
  blank line after the OSC rows; later rows render as plain text).
- RS-CORE "module_import.rs may be dead": WRONG. It is used by
  app/src/library_store/import.rs and app/src/modules_world/store_calls.rs.
  Its strings stay in scope.
- Spot check of 12 random rows across QML-1, RS-CORE and HELP-3: wording
  follows the guide. One needs a fact check at rewrite time: RS-CORE #9
  changes "was not written" to "wasn't imported".
- HELP-1 did not read the glossary; its proposals are checked against the
  glossary during the rewrite.

## Gaps to cover in the rewrite (not missed silently)

- RS-UI: messages assembled in `*_model.rs` files.
- QML-2: one-word buttons and labels.
- gremlin-ctl's own help text (`native/crates/ctl`).
- Tests and golden files that pin wording: each list has a "Pinned by
  tests" section; golden files shared with the frozen Python program
  (test/golden_files, test/unit/frozen_backend.py) need regenerating.

## Decisions for the user

Answered 2026-12-18, all as recommended (D-WRITING-GUIDE in claude/decisions.md):
1a "wires" becomes "actions" everywhere, glossary too. 2a US spelling
(gray, grayed out, color). 3a Help may drop old-fix lines and split Check for
updates, Import a device file and the search box; ids and links kept. 4a new
texts approved line by line before the rewrite (list: NEW-TEXTS.md). 5a no
summaries for 1.0.30-1.1.3. 6a glossary takes the Input Tester's on-screen
title.
