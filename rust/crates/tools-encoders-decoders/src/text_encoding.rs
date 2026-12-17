use serde::{Deserialize, Serialize};

/// A character encoding that turns text into bytes. Characters an encoding cannot represent become `?`, like
/// .NET's encoders. UTF-16 and UTF-32 are written without a byte order mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "camelCase")]
pub enum TextEncoding {
    #[default]
    Utf8,
    Ascii,
    Utf16Le,
    Utf16Be,
    Utf32Le,
    Utf32Be,
    /// ISO-8859-1: each character U+0000 to U+00FF is one byte of the same value.
    Latin1,
    /// Windows-1252 as defined by the WHATWG Encoding Standard.
    Windows1252,
}

impl TextEncoding {
    pub fn encode(self, text: &str) -> Vec<u8> {
        match self {
            TextEncoding::Utf8 => text.as_bytes().to_vec(),
            TextEncoding::Ascii => text
                .chars()
                .map(|c| if c.is_ascii() { c as u8 } else { b'?' })
                .collect(),
            TextEncoding::Latin1 => text.chars().map(|c| u8::try_from(c).unwrap_or(b'?')).collect(),
            TextEncoding::Utf16Le => text.encode_utf16().flat_map(u16::to_le_bytes).collect(),
            TextEncoding::Utf16Be => text.encode_utf16().flat_map(u16::to_be_bytes).collect(),
            TextEncoding::Utf32Le => text.chars().flat_map(|c| (c as u32).to_le_bytes()).collect(),
            TextEncoding::Utf32Be => text.chars().flat_map(|c| (c as u32).to_be_bytes()).collect(),
            TextEncoding::Windows1252 => text.chars().map(windows_1252_byte).collect(),
        }
    }

    /// Decodes bytes that are entirely valid in this encoding, or returns `None`.
    pub fn decode(self, bytes: &[u8]) -> Option<String> {
        match self {
            TextEncoding::Utf8 => std::str::from_utf8(bytes).ok().map(str::to_owned),
            TextEncoding::Ascii => bytes.is_ascii().then(|| bytes.iter().map(|&b| b as char).collect()),
            TextEncoding::Latin1 => Some(bytes.iter().map(|&b| b as char).collect()),
            TextEncoding::Utf16Le => decode_utf16(bytes, u16::from_le_bytes),
            TextEncoding::Utf16Be => decode_utf16(bytes, u16::from_be_bytes),
            TextEncoding::Utf32Le => decode_utf32(bytes, u32::from_le_bytes),
            TextEncoding::Utf32Be => decode_utf32(bytes, u32::from_be_bytes),
            TextEncoding::Windows1252 => encoding_rs::WINDOWS_1252
                .decode_without_bom_handling_and_without_replacement(bytes)
                .map(|text| text.into_owned()),
        }
    }
}

fn windows_1252_byte(c: char) -> u8 {
    if c.is_ascii() {
        return c as u8;
    }
    let mut buffer = [0; 4];
    let (bytes, _, had_errors) = encoding_rs::WINDOWS_1252.encode(c.encode_utf8(&mut buffer));
    match bytes.as_ref() {
        [byte] if !had_errors => *byte,
        _ => b'?',
    }
}

fn decode_utf16(bytes: &[u8], unit: fn([u8; 2]) -> u16) -> Option<String> {
    let (pairs, []) = bytes.as_chunks::<2>() else {
        return None;
    };
    char::decode_utf16(pairs.iter().map(|&pair| unit(pair)))
        .collect::<Result<String, _>>()
        .ok()
}

fn decode_utf32(bytes: &[u8], unit: fn([u8; 4]) -> u32) -> Option<String> {
    let (quads, []) = bytes.as_chunks::<4>() else {
        return None;
    };
    quads.iter().map(|&quad| char::from_u32(unit(quad))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    /// Expected bytes from python3: `"Aé€😀".encode(codec).hex()` with codec utf-8, utf-16-le, utf-16-be,
    /// utf-32-le and utf-32-be.
    #[test]
    fn unicode_encodings_match_python_codecs() {
        let text = "Aé€😀";
        for (encoding, expected) in [
            (TextEncoding::Utf8, "41c3a9e282acf09f9880"),
            (TextEncoding::Utf16Le, "4100e900ac203dd800de"),
            (TextEncoding::Utf16Be, "004100e920acd83dde00"),
            (TextEncoding::Utf32Le, "41000000e9000000ac20000000f60100"),
            (TextEncoding::Utf32Be, "00000041000000e9000020ac0001f600"),
        ] {
            let bytes = encoding.encode(text);
            assert_eq!(hex(&bytes), expected, "{encoding:?}");
            assert_eq!(encoding.decode(&bytes).as_deref(), Some(text), "{encoding:?}");
        }
    }

    /// Expected bytes from python3: `"Aé€".encode(codec, errors="replace").hex()` with codec ascii, latin-1, cp1252.
    #[test]
    fn single_byte_encodings_match_python_codecs() {
        for (encoding, expected) in [
            (TextEncoding::Ascii, "413f3f"),
            (TextEncoding::Latin1, "41e93f"),
            (TextEncoding::Windows1252, "41e980"),
        ] {
            assert_eq!(hex(&encoding.encode("Aé€")), expected, "{encoding:?}");
        }
        assert_eq!(
            TextEncoding::Windows1252.decode(&[0x41, 0xe9, 0x80]).as_deref(),
            Some("Aé€")
        );
        assert_eq!(
            TextEncoding::Latin1.decode(&[0x41, 0xe9, 0x80]).as_deref(),
            Some("Aé\u{80}")
        );
    }

    #[test]
    fn invalid_bytes_do_not_decode() {
        assert_eq!(TextEncoding::Utf8.decode(&[0xc3]), None);
        assert_eq!(TextEncoding::Ascii.decode(&[0x80]), None);
        assert_eq!(TextEncoding::Utf16Le.decode(&[0x41]), None);
        assert_eq!(TextEncoding::Utf16Le.decode(&[0x3d, 0xd8]), None);
        assert_eq!(TextEncoding::Utf32Be.decode(&[0, 0x11, 0, 0]), None);
    }

    #[test]
    fn serde_names_match_the_page() {
        let names: Vec<String> = [
            TextEncoding::Utf8,
            TextEncoding::Ascii,
            TextEncoding::Utf16Le,
            TextEncoding::Utf16Be,
            TextEncoding::Utf32Le,
            TextEncoding::Utf32Be,
            TextEncoding::Latin1,
            TextEncoding::Windows1252,
        ]
        .iter()
        .map(|encoding| serde_json::to_value(encoding).unwrap().as_str().unwrap().to_owned())
        .collect();
        assert_eq!(
            names,
            [
                "utf8",
                "ascii",
                "utf16Le",
                "utf16Be",
                "utf32Le",
                "utf32Be",
                "latin1",
                "windows1252"
            ]
        );
    }
}
