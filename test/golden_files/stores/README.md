# Golden samples: saved files other than the profile XML

Written by today's Python code (rust-port plan, decision 3a). The Rust program
must read these files, write files that mean the same, and reproduce the
fingerprint strings exactly. Layout (key order, indent, CRLF) may differ.

- `make_samples.py` regenerates `samples/` (run with a temp USERPROFILE, see
  its docstring). The same code runs inside `test/unit/test_golden_stores.py`.
- `samples/`: `configuration.json`, `modules/` (stick and OSC module and
  device files), `history/` (JSON Lines, a profile snapshot, a picture named by
  its SHA-1), `library/` (library.json, two .gmap packs, and
  `*.members.json` listing each pack's member names and contents),
  `recovery/`, `api/endpoint.json`, `drivers/` (job, result, lost, pending
  files), `devices.json`, and `fingerprints.json`.
- `.gitattributes` keeps the sample bytes as written (no line-end changes).
- Quirk: configuration.json and module files are written with CRLF on Windows
  (the text writer uses `os.linesep`); `device.json` and library.json are LF.
