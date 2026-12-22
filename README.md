<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/brand/wordmark-dark.svg">
    <img alt="MISH Effects" src="assets/brand/wordmark-light.svg" width="420">
  </picture>
</p>

<p align="center"><em>Motion graphics and compositing. GPU-first, written in Rust.</em></p>

<p align="center">
  <a href="https://github.com/j4sm1num/mish-effects/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/j4sm1num/mish-effects/actions/workflows/ci.yml/badge.svg?branch=test"></a>
  <a href="LICENSE"><img alt="License: GPL-3.0-only" src="https://img.shields.io/badge/license-GPL--3.0--only-0E2A2B"></a>
  <img alt="Platforms" src="https://img.shields.io/badge/platforms-macOS%20%7C%20Linux%20%7C%20Windows-0E2A2B">
  <img alt="Status" src="https://img.shields.io/badge/status-pre--alpha-E6FF5C">
</p>

> **Status: pre-alpha.** The engine works from the command line: it composites on the GPU, decodes and exports video and sound. The window shows the project and its layers but has no viewer yet; that comes with version 0.1 (phase 4). Nothing here is usable for real work yet. This README describes the goal; the [parity table](docs/PARITY.md) says what exists.

![The MISH Effects window: Graphite theme, project panel and timeline](docs/screenshots/window.png)

<sub>Graphite theme. A black theme is in View → Theme ([screenshot](docs/screenshots/window-black.png)).</sub>

## What it is

MISH Effects is an open-source desktop application for motion graphics and compositing: layers, keyframes, masks, text, expressions, effects and 3D, on macOS, Linux and Windows.

It is for motion designers and compositors who want a tool that runs the same on all three systems and that they can script and extend.

It aims to differ in five ways: the preview stays on the GPU end to end, video is decoded and encoded in hardware, render accuracy is measured against reference frames rather than claimed, OpenFX plugins are part of the architecture from the start, and media decoders and plugins run in separate sandboxed processes so a bad file cannot take the project down.

## Features

Planned, phase by phase (see [docs/ROADMAP.md](docs/ROADMAP.md)). Each block gets a screenshot when it works:

- **Layers and keyframes**: compositions, precomps, parenting, Bezier and hold keys, graph editor, time remapping.
- **Rendering and color**: 38 blend modes, 8/16/32-bit, linear and gamma blending, OCIO with ACES 1.3 and 2.0.
- **Shapes, masks and text**: shape operators, feathered masks, OpenType text with animators and 12+ scripts.
- **Expressions**: JavaScript expressions with the familiar object model, sandboxed with time and memory limits.
- **Effects and 3D**: blur, color, keying, distortion, particles; 3D layers, cameras, lights, glTF models.
- **Media and delivery**: hardware decoding, ProRes, HEVC, AV1, EXR sequences, a render queue and a command-line renderer.

## Download

No builds yet. The first installers come with version 0.1 (phase 4).

## Build from source

Requirements: Rust 1.97 (pinned by `rust-toolchain.toml`, rustup installs it).

```sh
cargo run -p mish-app                       # the application
cargo run -p mish-cli -- render --project examples/hello.mish --comp Main --frame 0 --out frame.png
cargo xtask ci                              # everything CI checks
```

- **Linux**: install the Vulkan driver and X11/Wayland headers, for example `mesa-vulkan-drivers libxkbcommon-dev libwayland-dev libx11-dev`.
- **macOS**: Xcode command line tools.
- **Windows**: the MSVC toolchain.

## What does not work yet

Almost everything: see [docs/PARITY.md](docs/PARITY.md), which counts every After Effects feature and its status, and [docs/ROADMAP.md](docs/ROADMAP.md) for the order of work.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md), the architecture in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), the roadmap in [docs/ROADMAP.md](docs/ROADMAP.md) and the design decisions in [docs/adr](docs/adr). Security reports: [SECURITY.md](SECURITY.md).

## Authors and full co-owners

- [j4sm1num](https://github.com/j4sm1num)
- [TopNots](https://github.com/TopNots)

## License

MISH Effects is free software under the [GNU General Public License v3.0 only](LICENSE) (`GPL-3.0-only`). You may use, study, share and modify it; if you distribute it or a modified version, you must do so under the same license and with the source code. Third-party notices: [THIRD_PARTY.md](THIRD_PARTY.md).

---

<sub>MISH Effects is an independent project, not affiliated with or endorsed by Adobe. After Effects is a trademark of Adobe.</sub>
