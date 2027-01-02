# PSD files for tests

`crates/mish-cli/tests/psd.rs` compares the picture the program makes of the layers of each of them
with the whole picture that Photoshop has put into the same file, and
`crates/mish-interop/src/psd/tests.rs` reads each of them damaged.

They are from the tests of [psd-tools](https://github.com/psd-tools/psd-tools), commit
`d9d29f726ac15047eaabb27297cada8161fe173d`, under its licence, which is in `LICENSE`. Of what such
a file says about itself only the colour profile and whether it has a whole picture is left: the
rest, such as its history, the program does not read.

To compare all files of a folder instead, and see the numbers:

```sh
MISH_PSD_FILES=<folder> cargo test -p mish-cli --test psd -- --nocapture
```
