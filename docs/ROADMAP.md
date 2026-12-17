# Roadmap

Phases run in order. A phase is closed when every item in "Done when" is proven by a test, a reference image or a screenshot. Feature status is tracked in [PARITY.md](PARITY.md); the feature target is After Effects 27.0.

| # | Phase | Done when |
|---|---|---|
| 0 | Scaffolding: workspace, CI on three systems, window with empty panels, headless renderer, brand, experiments | `cargo xtask ci` is green on macOS, Windows and Linux; experiments recorded as ADRs |
| 1 | Core: project, compositions, layers, properties, keyframes, commands with undo, `.mish` format, atomic save and crash recovery | 1000 random commands undo byte for byte; save/load loses nothing; 200 kills during save lose no project |
| 2 | Render core and color: render graph, transforms, motion blur, 38 blend modes, mattes, precomps, 8/16/32-bit, OCIO, software fallback, GPU loss recovery, fidelity corpus | every blend mode within 1/1024 of a CPU formula at 16-bit; Metal, Vulkan, DX12 agree within tolerance |
| 3 | Media and audio: media process, hardware decoding, formats, footage interpretation, variable frame rate, audio engine, first export | 100 random frames from 60 files match reference `ffmpeg`; A/V drift under half a frame in 10 min; a killed decoder restarts |
| 4 | Interface, **version 0.1**: own visual design (neutral dark grey base, black and light variants, own icon set), panels, timeline, graph editor, viewport, own shortcut scheme with a shortcut editor, command palette, language setting (English, Russian), update check (manual or at every launch, chosen in settings), accessibility | an automated UI test imports video, adds a title, animates it and exports mp4; 500-layer timeline within budget; installers for three systems put the app in the Start menu, Applications and the Linux app menu |
| 5 | Cache and smooth preview: three-level cache, parallel and idle rendering, adaptive resolution, per-layer profiler, benchmark scenes | preview budgets met; 2 h of random editing stays within memory limits |
| 6 | Shapes, masks, paint, rotoscoping, puppet | reference frame and degenerate-path property tests for every operation |
| 7 | Text: layout, scripts, variable fonts, animators, text on path | references for 12 writing systems; 2000 characters with three animators within budget |
| 8 | Expressions and scripting: object model, editor, sandbox, dependency graph, fast path, baking, project scripts | infinite loops stop at the limit; 1000 `wiggle` within budget; 50 public examples give correct results |
| 9 | Effects in waves: essentials, compositing, time and generators, simulation, stylize, layer styles and audio | every effect has a reference, a NaN test and a 4K timing; 10 000 random-parameter runs without a crash |
| 10 | 3D: classic and advanced 3D, glTF, PBR, HDRI, extrusion, gizmos, multiple views, AOV passes | scenes match on three GPU backends; Khronos glTF samples render correctly |
| 11 | Tracking and smart masks: point, planar, face trackers, stabilization, camera solver, local ML segmentation, content-aware fill | point tracker error under 0.2 px on synthetic footage |
| 12 | Render queue and delivery: all output formats, HDR metadata, background and distributed rendering | every output passes `ffprobe` and opens in two players; a killed render resumes |
| 13 | Interchange: SVG, PSD, AI, Lottie, After Effects migration (export script and `.aep` reader), OTIO/FCPXML | 20 projects migrate with an accurate report; no broken import crashes the program |
| 14 | Plugins and automation: OpenFX host, WGSL and WASM SDK, local automation server | crashing, hanging and memory-hungry plugins do not disturb work |
| 15 | Accuracy, speed, robustness: full fidelity pass, comparison with After Effects, 24 h fuzzing, 8 h endurance, independent audit | no open crashes; budgets met; every PARITY row has evidence |
| 16 | Release 1.0: signed installers for all systems, verified update install with rollback, documentation site, demo projects | a clean VM of each system installs, opens a demo, renders and uninstalls cleanly |

Out of scope: Adobe cloud services (generative features, Stock, Libraries, Team Projects) and binary After Effects plugins (`.aex`, `.plugin`), which use a separate SDK license and a foreign ABI.
