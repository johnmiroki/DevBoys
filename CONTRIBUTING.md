# Contributing to DevBoys

Thank you for helping. DevBoys is the Rust and Tauri app in [`rust/`](rust); [`rust/README.md`](rust/README.md) explains how the code is organised and how a tool is built.

## Before you start

- For a bug, open an issue with the steps that reproduce it and the DevBoys version (Settings shows it).
- For a new tool or a large change, open an issue first so we can agree on it before you write code.
- Tools run offline. A new dependency must be pure Rust (or a JavaScript package for the UI) under the MIT, Apache 2.0, BSD, ISC, Zlib or Unicode licence, and must be credited in [`rust/THIRD-PARTY-NOTICES.md`](rust/THIRD-PARTY-NOTICES.md).

## Build and test

You need Rust (stable), Node.js and pnpm, plus the [Tauri prerequisites](https://tauri.app/start/prerequisites/) for your platform. On Linux, the XML tester also needs `libxml2-dev`.

```sh
cd rust
cargo test --workspace                          # tool logic, smart detection, CLI and MCP server
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
cd app && pnpm install && pnpm test && pnpm tauri dev
```

## Pull requests

- Every command and option of a new tool becomes an MCP tool automatically; describe its arguments clearly in the clap help.
- Test results against an outside reference (a standard's test vectors, or the output of an established tool), not only against values the code itself produced.
- Put user-facing strings in `rust/app/src/locales/en.json` and add a translation of each to every other file in that folder. The tests fail when one is missing.
- CI must pass on Windows, macOS and Linux.
