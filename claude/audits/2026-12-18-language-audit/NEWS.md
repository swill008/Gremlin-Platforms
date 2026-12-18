# NEWS: language audit (release notes rewrite)
Files: release-notes/1.0.30.md to 2.0.4.md (18 files) and DRAFT-next.md  ·  Started/Ended: see report
Counts: 19 files checked (18 rewritten, DRAFT-next.md copied unchanged: it has no entries) · 436 top-level entries rewritten · 4 summary paragraphs rewritten (2.0.1, 2.0.2, 2.0.3, 2.0.4) · 0 new texts proposed

Proposed copies are in `claude/audits/2026-12-18-language-audit/whats-new/<same file name>`. Nothing in `release-notes/` was edited.

## What was kept exactly
First heading line, `Released <date>` line, section headings and icons (1.0.30 to 1.1.3 keep New / Changed / Fixed; 2.0.x keep the icon headings), the number and order of top-level entries (counted: every file matches), and every fact, number, on-screen name and quoted message.

## What changed
- Bold heading is now sentence case, ends with a full stop, and says the benefit or what was fixed (New and Improvements start with a verb; Fixes say what went wrong).
- Text is plain, uses "you", "we" and contractions, and US spelling in prose (license, center, color). On-screen names stay as they were (for example "Favourites", "Greyscale", "colour key" where the old screen said so; see Unsure).
- Old files that had no summary paragraph (1.0.30 to 1.1.3) did not get one: adding it would add an element the file layout never had. Say if you want one written for each.

## Before and after (15 examples)
| # | Version | Before | After |
|---|---|---|---|
| 1 | 2.0.4 summary | This version makes Export / Import Device safe to rely on and fixes Undo in the Device Library. | You can now count on Export and Import to move a device's whole setup, and Undo in the Device Library puts back exactly what changed. |
| 2 | 2.0.4 | **Stop the Profile to Import**: while a profile runs, Import and Restore Import are grey, and a tooltip says "Stop the profile to import." | **Importing waits until you stop the profile.** While a profile runs, Import and Restore Import are greyed out, and a tooltip says "Stop the profile to import." |
| 3 | 2.0.4 | **Freezes When Importing**: importing the OSC file, a Logical Device file, ... froze the program and lost unsaved work. | **No more freezes when importing.** Importing the OSC file, a Logical Device file, ... froze the program and lost unsaved work. We fixed it, and ... |
| 4 | 2.0.3 | **Less Work While Hidden**: while a window is minimized or in the tray, its live bars and presses are no longer updated, so the program uses less of the processor. | **Use less processor time while a window is hidden.** While a window is minimized or in the tray, we no longer update its live bars and presses. |
| 5 | 2.0.3 | **Slow Device Maps**: the Device Mapping Editor froze for about three seconds each time ... | **The Device Mapping Editor opens a large controller's map without freezing.** It used to freeze for about three seconds each time ... |
| 6 | 2.0.3 | **Undo After Renaming a Mode**: Undo and Redo put a binding back under the mode's old name, where it was lost from view. | **Undo after renaming a mode keeps bindings in view.** Undo and Redo put a binding back under the mode's old name, where it was lost from view. They now use the new name. |
| 7 | 2.0.2 summary | **Gremlin-Platforms 2.0.2 names every controller the same way on every screen, so an unplugged stick shows its own name instead of a long id.** It also fixes the problems found in a full check ... | **Every controller now has the same name on every screen, so an unplugged stick shows its own name instead of a long id.** We also fixed the problems we found in a full check ... |
| 8 | 2.0.2 | **No More Unknown Device**: the Input Monitor, Trace and the Swap Devices list no longer say Unknown device ... | **No more "Unknown device".** The Input Monitor, Trace and the Swap Devices list no longer say Unknown device or A device. When nothing knows a controller's name, they show its id. |
| 9 | 2.0.1 | **A Native Program**: Gremlin-Platforms is now built as a native Windows program instead of a Python one. | **Run as a native Windows program.** Gremlin-Platforms is now built as a native Windows program instead of a Python one. |
| 10 | 2.0.1 | **Voice Fallback**: if the engine you chose can't speak a phrase ... | **Never miss a phrase when a voice can't speak.** If the engine you chose can't speak a phrase ... a Windows voice speaks it instead. |
| 11 | 1.1.3 | **Axis Sensitivity** action: curvature and output range for an axis, in your own action list | **Add curvature and output range to an axis as an action.** The **Axis Sensitivity** action goes in your own action list. |
| 12 | 1.1.0 | **What's New** is displayed after an update; click What's New to read the notes. Also can be reviewed in the Help › What's New… | **Read what's new after an update.** What's New appears after an update, and you can click What's New to read the notes. You can also read them any time in Help › What's New…. |
| 13 | 1.0.39 | **The installer closes Gremlin-Platforms for you.** When you install an update while ... | **Update without closing Gremlin-Platforms yourself.** If it's running when you install an update, even hidden in the tray, the installer asks it to close ... |
| 14 | 1.0.32 | **Reliability**: the program no longer sends output outside a Run, quits cleanly, and avoids several rare hangs and leaks | **Fewer rare hangs and leaks.** The program no longer sends output outside a Run, quits cleanly, and avoids several rare hangs and leaks. |
| 15 | 1.0.30 | **One Help**: all help is now one book with a chapter per part of the program | **Find answers in one Help book.** All help is now one book with a chapter for each part of the program. |

## Changes to structure (tell me if you'd rather I undo them)
- In 1.0.34 (11 entries), 1.0.35, 1.0.38, 1.1.1 and 2.0.1 a few long entries were split into short sub-bullets so each sentence stays short and no fact drops. The count of top-level entries is unchanged in every file. Older files already used sub-bullets.
- Some entries run to 3 sentences (or sub-bullets) where cutting to 1-2 would drop a fact (for example the 2.0.1 voice entries, 2.0.3 vJoy Viewer). I kept the facts.
- The guide's before/after table rewrites 2.0.4 "Import Ignored Wording" into a new message ("matches what's already on this device"). That changes the quoted on-screen text, which is a fact, so I kept the old quoted wording and only changed the heading and sentences.

## Unsure (meaning, spelling or whether the reader sees it)
1. 2.0.1 has no `Released <date>` line (the other files do). I left the file as it is; the What's New window shows no date for 2.0.1.
2. On-screen spellings that differ from the US rule: "Favourites" (1.0.33: I wrote "favorite commands" in prose), "Greyscale" and "greyed out" (greyed is used on screen), "colour key" (2.0.1). If the screen words changed since, say so and I'll match.
3. 1.0.31 "Gremlin expects" and the Input Tester's tags use "Gremlin" short for the program. I wrote "Gremlin-Platforms" (the guide and glossary say so); the Input Tester's own window text may still say "Gremlin".
4. 1.0.38 and 1.0.39 mention "Screen Saver Mode" device disabling by "a small helper, Gremlin Device Helper": kept as is.
5. 1.1.0 "Release Candidate 2 / Gremlin-Platforms R2": kept; it's a version name, not wording.
6. 2.0.3 "Search Box Tags", "Tag tick": kept "Tag" as on screen; "tag" meaning is as I read it (turns text into an exact-match chip).
7. 2.0.1 "Refresh Axes ... runs in the same order": an internal-sounding action; I kept it because the old note shows it on screen, but a reader may not know what it is.
8. 2.0.3 "Merge Axis ... Use This Axis" and "Add Action ... 0 of 0 offered": kept the exact on-screen strings.
9. Entries that mention internal words the guide discourages ("claim", "plane", "module file", "pack files", "dill.dll"): kept because the older note shows them on screen or in a message. They are candidates to cut if you agree: 1.0.33 "both planes", 1.0.34 "claims", 2.0.1 "pack files", 2.0.3 "Could not load dill.dll".
10. DRAFT-next.md copied unchanged (no entries). Its note text is internal, not reader-facing.
