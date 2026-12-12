# Temporary code in the Rust port

Rule: `.claude/CLAUDE.md` "Temporary code has a removal plan". One row per `TEMP (TMP-n)` comment.
(The H25 part b rows are TMP-251 to TMP-258; if this file already exists on main, merge the rows.)

| Ref | What it is | Files | Removed at | Status |
|---|---|---|---|---|
| TMP-251 | `DeviceModuleMarker`: keeps the QML module `Gremlin.Device` registered | `gremlin/ui/device.py` | when the 41 QML files stop importing `Gremlin.Device` (J3 at the latest) | open |
| TMP-252 | The Python face of the Rust `Backend` (`_Relay`, `_SignalProxy`, state shims) | `gremlin/ui/backend.py` | J3 (the Rust app owns profile, configuration, Run) | open |
| TMP-253 | `BackendHost`: what the Rust Backend calls out to in Python | `gremlin/ui/backend_host.py` | J3 | open |
| TMP-254 | The Python face of the Rust `UIState` | `gremlin/ui/ui_state.py` | J3 | open |
| TMP-255 | The Python face of the Rust `InputIdentifier` | `gremlin/ui/input_identifier.py` | J3 | open |
| TMP-256 | Python facts and signal forwarding behind the Rust device models | `gremlin/ui/device_models.py` | J3 | open |
| TMP-257 | `wrap` / `adopt` of Rust objects made from Python | `gremlin/ui/rust_objects.py` | J3 | open |
| TMP-258 | Test shim: the real Backend with stand-ins | `test/unit/backend_fakes.py` | J3 | open |

Frozen test reference (stays until the user says so): `test/unit/frozen_backend.py`,
`test/unit/frozen_input_identifier.py`.
