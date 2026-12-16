use std::path::PathBuf;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use devtoys_api::{
    EncodingConversion, Icon, ToolEntry, ToolInfo, ToolResult, call, cli, data_types, unknown_operation,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "Base64TextEncoderDecoder",
        group: crate::GROUP.id,
        icon: Icon::tools('\u{0100}'),
        strings: "Base64TextEncoderDecoder",
        accepted_data_types: &[data_types::BASE64_TEXT, data_types::TEXT],
    },
    invoke,
};

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "convert" => call(payload, |r: ConvertRequest| Ok(convert(&r))),
        _ => unknown_operation(op),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "camelCase")]
pub enum Base64Encoding {
    #[default]
    Utf8,
    Ascii,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvertRequest {
    pub input: String,
    pub conversion: EncodingConversion,
    pub encoding: Base64Encoding,
    pub multiline: bool,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ConvertResponse {
    pub output: String,
}

/// Same output as the original GUI tool: an undecodable line is replaced by the `InvalidBase64` string key.
pub fn convert(request: &ConvertRequest) -> ConvertResponse {
    let convert_line = |line: &str| match request.conversion {
        EncodingConversion::Encode => text_to_base64(line, request.encoding),
        EncodingConversion::Decode if !line.is_empty() && !is_base64_strict(line) => "InvalidBase64".to_owned(),
        EncodingConversion::Decode => base64_to_text(line, request.encoding),
    };

    let output = if request.multiline {
        request
            .input
            .split('\n')
            .map(|line| convert_line(line.strip_suffix('\r').unwrap_or(line)))
            .collect::<Vec<_>>()
            .join("\n")
    } else {
        convert_line(&request.input)
    };
    ConvertResponse { output }
}

pub fn is_base64_strict(data: &str) -> bool {
    let data = data.trim();
    if data.is_empty() || !data.len().is_multiple_of(4) {
        return false;
    }
    if !data
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/' || b == b'=')
    {
        return false;
    }
    let length = data.len();
    match data.find('=') {
        None => {}
        Some(i) if i == length - 1 => {}
        Some(i) if i == length - 2 && data.ends_with('=') => {}
        Some(_) => return false,
    }
    let Ok(bytes) = crate::DOTNET_BASE64.decode(data) else {
        return false;
    };
    let Ok(decoded) = std::str::from_utf8(&bytes) else {
        return false;
    };
    decoded.chars().all(|c| {
        let c = c as u32;
        c == 0x9
            || c == 0xA
            || c == 0xD
            || (0x20..=0xD7FF).contains(&c)
            || (0xE000..=0xFFFD).contains(&c)
            || c >= 0x10000
    })
}

pub fn text_to_base64(text: &str, encoding: Base64Encoding) -> String {
    if text.trim().is_empty() {
        return String::new();
    }
    match encoding {
        Base64Encoding::Utf8 => STANDARD.encode(text.as_bytes()),
        Base64Encoding::Ascii => STANDARD.encode(to_ascii_bytes(text)),
    }
}

pub fn base64_to_text(data: &str, encoding: Base64Encoding) -> String {
    if data.trim().is_empty() {
        return String::new();
    }
    let mut compact: String = data.chars().filter(|c| !c.is_whitespace()).collect();
    while !compact.len().is_multiple_of(4) {
        compact.push('=');
    }
    let Ok(bytes) = crate::DOTNET_BASE64.decode(compact) else {
        return String::new();
    };
    match encoding {
        Base64Encoding::Utf8 => String::from_utf8_lossy(&bytes).into_owned(),
        Base64Encoding::Ascii => bytes
            .iter()
            .map(|&b| if b.is_ascii() { b as char } else { '?' })
            .collect(),
    }
}

fn to_ascii_bytes(text: &str) -> Vec<u8> {
    text.chars()
        .map(|c| if c.is_ascii() { c as u8 } else { b'?' })
        .collect()
}

/// Encode or decode Base64 text.
#[derive(Debug, clap::Args)]
pub struct Args {
    /// The text to process, or a path to a file containing it ('-' reads stdin).
    #[arg(short, long)]
    input: String,
    /// File to write the result to. Prints to stdout when omitted.
    #[arg(short = 'o', long = "outputFile")]
    output_file: Option<PathBuf>,
    #[arg(short, long, value_enum, default_value_t)]
    conversion: EncodingConversion,
    #[arg(short, long, value_enum, default_value_t)]
    encoding: Base64Encoding,
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    let input = cli::read_input_text(&args.input)?;
    let output = match args.conversion {
        EncodingConversion::Encode => text_to_base64(&input, args.encoding),
        EncodingConversion::Decode => {
            if !is_base64_strict(&input) {
                eprintln!("Invalid Base64 text.");
                return Ok(-1);
            }
            base64_to_text(&input, args.encoding)
        }
    };
    cli::write_output_text(&output, args.output_file.as_deref())?;
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strict_validation() {
        for (input, expected) in [
            ("", false),
            (" ", false),
            ("aGVsbG8gd29ybGQ=", true),
            ("aGVsbG8gd2f9ybGQ=", false),
            ("SGVsbG8gV29y", true),
            ("SGVsbG8gVa29y", false),
        ] {
            assert_eq!(is_base64_strict(input), expected, "{input:?}");
        }
    }

    #[test]
    fn encodes_text() {
        assert_eq!(text_to_base64("", Base64Encoding::Utf8), "");
        assert_eq!(text_to_base64("Hello World!", Base64Encoding::Utf8), "SGVsbG8gV29ybGQh");
        assert_eq!(
            text_to_base64("Hello World! é)à", Base64Encoding::Utf8),
            "SGVsbG8gV29ybGQhIMOpKcOg"
        );
        assert_eq!(
            text_to_base64("Hello World! é)à", Base64Encoding::Ascii),
            "SGVsbG8gV29ybGQhID8pPw=="
        );
    }

    #[test]
    fn decodes_text() {
        assert_eq!(base64_to_text("", Base64Encoding::Utf8), "");
        assert_eq!(base64_to_text("SGVsbG8gV29ybGQh", Base64Encoding::Utf8), "Hello World!");
        assert_eq!(
            base64_to_text("SGVsbG8gV29ybGQhIMOpKcOg", Base64Encoding::Utf8),
            "Hello World! é)à"
        );
        assert_eq!(
            base64_to_text("SGVsbG8gV29ybGQhID8pPw==", Base64Encoding::Ascii),
            "Hello World! ?)?"
        );
    }

    #[test]
    fn multiline_converts_each_line() {
        let request = ConvertRequest {
            input: "Hello\r\nWorld".into(),
            conversion: EncodingConversion::Encode,
            encoding: Base64Encoding::Utf8,
            multiline: true,
        };
        assert_eq!(convert(&request).output, "SGVsbG8=\nV29ybGQ=");
    }

    #[test]
    fn decode_reports_invalid_input() {
        let request = ConvertRequest {
            input: "not base64!".into(),
            conversion: EncodingConversion::Decode,
            encoding: Base64Encoding::Utf8,
            multiline: false,
        };
        assert_eq!(convert(&request).output, "InvalidBase64");
    }

    #[test]
    fn invoke_round_trips_json() {
        let response = invoke(
            "convert",
            serde_json::json!({"input": "SGk=", "conversion": "decode", "encoding": "utf8", "multiline": false}),
        )
        .unwrap();
        assert_eq!(response, serde_json::json!({"output": "Hi"}));
    }

    #[test]
    fn decodes_text_with_astral_characters() {
        assert!(is_base64_strict("8J+YgA=="));
        assert_eq!(base64_to_text("8J+YgA==", Base64Encoding::Utf8), "😀");
    }

    #[test]
    fn multiline_decode_keeps_line_breaks_and_reports_invalid_lines() {
        let request = ConvertRequest {
            input: "SGk=\r\n\r\nnot base64!\n ".into(),
            conversion: EncodingConversion::Decode,
            encoding: Base64Encoding::Utf8,
            multiline: true,
        };
        assert_eq!(convert(&request).output, "Hi\n\nInvalidBase64\nInvalidBase64");
    }

    #[test]
    fn accepts_non_canonical_trailing_bits() {
        assert!(is_base64_strict("SGl="));
        assert_eq!(base64_to_text("SGl=", Base64Encoding::Utf8), "Hi");
    }
}
