# Trial 9 (Stage 2, the full product): release build of the FINAL trial 9 branch and its program folder.
# WT = the final trial 9 worktree (set when the last merge is done), TD = the warm build folder.
WT=${WT:-/e/RustBuild/wt/pf9-t9final}; TD=${TD:-E:/RustBuild/j3}
source /e/RustBuild/j3env.sh; export CARGO_TARGET_DIR=$TD; cd "$WT/native" || exit 9
PY=/c/Users/Stacie/AppData/Local/pypoetry/Cache/virtualenvs/joystickgremlin-4UY8FelE-py3.13/Scripts/python.exe
touch crates/core/src/lib.rs
echo "trial 9 build of $(git -C "$WT" rev-parse --short HEAD) in $TD  $(date +%H:%M)"
cargo build --release --offline -p gremlin_app -p gremlin_input_tester -p gremlin_helper -p gremlin_ctl -p gremlin_plugin_elite -p gremlin_plugin_example --features gremlin_app/qt,gremlin_input_tester/qt > /e/RustBuild/tmp/stage1-trial9-build.log 2>&1
rc=$?
grep -vE "Compiling" /e/RustBuild/tmp/stage1-trial9-build.log | tail -40
if [ $rc -ne 0 ]; then echo "BUILD FAILED (rc=$rc): nothing deployed"; date +%H:%M; exit $rc; fi
cd ..; "$PY" tools/deploy_batch.py --target-dir $TD/release --out E:/RustBuild/stage1-trial9-deploy/app --res E:/RustBuild/stage1-trial9-deploy/res --repo "$WT" | tail -8; date +%H:%M
