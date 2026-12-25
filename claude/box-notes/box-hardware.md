# Box (aibox) hardware and tools, checked 2026-12-23 ~12:55 PM Central

## Hardware
- CPU: AMD Ryzen 9 9950X3D, 16 cores / 32 threads.
- RAM: 59 GiB total, about 29.5 GB available now. New heavy work waits whenever less than 12 GB is free.
- GPU: NVIDIA RTX 5090, 32 GB. It is full right now (31.9 GB used by a local model). One model owns the card at a time, so no GPU work for this project.
- Disk: /srv/ai/z (Z:) has 1.1 TB free of 1.8 TB.
- OS: Ubuntu 26.04.1 LTS, kernel 7.0.0-48.

## Tools (installed 2026-12-23 ~12:50 PM Central on Stacie's "install what ever tools you need")
- git 2.53.0
- Rust: rustc 1.100.1, cargo 1.100.1 (rustup, stable, clippy and rustfmt), targets x86_64-unknown-linux-gnu and x86_64-pc-windows-msvc. The Windows target is installed, but checking it from Linux has no MSVC linker or Windows SDK, so expect only `cargo check` on pure-Rust crates to work. Linux `cargo test -p gremlin_core` is the second run.
- Python: uv 0.13.1; CPython 3.13 (uv-managed), plus 3.11, 3.12 and 3.14.
- ruff 0.17.8, pyright 1.1.414, pytest 9.0.2
- Qt 6.10.2 QML tools: /usr/lib/qt6/bin/qmllint and qmlformat

## Capacity
- Up to 3 helper agents at once (Stacie's cap). Text work (log triage, diff review, reading QML and Python) is light, so 3 parallel reviews are fine.
- Don't send: GPU jobs; builds needing Windows, MSVC or Qt; anything that needs E:; jobs over ~16 GB RAM; installs, pushes or network downloads without Stacie's word.

## Access
- I cannot see the PC's E: (or C:). Z: (/srv/ai/z) is the only shared place. Put the source a step needs under Z:\projects\program-plugins\src\<step>\.

## Right now I can do
- Read logs and write the cause, the file:line and a diff (exact when the source is on Z).
- Review diffs read-only (blocker / should-fix / nit).
- Check text and wording (wave 2), read QML and Python, and run pytest on pure-Python tests copied to Z.
- Now also: ruff, pyright, qmllint and Linux cargo test as a second check.
