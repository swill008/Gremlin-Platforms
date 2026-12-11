# Golden files

Saved files written by today's Python program, kept so the Rust port can be
proved to read and write the same MEANING (user decision 3a in
`claude/plans/rust-port.md`: same meaning of saved files and the exact
fingerprint recipes; the layout may differ).

| Folder | Holds | Made by | Tested by |
|---|---|---|---|
| `profile/` | profile XML files | `profile/make_samples.py` | `test/unit/test_golden_profile.py` |
| `stores/` | store files (JSON, XML) | see its own notes | `test/unit/test_golden_stores.py` |
| `script_api.json` | the interface user scripts use: `gremlin.user_script` and the modules scripts import (names, signatures, defaults, class members); the Rust-hosted `gremlin` package must offer it | `python test/unit/test_golden_script_api.py --update` (temporary USERPROFILE) | `test/unit/test_golden_script_api.py` |
| `driver_abi.json` | the driver binary interface as the Python code declares it: dill, vJoy, ViGEm and SendInput structures (size, alignment, field offsets), DLL functions and callbacks (64-bit); the Rust declarations must match | `python test/golden_files/make_driver_abi.py` | `test/unit/test_golden_driver_abi.py` |
| `pipe_wire_handshake.json` | gremlin-pipe 1 handshake vectors: for a fixed key and fixed nonces, the HMAC input texts, the client and server MACs (links `control` and `helper`) and the exact encoded bytes of every handshake frame; the Rust pipe module must produce the same bytes | `python test/unit/test_pipe_wire.py --update` | `test/unit/test_pipe_wire.py` |
| `axis_math.json` | the pure axis math: deadzone, Piecewise Linear and Cubic Spline curves, Response Curve (deadzone then curve), Axis Sensitivity (and its clamps), Dual Axis Deadzone, Merge Axis operations, Split Axis; inputs and the Python results (Dual Axis Deadzone's math is copied from its functor) | `python test/golden_files/make_axis_math.py` (temporary USERPROFILE) | `native/crates/actions/src/math.rs` tests (1e-12) |

`compare.py` is the shared check: `same_xml(a_path, b_path)` and
`same_json(a, b)` return a list of differences (empty when the two mean the
same). It ignores indentation, header form, attribute order, JSON key order
and `1` against `1.0`; it does not ignore element order, attribute values or
text.

## Profile samples (`profile/`)

- `actions_all.xml`: every built-in action that a profile can save (27 types;
  `reference` is an editor placeholder and is never written) with non-default
  settings, nested containers, four modes with parents, an axis button map,
  float text in Python `str()` form (`1e-05`, `0.30000000000000004`,
  `1e+16`, `inf`), `True`/`False`, text that needs escaping.
- `devices_mixed.xml`: a stick, a throttle, pedals, the keyboard and the
  Logical Device, axis-as-button and hat-as-button virtual buttons, the
  device list, and scripts with variables (bool, float incl. `inf`, int,
  keyboard, mode, selection, string).
- `raw_xml.xml`: an action of a type this program doesn't have and macro
  steps it can't read, kept as raw XML.
- `empty.xml`: a new profile.

Not in the samples: script variables of type physical-input, vJoy,
Logical Device and OSC (they need devices or module files; their XML is
covered by the program's own tests), and a Cubic Bezier response curve.

## Regenerate

Only when the program's file format changes on purpose (spec change):

    python test/golden_files/profile/make_samples.py

It sets a temporary `USERPROFILE`, uses the fake joystick/vJoy driver (never
real vJoy) and writes the samples again (ids are fixed, so
a re-run gives the same bytes).

## What the Rust program must pass

Check 1, MEANING (`test_load_then_save_keeps_the_meaning`): load each sample,
save it, and `compare.same_xml(sample, saved)` is empty. Layout is free.

Check 2, BYTES (`test_python_writer_reproduces_the_sample_bytes`) pins
today's Python layout (`minidom.toprettyxml`). The Rust program is NOT held to
it.

Known writer quirk Q1: raw XML kept as it was (`raw_xml.xml`) gains two blank
indented lines per tag on every save, so its byte check is `xfail(strict)`.
The Rust program should keep raw XML without that growth; the meaning check
passes either way.
