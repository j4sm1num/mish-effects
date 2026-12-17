# Changelog

## Unreleased
- License: GPL-3.0-only.
- Phase 0: workspace, CI, headless render of a composition background to PNG, window with empty panels, brand assets, phase 0 experiments (ADR 001-005).
- Phase 1: project model (items, folders, footage, compositions, ten layer kinds, switches, markers, parenting, stretch), property tree, keyframes (linear, Bezier, hold, auto, roving, speed and influence, spatial paths by arc length, auto-orient), time remap, freeze frame, reverse, separate dimensions, commands with undo/redo and drag grouping, `.mish` schema 1 with migration from schema 0, atomic save, crash journal and recovery, collect files, `mish-cli resave` (ADR 007).
- Phase 2: GPU compositor with a hashed render graph, texture pool, composite cache and cancellation; solids, nested and collapsed compositions, adjustment layers; all 38 blending modes tested against their formulas; track mattes (alpha, luma, inverted) from any layer; preserve transparency; mip filtering; motion blur with shutter angle, phase and samples; 8/16/32 bit; linear blending; OCIO on the GPU with ACES 1.3 and 2.0, LUT files and per-footage color spaces; recovery from a lost GPU device; visible software fallback; `.mish` schema 2; `examples/compositing.mish`; After Effects fidelity corpus (`tools/ae-reference`, `cargo xtask fidelity`, docs/FIDELITY.md) (ADR 008).
