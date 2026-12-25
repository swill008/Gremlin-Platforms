# MERGE: env for cargo in the gripe-pass worktree (copied from tests_t9final.sh)
source /e/RustBuild/j3env.sh; export CARGO_TARGET_DIR=E:/RustBuild/j3
export RUSTUP_HOME='C:\Users\Stacie\.rustup' CARGO_HOME='C:\Users\Stacie\.cargo'
export PYTHONUNBUFFERED=1
L="python E:/RustBuild/wt/pf-trial2/tools/agent_log.py MERGE"
cd /e/RustBuild/wt/pf9-t9gripe/native || exit 9
