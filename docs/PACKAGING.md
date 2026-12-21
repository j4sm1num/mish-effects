# Installers

`cargo xtask package` builds the programs in release mode and makes the installers of the
system it runs on, in `out/package`:

| System | Files | After installing |
|---|---|---|
| macOS | `MISH-Effects-<version>-macos-<arch>.dmg` | drag the application onto the Applications link; it is in Applications, Launchpad and Spotlight |
| Debian, Ubuntu | `mish-effects-<version>-linux-<arch>.deb` | in the applications menu, `mish` and `mish-cli` in the terminal, `.mish` files open with it |
| Fedora | `mish-effects-<version>-linux-<arch>.rpm` | the same |
| other Linux | `mish-effects-<version>-linux-<arch>.tar.gz` | unpack anywhere, start `usr/bin/mish` |
| Windows | not yet | |

Removing: drag the application to the Trash, or remove the package `mish-effects`.
Settings stay in the system's settings folder (`mish-effects`).

## What is inside

The application, the command line tool and the media helper, with the FFmpeg libraries the
helper was built with. The machine's own FFmpeg is never used, and nothing else has to be
installed. The code is in `xtask/src/package.rs` and one file per system next to it; menu
entry, file type and `Info.plist` are in `packaging/`.

- **macOS.** Every library the programs reach outside the system goes into
  `Contents/Frameworks`, all references are turned to it, and the task fails if one still
  points out of the application. `LSMinimumSystemVersion` is the newest system any part
  asks for. Homebrew's FFmpeg asks for the system it was built on, so packages for others
  are built with conda-forge's (`MISH_FFMPEG=conda` in `scripts/ci-ffmpeg.sh`).
- **Linux.** Programs and libraries are in `/usr/lib/mish-effects`. `FFMPEG_DIR` has to
  name the FFmpeg used for the build. The package asks for the glibc its parts ask for, so
  it is built on the oldest system there is; an unknown system library stops the task.
  Tools: `patchelf`, `dpkg-deb`, `rpmbuild`.

## Checks

The `package` workflow runs when something about packaging changes, or by hand. It builds
the installers, installs them on clean systems (macOS on Apple silicon and Intel, Ubuntu
22.04 and 24.04, Debian 12, Fedora), reads a video, renders a frame, takes a picture of the
window, and removes them. The files are attached to the run and are not published.

The same on one machine, without touching Applications:

```sh
cargo xtask package
scripts/package-smoke-macos.sh out/package/*.dmg clip.mp4 "$PWD/out/apps"
```

## Before a public release

- **Signing.** Without `MISH_SIGN_IDENTITY` (a Developer ID) the macOS application is
  signed for no one: it runs, but macOS asks to allow it in System Settings → Privacy &
  Security first. Notarization is not done yet.
- **Source of the libraries.** FFmpeg, x264 and x265 are under the GPL: whoever gets the
  installer must be able to get their source for the same versions. Their licenses are in
  the package; the source archives have to be put next to the installers.
- **Later** (docs/ROADMAP.md, phase 16): one image for both kinds of Mac, AppImage,
  Flatpak, ARM Linux, updates.
