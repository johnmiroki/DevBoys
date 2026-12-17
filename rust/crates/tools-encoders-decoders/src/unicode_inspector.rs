use std::fmt::Write;
use std::path::PathBuf;

use devtoys_api::{Icon, ToolEntry, ToolInfo, ToolResult, call, cli, unknown_operation};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use unicode_general_category::{GeneralCategory, get_general_category};

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "UnicodeInspector",
        group: crate::GROUP.id,
        icon: Icon::fluent('\u{ED64}'),
        strings: "UnicodeInspector",
        accepted_data_types: &[],
    },
    invoke,
};

/// Most code points listed by `inspect`; the page shows a table without virtualization.
pub const MAX_INSPECTED: usize = 2000;

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "inspect" => call(payload, |r: InspectRequest| Ok(inspect(&r.input))),
        "escape" => call(payload, |r: EscapeRequest| {
            Ok(TextResponse {
                output: escape(&r.input, r.style, r.escape_ascii),
            })
        }),
        "unescape" => call(payload, |r: UnescapeRequest| {
            Ok(TextResponse {
                output: unescape(&r.input, r.style),
            })
        }),
        _ => unknown_operation(op),
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InspectRequest {
    pub input: String,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct InspectResponse {
    pub characters: Vec<CharacterInfo>,
    /// Number of code points in the input; only the first `MAX_INSPECTED` are listed.
    pub total: usize,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CharacterInfo {
    pub code_point: String,
    pub character: String,
    /// The Unicode name, `<control>` for control characters (as in UnicodeData.txt), or empty when there is none.
    pub name: String,
    pub category: &'static str,
    pub category_name: &'static str,
    pub utf8: String,
    pub utf16: String,
    pub html: String,
    pub css: String,
    pub javascript: String,
    pub python: String,
    pub rust: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "camelCase")]
pub enum EscapeStyle {
    /// `é`, with surrogate pairs above U+FFFF: JavaScript, JSON, Java, C#.
    #[default]
    Utf16,
    /// `\u{E9}`: JavaScript (ES2015), Rust, Swift-style code point escapes.
    CodePoint,
    /// `\xe9`, `€`, `\U0001f600`: Python string literals.
    Python,
    /// `\xC3\xA9`: each UTF-8 byte, as in C strings and shell printf.
    Utf8Bytes,
    /// `&#xE9;`
    HtmlHex,
    /// `&#233;`
    HtmlDecimal,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EscapeRequest {
    pub input: String,
    pub style: EscapeStyle,
    /// Escapes every character, not only those outside printable ASCII.
    #[serde(default)]
    pub escape_ascii: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnescapeRequest {
    pub input: String,
    /// Decodes only the escapes of this style, the inverse of `escape`; every style when absent.
    #[serde(default)]
    pub style: Option<EscapeStyle>,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TextResponse {
    pub output: String,
}

pub fn inspect(input: &str) -> InspectResponse {
    InspectResponse {
        characters: input.chars().take(MAX_INSPECTED).map(character_info).collect(),
        total: input.chars().count(),
    }
}

pub fn character_info(c: char) -> CharacterInfo {
    let category = get_general_category(c);
    let (abbreviation, category_name) = category_names(category);
    let name = match unicode_names2::name(c) {
        Some(name) => name.to_string(),
        None if category == GeneralCategory::Control => "<control>".to_owned(),
        None => String::new(),
    };
    let mut utf8 = [0; 4];
    let mut utf16 = [0; 2];
    CharacterInfo {
        code_point: format!("U+{:04X}", c as u32),
        character: c.to_string(),
        name,
        category: abbreviation,
        category_name,
        utf8: hex_units(c.encode_utf8(&mut utf8).as_bytes().iter().map(|&b| u32::from(b)), 2),
        utf16: hex_units(c.encode_utf16(&mut utf16).iter().map(|&u| u32::from(u)), 4),
        html: escape_char(c, EscapeStyle::HtmlHex),
        css: format!("\\{:06X}", c as u32),
        javascript: escape_char(c, EscapeStyle::Utf16),
        python: escape_char(c, EscapeStyle::Python),
        rust: c.escape_unicode().to_string(),
    }
}

fn hex_units(units: impl Iterator<Item = u32>, width: usize) -> String {
    units
        .map(|unit| format!("{unit:0width$X}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn escape_char(c: char, style: EscapeStyle) -> String {
    let code = c as u32;
    match style {
        EscapeStyle::Utf16 => c
            .encode_utf16(&mut [0; 2])
            .iter()
            .fold(String::new(), |mut text, unit| {
                let _ = write!(text, "\\u{unit:04X}");
                text
            }),
        EscapeStyle::CodePoint => format!("\\u{{{code:X}}}"),
        EscapeStyle::Python if code < 0x100 => format!("\\x{code:02x}"),
        EscapeStyle::Python if code < 0x10000 => format!("\\u{code:04x}"),
        EscapeStyle::Python => format!("\\U{code:08x}"),
        EscapeStyle::Utf8Bytes => c
            .encode_utf8(&mut [0; 4])
            .bytes()
            .fold(String::new(), |mut text, byte| {
                let _ = write!(text, "\\x{byte:02X}");
                text
            }),
        EscapeStyle::HtmlHex => format!("&#x{code:X};"),
        EscapeStyle::HtmlDecimal => format!("&#{code};"),
    }
}

/// Escapes text. Unless `escape_ascii` is set, printable ASCII, tab and line breaks stay as they are, except the
/// backslash (or `&` for HTML) which is escaped so that `unescape` gives the text back.
pub fn escape(input: &str, style: EscapeStyle, escape_ascii: bool) -> String {
    let html = matches!(style, EscapeStyle::HtmlHex | EscapeStyle::HtmlDecimal);
    let mut output = String::with_capacity(input.len());
    for c in input.chars() {
        let plain = (c == ' ' || c.is_ascii_graphic() || matches!(c, '\t' | '\n' | '\r')) && !escape_ascii;
        match c {
            '\\' if plain && !html => output.push_str("\\\\"),
            '&' if plain && html => output.push_str("&amp;"),
            _ if plain => output.push(c),
            _ => output.push_str(&escape_char(c, style)),
        }
    }
    output
}

/// Decodes `\uXXXX` (joining surrogate pairs), `\u{X}`, `\UXXXXXXXX`, `\xHH`, `\\`, `\n`, `\r`, `\t`, `\"`, `\'`,
/// `\/`, numeric HTML character references and the entities `&amp; &lt; &gt; &quot; &apos;`; anything else is kept as
/// written. With a style, only that style's kind of escape is decoded (backslash escapes or HTML references), so the
/// result is the inverse of `escape`. A run of `\xHH` is UTF-8 for the UTF-8 bytes style and when no style is given
/// (falling back to one character per byte when the run is not UTF-8), and one character per `\xHH` otherwise, as in
/// Python and JavaScript.
pub fn unescape(input: &str, style: Option<EscapeStyle>) -> String {
    let html = matches!(style, Some(EscapeStyle::HtmlHex | EscapeStyle::HtmlDecimal));
    let utf8_runs = matches!(style, None | Some(EscapeStyle::Utf8Bytes));
    let chars: Vec<char> = input.chars().collect();
    let mut output = String::with_capacity(input.len());
    let mut i = 0;
    while i < chars.len() {
        let decoded = match chars[i] {
            '\\' if !html => unescape_backslash(&chars, i, utf8_runs),
            '&' if style.is_none() || html => unescape_reference(&chars, i),
            _ => None,
        };
        match decoded {
            Some((text, next)) => {
                output.push_str(&text);
                i = next;
            }
            None => {
                output.push(chars[i]);
                i += 1;
            }
        }
    }
    output
}

fn hex_at(chars: &[char], start: usize, length: usize) -> Option<u32> {
    let digits: String = chars.get(start..start + length)?.iter().collect();
    if !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(&digits, 16).ok()
}

fn unescape_backslash(chars: &[char], start: usize, utf8_runs: bool) -> Option<(String, usize)> {
    let simple = |c: char| Some((c.to_string(), start + 2));
    match *chars.get(start + 1)? {
        'u' if chars.get(start + 2) == Some(&'{') => {
            let close = (start + 3..chars.len().min(start + 10)).find(|&j| chars[j] == '}')?;
            let code = hex_at(chars, start + 3, close - start - 3)?;
            Some((char::from_u32(code)?.to_string(), close + 1))
        }
        'u' => {
            let unit = hex_at(chars, start + 2, 4)?;
            if let Some(c) = char::from_u32(unit) {
                return Some((c.to_string(), start + 6));
            }
            let low = (chars.get(start + 6..start + 8) == Some(&['\\', 'u']))
                .then(|| hex_at(chars, start + 8, 4))
                .flatten()?;
            let c = char::decode_utf16([unit as u16, low as u16]).next()?.ok()?;
            Some((c.to_string(), start + 12))
        }
        'U' => Some((char::from_u32(hex_at(chars, start + 2, 8)?)?.to_string(), start + 10)),
        'x' if !utf8_runs => Some((char::from(hex_at(chars, start + 2, 2)? as u8).to_string(), start + 4)),
        'x' => {
            let mut bytes = Vec::new();
            let mut next = start;
            while chars.get(next) == Some(&'\\') && chars.get(next + 1) == Some(&'x') {
                let Some(byte) = hex_at(chars, next + 2, 2) else {
                    break;
                };
                bytes.push(byte as u8);
                next += 4;
            }
            if bytes.is_empty() {
                return None;
            }
            let text = match String::from_utf8(bytes) {
                Ok(text) => text,
                Err(error) => error.into_bytes().into_iter().map(char::from).collect(),
            };
            Some((text, next))
        }
        '\\' => simple('\\'),
        'n' => simple('\n'),
        'r' => simple('\r'),
        't' => simple('\t'),
        '"' => simple('"'),
        '\'' => simple('\''),
        '/' => simple('/'),
        _ => None,
    }
}

fn unescape_reference(chars: &[char], start: usize) -> Option<(String, usize)> {
    let end = (start + 1..chars.len().min(start + 12)).find(|&j| chars[j] == ';')?;
    let body: String = chars[start + 1..end].iter().collect();
    let c = if let Some(hex) = body.strip_prefix("#x").or_else(|| body.strip_prefix("#X")) {
        char::from_u32(u32::from_str_radix(hex, 16).ok()?)?
    } else if let Some(decimal) = body.strip_prefix('#') {
        char::from_u32(decimal.parse().ok()?)?
    } else {
        match body.as_str() {
            "amp" => '&',
            "lt" => '<',
            "gt" => '>',
            "quot" => '"',
            "apos" => '\'',
            _ => return None,
        }
    };
    Some((c.to_string(), end + 1))
}

fn category_names(category: GeneralCategory) -> (&'static str, &'static str) {
    use GeneralCategory::*;
    match category {
        UppercaseLetter => ("Lu", "Uppercase Letter"),
        LowercaseLetter => ("Ll", "Lowercase Letter"),
        TitlecaseLetter => ("Lt", "Titlecase Letter"),
        ModifierLetter => ("Lm", "Modifier Letter"),
        OtherLetter => ("Lo", "Other Letter"),
        NonspacingMark => ("Mn", "Nonspacing Mark"),
        SpacingMark => ("Mc", "Spacing Mark"),
        EnclosingMark => ("Me", "Enclosing Mark"),
        DecimalNumber => ("Nd", "Decimal Number"),
        LetterNumber => ("Nl", "Letter Number"),
        OtherNumber => ("No", "Other Number"),
        ConnectorPunctuation => ("Pc", "Connector Punctuation"),
        DashPunctuation => ("Pd", "Dash Punctuation"),
        OpenPunctuation => ("Ps", "Open Punctuation"),
        ClosePunctuation => ("Pe", "Close Punctuation"),
        InitialPunctuation => ("Pi", "Initial Punctuation"),
        FinalPunctuation => ("Pf", "Final Punctuation"),
        OtherPunctuation => ("Po", "Other Punctuation"),
        MathSymbol => ("Sm", "Math Symbol"),
        CurrencySymbol => ("Sc", "Currency Symbol"),
        ModifierSymbol => ("Sk", "Modifier Symbol"),
        OtherSymbol => ("So", "Other Symbol"),
        SpaceSeparator => ("Zs", "Space Separator"),
        LineSeparator => ("Zl", "Line Separator"),
        ParagraphSeparator => ("Zp", "Paragraph Separator"),
        Control => ("Cc", "Control"),
        Format => ("Cf", "Format"),
        Surrogate => ("Cs", "Surrogate"),
        PrivateUse => ("Co", "Private Use"),
        _ => ("Cn", "Unassigned"),
    }
}

/// What the `unicode` command does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, clap::ValueEnum)]
pub enum UnicodeAction {
    /// List each code point with its name, category, UTF-8/UTF-16 bytes and escapes, as JSON.
    #[default]
    Inspect,
    /// Replace characters with escape sequences.
    Escape,
    /// Decode escape sequences and HTML character references back to text.
    Unescape,
}

/// Inspect Unicode code points (name, category, UTF-8/UTF-16 bytes, escapes), or escape and unescape text.
#[derive(Debug, clap::Args)]
pub struct Args {
    /// The text to process, or a path to a file containing it ('-' reads stdin).
    #[arg(short, long)]
    input: String,
    /// File to write the result to. Prints to stdout when omitted.
    #[arg(short = 'o', long = "outputFile")]
    output_file: Option<PathBuf>,
    /// Inspect code points, escape text or unescape text.
    #[arg(short, long, value_enum, default_value_t)]
    action: UnicodeAction,
    /// Escape sequence style written by the escape action; the unescape action decodes only this style when given.
    #[arg(short, long, value_enum)]
    style: Option<EscapeStyle>,
    /// With the escape action, escape printable ASCII characters too.
    #[arg(long = "escapeAscii")]
    escape_ascii: bool,
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    let input = cli::read_input_text(&args.input)?;
    let output = match args.action {
        UnicodeAction::Inspect => serde_json::to_string(&inspect(&input))?,
        UnicodeAction::Escape => escape(&input, args.style.unwrap_or_default(), args.escape_ascii),
        UnicodeAction::Unescape => unescape(&input, args.style),
    };
    cli::write_output_text(&output, args.output_file.as_deref())?;
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Expected values from python3 (Unicode 15.1): `unicodedata.name(c)`, `unicodedata.category(c)`,
    /// `c.encode("utf-8").hex(" ").upper()`, `c.encode("utf-16-be").hex()` in groups of four, `ascii(c)` for the
    /// Python escape and `json.dumps(c)` (hex uppercased) for the JavaScript escape. For ASCII characters, which
    /// those leave as they are, the escapes are the `\xhh` and `\uXXXX` forms both languages accept.
    #[test]
    fn character_details_match_python_unicodedata() {
        for (c, name, category, utf8, utf16, python, javascript) in [
            ('A', "LATIN CAPITAL LETTER A", "Lu", "41", "0041", "\\x41", "\\u0041"),
            (
                'é',
                "LATIN SMALL LETTER E WITH ACUTE",
                "Ll",
                "C3 A9",
                "00E9",
                "\\xe9",
                "\\u00E9",
            ),
            ('€', "EURO SIGN", "Sc", "E2 82 AC", "20AC", "\\u20ac", "\\u20AC"),
            (
                '中',
                "CJK UNIFIED IDEOGRAPH-4E2D",
                "Lo",
                "E4 B8 AD",
                "4E2D",
                "\\u4e2d",
                "\\u4E2D",
            ),
            (
                '가',
                "HANGUL SYLLABLE GA",
                "Lo",
                "EA B0 80",
                "AC00",
                "\\uac00",
                "\\uAC00",
            ),
            (
                '\u{301}',
                "COMBINING ACUTE ACCENT",
                "Mn",
                "CC 81",
                "0301",
                "\\u0301",
                "\\u0301",
            ),
            (
                '😀',
                "GRINNING FACE",
                "So",
                "F0 9F 98 80",
                "D83D DE00",
                "\\U0001f600",
                "\\uD83D\\uDE00",
            ),
            (
                '\u{200B}',
                "ZERO WIDTH SPACE",
                "Cf",
                "E2 80 8B",
                "200B",
                "\\u200b",
                "\\u200B",
            ),
            ('\n', "<control>", "Cc", "0A", "000A", "\\x0a", "\\u000A"),
        ] {
            let info = character_info(c);
            assert_eq!(info.name, name, "{c:?}");
            assert_eq!(info.category, category, "{c:?}");
            assert_eq!(info.utf8, utf8, "{c:?}");
            assert_eq!(info.utf16, utf16, "{c:?}");
            assert_eq!(info.python, python, "{c:?}");
            assert_eq!(info.javascript, javascript, "{c:?}");
        }
    }

    /// Rust escapes from `'😀'.escape_unicode()`; HTML from python3 `html.unescape("&#x1F600;")` round trip.
    #[test]
    fn character_lists_every_escape() {
        let info = character_info('😀');
        assert_eq!(info.code_point, "U+1F600");
        assert_eq!(info.category_name, "Other Symbol");
        assert_eq!(info.html, "&#x1F600;");
        assert_eq!(info.css, "\\01F600");
        assert_eq!(info.rust, "\\u{1f600}");
    }

    #[test]
    fn inspect_caps_the_list() {
        let text = "a".repeat(MAX_INSPECTED + 5);
        let response = inspect(&text);
        assert_eq!(response.characters.len(), MAX_INSPECTED);
        assert_eq!(response.total, MAX_INSPECTED + 5);
    }

    /// Expected escapes: python3 `json.dumps("café €😀")` (hex uppercased) for UTF-16,
    /// `"café €😀".encode("unicode_escape")` for Python, `"café €😀".encode("ascii", "xmlcharrefreplace")` for
    /// decimal HTML, and `printf 'caf\xc3\xa9'` reading back the UTF-8 bytes.
    #[test]
    fn escape_styles_match_python() {
        let text = "café €😀";
        for (style, expected) in [
            (EscapeStyle::Utf16, "caf\\u00E9 \\u20AC\\uD83D\\uDE00"),
            (EscapeStyle::CodePoint, "caf\\u{E9} \\u{20AC}\\u{1F600}"),
            (EscapeStyle::Python, "caf\\xe9 \\u20ac\\U0001f600"),
            (
                EscapeStyle::Utf8Bytes,
                "caf\\xC3\\xA9 \\xE2\\x82\\xAC\\xF0\\x9F\\x98\\x80",
            ),
            (EscapeStyle::HtmlHex, "caf&#xE9; &#x20AC;&#x1F600;"),
            (EscapeStyle::HtmlDecimal, "caf&#233; &#8364;&#128512;"),
        ] {
            assert_eq!(escape(text, style, false), expected, "{style:?}");
            assert_eq!(unescape(expected, None), text, "{style:?}");
            assert_eq!(unescape(expected, Some(style)), text, "{style:?}");
        }
        assert_eq!(escape("A\\", EscapeStyle::Utf16, true), "\\u0041\\u005C");
        assert_eq!(escape("a\\b&c", EscapeStyle::Python, false), "a\\\\b&c");
        assert_eq!(escape("a\\b&c", EscapeStyle::HtmlHex, false), "a\\b&amp;c");
        assert_eq!(unescape("a\\\\b&amp;c", None), "a\\b&c");
    }

    /// python3 `json.loads('"\\ud83d\\ude00 \\u00e9"')`, `html.unescape("&#x41;&#66;&lt;&amp;")`, and
    /// `codecs.decode("\\xff", "unicode_escape")` for a byte that is not UTF-8.
    #[test]
    fn unescape_matches_json_and_html_decoders() {
        assert_eq!(unescape("\\ud83d\\ude00 \\u00e9", None), "😀 é");
        assert_eq!(unescape("&#x41;&#66;&lt;&amp;", None), "AB<&");
        assert_eq!(unescape("\\xff", None), "ÿ");
        assert_eq!(unescape("line\\nnext\\t\\\"q\\\"", None), "line\nnext\t\"q\"");
        assert_eq!(
            unescape("\\ud83d alone \\uZZZZ \\u{110000} \\q &nbsp; &#xZZ;", None),
            "\\ud83d alone \\uZZZZ \\u{110000} \\q &nbsp; &#xZZ;"
        );
    }

    /// Each style's unescape inverts its escape. Python's own round trip agrees for the `\xc3\xa9` case:
    /// `"Ã©".encode("unicode_escape").decode("unicode_escape") == "Ã©"`.
    #[test]
    fn unescape_with_a_style_inverts_escape() {
        let text = "C:\\new &lt; Ã© \\u00e9 😀\n";
        for style in [
            EscapeStyle::Utf16,
            EscapeStyle::CodePoint,
            EscapeStyle::Python,
            EscapeStyle::Utf8Bytes,
            EscapeStyle::HtmlHex,
            EscapeStyle::HtmlDecimal,
        ] {
            for escape_ascii in [false, true] {
                assert_eq!(
                    unescape(&escape(text, style, escape_ascii), Some(style)),
                    text,
                    "{style:?}"
                );
            }
        }
        assert_eq!(escape("Ã©", EscapeStyle::Python, false), "\\xc3\\xa9");
        assert_eq!(unescape("\\xc3\\xa9", Some(EscapeStyle::Python)), "Ã©");
        assert_eq!(unescape("\\xc3\\xa9", Some(EscapeStyle::Utf8Bytes)), "é");
        assert_eq!(unescape("&lt;\\n", Some(EscapeStyle::Utf16)), "&lt;\n");
        assert_eq!(unescape("&lt;\\n", Some(EscapeStyle::HtmlHex)), "<\\n");
    }

    #[test]
    fn invoke_round_trips_json() {
        let response = invoke("escape", serde_json::json!({"input": "é", "style": "htmlDecimal"})).unwrap();
        assert_eq!(response, serde_json::json!({"output": "&#233;"}));
        let response = invoke(
            "unescape",
            serde_json::json!({"input": "\\u{E9}", "style": "codePoint"}),
        )
        .unwrap();
        assert_eq!(response, serde_json::json!({"output": "é"}));
        let response = invoke("inspect", serde_json::json!({"input": "é"})).unwrap();
        assert_eq!(response["characters"][0]["name"], "LATIN SMALL LETTER E WITH ACUTE");
        assert_eq!(response["characters"][0]["categoryName"], "Lowercase Letter");
        assert_eq!(response["total"], 1);
    }
}
