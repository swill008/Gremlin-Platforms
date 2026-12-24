page: 04
section: 2
- PF8-F8 (2026-12-24, `pf8/f8`; Spec: 04 S26): `native/crates/app/src/profile_host/encoding.rs` (new) turns a profile file's bytes into text for `ProfileHost::read_pending`: the XML declaration's encoding is honoured (UTF-8, ISO-8859-1, Windows-1252); any other is refused (`ProfileLoadError::Refused`, naming it); with no declaration, bad UTF-8 is replaced and the profile opens with `CHARACTERS_REPLACED_SENTENCE` in its load warnings (`ProfileModel::add_load_warning`, new); a UTF-8 byte order mark is accepted silently. Tests in `profile_host/encoding_tests.rs`.

page: 04
section: 11
- PF8-F8 (`pf8/f8`; Spec: 04 S26): the 5 cases of `profile_host/encoding_tests.rs`: a Latin-1 profile with a declaration opens with its characters; a Windows-1252 one reads its curly quotes; bad UTF-8 with no declaration opens with the replaced-characters warning; a clean file, with or without a byte order mark, has none; an unsupported declared encoding is refused with its name. 4 fail on aa55c1796 (the clean-file case passes there by design, as the guard that nothing is warned for a clean file).

page: 04
section: 10
- **PF8-F8-SCEN** (2026-12-24, open; for the lead): `profile_host::tests::every_scenario_matches_the_python_record` (new_edit_save_load step 5, `tick`) fails with a different recovery-copy `xml_sha1` on aa55c1796 as well as with F8, so it is not from F8.
