#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
# Installs a package on a clean system (run it as root in a container), checks the menu
# entry, uses the programs on a software GPU, and removes the package again.
# usage: scripts/package-smoke-linux.sh <file.deb|file.rpm> <clip.mp4>
set -euo pipefail
package=$(realpath "$1")
clip=$2
out=out/package-smoke
mkdir -p "$out"

case "$package" in
  *.deb)
    export DEBIAN_FRONTEND=noninteractive
    apt-get update -qq
    # What the package recommends comes along, as for a person who installs it.
    apt-get install -y -qq "$package"
    apt-get install -y -qq xvfb xauth desktop-file-utils shared-mime-info xdg-utils
    remove() { apt-get purge -y -qq mish-effects; }
    ;;
  *.rpm)
    dnf install -y -q "$package"
    # xdg-mime asks `mimetype` of the last one; Debian's xdg-utils brings it along.
    dnf install -y -q xorg-x11-server-Xvfb xorg-x11-xauth desktop-file-utils shared-mime-info \
      xdg-utils perl-File-MimeInfo
    remove() { dnf remove -y -q mish-effects; }
    ;;
  *) echo "not a package: $package" >&2; exit 2 ;;
esac

desktop-file-validate /usr/share/applications/mish-effects.desktop
grep -q '^StartupWMClass=mish-effects$' /usr/share/applications/mish-effects.desktop
for size in 16x16 48x48 256x256; do
  [ -s "/usr/share/icons/hicolor/$size/apps/mish-effects.png" ]
done
update-mime-database /usr/share/mime
type=$(xdg-mime query filetype examples/hello.mish)
[ "$type" = application/x-mish-project ] || { echo "a project is taken for $type" >&2; exit 1; }

if ldd /usr/lib/mish-effects/mish-media-helper | grep 'not found'; then exit 1; fi
mish-cli probe --file "$clip"
mish-cli render --project examples/compositing.mish --comp Main --frame 0 --out "$out/frame.png" --software
xvfb-run -a -s '-screen 0 1440x900x24' mish examples/compositing.mish --screenshot "$out/window.png"
[ -s "$out/frame.png" ] && [ -s "$out/window.png" ]

remove
for left in /usr/lib/mish-effects /usr/bin/mish /usr/share/applications/mish-effects.desktop; do
  if [ -e "$left" ]; then echo "left behind: $left" >&2; exit 1; fi
done
echo "Linux package: installed, used and removed"
