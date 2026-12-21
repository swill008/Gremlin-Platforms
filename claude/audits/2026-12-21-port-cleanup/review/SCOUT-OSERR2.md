# SCOUT-OSERR2: six OS-error callers traced to the screen (22 a), 2026-12-21

Read-only trace on pyerr-f. Paths under native/crates.

| # | Place | Shown? | Where it shows | Today's text (example) |
|---|---|---|---|---|
| 5 | app editor_install.rs:103 (from core module_folders.rs:139-141) | yes | Play Sound editor red label (PlaySoundAction.qml:119) | `The device's folder couldn't be made: [WinError 5] ...: 'C:\\...': Access is denied. (os error 5). Nothing was changed.` (doubled, finding A) |
| 6 | core library/history_search.rs:58, 63, 109 via history/restore.rs:174 | yes | History window message line (DialogHistory.qml:872) | `Race Stick.json couldn't be put back. [Errno 13] Permission denied: '...'` |
| 7 | core search_index/library_rows.rs:93 | log only | — | `Search: configuration X: It couldn't be read ([Errno 13] ...)` |
| 8 | app library_store/gmap.rs:205 | yes, keep-damaged path only | Device Library message line (WindowDeviceLibrary.qml:1235) | `Race Stick couldn't be read (Permission denied).` |
| 9 | core library/move_to.rs:235 | yes | Device Library Settings > Move... message line | `[WinError 5] Access is denied: 'D:\\Locked\\Library'` |
| 10 | app profile_host.rs:116 failed_file (:770, :782) | yes | toast, save-result dialog, status bar | `The profile was saved to my.xml, but this was not written: the Logical Device's file (module.json): <reason>. ...` |
| 11 | core module_pictures.rs:1127, 1161, 1166 | raw text log only | screen shows plain_save_failure (core stores.rs:1071) | log: `... The images couldn't be saved. [WinError 5] ...` |

Findings: (A) `GremlinError::Io` displays "{context}: {source}" (core error.rs:176) and the context already holds the Python text,
so `{e}` doubles it (editor_install.rs:103; also core logical_store.rs:149 and app search_health.rs:340 feeding item 10).
(B) item 10's `strerror` is never filled in production. (C) the History Library restore bypasses history_host.rs:675 `couldnt()`.
(D) gmap.rs:205 shows strerror only; the folder name leads the sentence.

Follow-up: OSERR-CALLERS-B (items 5, 6, 8, 9, 10; 7 and 11 stay log-only).
