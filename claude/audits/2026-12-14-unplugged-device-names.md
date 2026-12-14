# Unplugged device shown by its id (2026-12-14)

Reported by the user: the Health window's group header shows an unplugged device as
`03357ca0-a6e3-11f1-8001-444553540000` instead of "VKBsim Gladiator EVO R" (installed 2.0.1).
Spec: 04 S32a, 01 S195 (named by its name, never its id). A gap, not a spec change.

## Live check (control API, nothing changed)
- Main window cards, "Driven by", control API `devices`: the name (correct).
- Health header, Search header: the id. Search "Gladiator" does not find the 36 rows.
- Pictures: scratchpad names\health.png, search_03357ca0.png, search_Gladiator.png.

## Root cause (traced; re-checked by the lead)
1. Health and Search share one index built with `engine.program_facts()` (app/src/search_health.rs ~735), i.e. `EngineFacts` (app/src/test_mode.rs).
2. `EngineFacts::device_name` (test_mode.rs ~2916) answers only for connected devices; "" otherwise.
3. `references::device_name` (core/src/references.rs ~389) then falls back to `normalize_uuid` (the id). Python's `references.device_name` fell back to `binding_edit.device_name(uid)` there; the port dropped that step.
4. The one full naming rule already exists: `binding_edit::device_name` (core/src/binding_edit.rs ~467: alias, connected, module, stored, driver, id). Only Remove binding / Change target use it.
5. Hidden format bug: `FactsLabels::device_name` passes the guid_key form (lower, no dashes); `DeviceList::shown_name` only matches upper case with dashes.

## Why tests missed it
Core usages / search_index / health tests use fake facts with name maps; the references parity fake returns "" and expects the id (Python golden made without the fallback); the unplugged test in search_health/tests.rs drives binding_edit's EditEnv, not the index's facts; health_window tests fake device names. None runs the real `program_facts()` path.

## Same split elsewhere (NAME-AUDIT)
About nine naming functions with different fallbacks: references::device_name (+ editor_world, search_index FactsLabels), health.rs display() targets (:716, falls to the id), search_query (second fallback to the id), pairing::device_name (id), layout_pages logical env ("Device"), DeviceList::shown_name / main_facts (no alias, no module), EngineFacts, history_profile ("A device"), library_copy (id if no stored name), input_monitor / tester ("Unknown device"). Not traced: device pages logical_layout, Sensitivity world, device_map chips.
