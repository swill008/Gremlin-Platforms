# Contract for the agents (D-SHARE-DEVICES, 2026-12-18)

Read first: PLAN.md and the pictures beside this file (the approved look), your statements in `claude/program-map/` (01 S208; 03 S152, S153; 05 S183, S184; 08 S59a, S132, S136-S139; 10 S14, S41, S48, S69-S71), and `claude/audits/2026-12-18-sharing-devices/AUDIT-BEFORE-FIXES.md` (file:line for everything). Screen text follows `claude/writing-guide.md`; use the spec's words exactly.

## Already in the base (don't change without asking the lead)
- `core/src/file_refs.rs`: the ONE owner of a file's path text in an action. `Places::{new, hide, show}`, `is_unlinked`, `unlink`, `shown`, `Kept{device,file}.path()`, `kept`. Three forms: `<device ID>\sounds\beep.wav` (kept sound; `<device>\sounds\...` in a file), `<user>\...` / `<profiles>\...` (hidden), `<unlinked>` in front (waits to be linked). No new XML property: the path text carries it.
- `core/src/pack_refs.rs`: `PackRef::{Program{path,arguments}, Profile, Sound, Keys}`; `RefMoves.files: FileMoves{sounds, hide, unlink, linked}`; `rewrite` applies them.
- `core/src/device_sounds.rs`: `sound_file(path, dir_of)`, `sound_at(dir, file)`, `free_sound_name(dir, name, data)`.
- `core/src/share_file.rs`: `clean(data, places) -> Result<Vec<u8>, String>` (stub).
- `device_pack::Selection.links` (shown path -> file here; JSON key `links`), `Selection.keep_links` (own saved setups), `Loaded.sounds`, `device_pack::{Facts, LinkFact}` (`facts.rs`; JSON `{"links": [{kind, path, arguments, inputs}], "does": [text]}`).
- `GmapEnv::sound(stored) -> Option<Vec<u8>>` (default None).
- `qml/FileLinks.qml` (`links`, `chosen`), `FilePicker.startIn`.

## Who does what (one owner per file)
| Agent | Files | Job |
|---|---|---|
| S-OUT | `share_file.rs`, new `image_details.rs`, `device_zip.rs`, `device_pack/export.rs`, `library_build.rs`, `stores.rs`, app `library_store.rs` GmapEnv part, `qml` export page text | 08 S136 (export half: members `sounds/<file>`, refs rewritten to `<device>\sounds\<file>`, unread ones named), S138 (`clean` as the last step of BOTH exports; setups of origin "pack" go out as they came), 10 S14, hard read limit for zips |
| S-IN | `device_pack.rs`, `device_pack/{describe,facts,undo}.rs`, ui `backends/device_pack*.rs`, `device_pack_window*.rs`, `qml/DialogDevicePack.qml` | 08 S59a, S132, S136 (import half: read `sounds/`, write into `<target folder>/sounds` with `free_sound_name`, `FileMoves.sounds`, in `Written` so Undo and Restore Import cover it), S137, S139, `facts()` |
| S-LIB | `library_copy.rs`, `library.rs`, app `library_host.rs`, `library_owners.rs`, `library_store.rs` LibraryEnv part, `library_wiring.rs`, ui `device_library*`, `qml/DialogLibraryCopy.qml`, `qml/WindowDeviceLibrary.qml` | 10 S41, S48, S69, S70, S71; the plan's JSON gets `facts`, `outputs`, `missingLogical`, `makesModes`, `addsOsc`, `otherDevices`; the choices go back as one JSON `{links, outputs, createLogical}`; `keep_links` true unless the setup's origin is "pack" |
| S-LINK | `actions/src/{run_command,load_profile,validity}.rs`, `action_plugins/{run_command,load_profile}/*.qml`, `core/src/health.rs`, app `search_health.rs`, ui health/search backends and `qml` Health window, folder memory model (`linkFolder(path)`: the folder URL of `Places::show(path)`, "" when it isn't there) | 05 S184, 01 S208 |
| S-SOUND | `actions/src/play_sound.rs`, `device_sounds.rs`, app `host.rs` / `runtime/hosts.rs` sound part, `action_plugins/play_sound/*.qml`, the Play Sound editor model (`ui/src/action_editors/simple.rs`, `action_editor_models.rs` RunCommand/PlaySound parts: S-LINK asks S-SOUND) | 03 S152, 05 S183: copy on Select File through one invokable `keepSound(url)`; a Run resolves a kept sound through the device folders; the guard test (every `PackRef` file kind is kept or linked; every action type with a path property is in `pack_refs`) |
| S-ADOPT | `modules.rs`, `module_folders.rs`, `module_store.rs`, `device_pack/new_device.rs`, new `core/src/imported_setup.rs`, app `runtime/devices.rs`, new app owner + a new ui model, new `qml/DialogImportedSetup.qml`, its place in `qml/Main.qml` | 03 S153: `device.json` `"imported": {"from", "file", "at"}` written by an import as a new device and kept by every rewrite of device.json; one function moves a device id everywhere (folder id, open profile, saved profiles, actions, names, twin name), autosave first |
| S-E2E | `test/parity_ui/test_share_devices.py` (new), `test/parity_ui/pack_helpers.py`, existing window tests whose expectation the spec changes | The two-PC test (from the two scripts in the audit folder) with a stick made by the test, not the user's data: every route, button presses out of vJoy, sounds, links, plug in later, Undo |
| S-DOCS | `claude/program-map/` sections 2, 3, 4, 5, 10, 11, 12 and README counts, `claude/glossary.md`, `qml/help/*.js`, `release-notes/DRAFT-next.md` | Map, Help and What's New for all of it |

Two agents in one file: only `library_store.rs` (S-OUT: `impl GmapEnv`; S-LIB: the rest). `device_pack.rs` trait methods: S-ADOPT asks S-IN by writing the need in its report; the lead joins them.

## Rules for every agent
1. Work only in your own worktree (path in your brief), on your branch. Commit there; never push, never touch another worktree, the main checkout, the user's `C:\Users\Stacie\Gremlin Platforms` or the running program.
2. Don't build and don't run cargo or the program: the lead builds once for all. Read your code twice; mind borrow rules and `clippy -D warnings`.
3. Every fix has a test that fails on the old code; say in the report why it does. Update tests that pin the old behaviour, and say which.
4. Never search a whole drive (`find /`, `ls -R /`, ...): only named folders, or Glob/Grep. It has crashed this PC.
5. No legacy readers, no dead code, no temporary code. Comments short, as in the file around them.
6. Commit message: what and why, a line `Spec: <page> <S>`, and `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
7. Change nothing for a device that isn't shared: same windows, same files.
8. Report (under 500 words): what you did per S number, tests and why they fail on the old code, what you need from another agent's file, anything not done or not sure. Give your start and end time.
