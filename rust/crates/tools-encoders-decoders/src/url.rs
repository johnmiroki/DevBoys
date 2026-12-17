use devtoys_api::{EncodingConversion, Icon, ToolEntry, ToolInfo, ToolResult, call, cli, unknown_operation};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "UrlEncoderDecoder",
        group: crate::GROUP.id,
        icon: Icon::tools('\u{0121}'),
        strings: "UrlEncoderDecoder",
        accepted_data_types: &[],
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
    pub conversion: EncodingConversion,
    pub multiline: bool,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ConvertResponse {
    pub output: String,
}

pub fn convert(request: &ConvertRequest) -> ConvertResponse {
    let output = if request.multiline {
        request
            .input
            .split('\n')
            .map(|line| encode_or_decode(line.strip_suffix('\r').unwrap_or(line), request.conversion))
            .collect::<Vec<_>>()
            .join("\n")
    } else {
        encode_or_decode(&request.input, request.conversion)
    };
    ConvertResponse { output }
}

pub fn encode_or_decode(input: &str, conversion: EncodingConversion) -> String {
    match conversion {
        EncodingConversion::Encode => encode_url_data(input),
        EncodingConversion::Decode => decode_url_data(input),
    }
}

/// Same escaping as .NET `Uri.EscapeDataString`: everything but RFC 3986 unreserved characters.
pub fn encode_url_data(data: &str) -> String {
    if data.trim().is_empty() {
        return String::new();
    }
    let mut encoded = String::with_capacity(data.len());
    for &byte in data.as_bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            encoded.push(byte as char);
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

/// Same unescaping as .NET `Uri.UnescapeDataString`: escape sequences that do not form valid UTF-8 are kept as they are.
pub fn decode_url_data(data: &str) -> String {
    if data.trim().is_empty() {
        return String::new();
    }
    let mut decoded = String::with_capacity(data.len());
    let mut rest = data;
    while !rest.is_empty() {
        let escaped_run = escaped_run_length(rest);
        if escaped_run == 0 {
            let next = rest.chars().next().expect("rest is not empty");
            decoded.push(next);
            rest = &rest[next.len_utf8()..];
            continue;
        }
        let (run, tail) = rest.split_at(escaped_run);
        decode_escaped_run(run, &mut decoded);
        rest = tail;
    }
    decoded
}

fn escaped_run_length(text: &str) -> usize {
    text.as_bytes()
        .chunks(3)
        .take_while(|chunk| {
            chunk.len() == 3 && chunk[0] == b'%' && chunk[1].is_ascii_hexdigit() && chunk[2].is_ascii_hexdigit()
        })
        .count()
        * 3
}

fn decode_escaped_run(run: &str, decoded: &mut String) {
    let bytes: Vec<u8> = run
        .as_bytes()
        .chunks(3)
        .map(|chunk| {
            u8::from_str_radix(std::str::from_utf8(&chunk[1..]).expect("hex digits are ASCII"), 16).expect("hex digits")
        })
        .collect();
    let mut offset = 0;
    for chunk in bytes.utf8_chunks() {
        decoded.push_str(chunk.valid());
        offset += chunk.valid().len();
        let invalid = chunk.invalid().len();
        decoded.push_str(&run[offset * 3..(offset + invalid) * 3]);
        offset += invalid;
    }
}

/// Encode or decode URL text.
#[derive(Debug, clap::Args)]
pub struct Args {
    /// The text to encode or decode, or a path to a file containing it ('-' reads stdin).
    #[arg(short, long)]
    input: String,
    #[arg(short, long, value_enum, default_value_t)]
    conversion: EncodingConversion,
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    let input = cli::read_input_text(&args.input)?;
    cli::write_output_text(&encode_or_decode(&input, args.conversion), None)?;
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_url() {
        for (input, expected) in [
            ("", ""),
            ("<hello world>", "%3Chello%20world%3E"),
            ("%3Chello%20world%3E", "%253Chello%2520world%253E"),
        ] {
            assert_eq!(encode_url_data(input), expected, "{input:?}");
        }
    }

    #[test]
    fn decodes_url() {
        for (input, expected) in [
            ("", ""),
            ("%3Chello%20world%3E", "<hello world>"),
            ("%253Chello%2520world%253E", "%3Chello%20world%3E"),
        ] {
            assert_eq!(decode_url_data(input), expected, "{input:?}");
        }
    }

    #[test]
    fn decode_keeps_invalid_sequences() {
        assert_eq!(decode_url_data("caf%C3%A9 %FF%41 %zz %4"), "café %FFA %zz %4");
    }

    fn convert_text(input: &str, encode: bool, multiline: bool) -> String {
        let conversion = if encode {
            EncodingConversion::Encode
        } else {
            EncodingConversion::Decode
        };
        convert(&ConvertRequest {
            input: input.to_owned(),
            conversion,
            multiline,
        })
        .output
    }

    #[test]
    fn single_line_conversion() {
        for (input, expected, encode) in [
            ("hello world", "hello%20world", true),
            ("hello\r\nworld\r\n!!", "hello%0D%0Aworld%0D%0A%21%21", true),
            ("hello\nworld\n!!", "hello%0Aworld%0A%21%21", true),
            ("hello%20world", "hello world", false),
            ("hello%0D%0Aworld%0D%0A%21%21", "hello\r\nworld\r\n!!", false),
            ("hello%0Aworld%0A%21%21", "hello\nworld\n!!", false),
        ] {
            assert_eq!(convert_text(input, encode, false), expected, "{input:?}");
        }
    }

    #[test]
    fn multi_line_conversion() {
        for (input, expected, encode) in [
            ("Hello world", "Hello%20world", true),
            ("Hello\nworld\n!!", "Hello\nworld\n%21%21", true),
            ("Hello%20world", "Hello world", false),
            ("Hello\nworld\n%21%21", "Hello\nworld\n!!", false),
        ] {
            assert_eq!(convert_text(input, encode, true), expected, "{input:?}");
        }
    }

    #[test]
    fn invoke_round_trips_json() {
        let response = invoke(
            "convert",
            serde_json::json!({"input": "a b", "conversion": "encode", "multiline": false}),
        )
        .unwrap();
        assert_eq!(response, serde_json::json!({"output": "a%20b"}));
    }
}
