# reference/python

The old Python program was retired on 2026-12-21 (user decision: it is no
longer used or maintained; D-RUST-J-PY-SOURCES). Only what a kept test still
reads stays here, and nothing in it is maintained:

- `gremlin/drivers.py`, `driver_jobs.py`, `axis_names.py` (and `__init__.py`):
  read by `test/unit/test_installer_drivers.py`, which checks the installer
  script against them.
- `action_plugins/*/__init__.py`: read as text by two Rust tests
  (`native/crates/actions/src/validity.rs` and `tests/registry.rs`) to list the
  action tags and names.

Remove each group when its test goes.
