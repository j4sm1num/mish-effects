# Installers

`cargo xtask package` builds the programs in release mode and makes the installers of the
system it runs on, in `out/package`:

| System | Files | After installing |
|---|---|---|
| macOS | `MISH-Effects-<version>-macos-<arch>.dmg` | drag the application onto the Applications link; it is in Applications, Launchpad and Spotlight |
| Debian, Ubuntu | `mish-effects-<version>-linux-<arch>.deb` | in the applications menu, `mish` and `mish-cli` in the terminal, `.mish` files open with it |
| Fedora | `mish-effects-<version>-linux-<arch>.rpm` | the same |
| other Linux | `mish-effects-<version>-linux-<arch>.tar.gz` | unpack anywhere, start `usr/bin/mish` |
| Windows 10, 11 | `MISH-Effects-<version>-windows-<arch>-setup.exe` | in the Start menu, `.mish` files open with it; a desktop shortcut if asked for |

Removing: drag the application to the Trash, remove the package `mish-effects`, or remove
MISH Effects in Windows' Settings → Apps.
Settings stay in the system's settings folder (`mish-effects`).

## What is inside

The application, the command line tool and the media helper, with the FFmpeg libraries the
helper was built with. The machine's own FFmpeg is never used, and nothing else has to be
installed. For a package that is passed on they are conda-forge's (`MISH_FFMPEG=conda` in
`scripts/ci-ffmpeg.sh`), which say where the source of each library is; next to the
installer is a `-library-recipes.tar.gz` with that ([ADR 013](adr/013-libraries-and-their-source.md)). The code is in `xtask/src/package.rs` and one file per system next to it; menu
entry, file type and `Info.plist` are in `packaging/`.

- **macOS.** Every library the programs reach outside the system goes into
  `Contents/Frameworks`, all references are turned to it, and the task fails if one still
  points out of the application. `LSMinimumSystemVersion` is the newest system any part
  asks for; Homebrew's FFmpeg asks for the system it was built on.
- **Linux.** Programs and libraries are in `/usr/lib/mish-effects`. `FFMPEG_DIR` has to
  name the FFmpeg used for the build. The package asks for the glibc its parts ask for, so
  it is built on the oldest system there is; an unknown system library stops the task.
  Tools: `patchelf`, `dpkg-deb`, `rpmbuild`.
- **Windows.** The libraries are next to the programs, where Windows looks first.
  `FFMPEG_DIR` has to name the FFmpeg used for the build. The Visual C++ runtime is built
  into the programs, as a fresh Windows lacks it; an unknown system library stops the task.
  The installer needs no administrator: it installs for one person, or for everyone when
  asked. It speaks English and Russian. An update installs over the old version.
  Tool: Inno Setup 6 (`MISH_ISCC` names its `ISCC.exe` if it is somewhere unusual).

## Checks

The `package` workflow runs when something about packaging changes, or by hand. It builds
the installers, installs them on clean systems (macOS on Apple silicon and Intel, Ubuntu
22.04 and 24.04, Debian 12, Fedora, Windows Server 2025), reads a video, renders a frame, takes a picture of the
window, and removes them. The files are attached to the run and are not published.

The same on one machine, without touching Applications:

```sh
cargo xtask package
scripts/package-smoke-macos.sh out/package/*.dmg clip.mp4 "$PWD/out/apps"
```

On Windows it installs for the current person, and stops if MISH Effects is there already:

```powershell
cargo xtask package
powershell -ExecutionPolicy Bypass -File scripts/package-smoke-windows.ps1 (Get-Item out/package/*-setup.exe) clip.mp4
```

## Before a public release

- **Signing.** Without `MISH_SIGN_IDENTITY` (a Developer ID) the macOS application is
  signed for no one: it runs, but macOS asks to allow it in System Settings → Privacy &
  Security first. Notarization is not done yet.
  The Windows installer is not signed either: SmartScreen warns about it until it is.
- **Source of the libraries.** FFmpeg, x264 and x265 are under the GPL: whoever gets the
  installer must be able to get the source of everything linked together there, in the same
  versions. Start the `package` workflow by hand: its last job makes
  `mish-effects-<version>-library-sources.tar` from the recipes of all installers. Attach
  it to the same release. On one machine:

  ```sh
  cargo xtask sources path/to/*-library-recipes.tar.gz
  ```

  An archive that its authors no longer give out, or have packed again, stops it: see
  `ELSEWHERE` and `PACKED_AGAIN` in `xtask/src/package/sources.rs`.
- **Later** (docs/ROADMAP.md, phase 16): one image for both kinds of Mac, AppImage,
  Flatpak, ARM Linux, updates.
