#!/usr/bin/env bash
# The play test's C10 (cargo-test check): the whole test set of one worktree, each failing test one record (tools/playtest.ps1, kind_of_run cargo-test).
# usage: warm-test.sh <worktree, forward slashes> <log>     env TGT: the cargo target folder to build in (default FB/targets/pool-5)
# The log's last line is "exit <code>": the play test reads it (a log without it is no result). Not part of any PR's suite: only C10 runs it.
FB=${FR3D_FB:-$(cd "$(dirname "$0")/../../.." && pwd)}      # the folder the worktrees stand in
WT=$1; LOG=$2
[ -n "$WT" ] && [ -n "$LOG" ] || { echo "usage: warm-test.sh <worktree> <log>" >&2; exit 2; }
source "$FB/tools/env.sh" pool-5
[ -n "$TGT" ] && export CARGO_TARGET_DIR="$(cygpath -w "$TGT")"
cd "$WT/rust-prototype" || { echo "exit 2" > "$LOG"; exit 2; }
cargo test --release --locked > "$LOG" 2>&1
rc=$?
echo "exit $rc" >> "$LOG"
exit $rc
