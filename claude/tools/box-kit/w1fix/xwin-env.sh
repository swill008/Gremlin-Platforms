# Source this before cargo xwin on the box: `source /var/tmp/aibox-scratch/master/w1fix/xwin-env.sh <fixer-name>`
XW=/var/tmp/aibox-scratch/master/xwin
export PATH="$HOME/.cargo/bin:$PATH"
export XWIN_CACHE_DIR=$XW/cache XWIN_ARCH=x86_64 XWIN_ACCEPT_LICENSE=1
export RC=llvm-rc CARGO_BUILD_JOBS=8
export CARGO_TARGET_DIR=/var/tmp/aibox-scratch/master/w1fix/${1:?fixer name}/target
export WINEPREFIX=$XW/wineprefix WINEDEBUG=-all WINEDLLOVERRIDES="mscoree,mshtml="
# Run cargo pinned off the VM's CPUs: taskset -c 8-15,24-31 cargo xwin check --locked -p gremlin_core --target x86_64-pc-windows-msvc

# Guard (2026-12-24, after slips): the box's system python must never run in a helper's shell. uv only (/opt/uv-python).
python3() { echo "REFUSED: never the system python3 here; use /opt/uv-python (uv) or the Edit tool." >&2; return 1; }
python() { python3 "$@"; }
export -f python3 python 2>/dev/null
