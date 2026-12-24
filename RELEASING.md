# Releasing Gremlin-Platforms

Releases are made by hand, one step at a time. The release goes public in step 8, when you run the release workflow with **Publish** selected, so check everything before that.

1. **Bump the version.** Change it in `version.json`, the one place the program, the installer, the release workflow and `tools/release_body.py` read it.
2. **Write the notes.** Turn the draft in `release-notes/` (`DRAFT-next.md`) into `release-notes/<version>.md` (for example `release-notes/2.0.1.md`). The first line has to be `## What's new in <version>`, followed by a short summary paragraph and the `### ✨ New Features`, `### 🔧 Improvements`, `### 🔄 Changed` and `### 🐛 Fixes` sections that the release needs. Write every line as a full, friendly sentence with the bold name first. Keep the heading marks of those sections at `###`, because the What's New window and the Update window end a version's notes at the next `#` or `##` heading.
3. **Check the program map.** Do the full map check from `.claude/CLAUDE.md` (counts, known gaps, anything stale) and list the open "One-time code" entries in `claude/todo.md` for the person releasing.
4. **Build and package.** Run `python tools/package_native.py --out dist/gremlin_platforms --pdb-dir dist/pdb`. It builds the four programs with cargo, deploys Qt, adds the Python, data and drivers, writes `program-files.txt` and checks the whole folder.
5. **Build the installer.** Run `python tools/fetch_drivers.py`, then `installer\build_installer.ps1`. The installer takes its version from `version.json`.
6. **Install and test on the PC.** Install the new Setup on the PC, start the program, and test the changes of this release in the real program, for example with `gremlin-ctl`. The What's New window should show the new notes.
7. **Push and wait for CI.** Push to the repository and wait until the CI workflow on the Actions page is green.
8. **Run the release workflow by hand.** From the Actions page, run **Release EXE installer** with **Publish** selected. It reads the version from `version.json`, builds the program, the portable zip and the installer, scans them with Windows Defender, builds the release text from `release-notes/<version>.md` plus a "How to install" section, and publishes the release. It stops before building when the notes file is missing. Run it with **Publish** off first if you want to look at the files without publishing; they are kept as a workflow artifact.
9. **Check the published release.** Open it on the Releases page and check that the notes read well and that the Setup exe and the zip carry this version in their names.
10. **Prepare the next draft.** Start a new `release-notes/DRAFT-next.md` for the release after this one. The notes of finished versions stay in `release-notes/`, because the What's New window reads them without a network.

The installer and the zip are not code-signed, so Windows SmartScreen may warn on first run. The release text says so.

Never publish a release whose files carry another version. Installed copies would update to the same version again and again.
