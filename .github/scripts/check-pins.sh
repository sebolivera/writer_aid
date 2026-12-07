#!/usr/bin/env bash
# Every `uses: owner/repo@<sha> # vX.Y.Z` must name the commit that tag points to.
# A typo in a pinned sha otherwise breaks every job, or worse, points into a fork.
set -euo pipefail
status=0
while read -r action sha tag; do
  repo=$(cut -d/ -f1-2 <<<"$action")
  real=$(gh api "repos/$repo/commits/$tag" --jq .sha)
  if [ "$real" != "$sha" ]; then
    echo "::error::$action pins $sha but $tag is $real"
    status=1
  fi
done < <(grep -rhoE 'uses: [^ ]+@[0-9a-f]{40} # v[0-9.]+' .github/workflows .github/actions \
  | sed -E 's/uses: ([^@]+)@([0-9a-f]{40}) # (v[0-9.]+)/\1 \2 \3/' | sort -u)
exit "$status"
