# MERGE: env for cargo in the gripe-pass worktree (copied from tests_t9final.sh)
source /e/RustBuild/j3env.sh; export CARGO_TARGET_DIR=E:/RustBuild/j3
export RUSTUP_HOME='C:\Users\Stacie\.rustup' CARGO_HOME='C:\Users\Stacie\.cargo'
export PYTHONUNBUFFERED=1
L="python E:/RustBuild/wt/pf-trial2/tools/agent_log.py MERGE4"
cd /e/RustBuild/wt/pf9-gates2/native || exit 9
