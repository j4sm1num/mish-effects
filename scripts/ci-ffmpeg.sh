#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
# Installs FFmpeg 9.1 (shared libraries, headers and the ffmpeg/ffprobe tools) on a CI
# runner and exports what the build and the media tests need:
#   FFMPEG_DIR       where ffmpeg-sys-next finds include/ and lib/
#   PATH             ffmpeg and ffprobe for the reference tests, DLLs on Windows
#   LD_LIBRARY_PATH  shared libraries on Linux
#   RUSTFLAGS        an rpath to the libraries on macOS Intel (SIP drops DYLD_* variables)
#   LIBCLANG_PATH    libclang for bindgen on Windows
#   FFMPEG_CACHE_KEY which FFmpeg the build was made against, part of the Rust cache key:
#                    a cached build keeps the library paths and bindings of the FFmpeg it
#                    saw, so a different FFmpeg must not reuse it.
# MISH_FFMPEG=conda takes conda-forge's build on Apple silicon too: it runs on older
# systems than the one it was built on, which Homebrew's does not, so packages use it.
set -euo pipefail

builds=https://github.com/BtbN/FFmpeg-Builds/releases/download/latest
dir="$RUNNER_TEMP/ffmpeg"

# Into a file, and again if it fails: names do not always resolve on a runner that has just
# started, and a piped download cannot be repeated.
fetch() { curl -fsSL --retry 8 --retry-delay 5 --retry-all-errors -o "$2" "$1"; }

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
      # conda-forge publishes FFmpeg 9.1 GPL for both with headers, dylibs and tools.
      if [ "$(uname -m)" = arm64 ]; then platform=osx-arm64; else platform=osx-64; fi
      fetch "https://micro.mamba.pm/api/micromamba/$platform/latest" "$RUNNER_TEMP/micromamba.tar.bz2"
      tar -xj -C "$RUNNER_TEMP" -f "$RUNNER_TEMP/micromamba.tar.bz2" bin/micromamba
      "$RUNNER_TEMP/bin/micromamba" create --yes --quiet \
        --root-prefix "$RUNNER_TEMP/mamba" --prefix "$dir" \
        --override-channels --channel conda-forge "ffmpeg=9.1.*=gpl*"
      echo "FFMPEG_DIR=$dir" >> "$GITHUB_ENV"
      echo "RUSTFLAGS=-C link-arg=-Wl,-rpath,$dir/lib" >> "$GITHUB_ENV"
      # Only ffmpeg and ffprobe go on PATH, not the environment's other tools. Wrappers,
      # not links: the binaries find their libraries relative to their own folder.
      tools="$RUNNER_TEMP/ffmpeg-tools"
      mkdir -p "$tools"
      for t in ffmpeg ffprobe; do
        printf '#!/bin/sh\nexec "%s" "$@"\n' "$dir/bin/$t" > "$tools/$t"
        chmod +x "$tools/$t"
      done
      echo "$tools" >> "$GITHUB_PATH"
      PATH="$tools:$PATH"
      echo "FFMPEG_CACHE_KEY=conda-$(ls "$dir/conda-meta" | grep '^ffmpeg-' | sed 's/\.json$//')" >> "$GITHUB_ENV"
    fi
    ;;
  Linux)
    sudo apt-get install -y libclang-dev
    mkdir -p "$dir"
    fetch "$builds/ffmpeg-n9.1-latest-linux64-gpl-shared-9.1.tar.xz" "$RUNNER_TEMP/ffmpeg.tar.xz"
    tar -xJ -C "$dir" --strip-components=1 -f "$RUNNER_TEMP/ffmpeg.tar.xz"
    echo "FFMPEG_DIR=$dir" >> "$GITHUB_ENV"
    echo "LD_LIBRARY_PATH=$dir/lib" >> "$GITHUB_ENV"
    echo "$dir/bin" >> "$GITHUB_PATH"
    echo "FFMPEG_CACHE_KEY=btbn-9.1" >> "$GITHUB_ENV"
    ;;
  Windows)
    fetch "$builds/ffmpeg-n9.1-latest-win64-gpl-shared-9.1.zip" "$RUNNER_TEMP/ffmpeg.zip"
    7z x -y -o"$RUNNER_TEMP/ffmpeg-unpack" "$RUNNER_TEMP/ffmpeg.zip" > /dev/null
    mv "$RUNNER_TEMP"/ffmpeg-unpack/ffmpeg-* "$dir"
    echo "FFMPEG_DIR=$(cygpath -w "$dir")" >> "$GITHUB_ENV"
    cygpath -w "$dir/bin" >> "$GITHUB_PATH"
    echo "LIBCLANG_PATH=C:\\Program Files\\LLVM\\bin" >> "$GITHUB_ENV"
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
