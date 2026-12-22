# Repair of the user's data folder after the test-copy incident (2026-12-22, 04:01-04:06)

What happened: VERIFY.md section 0 (test copies made from a copied `configuration.json` used the real
`C:\Users\Stacie\Gremlin Platforms` folders between about 03:11 and 03:50).

User's answers (04:00, "approve as recommended"): 1a targeted repair after a clean close, 2a keep last night's
logs beside today's, 3a Screen Saver Mode stays as it is (the user's running copy also had it off in memory).

Done by the lead:
1. Copy of the whole data folder as it was, before any repair: `E:\RustBuild\backup-2026-12-22-incident` (101 files;
   voices, _Old, backup, updates and export left out).
2. The user's copy closed with `gremlin-ctl program exit save` (nothing unsaved, no Run).
3. `device library\library.json`: the three fake test-stick entries `7E5700010001...0001`, `...0002`, `...0003` removed
   from `seen`. The file now equals the 2026-12-21 21:15 backup except one date the user's own copy wrote at its
   21:19 start. Written in the original layout (two-space indent, ASCII escapes).
4. `plugins\plugins-state.json`: Elite Dangerous back on; the file is byte-identical to the backup.
5. Logs: the backup's `logs.txt`, `system.log`, `system.log.1` and `qt.log` copied into the real `logs` folder as
   `logs-before-2026-12-22.txt`, `system-before-2026-12-22.log`, `system-before-2026-12-22.log.1` and
   `qt-before-2026-12-22.log` (no `qt.log.1` in the backup). The Live Log lines from 21:19 to 03:11 are lost.
6. The program started through Explorer (pid 21664): 2.0.7, nothing unsaved, health 0, Elite plugin on, no test
   sticks in `library.list`.

Prevention: `tools/memory_parts.py` `prepare_home` now repoints every mention of the real data folder in the
copied text files to the test home and refuses if any remains; after start it checks `program.paths` and stops
the copy if any folder lies outside its home, the program files or the resource folder. Memory note
`test-copy-data-paths`.
