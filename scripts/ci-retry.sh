#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
# Starts the jobs of a run again that never got a machine: GitHub gives up on them after a
# quarter of an hour, and says "cancelled". Anything that failed by itself is left alone, and
# so is a run that a newer push has replaced. Needs GH_TOKEN, RUN_ID, ATTEMPT, BRANCH, SHA.
set -euo pipefail

if [ "$ATTEMPT" -ge 4 ]; then
  echo "This was attempt $ATTEMPT: somebody should have a look."
  exit 0
fi
repo="repos/$GITHUB_REPOSITORY"
now=$(gh api "$repo/git/ref/heads/$BRANCH" --jq .object.sha 2>/dev/null || true)
if [ "$now" != "$SHA" ]; then
  echo "$BRANCH has moved on."
  exit 0
fi
source "$(dirname "$0")/ci-jobs.sh"
failed=$(failed)
stopped=$(stopped)
lost=$(lost)
if [ -n "$failed" ]; then
  printf 'Failed by themselves:\n%s\n' "$failed"
elif [ -n "$stopped" ]; then
  echo "Somebody stopped it."
elif [ -z "$lost" ]; then
  echo "Every job had a machine, or was stopped before."
else
  printf 'Without a machine, once more:\n%s\n' "$lost"
  gh run rerun "$RUN_ID" --failed --repo "$GITHUB_REPOSITORY"
fi
