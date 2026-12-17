use std::path::PathBuf;

use devtoys_api::{Icon, ToolEntry, ToolInfo, ToolResult, call, cli, unknown_operation};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::byte_formats::{
    HexStyle, format_base64, format_binary, format_decimal, format_hex, parse_base64, parse_binary, parse_decimal,
    parse_hex,
};
use crate::text_encoding::TextEncoding;

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "BytesConverter",
        group: crate::GROUP.id,
        icon: Icon::fluent('\u{F57E}'),
        strings: "BytesConverter",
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

/// How the bytes are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "camelCase")]
pub enum ByteFormat {
    /// Text in the chosen text encoding.
    #[default]
    Text,
    Hex,
    Binary,
    Base64,
    /// Decimal byte values 0 to 255.
    Decimal,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvertRequest {
    pub input: String,
    pub input_format: ByteFormat,
    pub encoding: TextEncoding,
    pub hex_style: HexStyle,
    pub uppercase: bool,
}

#[derive(Debug, Serialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct ConvertResponse {
    /// String key of the input error, if the input cannot be read in its format.
    pub error: Option<&'static str>,
    pub byte_count: usize,
    /// The bytes as text, or `None` when they are not valid in the chosen encoding.
    pub text: Option<String>,
    pub hex: String,
    pub binary: String,
    pub base64: String,
    pub decimal: String,
}

pub fn parse(input: &str, format: ByteFormat, encoding: TextEncoding) -> Result<Vec<u8>, &'static str> {
    match format {
        ByteFormat::Text => Ok(encoding.encode(input)),
        ByteFormat::Hex => parse_hex(input).ok_or("InvalidHex"),
        ByteFormat::Binary => parse_binary(input).ok_or("InvalidBinary"),
        ByteFormat::Base64 => parse_base64(input).ok_or("InvalidBase64"),
        ByteFormat::Decimal => parse_decimal(input).ok_or("InvalidDecimal"),
    }
}

pub fn convert(request: &ConvertRequest) -> ConvertResponse {
    match parse(&request.input, request.input_format, request.encoding) {
        Ok(bytes) => ConvertResponse {
            error: None,
            byte_count: bytes.len(),
            text: request.encoding.decode(&bytes),
            hex: format_hex(&bytes, request.hex_style, request.uppercase),
            binary: format_binary(&bytes),
            base64: format_base64(&bytes),
            decimal: format_decimal(&bytes),
        },
        Err(error) => ConvertResponse {
            error: Some(error),
            ..ConvertResponse::default()
        },
    }
}

/// Convert bytes between text (in a text encoding), hexadecimal, binary, Base64 and decimal byte values.
#[derive(Debug, clap::Args)]
pub struct Args {
    /// The data to convert, or a path to a file containing it ('-' reads stdin).
    #[arg(short, long)]
    input: String,
    /// File to write the result to. Prints to stdout when omitted.
    #[arg(short = 'o', long = "outputFile")]
    output_file: Option<PathBuf>,
    /// How the input is written.
    #[arg(short, long, value_enum, default_value_t)]
    from: ByteFormat,
    /// How to write the output.
    #[arg(short, long, value_enum, default_value_t = ByteFormat::Hex)]
    to: ByteFormat,
    /// Text encoding used to turn text into bytes and back.
    #[arg(short, long, value_enum, default_value_t)]
    encoding: TextEncoding,
    /// Layout of hexadecimal output.
    #[arg(long = "hexStyle", value_enum, default_value_t)]
    hex_style: HexStyle,
    /// Write hexadecimal digits in uppercase.
    #[arg(short, long)]
    uppercase: bool,
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    let input = cli::read_input_text(&args.input)?;
    let bytes = match parse(&input, args.from, args.encoding) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("{}", english_error(error));
            return Ok(-1);
        }
    };
    let output = match args.to {
        ByteFormat::Text => match args.encoding.decode(&bytes) {
            Some(text) => text,
            None => {
                eprintln!("The bytes are not valid {:?} text.", args.encoding);
                return Ok(-1);
            }
        },
        ByteFormat::Hex => format_hex(&bytes, args.hex_style, args.uppercase),
        ByteFormat::Binary => format_binary(&bytes),
        ByteFormat::Base64 => format_base64(&bytes),
        ByteFormat::Decimal => format_decimal(&bytes),
    };
    cli::write_output_text(&output, args.output_file.as_deref())?;
    Ok(0)
}

fn english_error(key: &str) -> &'static str {
    match key {
        "InvalidHex" => "Invalid hexadecimal bytes.",
        "InvalidBinary" => "Invalid binary bytes: use groups of up to 8 bits.",
        "InvalidBase64" => "Invalid Base64.",
        _ => "Invalid decimal bytes: use values from 0 to 255.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(input: &str, input_format: ByteFormat, encoding: TextEncoding) -> ConvertRequest {
        ConvertRequest {
            input: input.into(),
            input_format,
            encoding,
            hex_style: HexStyle::Spaced,
            uppercase: false,
        }
    }

    /// Expected values from python3: `b = "Hi€".encode("utf-16-le")`, then `b.hex(" ")`,
    /// `" ".join(f"{x:08b}" for x in b)`, `base64.b64encode(b)` and `list(b)`.
    #[test]
    fn text_converts_to_every_format_in_its_encoding() {
        let response = convert(&request("Hi€", ByteFormat::Text, TextEncoding::Utf16Le));
        assert_eq!(
            response,
            ConvertResponse {
                error: None,
                byte_count: 6,
                text: Some("Hi€".into()),
                hex: "48 00 69 00 ac 20".into(),
                binary: "01001000 00000000 01101001 00000000 10101100 00100000".into(),
                base64: "SABpAKwg".into(),
                decimal: "72 0 105 0 172 32".into(),
            }
        );
    }

    #[test]
    fn bytes_that_are_not_text_have_no_text() {
        let response = convert(&request("ff fe", ByteFormat::Hex, TextEncoding::Utf8));
        assert_eq!(response.text, None);
        assert_eq!(response.decimal, "255 254");
        assert_eq!(
            convert(&request("ff fe", ByteFormat::Hex, TextEncoding::Latin1))
                .text
                .as_deref(),
            Some("ÿþ")
        );
    }

    #[test]
    fn invalid_input_reports_a_string_key() {
        for (input, format, key) in [
            ("xyz", ByteFormat::Hex, "InvalidHex"),
            ("2", ByteFormat::Binary, "InvalidBinary"),
            ("!", ByteFormat::Base64, "InvalidBase64"),
            ("300", ByteFormat::Decimal, "InvalidDecimal"),
        ] {
            assert_eq!(convert(&request(input, format, TextEncoding::Utf8)).error, Some(key));
        }
    }

    #[test]
    fn invoke_round_trips_json() {
        let response = invoke(
            "convert",
            serde_json::json!({"input": "SGk=", "inputFormat": "base64", "encoding": "utf8", "hexStyle": "cArray", "uppercase": true}),
        )
        .unwrap();
        assert_eq!(
            response,
            serde_json::json!({"error": null, "byteCount": 2, "text": "Hi", "hex": "{\n  0x48, 0x69\n}", "binary": "01001000 01101001", "base64": "SGk=", "decimal": "72 105"})
        );
    }
}
