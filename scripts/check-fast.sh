#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
# Fast local check: fmt, clippy and tests for changed crates only.
# Exits 0 at once when no Rust file changed. The full `cargo xtask ci` runs before merges.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

changed=$( { git diff --name-only HEAD 2>/dev/null || true; git ls-files --others --exclude-standard; } \
  | grep -E '\.(rs|toml|wgsl)$' || true)
[ -z "$changed" ] && exit 0

pkgs=()
for f in $changed; do
  dir=$(dirname "$f")
  while [ "$dir" != "." ] && [ ! -f "$dir/Cargo.toml" ]; do dir=$(dirname "$dir"); done
  if [ "$dir" = "." ]; then pkgs=(--workspace); break; fi
  name=$(sed -n 's/^name = "\(.*\)"/\1/p' "$dir/Cargo.toml" | head -1)
  [ -n "$name" ] && pkgs+=(-p "$name")
done
# Deduplicate "-p name" pairs.
read -r -a pkgs <<< "$(printf '%s ' "${pkgs[@]}" | awk '{for(i=1;i<=NF;i++){k=$i" "$(i+1); if($i=="-p"){if(!s[k]++){printf "%s ",k}; i++} else printf "%s ",$i}}')"

# On Windows the media helper finds the FFmpeg libraries through PATH only.
if command -v cygpath >/dev/null; then
  ffmpeg=$(cygpath -u "${FFMPEG_DIR:-C:/ffmpeg}")/bin
  [ -d "$ffmpeg" ] && PATH="$ffmpeg:$PATH"
fi

cargo fmt --all --check
cargo clippy "${pkgs[@]}" --all-targets -- -D warnings
cargo test "${pkgs[@]}" --quiet
