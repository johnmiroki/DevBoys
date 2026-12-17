<h1 align="center">
  DevBoys
</h1>
<p align="center">
  DevToys, the Swiss Army knife for developers, rebuilt with Rust and Tauri, and built in to your AI assistant through MCP.
</p>

> [!NOTE]
> DevBoys is an unofficial port of [DevToys](https://github.com/DevToys-app/DevToys), created by **Etienne Baudoux** and **Benjamin Titeux** together with the DevToys contributors, designers and translators. The DevToys project has not endorsed this port and is not affiliated with it. The app's design, its 30 tools, its smart detection and its translations are their work. For the official app, go to [devtoys.app](https://devtoys.app).

## Introduction

DevToys helps with daily development tasks by offering a bundle of small tools, each built for one quick task. You don't need to paste data into untrustworthy websites to decode some text or compress an image. Smart detection picks the best tool for the data on your clipboard.

DevBoys keeps that app and replaces its .NET implementation with:

- **A Rust core.** All tool logic, smart detection and settings are pure Rust crates with unit tests. Many test cases are ported from the original DevToys test suite.
- **A Tauri desktop app.** One codebase uses the system webview on Windows, macOS and Linux. It replaces the three .NET hosts (WPF, Mac Catalyst and GTK) and the Blazor UI. The UI is React and TypeScript with the Monaco editor.
- **A Rust command line, `devboys`.** It has the same commands and options as the DevToys CLI.
- **An MCP server.** Claude, Cursor, VS Code and other AI assistants can call every tool through the [Model Context Protocol](https://modelcontextprotocol.io). See below.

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

If you build from source, `devboys mcp` runs the same server from the command line binary.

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

The new tools are in English only for now. In other languages their text falls back to English.

The UI is available in the 43 languages that the DevToys community translated on [Crowdin](https://crowdin.com/project/devtoys).

### Differences from DevToys

- **No extensions.** DevToys extensions are .NET assemblies, which a Rust app cannot load. Tools are compiled into the app.
- **No update check.**
- **Text-only smart detection.** Smart detection works on clipboard text. Clipboard files and images are not detected yet.
- **Small behaviour differences.** Each tool is tested against the original's unit tests where they exist and against the original source where they don't. The few known differences that remain are kept as ignored tests in the crates, each with its reason.

## Status

All 30 DevToys tools are ported, with their pages, command line and smart detection, in the [`rust/`](rust) folder. DevBoys adds 30 new tools and the MCP server. This is a preview: the original .NET app stays in [`src/`](src) until the port has been used for a while, and will be removed after that. See [`rust/README.md`](rust/README.md) for the architecture and build instructions.

## Download

Packages for macOS (Apple silicon and Intel), Windows and Linux (`.deb`, `.rpm`, AppImage) are on the [Releases](https://github.com/johnmiroki/DevBoys/releases) page. They are not code-signed yet: on macOS, right-click the app and choose Open the first time; on Windows, SmartScreen may ask you to confirm.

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

DevBoys is distributed under the [MIT License](LICENSE.md), the license of DevToys and DevToys.Tools. `LICENSE.md` keeps the original DevToys copyright notice unchanged and adds a copyright line for the work in this repository. Third-party components are listed in [`THIRD-PARTY-NOTICES.md`](THIRD-PARTY-NOTICES.md) for the .NET app and in [`rust/THIRD-PARTY-NOTICES.md`](rust/THIRD-PARTY-NOTICES.md) for the Rust port.

## Privacy

The Rust port collects no data and makes no network requests. Settings are stored in a local `settings.json` file, and links open in your browser only when you click them. [`PRIVACY-POLICY.md`](PRIVACY-POLICY.md) is the original DevToys policy, which applies to the official DevToys app, not to this port.
