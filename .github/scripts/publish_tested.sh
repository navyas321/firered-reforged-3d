#!/usr/bin/env bash
# A release publishes the file that was tested; it does not build a new one (design
# PROCESS-faster-development.md, P-7 and step F4).
#
# For a tag whose message carries a line "sha256: <64 hex digits>": finds the green run of the build workflow
# on a release/** branch whose commit has the same tree as the tag, downloads that run's Setup file, and
# publishes it as the release, but only if its SHA-256 is the one in the tag's message (the one the update
# test and the review used). Anything else stops with a reason and publishes nothing.
#
#   publish_tested.sh <tag>              publish
#   publish_tested.sh <tag> --dry-run    find, download and compare, print what would be published
#   publish_tested.sh <tag> --dry-run --sha256 <hex>    the same, with this value in place of the tag's
set -euo pipefail

tag="${1:?usage: publish_tested.sh <tag> [--dry-run] [--sha256 <hex>]}"
shift
dry=false
want=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    --dry-run) dry=true ;;
    --sha256) want="${2:?--sha256 needs a value}"; shift ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
  shift
done

repo="${GITHUB_REPOSITORY:?GITHUB_REPOSITORY is not set}"
name="FireRed-Reforged-3D-Setup"
file="$name.exe"
stop() { echo "NOT PUBLISHED: $1" >&2; exit 1; }

git rev-parse -q --verify "refs/tags/$tag" >/dev/null || stop "no tag $tag in this checkout"
# The tag's own message, from GitHub (a checkout can turn an annotated tag into a plain one) or from git.
tag_message() {
  local kind sha
  read -r kind sha < <(gh api "repos/$repo/git/ref/tags/$tag" --jq '.object | "\(.type) \(.sha)"' 2>/dev/null || echo "none none")
  if [[ "$kind" == tag ]]; then
    gh api "repos/$repo/git/tags/$sha" --jq .message
  else
    git tag -l --format='%(contents)' "$tag"
  fi
}
if [[ -z "$want" ]]; then
  want=$(tag_message | grep -Eio '^sha256:[[:space:]]*[0-9a-f]{64}[[:space:]]*$' | head -1 | grep -Eio '[0-9a-f]{64}' || true)
fi
want=$(echo "$want" | tr 'A-F' 'a-f')
[[ "$want" =~ ^[0-9a-f]{64}$ ]] || stop "the message of tag $tag has no line 'sha256: <64 hex digits>'"

tree=$(git rev-parse "$tag^{tree}")
echo "tag $tag: tree $tree, expected sha256 $want"

found=""
while read -r id sha branch; do
  [[ "$branch" == release/* ]] || continue
  t=$(git rev-parse -q --verify "$sha^{tree}" 2>/dev/null || gh api "repos/$repo/git/commits/$sha" --jq .tree.sha 2>/dev/null || true)
  [[ "$t" == "$tree" ]] || continue
  built=$(gh api "repos/$repo/actions/runs/$id/jobs" --jq '.jobs[] | select(.name == "windows") | .conclusion' || true)
  [[ "$built" == success ]] || continue
  found="$id"
  echo "run $id on $branch built commit $sha, which has the tag's tree"
  break
done < <(gh api "repos/$repo/actions/workflows/build.yml/runs?status=success&per_page=100" --jq '.workflow_runs[] | "\(.id) \(.head_sha) \(.head_branch)"')
[[ -n "$found" ]] || stop "no green run on a release/** branch built the tree of $tag; the tested file does not exist"

rm -rf dist-tested
gh run download "$found" --repo "$repo" -n "$name" -D dist-tested || stop "run $found has no '$name' file to download (kept 30 days)"
[[ -f "dist-tested/$file" ]] || stop "run $found's download has no $file"
have=$(sha256sum "dist-tested/$file" | cut -d' ' -f1)
size=$(stat -c %s "dist-tested/$file")
echo "downloaded $file: $size bytes, sha256 $have"
[[ "$have" == "$want" ]] || stop "the file from run $found has sha256 $have, the tag says $want"

if $dry; then
  echo "DRY RUN: would publish dist-tested/$file ($size bytes) as release $tag from run $found"
  exit 0
fi
# A beta (vX.Y.Z-beta.N, after 1.0.0) is published as a GitHub prerelease.
pre=(); [[ "$tag" =~ -beta\.[0-9]+$ ]] && pre=(--prerelease)
gh release create "$tag" "dist-tested/$file" --repo "$repo" --title "FireRed Reforged 3D $tag" --notes-file .github/release/NOTES.md "${pre[@]}"
echo "published $tag: $file, $size bytes, sha256 $have, built by run $found"
