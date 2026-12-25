#!/bin/bash
# POSTBUILD runner: the lead's checks after the tour build's ONE release build
# (bash /e/RustBuild/stage2-build.sh -> E:\RustBuild\stage1-trial2-deploy\app and \res).
# Usage:  bash postbuild.sh [--dry-run] [--only N[,N...]]
#   --dry-run  print every command, run nothing, start nothing.
#   --only     run just those step numbers (1-8, 7b).
# One step at a time (one load at a time). Each step: hard time limit (timeout, then kill after 30 s),
# its own log under postbuild/, a PASS / FAIL / TIMEOUT line, summary table at the end.
# Every command is piped through tools/agent_log.py lead with PYTHONUNBUFFERED=1 (pytest steps run with -v:
# run_tests.py starts pytest with -v itself).
#
# SCREEN: no step can put a window on the main OLED screen. Steps 2, 3, 4, 5, 6, 7 start the program
# only through test/behaviour/harness.py or open_every_window.py, both of which set QT_QPA_PLATFORM=offscreen
# and refuse to run without platforms/qoffscreen.dll. Step 1 (window_audit.rs) is the same, off-screen.
# Nothing here starts the INSTALLED program; the user's real program must not be open (second-copy check
# makes the behaviour tests skip, and the script warns first). Temp profiles: every test program gets its own
# fresh USERPROFILE under E:/RustBuild/tmp (harness / open_every_window.py); steps 3 and 5 also run with
# USERPROFILE set to a temp folder. No step copies a configuration.json, so no data path needs repointing;
# the picture compare and the harness build their own profile (memory: test copies repoint data paths).
#
# LIMITS (about twice the earlier time; claude/timings.md rows quoted):
#  1 window audit      1800 s: 2026-12-21 "window audit ... 15 min (7 min test compile)" -> ~30 min.
#  2 open every window  960 s: no timing row; the script's own hard limit is 480 s, outer = 2x that.
#  3 parity_ui         1200 s: 2026-12-19 "Full window suite ... 7.5-9.5 min" -> ~19 min. (Note: run_tests
#                              splits only test/unit by --parts; --parts 3 is passed as the handover asks.)
#  4 future_calls       300 s: no timing row (behaviour README: ~4 s start + ~2 s per test); rough guess.
#  5 unit suite         600 s: 2026-12-23 "Python unit suite ... 3 min" and 2026-12-20 "2 min 14 s" -> ~6-10 min.
#  6 control api ref    300 s: no timing row (program start ~4 s + help call); rough guess.
#  7 picture compare    900 s: 2026-12-21 "Picture compare shots 2 min", 2026-12-22 NT-PICS "15 min" (agent,
#                              six pictures, incl. its own setup) -> 15 min for the tour subset.
#  7b picture compare    420 s: Binding Flow (stage1 mode: test_piccmp_stage1 + test_piccmp_t9; pairs-s2, -s2b, -t9).
#     (Binding Flow)           First timing row: PICFIX smoke on t9g-deploy 2026-12-24 18:19:52-18:22:39 = 167 s
#                              (stage1 module 89 s, t9 module 58 s, verdict + sheets 20 s); on trial 9 the NEEDS T9
#                              recipes run to the end instead of stopping early, so ~2.5x that, not 2x.
# Steps 7 and 7b give a STRICT verdict (PICFIX 2026-12-24): run_picture_compare.sh exits 1 on a module that fails or
# skips, a missing or stale shot, or a missing approved picture, and prints "PICCMP VERDICT <mode>: PASS|FAIL ...";
# differences listed in pictures/EXPECTED-DIFFS.md are not failures (they are judged by eye on the sheets and noted
# per pair in <out>/sheets/VERDICT.md). The summary repeats the verdict lines.
# PICTURE STANDARD (PICFIX2 2026-12-24; the user ~18:35 "the current images of the program will be the standard";
# question 50 a "agreed" ~18:40: "the install pauses and you get a side-by-side of each difference, with live areas
# masked; what you accept becomes the new standard; what you reject goes on the fix list"): steps 7 and 7b compare
# every shot with E:/RustBuild/picture-standard (the drawn pictures are retired). Their exit codes:
#   0 PASS, 1 FAIL, 3 PAUSE (shots differ from the standard or are new), 4 NEW-STANDARD (no standard yet: the
#   first trial 9 run). A PAUSE or NEW-STANDARD step is not a failure but STOPS THE INSTALL: the user looks at the
#   side-by-sides / contact sheets, the lead runs pictures/piccmp_standard.py accept/reject with the user's words,
#   then re-judges without shooting (bash pictures/run_picture_compare.sh <deploy> <mode> --rerun <out>) until the
#   gate (pictures/picture_gate.sh <deploy>) passes.
# This script's exit code: 1 any FAIL/TIMEOUT; else 3 any picture PAUSE; else 4 any NEW-STANDARD; else 0.
# Overrides for the smoke only (each is printed): DEPLOY, POSTBUILD_LOGS, PICCMP_STANDARD (a throwaway standard), PICCMP_EXTRA
# (extra arguments for step 7b, e.g. "--rerun <out>"; never "--allow-needs" on the trial 9 run).
set -u
DRY=0; ONLY=""
while [ $# -gt 0 ]; do case "$1" in
  --dry-run) DRY=1;; --only) shift; ONLY=",$1,";; *) echo "unknown arg $1"; exit 2;; esac; shift; done

REPO=${WT:-/e/RustBuild/wt/pf9-t9final}
S=/e/Claude/claude/s/386170182178/scratchpad
LOGS=${POSTBUILD_LOGS:-$S/postbuild-s1-trial9}   # POSTBUILD_LOGS: smoke only (keeps the real log folder clean)
DEPLOY=${DEPLOY:-E:/RustBuild/stage1-trial9-deploy}
export PICCMP_STANDARD=${PICCMP_STANDARD:-E:/RustBuild/picture-standard}
PICCMP_EXTRA=${PICCMP_EXTRA:-}
PY=/c/Users/Stacie/AppData/Local/pypoetry/Cache/virtualenvs/joystickgremlin-4UY8FelE-py3.13/Scripts/python.exe
TMPB=E:/RustBuild/tmp
mkdir -p "$LOGS"
cd "$REPO" || { echo "no repo $REPO"; exit 2; }

export PICCMP_BUILD="${PICCMP_BUILD:-$(basename "$DEPLOY") $(git -C "$REPO" rev-parse --short HEAD 2>/dev/null)}"
echo "POSTBUILD start $(date +%H:%M) dry=$DRY repo=$REPO deploy=$DEPLOY standard=$PICCMP_STANDARD build=$PICCMP_BUILD logs=$LOGS"
[ -n "$PICCMP_EXTRA" ] && echo "POSTBUILD WARNING: PICCMP_EXTRA='$PICCMP_EXTRA' is set (smoke only; never on the trial 9 run)"

# --- preflight (read-only) ---
if [ $DRY -eq 0 ]; then
  [ -f "$DEPLOY/app/gremlin_app.exe" ] || { echo "ABORT: $DEPLOY/app/gremlin_app.exe missing (run stage2-build.sh first)"; exit 2; }
  [ -f "$DEPLOY/res/qml/Main.qml" ] || { echo "ABORT: $DEPLOY/res/qml/Main.qml missing"; exit 2; }
  if tasklist 2>/dev/null | grep -qi "gremlin_app.exe"; then
    echo "ABORT: a gremlin_app.exe is running (the user's program?). Close it first; behaviour tests would skip. Not killed."; exit 2
  fi
fi

declare -a NAMES RESULTS SECS
# step N "name" limit_s logfile -- command...   (command runs in a subshell of this script's environment)
step() {
  local n="$1" name="$2" limit="$3" log="$LOGS/$4"; shift 4
  if [ -n "$ONLY" ] && [[ "$ONLY" != *",$n,"* ]]; then return; fi
  local cmd="$*"
  echo "=== STEP $n: $name (limit ${limit}s) -> $log"
  echo "    CMD: $cmd"
  if [ $DRY -eq 1 ]; then NAMES+=("$n $name"); RESULTS+=("DRY"); SECS+=("-"); return; fi
  local t0=$SECONDS rc
  : > "$log"
  ( set -o pipefail
    PYTHONUNBUFFERED=1 timeout -k 30 "$limit" bash -c "$cmd" 2>&1 | tee "$log" | PYTHONUNBUFFERED=1 "$PY" tools/agent_log.py lead
    exit "${PIPESTATUS[0]}" )
  rc=$?
  local res=PASS
  if [ $rc -eq 124 ] || [ $rc -eq 137 ]; then res=TIMEOUT
  elif [ -n "${PICSTEP:-}" ] && [ $rc -eq 3 ]; then res=PAUSE          # picture steps only (pytest uses 3 and 4 too)
  elif [ -n "${PICSTEP:-}" ] && [ $rc -eq 4 ]; then res=NEW-STANDARD
  elif [ $rc -ne 0 ]; then res=FAIL; fi
  # a step may declare extra failure patterns in $EXTRA_FAIL (grep -E on its log)
  if [ "$res" != TIMEOUT ] && [ -n "${EXTRA_FAIL:-}" ] && grep -qE "$EXTRA_FAIL" "$log"; then res="FAIL(log)"; fi
  NAMES+=("$n $name"); RESULTS+=("$res"); SECS+=("$((SECONDS - t0))")
  echo "=== STEP $n $res rc=$rc in $((SECONDS - t0)) s"
  if [ "$res" = TIMEOUT ]; then
    echo "    NOTE: timeout ends only the direct child; check for leftover gremlin_app.exe / python (not killed here):"
    tasklist 2>/dev/null | grep -i -E "gremlin_app|gremlin_helper" || echo "    none left"
  fi
}

LOGPY="\"$PY\" tools/agent_log.py lead"

# 1. window audit (cargo test; compiles the test profile, then drives the DEPLOYED exe off-screen)
step 1 "window audit tests" 1800 01-window-audit.log \
  "source /e/RustBuild/j3env.sh; export GREMLIN_WINDOW_AUDIT_EXE=$DEPLOY/app/gremlin_app.exe GREMLIN_RESOURCE_DIR=$DEPLOY/res GREMLIN_WINDOW_AUDIT_REQUIRE=1 GREMLIN_WINDOW_AUDIT_OUT=$TMPB/postbuild-window-audit RUSTUP_HOME='C:\\Users\\Stacie\\.rustup' CARGO_HOME='C:\\Users\\Stacie\\.cargo'; mkdir -p $TMPB/postbuild-window-audit; cd native && cargo test --offline -p gremlin_app --features qt --test window_audit -- --nocapture --test-threads=1"

# 2. open every window (off-screen, own temp USERPROFILE, own evidence folder)
step 2 "open every window" 960 02-open-every-window.log \
  "source /e/RustBuild/j3env.sh; \"$PY\" $S/windows/open_every_window.py --deploy $DEPLOY --repo $REPO --limit 480 --out $TMPB/postbuild-open-windows"

# 3. parity_ui suite, 3 parts, temp USERPROFILE
step 3 "parity_ui suite (--parts 3)" 1200 03-parity-ui.log \
  "source /e/RustBuild/j3env.sh; mkdir -p $TMPB/parity-home; export USERPROFILE=$TMPB/parity-home HOME=$TMPB/parity-home TMP=$TMPB TEMP=$TMPB GREMLIN_TEST_PART_LIMIT=1200 GREMLIN_BEHAVIOUR_PROGRAM=$DEPLOY/app/gremlin_app.exe GREMLIN_RESOURCE_DIR=$DEPLOY/res; \"$PY\" test/run_tests.py test/parity_ui --parts 3"

# 4. behaviour test test/behaviour/test_future_calls.py against the deployed exe
step 4 "behaviour test_future_calls" 300 04-future-calls.log \
  "mkdir -p $TMPB/behaviour-home; export USERPROFILE=$TMPB/behaviour-home HOME=$TMPB/behaviour-home TMP=$TMPB TEMP=$TMPB GREMLIN_BEHAVIOUR_PROGRAM=$DEPLOY/app/gremlin_app.exe GREMLIN_RESOURCE_DIR=$DEPLOY/res; \"$PY\" test/run_tests.py test/behaviour/test_future_calls.py"

# 5. unit suite, temp USERPROFILE; rustup/cargo homes exported for the two licence tests
step 5 "unit suite" 600 05-unit.log \
  "source /e/RustBuild/j3env.sh; mkdir -p $TMPB/unit-home; export USERPROFILE=$TMPB/unit-home HOME=$TMPB/unit-home TMP=$TMPB TEMP=$TMPB GREMLIN_TEST_PART_LIMIT=1200 RUSTUP_HOME='C:\\Users\\Stacie\\.rustup' CARGO_HOME='C:\\Users\\Stacie\\.cargo'; \"$PY\" test/run_tests.py test/unit"

# 6. control API reference refresh; says which files changed (sha256 before/after)
step 6 "control_api_reference --refresh" 300 06-control-api-reference.log \
  "export TMP=$TMPB TEMP=$TMPB GREMLIN_BEHAVIOUR_PROGRAM=$DEPLOY/app/gremlin_app.exe GREMLIN_RESOURCE_DIR=$DEPLOY/res; F='claude/control-api-help.json claude/control-api-reference.md'; before=\$(sha256sum \$F); \"$PY\" tools/control_api_reference.py --refresh; rc=\$?; after=\$(sha256sum \$F); for f in \$F; do if [ \"\$(echo \"\$before\" | grep \" \$f\\\$\")\" = \"\$(echo \"\$after\" | grep \" \$f\\\$\")\" ]; then echo \"UNCHANGED: \$f\"; else echo \"CHANGED:   \$f\"; fi; done; exit \$rc"

# 7. picture compare, tour subset. Strict: the script's exit code is the verdict (piccmp_verdict.py; no || true);
#    the log check below is a second guard on the verdict line.
PICSTEP=1 EXTRA_FAIL='PICCMP VERDICT [a-z0-9]+: FAIL' \
step 7 "picture compare (tour)" 900 07-picture-compare.log \
  "bash $S/pictures/run_picture_compare.sh $DEPLOY tour"

# 7b. picture compare, Binding Flow (stage1 mode): Stage 1 pictures 01-05, 07, 12, 13 (pairs-s2 + s2b), Stage 2
#     pictures 09, 10, 11 and the approved no-bands mock-1 / mock-2 plus shots for the user's eyes (pairs-t9).
#     Pictures 06 and 08 stay out (Stage 3). No --allow-needs here: on trial 9 every NEEDS T9 recipe is strict.
#     Its own new OUT folder per run (E:/RustBuild/tmp/piccmp-flow-<deploy>-<time>; the verdict line names it).
PICSTEP=1 EXTRA_FAIL='PICCMP VERDICT [a-z0-9]+: FAIL' \
step 7b "picture compare (Binding Flow)" 420 07b-picture-compare-flow.log \
  "bash $S/pictures/run_picture_compare.sh $DEPLOY stage1 $PICCMP_EXTRA"

# 8. the behaviour suite (incl. the trial 9 end-to-end files: frames, grid, no bands, Show Only a Mode, central gates), temp USERPROFILE
step 8 "behaviour suite" 1200 08-behaviour.log \
  "source /e/RustBuild/j3env.sh; mkdir -p $TMPB/beh9-home; export USERPROFILE=$TMPB/beh9-home HOME=$TMPB/beh9-home TMP=$TMPB TEMP=$TMPB GREMLIN_TEST_PART_LIMIT=900 GREMLIN_BEHAVIOUR_PROGRAM=$DEPLOY/app/gremlin_app.exe GREMLIN_RESOURCE_DIR=$DEPLOY/res; \"$PY\" -m pytest test/behaviour -q -p no:cacheprovider"

# --- summary ---
echo
echo "POSTBUILD summary (end $(date +%H:%M))"
printf '%-4s %-34s %-10s %s\n' "No" "Step" "Result" "Seconds"
for i in "${!NAMES[@]}"; do printf '%-4s %-34s %-10s %s\n' "${NAMES[$i]%% *}" "${NAMES[$i]#* }" "${RESULTS[$i]}" "${SECS[$i]}"; done
echo "Picture compare verdicts (steps 7, 7b):"
grep -h "PICCMP VERDICT" "$LOGS"/07-picture-compare.log "$LOGS"/07b-picture-compare-flow.log 2>/dev/null | sed 's/^/  /' || true
grep -h -c "PICCMP FAIL" "$LOGS"/07-picture-compare.log "$LOGS"/07b-picture-compare-flow.log 2>/dev/null | paste -sd' ' | sed 's/^/  PICCMP FAIL lines (7, 7b): /' || true
grep -h -E "^PICCMP (PAUSE|NEW-STANDARD):" "$LOGS"/07-picture-compare.log "$LOGS"/07b-picture-compare-flow.log 2>/dev/null | sed 's/^/  /' || true
echo "Logs: $LOGS   (live: $REPO/.agent-logs/lead.log)"
fail=0; pause=0; new=0
for r in "${RESULTS[@]}"; do case "$r" in PASS|DRY) ;; PAUSE) pause=1;; NEW-STANDARD) new=1;; *) fail=1;; esac; done
if [ $fail -eq 1 ]; then exit 1; fi
if [ $pause -eq 1 ] || [ $new -eq 1 ]; then
  echo "POSTBUILD STOP: picture $( [ $pause -eq 1 ] && echo PAUSE || echo NEW-STANDARD ): stop and ask the user before"\
       "any install (side-by-sides / contact sheets above; accept or reject with piccmp_standard.py, then --rerun)"
  [ $pause -eq 1 ] && exit 3; exit 4
fi
exit 0
