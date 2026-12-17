use std::path::PathBuf;

use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD, URL_SAFE, URL_SAFE_NO_PAD};
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use base64::{Engine, alphabet};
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

pub use crate::text_encoding::TextEncoding as Base64Encoding;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvertRequest {
    pub input: String,
    pub conversion: EncodingConversion,
    pub encoding: Base64Encoding,
    pub multiline: bool,
    /// Uses the URL and file name safe alphabet of RFC 4648 section 5 (`-` and `_` instead of `+` and `/`).
    #[serde(default)]
    pub url_safe: bool,
    /// Writes `=` padding when encoding. Decoding accepts missing padding unless this is the standard padded form.
    #[serde(default = "padding_default")]
    pub padding: bool,
}

fn padding_default() -> bool {
    true
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ConvertResponse {
    pub output: String,
}

/// The Base64 alphabet and padding of a conversion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Base64Options {
    pub url_safe: bool,
    pub padding: bool,
}

impl Base64Options {
    pub const STANDARD: Base64Options = Base64Options {
        url_safe: false,
        padding: true,
    };

    fn is_standard(self) -> bool {
        self == Self::STANDARD
    }

    fn encoder(self) -> GeneralPurpose {
        match (self.url_safe, self.padding) {
            (false, true) => STANDARD,
            (false, false) => STANDARD_NO_PAD,
            (true, true) => URL_SAFE,
            (true, false) => URL_SAFE_NO_PAD,
        }
    }
}

const UNPADDED_STANDARD: GeneralPurpose = GeneralPurpose::new(&alphabet::STANDARD, UNPADDED_DECODING);
const UNPADDED_URL_SAFE: GeneralPurpose = GeneralPurpose::new(&alphabet::URL_SAFE, UNPADDED_DECODING);
const UNPADDED_DECODING: GeneralPurposeConfig = GeneralPurposeConfig::new()
    .with_decode_padding_mode(DecodePaddingMode::RequireNone)
    .with_decode_allow_trailing_bits(true);

/// Same output as the original GUI tool: an undecodable line is replaced by the `InvalidBase64` string key.
pub fn convert(request: &ConvertRequest) -> ConvertResponse {
    let options = Base64Options {
        url_safe: request.url_safe,
        padding: request.padding,
    };
    let convert_line = |line: &str| match request.conversion {
        EncodingConversion::Encode => encode_text(line, request.encoding, options),
        EncodingConversion::Decode if line.is_empty() => String::new(),
        EncodingConversion::Decode => {
            decode_text(line, request.encoding, options).unwrap_or_else(|| "InvalidBase64".to_owned())
        }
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
    strict_standard_bytes(data).is_some_and(|bytes| is_xml_text(&bytes))
}

/// Decodes padded standard Base64 with the syntax rules of the original tool, which allow no inner white space.
fn strict_standard_bytes(data: &str) -> Option<Vec<u8>> {
    let data = data.trim();
    if data.is_empty() || !data.len().is_multiple_of(4) {
        return None;
    }
    if !data
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/' || b == b'=')
    {
        return None;
    }
    let length = data.len();
    match data.find('=') {
        None => {}
        Some(i) if i == length - 1 => {}
        Some(i) if i == length - 2 && data.ends_with('=') => {}
        Some(_) => return None,
    }
    crate::DOTNET_BASE64.decode(data).ok()
}

/// Whether the bytes are UTF-8 text made only of characters XML allows, the original tool's test for decoded text.
fn is_xml_text(bytes: &[u8]) -> bool {
    let Ok(decoded) = std::str::from_utf8(bytes) else {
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

/// Decodes Base64 of either alphabet with optional padding; white space is allowed only around the data.
pub(crate) fn lenient_bytes(data: &str, url_safe: bool) -> Option<Vec<u8>> {
    let data = data.trim();
    let unpadded = data.trim_end_matches('=');
    let padding = data.len() - unpadded.len();
    if unpadded.is_empty() || padding > 2 || (padding > 0 && !data.len().is_multiple_of(4)) || unpadded.len() % 4 == 1 {
        return None;
    }
    let (extra62, extra63) = if url_safe { (b'-', b'_') } else { (b'+', b'/') };
    if !unpadded
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == extra62 || b == extra63)
    {
        return None;
    }
    let engine = if url_safe { UNPADDED_URL_SAFE } else { UNPADDED_STANDARD };
    engine.decode(unpadded).ok()
}

pub fn text_to_base64(text: &str, encoding: Base64Encoding) -> String {
    encode_text(text, encoding, Base64Options::STANDARD)
}

pub fn encode_text(text: &str, encoding: Base64Encoding, options: Base64Options) -> String {
    if text.trim().is_empty() {
        return String::new();
    }
    options.encoder().encode(encoding.encode(text))
}

/// Decodes one Base64 text, or returns `None` when it is not Base64 of text in `encoding`. UTF-8 and ASCII keep the
/// original tool's rules: the bytes must be UTF-8 text, and ASCII shows other bytes as `?`.
pub fn decode_text(data: &str, encoding: Base64Encoding, options: Base64Options) -> Option<String> {
    let legacy_encoding = matches!(encoding, Base64Encoding::Utf8 | Base64Encoding::Ascii);
    if options.is_standard() && legacy_encoding {
        return is_base64_strict(data).then(|| base64_to_text(data, encoding));
    }
    let bytes = if options.is_standard() {
        strict_standard_bytes(data)?
    } else {
        lenient_bytes(data, options.url_safe)?
    };
    if legacy_encoding {
        return is_xml_text(&bytes).then(|| bytes_to_text(&bytes, encoding));
    }
    encoding.decode(&bytes)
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
    bytes_to_text(&bytes, encoding)
}

fn bytes_to_text(bytes: &[u8], encoding: Base64Encoding) -> String {
    match encoding {
        Base64Encoding::Utf8 => String::from_utf8_lossy(bytes).into_owned(),
        Base64Encoding::Ascii => bytes
            .iter()
            .map(|&b| if b.is_ascii() { b as char } else { '?' })
            .collect(),
        other => other.decode(bytes).unwrap_or_default(),
    }
}

/// Encode text to Base64 or decode Base64 to text, in a chosen text encoding and Base64 alphabet (RFC 4648).
#[derive(Debug, clap::Args)]
pub struct Args {
    /// The text to process, or a path to a file containing it ('-' reads stdin).
    #[arg(short, long)]
    input: String,
    /// File to write the result to. Prints to stdout when omitted.
    #[arg(short = 'o', long = "outputFile")]
    output_file: Option<PathBuf>,
    /// Whether to encode text to Base64 or decode Base64 to text.
    #[arg(short, long, value_enum, default_value_t)]
    conversion: EncodingConversion,
    /// Text encoding of the bytes inside the Base64 (UTF-16 and UTF-32 without byte order mark).
    #[arg(short, long, value_enum, default_value_t)]
    encoding: Base64Encoding,
    /// Use the URL-safe Base64URL alphabet ('-' and '_' instead of '+' and '/').
    #[arg(long = "urlSafe")]
    url_safe: bool,
    /// Omit the '=' padding when encoding; decoding then also accepts unpadded input.
    #[arg(long = "noPadding")]
    no_padding: bool,
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    let input = cli::read_input_text(&args.input)?;
    let options = Base64Options {
        url_safe: args.url_safe,
        padding: !args.no_padding,
    };
    let output = match args.conversion {
        EncodingConversion::Encode => encode_text(&input, args.encoding, options),
        EncodingConversion::Decode => match decode_text(&input, args.encoding, options) {
            Some(text) if !input.trim().is_empty() => text,
            _ => {
                eprintln!("Invalid Base64 text.");
                return Ok(-1);
            }
        },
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
            url_safe: false,
            padding: true,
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
            url_safe: false,
            padding: true,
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
            url_safe: false,
            padding: true,
        };
        assert_eq!(convert(&request).output, "Hi\n\nInvalidBase64\nInvalidBase64");
    }

    #[test]
    fn accepts_non_canonical_trailing_bits() {
        assert!(is_base64_strict("SGl="));
        assert_eq!(base64_to_text("SGl=", Base64Encoding::Utf8), "Hi");
    }

    fn options(url_safe: bool, padding: bool) -> Base64Options {
        Base64Options { url_safe, padding }
    }

    /// RFC 4648 section 10 test vectors, with and without padding, in both alphabets.
    #[test]
    fn rfc4648_test_vectors() {
        for (text, padded) in [
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
        ] {
            let unpadded = padded.trim_end_matches('=');
            for url_safe in [false, true] {
                let utf8 = Base64Encoding::Utf8;
                assert_eq!(encode_text(text, utf8, options(url_safe, true)), padded);
                assert_eq!(encode_text(text, utf8, options(url_safe, false)), unpadded);
                assert_eq!(
                    decode_text(padded, utf8, options(url_safe, true)).as_deref(),
                    Some(text)
                );
                assert_eq!(
                    decode_text(unpadded, utf8, options(url_safe, false)).as_deref(),
                    Some(text)
                );
                let unpadded_accepted = url_safe || padded == unpadded;
                assert_eq!(
                    decode_text(unpadded, utf8, options(url_safe, true)).is_some(),
                    unpadded_accepted
                );
            }
        }
    }

    /// python3: `base64.urlsafe_b64encode("<<???>>".encode())` is `PDw_Pz8-Pg==`; `b64encode` gives `PDw/Pz8+Pg==`.
    #[test]
    fn url_safe_alphabet_matches_python() {
        let utf8 = Base64Encoding::Utf8;
        assert_eq!(encode_text("<<???>>", utf8, options(false, true)), "PDw/Pz8+Pg==");
        assert_eq!(encode_text("<<???>>", utf8, options(true, true)), "PDw_Pz8-Pg==");
        assert_eq!(encode_text("<<???>>", utf8, options(true, false)), "PDw_Pz8-Pg");
        assert_eq!(
            decode_text("PDw_Pz8-Pg", utf8, options(true, false)).as_deref(),
            Some("<<???>>")
        );
        assert_eq!(
            decode_text("PDw_Pz8-Pg==", utf8, options(true, true)).as_deref(),
            Some("<<???>>")
        );
        assert_eq!(decode_text("PDw/Pz8+Pg==", utf8, options(true, true)), None);
        assert_eq!(decode_text("PDw_Pz8-Pg==", utf8, options(false, false)), None);
        assert_eq!(decode_text("PDw_Pz8-P", utf8, options(true, false)), None);
        assert_eq!(decode_text("PDw_Pz8-Pg=", utf8, options(true, false)), None);
    }

    /// `printf 'Get-Date' | iconv -t UTF-16LE | base64` (the PowerShell -EncodedCommand form) and UTF-16BE likewise;
    /// the others from python3 `base64.b64encode(text.encode(codec))` with utf-32-le, cp1252 and latin-1.
    #[test]
    fn other_text_encodings_match_iconv_and_python() {
        let standard = Base64Options::STANDARD;
        for (text, encoding, expected) in [
            ("Get-Date", Base64Encoding::Utf16Le, "RwBlAHQALQBEAGEAdABlAA=="),
            ("Get-Date", Base64Encoding::Utf16Be, "AEcAZQB0AC0ARABhAHQAZQ=="),
            ("€uro", Base64Encoding::Utf32Le, "rCAAAHUAAAByAAAAbwAAAA=="),
            ("café €", Base64Encoding::Windows1252, "Y2Fm6SCA"),
            ("café", Base64Encoding::Latin1, "Y2Fm6Q=="),
        ] {
            assert_eq!(encode_text(text, encoding, standard), expected, "{encoding:?}");
            assert_eq!(
                decode_text(expected, encoding, standard).as_deref(),
                Some(text),
                "{encoding:?}"
            );
        }
        assert_eq!(
            decode_text("6QA_AD4A", Base64Encoding::Utf16Le, options(true, false)).as_deref(),
            Some("é?>")
        );
        assert_eq!(decode_text("QQ==", Base64Encoding::Utf16Le, standard), None);
    }

    #[test]
    fn invoke_accepts_the_new_options() {
        let response = invoke(
            "convert",
            serde_json::json!({"input": "Get-Date", "conversion": "encode", "encoding": "utf16Le", "multiline": false, "urlSafe": true, "padding": false}),
        )
        .unwrap();
        assert_eq!(response, serde_json::json!({"output": "RwBlAHQALQBEAGEAdABlAA"}));
    }
}
