#!/bin/bash
# A light test of tools/done.sh and the refusals of tools/merge-ready.sh that need no network. Prints OK or the first failure.
T=$(dirname "$0"); W=$(mktemp -d); trap 'rm -rf "$W"' EXIT
fail() { echo "FAIL: $1"; exit 1; }
mkdir -p "$W/a"; echo "passed 16:29" > "$W/a/suite.done"; echo "12 min" > "$W/b.time"; touch "$W/a/other.txt"
out=$(bash "$T/done.sh" "$W") || fail "done.sh failed"
echo "$out" | grep -q "a/suite.done .*passed 16:29" || fail "suite.done not listed: $out"
echo "$out" | grep -q "b.time .*12 min" || fail "b.time not listed: $out"
echo "$out" | grep -q other.txt && fail "a file that is not .done/.time was listed"
[ "$(echo "$out" | wc -l)" = 2 ] || fail "expected 2 lines: $out"
bash "$T/done.sh" "$W/a/none" >/dev/null 2>&1 && fail "a missing folder must fail"
bash "$T/merge-ready.sh" 2>/dev/null && fail "merge-ready with no arguments must fail"
# a fake gh on PATH: stale head, closed PR, not mergeable, then a good one in DRY mode
mkdir -p "$W/bin"
cat > "$W/bin/gh" <<'G'
#!/bin/bash
echo "{\"headRefOid\":\"$FAKE_OID\",\"state\":\"$FAKE_STATE\",\"mergeable\":\"$FAKE_MERGE\",\"baseRefName\":\"next/0.17.0\",\"title\":\"A test\",\"headRefName\":\"work/x\"}"
G
chmod +x "$W/bin/gh"
run() { PATH="$W/bin:$PATH" FAKE_OID=$1 FAKE_STATE=$2 FAKE_MERGE=$3 DRY=1 bash "$T/merge-ready.sh" 7 "$4" card-x 2>&1; }
OID=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
run $OID OPEN MERGEABLE bbbbbbbbbbbb | grep -q "REFUSED: PR 7 head" || fail "a stale head was not refused"
run $OID MERGED MERGEABLE aaaaaaaaaaaa | grep -q "REFUSED: PR 7 is MERGED" || fail "a closed PR was not refused"
run $OID OPEN CONFLICTING aaaaaaaaaaaa | grep -q "REFUSED: PR 7 is CONFLICTING" || fail "a conflict was not refused"
good=$(run $OID OPEN MERGEABLE aaaaaaaaaaaa)
echo "$good" | grep -q "DRY: gh pr merge 7 --merge --match-head-commit $OID" || fail "no dry merge line: $good"
echo "$good" | grep -q "MERGED #7 card-x, head aaaaaaaaaa" || fail "no DECISIONS line: $good"
echo OK
