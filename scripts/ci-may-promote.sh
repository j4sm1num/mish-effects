#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
# May the commit of this run go to `main`? Says may=true or may=false in $GITHUB_OUTPUT.
#
# Every target has to pass, with one exception: macOS ARM may be missing if GitHub had no
# machine for it. That happened to more than half of these jobs (18 of 31 on 2026-12-23), and
# in 78 runs only one failed there and nowhere else. The job is still started again
# (ci-retry.sh), and if it fails then, the run says so. One that ran and failed holds `main` up.
# Needs what ci-jobs.sh does.
set -euo pipefail
source "$(dirname "$0")/ci-jobs.sh"

say() { echo "$1" | tee -a "${GITHUB_OUTPUT:-/dev/null}"; }

missing=()
for target in "macOS ARM" "macOS Intel" "Windows x64" "Linux x64"; do
  if grep -qxF "$target" <<<"$(names '.conclusion == "success"')"; then
    continue
  elif [ "$target" = "macOS ARM" ] && grep -qxF "$target" <<<"$(lost)"; then
    echo "::warning::macOS ARM was not tested: GitHub had no machine. It is tried again."
  else
    missing+=("$target")
  fi
done
if [ ${#missing[@]} -eq 0 ]; then
  say may=true
else
  printf 'Did not pass: %s\n' "${missing[@]}"
  say may=false
fi
