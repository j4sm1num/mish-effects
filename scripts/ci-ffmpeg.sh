#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
# Installs FFmpeg 9.1 (shared libraries, headers and the ffmpeg/ffprobe tools) on a CI
# runner and exports what the build and the media tests need:
#   FFMPEG_DIR       where ffmpeg-sys-next finds include/ and lib/
#   PATH             ffmpeg and ffprobe for the reference tests, DLLs on Windows
#   LD_LIBRARY_PATH  shared libraries on Linux
#   RUSTFLAGS        an rpath to the libraries on macOS Intel (SIP drops DYLD_* variables),
#                    and where the linker finds the libraries of those libraries on Linux
#   LIBCLANG_PATH    libclang for bindgen on Windows
#   FFMPEG_CACHE_KEY which FFmpeg the build was made against, part of the Rust cache key:
#                    a cached build keeps the library paths and bindings of the FFmpeg it
#                    saw, so a different FFmpeg must not reuse it.
# MISH_FFMPEG=conda takes conda-forge's build everywhere; packages are made with it. It runs
# on older systems than the one it was built on, which Homebrew's does not, and it says
# where the source of every library is, which the others do not (docs/PACKAGING.md).
set -euo pipefail

# One build, by name and checksum: the link to the latest one was gone for hours when the
# project moved. The last build of a month is kept there for two years, others for two weeks.
builds=https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/download/autobuild-2026-11-30-12-45
build=ffmpeg-n9.1-7-gb19b76de55
linux_sum=85073619134aceab23f39b27e60fc7fed27a59e15b40ad12555b172bf4b595a5
windows_sum=65b78c3dd8e2885e1ac98f8ff39ae04fde4d88e9373fe30f24b87a4644ff3df4
dir="$RUNNER_TEMP/ffmpeg"

# Into a file, and again if it fails: names do not always resolve on a runner that has just
# started, and a piped download cannot be repeated.
fetch() { curl -fsSL --retry 8 --retry-delay 5 --retry-all-errors -o "$2" "$1"; }

# The file is the one that was looked at, or the step fails.
check() { echo "$2  $1" | sha256sum --check --strict; }

# conda-forge's FFmpeg 9.1 with x264 and x265, headers and tools, into $dir.
conda() {
  local platform=$1 tool=$2
  fetch "https://micro.mamba.pm/api/micromamba/$platform/latest" "$RUNNER_TEMP/micromamba.tar.bz2"
  (cd "$RUNNER_TEMP" && tar -xjf micromamba.tar.bz2 "$tool")
  "$RUNNER_TEMP/$tool" create --yes --quiet \
    --root-prefix "$RUNNER_TEMP/mamba" --prefix "$dir" \
    --override-channels --channel conda-forge "ffmpeg=9.1.*=gpl*"
  echo "FFMPEG_CACHE_KEY=conda-$(ls "$dir/conda-meta" | grep '^ffmpeg-' | sed 's/\.json$//')" >> "$GITHUB_ENV"
}

# Only ffmpeg and ffprobe go on PATH, not the environment's other tools. Wrappers, not
# links: the binaries find their libraries relative to their own folder.
conda_tools() {
  local tools="$RUNNER_TEMP/ffmpeg-tools"
  mkdir -p "$tools"
  for t in ffmpeg ffprobe; do
    printf '#!/bin/sh\nexec "%s" "$@"\n' "$dir/bin/$t" > "$tools/$t"
    chmod +x "$tools/$t"
  done
  echo "$tools" >> "$GITHUB_PATH"
  PATH="$tools:$PATH"
}

case "$RUNNER_OS" in
  macOS)
    if [ "$(uname -m)" = arm64 ] && [ "${MISH_FFMPEG:-}" != conda ]; then
      brew install ffmpeg
      # The opt link stays put when Homebrew moves to a new revision; Cellar paths do not.
      echo "FFMPEG_DIR=$(brew --prefix ffmpeg)" >> "$GITHUB_ENV"
      echo "FFMPEG_CACHE_KEY=brew-$(brew list --versions ffmpeg | tr ' ' '-')" >> "$GITHUB_ENV"
    else
      # Homebrew has no bottles for Intel Macs any more (Tier 3): it compiles FFmpeg and
      # its whole dependency tree, over an hour, and failed linking an unrelated Python.
      if [ "$(uname -m)" = arm64 ]; then platform=osx-arm64; else platform=osx-64; fi
      conda "$platform" bin/micromamba
      conda_tools
      echo "FFMPEG_DIR=$dir" >> "$GITHUB_ENV"
      echo "RUSTFLAGS=-C link-arg=-Wl,-rpath,$dir/lib" >> "$GITHUB_ENV"
    fi
    ;;
  Linux)
    sudo apt-get install -y libclang-dev
    if [ "${MISH_FFMPEG:-}" = conda ]; then
      conda linux-64 bin/micromamba
      conda_tools
      echo "FFMPEG_DIR=$dir" >> "$GITHUB_ENV"
      # Not LD_LIBRARY_PATH: the system's own tools would get these libraries too.
      echo "RUSTFLAGS=-C link-arg=-Wl,-rpath-link,$dir/lib" >> "$GITHUB_ENV"
      ffmpeg -hide_banner -version | head -1
      exit 0
    fi
    mkdir -p "$dir"
    fetch "$builds/$build-linux64-gpl-shared-9.1.tar.xz" "$RUNNER_TEMP/ffmpeg.tar.xz"
    check "$RUNNER_TEMP/ffmpeg.tar.xz" "$linux_sum"
    tar -xJ -C "$dir" --strip-components=1 -f "$RUNNER_TEMP/ffmpeg.tar.xz"
    echo "FFMPEG_DIR=$dir" >> "$GITHUB_ENV"
    echo "LD_LIBRARY_PATH=$dir/lib" >> "$GITHUB_ENV"
    echo "$dir/bin" >> "$GITHUB_PATH"
    echo "FFMPEG_CACHE_KEY=btbn-9.1" >> "$GITHUB_ENV"
    ;;
  Windows)
    echo "LIBCLANG_PATH=C:\\Program Files\\LLVM\\bin" >> "$GITHUB_ENV"
    if [ "${MISH_FFMPEG:-}" = conda ]; then
      conda win-64 Library/bin/micromamba.exe
      echo "FFMPEG_DIR=$(cygpath -w "$dir/Library")" >> "$GITHUB_ENV"
      cygpath -w "$dir/Library/bin" >> "$GITHUB_PATH"
      "$dir/Library/bin/ffmpeg.exe" -hide_banner -version | head -1
      exit 0
    fi
    fetch "$builds/$build-win64-gpl-shared-9.1.zip" "$RUNNER_TEMP/ffmpeg.zip"
    check "$RUNNER_TEMP/ffmpeg.zip" "$windows_sum"
    7z x -y -o"$RUNNER_TEMP/ffmpeg-unpack" "$RUNNER_TEMP/ffmpeg.zip" > /dev/null
    mv "$RUNNER_TEMP"/ffmpeg-unpack/ffmpeg-* "$dir"
    echo "FFMPEG_DIR=$(cygpath -w "$dir")" >> "$GITHUB_ENV"
    cygpath -w "$dir/bin" >> "$GITHUB_PATH"
    echo "FFMPEG_CACHE_KEY=btbn-9.1" >> "$GITHUB_ENV"
    ;;
esac

if [ "$RUNNER_OS" = macOS ]; then
  ffmpeg -hide_banner -version | head -1
  # The corpus needs these encoders; say early if a build lacks one.
  ffmpeg -hide_banner -encoders | grep -E 'libx264|libx265|libvpx|libopus|libsvtav1|libaom' || true
else
  PATH="$dir/bin:$PATH" LD_LIBRARY_PATH="$dir/lib" ffmpeg -hide_banner -version | head -1
fi
