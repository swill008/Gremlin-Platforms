# REVIEW-OSERR2: second 22 a error-text wave, 2026-12-21 (Opus, read-only)

Reviewed 96560de94, 8acb5de1f (callers B/C), cfd02f7d8, 3ce58b311, 760709339 (fix-up, D, E), b09fa16e8 (oserr-core).
Build breakers: device_reset.rs:657 `.into_owned()` on String; xbox_setup.rs:105 GremlinError passed to plain_reason
(both fixed by the lead, 64d5544e7); three rustfmt overruns (device_reset.rs:702, osc_net/sender.rs:205, history tests).
Behaviour: pack_read NotFound gave Rust's "entity not found" (fixed b301d81d1); every failed OSC send logged unkeyed
(FIX-OSERR-ACT); setting kind words "needs text but got text" (FIX-OSERR-CORE e07cf8e9a); save_failure wording differed
from plain_reason (WRITEPROB-ONE a8c59ef3d routes it through plain_reason); busy decided from the error: a vanished file
read as damaged (FIX-OSERR-CORE); HRESULT over i32::MAX read as "completed successfully" (FIX-OSERR-ACT); gremlin-ctl lost
the path, zip-folder wording (FIX-OSERR-ACT). Merge hazards: device_map/options/tests.rs vs merge-pyerr; 13-control-api.md.
Fine: PackStore::damage_state implementors, ModuleSource.busy constructors, deleted helpers unused, signatures, sizes.
