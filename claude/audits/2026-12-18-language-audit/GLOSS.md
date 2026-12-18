# GLOSS: language audit
Files: claude/glossary.md, claude/help-style.md, claude/plans/help-style-guide.md (checked against qml/*.qml, qml/help/*.js, release-notes/*.md, native/crates/*/src)  ·  Started 09:11  ·  Ended 09:27
Counts: 325 glossary lines + 161 lines of style papers checked · 27 findings (glossary entries 12, banned words in use 6 groups, style-paper rules 8, missing terms 8; some grouped) · 14 new or corrected glossary texts proposed

No file was edited except this one. Glossary line numbers are from the file as read on 2026-12-18.

## 1. Stale or conflicting entries

| # | Glossary line | Problem | Proposed entry text |
|---|---|---|---|
| G1 | 132 | A blank line sits between row 131 and row 133, so the table ends there. Rows 133-247 (about 115 rows, from "Note" to "Voice") lose their header and show as plain text in a Markdown viewer. | Delete the blank line at 132. |
| G2 | 44, 46 | Says the Input Tester's window title is "Gremlin Input Tester" and that "Gremlin" alone is its one allowed short name. The screen says otherwise: the window title is "Gremlin-Platforms Input Tester v<version>" (qml/tester/InputTester.qml:23) and the Copy result text starts "Gremlin-Platforms Input Tester: ..." (native/crates/input_tester/src/compare.rs:829). The exe and the Windows application name stay "Gremlin Input Tester" (app.rs:138). Help calls it "Gremlin Input Tester" in bold (tools.js:423, 455), which matches neither. See Glossary question Q1 for which side moves. | If the screen wins (recommended, since row 135 says Gremlin-Platforms in titles): "**Gremlin-Platforms Input Tester** (its window title; its exe is `Gremlin Input Tester.exe`); **Input Tester** in sentences, menus and buttons ...". Help then reads **Input Tester**, with the exe name only where the file is meant. |
| G3 | 286, 287 | "Favourites" (British). The screen and Help use "Favorites" (native/crates/ui/src/backends/options_window/layout.rs:15 "Favorites shown"; Help device_mapping_editor.js:163, 518-525). Also breaks row 140 (US English). | 286: "**Favorites** at the very top ..."; 287: "**Favorites**: The commands you mark with the ☆ ..." (also "Favorites shown" in 286). |
| G4 | 84, 92, 94, 99, 177, 278, 300 | US English says color/center; these entries still say "colour key", "centred", "colour" (row 278 "Page colour"). Row 61 even says "always Center (US spelling)". | colour -> color and centred -> centered on those lines. Rows 58-59 keep "Centre" only in the Instead-of cell, which is right. |
| G5 | 277 | Typo: "is a image of a device". | "is an image of a device". |
| G6 | 85 and 86 | Two rows for the same button, **Remove from <axis>**. Row 86 still carries the old pre-D-SENS-FLOW text. | Merge into one row: keep 85's idea and 86's behaviour ("asks 'Remove sensitivity settings from the <axis>?', buttons **Remove** and **Cancel**; greyed when the axis has no saved sensitivity; one Undo step; History 'Remove sensitivity of <axis>'"). |
| G7 | 71 and 83 | Both define the **Precision mode** switch; 83's "Use Precision mode" history sits in the Instead-of cell of 83 but 71 is the newer text. | Merge 83 into 71. |
| G8 | 82 and 94 | Both define **Editing Normal / Precision**; 82 says "in step 2", 94 says "settings below". | Merge into one row, keeping 94's tooltip. |
| G9 | 84 and 97 | Both name the **Stick** table (row 84 "Stick Position", row 97 "Stick (until 2026-12-13: Stick at)"). 84 is newer. | Merge 97 into 84. |
| G10 | 267 (Mode core term) | "A mode uses its parent's actions for inputs it leaves empty." Row 2 bans "Empty" for an input with no actions. | "A mode uses its parent's actions for inputs that have no actions of their own." |
| G11 | 257, 274, 282 | Menu paths written "File → Save", "Tools > History", "Device Map Options > Editing". The guide says menu paths use "›". | 257: "(File › Save)"; 274: "(Tools › History, or History in an editor)"; 282: "The Device Map Options › Editing tick box". |
| G12 | 299 (Wire) and 324 | Core term **Wire** and the approved text "No profile is open, so no wires will be in the file." conflict with the writing guide, which lists "wires" as an internal word and proposes "actions" (guide section 6, row 6). The screen still says wires in 10 places (see section 2, B1). help-style-guide.md decision 5 says **Wires** stays. Needs a decision (Q2). | If "wires" goes from the screen: 299 becomes an internal-words note ("The link from a control to an output. On screen and in Help, say **actions**; **Wire** stays a spec and code word"); 324 reads "No profile is open, so the file won't include any actions. Open a profile first if you want them." and the **Wires in these modes** row reads **Actions in these modes**. |
| G13 | 323 | Entry text: Importing "left stick.gmap" would change nothing on <device>. Nothing was changed. The guide's example (section 6) leads with the reason. The screen matches the glossary today (DialogDevicePack.qml:772). | Text: "\"left stick.gmap\" matches what's already on <device>, so there's nothing to import." Button **OK**. Title **Import Ignored** stays. |

### Entries whose "Use" wording is clipped, joined by a colon, or passive (guide section 3 and 5)

These are quoted screen texts. The glossary row and the screen both change, so each needs the user's approval. Proposed wording follows the writing guide.

| Line | Today | Proposed |
|---|---|---|
| 16 | ViGEmBus driver not found: the Xbox pads can't be sent. | The ViGEmBus driver isn't installed, so the Xbox pads can't send. (**Open Xbox Setup** stays.) Note: row 172 says test_glossary_words.py depends on this text staying. |
| 18, 155 | Nothing to add: no image found. | There's no image here to add. (the guide's own example) |
| 56 | Claim an output on a vJoy output module first. | Claim an output on a vJoy output module first. (Keep: it names an on-screen step. Only drop the capital "Claim" if "claim" becomes an internal word, see Q3.) |
| 80 | Copied axes become edited until Save. | Copied axes stay marked as edited until you save. |
| 87 | Save writes every edited axis. | Save writes every axis you've edited. |
| 88 | Y Axis: bind a precision button to save. | Y Axis: bind a precision button before you save. |
| 113 | The layout changed elsewhere; your unsaved changes for <device> were dropped. | The layout changed elsewhere, so your unsaved changes for <device> were dropped. |
| 116 | The Device Mapping Editor could not load. | The Device Mapping Editor couldn't load. Close it and try again. (adds what to do; the reason stays in the log) |
| 143 | No axes send to this output. / No buttons send to this output. | Nothing sends axes to this output yet. / Nothing sends buttons to this output yet. |
| 228 | Devices can't be disabled: the helper isn't running | Devices can't be disabled because the helper isn't running. (button **Try again** stays) |

## 2. Banned words still in use

Searched the "Instead of" words of every glossary row in qml/*.qml, qml/help/*.js, release-notes/*.md and quoted strings in native/crates/*/src. Skipped: code identifiers, comments, log lines, test files, other senses of a word.

### B0. Clean (no reader-facing use)
Help (qml/help/*.js) has none of: Button Map, Auto Mapper, Device Pack, Unmapped, Not bound, Toggle Active, Activate Gremlin, Driver Manager, Remote control, Remote API, Support bundle, Export logs, Watchdog, Configure input module, photo, picture. The window text in qml/*.qml and the Rust strings are also clean for these words (every hit is a code name, a comment or a log line such as `Device Pack: ...` in library_wiring.rs:180, 232, which are system-log lines).

### B1. "wires" on screen (guide: internal word)
| File:line | Line |
|---|---|
| qml/DialogDevicePack.qml:98 | No profile is open, so the file will have no wires. |
| qml/DialogDevicePack.qml:585 | The files were imported, but the wires were not. |
| qml/DialogDevicePack.qml:672 | The wires and actions of " + device + " in " + mode.name ... |
| qml/DialogDevicePack.qml:677 | Wires to " + from + " will send to " + to + ". |
| qml/DialogDevicePack.qml:681, 715 | Some wires send to Logical Device inputs that don't exist here: ... |
| qml/DialogDevicePack.qml:1116 | Export saves the device, its map and images, and the wires in the ticked modes. Nothing on the device is changed. |
| qml/DialogDevicePack.qml:1220 | Wires in these modes (label) |
| qml/help/home_devices.js:538, 586 | Under **Wires in these modes** ... / Each ticked mode under **Wires** ... (Help follows the screen) |
| release-notes/1.0.32.md:8 | the Configuration page's wire labels turn red |

Glossary row 324 already lists "Pack, Wires not written" as words to avoid, yet the screen above still says wires. This is the same conflict as G12.

### B2. "module file" / "claim" in What's New (guide: never, unless on screen)
"Module File" is a box on screen, so these are allowed by help-style-guide decision 5, but the writing guide's What's New rule is stricter. Listing for the release-notes rewrite (4b):
- release-notes/2.0.1.md:65, 70, 75 ("Claims and Runs ... claims from Module Setup ..."), 83
- release-notes/2.0.2.md:29 ("Kept Module Files")
- release-notes/2.0.3.md:59, 96
- release-notes/2.0.4.md:12 ("counts the module file, images, output modules and actions" — the guide's own before example), 19 ("a module file that was only saved in a different order")
- release-notes/1.0.26.md:33, 1.0.30.md:31 ("module file")

### B3. Old names used as current names in older release notes
These are the names of the time. The 4b rewrite should use today's names except where the note is about the rename itself (1.0.33.md:47-48).
- Button Map (now Device Mapping Editor): 1.0.26.md:19, 32; 1.0.27.md:5, 10, 13; 1.0.30.md:12, 17, 28; 1.0.32.md:44, 53; 1.0.33.md:48 (the rename note, keep); 1.0.34 none.
- Auto Mapper (now Auto Mapping Tool): 1.0.26.md:12, 36; 1.0.31.md:56; 1.0.33.md:47 (rename note, keep).
- Device Pack (now device file / .gmap): 1.0.26.md:19, 36; 1.0.31.md:56; 1.0.32.md:55, 65; 1.0.33.md:50 (about the old .zip, keep); 2.0.1.md:77.
- Pictures, Photo, Picture missing, Choose Picture…, Import Picture…, Reset Picture, Add Picture to Background…, Fit to Photo Frame (now Image, Device Image, Background Image, Map Image): 1.0.27.md:7; 1.0.33.md:8, 13, 14, 63, 68; 1.0.34.md:18; 1.1.0.md:14.
- "Configuration page" (now Device Bindings): 1.0.32.md:8, 55.
- "Can't be sent" tick (now Binding output not found): 1.0.32.md:8.

### B4. Words from the glossary "Instead of" column found in the screen
| File:line | Line | Banned word (row) | Verdict |
|---|---|---|---|
| qml/InputItemBindingConfigurationHeader.qml:221, 270 | "Activate between" / "Activate on" | Activate (row 1) | Different sense: when an action fires, not starting the profile. Not a violation, but row 1 should say "Activate" is banned only for the profile; see Q4. |
| qml/DialogLiveLog.qml:702 | `showUnbound` | Unbound (row 25) | Code name only. |
| qml/InputTester.qml:545 | " Opened on its own (without Gremlin-Platforms) ..." | none | OK. |
| qml/help/getting_started.js:122, 451 | "Gremlin Platforms folder" | Gremlin | The folder is really named "Gremlin Platforms", so it is its own name. Fine. |

### B5. "this program" instead of "the program"
Guide section 4 and glossary row 135 say "the program" in sentences. Found "this program" in qml/DialogHardwareHide.qml:366 ("this program replaces HidHide's program list ... This program does not install HidHide.") and qml/help/tools.js:423 ("HidHide never hides anything from this program"), 455, 500. Not a glossary "Instead of" word; listed as a low-priority consistency item for the screen audit areas.

### B6. Spelling
- qml/help uses "grayed out" in 22 places and "greyed" in 8 (device_bindings_actions.js:670, 679, 711; home_devices.js:19, 54, 175, 178, 578). The writing guide's own examples use "greyed out". US English says gray. See M7.
- Screen uses "Favorites" while two glossary rows say "Favourites" (G3).

## 3. Style papers

The writing guide replaces `claude/help-style.md` entirely and the voice, length and words parts (sections 1-3) of `claude/plans/help-style-guide.md`. Where the two differ, the writing guide wins unless noted.

### claude/help-style.md (61 lines; replaced)
| Line | Rule today | Problem | Which wins |
|---|---|---|---|
| 8-10 | Never "the user", "we", "our", "I" (except the Common questions title) | Still true for Help. The guide allows "we" only in What's New. The "How do I…?" exception is not in the guide. | Guide for who's talking. Keep the Common questions exception (add it to the guide, or say it's dropped; see Q5). |
| 13-15 | Steps use the imperative: "Select a device, then choose **Rename…**" | Guide 5: steps are sentences ("Double-click your stick to open **Device Bindings**"), not command fragments. | Guide. |
| 16 | "Plain, calm and professional. Short sentences. One idea per sentence." | Guide: friendly knowledgeable friend, vary the length, join ideas that belong together, no chopped fragments. | Guide. |
| 17 | Filler list: simply, just, easily, please, note that, basically | Same list; the guide adds "in order to". | Guide. |
| 18-19 | No blame or alarm, no exclamation marks | Same. | Either. |
| 20-21 | No internal words: "bug", "fix", "to-do" | Fine for Help. The guide's What's New has a "Fixes" section, so those words are allowed there. | Guide. |
| 22 | Sentence case for topic titles | Same; guide adds "start task headings with a verb" (already item 26). | Either. |
| 42 | "Related topics: links to 1-4 other topics" | Guide keeps help-style-guide.md sections 4a and 5 (links, page template), which do not mention a Related topics block. | The plan's section 5 template. Confirm whether Related topics stays (Q6). |
| 46-54 | Formatting (bold on-screen words, keys in bold, menu paths with ›) | Same as the guide. | Either. |
| 59-61 | Chapters: Getting started · Home and devices · Configuration and actions · Logical Device · OSC · Modes · **Button Map** · Device Library · Tools · Options and profile | Out of date. The real chapters (qml/help/*.js) are: Getting started, Home and devices, **Device Bindings and actions**, **Device Mapping Editor**, Logical Device, OSC, Modes, Device Library, Tools, Options and profile. Order here differs from the book. | Today's chapter list; delete this file when the guide replaces it. |

### claude/plans/help-style-guide.md
| Section | Rule today | Problem | Which wins |
|---|---|---|---|
| 1 Voice | "A friendly expert sitting next to the reader ... no jokes." | Same idea as the guide. | Guide (it is the longer, newer wording). |
| 2 Length | "aim for under 20 words; never over 30" | Guide: none over 25. | Guide (25). The guard test in section 7 ("a sentence over 30 words") must change to 25. |
| 2 Length | "Bullets: one idea each, under 25 words" | No conflict. | Keep. |
| 3 Words | "Screen names ... in **bold** the first time in a topic only." | Guide 5: on-screen words in bold, exactly as on screen; says nothing about "first time only". | Unclear: Q7. |
| 3 Words | "Never in Help: ... internal words (wire, fires, latches, cloak, snapshot, bus, claim, container action, instance, module file, .json)" | Decision 5 of the same file says screen labels and glossary terms stay (Wires, Module File, "(not claimed)"). The guide says internal words only "unless the reader sees them on screen". Consistent with decision 5, but "wire" appears in the "never" list and on a Help page (home_devices.js:538, 586). | Decision 5 plus the guide's "unless on screen". Resolves with Q2. |
| 3 Words | "A technical word the reader can't avoid is explained once ... 'vJoy (a virtual joystick driver games can read)'" | Guide example: "vJoy (a virtual joystick that games read like a real stick)". | Guide's wording. |
| 3 Words | "No full dialog texts quoted: name the box and its choices" | Guide gives no rule on quoting. Glossary and Help do quote some messages (help-style.md line 52 says quote them exactly). | Keep the plan's rule; delete help-style.md line 52. |
| 4 Facts / 4a Links / 5 Page template | Kept by the guide | Section 5 template lists "What it's for" first and "Good to know" last; guide section 5 says the same order ("heading, what it's for, how to, what you see, good to know"). | Same. |
| 6 Look | "Fewer bold words, so headings stand out" | Mild tension with guide "on-screen words in bold" but not a conflict about voice. | Keep (it is Look, not words). |
| 7 Automatic check | Fails on: sentence over 30 words; paragraph over 3 sentences; spec or decision number; never-in-Help word or glossary instead-of word; "›" outside a menu path | Guide section 8 widens it: sentence over 25, filler words, exclamation marks, on-screen text and What's New. | Guide section 8. |
| Decisions 1 | Long axis names Slider 1 / Slider 2 in Help | No conflict. | Keep. |

## 4. Missing terms

The writing guide's examples and rules use these words. The glossary has no entry for them. Proposed new rows; each needs the user's approval. Text is the recommended use; the Instead-of column is what to avoid.

| # | Idea | Use | Instead of |
|---|---|---|---|
| M1 | A physical joystick (guide examples: "copy a setup to another stick", "plug one in") | **stick** for a joystick or similar controller you plug in; **device** when the thing can be a keyboard, vJoy device, Xbox pad or the Logical Device (core term Device, line 258). Say **controller** only for what a game or HidHide sees (row 46). | gamepad, HOTAS (in screen text), unit |
| M2 | Ticking a check box (guide: "Tick each output", "Untick one to free it", "the ticks, names or device image") | **tick** / **untick** for a check box; **choose** for a menu item or button; **select** for an item in a list; **press** for a key or controller button; **click** only in Help for a step on screen | check, uncheck, toggle (verb), mark, enable, disable (for a check box) |
| M3 | Greyed-out controls (guide table says "greyed out", Help says "grayed out" 22 times, row 63 says "greyed") | **grayed out** (US English; row 140) | greyed, disabled, inactive, unavailable |
| M4 | The editor for one action (guide: "You have unsaved changes in the action editor") | **action editor** (the pane that opens beside Device Bindings; qml/ActionPane.qml) | action pane (used in Help device_bindings_actions.js:48, 679), config panel |
| M5 | A device's saved settings in plain talk (guide: "Copy a setup to another stick", "go back to an earlier setup") | **setup** in sentences for a device's whole configuration; **saved setup** (row 294) for one stored in the Device Library | config, configuration (for a device), preset, profile (a profile is the file) |
| M6 | A device that is connected (guide: "plugged in right now", "No other stick is plugged in") | **plugged in** in sentences; **Connected** / **Not connected** only for the card tag (row 68) | attached, present, online |
| M7 | The way the program starts a profile in prose (guide: "The profile is still running", "Stop it, then try again") | **the profile is running** / **stop the profile**; **Run** and **Stop** only for the buttons and states (row 1) | the program is running, Gremlin is active, execution |
| M8 | The file you import or export (guide: ""name.gmap" matches ...", "a Logical Device file", "an OSC file") | **file** for a .gmap, Logical Device or OSC file the reader brings in or sends out; **device file** when the kind matters (row 179) | pack, package, bundle, archive |

## Glossary questions (for the user)

1. **Input Tester's window title.** Glossary row 44 says "Gremlin Input Tester"; the screen's title bar and the copied result say "Gremlin-Platforms Input Tester". Options: a) change the glossary to the screen (title "Gremlin-Platforms Input Tester", exe unchanged, Help says **Input Tester**); b) change the screen to the glossary (touches InputTester.qml:23, compare.rs:829, tests). Recommended a): the glossary's own rule says Gremlin-Platforms in titles.
2. **"wires" on screen.** The Export / Import Device window says "wires" in 10 lines and Help follows it; the writing guide calls it an internal word and its example turns it into "actions". Options: a) rename on screen, Help and glossary to "actions" (touches DialogDevicePack.qml, home_devices.js:538 and 586, tests that pin the text); b) keep "wires" and add an explanation to the guide. Recommended a). This is a wording change on screen, so it waits for approval.
3. **"claim" in What's New and messages.** "Claim" is a core term (row 262) shown on screen (Module Setup, "(not claimed)"). The guide allows internal words in What's New only when the reader sees them. Is "claim" such a word, or should What's New say "tick" / "turn on" in its place? Recommended: allow it (the reader sees it), but add a short plain-words gloss the first time.
4. **"Activate" on Device Bindings.** "Activate between" and "Activate on" (InputItemBindingConfigurationHeader.qml:221, 270) use the word row 1 bans for starting the profile. Options: a) leave it and say in row 1 that the ban covers the profile only; b) rename these two labels (for example "Fire between", "Fire on" are not in the glossary, so need a new row). Recommended a).
5. **Common questions titles.** help-style.md line 10 lets Common questions titles say "How do I…?". The guide bans "I". Keep the exception? Recommended: keep it (reader's own words), add one line to the guide.
6. **Related topics block.** help-style.md ends each topic with Related topics (1-4 links). The kept page template (plan section 5) and the guide do not list it. Keep or drop? Recommended: keep as an optional last item.
7. **Bold first time only.** The plan says bold a screen name only the first time in a topic; the guide says on-screen words in bold. Which? Recommended: bold every time (simpler for the author and the guard test).
