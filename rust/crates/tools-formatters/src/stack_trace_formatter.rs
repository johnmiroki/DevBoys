use std::path::PathBuf;
use std::sync::LazyLock;

use devtoys_api::{Icon, ToolEntry, ToolInfo, ToolResult, call, cli, unknown_operation};
use fancy_regex::Regex as FancyRegex;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "StackTraceFormatter",
        group: crate::GROUP.id,
        icon: Icon::fluent('\u{e206}'),
        strings: "StackTraceFormatter",
        accepted_data_types: &[],
    },
    invoke,
};

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "format" => call(payload, |r: FormatRequest| Ok(format_request(&r))),
        _ => unknown_operation(op),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Runtime {
    DotNet,
    Java,
    JavaScript,
    Python,
    Go,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FormatRequest {
    pub input: String,
    #[serde(default)]
    pub collapse_framework_frames: bool,
}

/// `runtime` is the runtime the trace was recognized as, if any.
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FormatResponse {
    pub output: String,
    pub runtime: Option<Runtime>,
}

pub fn format_request(request: &FormatRequest) -> FormatResponse {
    let (output, runtime) = format(&request.input, request.collapse_framework_frames);
    FormatResponse { output, runtime }
}

/// Unwraps a trace embedded in JSON or written with `\n` escapes, puts each frame on its own line with the
/// runtime's usual indentation and, when `collapse_framework_frames` is set, replaces each run of frames from the
/// runtime and well-known frameworks by one `[N framework frames]` line.
pub fn format(input: &str, collapse_framework_frames: bool) -> (String, Option<Runtime>) {
    if input.trim().is_empty() {
        return (String::new(), None);
    }
    let text = unwrap(input.trim()).replace("\r\n", "\n").replace('\r', "\n");
    let runtime = detect(&text);
    let lines = split_frames(&text, runtime);
    let entries = classify(&lines, runtime);
    let output = render(&entries, runtime, collapse_framework_frames);
    (output, runtime)
}

static ESCAPED_LINE_BREAK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:\\r)?\\n(?:\s|\\t|at |File |Caused by|goroutine )").unwrap());

fn unwrap(text: &str) -> String {
    if text.starts_with(['{', '[', '"'])
        && let Ok(value) = serde_json::from_str::<Value>(text)
        && let Some(found) = best_string(&value)
    {
        return found.to_owned();
    }
    if !text.contains('\n') && ESCAPED_LINE_BREAK.is_match(text) {
        return unescape(text);
    }
    text.to_owned()
}

/// The string in a JSON document that looks most like a stack trace.
fn best_string(value: &Value) -> Option<&str> {
    fn collect<'a>(value: &'a Value, out: &mut Vec<&'a str>) {
        match value {
            Value::String(s) => out.push(s),
            Value::Array(items) => items.iter().for_each(|v| collect(v, out)),
            Value::Object(map) => map.values().for_each(|v| collect(v, out)),
            _ => {}
        }
    }
    let mut strings = Vec::new();
    collect(value, &mut strings);
    strings.into_iter().max_by_key(|s| (frame_signals(s), s.len()))
}

fn frame_signals(text: &str) -> usize {
    text.matches("at ").count() + text.matches("File \"").count() + text.matches(".go:").count()
}

fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some('"') => out.push('"'),
            Some('\\') => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

static PYTHON: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"Traceback \(most recent call last\)|File "[^"]*", line \d+"#).unwrap());
static GO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"goroutine \d+ \[|\.go:\d+").unwrap());
static JAVA: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"at [\w$./]+\((?:[\w$]+\.(?:java|kt|scala|groovy|clj):\d+|Native Method|Unknown Source)\)|Caused by: |\.\.\. \d+ more").unwrap()
});
static DOTNET: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"at [\w.`<>\[\],|]+\([^)]*\)(?: in .+?:line \d+)?|--- End of |---> |:line \d+").unwrap()
});
static JAVASCRIPT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"at (?:async )?(?:\S+ \()?\S+:\d+:\d+\)?|\(<anonymous>\)|\(node:").unwrap());

fn detect(text: &str) -> Option<Runtime> {
    let scores = [
        (Runtime::Python, PYTHON.find_iter(text).count() * 3),
        (Runtime::Go, GO.find_iter(text).count() * 2),
        (Runtime::Java, JAVA.find_iter(text).count() * 2),
        (Runtime::JavaScript, JAVASCRIPT.find_iter(text).count() * 2),
        (Runtime::DotNet, DOTNET.find_iter(text).count()),
    ];
    scores
        .into_iter()
        .filter(|(_, score)| *score > 0)
        .max_by_key(|(_, score)| *score)
        .map(|(runtime, _)| runtime)
}

static AT_FRAME: LazyLock<FancyRegex> =
    LazyLock::new(|| FancyRegex::new(r"\s+(?=at (?:async )?[^\s(]+ ?\(|at \S+:\d+)").unwrap());
static MARKERS: LazyLock<FancyRegex> = LazyLock::new(|| {
    FancyRegex::new(r"\s*(?=Caused by: |Suppressed: | ---> |--- End of )|\s+(?=\.\.\. \d+ more)|(?<=---)\s+(?=at )")
        .unwrap()
});
static PYTHON_SPLIT: LazyLock<FancyRegex> = LazyLock::new(|| {
    FancyRegex::new(
        r#"\s+(?=File "[^"]*", line \d+)|(?<=Traceback \(most recent call last\):)\s+|\s+(?=During handling of the above exception|The above exception was the direct cause)|(?<=following exception:)\s+|(?<=another exception occurred:)\s+"#,
    )
    .unwrap()
});
static PYTHON_FRAME_HEAD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"^(File "[^"]*", line \d+(?:, in \S+)?)\s+(\S.*)$"#).unwrap());
static PYTHON_EXCEPTION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[A-Za-z_][\w.]*(?:Error|Exception|Warning|Exit|Interrupt|Iteration)(?::|$)").unwrap()
});
static PYTHON_EXCEPTION_INLINE: LazyLock<FancyRegex> = LazyLock::new(|| {
    FancyRegex::new(r"\s+(?=[A-Za-z_][\w.]*(?:Error|Exception|Warning|Exit|Interrupt|Iteration)(?::|$))").unwrap()
});
static GO_FILE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:/|[A-Za-z]:\\)?\S*\.go:\d+(?: \+0x[0-9a-f]+)?$").unwrap());
static PYTHON_INLINE_CARETS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+[~^]{2,}(?:\s|$)").unwrap());
static GO_SPLIT: LazyLock<FancyRegex> = LazyLock::new(|| {
    FancyRegex::new(r"(?<goroutine>\s*)(?=goroutine \d+ \[)|(?<=\]:)[ \t]+|\s+(?=(?:/|[A-Za-z]:\\)\S+\.go:\d+)")
        .unwrap()
});
static GO_FILE_END: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(\.go:\d+(?: \+0x[0-9a-f]+)?)[ \t]+([^\s+])").unwrap());

fn replace_all(regex: &FancyRegex, text: &str, with: &str) -> String {
    regex.replace_all(text, with).into_owned()
}

/// Breaks lines before every frame and marker, so traces flattened onto one line come apart.
fn split_frames(text: &str, runtime: Option<Runtime>) -> Vec<String> {
    let split = match runtime {
        Some(Runtime::Python) => {
            let text = replace_all(&PYTHON_SPLIT, text, "\n");
            text.lines()
                .flat_map(|line| match PYTHON_FRAME_HEAD.captures(line.trim()) {
                    Some(c) => {
                        let code = PYTHON_INLINE_CARETS.replace_all(&c[2], " ");
                        vec![
                            c[1].to_owned(),
                            replace_all(&PYTHON_EXCEPTION_INLINE, code.trim_end(), "\n"),
                        ]
                    }
                    None => vec![line.to_owned()],
                })
                .collect::<Vec<_>>()
                .join("\n")
        }
        Some(Runtime::Go) => {
            let text = GO_SPLIT.replace_all(text, |captures: &fancy_regex::Captures<str>| {
                if captures.name("goroutine").is_some() {
                    "\n\n"
                } else {
                    "\n"
                }
            });
            GO_FILE_END.replace_all(&text, "$1\n$2").into_owned()
        }
        _ => {
            let text = replace_all(&AT_FRAME, text, "\n");
            replace_all(&MARKERS, &text, "\n")
        }
    };
    split.lines().map(|line| line.trim_end().to_owned()).collect()
}

#[derive(Debug, PartialEq)]
enum Entry {
    Header(String),
    Frame { lines: Vec<String>, framework: bool },
    Detail(String),
    Blank,
}

fn classify(lines: &[String], runtime: Option<Runtime>) -> Vec<Entry> {
    let mut entries: Vec<Entry> = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let original = &lines[i];
        let line = original.trim();
        i += 1;
        if line.is_empty() {
            if !matches!(entries.last(), None | Some(Entry::Blank)) {
                entries.push(Entry::Blank);
            }
            continue;
        }
        let entry = match runtime {
            Some(Runtime::Python) if line.starts_with("File \"") => {
                let mut frame = vec![format!("  {line}")];
                while let Some(next) = lines.get(i).map(|l| l.trim())
                    && !next.is_empty()
                    && !next.starts_with("File \"")
                    && !PYTHON_EXCEPTION.is_match(next)
                    && !next.starts_with("During handling")
                    && !next.starts_with("The above exception")
                    && (frame.len() == 1 || next.chars().all(|c| c == '~' || c == '^' || c == ' '))
                {
                    let code = lines[i].trim_end();
                    frame.push(if code.starts_with(char::is_whitespace) {
                        code.to_owned()
                    } else {
                        format!("    {code}")
                    });
                    i += 1;
                }
                let framework = is_python_framework(line);
                Entry::Frame {
                    lines: frame,
                    framework,
                }
            }
            Some(Runtime::Go) if is_go_file(line) => Entry::Detail(format!("\t{line}")),
            Some(Runtime::Go) if is_go_function(line) => {
                let mut frame = vec![line.to_owned()];
                if let Some(next) = lines.get(i).map(|l| l.trim())
                    && is_go_file(next)
                {
                    frame.push(format!("\t{next}"));
                    i += 1;
                }
                let framework = is_go_framework(line);
                Entry::Frame {
                    lines: frame,
                    framework,
                }
            }
            _ if line.starts_with("at ") => {
                let indent = match runtime {
                    Some(Runtime::DotNet) => "   ",
                    Some(Runtime::Java) => "\t",
                    _ => "    ",
                };
                let framework = is_framework_frame(&line[3..], runtime);
                Entry::Frame {
                    lines: vec![format!("{indent}{line}")],
                    framework,
                }
            }
            _ if line.starts_with("--- End of ") => Entry::Detail(format!("   {line}")),
            _ if line.starts_with("---> ") => Entry::Header(format!(" {line}")),
            _ if line.starts_with("... ") && line.ends_with(" more") => Entry::Detail(format!("\t{line}")),
            _ if line.starts_with("Suppressed: ") => Entry::Header(format!("\t{line}")),
            _ => Entry::Header(original.trim_end().to_owned()),
        };
        entries.push(entry);
    }
    while entries.last() == Some(&Entry::Blank) {
        entries.pop();
    }
    entries
}

fn render(entries: &[Entry], runtime: Option<Runtime>, collapse: bool) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut hidden = 0usize;
    let flush = |out: &mut Vec<String>, hidden: &mut usize| {
        if *hidden > 0 {
            let indent = match runtime {
                Some(Runtime::DotNet) => "   ",
                Some(Runtime::Java) | Some(Runtime::Go) => "\t",
                Some(Runtime::Python) => "  ",
                _ => "    ",
            };
            let noun = if *hidden == 1 { "frame" } else { "frames" };
            out.push(format!("{indent}[{hidden} framework {noun}]"));
            *hidden = 0;
        }
    };
    for entry in entries {
        match entry {
            Entry::Frame { framework: true, .. } if collapse => {
                hidden += 1;
                continue;
            }
            Entry::Detail(line)
                if collapse
                    && hidden > 0
                    && line
                        .trim_start()
                        .starts_with("--- End of stack trace from previous location") =>
            {
                continue;
            }
            _ => flush(&mut out, &mut hidden),
        }
        match entry {
            Entry::Header(line) | Entry::Detail(line) => out.push(line.clone()),
            Entry::Frame { lines, .. } => out.extend(lines.iter().cloned()),
            Entry::Blank => out.push(String::new()),
        }
    }
    flush(&mut out, &mut hidden);
    out.join("\n")
}

const DOTNET_FRAMEWORK: &[&str] = &["System.", "Microsoft.", "MS.", "Windows.", "Internal."];
const JAVA_FRAMEWORK: &[&str] = &[
    "java.",
    "javax.",
    "jakarta.",
    "jdk.",
    "sun.",
    "com.sun.",
    "kotlin.",
    "kotlinx.",
    "scala.",
    "groovy.",
    "org.springframework.",
    "org.apache.",
    "org.junit.",
    "org.hibernate.",
    "io.netty.",
    "reactor.",
    "org.eclipse.jetty.",
];
const JAVASCRIPT_FRAMEWORK: &[&str] = &["node:", "internal/", "node_modules", "<anonymous>", "[eval]-wrapper"];

fn is_framework_frame(frame: &str, runtime: Option<Runtime>) -> bool {
    let frame = frame.strip_prefix("async ").unwrap_or(frame);
    match runtime {
        Some(Runtime::DotNet) => DOTNET_FRAMEWORK.iter().any(|p| frame.starts_with(p)),
        Some(Runtime::Java) => {
            let (module, method) = frame
                .split_once('/')
                .filter(|(m, _)| !m.contains('('))
                .unwrap_or(("", frame));
            module.starts_with("java.")
                || module.starts_with("jdk.")
                || JAVA_FRAMEWORK.iter().any(|p| method.starts_with(p))
        }
        Some(Runtime::JavaScript) | None => {
            let location = frame.rsplit_once(" (").map_or(frame, |(_, location)| location);
            JAVASCRIPT_FRAMEWORK.iter().any(|p| location.contains(p))
        }
        _ => false,
    }
}

fn is_python_framework(line: &str) -> bool {
    ["site-packages", "dist-packages", "/lib/python", "\\Lib\\", "<frozen "]
        .iter()
        .any(|p| line.contains(p))
}

fn is_go_file(line: &str) -> bool {
    GO_FILE.is_match(line)
}

fn is_go_function(line: &str) -> bool {
    line.ends_with(')') && !line.starts_with("panic:") && !line.starts_with("goroutine ")
        || line.starts_with("created by ")
}

fn is_go_framework(line: &str) -> bool {
    let function = line.strip_prefix("created by ").unwrap_or(line);
    [
        "runtime.",
        "runtime/",
        "panic(",
        "testing.",
        "net/http.",
        "reflect.",
        "sync.",
        "internal/",
    ]
    .iter()
    .any(|p| function.starts_with(p))
}

/// Format a stack trace from .NET, Java, JavaScript/Node.js, Python or Go: unescapes \n literals and JSON, puts one
/// frame per line, optionally collapses framework frames.
#[derive(Debug, clap::Args)]
pub struct Args {
    /// The stack trace, or a path to a file containing it ('-' reads stdin).
    #[arg(short, long)]
    input: String,
    /// File to write the result to. Prints to stdout when omitted.
    #[arg(short = 'o', long = "outputFile")]
    output_file: Option<PathBuf>,
    /// Replace each run of runtime and framework frames by one "[N framework frames]" line.
    #[arg(long = "collapseFrameworkFrames", action = clap::ArgAction::SetTrue)]
    collapse_framework_frames: bool,
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    let input = cli::read_input_text(&args.input)?;
    let (output, _) = format(&input, args.collapse_framework_frames);
    if output.is_empty() {
        return Ok(-1);
    }
    cli::write_output_text(&output, args.output_file.as_deref())?;
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    macro_rules! fixture {
        ($name:literal) => {
            include_str!(concat!("../testdata/stack_trace_formatter/", $name))
        };
    }

    fn flatten(trace: &str) -> String {
        trace
            .split('\n')
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn native(trace: &str) -> String {
        trace
            .lines()
            .map(str::trim_end)
            .collect::<Vec<_>>()
            .join("\n")
            .trim_end()
            .to_owned()
    }

    // The traces in testdata were printed by the runtimes (CPython 3.13, OpenJDK 21, Node.js 26) or written by hand
    // in their documented formats (.NET Exception.ToString, Go panic output). Formatting a native trace must give it
    // back, and formatting it flattened onto one line must restore its lines.

    #[test]
    fn java_trace_keeps_its_layout_and_is_restored_from_one_line() {
        let trace = native(fixture!("java.txt"));
        assert_eq!(format(&trace, false), (trace.clone(), Some(Runtime::Java)));
        assert_eq!(format(&flatten(&trace), false).0, trace);
    }

    #[test]
    fn python_trace_keeps_its_layout_and_is_restored_from_one_line() {
        let trace = native(fixture!("python.txt"));
        assert_eq!(format(&trace, false), (trace.clone(), Some(Runtime::Python)));
        let without_carets: Vec<&str> = trace.lines().filter(|l| !l.trim().starts_with(['~', '^'])).collect();
        assert_eq!(format(&flatten(&trace), false).0, without_carets.join("\n"));
    }

    #[test]
    fn go_panic_keeps_its_layout_and_is_restored_from_one_line() {
        let trace = native(fixture!("go.txt"));
        assert_eq!(format(&trace, false), (trace.clone(), Some(Runtime::Go)));
        assert_eq!(format(&flatten(&trace), false).0, trace);
    }

    #[test]
    fn dotnet_trace_puts_the_inner_exception_on_its_own_line() {
        let trace = native(fixture!("dotnet.txt"));
        let expected = trace.replacen(" ---> ", "\n ---> ", 1);
        assert_eq!(format(&trace, false), (expected.clone(), Some(Runtime::DotNet)));
        assert_eq!(format(&flatten(&trace), false).0, expected);
    }

    #[test]
    fn node_trace_is_taken_out_of_a_json_log_line() {
        let log: Value = serde_json::from_str(fixture!("node_log.json")).unwrap();
        let stack = log["stack"].as_str().unwrap();
        assert_eq!(
            format(fixture!("node_log.json"), false),
            (stack.to_owned(), Some(Runtime::JavaScript))
        );
    }

    #[test]
    fn escaped_line_breaks_are_unescaped() {
        let (output, runtime) = format(
            r#"Error: x\n    at a (f.js:1:2)\r\n    at b (node:internal/x:3:4)"#,
            false,
        );
        assert_eq!(output, "Error: x\n    at a (f.js:1:2)\n    at b (node:internal/x:3:4)");
        assert_eq!(runtime, Some(Runtime::JavaScript));
    }

    #[test]
    fn uncaught_node_error_keeps_the_source_excerpt() {
        let trace = native(fixture!("node_uncaught.txt"));
        assert_eq!(format(&trace, false).0, trace);
    }

    #[test]
    fn collapses_runs_of_framework_frames() {
        let (output, _) = format(fixture!("java.txt"), true);
        assert_eq!(
            output,
            "Exception in thread \"main\" java.lang.IllegalStateException: cannot load\n\
             \tat com.acme.App.load(App.java:4)\n\
             \t[1 framework frame]\n\
             \tat com.acme.App.main(App.java:5)\n\
             Caused by: java.lang.NumberFormatException: For input string: \"x\"\n\
             \t[3 framework frames]\n\
             \t... 3 more"
        );
        let (output, _) = format(fixture!("python.txt"), true);
        assert!(
            output.contains("  [3 framework frames]\njson.decoder.JSONDecodeError"),
            "{output}"
        );
        let go = "panic: boom [recovered]\n\ngoroutine 1 [running]:\npanic({0x1023e40, 0x10f6a28})\n\t\
                  /usr/local/go/src/runtime/panic.go:770 +0x124\nmain.main()\n\t/home/user/app/main.go:15 +0x1d";
        assert_eq!(
            format(go, true).0,
            "panic: boom [recovered]\n\ngoroutine 1 [running]:\n\t[1 framework frame]\nmain.main()\n\t\
             /home/user/app/main.go:15 +0x1d"
        );
    }

    #[test]
    fn invoke_takes_camel_case_json() {
        let response = invoke(
            "format",
            serde_json::json!({"input": "Error: x at a (f.js:1:2)", "collapseFrameworkFrames": false}),
        )
        .unwrap();
        assert_eq!(
            response,
            serde_json::json!({"output": "Error: x\n    at a (f.js:1:2)", "runtime": "javaScript"})
        );
    }
}
