# Memory-cut pictures (2026-12-22)

Approved by the user 2026-12-22 ~19:10 ("approve the GDI picture, on by default"): options-interface-gdi-text.png, label and description as drawn, the switch on by default; binding for the build and the picture compare.

One picture per window, for the user's OK. Made from the real Options > Interface picture in `claude/plans/2026-12-22-build-now-pictures/` (1059x816): same font, size, colours and spacing, text drawn with the same method; everything above the new row and the sidebar is unchanged, the rows below move down by one row.

- `options-interface-gdi-text.png`: new switch row under "Draw with the processor (software)", ON. Label "Draw text with Windows GDI (uses less memory)"; description "Saves memory in the tray. Text looks the same in most windows. Takes effect after a restart." Proposal for the GDI text choice (audit `claude/audits/2026-12-22-memory/tray/README.md` section 7). Waiting for the user's OK.

## Icon font in place of the 14 symbols Segoe UI lacks (PIC-SYM, 2026-12-22 19:02-19:17)

For the question "draw ⚠ ✓ ✕ ✗ ★ ☆ ✦ ⓘ ▦ ⌄ ▾ ▸ ▶ 🛡 from the program's own icon font (`res/gfx/bootstrap-icons.otf`) so Qt never loads the fallback fonts" (cause and saving: `claude/audits/2026-12-22-memory/tray/FONTS-CAUSE.md`). Left side of every pair: real screenshot of dev 2.0.7 (`E:\RustBuild\act-stage2-deploy\app`), test copies through `tools/memory_parts.py` / `tools/test_copy.py` on DISPLAY5, homes under `E:\RustBuild\mem\answers\PIC-SYM\run1-3\` with the 2026-12-22 data backup (the What's New banner shown by setting the copy's last-run version to 2.0.6). Right side: the same screenshot with each symbol erased and the Bootstrap Icons glyph drawn at the same centre, about the same ink area, in the colour the label's code asks for. Proposal only; nothing approved.

- `symbols-today-vs-icon-font.png`: one row per symbol: today's look (crop from the screenshots, or drawn with the fallback font where the symbol was not on screen), the icon-font glyph, the icon's name and code point, and where it is used (counts of code lines, comments left out: 65 program text, 29 Help text, 3 Elite Dangerous plugin, 21 Rust).
- `before-after-main-window-home.png`: What's New banner ✦ and ✕, device-card ⚠ lines.
- `before-after-device-bindings.png`: ▾ ▸ carets, ⚠ in the tree and in the action chips.
- `before-after-trace-tab.png`: Live Log Reader, Trace tab with the Points menu open: ✓ menu ticks, ✓ tick boxes, ▸ ▾.
- `before-after-device-library.png`: ✓ in the three filter chips.

Today's font per symbol is the first family in Qt's fallback list that has it (read from each font's cmap, checked by eye against the crops): MS UI Gothic for ▾ ▸ ✓ ✕ ☆ ★ ✗ ▶ ✦ ⓘ ▦, Segoe UI Emoji (colour) for ⚠ and 🛡, Segoe UI Symbol for ⌄. Scripts and raw shots: `E:\RustBuild\mem\answers\PIC-SYM\` (`shoot*.py`, `glyphs.py`, `edit.py`, `counts.py`, `make_pictures.py`; not in git).

The five symbol pictures (symbols-today-vs-icon-font.png, before-after-*.png; PIC-SYM) were shown to the user 2026-12-22 ~19:15; the user: "4, not now, document it incase we decide to later" (to-do 238). Kept for that later decision.

## Build's look approved (2026-12-23, to-do 239, D-PICTURES-KEEP-BUILD)

The user, 2026-12-23 about 00:45-00:50: "Keep the build. I like the images." and "Ok images of the program is approved." The build's look is now the reference: `options-interface-gdi-text.png` is the real screenshot of the build (1059x816, NT-PICS, test copy of the deployed dev build; the two Display rows 2 to 3 px lower and 12 px descriptions). The drawn picture is kept as `history/options-interface-gdi-text.png`. The symbol pictures (PIC-SYM) are unchanged.
