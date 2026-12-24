# SPDX-License-Identifier: GPL-3.0-only
# How the jobs of a run ended, for ci-retry.sh and ci-may-promote.sh, which read this file.
# Needs GH_TOKEN, GITHUB_REPOSITORY, RUN_ID and ATTEMPT.
# shellcheck shell=bash

jobs=$(gh api --paginate "repos/$GITHUB_REPOSITORY/actions/runs/$RUN_ID/attempts/$ATTEMPT/jobs" \
  --jq '.jobs[]')

# The names of the jobs for which a condition holds.
names() { jq -r "select($1) | .name" <<<"$jobs"; }

failed() { names '.conclusion == "failure" or .conclusion == "timed_out"'; }
stopped() { names '.conclusion == "cancelled" and (.steps | length) > 0'; }
# They wait for as long as GitHub looks for a machine, a quarter of an hour; one that is
# stopped by hand, or by a newer push, does not.
lost() {
  names '.conclusion == "cancelled" and (.runner_id // 0) == 0 and (.steps | length) == 0
    and ((.completed_at | fromdateiso8601) - (.started_at | fromdateiso8601)) >= 780'
}
