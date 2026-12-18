#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
# Installs FFmpeg 9.1 (shared libraries, headers and the ffmpeg/ffprobe tools) on a CI
# runner and exports what the build and the media tests need:
#   FFMPEG_DIR       where ffmpeg-sys-next finds include/ and lib/ (Linux, Windows, macOS Intel)
#   PATH             ffmpeg and ffprobe for the reference tests, DLLs on Windows
#   LD_LIBRARY_PATH  shared libraries on Linux
#   RUSTFLAGS        an rpath to the libraries on macOS Intel (SIP drops DYLD_* variables)
#   LIBCLANG_PATH    libclang for bindgen on Windows
# macOS ARM uses Homebrew, which pkg-config finds by itself.
set -euo pipefail

builds=https://github.com/BtbN/FFmpeg-Builds/releases/download/latest
dir="$RUNNER_TEMP/ffmpeg"

case "$RUNNER_OS" in
  macOS)
    if [ "$(uname -m)" = arm64 ]; then
      brew install ffmpeg
    else
      # Homebrew has no bottles for Intel Macs any more (Tier 3): it compiles FFmpeg and
      # its whole dependency tree, over an hour, and failed linking an unrelated Python.
      # conda-forge publishes FFmpeg 9.1 GPL for osx-64 with headers, dylibs and tools.
      curl -fsSL https://micro.mamba.pm/api/micromamba/osx-64/latest \
        | tar -xj -C "$RUNNER_TEMP" bin/micromamba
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
    fi
    ;;
  Linux)
    sudo apt-get install -y libclang-dev
    mkdir -p "$dir"
    curl -fsSL "$builds/ffmpeg-n9.1-latest-linux64-gpl-shared-9.1.tar.xz" \
      | tar -xJ -C "$dir" --strip-components=1
    echo "FFMPEG_DIR=$dir" >> "$GITHUB_ENV"
    echo "LD_LIBRARY_PATH=$dir/lib" >> "$GITHUB_ENV"
    echo "$dir/bin" >> "$GITHUB_PATH"
    ;;
  Windows)
    curl -fsSL -o "$RUNNER_TEMP/ffmpeg.zip" "$builds/ffmpeg-n9.1-latest-win64-gpl-shared-9.1.zip"
    7z x -y -o"$RUNNER_TEMP/ffmpeg-unpack" "$RUNNER_TEMP/ffmpeg.zip" > /dev/null
    mv "$RUNNER_TEMP"/ffmpeg-unpack/ffmpeg-* "$dir"
    echo "FFMPEG_DIR=$(cygpath -w "$dir")" >> "$GITHUB_ENV"
    cygpath -w "$dir/bin" >> "$GITHUB_PATH"
    echo "LIBCLANG_PATH=C:\\Program Files\\LLVM\\bin" >> "$GITHUB_ENV"
    ;;
esac

if [ "$RUNNER_OS" = macOS ]; then
  ffmpeg -hide_banner -version | head -1
  # The corpus needs these encoders; say early if a build lacks one.
  ffmpeg -hide_banner -encoders | grep -E 'libx264|libx265|libvpx|libopus|libsvtav1|libaom' || true
else
  PATH="$dir/bin:$PATH" LD_LIBRARY_PATH="$dir/lib" ffmpeg -hide_banner -version | head -1
fi
