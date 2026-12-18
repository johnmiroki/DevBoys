# DevBoys: DevToys in Rust and Tauri

This folder is DevBoys, the Rust and Tauri port of [DevToys](https://github.com/DevToys-app/DevToys). It replaces the .NET app, which has been removed from this repository; it remains in the [DevToys repository](https://github.com/DevToys-app/DevToys). The crates keep `devtoys-` names because they port DevToys code. The app and the CLI binary are named `DevBoys` and `devboys`.

## Layout

| Path | What it is |
| --- | --- |
| `crates/devtoys-api` | Types shared by every tool: `ToolInfo`, `ToolEntry`, `ToolError`, `call`, `BinaryInput`, data type names, CLI input/output helpers |
| `crates/tools-*` | One crate per tool group (converters, encoders-decoders, formatters, generators, graphic, testers, text). Each module is one tool: its logic, its GUI operations, its CLI subcommand and its tests |
| `crates/devtoys-core` | Registry of all groups and tools, `invoke` dispatch, smart detection |
| `crates/devtoys-cli` | The `devboys` command line, built from each group's `Command` enum, and the MCP server (`devboys mcp`, or the app binary started with `mcp`). Each command is one MCP tool whose input schema comes from its clap arguments; a call runs the command line in a child process |
| `spikes/wasm-plugins` | Experiment, not part of the build: tools as WebAssembly plugins. Its [findings](spikes/wasm-plugins/README.md) are why the built-in tools stay native |
| `crates/devtoys-dev-server` | Development only: serves the Tauri commands over HTTP on 127.0.0.1:1430 so the UI can run in a browser |
| `app/src-tauri` | Tauri desktop host: commands, settings storage, clipboard, window state |
| `app/src` | React + TypeScript UI: the shell (navigation, search, settings, smart detection) and one page per tool |

## How a tool is built

A tool module exports `ENTRY: ToolEntry`, which holds the static `ToolInfo` (id, group, icon, i18n namespace, accepted data types) and an `invoke(op, payload)` function.

- **GUI operations.** `invoke` matches an operation name and uses `devtoys_api::call` to deserialize a request struct and serialize a response struct. Use serde `rename_all = "camelCase"`, so the UI exchanges plain JSON. Logic is a set of pure functions the UI calls through operations. The UI re-runs an operation whenever an input or option changes.
- **Binary data.** Files and images come in as `BinaryInput` (`{ "path": ... }` or `{ "base64": ... }`). Images and other binary data go back to the UI as base64 strings.
- **User-facing messages.** When the original resource file has a string for a message (for example `InvalidBase64`), the response carries that resource key and the UI translates it. Other messages, such as parser errors from a library, are passed through as text.
- **CLI.** A `clap::Args` struct and a `run(args) -> anyhow::Result<i32>`, registered as a variant of the group's `Command` enum. Command names, aliases and option names follow the original DevToys CLI (for example `base64`/`b64` with `--input/-i`, `--outputFile/-o`).
- **MCP.** Each CLI command is also an MCP tool, so the command's `about` and each argument's `help` are what an AI assistant reads. Make them precise, use `ValueEnum` for choices (they become JSON enums), typed parsers for numbers and `SetTrue` for flags, and print only the result. Add the tool to `TOOL_COMMANDS` in `devtoys-cli/src/mcp.rs` so smart detection can name it; a test fails until you do.
- **Tests.** Unit tests live next to the logic. They port the cases from the original `DevToys.Tools.UnitTests` project.

## How a tool page is built

Each tool has a page at `app/src/tools/<Group>/<ToolId>.tsx`. Its default export is a React component taking `ToolPageProps` (`toolId`, and `incoming` for data handed over by smart detection). `app/src/tools/index.ts` maps tool ids to lazily loaded pages. `app/src/tools/EncodersDecoders/Base64TextEncoderDecoder.tsx` is the reference page.

- **Running operations.** `useToolOperation(toolId, op, request)` re-runs an operation whenever the request changes, by value, debounced. It keeps only the latest response, which replaces the original tools' cancel-and-restart pattern. Pass `null` to skip running. For one-off actions such as a Generate button, call `invokeTool(toolId, op, payload)` from `app/src/api.ts`.
- **Persisted options.** Use `useToolSetting(toolId, key, default)`, named like the original `SettingDefinition`s so that options survive restarts.
- **Text.** Strings come from `useTranslation('<ResxNamespace>')`. Placeholders such as `{0}` are filled with `formatString`.
- **Component kit.** Everything is exported from `app/src/kit`:
  - `Setting`, `SettingGroup`, `Switch`, `Select`, `NumberInput`, `TextInput` (optionally copyable or password), `Button`, `IconButton`, `CopyButton`
  - `Label`, `InfoBar`, `Stack`, `Card`, `ProgressRing`, `ProgressBar`, `SplitView`
  - `TextEditor`: Monaco, with a command bar, language, wrap mode, highlights and full screen
  - `DiffEditor`, `FileSelector` (native dialog and drag and drop, returning paths), `ImageViewer` (base64 image with copy and save), `DataGrid`, `WebView` (sandboxed HTML)
  - `Glyph`: Fluent icon glyphs
  - File helpers: `pickFiles`, `saveTextAs`, `saveBinaryAs`
  - `formatBytes`
- **Layout.** The page fills the tool body. Wrap an editor in `<div className="fill">` to make it take the remaining height.

## Localization

Strings live in `app/src/locales/<locale>.json`, one namespace per tool or page, for example `Base64TextEncoderDecoder`. `en.json` is the source. The strings of the original tools came from the DevToys `.resx` files and their community translations; DevBoys translated the strings the community had left in English, and translates every string it adds, into all 43 languages. `app/src/i18n.test.ts` fails when a locale lacks a string, changes its `{0}` placeholders, or names DevToys outside the credit.

## Build

```sh
cargo test --workspace          # all tool logic
cargo run -p devtoys-cli -- --help
cd app && pnpm install && pnpm tauri dev
```

To work on the UI in a regular browser, with its developer tools or browser automation, run `pnpm dev:web` in `app` and open http://localhost:1420. `app/src/dev/browserShim.ts` stands in for the Tauri runtime in development builds: tool calls, smart detection and settings go to the dev server, and settings last only while it runs. File dialogs, drag and drop and window controls do nothing there.

Linux needs libxml2 development headers for the XML tester (`libxml2-dev`). macOS uses the SDK's libxml2.

## Release

Pushing a tag that starts with `v` runs `.github/workflows/rust-release.yml`, which builds the macOS, Windows and Linux packages and attaches them to a draft prerelease on GitHub. Publish the draft after checking the packages.
