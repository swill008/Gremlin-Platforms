# Sharing devices: every fault and its fix (2.0.6, 2026-12-18)
Numbers are those of REPORT.md. Test = `test/parity_ui/test_share_devices.py` unless another is named; it runs the real program as two PCs with simulated sticks. Not tried between two real PCs.

| No. | Fault | Fix | Proof |
|---|---|---|---|
| 1 | The same stick model became a second stick "(2)" | Onto an existing device is chosen with the one stick of that name; two of that name: the user chooses (08 S59a) | test_1, test_2 |
| 2 | Imported before plugging in: buttons did nothing | "Apply the imported setup?" once, moves setup and bindings (03 S153) | test_3a, test_3b |
| 3 | Restore left out the bindings | Into the open profile, and said (10 S48). Only for a setup of that very stick; somebody else's goes by Copy (10 S35, S70) | test_5 |
| 4 | The Library's Copy didn't warn or help | The same plan, links, Create and Send them to as Import; full Undo and Redo (10 S69, S41) | test_4 |
| 5 | Arguments of a program weren't shown | Shown, with Link… (08 S132, S137) | test_1 |
| 6 | Network addresses and typed keys weren't shown | Shown (08 S139) | test_1, core `share_in_tests.rs` |
| 7 | The Library's export held a second copy of the folder | Left out (10 S14) | test_both_exports |
| 8 | A path with the Windows user name could stay | `<user>`, `<profiles>` (08 S138) | test_both_exports, core `share_file_tests.rs` |
| 9 | Photos kept hidden details | Removed byte by byte (08 S138) | core `image_details_tests.rs` |
| 10 | Two people's sticks under one Library device | Known by the id in the file; Remove from Library never takes a folder by name (10 S70) | test_7 |
| 11 | vJoy controls that aren't here weren't named | Named (08 S139) | core `share_in_tests.rs` |
| 12 | No hard read limit for a zip | Reads are capped, too many entries refused | core `stores_limits_tests.rs` (zip 9.9.0 already refused a dishonest size) |
| 13 | Copy during a Run changed half | Refused as a whole, also Restore, Swap and Change vJoy Output (10 S71) | test_6 |

Added on the user's word: sounds live in the device's folder and travel (03 S152, 05 S183); programs and profiles are linked, never copied (05 S184), with Health's Not linked (01 S208), test_8.

Found while building, also in 2.0.5: a Logical Device input added or imported while the program was open did nothing until a restart (page 04, LOGICAL-STALE-ENGINE), test_9.

## Known, left as it is
- The import question still lists everything that gets replaced above the programs (08 S64), so they can need a scroll; picture 2 had a short summary.
- A user's own exported file, imported again, has its programs unlinked.
- The Device Library shows the start of the id behind a name that two devices share ("[7E570003]").
