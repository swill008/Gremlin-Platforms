# How the text looks: DirectWrite (default) against Qt's GDI font database (M-FONTPIC, 2026-12-22, 14:35-15:12)

Question: with `QT_QPA_PLATFORM=windows:fontengine=gdi` (about 24 MiB less committed memory in the tray) does the program's text look different from today's DirectWrite? A third variant, `fontengine=freetype`, was also shot.

Method: dev 2.0.7 (`E:\RustBuild\act-stage2-deploy\app\gremlin_app.exe`), test copies through `tools/memory_parts.py` Run (`tools/test_copy.py --test-home`), each in its own home under `E:\RustBuild\mem\measure\M-FONTPIC\`, the user's data copied from `E:\RustBuild\backup-2026-12-22-devinstall` (same UI scale, from the copied configuration). Same screen (DISPLAY5), same script, one copy at a time, so every pair is the same windows at the same size. Screenshots come from the control API (`window.screenshot`); the side-by-side images only place two real screenshots next to each other (left DirectWrite, right the variant, each labelled). `program.paths` was inside the test home in every copy; the real-data fingerprint guard raised nothing; only my own pids were stopped. 41 screenshots per variant: main window pages, Tools and Help menus, a message dialog, every Options section (10), Device Library, Device Mapping Editor, Live Log Reader (Config, Debug, Input Monitor, Trace tabs), Input Tester, Manage Modes, History, Health, About, Help, Search, Plugins, vJoy Viewer, Device Information, Drivers, Calibration, Screen Saver Mode. The Debug tab click was ambiguous (two items named Debug), so that picture repeats the Config tab. Non-Latin text: the mode "Default" was renamed in the test copies to `日本語 Ελληνικά Кириллица ✓ ★ 🙂`, and the same text was typed into the Search window. Raw shots: `E:\RustBuild\mem\measure\M-FONTPIC\shots\<variant>\`; scripts: `shoot.py`, `compose.py`, `diff.py` there.

Pixel comparison (`diff.py`, a pixel counts as different if it moves by more than 24 of 255): GDI against DirectWrite is **0.00 % different in 37 of 41 pictures**, same size too. The other four (Options > Folders 1.24 %, Device Library 0.20 %, Live Log Config/Debug/Trace 1.5 %) differ only in the rows that show a folder path (the homes have different names) or a clock time; the bounding boxes lie on those rows. FreeType differs in 0.2 to 8.7 % of pixels in every picture.

## Result table

| Window | Difference, GDI | Difference, FreeType (extra) | Picture (GDI / FreeType) |
|---|---|---|---|
| Main window, Home, toolbar icons (icon font) | same (0.00 %) | slightly different (glyph shapes and spacing, same weight) | `main-home--directwrite-vs-gdi.png` / `...-freetype.png`, zoom: `zoom-toolbar-icons--directwrite-vs-gdi.png` |
| Tools menu open | same | slightly different | `main-tools-menu--...` |
| Device Bindings page | same | slightly different | `main-device-bindings--...` |
| Message dialog at start | same | slightly different | `dialog--...` |
| Options, General (and the other 9 sections, in the shots folder) | same | slightly different: lighter, slightly different letter spacing | `options-general--...`, zoom: `zoom-options-text--directwrite-vs-freetype.png` |
| Options, Folders | same except the path text (different home folder) | slightly different | `options-folders--...` |
| Device Library | same except one path row | slightly different | `device-library--...` |
| Device Mapping Editor | same | slightly different | `device-mapping-editor--...` |
| Trace tab (Live Log Reader) | same except clock times | slightly different | `trace-tab--...` |
| Input Monitor tab | same | slightly different | `input-monitor-tab--...` |
| Manage Modes | same | slightly different | `manage-modes--...` |
| About, Help | same | slightly different (Help page has the most text: 8.7 %) | `about--...`, `help--...` |
| Non-Latin text (Japanese, Greek, Cyrillic, check mark, star, colour smiley) in the main window mode field, Manage Modes and Search | same: all characters present, Japanese falls back to a CJK font, smiley is in colour, no boxes | slightly different: all characters present, smiley in colour, Latin text a little narrower and lighter | `unicode-main--...`, `unicode-manage-modes--...`, `unicode-search--...`, zoom: `zoom-unicode-line--directwrite-vs-gdi.png` / `...-freetype.png` |

No picture in any variant has missing glyphs, boxes or a wrong font: broken = none.

## Memory, for the record (committed private MiB, tray 60 s, test copies, interleaved, n=4/3/3)

| Variant | Fresh tray | After a session (Device Library and Mapping Editor opened and closed, then 60 s in the tray) | privWS fresh |
|---|---|---|---|
| DirectWrite (default), n=4 | 103.5, 105.6, 105.7, 110.6 | 147.3-149.2 | 14.7-15.1 |
| GDI, n=3 | 81.9, 82.5, 85.5 | 123.9-127.2 | 15.0-15.1 |
| FreeType, n=3 | 91.9, 92.0, 92.1 | 125.3-126.7 | 14.3-14.7 |

GDI saves about 20-27 MiB fresh and 20-25 MiB after a session; FreeType 12-18 and 21-24. The first perf.memory call was never made in these runs, so no 9 MiB heap offset is in these figures. Start (visible, 30 s): default 336-344, GDI 318-323, FreeType 329-330.

## Verdict

With the GDI font database the text looks the same as with DirectWrite: the pictures are pixel-identical wherever the content is the same, including the icon font, bold and small text, fallback for Japanese, Greek and Cyrillic and the colour smiley. The reason is probably that Qt Quick draws these glyphs from the font's outlines either way (unverified; not tested with other render types). FreeType is the one that looks different (slightly lighter, other spacing), so it is the worse choice on looks and saves less. Not tested: variable fonts, other UI scales, other monitors' DPI, systems with other fonts installed, the user's own screen.
