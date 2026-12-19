# Handover: program plugins (2026-12-19, about 06:00)

Branch `plan/program-plugins`, worktree `E:\\RustBuild\\wt\\plugins-study`, cut from rust-port ee275c790. Local only, not pushed, not merged. Documents only: no program code, no spec change.

## State
- A feature the user wants built LATER ("lets save that a feature we will implement"). Do NOT start: "dont start the actual build until I approve it".
- Read in this order, all in `claude/plans/2026-12-19-program-plugins/`: DESIGN.md (the design), code/README.md (code study: six corrections, risks, build order), STUDY.md (the user's words and sources), drawings/ (8, open in a browser).
- One question open (hat directions for a button, in code/README.md). Don't raise it until the user comes back to this feature.

## To do with it
1. Merge the branch into rust-port after the Library configurations batch. `claude/plans/README.md` and `claude/timings.md` got a line each here; expect easy conflicts there.
2. To-do 205 (PROGRAM-PLUGINS) was written on `cfg/base`, not here: after the merge set it to "will be built, waits for the user's go" and point it to DESIGN.md.
3. On the user's word: the in-game checks, the spec (map page 15), then step 1.

## The other work going on
The Library configurations build belongs to the original session (branch `cfg/base`, worktrees `E:\\RustBuild\\wt\\cfg-*`); its own handover is `claude/plans/handover-2026-12-18-sharing-devices.md`, section BUILDING.
