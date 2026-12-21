# Golden samples: saved files other than the profile XML

Written by today's Python code (rust-port plan, decision 3a). The Rust program
must read these files, write files that mean the same, and reproduce the
fingerprint strings exactly. Layout (key order, indent, CRLF) may differ.

- `samples/` are kept by hand since 2026-12-21 (the generator `make_samples.py`
  and the Python program it ran are retired; the files are the Rust tests'
  expected results).
- `samples/`: `configuration.json`, `modules/` (stick and OSC module and
  device files), `history/` (JSON Lines, a profile snapshot; the unread picture was deleted 2026-12-21; pictures are named by
  its SHA-1), `library/` (library.json, two .gmap packs, and
  `*.members.json` listing each pack's member names and contents),
  `recovery/`, `api/endpoint.json`, `drivers/` (job, result, lost, pending
  files), `devices.json`, and `fingerprints.json`.
- `.gitattributes` keeps the sample bytes as written (no line-end changes).
- Quirk: configuration.json and module files are written with CRLF on Windows
  (the text writer uses `os.linesep`); `device.json` and library.json are LF.
