<h1 align="center">
  DevBoys
</h1>
<p align="center">
  DevToys, the Swiss Army knife for developers, rebuilt with Rust and Tauri.
</p>

> [!NOTE]
> DevBoys is an unofficial port of [DevToys](https://github.com/DevToys-app/DevToys), created by **Etienne Baudoux** and **Benjamin Titeux** together with the DevToys contributors, designers and translators. The DevToys project has not endorsed this port and is not affiliated with it. The app's design, its 30 tools, its smart detection and its translations are their work. For the official app, go to [devtoys.app](https://devtoys.app).

## Introduction

DevToys helps with daily development tasks by offering a bundle of small tools, each built for one quick task. You don't need to paste data into untrustworthy websites to decode some text or compress an image. Smart detection picks the best tool for the data on your clipboard.

DevBoys keeps that app and replaces its .NET implementation with:

- **A Rust core.** All tool logic, smart detection and settings are pure Rust crates with unit tests. Many test cases are ported from the original DevToys test suite.
- **A Tauri desktop app.** One codebase uses the system webview on Windows, macOS and Linux. It replaces the three .NET hosts (WPF, Mac Catalyst and GTK) and the Blazor UI. The UI is React and TypeScript with the Monaco editor.
- **A Rust command line, `devboys`.** It has the same commands and options as the DevToys CLI.

## Tools

The 30 tools of DevToys 2.0, ported from [DevToys.Tools](https://github.com/DevToys-app/DevToys.Tools):

- **Converters:** Cron expression parser, Date, JSON <> Table, JSON <> YAML, Number base
- **Encoders / Decoders:** Base64 image, Base64 text, Certificate, GZip, HTML, JWT, QR code, URL
- **Formatters:** JSON, SQL, XML
- **Generators:** Hash & checksum, Lorem Ipsum, Password, UUID
- **Graphic:** Color blindness simulator, Image converter
- **Testers:** JSONPath, Regular expression, XML / XSD
- **Text:** Analyzer & utilities, Escape / unescape, List comparer, Markdown preview, Text comparer

The UI is available in the 43 languages that the DevToys community translated on [Crowdin](https://crowdin.com/project/devtoys).

### Differences from DevToys

- **No extensions.** DevToys extensions are .NET assemblies, which a Rust app cannot load. Tools are compiled into the app.
- **No update check.**
- **Text-only smart detection.** Smart detection works on clipboard text. Clipboard files and images are not detected yet.
- **Small behaviour differences.** Each tool is tested against the original's unit tests where they exist and against the original source where they don't. The few known differences that remain are kept as ignored tests in the crates, each with its reason.

## Status

All 30 tools are ported, with their pages, command line and smart detection, in the [`rust/`](rust) folder. This is a preview: the original .NET app stays in [`src/`](src) until the port has been used for a while, and will be removed after that. See [`rust/README.md`](rust/README.md) for the architecture and build instructions.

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
