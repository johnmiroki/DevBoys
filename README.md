<h1 align="center">
  DevBoys
</h1>
<p align="center">
  DevToys, the Swiss Army knife for developers, rebuilt with Rust and Tauri, and built in to your AI assistant through MCP.
</p>

> [!NOTE]
> DevBoys is an unofficial port of [DevToys](https://github.com/DevToys-app/DevToys), created by **Etienne Baudoux** and **Benjamin Titeux** together with the DevToys contributors, designers and translators. The DevToys project has not endorsed this port and is not affiliated with it. The app's design, its 30 tools, its smart detection and the community translations it started from are their work. For the official app, go to [devtoys.app](https://devtoys.app).

## Introduction

DevToys helps with daily development tasks by offering a bundle of small tools, each built for one quick task. You don't need to paste data into untrustworthy websites to decode some text or compress an image. Smart detection picks the best tool for the data on your clipboard.

DevBoys keeps that app and replaces its .NET implementation with:

- **A Rust core.** All tool logic, smart detection and settings are pure Rust crates with unit tests. Many test cases are ported from the original DevToys test suite.
- **A Tauri desktop app.** One codebase uses the system webview on Windows, macOS and Linux. It replaces the three .NET hosts (WPF, Mac Catalyst and GTK) and the Blazor UI. The UI is React and TypeScript with the Monaco editor.
- **A Rust command line, `devboys`.** It has the same commands and options as the DevToys CLI, plus the new tools and the MCP server. See [Command line](#command-line).
- **An MCP server.** Claude, Cursor, VS Code and other AI assistants can call every tool through the [Model Context Protocol](https://modelcontextprotocol.io). See below.

## Why I created DevBoys

DevToys is one of the tools I reach for every day, and I wanted three things from it that the original does not aim for:

- **One small native app on every platform.** DevToys 2.0 runs .NET in three hosts (WPF on Windows, Mac Catalyst on macOS, GTK on Linux) around a Blazor UI. A Rust core in a Tauri shell gives one codebase, one UI and a small download on all three.
- **The tools people keep asking for.** The DevToys issue tracker holds years of requests for tools that fit the app well: subnet calculators, formatters for HTML, CSS and JavaScript, key pairs, password hashes and many more. I wanted to build the best of them.
- **Tools my AI assistant can use.** AI assistants are now part of how I develop, and they get exact transformations wrong when they do them by "thinking". The tools DevToys has are what an assistant needs, so DevBoys offers them to assistants through MCP. This is the main thing DevBoys adds.

## Approach

1. **Port first, faithfully.** I rebuilt the 30 DevToys tools with the same pages, options, command line, smart detection and community translations before adding anything. The original's unit tests were ported where they exist. Where a behaviour still differs, it is kept as an ignored test that states the reason. Once the port was complete, I removed the .NET code; the original app remains in the [DevToys repository](https://github.com/DevToys-app/DevToys).
2. **Then build what users asked for.** I ranked the 50 most valuable requests in the DevToys issue tracker and built those that fit a local, offline app with permissively licensed dependencies: 30 new tools and new options on the original ones. Requests that need the network, a language model, a background service or code under a non-permissive licence (an HTTP client, a local LLM, a tray mode, HEIF and AVIF images, Flathub and NixOS packages and a few more) are left out for now.
3. **One definition per tool.** The command line is the single definition of what a tool accepts. The MCP server builds each tool's schema from the command's options, so the app, the command line and the MCP tools cannot drift apart, and a test fails if a tool page has no command.
4. **Test against outside references.** Tests compare results with sources that do not share this code's assumptions: RFC and NIST test vectors, OpenSSL, `ssh-keygen`, `htpasswd`, the TypeScript compiler, Python and `javac`. CI runs every test on Windows, macOS and Linux.
5. **Native tools, no plugin system yet.** I prototyped tools as WebAssembly plugins in [`rust/spikes/wasm-plugins`](rust/spikes/wasm-plugins). The logic ports, but plugins run 2 to 3 times slower, some tool pages do not fit a declarative format, and moving the built-in tools would take months, so the built-in tools stay native. Whether to support third-party plugins is still open.
6. **Built with AI coding agents.** I directed the work and made the decisions. Claude Code agents wrote most of the code, one tool group per agent working in parallel, and each change had to pass the full test suite, Clippy and a browser check of every page before it was merged.
7. **Credit and licences.** DevBoys keeps the MIT licence and the original copyright notice, credits the DevToys authors and translators, and uses only dependencies under MIT, Apache 2.0, BSD, ISC, Zlib or Unicode licences. Bundled data is credited in [`rust/THIRD-PARTY-NOTICES.md`](rust/THIRD-PARTY-NOTICES.md).

## Use DevBoys from your AI assistant (MCP)

AI assistants are good at reasoning about data and unreliable at transforming it by hand. Decoding a JWT, formatting a large JSON file, computing a hash, converting a timestamp or testing a regular expression by "thinking" gives plausible output that can be wrong. DevBoys gives the assistant the real tools: every DevBoys command is an MCP tool, with an input schema built from the command's own options, and a `smartDetection` tool that tells the assistant which tool fits a piece of data.

The tools run on your computer and DevBoys makes no network requests. What a tool receives and returns is part of the conversation, though, so it reaches your assistant's provider like anything else you paste: don't generate keys or hash real passwords through an assistant you wouldn't show them to. Tools read the files an assistant names and write output files where it asks, with your permissions; most assistants ask before each tool call unless you allow it.

The installed app is the server: start it with the argument `mcp`. The app's **Settings > AI assistants** shows the exact command for your installation, with copy buttons. For example, on macOS:

```sh
# Claude Code
claude mcp add devboys -- /Applications/DevBoys.app/Contents/MacOS/devtoys-app mcp
```

```json
// Claude Desktop (Settings > Developer > Edit Config), Cursor, Windsurf and other clients
{
  "mcpServers": {
    "devboys": { "command": "/Applications/DevBoys.app/Contents/MacOS/devtoys-app", "args": ["mcp"] }
  }
}
```

DevBoys offers about 60 tools, and their descriptions take room in every conversation. Some clients pass only the first few dozen tools to the model. To offer fewer, add `--groups` (converters, encoders, formatters, generators, graphic, testers, text) or `--tools` (command names) after `mcp`, for example `mcp --groups formatters,encoders --tools jwt,regex`.

The standalone [command line](#command-line) runs the same server with `devboys mcp`, so you can use DevBoys from an assistant without installing the app.

## Command line

`devboys` is one file with every tool except the Markdown preview. Download `devboys-cli_…` for your system from the [Releases](https://github.com/johnmiroki/DevBoys/releases) page, unpack it and put `devboys` in a folder on your `PATH`.

```sh
devboys --help                       # all commands
devboys base64 --help                # the options of one command
devboys base64 -i "hello"            # aGVsbG8=
devboys JsonFormatter -i data.json   # an input can be text or a file
cat data.json | devboys JsonFormatter # or come from a pipe
```

- **macOS:** the file is not notarized, so macOS blocks it after a browser download. Run `xattr -d com.apple.quarantine devboys` once.
- **Linux:** needs glibc 2.35 or newer (Ubuntu 22.04, Debian 12).
- **From the installed app:** the app runs the same commands after the argument `cli`, for example `/Applications/DevBoys.app/Contents/MacOS/devtoys-app cli base64 -i hello`. On Windows, prefer `devboys.exe`: the shell does not wait for a windowed program, so the app's output can appear after the next prompt.

## Tools

The 30 tools of DevToys 2.0, ported from [DevToys.Tools](https://github.com/DevToys-app/DevToys.Tools):

- **Converters:** Cron expression parser, Date, JSON <> Table, JSON <> YAML, Number base
- **Encoders / Decoders:** Base64 image, Base64 text, Certificate, GZip, HTML, JWT, QR code, URL
- **Formatters:** JSON, SQL, XML
- **Generators:** Hash & checksum, Lorem Ipsum, Password, UUID
- **Graphic:** Color blindness simulator, Image converter
- **Testers:** JSONPath, Regular expression, XML / XSD
- **Text:** Analyzer & utilities, Escape / unescape, List comparer, Markdown preview, Text comparer

DevBoys adds 30 tools that DevToys users asked for in the [DevToys issue tracker](https://github.com/DevToys-app/DevToys/issues), and new options on the original tools:

- **Converters:** IP subnet / CIDR calculator, Byte size, Duration, Bit flags, chmod, Integer range, SemVer, Path (Windows, POSIX, WSL, file URI)
- **Encoders / Decoders:** AES encrypt / decrypt, Base64 file, Text / bytes (hex, binary, decimal), Unicode inspector / escaper
- **Formatters:** HTML, CSS (and SCSS, Less), JavaScript (and TypeScript), each with a minifier; YAML validator / formatter; `sp_executesql` to SQL; Stack trace formatter
- **Generators:** Password hasher (bcrypt, Argon2, scrypt, PBKDF2), Key pairs (RSA, ECDSA, Ed25519, X25519 / WireGuard, OpenSSH), Random string, JSON to code types (TypeScript, C#, Java, Go, Rust, Python, Kotlin)
- **Graphic:** Color converter, Image resize & crop, App icon generator
- **Testers:** JSON Schema generator and validator, Date format string builder
- **Text:** JSON compare, Markup converter (Markdown, HTML, wikitext), ASCII and HTML entity reference
- **New options:** Base64URL and UTF-16 / UTF-32 / Latin-1 text in Base64; SHA-3, BLAKE2b, BLAKE3 and CRC hashes; passphrases in the password generator; ICO output and SVG input in the image converter; SQL minifier; JSON tree view; next / previous difference in the text comparer; JSON string mode in Escape / unescape; smart detection of JWTs, cron expressions and IP addresses.

The UI is available in 43 languages. The DevToys community translated part of the original tools' strings; DevBoys translates the rest, and every string it adds, itself. Those translations are machine-made, so corrections from native speakers are welcome as pull requests.

### Differences from DevToys

- **No extensions.** DevToys extensions are .NET assemblies, which a Rust app cannot load. Tools are compiled into the app.
- **No update check.**
- **Text-only smart detection.** Smart detection works on clipboard text. Clipboard files and images are not detected yet.
- **Small behaviour differences.** Each tool is tested against the original's unit tests where they exist and against the original source where they don't. The few known differences that remain are kept as ignored tests in the crates, each with its reason.

## Status

All 30 DevToys tools are ported, with their pages, command line and smart detection, in the [`rust/`](rust) folder. DevBoys adds 30 new tools and the MCP server; [v2.0.0-preview.2](https://github.com/johnmiroki/DevBoys/releases/tag/v2.0.0-preview.2) is the first release with both. This is a preview. The .NET code has been removed from this repository; the original app remains in the [DevToys repository](https://github.com/DevToys-app/DevToys). See [`rust/README.md`](rust/README.md) for the architecture and build instructions.

## Download

Packages for macOS (Apple silicon and Intel), Windows and Linux (`.deb`, `.rpm`, AppImage) are on the [Releases](https://github.com/johnmiroki/DevBoys/releases) page, along with the standalone [command line](#command-line). They are not code-signed yet: on macOS, right-click the app and choose Open the first time; on Windows, SmartScreen may ask you to confirm.

## Build

```sh
cd rust
cargo test --workspace                      # tool logic and smart detection
cargo run -p devtoys-cli -- --help          # command line
cd app && pnpm install && pnpm tauri dev    # desktop app
```

You need Rust (stable), Node.js and pnpm, plus the [Tauri prerequisites](https://tauri.app/start/prerequisites/) for your platform. On Linux, the XML tester also needs `libxml2-dev`.

## Credits

All credit for DevToys goes to its authors and community.

- **Creators:** Etienne Baudoux and Benjamin Titeux, the authors of [DevToys](https://github.com/DevToys-app/DevToys) and [DevToys.Tools](https://github.com/DevToys-app/DevToys.Tools).
- **Code contributors:** everyone who contributed to DevToys:

  <a href="https://github.com/DevToys-app/DevToys/graphs/contributors">
    <img src="https://contrib.rocks/image?repo=DevToys-app/DevToys" />
  </a>

- **Designers:** [Zee-Al-Eid](https://twitter.com/zeealeid) and [Jakub](https://github.com/AlurDesign).
- **DevToysMac developer:** [ObuchiYuki](https://twitter.com/obuchi_yuki).
- **Translators:** the DevToys translators on [Crowdin](https://crowdin.com/project/devtoys). Their strings are used as they are.

If you find the tools useful, please support the original project at [devtoys.app](https://devtoys.app).

## License

DevBoys is distributed under the [MIT License](LICENSE.md), the license of DevToys and DevToys.Tools. `LICENSE.md` keeps the original DevToys copyright notice unchanged and adds a copyright line for the work in this repository. Third-party components and bundled data are listed in [`rust/THIRD-PARTY-NOTICES.md`](rust/THIRD-PARTY-NOTICES.md).

## Privacy

DevBoys collects no data and makes no network requests. Settings are stored in a local `settings.json` file, and links open in your browser only when you click them.
