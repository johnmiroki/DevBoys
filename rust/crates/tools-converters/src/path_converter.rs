use devtoys_api::{Icon, ToolEntry, ToolInfo, ToolResult, call, unknown_operation};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::message::Message;

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "PathConverter",
        group: crate::GROUP.id,
        icon: Icon::fluent('\u{E661}'),
        strings: "PathConverter",
        accepted_data_types: &[],
    },
    invoke,
};

const ENGLISH: &[(&str, &str)] = &[
    (
        "InvalidPath",
        "Enter a Windows, UNC, WSL, POSIX or Git Bash path, or a file URI",
    ),
    ("NoEquivalent", "This path has no {0} form"),
    ("Windows", "Windows"),
    ("WindowsForwardSlashes", "Windows with forward slashes"),
    ("Posix", "POSIX / WSL"),
    ("GitBash", "Git Bash / MSYS"),
    ("Cygwin", "Cygwin"),
    ("FileUri", "file URI"),
];

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "convert" => call(payload, |r: ConvertRequest| {
            Ok(match ParsedPath::parse(&r.input) {
                Ok(path) => ConvertResponse {
                    forms: Some(path.forms()),
                    error: None,
                },
                Err(error) => ConvertResponse {
                    forms: None,
                    error: Some(error),
                },
            })
        }),
        _ => unknown_operation(op),
    }
}

#[derive(Debug, Deserialize)]
struct ConvertRequest {
    input: String,
}

#[derive(Debug, Serialize)]
struct ConvertResponse {
    forms: Option<PathForms>,
    error: Option<Message>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PathForms {
    pub windows: Option<String>,
    pub windows_quoted: Option<String>,
    pub windows_forward_slashes: Option<String>,
    pub posix: Option<String>,
    pub posix_quoted: Option<String>,
    pub posix_escaped: Option<String>,
    pub git_bash: Option<String>,
    pub cygwin: Option<String>,
    pub file_uri: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Root {
    Drive(char),
    Unc { server: String, share: String },
    WslDistribution(String),
    Posix,
    Relative,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedPath {
    root: Root,
    parts: Vec<String>,
}

fn split_parts(text: &str, separators: &[char]) -> Vec<String> {
    text.split(separators)
        .filter(|part| !part.is_empty())
        .map(str::to_owned)
        .collect()
}

fn single_letter(part: Option<&String>) -> Option<char> {
    let part = part?;
    let mut chars = part.chars();
    let letter = chars.next().filter(char::is_ascii_alphabetic)?;
    chars.next().is_none().then_some(letter)
}

fn percent_encode(text: &str) -> String {
    let mut encoded = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b'-' | b'~' | b'/') {
            encoded.push(char::from(byte));
        } else {
            encoded += &format!("%{byte:02X}");
        }
    }
    encoded
}

fn percent_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = std::str::from_utf8(bytes.get(i + 1..i + 3)?).ok()?;
            decoded.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            decoded.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(decoded).ok()
}

/// Python `shlex.quote`: unchanged when made only of `[A-Za-z0-9_@%+=:,./-]`, otherwise single-quoted.
fn shell_quote(text: &str) -> String {
    let safe = |c: char| c.is_ascii_alphanumeric() || "_@%+=:,./-".contains(c);
    if !text.is_empty() && text.chars().all(safe) {
        return text.to_owned();
    }
    format!("'{}'", text.replace('\'', "'\"'\"'"))
}

fn shell_escape(text: &str) -> String {
    let mut escaped = String::new();
    for c in text.chars() {
        if !(c.is_alphanumeric() || "_@%+=:,./-".contains(c)) {
            escaped.push('\\');
        }
        escaped.push(c);
    }
    escaped
}

/// Python `subprocess.list2cmdline` for one argument: the Microsoft C runtime quoting rules.
fn windows_quote(text: &str) -> String {
    if !text.is_empty() && !text.contains([' ', '\t']) {
        return text.to_owned();
    }
    let mut quoted = String::from('"');
    let mut backslashes = 0;
    for c in text.chars() {
        match c {
            '\\' => backslashes += 1,
            '"' => {
                quoted += &"\\".repeat(backslashes * 2 + 1);
                quoted.push('"');
                backslashes = 0;
            }
            _ => {
                quoted += &"\\".repeat(backslashes);
                quoted.push(c);
                backslashes = 0;
            }
        }
    }
    quoted += &"\\".repeat(backslashes * 2);
    quoted.push('"');
    quoted
}

impl ParsedPath {
    /// Recognizes `C:\…`, `C:/…`, `\\server\share\…`, `\\?\…`, `\\wsl$\distro\…`, `/mnt/c/…`, `/cygdrive/c/…`, `/c/…`
    /// (Git Bash), other POSIX paths, relative paths and `file:` URIs. Surrounding quotes are removed.
    pub fn parse(input: &str) -> Result<ParsedPath, Message> {
        let invalid = || Message::key("InvalidPath");
        let mut text = input.trim();
        for quote in ['"', '\''] {
            if text.len() >= 2 && text.starts_with(quote) && text.ends_with(quote) {
                text = &text[1..text.len() - 1];
            }
        }
        if text.is_empty() || text.contains('\0') {
            return Err(invalid());
        }
        if text.get(..5).is_some_and(|scheme| scheme.eq_ignore_ascii_case("file:")) {
            return ParsedPath::parse_uri(&text[5..]).ok_or_else(invalid);
        }
        let text = text
            .strip_prefix(r"\\?\UNC\")
            .map(|rest| format!(r"\\{rest}"))
            .or_else(|| text.strip_prefix(r"\\?\").map(str::to_owned))
            .unwrap_or_else(|| text.to_owned());
        let bytes = text.as_bytes();
        if bytes.len() >= 2 && bytes[1] == b':' && bytes[0].is_ascii_alphabetic() {
            return Ok(ParsedPath {
                root: Root::Drive(char::from(bytes[0])),
                parts: split_parts(&text[2..], &['\\', '/']),
            });
        }
        if text.starts_with(r"\\") || (text.starts_with("//") && !text.starts_with("///")) {
            let mut parts = split_parts(&text, &['\\', '/']).into_iter();
            let server = parts.next().ok_or_else(invalid)?;
            let share = parts.next().ok_or_else(invalid)?;
            let parts: Vec<String> = parts.collect();
            let root = if server.eq_ignore_ascii_case("wsl$") || server.eq_ignore_ascii_case("wsl.localhost") {
                Root::WslDistribution(share)
            } else {
                Root::Unc { server, share }
            };
            return Ok(ParsedPath { root, parts });
        }
        if text.starts_with('/') {
            return Ok(ParsedPath::from_posix(split_parts(&text, &['/']), true));
        }
        Ok(ParsedPath {
            root: Root::Relative,
            parts: split_parts(&text, &['\\', '/']),
        })
    }

    /// Maps `/mnt/<letter>` (WSL) and `/cygdrive/<letter>` (Cygwin) to drives, and with `git_bash` also a
    /// single-letter first directory such as `/c/Users`, as Git Bash and MSYS write drives.
    fn from_posix(parts: Vec<String>, git_bash: bool) -> ParsedPath {
        let drive_at = match parts.first().map(String::as_str) {
            Some("mnt" | "cygdrive") => single_letter(parts.get(1)).map(|letter| (letter, 2)),
            _ if git_bash => single_letter(parts.first()).map(|letter| (letter, 1)),
            _ => None,
        };
        match drive_at {
            Some((letter, skip)) => ParsedPath {
                root: Root::Drive(letter),
                parts: parts[skip..].to_vec(),
            },
            None => ParsedPath {
                root: Root::Posix,
                parts,
            },
        }
    }

    /// RFC 8089 `file:` URIs as Python's `url2pathname` reads them: an empty or `localhost` authority is a local path,
    /// any other authority a UNC server, and `/C:/` or `/C|/` a drive.
    fn parse_uri(rest: &str) -> Option<ParsedPath> {
        let (host, path) = match rest.strip_prefix("//") {
            Some(authority_and_path) => match authority_and_path.find('/') {
                Some(index) => authority_and_path.split_at(index),
                None => (authority_and_path, ""),
            },
            None => ("", rest),
        };
        let path = percent_decode(path)?;
        let host = percent_decode(host)?;
        if !host.is_empty() && !host.eq_ignore_ascii_case("localhost") {
            return ParsedPath::parse(&format!("//{host}{path}")).ok();
        }
        if !path.starts_with('/') {
            return None;
        }
        let bytes = path.as_bytes();
        if bytes.len() >= 3 && bytes[0] == b'/' && bytes[1].is_ascii_alphabetic() && matches!(bytes[2], b':' | b'|') {
            return Some(ParsedPath {
                root: Root::Drive(char::from(bytes[1])),
                parts: split_parts(&path[3..], &['/']),
            });
        }
        Some(ParsedPath::from_posix(split_parts(&path, &['/']), false))
    }

    fn joined(&self, separator: &str) -> String {
        self.parts.join(separator)
    }

    pub fn windows(&self) -> Option<String> {
        let rest = self.joined("\\");
        Some(match &self.root {
            Root::Drive(letter) => format!("{}:\\{rest}", letter.to_ascii_uppercase()),
            Root::Unc { server, share } => trailing(format!(r"\\{server}\{share}"), "\\", &rest),
            Root::WslDistribution(distribution) => trailing(format!(r"\\wsl.localhost\{distribution}"), "\\", &rest),
            Root::Posix => return None,
            Root::Relative => rest,
        })
    }

    pub fn windows_forward_slashes(&self) -> Option<String> {
        self.windows().map(|path| path.replace('\\', "/"))
    }

    pub fn posix(&self) -> Option<String> {
        let rest = self.joined("/");
        Some(match &self.root {
            Root::Drive(letter) => trailing(format!("/mnt/{}", letter.to_ascii_lowercase()), "/", &rest),
            Root::Unc { .. } => return None,
            Root::WslDistribution(_) | Root::Posix => format!("/{rest}"),
            Root::Relative => rest,
        })
    }

    fn drive_prefixed(&self, prefix: &str) -> Option<String> {
        let rest = self.joined("/");
        match &self.root {
            Root::Drive(letter) => Some(trailing(
                format!("{prefix}/{}", letter.to_ascii_lowercase()),
                "/",
                &rest,
            )),
            Root::Relative => Some(rest),
            _ => None,
        }
    }

    pub fn file_uri(&self) -> Option<String> {
        let rest = percent_encode(&self.joined("/"));
        Some(match &self.root {
            Root::Drive(letter) => format!("file:///{}:/{rest}", letter.to_ascii_uppercase()),
            Root::Unc { server, share } => {
                format!("file://{}/{}/{rest}", percent_encode(server), percent_encode(share))
            }
            Root::WslDistribution(distribution) => {
                format!("file://wsl.localhost/{}/{rest}", percent_encode(distribution))
            }
            Root::Posix => format!("file:///{rest}"),
            Root::Relative => return None,
        })
    }

    pub fn forms(&self) -> PathForms {
        let windows = self.windows();
        let posix = self.posix();
        PathForms {
            windows_quoted: windows.as_deref().map(windows_quote),
            windows_forward_slashes: self.windows_forward_slashes(),
            windows,
            posix_quoted: posix.as_deref().map(shell_quote),
            posix_escaped: posix.as_deref().map(shell_escape),
            posix,
            git_bash: self.drive_prefixed(""),
            cygwin: self.drive_prefixed("/cygdrive"),
            file_uri: self.file_uri(),
        }
    }
}

fn trailing(root: String, separator: &str, rest: &str) -> String {
    if rest.is_empty() {
        root
    } else {
        format!("{root}{separator}{rest}")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Form {
    Windows,
    WindowsForwardSlashes,
    Posix,
    GitBash,
    Cygwin,
    FileUri,
}

/// Convert a file path between Windows (C:\, UNC \\server\share), POSIX/WSL (/mnt/c/...), Git Bash (/c/...), Cygwin (/cygdrive/c/...) and file:// URI forms, with shell quoting for spaces.
#[derive(Debug, Clone, clap::Args)]
pub struct Args {
    /// Path to convert, in any of the supported forms; surrounding quotes are removed. A single-letter first directory (/c/Users) is read as a Git Bash drive.
    #[arg(short, long, allow_hyphen_values = true)]
    input: String,
    /// Print only this form instead of every form.
    #[arg(short, long = "to", value_enum)]
    to: Option<Form>,
    /// Quote the printed path for a POSIX shell (single quotes) or for Windows (double quotes) when it needs it.
    #[arg(short, long, action = clap::ArgAction::SetTrue)]
    quote: bool,
}

fn render(args: &Args) -> Result<String, Message> {
    let path = ParsedPath::parse(&args.input)?;
    let forms: [(Form, &str, Option<String>); 6] = [
        (Form::Windows, "Windows", path.windows()),
        (
            Form::WindowsForwardSlashes,
            "WindowsForwardSlashes",
            path.windows_forward_slashes(),
        ),
        (Form::Posix, "Posix", path.posix()),
        (Form::GitBash, "GitBash", path.drive_prefixed("")),
        (Form::Cygwin, "Cygwin", path.drive_prefixed("/cygdrive")),
        (Form::FileUri, "FileUri", path.file_uri()),
    ];
    let quote = |form: Form, text: String| match (args.quote, form) {
        (false, _) | (true, Form::FileUri) => text,
        (true, Form::Windows | Form::WindowsForwardSlashes) => windows_quote(&text),
        (true, _) => shell_quote(&text),
    };
    if let Some(target) = args.to {
        let (form, key, value) = forms
            .into_iter()
            .find(|(form, _, _)| *form == target)
            .unwrap_or((target, "", None));
        return value
            .map(|text| quote(form, text))
            .ok_or_else(|| Message::key_with("NoEquivalent", vec![Message::key(key)]));
    }
    Ok(forms
        .into_iter()
        .filter_map(|(form, key, value)| {
            let label = ENGLISH
                .iter()
                .find(|(k, _)| *k == key)
                .map_or(key, |(_, english)| english);
            value.map(|text| format!("{label}: {}", quote(form, text)))
        })
        .collect::<Vec<_>>()
        .join("\n"))
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    crate::cli_text::print(render(&args), ENGLISH)
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;

    fn forms(input: &str) -> PathForms {
        ParsedPath::parse(input).unwrap().forms()
    }

    /// Expected URIs from Python 3.13 `PureWindowsPath(p).as_uri()` and `PurePosixPath(p).as_uri()`.
    #[test]
    fn file_uris_match_python_as_uri() {
        for (path, expected) in [
            (r"C:\Users\a b\c#d%e.txt", "file:///C:/Users/a%20b/c%23d%25e.txt"),
            (
                r"C:\Program Files (x86)\Foo",
                "file:///C:/Program%20Files%20%28x86%29/Foo",
            ),
            (r"\\server\share\dir\f g.txt", "file://server/share/dir/f%20g.txt"),
            (
                r"C:\x\ü€~@:;=&+$,",
                "file:///C:/x/%C3%BC%E2%82%AC~%40%3A%3B%3D%26%2B%24%2C",
            ),
            ("C:/", "file:///C:/"),
            ("/home/u/a b", "file:///home/u/a%20b"),
            ("/tmp/it's", "file:///tmp/it%27s"),
            (
                "/srv/ü~@:;=&+$,#%?[]",
                "file:///srv/%C3%BC~%40%3A%3B%3D%26%2B%24%2C%23%25%3F%5B%5D",
            ),
        ] {
            assert_eq!(forms(path).file_uri.as_deref(), Some(expected), "{path}");
        }
    }

    /// Expected paths from Python 3.13 `nturl2path.url2pathname` (drives and UNC) and `urllib.request.url2pathname`
    /// on POSIX, given the URI without its `file:` scheme.
    #[test]
    fn reads_file_uris_like_python() {
        for (uri, windows, posix) in [
            (
                "file:///C:/Users/a%20b",
                Some(r"C:\Users\a b"),
                Some("/mnt/c/Users/a b"),
            ),
            ("file:///C|/x", Some(r"C:\x"), Some("/mnt/c/x")),
            ("file://server/share/x%20y", Some(r"\\server\share\x y"), None),
            ("file:///home/u/a%20b", None, Some("/home/u/a b")),
            ("file://localhost/etc/hosts", None, Some("/etc/hosts")),
            ("file:/etc/x", None, Some("/etc/x")),
            ("file:///x/y", None, Some("/x/y")),
        ] {
            let forms = forms(uri);
            assert_eq!(
                (forms.windows.as_deref(), forms.posix.as_deref()),
                (windows, posix),
                "{uri}"
            );
        }
        assert!(ParsedPath::parse("file:relative").is_err());
        assert!(ParsedPath::parse("file:///bad%zz").is_err());
    }

    /// WSL mounts drives under `/mnt/<lowercase letter>` and serves distributions at `\\wsl$\<name>` (Microsoft WSL
    /// documentation, "Working across file systems"); Windows 11 also serves them at `\\wsl.localhost\<name>`.
    #[test]
    fn converts_between_windows_and_wsl() {
        let drive = forms(r"C:\Users\me\My Documents");
        assert_eq!(drive.posix.as_deref(), Some("/mnt/c/Users/me/My Documents"));
        assert_eq!(drive.git_bash.as_deref(), Some("/c/Users/me/My Documents"));
        assert_eq!(drive.cygwin.as_deref(), Some("/cygdrive/c/Users/me/My Documents"));
        assert_eq!(
            drive.windows_forward_slashes.as_deref(),
            Some("C:/Users/me/My Documents")
        );
        for input in [
            "/mnt/c/Users/me/My Documents",
            "/c/Users/me/My Documents",
            "/cygdrive/c/Users/me/My Documents",
        ] {
            assert_eq!(
                forms(input).windows.as_deref(),
                Some(r"C:\Users\me\My Documents"),
                "{input}"
            );
        }
        let distribution = forms(r"\\wsl$\Ubuntu\home\me");
        assert_eq!(distribution.posix.as_deref(), Some("/home/me"));
        assert_eq!(distribution.windows.as_deref(), Some(r"\\wsl.localhost\Ubuntu\home\me"));
        assert_eq!(forms("/home/me").windows, None);
        assert_eq!(forms(r"\\?\D:\very\long").posix.as_deref(), Some("/mnt/d/very/long"));
        assert_eq!(
            forms(r"\\?\UNC\server\share\x").windows.as_deref(),
            Some(r"\\server\share\x")
        );
        assert_eq!(forms("d:").windows.as_deref(), Some(r"D:\"));
        assert_eq!(forms("/mnt/c").windows.as_deref(), Some(r"C:\"));
        assert_eq!(forms(r"src\main.rs").posix.as_deref(), Some("src/main.rs"));
        assert_eq!(forms("\"C:\\a b\"").windows.as_deref(), Some(r"C:\a b"));
        assert_eq!(forms("/x/foo").windows.as_deref(), Some(r"X:\foo"));
        assert_eq!(forms("file:///x/foo").posix.as_deref(), Some("/x/foo"));
        assert_eq!(forms("桌面\\é").posix.as_deref(), Some("桌面/é"));
        assert_eq!(forms("abcdé").posix.as_deref(), Some("abcdé"));
        assert!(ParsedPath::parse("  ").is_err());
        assert!(ParsedPath::parse(r"\\server").is_err());
    }

    /// Expected quoting from Python 3.13 `shlex.quote` and `subprocess.list2cmdline([path])`.
    #[test]
    fn quotes_like_python() {
        let quoted = forms(r"C:\Program Files\it's");
        assert_eq!(
            quoted.posix_quoted.as_deref(),
            Some(r#"'/mnt/c/Program Files/it'"'"'s'"#)
        );
        assert_eq!(quoted.windows_quoted.as_deref(), Some(r#""C:\Program Files\it's""#));
        assert_eq!(quoted.posix_escaped.as_deref(), Some(r"/mnt/c/Program\ Files/it\'s"));
        let plain = forms("/usr/local/bin");
        assert_eq!(plain.posix_quoted.as_deref(), Some("/usr/local/bin"));
        assert_eq!(windows_quote(r"C:\a b\"), r#""C:\a b\\""#);
        assert_eq!(windows_quote(r"C:\a"), r"C:\a");
    }

    #[derive(Parser)]
    struct Cli {
        #[command(flatten)]
        args: Args,
    }

    #[test]
    fn cli_prints_one_or_every_form() {
        let render_args = |arguments: &[&str]| {
            render(
                &Cli::try_parse_from(std::iter::once("path").chain(arguments.iter().copied()))
                    .unwrap()
                    .args,
            )
        };
        assert_eq!(
            render_args(&["-i", r"C:\a b", "--to", "posix", "--quote"]).unwrap(),
            "'/mnt/c/a b'"
        );
        assert_eq!(render_args(&["-i", "/mnt/d/x", "-t", "windows"]).unwrap(), r"D:\x");
        assert_eq!(
            render_args(&["-i", "/etc", "-t", "windows"]),
            Err(Message::key_with("NoEquivalent", vec![Message::key("Windows")]))
        );
        assert_eq!(
            render_args(&["-i", "/etc/hosts"]).unwrap(),
            "POSIX / WSL: /etc/hosts\nfile URI: file:///etc/hosts"
        );
    }
}
