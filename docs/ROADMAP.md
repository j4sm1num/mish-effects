# Roadmap

The work is ordered by releases. Each release is a program someone can use for a kind of work they could not do with the one before, and it closes when every line of its "Done when" is proven by a test, a reference image, a measurement or a screenshot. Feature status is in [PARITY.md](PARITY.md); the feature target is After Effects 27.0.

Rewritten on 22 December 2026. The first roadmap had 17 phases, one subsystem after another. A review of the whole code showed where that led: the engine blends, mattes, nests, parents and manages colour, while the window reached 17 of the project's 33 commands and 2 of a layer's 10 switches. Phase 4 looked nearly finished, and nobody could have finished a job with it. So releases now cut through all layers, from the model to the button, and two kinds of work run side by side.

## Rules

1. **A feature is done when it is in the window.** Model, rendering, control, undo, both languages, the keyboard, a test. An engine feature without a control counts as partial in the parity table.
2. **Every release has a scenario** that an automated test plays through the interface, from an empty project to a finished file.
3. **Safety of work comes first.** A fault that can lose or damage a project stops everything else.
4. **Debts have a release.** What a decision record puts off is listed below with the release that pays for it.
5. **Nothing waits for the whole.** Parallel tracks touch different crates; what they share is listed in the release.

## Where we are

Phases 0 to 3 are closed, on macOS (Apple silicon and Intel), Windows and Linux: the model with undo and a crash journal, rendering with 38 blend modes and ACES, decoding and encoding in a separate process, sound that leads the picture. Of phase 4 there are the panels, timeline, graph editor, viewer tools, themes, two languages, shortcuts, keyboard access, installers and the update check. Release 0.1 is what phase 4 still lacks.

## Releases

| Release | For whom it is enough | Contents | Was phase |
|---|---|---|---|
| **0.1 A first film** | someone who cuts, titles and animates a short film | everything the engine already does, in the window; autosave | rest of 4, debts of 1 and 3 |
| **0.2 Smooth** | the same, on real footage and long compositions | cache, background rendering, benchmarks; masks and basic shapes | 5, first half of 6 |
| **0.3 Look** | motion design with colour and glow | effect framework, first wave of effects; all shape operations | 9 (base, wave A), 6 |
| **0.4 Type and logic** | titles, lower thirds, templates | text animators, 12 writing systems; expressions | 7, 8 |
| **0.5 Compositing** | keying and cleaning up shots | keying, mattes, distortion, time effects, paint, rotoscoping, point tracking, stabilisation | 9 (waves B, C), 6 (rest), 11 (first half) |
| **0.6 Moving in, handing over** | people who come from After Effects, and studios | project migration, SVG, PSD, Lottie, every output format, HDR, render in the background | 12, 13 |
| **0.7 Space** | 3D titles and product shots | classic and advanced 3D, per-character 3D | 10, rest of 7 |
| **0.8 Rich** | effects-heavy work | simulation, stylising, layer styles, sound effects, puppet, planar and camera tracking, object selection | 9 (waves D, E, F), 6 (puppet), 11 (rest) |
| **0.9 Open** | plugin authors, pipelines | OpenFX host, WGSL and WASM plugins, scripting, automation server | 14, rest of 8 |
| **1.0** | everyone | accuracy, speed, robustness, signed installers, documentation | 15, 16 |

### 0.1 A first film

- **Layers:** duplicate, copy, cut and paste (layers and keyframes), change the order by dragging and from the keyboard, move several at once, rename in place, null and adjustment layers, precompose, replace the source, colour labels.
- **Timeline:** every switch the engine honours (video, sound, solo, shy, lock, motion blur, adjustment, collapse, guide), blending mode, track matte, parent; all property groups (text, sound, time remap), not only the transform; time stretch, reverse, freeze, separate dimensions; markers.
- **Project:** folders, moving, renaming and removing items, search; importing folders and image sequences found by themselves; interpret footage, replace, find missing files, proxies, collect files; project settings with bit depth and colour management.
- **Safety:** autosave with a history, recovery of projects never saved, one project open in two windows noticed.
- **Playback:** loops without a gap, survives a lost sound device, follows changed footage.

Done when:
- the scenario passes: import footage and an image sequence, build two compositions, precompose, matte, blend, parent, animate, add sound with keyframed levels, save, export, open again;
- every command of the model can be given from the window, and a test compares the two lists;
- the program killed at any moment, also before the first save, loses no more than the last second of work;
- installers put it in the menu of three systems and remove it cleanly (automatic on macOS, Ubuntu, Debian, Fedora and Windows);
- the README shows it as it is.

### 0.2 Smooth

- **Cache:** video memory, main memory, disk, each with a limit; eviction by the cost of drawing again; kept between runs; shown in the timeline.
- **Rendering ahead:** several frames at once, around the playhead and when idle; lower resolution while dragging.
- **Fast path for footage:** YUV to RGB in a shader, hardware frames to the GPU without a copy, no upload of a still on every frame.
- **Measuring:** time per layer in the timeline, ten benchmark scenes, `cargo xtask bench`, CI stops a slowdown of over 10 %.
- **Vector base:** paths, pen, rectangle, ellipse, polygon, star, fill, stroke, gradients; masks with every mode, feather, expansion, opacity and animated paths.

Done when: the preview budgets of [ARCHITECTURE.md](ARCHITECTURE.md) are met and recorded in [BENCH.md](BENCH.md); two hours of random editing stay within the memory limits; editing the top layer draws only it again; a reference image and a degenerate-path test for each shape and mask mode; an animated mask in 4K within budget.

### 0.3 Look

- **Effect framework:** one description gives the parameters, controls, keyframes, documentation and tests; passes, layer bounds, reduced resolution; shaders reload while running; Effect Controls and Effects & Presets panels; presets.
- **Wave A:** blurs, sharpen, curves, levels, hue and saturation, exposure, tint, tritone, photo filter, colour balance, LUT, glow, shadow, fill, gradients, fractal noise, transform, motion tile, mirror, offset, wipes.
- **Shape operations:** trim, repeater, round corners, offset, zig-zag, pucker and bloat, twist, wiggle, merge, taper and dashes.

Done when: every effect has a reference image, a NaN test and a 4K timing; 10 000 runs with random parameters without a crash; every shape operation has a reference image.

### 0.4 Type and logic

- **Text:** paragraph boxes, system fonts and fallback, right-to-left, Indic, Chinese and Japanese, emoji, vertical text, OpenType features, variable fonts with animated axes, per-character styles, animators and selectors, text on a path, text to shapes.
- **Expressions:** the familiar object model, sandbox with time and memory limits, dependency graph, fast path for common forms, editor, pick-whip, controls, baking to keyframes.

Done when: references for 12 writing systems; 2000 characters with three animators within budget; an endless loop stops at the limit and the window does not notice; 1000 `wiggle` within budget; 50 public examples give the right results.

### 0.5 Compositing

Waves B (keying, spill, mattes, channels, displacement, warps, lens, grain, Cryptomatte) and C (echo, posterize time, optical flow, pixel motion blur, strokes, lightning, cells, sound spectrum) of the effects; brush, clone and eraser; rotoscoping; point tracker, mask tracker and stabilisation.

Done when: the conditions of 0.3 for each effect; point tracker error under 0.2 px on synthetic footage; a green-screen shot goes from footage to a finished composite in the scenario.

### 0.6 Moving in, handing over

After Effects projects through an export script that runs there, then `.aep` and `.aepx` directly; an honest report of what came over; SVG as shapes, PSD with layers, AI, Lottie both ways, OTIO or FCPXML. Output templates and several outputs per job, pause and resume, HEVC 10-bit, AV1, VP9 with alpha, every ProRes, DNxHR, GIF, APNG, WebP, multilayer EXR, HDR10 and HLG; rendering in a separate process and on several machines; several sound tracks.

Done when: 20 projects migrate with a report that matches; every output passes `ffprobe` and opens in two players; a killed render goes on; no damaged import crashes the program.

### 0.7 Space

3D layers, cameras, lights, shadows, depth of field; glTF and OBJ with animation, PBR, HDRI, extrusion, primitives; gizmos and several views; depth, normal and ID passes; per-character 3D.

Done when: scenes match on three GPU backends; the Khronos glTF samples render correctly; 3D, 2D and adjustment layers interleave as they should.

### 0.8 Rich

Waves D (particles, rain, snow, water, shatter), E (cartoon, glitch, halftone, pixel sorting and others) and F (nine layer styles, VR, sound effects); puppet; planar, face and camera tracking; object selection with a local model; content-aware fill.

Done when: the conditions of 0.3 for each effect; frame 500 of a simulation is the same reached by playing and by jumping; the camera solver restores a known path within tolerance.

### 0.9 Open

OpenFX host in its own process, WGSL and WASM plugins with limits and permissions, a template and three examples; project scripts, console, own panels, essential graphics; automation server, off by default and local only.

Done when: a plugin that crashes, hangs and eats memory does not disturb work; three open OFX plugins render correctly on three systems.

### 1.0

Every parity row with evidence; comparison with After Effects on ten scenes; 24 hours of fuzzing for every parser and the messages between processes; 8 hours of random work; an independent audit; signed and notarised installers (also ARM64, AppImage, Flatpak), verified update with rollback, documentation site, demo projects.

Done when: no open crashes; all budgets met; a clean machine of each system installs, opens a demo, renders and uninstalls without leftovers.

## Debts and the release that pays them

| Debt | From | Release |
|---|---|---|
| Decoding process without a sandbox on Windows | [ADR 020](adr/020-sandbox.md) | 0.2; public builds before that say so |
| Saving on the interface's thread | review | 0.1 |
| Playback opens device and files on every loop | review | 0.1 |
| Plan of a composition used many times grows without limit | review | 0.2 |
| Mip levels of odd and one-pixel sides | review | 0.2, with new reference images |
| Images larger than the GPU's texture limit | [ADR 008](adr/008-render-graph-blending-color.md) | 0.2 |
| Adaptive motion blur samples, nested compositions under motion blur | ADR 008 | 0.3 |
| Export writes over the old file from the first frame | review | 0.1 |
| Only one of several sound tracks | ADR 009 | 0.6 |
| VAAPI encoding, VP9 alpha | ADR 009 | 0.6 |
| Hardware decoding on D3D11VA, VAAPI and CUDA never tried by hand | ADR 009 | 0.2 |
| Nothing compared with After Effects yet: 0 rows | [FIDELITY.md](FIDELITY.md) | from 0.2 on, as soon as someone with After Effects runs the script |
| Source files over 800 lines (timeline, engine, window) | review | 0.1, before the work in them starts |

## Tracks, and where help is wanted

| Track | Crates |
|---|---|
| **Engine**: cache, effects framework, expressions, plugins | `mish-render`, `mish-effects`, `mish-expr`, `mish-plugin` |
| **Content**: timeline, shapes, masks, text, 3D | `mish-vector`, `mish-text`, `mish-scene3d`, timeline and viewer tools in `mish-app` |
| **Formats and delivery**: sandbox, codecs, import and export, packages, fuzzing | `mish-media`, `mish-media-helper`, `mish-export`, `mish-interop`, `xtask` |

The third track has nobody to itself yet. It touches little of what the others change, so it is the place to join: see [CONTRIBUTING.md](../CONTRIBUTING.md). A Linux machine and access to After Effects would help the most, as the project lacks both.

Out of scope: Adobe cloud services (generative features, Stock, Libraries, Team Projects) and binary After Effects plugins (`.aex`, `.plugin`), which use a separate SDK license and a foreign ABI.
