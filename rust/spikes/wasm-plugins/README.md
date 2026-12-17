# Spike: tools as WebAssembly plugins

An experiment to decide whether DevBoys tools should be WebAssembly (WASI preview 2) components loaded at runtime instead of compiled-in crates. It is not part of the main workspace or the app.

## What is here

| Path | What it is |
| --- | --- |
| `wit/devboys-plugin.wit` | The plugin interface: tool info, translations, a declarative view, `invoke`, CLI commands, smart-detection declarations, and file access through handles (a plugin never sees a path). A second world sketches stateful tools (sessions and progress) and is only checked as valid WIT |
| `guests/base64-text`, `guests/color-blindness` | Two tools built as plugins, reusing the real crates unchanged |
| `guests/group-probe` | One component holding 29 tools, used to check that each crate compiles and runs in WebAssembly |
| `host/` | A wasmtime host with limits (300 ms per call, 64 MiB memory), a CLI built from the plugins' declarations, tests and a benchmark |
| `views/` | Draft declarative views for the two plugins, loaded and checked by the host's tests |
| `feasibility/check-all.sh` | Compiles each tool crate for `wasm32-wasip2` |

Run `./build-plugins.sh && cargo test --release && cargo run --release --example bench` in this folder.

## Findings

- **The logic ports.** 29 of 30 tools compile to `wasm32-wasip2`, and every operation tried returned the same JSON as the native build. The XML/XSD tester does not compile, because it links libxml2 (a WASI build of libxml2 looks possible, about 2 to 5 days). Runtime problems found: the local time zone is always UTC, file paths do not exist in the sandbox, and threads trap.
- **Size and speed.** The Base64 plugin is 212 KB and loads from a precompiled cache in under 1 ms. Calls are 2 to 3 times slower than native and run on one thread: the color blindness simulation of a 1000×1000 image takes 135 ms instead of 44 ms.
- **The sandbox holds.** Plugins have no file system, network or environment, and the call timeout and memory limit work. It does not protect the integrity of results, clipboard text sent to a plugin's detector, or HTML a plugin renders into the web view.
- **Declarative views do not fit the hard tools.** Date Converter and Image Converter need a stateful session protocol; JWT, RegEx tester and Text Analyzer need schema extensions. No renderer was built.

## Decision

The 30 built-in tools stay native, with their React pages. WebAssembly is only worth adding as a way for third parties to add tools, behind the same interface as the built-ins: about 4 to 5 weeks of work, not started. Moving the built-in tools to plugins was estimated at 3 to 4 person-months, for slower tools and an unsolved XML tester.
