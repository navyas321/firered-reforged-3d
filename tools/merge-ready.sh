#!/bin/bash
# Merges a PR the way the line wants it, by hand (R5: a tool, no PR).
#   bash tools/merge-ready.sh <pr> <head> <card>
# <head> is the commit the suites ran on. It refuses unless the PR's head is exactly that commit, the PR is open and MERGEABLE, then merges with a MERGE COMMIT
# (never --squash: the line keeps each PR's commits) and --match-head-commit, marks <card> merged on the board with the PR number, and prints ONE line for
# design/DECISIONS.md (the coordinator appends it). DRY=1 checks and prints what it would do, merges nothing.
PR=${1:?a PR number}; HEAD=${2:?the head commit the suites ran on}; CARD=${3:?the board card}
FB=${FR3D_FB:-$(cd "$(dirname "$0")/../.." && pwd)}      # the folder the worktrees stand in
REPO=${REPO:-navyas321/firered-reforged-3d}
J=$(gh pr view "$PR" --repo "$REPO" --json headRefOid,state,mergeable,baseRefName,title,headRefName 2>&1) || { echo "REFUSED: gh could not read PR $PR: $J"; exit 2; }
field() { printf '%s' "$J" | python -I -c "import json,sys; print(json.load(sys.stdin)['$1'])"; }
OID=$(field headRefOid); STATE=$(field state); MERGE=$(field mergeable); BASE=$(field baseRefName); TITLE=$(field title)
case "$OID" in "$HEAD"*) ;; *) echo "REFUSED: PR $PR head is $OID, not $HEAD (the suites ran on another commit)"; exit 3;; esac
[ ${#HEAD} -ge 10 ] || { echo "REFUSED: give at least 10 characters of the head"; exit 3; }
[ "$STATE" = OPEN ] || { echo "REFUSED: PR $PR is $STATE"; exit 3; }
[ "$MERGE" = MERGEABLE ] || { echo "REFUSED: PR $PR is $MERGE (not MERGEABLE)"; exit 3; }
if [ -n "$DRY" ]; then
  echo "DRY: gh pr merge $PR --merge --match-head-commit $OID; board.sh merged $CARD --ref \"#$PR\" --by fixer2"
else
  gh pr merge "$PR" --repo "$REPO" --merge --match-head-commit "$OID" || { echo "REFUSED: the merge failed (see above); nothing marked"; exit 4; }
  bash "$FB/tools/board.sh" merged "$CARD" --ref "#$PR" --by fixer2 || echo "WARNING: merged, but the board did not take it: mark $CARD by hand"
fi
echo "- $(date '+%m-%d %H:%M') (merge-ready) MERGED #$PR $CARD, head ${OID:0:10}, base $BASE: $TITLE"
