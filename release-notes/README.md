# Release notes

Each version's notes live here as `<version>.md` (decision D-REL-NOTES-FILES),
e.g. `1.0.27.md`. The file starts with `## What's new in <version>`, then a short
summary paragraph, then icon sections as needed (decision D-REL-RECOMP-STYLE):
`### ✨ New Features`, `### 🔧 Improvements`, `### 🔄 Changed` and `### 🐛 Fixes`.
Every line is a full sentence with the bold name first. The sections use `###`:
the What's New window ends a version's notes at the next `#` or `##` heading.
Versions up to 1.1.3 keep the older `### New` / `### Changed` / `### Fixed` form.

The next release's lines are drafted in `DRAFT-next.md` (not a version, so the
program ignores it). `RELEASING.md` at the repo root has the release steps.

A release needs its file. The release workflow
(`.github/workflows/release-exe.yml`) runs `tools/release_body.py <version>`
before building; it stops when the file for the version in `version.json` is
missing or doesn't start with that heading. The release text on GitHub is the
file followed by a "How to install" section. `test/unit/test_release_notes.py`
also fails when `version.json` names a version without a file here.

When a version is released, add the line `Released <YYYY-MM-DD>` (the date
of its release tag) right after the heading, e.g. `Released 2026-12-06`
(01 S203f). The What's New window shows that date beside the version; a
file without the line shows no date. `tools/release_body.py` leaves the line
out of the GitHub release text, because GitHub shows the release's own date.
