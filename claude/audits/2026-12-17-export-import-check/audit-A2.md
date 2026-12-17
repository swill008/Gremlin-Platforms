# Audit A2: writing and reading the .gmap (2.0.3, branch rust-port)
Read only. Code read: `core/src/device_zip.rs`, `device_zip/template.rs`, `stores.rs` (pack part), `device_pack/export.rs`, `device_pack/describe.rs`, parts of `device_pack.rs` (read_zip, plan_wires, picture helpers), `library_build.rs` (the port), `app/src/library_store.rs` + `library_store/pictures.rs` + `pack_owners.rs`, `ui/src/device_pack_window.rs` + `backends/device_pack.rs`. Nothing was run. Started about 10:40, ended 10:56.

Order: worst first. CONFIRMED = traced in the code; PLAUSIBLE = traced but the trigger was not run (what would settle it is named).

## A2-1 FAILURE, CONFIRMED: a failed read-back leaves the new bad file in place and the old good file is gone; nothing checks the 64 MB limit before writing
- Where: `export.rs:331-351` (`save_pack_steps`), `library_build.rs:445-457` (`write_file`), `stores.rs:986,1019-1029` (limit), `device_pack.rs:972` (`read_zip` used as the read-back).
- User does: exports a device with many or big pictures to a name that already exists (user confirmed the overwrite in the Save dialog). The zip unpacks to over 64 MB (`PACK_MAX_UNPACKED`), e.g. 20 map pictures of 4 MB.
- What goes wrong: `write_file` writes the temp file and renames it over the old file (old file gone). Then `read_zip` refuses the pack ("too big to read"). Export answers "Export failed. X.gmap could not be written to <folder>: it was written but could not be read back." The new file stays on disk (nothing deletes it, nothing restores the old one), and it is a file this program itself refuses to import (S110). The real reason (too big) is thrown away. The plan's "about N MB" estimate (`device_pack_window.rs:528-561`) never compares with the limit either.
- Why: the "written safely" promise stops at the rename; the read-back runs after it. No size check runs on the built bytes before the write (`build_pack_steps` `export.rs:297-313`).
- Spec: S110 (limit), S107 (failures name file, folder and reason), "existing file kept on failure" is the user's expectation of a safe write.
- Smallest fix: check the built bytes with the same reader (`read_zip`) BEFORE writing and answer with the core's own reason ("This file is too big to read: it unpacks to N MB and the most is 64 MB."); or write the temp file, read it back, and only then rename.
- Tests miss it: `export_tests.rs` uses a fake port and small packs; no test builds a pack over the limit.

## A2-2 FAILURE, CONFIRMED: Export replaces a typed extension, so it can write over a file the Save dialog never asked about
- Where: `device_pack_window.rs:587-600` (`pack_dest`), `device_pack_window/paths.rs:106-111` (`with_suffix`). The other exporter, `library_build.rs:208-222` (`export_name`), appends ".gmap" instead; the two disagree.
- User does: in the Save dialog types a name with a dot, e.g. "Throttle v2.1" or "Left stick 2.0". The dialog adds nothing (it sees an extension) and only asks "replace?" for "Throttle v2.1".
- What goes wrong: `pack_dest` swaps the suffix: the file written is "Throttle v2.gmap". If that file exists it is replaced with no question. The "Wrote ..." message shows the other name. "evo.txt" becomes "evo.gmap", "VKB.Gladiator" becomes "VKB.gmap".
- Why: Python `Path.with_suffix` semantics were copied; S57 says "a name without .gmap gets .gmap" (add, not replace).
- Smallest fix: append ".gmap" when the name does not already end in ".gmap" (as `export_name` does), and have both callers use one function.
- Tests miss it: no test types a dotted name.

## A2-3 FAILURE, CONFIRMED (code), trigger PLAUSIBLE in real data: pictures that are not in the device's own `pictures/` folder are dropped from the file without a word
- Where: `device_zip.rs:1513-1521` (only `pictures/<file>` refs are written, `if let Some(bytes) = env.picture(...)` else nothing), `device_zip.rs:230-272` (`normal_ref` keeps an absolute path or `file:` URL as it is), `library_store.rs:1192-1195` and `1254-1262` (`picture`/`output_picture`: a missing file or a read error gives `None`), `describe.rs:512-515` (`zip_pictures` skips a node whose picture is not in the file), `device_pack_window.rs:538-548` (estimate).
- What goes wrong, three ways:
  1. A map node (or deviceImage) whose picture is an absolute path / `file:` URL: module.json goes into the file with the exporter's own path (`C:\Users\<name>\...` in a file meant for others), the picture is not packed. The estimate still counts it (it resolves the outside file and adds its size). On import no "Map image" row exists for it and nothing says it is missing.
  2. A picture the folder names but the disk lacks, or cannot read (locked, permission): `None`, skipped; Export says "Wrote" and the file looks complete.
  3. Same for output module pictures (`output_picture`).
- Why: build treats "no bytes" as "nothing to do"; there is no list of what was left out and the result line has no place for it. `module_source` reads the module file with `unwrap_or_default` for bytes, but the damaged check catches an unreadable module.json first, so the module itself is fine.
- Spec: S49, S113 ("carry every background layer, its pictures ... Import puts them back as they were"). Silent loss breaks that.
- Smallest fix: collect the refs that had no bytes and say them in the Export result ("2 pictures were not included: ...") and in the import list; decide in the spec what an outside path should become.
- Tests miss it: tests use a folder where every named picture exists.

## A2-4 FAILURE, PLAUSIBLE: a picture that resolves from the program's own shipped images is rewritten to `pictures/<name>` and not packed, so it is broken on the other PC
- Where: `pack_owners.rs:79-92` (`resolve` falls back to `install_root.join(ref)`), `device_zip.rs:406-428` (`normal_doc` rewrites every non-absolute ref to `pictures/<last name>`), `library_store.rs:1192` (`picture` reads only the device folder).
- What goes wrong: if a map node names a shipped picture by a relative path (that is why `resolve` has the fallback), Export flattens the ref to `pictures/x.png`, finds no such file in the device folder and drops it. After import the map shows no picture on a PC that has the shipped image too.
- Settle it: take a module.json whose node `src` names an install-folder picture and export it; open the .gmap and see the ref and members. (The live test had 14 devices whose pictures were all in their folders, so it did not meet this.)
- Fix idea: leave such refs untouched, or copy the shipped file in.

## A2-5 FAILURE, PLAUSIBLE: the output module is looked up by the title "vJoy N", not by the module that really drives that vJoy
- Where: `device_zip.rs:1393-1404` (names from `wires["outputs"]`), `device_zip.rs:1304,1409` (title built from the label's number), `library_store.rs:1235-1252` (`output_module` = `match_known(name, "")`); the label check uses a different source: `vjoy_label` `device_zip.rs:698` asks `vjoy_module_name(id)`, which is the module's own name (`modules.rs:2230`, "the name the driver gives each vJoy"; default "vJoy Device").
- What goes wrong: if the output module of vJoy 1 is not named "vJoy 1", the wire label says plain "vJoy 1 B3" (a module exists) but `output_module("vJoy 1")` finds nothing, so the output module, its claims and pictures are left out without a message (S49 says the output modules those wires send to go in).
- Settle it: a profile with a Map to vJoy action on a vJoy whose module is named differently; export and look for `bindings/outputs/`.
- Fix idea: carry the vJoy number to the output lookup and use `vjoy_module_name`/`vjoy_module_objects`, not a guessed title.

## A2-6 FAILURE (crash), CONFIRMED in the code, trigger is odd data: `percent_decode` panics on "%" + one ASCII char + a multi-byte char
- Where: `core/src/module_pictures.rs:244-259` (line 250 `&text[i + 1..i + 3]`) and its copy `app/src/library_store/pictures.rs:68-84` (line 74). `template.rs:83-102` does the same job safely (works on bytes).
- What goes wrong: a `file:` picture reference such as `file:///C:/a%1é.png` ("%", "1", then "é": bytes 1..3 end inside "é") makes the string slice panic ("not a char boundary"). Reached through `picture_path`/`find_picture` -> `local_path` for any `file:` ref: Export's estimate and photo preview (`pack_owners.rs:82` `find_picture`), the map viewer, and an imported module.json that carries such a ref (a hand-made or hostile .gmap is not stopped by the reader). Also `u8::from_str_radix` accepts "+1", so "%+1" decodes to byte 1 where Python's unquote would not.
- Settle it: a one-line unit test `local_path("file:///C:/a%1é.png")`.
- Fix idea: decode over bytes like `template.rs::unquote` and require two hex digits; one shared function.
- Tests miss it: the unit tests use plain ASCII URLs.

## A2-7 FAILURE, PLAUSIBLE: a picture named like a Windows device ("COM1.png", "NUL.png", "CON.png") is written as a device
- Where: `stores.rs:1126-1135` (`pack_safe_member` lets any plain name through), `device_pack.rs:739-763` (`safe_picture_name` keeps "COM1.png"), `library_store.rs:775-800` (`stage_images` writes every picture to Temp the moment the file is opened for the preview, before the user ticks anything), `device_pack.rs:3202` (the import's write).
- What goes wrong: `fs::write(...\NUL.png)` on Windows opens the legacy device, not a file (and "COM1.png"/"LPT1.png" open the port). The folder rule already knows this (`modules.rs:4219` `folder_name_for("CON") == "CON_"`), the picture rule does not. A hostile `.gmap` can do this just by being opened; an honest one cannot hit it.
- Settle it (needs care, do not use COM names on this PC): a pack with `pictures/NUL.png` and `pictures/aux.png`; check whether a file appears in the staging folder and whether the preview behaves.
- Fix idea: add the reserved-name test to `safe_picture_name` (prefix "_").

## A2-8 GRIPE, CONFIRMED: every Export that ends before it starts leaks its plan
- Where: `device_pack_window.rs:640-651` (`plan_pack` holds the plan, THEN `pack_dest` may refuse, e.g. "Cannot write that path." or "Save the file outside the module folder."), `backends/device_pack.rs:152-165` (`hold`/`take`; nothing ever removes an entry that is not taken). Same for the sync `export_pack` (`:610-621`), which holds a fully built zip (up to 64 MB) and leaks it when `pack_dest` refuses; and when `start_export` fails (`:659-665`).
- Effect: memory grows with every refused or failed Export for the life of the program (wires of 43 modes are megabytes).
- Fix idea: check `pack_dest` first, and drop the handle on every early return.

## A2-9 GRIPE, CONFIRMED: a module.json that is only locked is called "damaged" and the user is told to Start Fresh
- Where: `module_file_io.rs:90-102,135-147` (`damage_and_doc`: any read error is a "damage" reason), `export.rs:152-156` and `device_zip.rs:1453-1458` (the text).
- What goes wrong: antivirus or another program holding module.json for a second turns the device into "(file damaged)" in the list, and Export says "The module file ... is damaged and can't be read ... Choose Start Fresh on the device's card first". Start Fresh would replace a healthy file. A temporary read error and real damage should not share one answer.
- Fix idea: separate "can't be read right now (<reason>)" from "not valid JSON / not a module file", and only the second suggests Start Fresh.

## A2-10 GRIPE, CONFIRMED: wire rows for Keyboard (and Mouse) inputs read "Control N"
- Where: `device_zip.rs:1014-1022` (`input_word`: only axis/hat/button have words; the profile type for keys is "key", `event.rs:33`), `describe.rs:326-355` (`wire_lines` only improves axes).
- Effect: Export / Import list says "Control 30 -> vJoy 1 B2" for a key, not the key's name. The file keeps "Control N" forever (it is written at export). The export for the Keyboard device has no row for its `claim.keys` either (known fault 4).

## A2-11 GRIPE, PLAUSIBLE: the "not inside the modules folder" check can be passed when the folder does not exist yet
- Where: `library_build.rs:426-446` (`resolved` returns the path as typed when the parent does not exist; the modules folder is canonical `\\?\E:\...`, so `starts_with` is false), then `write_file` does `create_dir_all`.
- Effect: a typed path like `<modules>\NewFolder\x.gmap` is written inside modules. The Save dialog normally only returns existing folders, so this is a weak path.

## A2-12 GRIPE, CONFIRMED: file label lists "bindings" when no mode was ticked
- Where: `device_zip.rs:1481-1496`: `parts` gets "bindings" whenever `wires` is `Some`, but `bindings()` returns `None` when the mode list is empty (`:1377`), so no `bindings/wires.json` is written. Only the label disagrees with the content. Nothing reads `parts` except for "folder", so no failure, but the file is inconsistent. (UI: is Export allowed with every mode unticked? That decides if it can happen.)

## A2-13 GRIPE (design, PLAUSIBLE effect): four copies of "which pictures does a module document name"
- `device_zip.rs:288-325` (nodes with shape/kind image and "src", under `nodes`, plus `deviceImage`, plus the made photo); `device_pack.rs:513-622` (a second copy of `normal_ref`, `layer_refs`, `named_refs`, `replace_strings`); `library_swap.rs:342,373` (any key "image" or "src", nested, anywhere); `module_import.rs:450`. They differ: `last_name` (device_zip) and `path_name` (device_pack) disagree for a ref ending "/." (one gives the previous part, one gives ""), and a picture named under any other key than `src` of an image node, or outside `nodes`, is exported by none of the Export paths but rewritten by Library swap. Spec "one owner per job". If the editor ever writes a picture ref under another key, Export loses it silently; there is also no guard test that fails when a new key appears.

## A2-14 GRIPE, PLAUSIBLE: JSON depth limit (2998) is far above what the recursive code behind it can take on a 1 MB stack
- `pyjson.rs:39` allows depth 2998. After parsing, `layer_refs::walk` (`device_zip.rs:300`, `device_pack.rs:564`), `replace_strings` (`device_zip.rs:386`, `device_pack.rs:606`) and `serde_json::Value` clone/drop recurse once per level. A `module.json` or `wires.json` nested about 2900 deep passes `read_pack_problem` (which only parses) and may overflow the stack in describe/import (abort, not a message). Settle it: a generated gmap with `{"nodes":[[[[...]]]]}` 2900 deep, opened in the import window. Fix idea: refuse nesting over ~100 in `read_pack_problem` ("It could not be read (its module.json is nested too deeply).").

## A2-15 Smaller points
- `describe.rs:326-355`: the rows for wires print the file's free-text `lines`, the counts ("N from the file") count `inputs`. A file whose two lists differ (hand-edited, or one mode with `inputs` and no `lines`: no row at all, `describe.rs:1049` skips it, while `modes` still lists it) shows rows that do not match what Import writes. Honest exports are consistent.
- `device_zip.rs:1318-1322`: actions whose `to_xml` fails (the "dropped" ones) stay in the input blocks' references but are not written; the wire line still reads normal. On import the input has a root action that does not exist. Python parity, but no word to the user.
- `library_build.rs:225-244` `size_text`: 1 047 600 bytes shows "1023 KB" and 1 048 000 shows "1024 KB" (rounds before choosing the unit); 1 MB should read "1.0 MB".
- `library_build.rs:445-457`: the temp name is `<file name>.<pid>.tmp`; a file name over about 240 characters fails only on the temp name; a crash between write and rename leaves a `.tmp` next to the user's file (cleaned only on error).
- `describe.rs:501-535` + `library_store.rs:775-800`: two pictures whose sanitised names collide ("a b.png", "a_b.png") overwrite each other in the staging folder and both rows show the second picture. A failed `fs::write` (disk full) makes a picture silently vanish from the list (no row), so its Map row imports without it. A failed staging also never names the problem.
- `device_pack_window.rs:528-561`: the estimate adds raw file sizes (a .png does not compress; module.json does), and adds files Export will not pack (A2-3). Known: leaves out output modules and wires.
- `stores.rs:1263-1287`: pictures of an output are matched by the zip folder name, while rows and moves use the label slug inside the output's JSON (`device_pack.rs:3025`); two output files with the same label slug give two sets of rows with the same ids. Honest exports cannot do this.

## Their exact cause / wider reach for the already known faults
- Known 6 (reasons lost): `stores.rs:1168-1181` and `device_pack.rs:894-899` still produce the right sentences ("too big", "newer program", "no device name"); the loss is in the window (not my files).
- Known 4 (keyboard keys): `describe.rs:84-95` `control_lines` only walks `buttons`, `axes`, `hats` of `claim`; `claim.keys` has no line. The same hole is in `name_lines`' sibling `history_module_text` (`describe.rs:580-586`), so History's Before/After skips them too (second place).
- Known 8 (Import Ignored): `changes_nothing` compares file text; the export side adds `exportedAt` only to gmap.json so it is not the cause; a second source of "changes" is that `plain_refs` rewrites refs and `normalize_layout` re-orders groups.

## Checked and right
- Zip reading: declared total size checked before reading (`stores.rs:1008-1029`); each member is capped by the zip crate at its declared size (zip 9.9 `size_limit`), so a lying header cannot inflate past 64 MB; budget shrinks per member; names are never used as disk paths; `pack_safe_member` refuses "..", "/" and "\" and folders; duplicate member names resolve as "last wins" in both readers; wrong-type JSON in gmap.json (`label` fields, `version`, `parts`, `damaged`), module.json and wires.json is handled with `as_object`/`as_array`/`dict_of`/`py_str` in describe and in the plan (no unwrap, no indexing); `wires_problem` checks modes, lines, inputs, actions, tree and osc shapes; NaN/Infinity parse as held constants; `.json` slicing after `to_lowercase().ends_with` is safe (no letter of ".json" has a non-ASCII upper-case twin).
- Export: wires, tree and parents of unticked modes' parents; outputs, actions and OSC rows follow the ticked modes only (filter happens before labels); `boundGuidLocal`/`boundName` removed; `exact/` only for autosaves; text/JSON written as Python (indent 2, ASCII-escaped, final newline); pictures sorted; temp file + rename (a failed write cleans its temp; a read-only or locked target is refused before data is lost); `uuid_matches`/`uuid_spans` index arithmetic is bounded; `mode_tree` cannot loop.
- Description rows: 40-line clip with "And N more."; titles/ids built from the file only through `py_str`; driver notes wording and the `vjoy_number` parse are safe against huge numbers.
