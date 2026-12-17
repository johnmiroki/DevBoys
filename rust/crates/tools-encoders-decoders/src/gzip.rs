use std::io::{Read, Write};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use devtoys_api::{Icon, ToolEntry, ToolInfo, ToolResult, call, cli, data_types, unknown_operation};
use flate2::read::MultiGzDecoder;
use flate2::{Compression, GzBuilder};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "GZipEncoderDecoder",
        group: crate::GROUP.id,
        icon: Icon::tools('\u{0120}'),
        strings: "GZipEncoderDecoder",
        accepted_data_types: &[data_types::GZIP],
    },
    invoke,
};

pub const INVALID_GZIP_DATA: &str = "InvalidGZipData";
const INVALID_GZIP_DATA_TEXT: &str = "<Invalid GZip data>";

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "convert" => call(payload, |r: ConvertRequest| Ok(convert(&r))),
        _ => unknown_operation(op),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "camelCase")]
pub enum CompressionMode {
    #[default]
    Compress,
    Decompress,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvertRequest {
    pub input: String,
    pub mode: CompressionMode,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ConvertResponse {
    pub output: String,
    /// Resource key of the error shown instead of the output.
    pub error: Option<&'static str>,
    /// Size difference between input and output, in percent of the uncompressed text.
    /// `null` when it cannot be computed, for example for an empty text.
    pub compression_ratio: Option<f64>,
}

pub fn convert(request: &ConvertRequest) -> ConvertResponse {
    let result = match request.mode {
        CompressionMode::Compress => Ok(compress(&request.input)),
        CompressionMode::Decompress => decompress(&request.input),
    };
    match result {
        Ok((output, ratio)) => ConvertResponse {
            output,
            error: None,
            compression_ratio: Some(ratio).filter(|r| r.is_finite()),
        },
        Err(error) => ConvertResponse {
            output: String::new(),
            error: Some(error),
            compression_ratio: Some(0.0),
        },
    }
}

/// .NET writes the operating system of the machine in the GZip header, so the output differs by platform.
const fn header_operating_system() -> u8 {
    if cfg!(windows) {
        10
    } else if cfg!(target_os = "macos") {
        19
    } else {
        3
    }
}

/// Compresses the UTF-8 text and returns it as Base64 with the size difference in percent.
pub fn compress(data: &str) -> (String, f64) {
    let mut encoder = GzBuilder::new()
        .operating_system(header_operating_system())
        .write(Vec::new(), Compression::default());
    encoder.write_all(data.as_bytes()).expect("writing to memory");
    let compressed = STANDARD.encode(encoder.finish().expect("writing to memory"));
    let ratio = size_difference_percent(utf16_len(data), compressed.len());
    (compressed, ratio)
}

/// Decompresses Base64 GZip data into UTF-8 text and returns it with the size difference in percent.
pub fn decompress(compressed_data: &str) -> Result<(String, f64), &'static str> {
    let compact: String = compressed_data.chars().filter(|c| !c.is_ascii_whitespace()).collect();
    let bytes = crate::DOTNET_BASE64.decode(compact).map_err(|_| INVALID_GZIP_DATA)?;
    let mut decompressed = Vec::new();
    if !bytes.is_empty() {
        MultiGzDecoder::new(bytes.as_slice())
            .read_to_end(&mut decompressed)
            .map_err(|_| INVALID_GZIP_DATA)?;
    }
    let text =
        String::from_utf8_lossy(decompressed.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&decompressed)).into_owned();
    let text_length = utf16_len(&text);
    let ratio = size_difference_percent(text_length, utf16_len(compressed_data));
    Ok((text, ratio))
}

fn size_difference_percent(uncompressed_length: usize, compressed_length: usize) -> f64 {
    (uncompressed_length as f64 - compressed_length as f64) / uncompressed_length as f64 * 100.0
}

fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}

/// Compress or decompress a text with GZip.
#[derive(Debug, clap::Args)]
pub struct Args {
    /// The text to compress or the Base64 GZip data to decompress, or a path to a file containing it ('-' reads stdin).
    #[arg(short, long)]
    input: String,
    #[arg(short, long, value_enum, default_value_t)]
    mode: CompressionMode,
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    let input = cli::read_input_text(&args.input)?;
    let output = match args.mode {
        CompressionMode::Compress => compress(&input).0,
        CompressionMode::Decompress => {
            decompress(&input).map_or_else(|_| INVALID_GZIP_DATA_TEXT.to_owned(), |(text, _)| text)
        }
    };
    cli::write_output_text(&output, None)?;
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn expected_for_platform(windows: &'static str, macos: &'static str, linux: &'static str) -> &'static str {
        if cfg!(windows) {
            windows
        } else if cfg!(target_os = "macos") {
            macos
        } else {
            linux
        }
    }

    #[test]
    fn compresses_to_gzip() {
        for (input, windows, macos, linux) in [
            (
                "",
                "H4sIAAAAAAAACgMAAAAAAAAAAAA=",
                "H4sIAAAAAAAAEwMAAAAAAAAAAAA=",
                "H4sIAAAAAAAAAwMAAAAAAAAAAAA=",
            ),
            (
                "  ",
                "H4sIAAAAAAAAClNQAACVFjPvAgAAAA==",
                "H4sIAAAAAAAAE1NQAACVFjPvAgAAAA==",
                "H4sIAAAAAAAAA1NQAACVFjPvAgAAAA==",
            ),
            (
                "Hello World!",
                "H4sIAAAAAAAACvNIzcnJVwjPL8pJUQQAoxwpHAwAAAA=",
                "H4sIAAAAAAAAE/NIzcnJVwjPL8pJUQQAoxwpHAwAAAA=",
                "H4sIAAAAAAAAA/NIzcnJVwjPL8pJUQQAoxwpHAwAAAA=",
            ),
            (
                "Hello World! é)à",
                "H4sIAAAAAAAACvNIzcnJVwjPL8pJUVQ4vFLz8AIAeJm72xIAAAA=",
                "H4sIAAAAAAAAE/NIzcnJVwjPL8pJUVQ4vFLz8AIAeJm72xIAAAA=",
                "H4sIAAAAAAAAA/NIzcnJVwjPL8pJUVQ4vFLz8AIAeJm72xIAAAA=",
            ),
            (
                "H4sIAAAAAAAACvNIzcnJVwjPL8pJUVQ4vFLz8AIAeJm72xIAAAA=",
                "H4sIAAAAAAAACvMwKfZ0hALnMj/PquQ8r7DyrAAfiwKv0LBAkzI3nyoLR0/HVK9cc6MKsFJbAI7LDrY0AAAA",
                "H4sIAAAAAAAAE/MwKfZ0hALnMj/PquQ8r7DyrAAfiwKv0LBAkzI3nyoLR0/HVK9cc6MKsFJbAI7LDrY0AAAA",
                "H4sIAAAAAAAAA/MwKfZ0hALnMj/PquQ8r7DyrAAfiwKv0LBAkzI3nyoLR0/HVK9cc6MKsFJbAI7LDrY0AAAA",
            ),
        ] {
            assert_eq!(
                compress(input).0,
                expected_for_platform(windows, macos, linux),
                "{input:?}"
            );
        }
    }

    #[test]
    fn decompresses_gzip() {
        for (input, expected) in [
            ("H4sIAAAAAAAACgMAAAAAAAAAAAA=", ""),
            ("H4sIAAAAAAAAClNQAACVFjPvAgAAAA==", "  "),
            ("H4sIAAAAAAAACvNIzcnJVwjPL8pJUQQAoxwpHAwAAAA=", "Hello World!"),
            (
                "H4sIAAAAAAAACvNIzcnJVwjPL8pJUVQ4vFLz8AIAeJm72xIAAAA=",
                "Hello World! é)à",
            ),
            (
                "H4sIAAAAAAAACvMwKfZ0hALnMj/PquQ8r7DyrAAfiwKv0LBAkzI3nyoLR0/HVK9cc6MKsFJbAI7LDrY0AAAA",
                "H4sIAAAAAAAACvNIzcnJVwjPL8pJUVQ4vFLz8AIAeJm72xIAAAA=",
            ),
        ] {
            assert_eq!(decompress(input).unwrap().0, expected, "{input:?}");
        }
        assert_eq!(decompress("Hello"), Err(INVALID_GZIP_DATA));
    }

    #[test]
    fn switch_conversion_mode() {
        let compressed = convert(&ConvertRequest {
            input: "<hello world>".into(),
            mode: CompressionMode::Compress,
        });
        assert_eq!(
            compressed.output,
            expected_for_platform(
                "H4sIAAAAAAAACrPJSM3JyVcozy/KSbEDAKEb3mcNAAAA",
                "H4sIAAAAAAAAE7PJSM3JyVcozy/KSbEDAKEb3mcNAAAA",
                "H4sIAAAAAAAAA7PJSM3JyVcozy/KSbEDAKEb3mcNAAAA"
            )
        );
        let decompressed = convert(&ConvertRequest {
            input: compressed.output,
            mode: CompressionMode::Decompress,
        });
        assert_eq!(decompressed.output, "<hello world>");
    }

    #[test]
    fn reports_compression_ratio() {
        let response = convert(&ConvertRequest {
            input: "Hello World!".into(),
            mode: CompressionMode::Compress,
        });
        assert_eq!(response.compression_ratio, Some((12.0 - 44.0) / 12.0 * 100.0));
        let empty = convert(&ConvertRequest {
            input: String::new(),
            mode: CompressionMode::Compress,
        });
        assert_eq!(empty.compression_ratio, None);
    }

    #[test]
    fn cli_prints_invalid_data_and_succeeds() {
        let args = Args {
            input: "Hello".into(),
            mode: CompressionMode::Decompress,
        };
        assert_eq!(run(args).unwrap(), 0);
    }

    #[test]
    fn invoke_reports_invalid_data() {
        let response = invoke("convert", serde_json::json!({"input": "Hello", "mode": "decompress"})).unwrap();
        assert_eq!(
            response,
            serde_json::json!({"output": "", "error": "InvalidGZipData", "compressionRatio": 0.0})
        );
    }
}
