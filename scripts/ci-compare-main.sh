#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
# Can the commit that CI is about, $GITHUB_SHA, go to `main` as it is? Says new=true or
# new=false in $GITHUB_OUTPUT; fails when `main` has commits that this one lacks. Only
# pushes go to `main`: anything else is always tested.
set -euo pipefail

say() { echo "$1" | tee -a "${GITHUB_OUTPUT:-/dev/null}"; }

if [ "$GITHUB_EVENT_NAME" != push ]; then
  say new=true
  exit 0
fi
git fetch -q origin +refs/heads/main:refs/remotes/origin/main
if git merge-base --is-ancestor "$GITHUB_SHA" origin/main; then
  echo "main has this commit already."
  say new=false
elif git merge-base --is-ancestor origin/main "$GITHUB_SHA"; then
  say new=true
else
  echo "::error::main has moved on. Take it in and push again: git fetch && git merge origin/main && git push"
  exit 1
fi
