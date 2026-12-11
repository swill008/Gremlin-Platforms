# Gap audit 2026-12-11: page 03 (module files and Home cards), agent GAP03

Section 10 of `claude/program-map/03-modules.md`, checked against the code on 2026-12-11. Gaps already closed (struck through, "Fixed", "built", "Closed") were skipped: 3-7, 10-14, 16, 17, 19, 20, 25-40, 43, 45, 46, 49, 50.

Counts: FIXED 12 (gaps 1, 2, 8, 9, 15, 18, 21, 23, 24, 41; AU-64; card key), STALE 3 (gap 47; system-maps map 1; AU-117 by the lead's decision), VALID 4 (gaps 22, 42, 48; AU-58), USER 4 (gaps 44, 51, 52; AU-56), UNPROVEN 0.

### 03 1 — stale id not filtered in Save, Start Fresh and the card reads
Verdict: FIXED
Proof: every lookup goes through `store.device_dir`, which filters a stale id (`_lookup_guid` -> `guid_filter`, `gremlin/modules/store.py:141-161, 450-459, 476-493`); `saveClaim` `store.ensure_device_dir(name, self._guid)` (`module_model.py:3079`); `startFresh` `store.move_aside(device_name, guid)` (`:2247`). Tests: `test_batch1_module_pages.py::test_a_stale_id_does_not_send_start_fresh_to_another_devices_file`, `test_module_lookup_device_first.py::test_stale_id_does_not_pull_in_another_devices_folder`.

### 03 2 — name-only lookups (module_exists, _refresh_inplace, module_pairing, module_inputs)
Verdict: FIXED
Proof: `module_exists(device_name, guid)` -> `store.exists(device_name, guid)` (`module_model.py:722-724`); `_refresh_inplace` `module_exists(name, row.guid)` (`:2098`); `module_pairing.py:30-32` `store.read(device_name, guid)`; `module_inputs.py:139` `store.read(self._device_name, self._guid)`.

### 03 8 — _refresh_inplace status, damaged flag and counts differ from _reload
Verdict: FIXED
Proof: `_refresh_inplace` re-reads damage and counts and uses `_card_status` (`module_model.py:2097-2110`, `:836-848`); GL-141 in commit 31861922. Tests: `test_batch2_b3.py::test_a_fixed_file_is_no_longer_damaged_after_a_settings_change`, `::test_a_settings_change_gives_the_same_status_and_counts_as_a_reload`.

### 03 9 — stacks drop cards not on screen
Verdict: FIXED
Proof: stack edits rewrite from `_saved_stacks` ("Every saved stack, with the cards that aren't showing", `module_model.py:1338-1348`, used at `:1709, :1738, :1759, :1773`); `_stacks`' `visible` filter (`:1350-1358`) is only what Home draws. GL-142, commit 31861922. Tests: `test_batch2_b3.py::test_unstacking_another_card_keeps_a_hidden_card_in_its_stack`, `::test_a_new_stack_keeps_a_hidden_card_in_its_old_stack`. The earlier "still open at the 2026-12-11 map audit" note read the display filter as the save rule.

### 03 15 — Auto Mapping Tool merge carries on after a refused write
Verdict: FIXED
Proof: `gremlin/modules/auto_mapping_tool.py:133-144` returns the old claim when `store.update_path` refuses or fails; `gremlin/auto_mapping_tool.py:134-150` then skips those outputs as "not claimed". Tests: `test_batch2_b3.py::test_also_claim_with_an_output_file_that_cant_be_written`, `::test_merge_keeps_the_old_claim_when_the_write_fails`.

### 03 18 — Driven by joins all digits of a vJoy name
Verdict: FIXED
Proof: `module_model.py:275, 290` call `registry.vjoy_id_from_name` (first run of digits, `gremlin/modules/registry.py:105-109`). Test: `test_batch3_C3a.py::test_driven_by_reads_the_vjoy_number_by_the_one_rule`.

### 03 21 — Keyboard Module Setup may tick keys typed into a name box
Verdict: FIXED
Proof: `_typing_in_a_text_box` (`module_model.py:710-720`) checked at `:2829`. Test: `test_batch2_b3_typing.py::test_keys_typed_into_a_text_box_are_not_ticked`.

### 03 22 — OSC claim boxes do nothing at Run
Verdict: VALID
Proof: `module_model.py:2724-2745` `_load_osc` makes a `claimed` row per OSC input; `qml/DialogConfigureModule.qml:554-555` `CheckBox { checked: model.claimed }`; `gremlin/modules/runtime.py:31-42, 163` OSC is in `always_forwarded()` (`device_class.py:235` `"no_claim_needed": frozenset({"osc", "logical_device"})`). OSC is parked; the fix waits on 09 Q4.

### 03 23 — calibration skips a second stick on the same file
Verdict: FIXED
Proof: `gremlin/modules/calibration.py:59-66` ("Two sticks on one file are both listed ... (the second used to be left out)"), commit d68f4d88. Test: `test_batch1_module_pages.py::test_calibration_lists_both_sticks_that_share_a_file`.

### 03 24 — Home _reload writes settings while reading
Verdict: FIXED
Proof: `module_model.py:2403-2404` "Settings to change, written once the cards are built (GL-250)", writes at `:2533-2536` only on change; commit ae635492. Test: `test_batch3_C3a.py::test_home_reload_writes_settings_after_the_cards_are_read`.

### 03 41 — S133's Device Pack import part has no test named on the page
Verdict: FIXED (lead decision 2026-12-11: tag added to S133, then closed)
Proof: was: S133 (section 8, line 492) tagged only `test_b2_PACK.py, test_b2_card.py, test_b2_e2e.py` and older tests. A code test exists: `test_device_zip.py::test_device_pack_import_writes_pictures_into_the_device_folder` (`device_pack._write_pictures`). With the lead's approval the tag `[test: test_device_zip.py::test_device_pack_import_writes_pictures_into_the_device_folder]` was added to S133 (a test tag, no behaviour change) and gap 41 closed in place.

### 03 42 — Remove Image doesn't retry a delete Windows refuses
Verdict: VALID
Proof: `store.remove_device_image` -> `remove_unused_pictures` tries once and on `OSError` logs "Unused picture {path} could not be removed" (`gremlin/modules/store.py:1804-1823, 1927-1932`); only Undo's `_remove_pictures_soon` retries for 1 s (`module_model.py:529-541`).

### 03 44 — tray memory release with 1080 x 780 cards
Verdict: USER
Proof: a live memory check on the user's PC; `gremlin/ui/tray_memory.py` `release` (:55) and `trim_working_set` (:68) are unchanged and no test measures it.

### 03 47 — Add Image fails silently over the 260-character path limit
Verdict: STALE
Proof: the user marked to-do 112 WON'T FIX on 2026-10-12 ("mark 112 as wont fix and dont bring it backup"), `claude/audits/2026-12-11-todo-audit/todo-before-audit.md:629`. Closed in place.

### 03 48 — card resize limits in raw pixels, picture decode ignores UI scale
Verdict: VALID
Proof: `qml/StatusCard.qml:466-473` `maxW: 1080` / `maxH: 780` clamp the drag in screen pixels; saved size is divided by `Style.uiScale` (`qml/StatusPage.qml:666`) and shown as `Style.dp(saved)` (`:1146-1159`); `sourceSize: Qt.size(_card.maxW * Screen.devicePixelRatio, ...)` (`StatusCard.qml:210`).

### 03 51 — DISCONNECTED-CARDS
Verdict: USER
Proof: planned feature the user parked; Q19-Q21 open, spec changes need sign-off. Not built.

### 03 52 — SENSITIVITY-FROM-CARD
Verdict: USER
Proof: planned feature the user parked; `qml/StatusCard.qml` has no Sensitivity menu item.

### 03 AU-64 — export file name, device list refill, failed claims read
Verdict: FIXED
Proof: export name from the folder name (`gremlin/ui/hardware_profile.py:1327-1331` `store.folder_name_for(store.shown_name_of(name, self._device_guid))`); device list built aside and swapped (`gremlin/device_initialization.py:438-443`); failed claims read keeps the last ones (`gremlin/modules/output.py:129-140`).

### 03 AU-58 — OSC empty-state text in Module Setup
Verdict: VALID
Proof: `qml/DialogConfigureModule.qml:587-589`: OSC with no inputs gets "No controls reported. For a stick, check that Windows sees it (Set up USB game controllers)."

### 03 AU-56 — 200 % on a small screen cuts off Save Module and Save All
Verdict: USER
Proof: on hold by the user; only a look at 200 % on a small screen settles it.

### 03 AU-117 — loops that write to vJoy after Stop go around output.reset_drivers
Verdict: STALE (lead decision 2026-12-11; was UNPROVEN)
Proof: closed in place, no evidence today: an item from the tracker archived 2026-11-21; Stop's DRIVERS stage releases vJoy (`output.reset_drivers`) and no loop writing after Stop was found; reopen as a gap with proof if seen. My check: not settled in the time budget. Page 04 closed an AU-117 entry today about keys held at Stop (`gremlin/keyboard.py:334-350`), but this page's wording is about vJoy writes after Stop; I did not trace every loop that writes vJoy (macros, scripts, Merge Axis, keep-alive in `output.py`) against `reset_drivers` (`output.py:1211`). Closed by the lead's decision.

### 03 map 1 — System-maps map 1 not approved; F1-F4 open
Verdict: STALE
Proof: `claude/system-maps.md:29` "1. Module files (second) | below | yes, 2026-10-06 (as recommended)"; F1 decided at `:36`; F2-F4 in page 03 section 12 (Q17 row); its owner `gremlin/modules/store.py` is built.

### 03 nothing-owns — card key has no named owner or function
Verdict: FIXED
Proof: `store.card_key` (`gremlin/modules/store.py:127-131`, decision F2), used by Home at `module_model.py:2409`.
