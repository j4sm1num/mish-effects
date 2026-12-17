# Contributing

The project is in phase 0 (scaffolding). Before a pull request:

1. `cargo xtask ci` passes (fmt, clippy with no warnings, tests, cargo deny, dependency layers).
2. A fixed bug comes with a test that failed before the fix.
3. A change to pixels comes with a reference image or a formula test; tolerances are never loosened to make a test pass.
4. No code, icons, presets or help text from Adobe products. Third-party trade names (for example vendor effect names) are not used in the interface.
5. Commits follow Conventional Commits, one idea per commit.
6. Contributions are accepted under the project license, GPL-3.0-only. New source files start with `// SPDX-License-Identifier: GPL-3.0-only`.

## Branches

- `test`: all work lands here (directly or through pull requests into `test`).
- `main`: updated only by CI. When every CI job passes on a push to `test`, the same commit is fast-forwarded to `main`. Never commit to `main` directly; if `main` ever has commits that `test` lacks, promotion stops with an error.

Architecture and rules: `docs/ARCHITECTURE.md`, roadmap: `docs/ROADMAP.md`, decisions: `docs/adr/`, feature status: `docs/PARITY.md`.
