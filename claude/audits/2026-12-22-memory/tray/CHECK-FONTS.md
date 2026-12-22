# CHECK-FONT: independent check of FONTS-CAUSE.md (M-FONTLOG) (2026-12-22, 15:14 to 15:37)

Checked by CHECK-FONT against `FONTS-CAUSE.md` in this folder. I tried to refute its headline claims with my own test copies, and I re-checked its cause and its allocation-stack proof against its raw files.

## Method

- **Program and copies.** Test copies of dev 2.0.7 (`E:\RustBuild\act-stage2-deploy\app\gremlin_app.exe`, not changed), started through `tools/memory_parts.py` `Run`, which uses `test_copy.build_command` and `--test-home`.
- **Homes and data.** Each copy had its own home under `E:\RustBuild\mem\measure\CHECK-FONT\<run>\home`, with data copied from `E:\RustBuild\backup-2026-12-22-devinstall`. `program.paths` was checked before any step (`Run.start`), and every `user_folder` was inside its own home.
- **Real data.** Every run was inside `test_copy.RealDataGuard`, and none raised. The real-data fingerprint was `87761e2306f5...abf0a6b` both before and after (`fp-before.txt` and `fp-after.txt`).
- **Load and screens.** At most 2 copies ran at once, and free RAM was 36-39 GB. Every window was on DISPLAY5 (see Incidents).
- **Stopping.** Every copy was stopped through `program.exit` (`Run.stop`), and none had to be killed. Afterwards no `gremlin_app.exe` was left running.
- **Measuring script.** `meas.py` is M-FONTLOG's script, copied with only my folder and variant names changed. It does the same steps: 30 s shown, 60 s in the tray (fresh), tray out, then the Device Library and the Device Mapping Editor are each opened for 5 s and closed, then 60 s in the tray (after a session). VMMap is taken last.
- **My own stand-in.** I wrote it independently. `glyphs.py` checks every non-ASCII character in the `.qml` and `.js` files of `res` against Segoe UI. It uses GDI `GetGlyphIndicesW` with `GGI_MARK_NONEXISTING_GLYPHS` for characters up to U+FFFF, and my own cmap format-12 reader for characters above that. It does not use M-FONTLOG's `cmap.py`. `fixsym.py` then replaces the missing characters with `?` in `res-chk` and names the two canvas fonts `'Segoe UI'`.
- **Order of runs.** Two queues ran side by side, each pair started about 9 s apart. In rounds 1-3 each pair was one default copy and one stand-in copy, so those pairs are fair. Rounds 4-5 were GDI with FreeType, run after the last default, so their pairing is looser.
- **Font-logging runs.** Three copies ran with `qt.qpa.fonts` on: `l-def`, `l-chk`, and `l-cv`, which has the symbols replaced but the canvas fonts left as `sans-serif`. Each did start, 15 s in the tray, tray out, and the Device Mapping Editor. These runs were not used for any memory figure.
- **No debugger run of my own.** For the stack proof I resolved M-FONTLOG's raw `d1\cdb.log` offsets offline. I opened the installed `DWrite.dll` with `cdb -z`, with the symbol path set to the single cached folder `C:\ProgramData\dbg\sym\DWrite.pdb\5F94F5E8...61` (dated 2026-11-27, no server). The output is in `dwrite-ln.txt`.

Units: committed private bytes (PrivateUsage) in MiB. "Paired" means the two copies of one round, which ran at the same time.

## Verdicts

| Claim | Verdict | My figures | Its figures |
|---|---|---|---|
| **1. Cause: the first missing glyph makes Qt populate every family.** 179 families are populated at start, in about one second, for a Common-script fallback query with a 657-entry list | **CONFIRMED** | `l-def`: 179 "Populate family" lines (Segoe UI, Consolas, then "Agency FB" ... "Yu Gothic UI"). The first query is `fallbacksForFamily "Segoe UI" ... AnyStyle 2`, and its list has 657 entries. All of it happened at 15:16:49-50, in the same seconds as "Creating DirectWrite database" | 179 families, 657 entries, at start |
| **2. The text's missing characters.** 14 symbols Segoe UI lacks, 128 uses | **CONFIRMED** | My GDI check found the same 14 characters, plus U+FE0E (a variation selector, not a drawn character; left in, and the pass still did not run). My replacement changed 128 uses in 46 files, the same 46 files that differ in its `res-sym3` | 14 symbols, 128 uses |
| **3. The stand-in stops the pass.** Only 3 families populated and no fallback query, through start, tray, tray out and the editor | **CONFIRMED** | `l-chk` (my own `res-chk`): 3 families (Segoe UI, Consolas, Segoe Fluent Icons) and 0 fallback queries | d4: 3 families, no query |
| **4. Who holds the blocks: DirectWrite's in-process client-side font cache, four or five 4 MiB blocks.** Block 1 comes from the icon font's `addApplicationFont`, blocks 2-5 from `populateFamily` during the pass | **CONFIRMED** (re-check of its raw log; not a new debugger run) | `d1\cdb.log` has exactly five 4 MiB `MEM_RESERVE` (type 0x2000) reservations with DWrite frames: 14:39:40.154 (through `addApplicationFont`), then 48.776, 49.017, 49.128 and 49.290 (through `populateFamily+0x77f` ← `QPlatformFontDatabase::fallbacksForFamily`). I resolved the offsets against the cached `DWrite.pdb`, which cdb loaded as matching "pdb symbols". Innermost first: `CacheWriter::CacheWriter` ← `CreateNewClientCache` ← `ClientSideCacheContext::CreateCacheWriter` ← `IBaseCacheContextImpl::GetCurrentWriteableCache` for block 1, and `RecreateWriteableCache`, reached from a catch handler in `AddElementInternal`, for blocks 2-5. Further up: `AddElementInternal` ← `DWriteFactory::AddElement` ← `ElementTaskList::ExecuteTask` ← `GetElementData` ← `FontFace::FontFace` ← `DWriteFontFace::Create` ← `DWriteFont::CreateFontFace`. In my VMMap after a session, the default has 8 four-MiB Private Data regions holding 25.1-26.9 MiB, and the stand-in has 4 holding 10.0-10.3. That is 4 fewer, which matches blocks 2-5 | Five 4 MiB blocks, the same chain; 8 against 4 regions |
| **5. The extra 4 MiB block after a session is a V4 heap chunk, not fonts.** No DWrite block is made in the tray or the session | **PARTLY** | d1 has two 4 MiB reserves from `Qt6Qml ... MemoryManager::allocString` at 14:41:02 and 14:41:21, and no DWrite reserve after start. But d1 stopped at the first close in the editor, and d2-d4 had no allocation breakpoints. So the rest of the session and the second tray were never watched. I did not take a fresh-tray VMMap, so I could not check the 6-7 → 8-9 region count | as stated |
| **6. The canvas `px sans-serif` fonts ask for fallbacks for an empty family; "whether it would run the pass by itself is inferred, not proven"** | **CONFIRMED, and now proven: it does run the pass by itself** | `l-cv` (all 128 symbols replaced, canvas fonts left as `sans-serif`): through start and the tray only 3 families were populated. Opening the Device Mapping Editor at 15:34:01 then gave one query, `fallbacksForFamily "" ... QFont::Helvetica 2` with 657 entries, and **176 more families were populated in the same second**. Naming the canvas fonts is therefore required for the rank 1 fix, not optional | inferred, not proven |
| **7. Headline: fresh tray 12.9-17.4 MiB less with the stand-in (DirectWrite kept), n=3** | **PARTLY**: the saving is reproduced, a little larger than stated | Default 104.9, 106.6, 109.2 (mean 106.9). Stand-in 89.3, 88.0, 90.7 (mean 89.3). Paired savings 15.6, 18.6, 18.5 (mean 17.6). Range to range, 14.2 to 21.2. Two of the three pairs are above its top value of 17.4 | Default 103.7-107.9 (105.1), stand-in 90.5-90.8; paired 17.4, 12.9, 13.3 (mean 14.5) |
| **8. Headline: after a session 14.4-19.5 MiB less, n=3** | **PARTLY**: the mean is reproduced, the range is not | Default 153.4, 146.6, 149.2 (mean 149.8). Stand-in 130.8, 136.8, 130.7 (mean 132.8). Paired savings 22.6, 9.8, 18.5 (mean 17.0). One pair is inside the stated range, one is above it and one is below it. The after-session figure is noisy (the heap), so the true range is wider than 14.4-19.5 | Default 147.0-149.1 (148.2), stand-in 129.6-132.6; paired 18.8, 17.4, 16.5 (mean 17.6) |
| **9. Shown: about 17 MiB less at 30 s, about 15 less after a session** | **PARTLY** | At 30 s: default 336.8-340.0, stand-in 321.7-329.3, paired 14.6, 15.7, 10.7 (mean 13.7). Shown after a session: default 383.9-387.6, stand-in 365.5-367.8, paired 17.5, 22.1, 16.1 (mean 18.6). Both savings are real, but the sizes are swapped against its figures | At 30 s about 17 (default 340.1-347.2, stand-in 322.1-327.4); after a session about 15 |
| **10. Private Data after a session 17.6-19.2 against 32.5-34.8; handles 489-511 against 1154-1173; private working set in the tray 14-17 for every variant** | **CONFIRMED** | Private Data: stand-in 17.6-17.9, default 32.8-34.6. Handles in the tray: stand-in 490-497, default 1151-1155. Private working set in the tray: 13.9-16.5 in every variant | as stated |
| **11. FreeType (`fontengine=freetype`): fresh 11.2-16.4 less, after a session 18.0-25.6 less** | **CONFIRMED** (n=2, unpaired) | Fresh 94.4 and 91.7: 10.5-17.5 less range to range (mean 13.9). After a session 128.5 and 125.1: 18.1-28.3 less (mean 23.0). Private Data 15.7 in both, with 3 four-MiB regions | Fresh 91.5-92.5 (mean 13.2 less); after a session 123.5-129.0 (mean 21.4 less); Private Data 15.7 |
| **12. GDI (`fontengine=gdi`): fresh 20.4-25.8 less** | **CONFIRMED for the mean** (n=2, unpaired; my range is wider) | 86.7 and 82.2: 18.2-27.0 less range to range (mean 22.5) | 82.1-83.3 (mean 22.4 less) |
| **13. GDI after a session only 13.3-18.9 less, "about the same as the symbol fix", "no gain over 1 after a session"** | **NOT REPRODUCED** | GDI after a session: 127.2 and 126.9, which is 19.4-26.5 less (mean 22.8). That is 3.5-9.9 MiB below my stand-in copies (130.7-136.8). On my figures, GDI saves more than the stand-in after a session as well as fresh. Both are n=2, run after the last default, so this is weak; it does not support "no gain over 1" | 130.2-133.7 (mean 16.2 less), n=2 |
| **14. Registering the icon font once gives no measurable saving** | **NOT REPRODUCED**: not re-measured | Not run (time), so no figure of mine | Fresh 1.0 less on the mean, after a session 0.5 more |
| **15. The first symbol met is ✕ (`WhatsNewBanner.qml:174`), and a partial fix is set off by the theme's `ThemedMenuItem.qml:119` "\u2713"** | **CONFIRMED** (re-check of its raw log, and the source lines) | In `d2\cdb.log` the first `FALLBACKQ` hit has the bytes `15 27`, which is U+2715. In `d3`, both hits are `13 27`, which is U+2713. `d4` has none. The source lines say `text: "✕"` and `control.checked ? "\u2713" : ""` | as stated |

## What this changes in FONTS-CAUSE.md

- **The cause, the stand-in saving and who holds the blocks stand.** The fresh-tray saving is if anything a little larger, 15.6-18.6 paired against 12.9-17.4. After a session the mean agrees (17.0 against 17.6), but the spread is wider (9.8-22.6), so a range of 14.4-19.5 MiB is too tight.
- **Unverified point 3 is now answered.** The canvas fonts named only `sans-serif` (`qml/rig_hotspot.js:179`, `qml/VkbRigFace.qml:282`) run the whole 179-family pass by themselves when the Device Mapping Editor opens, even with every symbol replaced. A rank 1 fix that leaves them as they are would keep the fresh-tray saving and lose it at the first editor open.
- **The GDI comparison after a session is not settled.** M-FONTLOG had GDI no better than rank 1 after a session; I had GDI 3.5-9.9 MiB better. Both are n=2 with looser pairing. Settling it needs GDI copies paired with stand-in copies.
- **Not re-checked:**
  - The icon-font-once row.
  - The real fix (icon-font glyphs; M-FONTLOG did not measure it either).
  - Which fallback font draws each symbol today.
  - The Rust-built strings.
  - The fresh-tray four-MiB region count.

## Incidents

- **A window briefly on DISPLAY1 in every copy.** Every one of my 10 measuring copies showed one `Qt6112QWindowIcon` window at (-11, -585, 1761, 596) on DISPLAY1 at start, before the program placed its own window. The screen guard (10 ms poll) moved it once in each copy (`guard_moves` 1, `guard_log` in each `rows.jsonl`). This is the same line M-FONTLOG, M-PRIV and M-CHECK report. The 3 font-logging copies ran with the same guard, but their moves were not recorded (`logrun.py` writes no rows). No other window touched DISPLAY1.
- **Side windows already gone.** "No window called 'Device Map Options' / 'Keyboard Shortcuts' / 'Print & Export'" was printed in every session: closing the editor had already closed its side windows. This is harmless, and the script carries on.
- **Nothing else.** No process was stopped other than my own copies, each by `program.exit`. Nothing was changed outside `E:\RustBuild\mem\measure\CHECK-FONT\` apart from this file. Nothing was committed.

## Files

Everything is in `E:\RustBuild\mem\measure\CHECK-FONT\` (not in git):

- Measuring runs `m-def-1..3`, `m-chk-1..3`, `m-gdi-1..2` and `m-ft-1..2`. Each has `rows.jsonl`, `calls.json` and `tray_session.mmp`, and `<run>.out` holds the console output.
- Font-logging runs `l-def`, `l-chk` and `l-cv`. Each has `summary.json` and `home\Gremlin Platforms\logs\qt.log`.
- Resource copies `res-chk` and `res-cv`.
- Scripts: `glyphs.py`, `fixsym.py`, `meas.py`, `logrun.py`, `queue.sh` and `agg.py`.
- Outputs: `agg.txt`, `glyphs-deploy.txt` and `dwrite-ln.txt`.
- Fingerprints: `fp-before.txt` and `fp-after.txt`.
