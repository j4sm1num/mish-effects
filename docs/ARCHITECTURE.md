# Architecture

This document describes how MISH Effects is built and the rules the code follows. Decisions that came from measurements are in [docs/adr](adr). The order of work is in [ROADMAP.md](ROADMAP.md).

## Principles

1. **No fake features.** A feature that does not work is not in the interface, and [PARITY.md](PARITY.md) says "нет" (no). `todo!()` and `unimplemented!()` are denied by clippy.
2. **Done means proven.** A test, a reference image or a screenshot, not a claim.
3. **Clean-room.** No decompiled or leaked Adobe code, no Adobe icons, presets or help text. Generic terms (Gaussian Blur, Levels) are fine; third-party trade names (vendor effect names) are not used in the interface.
4. **One path for every change.** The UI, scripts, the CLI and automation all go through the same `Command`. The UI never mutates the model directly.
5. **The UI thread never waits** for disk, decoders, the GPU or expressions.
6. **Bad input does not crash the program.** A broken file, a bad expression or a crashed plugin shows an error on its layer; the rest of the project keeps working.
7. **Tests are not weakened to pass.** A reference image changes only in its own commit with the reason.
8. **No invented numbers.** Performance figures appear only in [BENCH.md](BENCH.md), with hardware, date and command.

## Processes

```
┌──────────────── mish (main process) ───────────────────┐
│  UI thread ──commands──▶ model ──snapshot──▶ render    │
│      ▲                                        │        │
│      └──────── finished texture ◀─── GPU ◀────┘        │
└───────┬─────────────────────┬──────────────────┬───────┘
   shared memory         shared memory      shared memory
┌───────▼────────┐  ┌─────────▼────────┐  ┌──────▼──────┐
│ mish-media     │  │ mish-ofx-host    │  │ mish-render │
│ FFmpeg,        │  │ third-party      │  │ background  │
│ sandboxed      │  │ plugins          │  │ export      │
└────────────────┘  └──────────────────┘  └─────────────┘
```

FFmpeg and third-party plugins run in their own processes. If they crash, the main process restarts the helper and shows an error on the layer. Frames move through shared memory ([ADR 001](adr/001-ipc-shared-memory.md)).

## Crates

| Crate | Responsibility |
|---|---|
| `mish-core` | Project, compositions, layers, properties, time, commands, undo. No GPU, no I/O |
| `mish-anim` | Keyframes, interpolation, motion paths, property evaluation |
| `mish-expr` | Expression and scripting engine |
| `mish-project` | The `.mish` format, autosave, migrations, collect files |
| `mish-color` | Color spaces, OCIO, LUTs |
| `mish-gpu` | Device, texture pool, pipeline cache, pass graph |
| `mish-render` | Frame from snapshot: graph, blending, masks, cache |
| `mish-vector` | Shapes, masks, strokes, path operations |
| `mish-text` | Text layout and animators |
| `mish-effects` | Built-in effects |
| `mish-scene3d` | Cameras, lights, meshes, shadows |
| `mish-media` | Client of the media helper: protocol, shared memory, frame conversion, footage timing |
| `mish-media-helper` | The helper process: decoding and encoding with FFmpeg. The only crate that links FFmpeg ([ADR 009](adr/009-media-helper.md)). Layers and objects of OpenEXR are read there without it ([ADR 061](adr/061-footage-read-right.md)) |
| `mish-audio` | Mixer, effects, A/V sync |
| `mish-track` | Tracking, stabilization, camera solver |
| `mish-plugin` | OpenFX, WASM, public SDK |
| `mish-interop` | Files of other programs: SVG as layers ([ADR 059](adr/059-svg-as-shapes.md), [ADR 062](adr/062-svg-whole.md)), PDF and Illustrator files by way of it ([ADR 063](adr/063-pages-as-shapes.md)), PSD files with their layers ([ADR 065](adr/065-psd-as-layers.md)), Lottie animations, which are also written ([ADR 067](adr/067-lottie-both-ways.md)); later After Effects |
| `mish-export` | Writing compositions to movies, image sequences and sound files: the CLI's export and the window's render queue; proxies of footage ([ADR 064](adr/064-proxies-made-here.md)) |
| `mish-finder` | What Finder asks the program to open, on macOS |
| `mish-app` | The application window |
| `mish-cli` | Headless rendering and control |
| `xtask` | CI, icons, parity, fidelity, benchmarks, release |

Dependencies only point down: `core` knows nothing about the GPU, `render` knows nothing about the UI. `cargo xtask layers` enforces this in CI; the allowed edges are in `xtask/src/layers.rs`.

## Stack

| Area | Choice |
|---|---|
| Language | Rust stable, edition 2024, pinned by `rust-toolchain.toml` |
| GPU | `wgpu` 30, WGSL shaders (Metal, Vulkan, DX12). `wgpu`, `egui` and `vello` are upgraded together only |
| UI | `eframe`/`egui` 0.38, `egui_dock` 0.23; timeline, graph editor and viewport are custom widgets ([ADR 002](adr/002-timeline-egui.md)) |
| Vector | `kurbo`, `vello` (coverage only for 16/32-bit; fills in our own shaders) |
| Text | `parley`, `skrifa` |
| Video | FFmpeg in a separate process |
| Audio | `cpal`, `symphonia`, `rubato` |
| Color | `ocio` behind a `ColorEngine` trait ([ADR 004](adr/004-ocio.md)) |
| Expressions | `rquickjs` on a thread of its own ([ADR 005](adr/005-expressions-quickjs.md), [ADR 026](adr/026-expressions.md)) |
| Plugins | OpenFX host, WASM through `wasmtime` |
| Model | `imbl` persistent structures |

## Decisions that are expensive to change

- **Time** is an `i64` in flicks (1/705 600 000 s). 23.976, 29.97, 59.94 fps and 44.1/48/96 kHz are exact. `f64` time only inside expressions and time remapping.
- **Model** is an immutable snapshot on `imbl`. Rendering takes a snapshot without locks; undo keeps old snapshots. Every object has a stable ID.
- **A frame is a pure function**: `render(snapshot, comp, time, quality) -> texture`. Simulations keep checkpoints so frame 500 is the same when scrubbing and when jumping.
- **Render graph and cache**: every node hashes its inputs and parameters; a matching hash comes from the cache (VRAM, RAM, disk).
- **Precision**: working textures are `rgba16float` or `rgba32float`, premultiplied alpha. 8-bit mode is emulated by rounding. Every pass rounds to the nearest half itself (`stored` in `common.wgsl`), since drivers differ: Apple's cut the rest off. `rgba32float` filtering and blending are not on every GPU, so there is a shader fallback.
- **Two color modes**: classic gamma-space blending (what users of other tools expect) and linear blending with OCIO.
- **Layer order**: source, masks, effects, transform, layer styles, matte, blending; with the known exceptions (continuous rasterize, collapse transformations, adjustment layers, 3D layers).
- **Effects**: one description gives an effect its parameters, uniforms, bounds, passes, documentation and random tests ([ADR 022](adr/022-effects.md), [EFFECTS.md](EFFECTS.md)). A layer with effects is drawn on a picture of its own first, with its masks; lengths and places reach the shader in pixels of that picture, so every resolution looks the same. The panels are made from the same descriptions. Presets are files of their own ([ADR 023](adr/023-presets.md)).
- **Memory**: a 4K `rgba16float` frame is 66 MB; caches are compressed and capped per level; preview supports 1/2, 1/4 and auto resolution; images larger than the texture limit are tiled.

## Tests

| Kind | What it catches |
|---|---|
| Unit and property tests | time, interpolation, undo, file format, path operations |
| Reference images | any change to pixels (FLIP metric and max error) |
| Cross-backend | Metal, Vulkan and DX12 render the same |
| Fidelity | `cargo xtask fidelity` against frames rendered in After Effects |
| UI | `egui_kittest` scenarios and panel snapshots |
| Fuzzing | damaged `.mish` files, crash journals and messages of the media helper, both ways (`tests/fuzz.rs` in four crates and `tests/liar.rs`, on `tools/fuzz`): a short run with every `cargo test`, an hour with `MISH_FUZZ_MINUTES=60`; damaged SVG, PSD and Lottie files in the tests of `mish-interop`; later `.aep`, LUTs |
| Benchmarks | a slowdown over 10 % blocks the merge |
| Endurance | leaks, memory growth, GPU loss |

Every fixed bug gets a test that failed before the fix. Software GPUs in CI check pixels, not speed.

## Performance budgets

Targets, not results. Reference machines: an Apple M-series Mac with 16 GB, a PC with an RTX 3060-class GPU and 32 GB.

| What | Target |
|---|---|
| Launch to a working window | under 1.5 s |
| UI frame with 500 layers in the timeline, p99 | under 8 ms |
| Response while dragging a value, 1080p, 10 layers | under 33 ms |
| Playback from cache, 4K 30 fps | 0 dropped frames in 60 s |
| 1080p, 20 layers, 5 effects, uncached | 24 fps or more |
| 1000 `wiggle` expressions | under 4 ms per frame |
| Opening a 1000-layer project | under 1 s |
| GPU-to-RAM readbacks during preview | 0 |

## Security

- **Code.** `#![forbid(unsafe_code)]` everywhere except `mish-gpu`, `mish-media`, `mish-media-helper`, `mish-plugin` and bindings, and `mish-finder` as a single exception ([ADR 035](adr/035-projects-from-finder.md)). There, each `unsafe` block is small, has a `// SAFETY:` comment and a test. No `unwrap()` on outside data (clippy).
- **Untrusted files.** Decoders run sandboxed, with no network, no writing and only the files that the main process opened for them ([ADR 020](adr/020-sandbox.md)). Linux: Landlock and seccomp; macOS: Seatbelt; Windows: an AppContainer in a job object. Limits on sizes, durations, nesting and counts; overflow checks when sizing buffers.
- **Projects.** Opening a project never runs anything. Scripts need consent. Paths from archives cannot escape the allowed folders.
- **User data.** Atomic writes, a command journal, a history of earlier versions in the program's own folder ([ADR 011](adr/011-safety-of-work.md)), integrity checks on open. An older version never damages a file from a newer one.
- **Supply chain.** `cargo deny` for licenses and advisories, pinned versions, SBOMs and signed releases.
- **Privacy.** No telemetry. Crash reports are saved locally and sent only by the user after seeing the content. The program goes online only to look for updates: when asked to, or at start if the user chose that on the first run. The request to GitHub says nothing about the user or their projects.
