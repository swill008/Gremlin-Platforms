# Why Qt's DirectWrite font database holds about 19 MiB of font tables, and a narrower fix (M-FONTLOG, 2026-12-22 14:35-15:14)

Measured by M-FONTLOG on test copies of dev 2.0.7 (`E:\RustBuild\act-stage2-deploy\app\gremlin_app.exe`, never changed). Every copy had its own marked test home under `E:\RustBuild\mem\measure\M-FONTLOG\` with the data copied from `E:\RustBuild\backup-2026-12-22-devinstall` (through `tools/memory_parts.py`: `prepare_home` and `test_copy.build_command`), and `program.paths` was checked before any step. The real-data fingerprint was the same before and after (`87761e23...0a6b`). All windows were on DISPLAY5, apart from one brief start-up window (see "Incidents"). Every copy was stopped through `program.exit` or by its own pid. At most 2 copies ran at once, and free RAM stayed at 38-39 GB. No program code was changed and nothing was built. The resource changes below were made only in copied `res` folders under my own folder.

"Private" is committed private bytes (Windows PrivateUsage). "privWS" is the private working set. MiB = 1,048,576 bytes. "Fresh tray" is 60 s after going to the tray. "After a session" means the Device Library and then the Device Mapping Editor were each opened for 5 s and closed, followed by 60 s in the tray. "Shown" is 30 s after start. n=3 per variant unless stated. A range is lowest to highest.

## Short answer

1. **Cause.** The program's own text uses symbols that Segoe UI (the program's font) does not have: ⚠ ✓ ✕ ✗ ★ ☆ ✦ ⓘ ▦ ⌄ ▾ ▸ ▶ 🛡. There are 128 uses in `res` (QML, JS, the theme), plus a canvas font named only `sans-serif`. The first time Qt meets a missing glyph, it asks the font database for the list of fallback families. Qt 6.11.2's DirectWrite database builds that list by **populating every installed font family**: 179 families in about one second, in alphabetical order, at start while `Main.qml` loads. For each font, DirectWrite creates a font face, and the face data goes into DirectWrite's **in-process "client-side font cache"**. That cache grows in 4 MiB blocks: blocks 2-5 are reserved during this pass, and block 1 when the icon font is registered. The Chinese and Japanese fonts are only the largest of the 179; they are not loaded for a reason of their own.
2. **Narrower fix, measured with a stand-in.** In a copied `res`, every symbol Segoe UI lacks was replaced with an ASCII stand-in, and the canvas font was named `'Segoe UI'`. With that, DirectWrite populated only 3 families (Segoe UI, Consolas, Segoe Fluent Icons) through start, tray and session. The copy used **12.9-17.4 MiB less in the fresh tray** (90.5-90.8 against 103.7-107.9), **14.4-19.5 MiB less after a session** (129.6-132.6 against 147.0-149.1), and about 17 MiB less while shown. Private Data after a session was 17.6-19.2 instead of 32.5-34.8, and handles were 489-511 instead of 1154-1173. This keeps DirectWrite. A real fix would draw the symbols from a font that has them (the program's own icon font, or a named symbol font). That has not been measured (see the unverified points).
3. **The other routes, measured the same way:** Qt's GDI font database is −20.4 to −25.8 fresh but only −13.3 to −18.9 after a session (n=2). FreeType is −11.2 to −16.4 fresh and −18.0 to −25.6 after a session. Registering the icon font once instead of twice gave no saving that could be measured (−1.0 MiB mean fresh, inside the noise).

## 1. Cause, with evidence

### 1.1 Qt's font logging (run d1, categories read from the 6.11.2 DLLs)

- The categories, taken from the strings in `C:\Qt\6.11.2\msvc2022_64\bin\Qt6Gui.dll`, are: `qt.qpa.fonts`, `qt.text.font.db`, `qt.text.font.match`, `qt.text.font.colrv1`, `qt.text.drawing`, `qt.text.layout`, `qt.text.layout.table`, `qt.text.hittest` and `qt.text.emojisegmenter`. d1 ran with `QT_LOGGING_RULES=qt.qpa.fonts=true;qt.text.font.db=true;qt.text.font.match=true` (3,859 lines in `d1\home\Gremlin Platforms\logs\qt.log`).
- The font options of the windows platform, from the UTF-16 strings in `plugins\platforms\qwindows.dll`, are: `fontengine=` with `gdi` or `freetype`, `nodirectwrite` and `nocolorfonts`.
- The timeline in d1 was recorded under the debugger, so it is slower than normal.

| Time | What the log shows |
|---|---|
| 14:39:40 | "Creating DirectWrite database". `bootstrap-icons.otf` is added from the file (`app.cpp:140`). |
| 14:39:42 | "Populating font database": 279 family names are registered. This step only lists the names; it does not read the fonts. |
| 14:39:43 | Segoe UI is populated (21 "Adding font" lines, GDI-style names included), then Consolas at 14:39:45 |
| 14:39:45 | "Adding application font ":/BootstrapIcons"": the QML `FontLoader` registers the icon font a second time |
| **14:39:48-50** | **179 "Populate family" lines in alphabetical order, from "8514oem" and "Agency FB" through "Yu Gothic UI".** This is every family, Chinese, Japanese and Korean included (MS Gothic, Yu Gothic, SimSun, MingLiU, Microsoft YaHei, Microsoft JhengHei, Malgun Gothic and more). Then: `QWindowsDirectWriteFontDatabase::fallbacksForFamily "Segoe UI" StyleNormal AnyStyle 2 QList("Tahoma", "Arial", "MS UI Gothic", "SimSun", "Segoe UI Emoji", "Segoe UI Symbol", "8514oem", "8514oem", "Agency FB", ...)`. The list has 657 entries. Script 2 is QChar::Script_Common, the script of symbols and punctuation. |
| 14:39:56 | The control endpoint is up. The first window shows after this, so the pass happens before the first window. |
| tray | No font lines at all |
| tray out | One family is populated, Segoe Fluent Icons (run d4). Qt's Windows plugin needs it for a title-bar glyph, U+E921. |
| session | Opening the Device Mapping Editor asks `fallbacksForFamily "" ... QFont::Helvetica` (run d2 at 14:44:42). The family is empty with a sans-serif hint, which matches the canvas fonts `"...px sans-serif"` in `qml/rig_hotspot.js:179` and `qml/VkbRigFace.qml:282` (inferred, see section 4). By then every family is already populated, so nothing more is loaded. |

### 1.2 Which text sets it off (runs d2-d4, cdb)

In these runs, a breakpoint on `Qt6Gui!QFontEngineMulti::stringToCMap` noted the text being shaped, and a breakpoint on `QFontEngineMulti::ensureFallbackFamiliesQueried` printed it.

| Run | `res` used | Fallback queries | Families populated |
|---|---|---|---|
| d2 | as shipped | U+2715 ✕ first (the What's New banner's close button, `WhatsNewBanner.qml:174`), then U+2726 ✦, U+2713 ✓, "⚠ 59 binding outputs couldn't be found" (`StatusCard.qml:81`), U+2606 ☆, "✓ Connected" (`LibraryListPane.qml:50`), and the canvas query "" at the editor | 179, at start |
| `m-symchk` (log only) | `qml/` symbols replaced, but not ▾ ▸ ▶ or the theme folder | (log only) | 179, at start |
| d3 | as symchk, plus ▾ ▸ ▶ | only U+2713 ✓ from `theme/Gremlin/Menus/ThemedMenuItem.qml:119` (`control.checked ? "\u2713" : ""`), raised when a menu item's `checked` was set. Then the canvas query at the editor. | 179, at start |
| d4 | **every** QML/JS file in `res` (qml, theme, action_plugins): 128 uses replaced by `symfix.py`, and the canvas font named `'Segoe UI'` | **none**, through start, tray, tray out and session | **3**: Segoe UI, Consolas, Segoe Fluent Icons |

The characters Segoe UI lacks were found by reading the `cmap` table of `C:\Windows\Fonts\segoeui.ttf` (`cmap.py`, list in `missing-in-segoeui.txt`):

| Character | Uses (literal + `\u`) |
|---|---|
| ⚠ U+26A0 | 27 |
| ▾ U+25BE | 14 |
| ▸ U+25B8 | 11 |
| ✓ U+2713 | 9 + 1 in the theme |
| ✕ U+2715 | 7 |
| ☆ U+2606 | 5 |
| ★ U+2605 | 2 |
| 🛡 U+1F6E1 | 2 |
| ✗ U+2717 | 2 |
| ▶ U+25B6 | 4 escapes |
| ✦ U+2726, ⓘ U+24D8, ▦ U+25A6, ⌄ U+2304 | 1 each |

Segoe UI has the others in use: … › · → × — ° − ▼ • “ ” and the arrows. Every private-use code the QML uses is in `bootstrap-icons.otf`.

The Rust code also builds text with these symbols, and that text was not reached in these sessions:

- `core/src/output_devices.rs:483`
- `core/src/search_index.rs:87` (`CANT_SEND`)
- `core/src/usages/actions.rs:580`
- `ui/src/module_window/card_rows.rs:209`
- `ui/src/input_viewer_window/claimed.rs:166`
- `ui/src/hidhide_window.rs:262`
- `ui/src/reset_devices.rs:28,549-550`
- `os_win/src/device_reset*.rs`
- `input_tester/src/*`

### 1.3 Who reserves the 4 MiB blocks (run d1, cdb, breakpoints on `ntdll!NtAllocateVirtualMemory`/`Ex` for 4 MiB or more)

The DirectWrite names come from `DWrite.pdb` in the local cache `C:\ProgramData\dbg\sym`. Its GUID matches the installed `dwrite.dll`. No symbol server was used: the path was `srv*C:\ProgramData\dbg\sym` with no address on the internet. The Qt names are the nearest export, because Qt has no .pdb. Our own code is named from `gremlin_app.pdb`.

There were exactly five 4 MiB reservations from DWrite, all `MEM_RESERVE`, read/write. The other ≥4 MiB reservations at start belong to other owners: the V4 script engine (its stacks and 4 MiB heap chunks), pictures, graphics drivers and our profile reader.

| Time | Block | Stack (innermost first) |
|---|---|---|
| 14:39:40.154 | 1 | `VirtualAlloc` ← `DWrite!CacheWriter::CacheWriter` ← `CacheWriter::CreateNewClientCache` ← `ClientSideCacheContext::CreateCacheWriter` ← `IBaseCacheContextImpl::GetCurrentWriteableCache` ← ... ← `Qt6Gui!QWindowsFontDatabaseBase::createDirectWriteFaces` ← `QWindowsDirectWriteFontDatabase::addApplicationFont` ← `QFontDatabasePrivate::addAppFont` (the icon font at `app.cpp:140`; the first face DirectWrite makes creates cache 1) |
| 14:39:48.776, 49.017, 49.128, 49.290 | 2-5 | `VirtualAlloc` ← `CacheWriter::CacheWriter` ← `CreateNewClientCache` ← `ClientSideCacheContext::CreateCacheWriter` ← `IBaseCacheContextImpl::RecreateWriteableCache` (a C++ exception is thrown just before each one: the current cache is full) ← `AddElementInternal` ← `DWriteFactory::AddElement` ← `ElementTaskList::ExecuteTask` ← `IBaseCacheContextImpl::GetElementData` ← `FontFace::FontFace` ← `DWriteFontFace::Create` ← `DWriteFont::CreateFontFace` ← `Qt6Gui!QWindowsDirectWriteFontDatabase::populateFamily+0x77f` ← `QPlatformFontDatabase::fallbacksForFamily+0xfc` ← `QWindowsDirectWriteFontDatabase::fallbacksForFamily+0x487` ← (2 Qt frames named only by distant exports, `QtFontFamily::ensurePopulated+0x96c` and `QFontDatabase::pointSizes+0x669`; their real names are unknown) ← `QFontEngineMulti::ensureFallbackFamiliesQueried` ← `QFontEngineMulti::stringToCMap` ← `QTextEngine::shapeText` ← ... ← `QQuickText::componentComplete` ← `QQuickLabel::componentComplete` ← ... ← `QQmlApplicationEngine::load` ← `gremlin_app!gremlin_app_shim::engine_load` ← `AppProgram::build_app` |

No more DWrite blocks were reserved in the tray or in the session. The extra 4 MiB block seen after a session (`CHECK.md`, 6-7 → 8-9 regions) is a V4 heap chunk: `Qt6Qml ... MemoryManager::allocString` at 14:41:02 and 14:41:21. It is not font data.

This fits what M-PRIV read in the blocks (`PRIVATE-DATA.md` section 1): a header with a running number 1 to 5, OpenType script tags, UTF-16 names from YuGothic and other fonts, and no pointers into program files. These are DirectWrite's cache records of font-face data. DirectWrite also keeps each populated font file open and mapped: handles in the tray are 1154-1173 with the pass and 463-511 without it, and the mapped Chinese and Japanese files M-PRIV saw belong to the same 179 families. Mapped files are shared, not private.

### 1.4 Nothing in our code asks for every family

Neither the QML nor `ui_shim` calls `QFontDatabase::families()` or `Qt.fontFamilies()` (searched with grep). The application font is already set (`app.cpp:137-139`: `QFont("Segoe UI")`, pixel size). The populate pass comes only from Qt's fallback query.

## 2. Candidates, measured in the tray

The rounds ran 14:42-15:10 with two copies at a time on DISPLAY5. Each round had one default copy and one copy of each variant: round 1 was def-1 with ft-1, ico-1 and sym3-1; rounds 2 and 3 the same. The GDI copies ran last (15:07-15:10), after the last default, so their pairing is looser. Source: `M-FONTLOG\m-*\rows.jsonl` and `agg.txt`. Private Data is from VMMap after the after-session row; that snapshot is taken last because VMMap adds memory to the copy.

| Variant | How | Fresh tray private | After session | Shown (30 s) | Shown after session | Private Data after session | Handles in tray | n |
|---|---|---|---|---|---|---|---|---|
| **Default** (DirectWrite) | nothing | 107.9, 103.7, 103.8 (mean 105.1) | 148.5, 147.0, 149.1 (148.2) | 340.1-347.2 | 380.6-387.6 | 32.5-34.8 (8 four-MiB regions, 24.9-27.2) | 1154-1173 | 3 |
| **Symbols Segoe UI has** (DirectWrite kept; stand-in) | `res-sym3`: `symfix.py` + canvas font named | 90.5, 90.8, 90.5 (90.6) | 129.7, 129.6, 132.6 (130.6) | 322.1-327.4 | 369.0-370.4 | 17.6-19.2 (4 regions, 10.0-11.5) | 489-511 | 3 |
| FreeType font database | `QT_QPA_PLATFORM=windows:fontengine=freetype` | 92.5, 91.5, 91.6 (91.9) | 123.5, 128.0, 129.0 (126.8) | 327.8-331.3 | 371.2-383.9 | 15.7 (3 regions, 8.1) | 463-484 | 3 |
| GDI font database | `QT_QPA_PLATFORM=windows:fontengine=gdi` | 83.3, 82.1 (82.7) | 130.2, 133.7 (132.0) | 322.6-323.6 | 362.3-364.2 | 17.1 (4 regions, 9.5) | 476-497 | 2 (fresh also n=6 in `PRIVATE-DATA.md`/`CHECK.md`: 82.2-86.2) |
| Icon font registered once | `res-ico`: the QML `FontLoader` given no source (`Main.qml:753`, `ScriptManager.qml:174`); `app.cpp:140` still registers the font | 105.5, 101.5, 105.2 (104.1) | 147.6, 152.5, 145.8 (148.7) | 337.9-338.3 | 378.7-384.3 | 34.6-34.8 | 1151-1152 | 3 |
| (check) only the `qml/` symbols replaced | `res-sym`, with font logging on | 108.1 | 151.0 | 342.1 | 387.3 | 34.8 | 1173 | 1 (the pass still ran) |

The private working set in the tray was 13.9-16.8 MiB in every variant. All of these savings are committed memory, not RAM.

Savings against the default:

| Variant | Fresh tray | Per round | After session | Per round | Shown |
|---|---|---|---|---|---|
| Symbols Segoe UI has | **−12.9 to −17.4** (mean −14.5) | 17.4, 12.9, 13.3 | **−14.4 to −19.5** (mean −17.6) | 18.8, 17.4, 16.5 | about −17 (−12.7 to −25.1 range to range), −15 after a session |
| FreeType | −11.2 to −16.4 (mean −13.2) | 15.4, 12.2, 12.2 | −18.0 to −25.6 (mean −21.4) | 25.0, 19.0, 20.1 | −13 |
| GDI | −20.4 to −25.8 (mean −22.4) | - | −13.3 to −18.9 (mean −16.2) | - | −20 |
| Icon font once | −1.0 mean | 2.4, 2.2, −1.4; ranges overlap | +0.5 mean | 0.9, −5.5, 3.3 | about −5 (the default's 347.2 run pulls this up) |

The icon font's second registration therefore saves nothing that can be told apart from the noise (about ±2 MiB). The 2.00 MiB `FontLoader` buffer in `HEAP.md` is not visible here (unverified why).

Not measured, and why:

- `nocolorfonts` only changes how colour glyphs are drawn; the fallback query and the populate pass are the same.
- `nodirectwrite` turns off DirectWrite for drawing as well as for the database, so it is broader than `fontengine=gdi`, not narrower. That reading of the option is from what it is called; Qt source not read.
- Font substitutions (`QFont::insertSubstitution`), application fallback families, and a family list on the font: none of these can be set without a code change. By the call chain above, the fallback query for a missing glyph still adds Qt's own list, and the populate pass comes from that list (inferred; Qt source not read).
- The program already sets an application font, so "an explicit application font" is already in place and does not stop the pass.

## 3. Ranking

| Rank | Fix | Tray saving | What the user sees | Risk |
|---|---|---|---|---|
| 1 | **Use only characters Segoe UI has in the program's own text.** Draw the 14 symbols from the icon font the program already loads, or name a symbol font on those labels. The icon font is the full Bootstrap Icons set (2,050 glyphs), which has check, x, exclamation-triangle, star and star-fill, shield, info-circle, caret-down and caret-right, grid and chevron-down icons. The exact code points were not looked up. Name the canvas font. Change the Rust strings too (section 1.2). Add a guard test that reads Segoe UI's character map and fails on a QML, JS or Rust UI string it can't draw. | −12.9 to −17.4 fresh, −14.4 to −19.5 after a session, about −17 shown (stand-in, n=3) | DirectWrite and its text drawing stay. The symbols change shape: icon-font glyphs instead of whatever fallback font draws them today (which font that is was not checked). Fallback for missing characters still works for the user's own text. | Low for drawing. The saving is only for the usual case: any text with a character Segoe UI lacks (a device or profile name in Chinese or Japanese, an emoji, a plugin's text) runs the same pass once and brings the 15-19 MiB back for the rest of the process. Effort: the 128 uses in QML and JS plus about 10 Rust places, and the guard test; no timing data yet. |
| 2 | **Qt's GDI font database** (`fontengine=gdi` set by the program at start) | −20.4 to −25.8 fresh (n=2; n=6 earlier), but only −13.3 to −18.9 after a session (n=2, about the same as rank 1) | The font list, matching and fallback come from GDI. How text looks was not compared here. | Medium: affects every window's text. It covers user text too, because the pass does not happen at all. |
| 3 | FreeType font database (`fontengine=freetype`) | −11.2 to −16.4 fresh, −18.0 to −25.6 after a session | Text is drawn by FreeType instead of Windows: different smoothing and hinting (not compared) | Medium to high for look. Not recommended over rank 2: less saved fresh, and a larger change in look. |
| 4 | Register the icon font once (drop the QML `FontLoader` or the `app.cpp:140` call) | none measurable (−1.0 mean fresh, +0.5 after a session) | nothing | Low. Worth doing only to remove the duplicate, not for memory. |

Ranks 1 and 2 can be combined, but GDI alone already avoids the pass. Rank 1 is the narrower fix the question asked for: it keeps DirectWrite and drops most of the font block in the usual case.

## 4. Unverified points

- **Qt source not read.** The claim that `QPlatformFontDatabase::fallbacksForFamily` populates every family is inferred from three things: the call chain (the export names fit, and the offsets are small), the 179 alphabetical "Populate family" lines in one second, and the 657-entry list. The real names of the two Qt frames between `ensureFallbackFamiliesQueried` and `QWindowsDirectWriteFontDatabase::fallbacksForFamily` are unknown.
- **The real fix was not measured.** Only an ASCII stand-in was. Icon-font glyphs should cost about the same (the font is already loaded, and no new family is needed). A named symbol font such as Segoe UI Symbol would populate one more family; probably small, not measured.
- **Whether the canvas `sans-serif` font alone would run the pass.** In d2 and d3 its query came after the pass had already run. d4, with the canvas fonts named, showed no query.
- **The Rust-built strings with ⚠ and ✓ were not reached.** They would set the pass off when shown, for example a module window whose binding outputs can't be found.
- **Which fallback font draws each symbol today.** Qt's list starts with Tahoma, Arial, MS UI Gothic, SimSun, Segoe UI Emoji and Segoe UI Symbol. Not checked, so the change in look for rank 1 is not described.
- **GDI after a session.** Only n=2, run after the last default copy. Why GDI's fresh-tray lead (about 8 MiB over rank 1) is gone after a session was not studied.
- Time under cdb is slower than normal. The order of events in the logs holds; the absolute times do not.

## Incidents

- **A window briefly on DISPLAY1 in every copy.** At start, every measuring copy (15 runs) showed one `Qt6112QWindowIcon` window at (-11, -585, 1761, 596), which is partly on DISPLAY1, before the program set its own place. The screen guard (10 ms poll) moved it once per copy (`guard_moves` 1, `guard_log` in `rows.jsonl`). The M-PRIV and M-CHECK runs show the same line. The 4 cdb copies used the same guard; their moves were not recorded. No other window touched DISPLAY1.
- **Run d1 stopped early.** It ended at the session's first window close, with "No window called 'Device Map Options'": closing the editor also closes its side windows. The copy was stopped through `program.exit`. The script was fixed (a failed close is now ignored) and d2-d4 ran in full.
- **Two of my queue loops were stopped by their own pids** (bash 32948 and 33496) so the partial-fix runs would not continue. Each loop's running copy finished normally. Nothing else was stopped.

## Files

Raw data and scripts are in `E:\RustBuild\mem\measure\M-FONTLOG\` (not in git):

- Measuring runs `m-def-1..3`, `m-ft-1..3`, `m-ico-1..3`, `m-sym3-1..3`, `m-gdi-1..2` and `m-symchk`. Each has `rows.jsonl` and `tray_session.mmp`, and `mN.out` holds the console output.
- Debugger runs `d1`-`d4`. Each has `cdb.log`, `marks.json` and `home\Gremlin Platforms\logs\qt.log`.
- Resource copies `res-ico`, `res-sym`, `res-sym2` and `res-sym3`.
- Scripts:
  - `meas.py`: one measuring run, adapted from M-CHECK's `check.py`.
  - `dbgrun.py`: a copy under cdb with font logging.
  - `cdb2.txt`: the fallback-query breakpoints.
  - `queue.sh`: two queues of runs, waiting while free RAM is under 8 GB.
  - `agg.py`: the tables (uses M-PRIV's `privdata.py`).
  - `stacks.py`: summarises the cdb allocation stacks.
  - `symfix.py`: the stand-in replacement.
  - `cmap.py`: Segoe UI's character map against the QML.
  - `qtstrs.py` and `wstrs.py`: DLL strings.
- Real-data fingerprints: `fp-before.txt` and `fp-after.txt`.
