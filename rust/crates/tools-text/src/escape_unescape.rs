use std::path::PathBuf;

use devtoys_api::{
    EncodingConversion, Icon, ToolEntry, ToolInfo, ToolResult, call, cli, data_types, unknown_operation,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "EscapeUnescape",
        group: crate::GROUP.id,
        icon: Icon::tools('\u{0130}'),
        strings: "EscapeUnescape",
        accepted_data_types: &[data_types::ESCAPED_CHARACTERS],
    },
    invoke,
};

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "convert" => call(payload, |r: ConvertRequest| Ok(convert(&r))),
        _ => unknown_operation(op),
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvertRequest {
    pub input: String,
    /// `encode` escapes, `decode` unescapes.
    pub conversion: EncodingConversion,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ConvertResponse {
    pub output: String,
}

pub fn convert(request: &ConvertRequest) -> ConvertResponse {
    let output = match request.conversion {
        EncodingConversion::Encode => escape(&request.input),
        EncodingConversion::Decode => unescape(&request.input).unwrap_or_default(),
    };
    ConvertResponse { output }
}

const ESCAPES: [(char, char); 7] = [
    ('\n', 'n'),
    ('\r', 'r'),
    ('\t', 't'),
    ('\u{8}', 'b'),
    ('\u{c}', 'f'),
    ('"', '"'),
    ('\\', '\\'),
];

pub fn escape(data: &str) -> String {
    if data.trim().is_empty() {
        return String::new();
    }
    let mut escaped = String::with_capacity(data.len());
    for c in data.chars() {
        match ESCAPES.iter().find(|&&(raw, _)| raw == c) {
            Some(&(_, code)) => {
                escaped.push('\\');
                escaped.push(code);
            }
            None => escaped.push(c),
        }
    }
    escaped
}

/// Returns `None` for empty or whitespace-only text, which the original reports as a failure.
pub fn unescape(data: &str) -> Option<String> {
    if data.trim().is_empty() {
        return None;
    }
    let mut unescaped = String::with_capacity(data.len());
    let mut chars = data.chars().peekable();
    while let Some(c) = chars.next() {
        let raw = (c == '\\')
            .then(|| chars.peek())
            .flatten()
            .and_then(|next| ESCAPES.iter().find(|&&(_, code)| code == *next))
            .map(|&(raw, _)| raw);
        match raw {
            Some(raw) => {
                chars.next();
                unescaped.push(raw);
            }
            None => unescaped.push(c),
        }
    }
    Some(unescaped)
}

/// Whether the text contains an escape sequence such as `\n` or `\"`, as the original
/// `EscapedCharactersDetector` decides for smart detection.
pub fn has_escaped_characters(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed.parse::<i64>().is_ok() {
        return false;
    }
    text.as_bytes()
        .windows(2)
        .any(|pair| pair[0] == b'\\' && b"nrtfb\\\"".contains(&pair[1]))
}

/// Escape or unescape text.
#[derive(Debug, clap::Args)]
pub struct Args {
    /// Text or path to a file to convert to escaped or unescaped text ('-' reads stdin).
    #[arg(short, long)]
    input: String,
    /// Path to the output file. Prints to stdout when omitted.
    #[arg(short = 'o', long = "outputFile")]
    output_file: Option<PathBuf>,
    /// Whether to escape (encode) or unescape (decode) the input text.
    #[arg(short, long, value_enum, default_value_t, ignore_case = true)]
    conversion: EncodingConversion,
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    let input = cli::read_input_text(&args.input)?;
    let output = match args.conversion {
        EncodingConversion::Encode => Some(escape(&input)),
        EncodingConversion::Decode => unescape(&input),
    };
    match output {
        Some(output) => {
            cli::write_output_text(&output, args.output_file.as_deref())?;
            Ok(0)
        }
        None => {
            eprintln!();
            Ok(-1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_string() {
        for (input, expected) in [
            ("", ""),
            ("hello world", "hello world"),
            ("hello\rworld", "hello\\rworld"),
            ("a\n\t\u{8}\u{c}\"\\b", "a\\n\\t\\b\\f\\\"\\\\b"),
        ] {
            assert_eq!(escape(input), expected, "{input:?}");
        }
    }

    #[test]
    fn unescapes_string() {
        for (input, expected) in [
            ("", ""),
            ("hello world", "hello world"),
            ("hello\rworld", "hello\rworld"),
            ("hello\\rworld", "hello\rworld"),
            ("a\\n\\t\\b\\f\\\"\\\\b", "a\n\t\u{8}\u{c}\"\\b"),
            ("\\x and trailing \\", "\\x and trailing \\"),
        ] {
            assert_eq!(unescape(input).unwrap_or_default(), expected, "{input:?}");
        }
        assert_eq!(unescape("  "), None);
    }

    #[test]
    fn switching_conversion_mode_round_trips() {
        let escaped = convert(&ConvertRequest {
            input: "hello\rworld".into(),
            conversion: EncodingConversion::Encode,
        });
        assert_eq!(escaped.output, "hello\\rworld");
        let unescaped = convert(&ConvertRequest {
            input: escaped.output,
            conversion: EncodingConversion::Decode,
        });
        assert_eq!(unescaped.output, "hello\rworld");
        let escaped = convert(&ConvertRequest {
            input: "hello\rworld\r".into(),
            conversion: EncodingConversion::Encode,
        });
        assert_eq!(escaped.output, "hello\\rworld\\r");
    }

    #[test]
    fn detects_escaped_characters() {
        for (input, expected) in [
            ("", false),
            (" ", false),
            ("hello world", false),
            ("hello\rworld", false),
            ("hello\\rworld", true),
            ("hello\\nworld", true),
            ("hello\\\\world", true),
            ("hello\\\"world", true),
            ("hello\\tworld", true),
            ("hello\\fworld", true),
            ("hello\\bworld", true),
            ("hello\\xworld", false),
        ] {
            assert_eq!(has_escaped_characters(input), expected, "{input:?}");
        }
    }

    #[test]
    fn invoke_round_trips_json() {
        let response = invoke("convert", serde_json::json!({"input": "a\"b", "conversion": "encode"})).unwrap();
        assert_eq!(response, serde_json::json!({"output": "a\\\"b"}));
        let response = invoke("convert", serde_json::json!({"input": " ", "conversion": "decode"})).unwrap();
        assert_eq!(response, serde_json::json!({"output": ""}));
    }

    #[test]
    fn cli_accepts_original_conversion_names() {
        use clap::Parser;

        #[derive(Parser)]
        struct Cli {
            #[command(flatten)]
            args: Args,
        }

        let cli = Cli::try_parse_from(["esc", "-i", "x", "-c", "Decode", "-o", "out.txt"]).unwrap();
        assert_eq!(cli.args.conversion, EncodingConversion::Decode);
        let cli = Cli::try_parse_from(["esc", "--input", "x"]).unwrap();
        assert_eq!(cli.args.conversion, EncodingConversion::Encode);
    }

    #[test]
    fn leaves_unsupported_sequences_and_control_characters_alone() {
        assert_eq!(unescape("\\u0041\\x41\\/\\'").unwrap(), "\\u0041\\x41\\/\\'");
        assert_eq!(escape("\u{0}\u{b}é😀"), "\u{0}\u{b}é😀");
        assert_eq!(unescape("\\\\n").unwrap(), "\\n");
    }

    #[test]
    fn cli_drops_utf8_bom_of_input_file() {
        use clap::Parser;

        #[derive(Parser)]
        struct Cli {
            #[command(flatten)]
            args: Args,
        }

        let dir = std::env::temp_dir().join(format!("tools-text-escape-bom-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (input, output) = (dir.join("in.txt"), dir.join("out.txt"));
        std::fs::write(&input, "\u{feff}a\"b").unwrap();
        let cli = Cli::try_parse_from(["esc", "-i", input.to_str().unwrap(), "-o", output.to_str().unwrap()]).unwrap();
        assert_eq!(run(cli.args).unwrap(), 0);
        let escaped = std::fs::read_to_string(&output).unwrap();
        std::fs::remove_dir_all(dir).unwrap();
        assert_eq!(escaped, "a\\\"b");
    }
}
