use std::fmt::Write;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Serialize};

/// How bytes are written as hexadecimal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "camelCase")]
pub enum HexStyle {
    /// `48656c6c6f`
    Plain,
    /// `48 65 6c 6c 6f`
    #[default]
    Spaced,
    /// `0x48 0x65 0x6c 0x6c 0x6f`
    Prefixed,
    /// `\x48\x65\x6c\x6c\x6f`
    Escaped,
    /// A C array initializer laid out like `xxd -i`: twelve `0x48, ` bytes per line inside braces.
    CArray,
}

const SEPARATORS: &[char] = &[',', ';', ':', '-', '[', ']', '{', '}', '(', ')'];

fn tokens(input: &str) -> impl Iterator<Item = &str> {
    input
        .split(|c: char| c.is_whitespace() || SEPARATORS.contains(&c))
        .filter(|token| !token.is_empty())
}

/// The text between the outermost braces of a C array initializer such as `unsigned char a[] = { 0x48 };`.
fn array_body(input: &str) -> &str {
    match (input.find('{'), input.rfind('}')) {
        (Some(start), Some(end)) if start < end => &input[start + 1..end],
        _ => input,
    }
}

/// Parses hexadecimal bytes written plain (`48656c`), separated by spaces, commas, colons or dashes, with `0x` or
/// `\x` prefixes, or as a C array. A lone digit between separators is one byte.
pub fn parse_hex(input: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    for token in tokens(array_body(input)) {
        for piece in token.split("\\x").filter(|piece| !piece.is_empty()) {
            let digits = piece
                .strip_prefix("0x")
                .or_else(|| piece.strip_prefix("0X"))
                .unwrap_or(piece);
            if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
                return None;
            }
            if digits.len() == 1 {
                bytes.push(u8::from_str_radix(digits, 16).ok()?);
            } else if digits.len().is_multiple_of(2) {
                let (pairs, _) = digits.as_bytes().as_chunks::<2>();
                for pair in pairs {
                    bytes.push(u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok()?);
                }
            } else {
                return None;
            }
        }
    }
    Some(bytes)
}

/// Parses binary bytes: groups of up to eight bits between separators, or runs of bits whose length is a multiple
/// of eight. A `0b` prefix is allowed.
pub fn parse_binary(input: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    for token in tokens(array_body(input)) {
        let bits = token
            .strip_prefix("0b")
            .or_else(|| token.strip_prefix("0B"))
            .unwrap_or(token);
        if bits.is_empty() || !bits.bytes().all(|b| b == b'0' || b == b'1') {
            return None;
        }
        if bits.len() <= 8 {
            bytes.push(u8::from_str_radix(bits, 2).ok()?);
        } else if bits.len().is_multiple_of(8) {
            let (chunks, _) = bits.as_bytes().as_chunks::<8>();
            for chunk in chunks {
                bytes.push(u8::from_str_radix(std::str::from_utf8(chunk).ok()?, 2).ok()?);
            }
        } else {
            return None;
        }
    }
    Some(bytes)
}

/// Parses decimal byte values 0 to 255 between separators, as in `72 101` or `[72, 101]`.
pub fn parse_decimal(input: &str) -> Option<Vec<u8>> {
    tokens(array_body(input))
        .map(|token| token.parse::<u8>().ok())
        .collect()
}

/// Parses Base64 of either RFC 4648 alphabet, with or without padding, ignoring white space anywhere.
pub fn parse_base64(input: &str) -> Option<Vec<u8>> {
    let compact: String = input.chars().filter(|c| !c.is_whitespace()).collect();
    if compact.is_empty() {
        return Some(Vec::new());
    }
    let url_safe = compact.contains(['-', '_']);
    crate::base64_text::lenient_bytes(&compact, url_safe)
}

pub fn format_hex(bytes: &[u8], style: HexStyle, uppercase: bool) -> String {
    let digits = |b: &u8| {
        if uppercase {
            format!("{b:02X}")
        } else {
            format!("{b:02x}")
        }
    };
    match style {
        HexStyle::Plain => bytes.iter().map(digits).collect(),
        HexStyle::Spaced => bytes.iter().map(digits).collect::<Vec<_>>().join(" "),
        HexStyle::Prefixed => bytes
            .iter()
            .map(|b| format!("0x{}", digits(b)))
            .collect::<Vec<_>>()
            .join(" "),
        HexStyle::Escaped => bytes.iter().fold(String::new(), |mut text, b| {
            let _ = write!(text, "\\x{}", digits(b));
            text
        }),
        HexStyle::CArray => {
            let lines: Vec<String> = bytes
                .chunks(12)
                .map(|line| {
                    let items: Vec<String> = line.iter().map(|b| format!("0x{}", digits(b))).collect();
                    format!("  {}", items.join(", "))
                })
                .collect();
            format!("{{\n{}\n}}", lines.join(",\n"))
        }
    }
}

pub fn format_binary(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:08b}")).collect::<Vec<_>>().join(" ")
}

pub fn format_decimal(bytes: &[u8]) -> String {
    bytes.iter().map(u8::to_string).collect::<Vec<_>>().join(" ")
}

pub fn format_base64(bytes: &[u8]) -> String {
    STANDARD.encode(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HELLO: &[u8] = b"Hello, World! 123";

    /// Expected text from `printf 'Hello, World! 123' | xxd -i`.
    #[test]
    fn c_array_matches_xxd_include_output() {
        let xxd =
            "  0x48, 0x65, 0x6c, 0x6c, 0x6f, 0x2c, 0x20, 0x57, 0x6f, 0x72, 0x6c, 0x64,\n  0x21, 0x20, 0x31, 0x32, 0x33";
        assert_eq!(format_hex(HELLO, HexStyle::CArray, false), format!("{{\n{xxd}\n}}"));
        assert_eq!(parse_hex(xxd).unwrap(), HELLO);
        assert_eq!(
            parse_hex(&format!("unsigned char data[] = {{\n{xxd}\n}};")).unwrap(),
            HELLO
        );
    }

    /// Expected text from `printf 'Hi€' | xxd -p` (UTF-8) and python3 `"Hi€".encode().hex(" ").upper()`.
    #[test]
    fn hex_styles_match_xxd_and_python() {
        let bytes = "Hi€".as_bytes();
        assert_eq!(format_hex(bytes, HexStyle::Plain, false), "4869e282ac");
        assert_eq!(format_hex(bytes, HexStyle::Spaced, true), "48 69 E2 82 AC");
        assert_eq!(format_hex(bytes, HexStyle::Prefixed, false), "0x48 0x69 0xe2 0x82 0xac");
        assert_eq!(format_hex(bytes, HexStyle::Escaped, false), "\\x48\\x69\\xe2\\x82\\xac");
        for text in [
            "4869e282ac",
            "48 69 E2 82 AC",
            "0x48 0x69 0xe2 0x82 0xac",
            "0x48,0x69,0xE2,0x82,0xAC",
            "\\x48\\x69\\xe2\\x82\\xac",
            "48:69:e2:82:ac",
            "0x4869E282AC",
        ] {
            assert_eq!(parse_hex(text).as_deref(), Some(bytes), "{text}");
        }
        assert_eq!(parse_hex("0xa 0xb"), Some(vec![0x0a, 0x0b]));
        assert_eq!(parse_hex("486"), None);
        assert_eq!(parse_hex("zz"), None);
        assert_eq!(parse_hex(""), Some(Vec::new()));
    }

    /// Expected text from `printf 'Hi€' | xxd -b` and python3 `list("Hi€".encode())`.
    #[test]
    fn binary_and_decimal_match_xxd_and_python() {
        let bytes = "Hi€".as_bytes();
        assert_eq!(format_binary(bytes), "01001000 01101001 11100010 10000010 10101100");
        assert_eq!(format_decimal(bytes), "72 105 226 130 172");
        assert_eq!(
            parse_binary("01001000 01101001 11100010 10000010 10101100").as_deref(),
            Some(bytes)
        );
        assert_eq!(parse_binary("0100100001101001").as_deref(), Some(&bytes[..2]));
        assert_eq!(parse_binary("0b1, 101"), Some(vec![1, 5]));
        assert_eq!(parse_binary("010010000"), None);
        assert_eq!(parse_binary("012"), None);
        assert_eq!(parse_decimal("[72, 105, 226, 130, 172]").as_deref(), Some(bytes));
        assert_eq!(parse_decimal("256"), None);
    }

    /// python3: `base64.b64encode("Hi€".encode())` is `SGnigqw=`; `base64.urlsafe_b64encode(bytes([0xfb, 0xff]))`
    /// is `-_8=`.
    #[test]
    fn base64_accepts_both_alphabets() {
        assert_eq!(format_base64("Hi€".as_bytes()), "SGnigqw=");
        assert_eq!(parse_base64("SGni gqw").as_deref(), Some("Hi€".as_bytes()));
        assert_eq!(parse_base64("-_8="), Some(vec![0xfb, 0xff]));
        assert_eq!(parse_base64("+/8"), Some(vec![0xfb, 0xff]));
        assert_eq!(parse_base64("S"), None);
    }
}
