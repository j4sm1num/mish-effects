# Lottie files for tests

`crates/mish-cli/tests/lottie.rs` compares what the program makes of each of them with the pictures
beside them: `mask-036.png` is frame 36 of `mask.json`, drawn by
[lottie-web](https://github.com/airbnb/lottie-web) 5.13.0, its SVG renderer, on white. The same test
writes each of them again and compares that with what was read.
`crates/mish-interop/src/lottie/tests.rs` reads each of them damaged.

These were made for this folder: `effects`, `masks-own`, `motion`, `nested`, `operations`, `paint`,
`text`, and `metadata-started`, which is `metadata` with a start for its layers: without one the
player draws nothing, so the original has no picture here.

All others are from the
[Lottie Specification](https://github.com/lottie/lottie-spec) of the Lottie Animation Community,
commit `4b55957472f8718e34e9c1298f0e8f021b6c597f`, under the
[Community Specification License 1.0](https://github.com/CommunitySpecification/1.0); its code is under
the MIT licence. They are as they were there. Those whose names begin with `invalid`, and the two
whose pictures are not inside or are broken, are there for what is said about them.

To compare the files of another folder, and see the numbers:

```sh
MISH_LOTTIE_FILES=<folder> cargo test -p mish-cli --test lottie -- --nocapture
```

`MISH_LOTTIE_WRITTEN=<folder>` keeps what was written, to open it in a player.
