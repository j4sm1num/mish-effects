# Working on the code

What is not seen from the code itself, and has cost somebody an evening.

## Commands

```sh
cargo xtask ci          # everything CI checks: format, clippy, tests, licences, layers
cargo xtask layers      # which crate may use which, xtask/src/layers.rs
cargo xtask parity      # counts docs/PARITY.md again
cargo xtask icons       # all icons from assets/brand
```

- Tests that need a graphics card or FFmpeg are skipped without them. `MISH_REQUIRE_GPU=1 MISH_REQUIRE_FFMPEG=1` makes them fail instead.
- To run all tests quickly, build them once with `cargo test --workspace --no-run`. `-p` for some crates makes cargo build everything again, because their features differ.
- `target/debug/incremental` grows to tens of gigabytes. It can be deleted at any time.
- Every checkout builds into a `target` of its own. Do not point `CARGO_TARGET_DIR` of a second checkout, or of a git worktree, at the `target` of the first: cargo names the crates of the workspace by their paths from its root and goes by the times of files, so it takes libraries built from the other checkout for its own. A test then fails on code that is not there, or passes on it, and says nothing of either. A checkout where no Rust was changed needs no build at all: check its commit in the first one, `git switch --detach <commit>`.
- A `target` is 25 to 35 GB. `cargo clean` in a checkout that is done gives them back.
- `MISH_NO_SYSTEM_FONTS=1 cargo test -p mish-app` runs as on a computer without fonts for Arabic, Chinese and others.

## Pictures

- A change to pixels comes with a test against a formula or with a reference image, `MISH_UPDATE_GOLDEN=1`. A reference changes in a commit of its own that says why.
- Look at the picture yourself: `cargo run -p mish-cli -- render --project examples/hello.mish --comp Main --frame 0 --out out/f.png`, and `cargo run -p mish-app -- --open examples/hello.mish --screenshot out/window.png`.
- `f32` numbers in `.mish` files have at most seven digits, or saving does not give the same bytes.

## Shaders

They run on Metal, Vulkan and Direct3D, and each has its own idea of the rules.

- **Count places from the pixel** (`@builtin(position)`), not from what comes out of the vertex shader: graphics cards round the corners of a triangle, each in its own way.
- **Nothing long inside a loop.** A formula with many branches that was worked out in the loop over the places of a pixel lost all of them but one on Macs with Intel. Work it out before the loop.
- **No two loops in each other whose ends the compiler can work out:** Direct3D unrolls them and gives up (X3511).
- **Nothing usual lands on a half before `round`:** one card goes up and the other down. Move the step by 0.00001 and see whether the reference changes.
- `sin`, `atan` and the like differ between cards in the fourth digit. `turns.wgsl` has our own.
- **No `dpdx` of what a long loop made.** Mesa's llvmpipe 25.2, which draws on the Linux check, had one pixel of a frame wrong. Put the values into a picture and take the difference of its pixels, as `pulled.wgsl` does. To see it on Windows, unpack a Mesa build and start the test with `WGPU_BACKEND=vulkan` and `VK_DRIVER_FILES` set to its `lvp_icd.x86_64.json`.
- A pass reads each pixel at most about a hundred times: a card that takes seconds is reset by the system.

## Paths

- `winding` of `kurbo` 0.13.1 is wrong for about one place in a hundred thousand, up to a unit from the edge. Tests that ask whether a place is inside use `turns` in `mish-vector/src/sweep.rs`.
- Its `stroke` can give an outline with NaN for a curve with a handle at one end only: `geometry::outline` looks for that.

## The window

- On the device of the window only the thread of the window gives work to the graphics card (`Gpu::submit_through`), or a change of size brings the program down.
- Tests that open a graphics device take a turn first, `gpu()` or `gpu_turn()` in `app/viewer_tests.rs`. It also keeps the drivers loaded (`mish_gpu::keep_drivers`). Loaded and unloaded for every device, those of NVIDIA and AMD on Windows crashed the tests now and then with 0xc0000005 (`nvoglv64.dll`, `amdihk64.dll_unloaded`), and a device took 1.3 s to open and close, not 0.23 s (RTX 4080, 02.01.2027).
- `get_current_texture` may say `Occluded` for the first frame. That is no mistake: ask again.
- New strings go into `i18n/en` and `i18n/ru`. The other languages show the English one until it is translated.

## Media

- An audio decoder needs `pkt_timebase`, or MP3 is off by 25 ms.
- Only `mish-media-helper` links FFmpeg, and it runs in a sandbox (ADR 020).
