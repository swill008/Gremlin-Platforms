# Export Device hang (2026-12-13)

Behaviour walk C FAIL 1. Cause: same-thread re-lock of the open profile (ProfileHost::with_open -> PackExport::plan_pack -> LibraryStore::match_known_device -> ProgramOutside::profile_devices -> ProfileHost::with_open). Fixed by F-EXPORTHANG (fu21-fexporthang 7f75401f7): one `lend` keeps the lent profile's device list per thread.

- `fexporthang_stacks.txt`: every thread's stack of the hung batch 8 program.
- `fexporthang_stacks.py`: reads all thread stacks of a running process with Windows dbghelp and the .pdb files (no debugger needed); reusable for later hangs.
