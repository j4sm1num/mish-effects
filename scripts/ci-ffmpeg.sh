#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-only
# Installs FFmpeg 9.1 (shared libraries, headers and the ffmpeg/ffprobe tools) on a CI
# runner and exports what the build and the media tests need:
#   FFMPEG_DIR       where ffmpeg-sys-next finds include/ and lib/ (Linux, Windows)
#   PATH             ffmpeg and ffprobe for the reference tests, DLLs on Windows
#   LD_LIBRARY_PATH  shared libraries on Linux
#   LIBCLANG_PATH    libclang for bindgen on Windows
# macOS uses Homebrew, which pkg-config finds by itself.
set -euo pipefail

builds=https://github.com/BtbN/FFmpeg-Builds/releases/download/latest
dir="$RUNNER_TEMP/ffmpeg"

case "$RUNNER_OS" in
  macOS)
    brew install ffmpeg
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
else
  PATH="$dir/bin:$PATH" LD_LIBRARY_PATH="$dir/lib" ffmpeg -hide_banner -version | head -1
fi
