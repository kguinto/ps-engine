#!/usr/bin/env bash
# Finds the parity numbers that CI's parity job compares a commit with: those of a pull
# request's base, or for a push to main, of the commit before. They aren't kept in the repo
# (parity/README.md), so it looks, in this order, for:
#
# 1. The `parity-status-<commit>` artifact that CI's run for that commit on main uploaded.
#    Only a run of ci.yml for a push to main counts: a pull request's run uploads one too,
#    named for its own head, and its code could name it anything.
# 2. The files in the commit's own tree, for commits from before they left the repo.
#
# It copies `status.json`, `exercised.json` and `verified.json` into <folder>, and writes
# `found=artifact`, `found=tree` or `found=none` to $GITHUB_OUTPUT (or prints it, run by
# hand). With none, ci.yml makes the numbers on the base commit instead: the artifact can
# have expired, or the run failed before it uploaded one.
#
# Needs `gh`, with GH_TOKEN able to read the repo's actions, and REPO, such as
# `kguinto/ps-engine`.
#
# usage: find-parity-baseline.sh <commit> <folder>

set -euo pipefail

if [ "$#" -ne 2 ]; then
  echo "usage: find-parity-baseline.sh <commit> <folder>" >&2
  exit 2
fi
base=$1
folder=$2
files=(status.json exercised.json verified.json)
mkdir -p "$folder"

found() {
  echo "found=$1" >> "${GITHUB_OUTPUT:-/dev/stdout}"
  exit 0
}
found none # THROWAWAY

name="parity-status-$base"
# The newest artifact of that name from a run on main in this repo. Fork branches called
# main are another repository's.
run=$(gh api -X GET "repos/$REPO/actions/artifacts" -f name="$name" -F per_page=100 --jq "
  [.artifacts[] | select((.expired | not)
    and .workflow_run.head_branch == \"main\"
    and .workflow_run.head_sha == \"$base\"
    and .workflow_run.head_repository_id == .workflow_run.repository_id)]
  | first | .workflow_run.id // empty")
if [ -n "$run" ]; then
  kind=$(gh api "repos/$REPO/actions/runs/$run" --jq '"\(.event) \(.path)"')
  if [ "$kind" = "push .github/workflows/ci.yml" ]; then
    gh run download "$run" --repo "$REPO" --name "$name" --dir "$folder"
    echo "::notice::Compared with $name, from CI's run $run on main"
    found artifact
  fi
  echo "::warning::$name is from run $run, which isn't CI on a push to main ($kind), so it isn't used"
fi

any=false
for file in "${files[@]}"; do
  if gh api "repos/$REPO/contents/parity/$file?ref=$base" \
    -H "Accept: application/vnd.github.raw" > "$folder/$file" 2> /dev/null; then
    any=true
  else
    rm -f "$folder/$file"
  fi
done
if [ "$any" = true ]; then
  echo "::notice::Compared with the files in $base's tree, from before they left the repo"
  found tree
fi

echo "::notice::No numbers were kept for $base, so they're made on it"
found none
