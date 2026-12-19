# Code study P-SHARE: what the plugins can share, store, write and undo (2026-12-19)

Read only, code at E:\RustBuild\wt\plugins-code. Paths are under that folder. "not checked" = not looked at.

## 1. The Device Library's new parts

All QML pages get the Library's backend as `required property var lib` (the context object `deviceLibrary`, `qml/WindowDeviceLibrary.qml:37`) and are created by name in the host (`WindowDeviceLibrary.qml:1426-1433`). Only `LibraryCard`, `LibraryWarnings`, `StatePill`, `LibraryButtons` and `HintsTooltip` import nothing but `Gremlin.Style` (and `Gremlin.Menus` for buttons).

| Part | Tied to the Library by | Verdict |
|---|---|---|
| `StatePill.qml` (34 lines) | nothing (`text`, `tone`) | reusable as it is |
| `LibraryWarnings.qml` (47) | nothing (`title`, `lines`); the amber "Before you ..." box | reusable as it is |
| `LibraryCard.qml` (150): CardHeading, CardFrame, CardRow | nothing (`rows`, `title`) | reusable as it is; named inner components, used from `LibraryCompare.qml:230,240` |
| `LibraryButtons.qml` (142): one row, main/plain/danger, rest under More | nothing but items `{id,text,kind,enabled,tip}` | reusable as it is. The host builds it from `page.mainText/mainEnabled` (`WindowDeviceLibrary.qml:1440-1448`); a plugin host must copy that wiring |
| `LibraryCompare.qml` (322) | `lib.configurationsOf(deviceKey)`, `lib.compare(left,right)` with a `ticket`, the `lib.result` signal with `op:"compare"` (`:47-110`); `details.kind/key/active/deviceKey` | the display half (rows list, "Only what's different", pills, section heading with count, `:111-322`) is reusable once the data source is a property. Take out: the `lib` calls and the `details` handling (`:20-110`). Wide rewrite is small, but it is a copy, not a reuse |
| `LibraryBefore.qml` (193) | takes a `plan` (answer of `planCopy/planActive`) with outputs, modes, programs, "Link…", "Send them to", Create (`:1-30`, objectNames `:101-184`) | write new for plugins (the box's content is the Library's plan shape); keep its look through `LibraryWarnings` |
| `LibraryPageImport.qml` (234) | `lib.ownSticks`, `lib.lookAtFile`, `lib.importConfiguration`, `lib.partList` (`:50-67`) | write new; use only as the layout example. Its page contract (`title, crumb, mainText, mainDanger, mainEnabled, dirty, done()`, `:11-24`) is a good one to copy |
| `LibraryPageActive.qml` (167) | `lib.planActive`, `lib.makeActive`, `lib.revision`, `backend.gremlinActive` (`:17-64`) | write new; same page contract; shows "refused while the profile runs" (`:35-37`) which every plugin Make Active needs |
| Page host in `WindowDeviceLibrary.qml` (1531 lines) | `_lib.pageKey`, `_pages[...]` (`:133-155`), back link, crumb, title, buttons, `MessageLine`, `UndoBar` (`:1395-1510`) | write new / copy the 100-line frame, not the file |
| `core/src/library_contents/compare.rs` (539) | `Contents` (Library pack contents) and `DiffRow {name,left,right,change}`, `Section`, `Counts`, `Diff::json` (`:15-76`, `compare(left,right)` `:123`) | the **output shape** (`sections[{title,rows[{name,left,right,change}]}]`, change = changed/added/removed/same) is exactly what Compare needs and is reusable as a JSON contract; the **code** reads `Contents` of a stick, so write a new `compare` for commands/keybinds producing the same `Diff` |

A plugin window must only get a limited set of pieces: the safe set is the five import-free ones plus the compare rows; none of them touch `lib`. Everything with `lib.` must stay out of the plugin's engine. How the plugin engine is limited is not checked (no plugin loader exists yet in the code; `qml/` imports are plain `import Gremlin.*`).

## 2. Storing imported keybinds

- Library folder: `LibraryRoot` (one shared, movable path, `native/crates/core/src/library.rs:213-250`); all writes go through `LibraryFs::write` = unique temp file `<name>.<pid>-<n>.tmp` then `rename`, temp removed on failure (`library.rs:268-287`). No retry on a busy file here.
- Move: `core/src/library/move_to.rs:1-12` copies the packs without the lock, then copies what changed meanwhile, then switches `LibraryRoot`; refuses a target inside the Library or one holding another Library. A plugin folder must be either under the data folder (data_folder.rs: `%USERPROFILE%\Gremlin Platforms`, folder per kind chosen in Options, `core/src/data_folder.rs:1-14`) and given its own move, or be inside the Library's tree and move with it. Recommended: its own folder `…\Gremlin Platforms\plugins-data\<plugin>` (not checked: a ready "folder per kind" registry entry).
- History: every Library write is recorded as one entry, area `modules`, kind `library`, holding the list text and a kept copy of each file before/after (`core/src/library/record.rs:1-16`). `History::keep_file(content, name)` stores a file once by content in History's files folder (`history.rs:1283-1296`); defaults 90 days / 20 MB (`history.rs:61-62`).
- Undo/Restore: `restore_one_in` dispatches by area/kind (`history.rs:2225-2258`); `kind == "library"` goes to `host.restore_library` (`app/src/history_host.rs:739`), other files to `restore_module`. **A plugin needs its own kind** (e.g. `plugin`) with its own restore function; AREAS is a fixed list of 5 (`history.rs:51-57`) and the Restore of a profile outside the usual folders asks first (`history.rs:2144-2165`, `2263-2300`).
- History does not cover a file outside the program's folders: `outside_folders` only knows profiles (`history.rs:2144-2165`); `restore_one_in` has no branch for an arbitrary path. Elite's folder would need: keep the bytes of every file touched (`keep_file`) and a plugin restore that writes them back. Doable, but new code.
- Size limits for what a user imports: `device_zip.rs` has "a hard read limit" per the map (`claude/program-map/08-history-pack-automap.md:58`); the constant was not found in a quick look: not checked. Names: `NAME_LIMIT = 40`, `NAME_MAX = 80` (`library.rs:84-86`).

## 3. Writing safely to somebody else's folder

- Owners: `module_file_io::write_bytes` (`core/src/module_file_io.rs:267-300`): temp then `swap` with 4 waits (about 0.75 s) when "another program (antivirus, an indexer) has the file open" (`:251-262`, `SWAP_WAITS :184`); error kept as "last write failure" (`:303-353`). `history/files.rs:164-190` has the same pattern; `config.rs:1573` and `recovery.rs:57` are weaker copies (no wait). So **three** places do it; use `module_file_io::write_bytes` (it takes a `Clock`).
- Read-back, backup of a folder, and a "file is open in another program" **message** with the file name: not found. The failure is only classed by `error_class` (`module_file_io.rs:323`). Backup of a whole folder: not found (Library keeps History copies, not folder copies). So the "copy of Elite's Bindings folder" and "Elite is running" check are new code (no check for a process by name found: not checked in `os_win`).
- Undo of "added a file and changed StartPreset.4.start" needs: (a) before bytes of StartPreset (kept with `keep_file`), (b) the fact that the new file did not exist (so Undo deletes it, and refuses when its content changed since), (c) one History group (`begin_group/end_group`, `history.rs:745-782`) so both are one entry. The Library's "made outside the stick" pattern (`core/src/library_made.rs`) is the model.
- Elite's own files: the folder holds `*.backup` files the game makes and `BindingLoadingErrors.log` (seen in the user's folder); `StartPreset.4.start` is LF, no final line end, 38 bytes. Write it exactly that way.

## 4. Reading Elite's XML

- Workspace has only `roxmltree 0.21.3` (`native/Cargo.toml:38`), a read-only tree. No writer. No quick-xml.
- Duplicates: roxmltree keeps both `MouseGUI` children in order (it is a plain tree); lookups by tag must take all, not the first (the profile `Element::attribute` takes the first; the user's file has `MouseGUI` twice, checked 2 hits).
- Our `profile_xml::parse_element/convert` (`core/src/profile_xml.rs:407-440`) drops comments and layout whitespace, and the writer indents with 4 spaces, no XML header (`:778-826`): **it cannot write Elite's format** (the user's file: `<?xml version="1.0" encoding="UTF-8" ?>`, CRLF, tabs, `Value="1.00000000"`; checked in the real file). Not usable as the writer.
- Safe way to write a copy with changed attributes only: patch the original text using node/attribute byte ranges (`Attribute::range_value()`, roxmltree `lib.rs:625`, feature `positions`, on by default; not checked that the workspace keeps defaults, `Cargo.toml:38` says plain version). Replacing only the quoted value keeps tabs, CRLF, header, number style.
- Hostile input: `ParsingOptions::default()` has `allow_dtd: false` and `nodes_limit: u32::MAX` (`roxmltree parse.rs:349-385`); DTD is refused, entity loops raise `EntityReferenceLoop` (`parse.rs:72,524,547`). So: parse with defaults (never `allow_dtd: true`; `history_profile.rs:192-194` sets it true for profiles, do not copy), **set `nodes_limit`** and cap the file size before reading (a stranger's file; there is no program-wide cap for XML: not found). BOM: strip as `profile_xml.rs:408` does.

## 5. One Undo step for many bindings in the open profile

- Use `ProfilePort::batch(paths, label, change)` (`core/src/library_copy.rs:317`, impl `library_profiles.rs:940-975`): changes the open profile in memory (`apply_open :691-740`), puts it back whole on failure (`put_back`), calls `profile.note_edit()`. `ProfileModel::change` is the all-or-nothing wrapper (`profile_model/library_ops.rs:1026-1085`; settings, scripts, startup mode are not restored, `:1022-1024`).
- Undo/Redo and History of Copy / Make Active / Change vJoy Output come from the Library's step system (`library.rs:3711-3880`, `library_made.rs`), **not** from a general open-profile undo; `binding_edit::undo` (`binding_edit.rs:890`) is a per-record undo for one Search fix. A general "profile Undo stack" call was not found. So the plugin needs either its own `ProfilePort::batch` with a History group, or an added Library-style step: not checked how Edit › Undo of the profile editor works.
- A Run blocks all of it (`ProfilePort::running`, `library_copy.rs:329`; Make Active shows "The profile is running", `LibraryPageActive.qml:35`).

## 6. Privacy and safety already decided

- Export's last step `share_file::clean` (`core/src/share_file.rs:1-34`; map 08 S138): no user name in any path, no hidden picture details; `<user>`, `<profiles>`, `<device>` tags in front of paths (`file_refs.rs`).
- Import asks first and lists what the file brings: programs that start ("Runs a program: <path>"), sounds, profiles to load, Change Mode to missing modes (map 08 S132, `core/src/device_pack/facts.rs:16-36,133`), with **Link…** for programs; box "Before you copy/restore/make active" (`LibraryBefore.qml`, map 10 line 77). Nothing equivalent exists for a keybind file; Elite files have no programs, but a shared file's `Device` names and the player's name could appear inside text (e.g. `PresetName`): not checked.
- History is for configuration only (user rule), and nothing is sent anywhere (stated in STUDY).

## 7. Risks, worst first

1. **A plugin's QML runs in our engine and can reach `lib`, `backend`, files.** Lower: give plugin windows a separate engine/context with only the 5 import-free parts, no `backend`; check before the design is final (STUDY says the same; no code exists to enforce it).
2. **Writing into Elite's folder has no existing owner** (no backup, no process check, no read-back, no outside-folder restore). Lower: one Rust owner (`module_file_io::write_bytes` + folder copy + History group + new `plugin` restore kind), tests with a fake folder first.
3. **Our XML writer would reformat the user's file** (comments dropped, 4-space indent, no header). Lower: only add new files and patch `StartPreset.4.start`; patch values by byte range, never re-serialize.
4. **History restore has no branch for a plugin kind**, and AREAS is fixed (`history.rs:51`). Lower: a new kind next to `library`, kept files via `keep_file`.
5. **Hostile or huge keybind files** (no program-wide XML cap). Lower: size cap before read, `nodes_limit`, DTD off, reject files with >N devices.
6. **Duplicates and first-match lookups** (`MouseGUI` twice). Lower: collect all, keep order, test with the user's file.
7. **Undo of the open profile has no general entry point** for a plugin. Lower: use `ProfilePort::batch` plus a group entry; verify with the lead how Edit › Undo is reached.
8. **Three copies of atomic write**; picking the wrong one skips the busy-file wait. Lower: use `module_file_io`.

Not checked: how a plugin's QML would be loaded and limited (no code), vJoy button limits in Elite, the zip read limit constant, whether Elite is detected by process.
