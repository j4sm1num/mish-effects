<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/brand/wordmark-dark.svg">
    <img alt="MISH Effects" src="assets/brand/wordmark-light.svg" width="420">
  </picture>
</p>

<p align="center"><em>Motion graphics and compositing. GPU-first, written in Rust.</em></p>

<p align="center">
  <a href="https://github.com/j4sm1num/mish-effects/actions/workflows/ci.yml"><img alt="CI" src="https://img.shields.io/github/check-runs/j4sm1num/mish-effects/main?label=CI"></a>
  <a href="LICENSE"><img alt="License: GPL-3.0-only" src="https://img.shields.io/badge/license-GPL--3.0--only-0E2A2B"></a>
  <img alt="Platforms" src="https://img.shields.io/badge/platforms-macOS%20%7C%20Linux%20%7C%20Windows-0E2A2B">
  <img alt="Status" src="https://img.shields.io/badge/status-alpha-E6FF5C">
</p>

> **Status: alpha.** You can import footage, cut and stack it, draw shapes and masks and animate their paths, blend and matte layers, put effects on them, animate all of it with keyframes, curves and expressions, letters one by one too, play the result with sound and export a movie. Keying, distortion, tracking and 3D are still to come. Version 0.1.0 is on its way. The [roadmap](docs/ROADMAP.md) says what comes when, the [parity table](docs/PARITY.md) what exists today.

![The MISH Effects window: a title with its motion path in the viewer, its keyframes in the timeline](docs/screenshots/window.png)

## What it is

MISH Effects is an open-source desktop application for motion graphics and compositing: layers, keyframes, masks, text, expressions, effects and 3D, on macOS, Linux and Windows.

It is for motion designers and compositors who want a tool that runs the same on all three systems and that they can script and extend.

It is free and stays free: open source under the GPL, no account, no telemetry. The only thing it ever asks the internet for is whether there is a new version, and only if you let it.

It aims to differ in five ways: the preview stays on the GPU end to end, video is decoded and encoded in hardware, render accuracy is measured against reference frames rather than claimed, OpenFX plugins are part of the architecture from the start, and media decoders and plugins run in separate sandboxed processes so a bad file cannot take the project down.

## What works today

| | |
|---|---|
| ![Graph editor with the curves of a title's position and opacity](docs/screenshots/graph.png) | ![The light theme in Russian, a layer with its handles and motion path](docs/screenshots/window-light-ru.png) |
| **Animation.** Keyframes with Bezier easing, a graph editor for values and speeds, motion paths and layer handles in the viewer. | **Interface.** Graphite, black and light themes, and known ones such as Catppuccin, Tokyo Night, Dracula and Nord; fourteen languages; size and fonts to your liking; workspaces, a shortcut editor, everything reachable from the keyboard. |

![Shapes with gradients and dashes, and a soft mask with its path in the viewer](docs/screenshots/shapes.png)

![Effects of light: gradients, a shadow under a title, and a glow with its settings beside it](docs/screenshots/effects.png)

| | |
|---|---|
| ![Ten operations on paths: a trimmed circle, a flower of copies, merged and offset shapes, waves, a twist](docs/screenshots/operations.png) | ![Lines that get thinner towards their ends or go in waves](docs/screenshots/lines.png) |
| **Operations on paths.** Trim, repeat, merge, offset, round, zig-zag, pucker, twist and wiggle, all with keyframes. | **Strokes.** Even, tapered or in waves, with dashes and gradients. |

- **Layers:** footage, solids, text, null and adjustment layers, compositions in compositions; 38 blending modes, track mattes, parents, motion blur that gets finer with speed; copying, reordering, splitting, trimming, snapping, aligning.
- **Shapes and masks:** rectangles, ellipses, polygons, stars and a pen, with fills, strokes, dashes and gradients; masks in every mode with feather, also vertex by vertex, and expansion; paths change shape over time. Figures become paths, and several vertices are scaled and turned together. Edges are exact at any size.
- **Effects:** curves, levels, hue and saturation, exposure, colour balance, photo filter, tint, tritone and LUT files; glow, drop shadow, fill and gradients of two and four colours; six blurs, one of them by the brightness of another layer, and sharpening; wipes, mirror, offset, tiles and fractal noise. Every number, colour and curve has keyframes. Effects are found by name, dragged onto a layer or put on an adjustment layer, and kept as presets.
- **Text:** the fonts of the system with a search and the shipped IBM Plex; lines of text and paragraphs in a box, aligned or justified, with indents and spacing; from right to left too, and letters a font lacks come from another; vertical text, emoji in colour, small capitals, OpenType features and the axes of variable fonts. Marked letters have a look of their own. A project says which of its fonts are missing.
- **Text in motion:** letters, words or lines move, turn, fade and take colours one after another, by a range or at random, with eleven ready animations; text along a path, text that changes over time, and shapes made of text.
- **Operations on paths:** trim paths, repeater, merge, offset, round corners, zig zag, pucker and bloat, twist, and two kinds of wiggle.
- **Project:** folders, search, whole folders imported at once, image sequences found by themselves.
- **Time:** stretch, reverse, freeze frame and time remapping with keyframes; markers on compositions and layers.
- **Viewer:** rendered on the GPU and never read back; zoom, region of interest, guides, safe zones, channels, exposure, comparison with a snapshot, and the whole screen for the picture alone.
- **Colour:** 8, 16 or 32 bits, mixing in linear light, colour management with ACES 2.0 and a colour space for every file.
- **Media:** H.264, HEVC, AV1, VP9, ProRes, DNxHR and more, decoded in hardware where possible, in a process of its own, so a broken file does not take the project down. Frame-accurate, also with a variable frame rate.
- **Sound:** plays in step with the picture, with keyframed levels, meters and waveforms in the timeline.
- **Expressions:** the value of a property as a short script, with a link to another property made by dragging. Mistakes are shown on their line, and common After Effects expressions work as they are.
- **Export:** H.264, HEVC, ProRes, PNG, EXR and WAV from a render queue or the command line.
- **Safety:** every edit goes into a journal and is there again after a crash, also in a project that was never saved. Earlier versions are kept while you work and with every save. A project open in another window opens as a copy.
- **Languages:** English, Russian, Ukrainian, Kazakh, German, Spanish, French, Italian, Portuguese, Chinese, Japanese, Korean, Hindi and Arabic. Except for the first two, nobody who speaks them has read the translations yet: corrections in `crates/mish-app/i18n` are welcome.

Planned: keying and more effects, 3D, tracking, After Effects migration, OpenFX. See the [roadmap](docs/ROADMAP.md).

## Download

No release yet. Installers for macOS, Windows and Linux are built and tested on every change to them ([docs/PACKAGING.md](docs/PACKAGING.md)); the first ones to download come with version 0.1. They will not be signed at first, so macOS and Windows will ask whether you trust them. The source of every library inside is published next to them.

## Build from source

Requirements: Rust 1.97 (pinned by `rust-toolchain.toml`, rustup installs it) and the development files of FFmpeg 9.1.

```sh
cargo build -p mish-media-helper            # reads and writes media; the application looks for it
cargo run -p mish-app -- examples/opener.mish
cargo run -p mish-cli -- render --project examples/hello.mish --comp Main --frame 0 --out frame.png
cargo xtask ci                              # everything CI checks
```

- **Linux**: the Vulkan driver, X11, Wayland and ALSA headers and libclang, for example `mesa-vulkan-drivers libxkbcommon-dev libwayland-dev libx11-dev libxcursor-dev libxrandr-dev libxi-dev libasound2-dev libclang-dev`, and FFmpeg 9.1 with `FFMPEG_DIR` naming its folder.
- **macOS**: Xcode command line tools and `brew install ffmpeg`.
- **Windows**: the MSVC toolchain, LLVM (`LIBCLANG_PATH`), and a shared build of FFmpeg 9.1 named by `FFMPEG_DIR`.

## What does not work yet

[docs/PARITY.md](docs/PARITY.md) lists 512 functions of After Effects and the state of each. Not one has been compared with a frame rendered by After Effects yet: the scenes and the script are ready ([docs/FIDELITY.md](docs/FIDELITY.md)) and wait for someone who has it.

## Contributing

Everyone is welcome. Most wanted: a Linux machine with an AMD or Intel graphics card, and somebody with After Effects to render the reference frames. Everybody works in a branch of their own, and what passes the checks on all systems goes to `main` by itself.

See [CONTRIBUTING.md](CONTRIBUTING.md), the architecture in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), the roadmap in [docs/ROADMAP.md](docs/ROADMAP.md) and the design decisions in [docs/adr](docs/adr). Security reports: [SECURITY.md](SECURITY.md).

## Team

- [j4sm1num](https://github.com/j4sm1num), full co-owner
- [TopNots](https://github.com/TopNots), full co-owner
- [nymax533](https://github.com/nymax533), «Дополнительный клод код для написания кода (неполноправный)»: a running joke, “the spare code writer (not a full one)”, with the same rights as the others

<p align="center">
  <img alt="Two girls in winter jackets on a bench, each with a can of Revo" src="docs/images/revo.jpg" width="360">
</p>

<p align="center"><em>Jasmine (jasmine) and TopNots (TopNots). Based on a real photo.</em></p>

**How it all began.** January, eleven below zero. Jasmine and TopNots are making a birthday film for Boris the cat: twelve seconds, the title “Boris is 5” and a modest amount of sparkles. In the second hour of rendering the laptop gets hot enough to fry an egg on and passes out. The solution is obvious: carry it outside and stand it in a snowdrift.

It works. In the snowdrift the render goes twice as fast, and the fan is silent for the first time in a year. All that is left is to sit next to it until it is done. The kiosk provides two cans of Revo to warm their hands on, straight from the fridge, as it turns out.

At 99 % a pigeon lands on the space bar. The render pauses, and while the pigeon is being talked into leaving, the battery freezes and the laptop goes dark. That is when Mrs Luda from the ground floor walks by, and since they are sitting there anyway, they ask her for a photo. She takes it, looks at the snowdrift, the laptop and the pigeon, and says: “Well, write a program of your own, if that one doesn’t work.”

So they did. In MISH Effects the space bar does not stop a render, work comes back even after the battery has died, and snow is not a system requirement. Boris never got to see his film, but those close to him say he holds no grudge.

<sub>The photo is real. We cannot vouch for the pigeon.</sub>

## License

MISH Effects is free software under the [GNU General Public License v3.0 only](LICENSE) (`GPL-3.0-only`). You may use, study, share and modify it; if you distribute it or a modified version, you must do so under the same license and with the source code. Third-party notices: [THIRD_PARTY.md](THIRD_PARTY.md).

---

**MISH Effects is an independent project.** So independent that it does not even have a subscription. No monthly fee, no cancellation fee, no “are you sure you want to leave?”.

Adobe did not make it, did not endorse it and was not asked. We are not affiliated with them, and we sleep like babies. After Effects is a trademark of Adobe. They can keep it, we have effects of our own. 💅

> [!IMPORTANT]
> <h1 align="center">🖕 Adobe fuck you! 🖕</h1>
