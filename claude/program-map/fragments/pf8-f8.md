page: 04
section: 2
- PF8-F8 (2026-12-24, `pf8/f8`; Spec: 04 (new encoding statement), the user's answer 13 a): `native/crates/core/src/file_text.rs` (new, 138 lines) is the one decoder of a profile file's bytes, beside `error::CHARACTERS_REPLACED_SENTENCE`: the XML declaration's encoding is honoured (UTF-8, ASCII, ISO-8859-1, Windows-1252), any other is refused naming it (`RefusedEncoding`, its sentence starts `REFUSED_ENCODING_START`); with no declaration bad UTF-8 is replaced and `replaced` says so; a UTF-8 byte order mark is accepted silently. The declaration counts only at the start, as exactly `<?xml` and a space, read up to its `?>` however long. `kept_as_it_was(name)` is the refusal for a closed profile whose read replaced characters. Its readers: `ProfileHost::read_pending` (the window's open; F8's `app/src/profile_host/encoding.rs` is deleted), `library_profiles::load_here` (Device Library reads and batches, Search's `search_index/file_rows.rs` reads through it), `library_copy/disk.rs` `DiskProfiles::load`, and the control API's `profile.import` (`app/src/shell/data_calls/profile.rs`). `ProfileModel::note_characters_replaced` / `characters_replaced` (`profile_model/load.rs`, replacing F8's `add_load_warning`) say the warning and keep the fact.

page: 04
section: 4
- PF8-F8 (`pf8/f8`): `gremlin_core::file_text::decode(bytes)` is the entry point for any new reader of a profile file; a reader that can write the file back checks `ProfileModel::characters_replaced()` first and refuses with `file_text::kept_as_it_was(name)` (`Profiles::apply_saved` and `save_profile`, `DiskProfiles::batch`).

page: 04
section: 10
- **PF8-F8-SCEN** (2026-12-24, open; for the lead): `profile_host::tests::every_scenario_matches_the_python_record` (new_edit_save_load step 5, `tick`) fails with a different recovery-copy `xml_sha1` (16e66f55... vs 941557bf...) on aa55c1796 as well as with F8, so it is not from F8.

page: 04
section: 10
- **PF8-F8-SNIFF** (2026-12-24, open; low): readers that only look for ASCII markers in a profile's bytes keep `String::from_utf8_lossy` (`library_profiles.rs` `mentions`, `ui/src/main_window/backend/profile_files.rs` `is_old_layout_file`, `app/src/shell/info_calls/library.rs` the `<profile` head check, the converter's `converter/plan.rs` `text_of` and `converter/run.rs` `ids_from`): the four encodings read ASCII bytes alike, they take no text and write nothing, so the decoder changes no answer. The converter's own read (`converter/run.rs` `text_of`) refuses bytes that aren't UTF-8 (loud, nothing lost); a declared Latin-1 profile in the old layout is therefore refused by the converter, not converted (one-time code, OT-8).

page: 04
section: 11
- PF8-F8 (`pf8/f8`; Spec: 04 (new encoding statement), answer 13 a): `core/src/file_text/tests.rs` (6, the decoder alone: the declared encodings, ASCII, bad UTF-8 with or without a UTF-8 declaration, a clean file borrowed, the refusal's sentence, a stylesheet instruction and a declaration past 256 bytes, the closed-profile refusal); `app/src/profile_host/encoding_tests.rs` (9 through `ProfileHost::load`: F8's 5 plus a declared UTF-8 with a bad byte warns, ASCII opens, a declaration past 256 bytes and a stylesheet instruction); `core/src/library_profiles/tests.rs` (a declared Latin-1 profile is read with its characters; another declared encoding is refused naming it; a batch never writes back a closed profile whose read replaced characters, the others go on); `core/src/library_copy/tests/encoding.rs` (the same for `DiskProfiles`); `core/src/device_pack/xml_error/tests.rs` `a_refused_encoding_keeps_its_own_sentence_naming_it`; `app/src/shell/data_calls/profile_tests.rs` (the import answers `failed` naming a refused encoding; its answer's `load_warnings` says replaced characters); `app/src/test_mode/main_run/tests/encoding_window.rs` (new; the window's File › Load Profile… on the real path: the "Open Profile" notice has the sentence and the log says it once; a refused encoding is named in the window's error).

page: 13
section: 10
- **PF8-F8-IMPORT-ANSWER** (2026-12-24, open; for SPEC-ANSWERS): `profile.import`'s answer has a new `load_warnings` list (what the read of the file said, the replaced-characters sentence among them) beside `added`, `replaced`, `left_out` and `undo`; S69's answer fields and the API help name it once the new encoding statement is written.
