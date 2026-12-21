#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
# Installs a disk image the way a person does, uses the application without the FFmpeg it
# was built with, and removes it.
# usage: scripts/package-smoke-macos.sh <file.dmg> <clip.mp4> [<folder to install into>]
set -euo pipefail
dmg=$1
clip=$2
apps=${3:-/Applications}
app="$apps/MISH Effects.app"
out=out/package-smoke
mkdir -p "$out" "$apps"
[ ! -e "$app" ] || { echo "$app is there already" >&2; exit 1; }

mount=$(mktemp -d "$PWD/$out/mount.XXXX")
hdiutil attach -quiet -nobrowse -readonly -mountpoint "$mount" "$dmg"
[ -L "$mount/Applications" ] || { echo "no link to Applications in the image" >&2; exit 1; }
# Only what was installed here is removed, after a failure too.
trap 'rm -r "$app"' EXIT
ditto "$mount/MISH Effects.app" "$app"
hdiutil detach -quiet "$mount"
rmdir "$mount"

plutil -lint "$app/Contents/Info.plist"
codesign --verify --deep --strict "$app"

# Whatever the machine has of FFmpeg is out of reach.
rules="(version 1)(allow default)"
for d in /opt/homebrew /usr/local/Cellar /usr/local/opt "${FFMPEG_DIR:-}"; do
  if [ -n "$d" ] && [ -d "$d" ]; then
    rules="$rules(deny file-read* (subpath \"$(cd "$d" && pwd -P)\"))"
  fi
done
alone() { sandbox-exec -p "$rules" "$@"; }

bin="$app/Contents/MacOS"
alone "$bin/mish-cli" probe --file "$clip"
alone "$bin/mish-cli" render --project examples/compositing.mish --comp Main --frame 0 --out "$out/frame.png"
alone "$bin/mish" examples/compositing.mish --screenshot "$out/window.png"
[ -s "$out/frame.png" ] && [ -s "$out/window.png" ]

rm -r "$app"
trap - EXIT
echo "macOS package: installed, used and removed"
