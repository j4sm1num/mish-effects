# Contributing

The project works towards version 0.1; [docs/ROADMAP.md](docs/ROADMAP.md) has the order of work and the track where help is wanted most. Before a pull request:

1. `cargo xtask ci` passes (fmt, clippy with no warnings, tests, cargo deny, dependency layers).
2. A fixed bug comes with a test that failed before the fix.
3. A change to pixels comes with a reference image or a formula test; tolerances are never loosened to make a test pass.
4. No code, icons, presets or help text from Adobe products. Third-party trade names (for example vendor effect names) are not used in the interface.
5. Commits follow Conventional Commits, one idea per commit.
6. A feature reaches the window: with its control, undo, both languages and the keyboard. Until then the parity table says "частично" (partial).
7. Contributions are accepted under the project license, GPL-3.0-only. New source files start with `// SPDX-License-Identifier: GPL-3.0-only`.

## Notes in the code

Unfinished work is marked where it is, so that others can find it and pick it up:

- `// TODO(login): what and why`: not done yet; the login is who has taken it. Without a login it is free to take: add yours first.
- `// FIXME: ...`: a known fault, with the conditions that show it.
- `// HACK: ...`: a way around someone else's fault, with the version and when it can go.
- `// NOTE: ...`: something easy to break that the code does not show.

Remove the note in the commit that settles it. A note does not replace the work: `todo!()`, `unimplemented!()` and controls that do nothing are not accepted. To list them: `git grep -nE "(TODO|FIXME|HACK)(\(|:)" -- crates xtask tools scripts`.

## Branches

- `test`: all work lands here (directly or through pull requests into `test`).
- `main`: updated only by CI. When every CI job passes on a push to `test`, the same commit is fast-forwarded to `main`. Never commit to `main` directly; if `main` ever has commits that `test` lacks, promotion stops with an error.

Architecture and rules: `docs/ARCHITECTURE.md`, roadmap: `docs/ROADMAP.md`, decisions: `docs/adr/`, feature status: `docs/PARITY.md`.
