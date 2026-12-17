use devtoys_api::{Icon, ToolEntry, ToolInfo, ToolResult, call, data_types, unknown_operation};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::message::Message;

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "NumberBaseConverter",
        group: crate::GROUP.id,
        icon: Icon::tools('\u{0118}'),
        strings: "NumberBaseConverter",
        accepted_data_types: &[data_types::NUMBER_BASE],
    },
    invoke,
};

const GROUP_SEPARATOR: char = ',';

const ENGLISH: &[(&str, &str)] = &[
    ("Binary", "Binary"),
    ("Decimal", "Decimal"),
    ("Hexadecimal", "Hexadecimal"),
    ("Octal", "Octal"),
    ("ValueInvalid", "The current {0} value isn't valid"),
    (
        "ValueOverflow",
        "The current {0} value cannot be converted as it exceeds the maximum value ({1})",
    ),
];

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "convertBasic" => call(payload, |r: BasicRequest| Ok(convert_basic(&r))),
        "convertAdvanced" => call(payload, |r: AdvancedRequest| Ok(convert_advanced(&r))),
        "detect" => call(payload, |r: DetectRequest| {
            Ok(DetectResponse {
                base: detect_number_base(&r.input),
            })
        }),
        _ => unknown_operation(op),
    }
}

/// The four bases of the basic mode, which read and write a signed 64-bit number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "camelCase")]
pub enum BasicBase {
    Hexadecimal,
    Decimal,
    Octal,
    Binary,
}

impl BasicBase {
    fn radix(self) -> u32 {
        match self {
            BasicBase::Hexadecimal => 16,
            BasicBase::Decimal => 10,
            BasicBase::Octal => 8,
            BasicBase::Binary => 2,
        }
    }

    fn display_name(self) -> &'static str {
        match self {
            BasicBase::Hexadecimal => "Hexadecimal",
            BasicBase::Decimal => "Decimal",
            BasicBase::Octal => "Octal",
            BasicBase::Binary => "Binary",
        }
    }

    fn max_value(self) -> i64 {
        i64::MAX / i64::from(self.radix())
    }

    /// Same as .NET `Convert.ToInt64(text, radix)`: bases other than 10 read the 64-bit pattern,
    /// so `FFFFFFFFFFFFFFF6` is -10.
    fn parse(self, text: &str) -> Result<i64, ParseError> {
        let radix = self.radix();
        let mut rest = text;
        let mut negative = false;
        if let Some(stripped) = rest.strip_prefix('-') {
            if radix != 10 {
                return Err(ParseError::Invalid);
            }
            negative = true;
            rest = stripped;
        } else if let Some(stripped) = rest.strip_prefix('+') {
            rest = stripped;
        }
        if radix == 16 {
            rest = rest
                .strip_prefix("0x")
                .or_else(|| rest.strip_prefix("0X"))
                .unwrap_or(rest);
        }
        if rest.is_empty() {
            return Err(ParseError::Invalid);
        }
        let mut value: u64 = 0;
        for c in rest.chars() {
            let digit = c.to_digit(radix).ok_or(ParseError::Invalid)?;
            value = value
                .checked_mul(u64::from(radix))
                .and_then(|v| v.checked_add(u64::from(digit)))
                .ok_or(ParseError::Overflow)?;
        }
        if radix != 10 {
            return Ok(value as i64);
        }
        match (negative, i64::try_from(value)) {
            (false, Ok(v)) => Ok(v),
            (true, Ok(v)) => Ok(-v),
            (true, Err(_)) if value == i64::MIN.unsigned_abs() => Ok(i64::MIN),
            _ => Err(ParseError::Overflow),
        }
    }

    fn to_formatted_string(self, number: i64, format: bool) -> String {
        let bits = number as u64;
        match self {
            BasicBase::Decimal if format => format_thousands(number),
            BasicBase::Decimal => number.to_string(),
            BasicBase::Hexadecimal if format => group_from_right(&format!("{bits:X}"), 4),
            BasicBase::Hexadecimal => format!("{bits:X}"),
            BasicBase::Octal if format => group_from_right(&format!("{bits:o}"), 3),
            BasicBase::Octal => format!("{bits:o}"),
            BasicBase::Binary => {
                let digits = format!("{bits:b}");
                let padded = format!("{}{digits}", "0".repeat((4 - digits.len() % 4) % 4));
                if format { group_from_right(&padded, 4) } else { padded }
            }
        }
    }
}

/// The dictionaries of the advanced mode, which read and write an unsigned 64-bit number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Dictionary {
    #[serde(rename = "rfc4648Base16")]
    Rfc4648Base16,
    #[serde(rename = "rfc4648Base32")]
    Rfc4648Base32,
    #[serde(rename = "rfc4648Base32ExtendedHex")]
    Rfc4648Base32ExtendedHex,
    #[serde(rename = "rfc4648Base64")]
    Rfc4648Base64,
    #[serde(rename = "rfc4648Base64UrlEncode")]
    Rfc4648Base64UrlEncode,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ParseError {
    Invalid,
    Overflow,
}

/// A number base defined by its digits, like `UnsignedLongNumberBaseDefinition` in the original.
#[derive(Debug, Clone)]
pub struct UnsignedBase {
    display_name: &'static str,
    digits: Vec<char>,
    case_sensitive: bool,
}

impl UnsignedBase {
    pub fn new(display_name: &'static str, digits: &str, case_sensitive: bool) -> Self {
        UnsignedBase {
            display_name,
            digits: digits.chars().collect(),
            case_sensitive,
        }
    }

    pub fn custom(digits: &str) -> Self {
        UnsignedBase::new("CustomFormat", digits, true)
    }

    pub fn well_known(dictionary: Dictionary) -> Option<Self> {
        let (name, digits, case_sensitive) = match dictionary {
            Dictionary::Rfc4648Base16 => ("RFC4648Base16", "0123456789ABCDEF", false),
            Dictionary::Rfc4648Base32 => ("RFC4648Base32", "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567", true),
            Dictionary::Rfc4648Base32ExtendedHex => {
                ("RFC4648Base32ExtendedHex", "0123456789ABCDEFGHIJKLMNOPQRSTUV", true)
            }
            Dictionary::Rfc4648Base64 => (
                "RFC4648Base64",
                "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/",
                true,
            ),
            Dictionary::Rfc4648Base64UrlEncode => (
                "RFC4648Base64UrlEncode",
                "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_",
                true,
            ),
            Dictionary::Custom => return None,
        };
        Some(UnsignedBase::new(name, digits, case_sensitive))
    }

    fn radix(&self) -> u64 {
        self.digits.len() as u64
    }

    fn max_value(&self) -> u64 {
        u64::MAX / self.radix()
    }

    fn digit_value(&self, c: char) -> Option<u64> {
        let normalize = |c: char| {
            if self.case_sensitive {
                c
            } else {
                c.to_lowercase().next().unwrap_or(c)
            }
        };
        let c = normalize(c);
        self.digits.iter().position(|&d| normalize(d) == c).map(|i| i as u64)
    }

    /// Ported literally, including the original's overflow checks on wrapping arithmetic.
    fn parse(&self, text: &str) -> Result<u64, ParseError> {
        let mut value: u64 = 0;
        for c in text.chars() {
            let digit = self.digit_value(c).ok_or(ParseError::Invalid)?;
            if value > self.max_value() {
                return Err(ParseError::Overflow);
            }
            let next = value.wrapping_mul(self.radix()).wrapping_add(digit);
            if next < value {
                return Err(ParseError::Overflow);
            }
            value = next;
        }
        Ok(value)
    }

    fn to_formatted_string(&self, mut number: u64, format: bool) -> String {
        if number == 0 {
            return self.digits[0].to_string();
        }
        let mut digits = Vec::new();
        while number > 0 {
            digits.push(self.digits[(number % self.radix()) as usize]);
            number /= self.radix();
        }
        let text: String = digits.into_iter().rev().collect();
        if format { group_from_right(&text, 4) } else { text }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BasicRequest {
    pub input: String,
    pub input_base: BasicBase,
    pub format: bool,
}

/// The four fields of the basic mode. On success every field, the edited one included, holds the
/// (re)formatted number. On failure the edited field keeps the input and the others are empty.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BasicResponse {
    pub hexadecimal: String,
    pub decimal: String,
    pub octal: String,
    pub binary: String,
    pub error: Option<Message>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdvancedRequest {
    pub input: String,
    pub input_dictionary: Dictionary,
    #[serde(default)]
    pub input_custom_dictionary: String,
    pub output_dictionary: Dictionary,
    #[serde(default)]
    pub output_custom_dictionary: String,
    pub format: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdvancedResponse {
    pub output: String,
    pub error: Option<Message>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectRequest {
    pub input: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectResponse {
    pub base: Option<BasicBase>,
}

pub fn convert_basic(request: &BasicRequest) -> BasicResponse {
    let all = |values: [String; 4], error| {
        let [hexadecimal, decimal, octal, binary] = values;
        BasicResponse {
            hexadecimal,
            decimal,
            octal,
            binary,
            error,
        }
    };
    let bases = [
        BasicBase::Hexadecimal,
        BasicBase::Decimal,
        BasicBase::Octal,
        BasicBase::Binary,
    ];
    match try_convert_signed(&request.input, request.input_base, &bases, request.format) {
        Ok(values) => all(values, None),
        Err(error) => {
            let values = bases.map(|base| {
                if base == request.input_base {
                    request.input.clone()
                } else {
                    String::new()
                }
            });
            all(values, Some(error))
        }
    }
}

pub fn convert_advanced(request: &AdvancedRequest) -> AdvancedResponse {
    let resolve = |dictionary, custom: &str| match UnsignedBase::well_known(dictionary) {
        Some(base) => Ok(base),
        None if custom.chars().count() < 2 => Err(Message::key("CustomDictionaryTooSmall")),
        None => Ok(UnsignedBase::custom(custom)),
    };
    let result = resolve(request.input_dictionary, &request.input_custom_dictionary).and_then(|input_base| {
        let output_base = resolve(request.output_dictionary, &request.output_custom_dictionary)?;
        try_convert_unsigned(&request.input, &input_base, &output_base, request.format)
    });
    match result {
        Ok(output) => AdvancedResponse { output, error: None },
        Err(error) => AdvancedResponse {
            output: String::new(),
            error: Some(error),
        },
    }
}

/// Converts between two basic bases; an empty input gives empty outputs.
pub fn try_convert_signed<const N: usize>(
    input: &str,
    input_base: BasicBase,
    output_bases: &[BasicBase; N],
    format: bool,
) -> Result<[String; N], Message> {
    if input.trim().is_empty() {
        return Ok(std::array::from_fn(|_| String::new()));
    }
    let value = input_base.parse(&unformat(input)).map_err(|error| match error {
        ParseError::Invalid => invalid_value(input_base.display_name()),
        ParseError::Overflow => overflow(input_base.display_name(), input_base.max_value().to_string()),
    })?;
    Ok(output_bases.map(|base| base.to_formatted_string(value, format)))
}

pub fn try_convert_unsigned(
    input: &str,
    input_base: &UnsignedBase,
    output_base: &UnsignedBase,
    format: bool,
) -> Result<String, Message> {
    if input.trim().is_empty() {
        return Ok(String::new());
    }
    let value = input_base.parse(&unformat(input)).map_err(|error| match error {
        ParseError::Invalid => invalid_value(input_base.display_name),
        ParseError::Overflow => overflow(input_base.display_name, input_base.max_value().to_string()),
    })?;
    Ok(output_base.to_formatted_string(value, format))
}

/// Guesses the base of a number found by smart detection, preferring decimal, then binary,
/// hexadecimal and octal.
pub fn detect_number_base(text: &str) -> Option<BasicBase> {
    if text.trim().is_empty() || text.chars().count() > 100 {
        return None;
    }
    let unformatted = unformat(text);
    [
        BasicBase::Decimal,
        BasicBase::Binary,
        BasicBase::Hexadecimal,
        BasicBase::Octal,
    ]
    .into_iter()
    .find(|base| base.parse(&unformatted).is_ok())
}

fn invalid_value(display_name: &'static str) -> Message {
    Message::key_with("ValueInvalid", vec![Message::key(display_name)])
}

fn overflow(display_name: &'static str, max_value: String) -> Message {
    Message::key_with(
        "ValueOverflow",
        vec![Message::key(display_name), Message::text(max_value)],
    )
}

fn unformat(text: &str) -> String {
    text.chars()
        .filter(|&c| !c.is_whitespace() && c != GROUP_SEPARATOR)
        .collect()
}

fn group_from_right(text: &str, size: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    let first = match chars.len() % size {
        0 => size,
        n => n,
    };
    let mut out = String::new();
    for (i, c) in chars.iter().enumerate() {
        if i >= first && (i - first) % size == 0 {
            out.push(' ');
        }
        out.push(*c);
    }
    out
}

fn format_thousands(number: i64) -> String {
    let digits = number.unsigned_abs().to_string();
    let grouped = group_from_right(&digits, 3).replace(' ', &GROUP_SEPARATOR.to_string());
    if number < 0 { format!("-{grouped}") } else { grouped }
}

/// Convert numbers from one base to another.
#[derive(Debug, Clone, clap::Args)]
pub struct Args {
    /// Number to convert.
    #[arg(short, long, allow_hyphen_values = true)]
    input: String,
    /// The base of the number to convert.
    #[arg(
        short = 'b',
        long = "base",
        value_enum,
        ignore_case = true,
        default_value = "decimal"
    )]
    input_base: BasicBase,
    /// The desired base to convert to.
    #[arg(
        short,
        long = "outputBase",
        value_enum,
        ignore_case = true,
        default_value = "hexadecimal"
    )]
    output_base: BasicBase,
}

pub struct CliOutput {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

pub fn execute(args: &Args) -> CliOutput {
    match try_convert_signed(&args.input, args.input_base, &[args.output_base], true) {
        Ok([output]) => CliOutput {
            code: 0,
            stdout: output + "\n",
            stderr: String::new(),
        },
        Err(error) => CliOutput {
            code: -1,
            stdout: String::new(),
            stderr: error.to_english(ENGLISH) + "\n",
        },
    }
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    let output = execute(&args);
    print!("{}", output.stdout);
    eprint!("{}", output.stderr);
    Ok(output.code)
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;

    type Row = (
        &'static str,
        bool,
        &'static str,
        &'static str,
        &'static str,
        &'static str,
        bool,
    );

    fn check(base: BasicBase, rows: &[Row]) {
        let bases = [
            BasicBase::Hexadecimal,
            BasicBase::Decimal,
            BasicBase::Octal,
            BasicBase::Binary,
        ];
        for &(input, format, hexadecimal, decimal, octal, binary, success) in rows {
            let result = try_convert_signed(input, base, &bases, format);
            assert_eq!(result.is_ok(), success, "{input}");
            let actual = result.unwrap_or_else(|_| std::array::from_fn(|_| String::new()));
            assert_eq!(actual, [hexadecimal, decimal, octal, binary], "{input}");
        }
    }

    #[test]
    fn converts_from_hexadecimal() {
        let binary = "0001 0010 0011 1010 1011 1100";
        let c6 = "1100 0110 1010 1110 1010 0001 0101 0101";
        let minus_ten = "1111 1111 1111 1111 1111 1111 1111 1111 1111 1111 1111 1111 1111 1111 1111 0110";
        check(
            BasicBase::Hexadecimal,
            &[
                ("123ABC", true, "12 3ABC", "1,194,684", "4 435 274", binary, true),
                ("123 ABC", true, "12 3ABC", "1,194,684", "4 435 274", binary, true),
                ("123abc", true, "12 3ABC", "1,194,684", "4 435 274", binary, true),
                ("123 abc", true, "12 3ABC", "1,194,684", "4 435 274", binary, true),
                (
                    "C6AEA155",
                    true,
                    "C6AE A155",
                    "3,333,333,333",
                    "30 653 520 525",
                    c6,
                    true,
                ),
                (
                    "C6AE A155",
                    true,
                    "C6AE A155",
                    "3,333,333,333",
                    "30 653 520 525",
                    c6,
                    true,
                ),
                (
                    "C6AE A15 5",
                    true,
                    "C6AE A155",
                    "3,333,333,333",
                    "30 653 520 525",
                    c6,
                    true,
                ),
                (
                    "FFFF FFFF FFFF FFF6",
                    true,
                    "FFFF FFFF FFFF FFF6",
                    "-10",
                    "1 777 777 777 777 777 777 766",
                    minus_ten,
                    true,
                ),
                (
                    "FFFFFFFFFFFFFFF6",
                    true,
                    "FFFF FFFF FFFF FFF6",
                    "-10",
                    "1 777 777 777 777 777 777 766",
                    minus_ten,
                    true,
                ),
                (
                    "123ABC",
                    false,
                    "123ABC",
                    "1194684",
                    "4435274",
                    "000100100011101010111100",
                    true,
                ),
                (
                    "123abc",
                    false,
                    "123ABC",
                    "1194684",
                    "4435274",
                    "000100100011101010111100",
                    true,
                ),
                (
                    "C6AEA155",
                    false,
                    "C6AEA155",
                    "3333333333",
                    "30653520525",
                    "11000110101011101010000101010101",
                    true,
                ),
                (
                    "FFFFFFFFFFFFFFF6",
                    false,
                    "FFFFFFFFFFFFFFF6",
                    "-10",
                    "1777777777777777777766",
                    "1111111111111111111111111111111111111111111111111111111111110110",
                    true,
                ),
                ("123ZER", true, "", "", "", "", false),
                ("123&ER", true, "", "", "", "", false),
                (
                    "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                    true,
                    "",
                    "",
                    "",
                    "",
                    false,
                ),
            ],
        );
    }

    #[test]
    fn converts_from_decimal() {
        check(
            BasicBase::Decimal,
            &[
                (
                    "18006427676",
                    true,
                    "4 3144 481C",
                    "18,006,427,676",
                    "206 121 044 034",
                    "0100 0011 0001 0100 0100 0100 1000 0001 1100",
                    true,
                ),
                (
                    "18,006,427,676",
                    false,
                    "43144481C",
                    "18006427676",
                    "206121044034",
                    "010000110001010001000100100000011100",
                    true,
                ),
                (
                    "-18006427676",
                    true,
                    "FFFF FFFB CEBB B7E4",
                    "-18,006,427,676",
                    "1 777 777 777 571 656 733 744",
                    "1111 1111 1111 1111 1111 1111 1111 1011 1100 1110 1011 1011 1011 0111 1110 0100",
                    true,
                ),
                (
                    "-18,006,427,676",
                    false,
                    "FFFFFFFBCEBBB7E4",
                    "-18006427676",
                    "1777777777571656733744",
                    "1111111111111111111111111111101111001110101110111011011111100100",
                    true,
                ),
                ("-18,006,427,676,999,999,999,999,999,999", false, "", "", "", "", false),
                ("abc", false, "", "", "", "", false),
            ],
        );
    }

    #[test]
    fn converts_from_octal() {
        let c6 = "1100 0110 1010 1110 1010 0001 0101 0101";
        let minus = "1111 1111 1111 1111 1111 1111 1111 1111 0011 1001 0101 0001 0101 1110 1010 1011";
        let minus_raw = "1111111111111111111111111111111100111001010100010101111010101011";
        check(
            BasicBase::Octal,
            &[
                (
                    "30653520525",
                    true,
                    "C6AE A155",
                    "3,333,333,333",
                    "30 653 520 525",
                    c6,
                    true,
                ),
                (
                    "30 653 520 525",
                    false,
                    "C6AEA155",
                    "3333333333",
                    "30653520525",
                    "11000110101011101010000101010101",
                    true,
                ),
                (
                    "1777777777747124257253",
                    true,
                    "FFFF FFFF 3951 5EAB",
                    "-3,333,333,333",
                    "1 777 777 777 747 124 257 253",
                    minus,
                    true,
                ),
                (
                    "1 777 777 777 747 124 257 253",
                    false,
                    "FFFFFFFF39515EAB",
                    "-3333333333",
                    "1777777777747124257253",
                    minus_raw,
                    true,
                ),
                ("30653520525&", false, "", "", "", "", false),
                ("30 653 520 525 &", false, "", "", "", "", false),
                ("306535205258", false, "", "", "", "", false),
                ("30 653 520 525 8", false, "", "", "", "", false),
                ("306535295256", false, "", "", "", "", false),
                ("30 653 529 525 6", false, "", "", "", "", false),
                ("3065352a5256", false, "", "", "", "", false),
                ("3065352A5256", false, "", "", "", "", false),
            ],
        );
    }

    #[test]
    fn converts_from_binary() {
        check(
            BasicBase::Binary,
            &[
                ("000101001101", false, "14D", "333", "515", "000101001101", true),
                (
                    "11000110101011101010000101010101",
                    false,
                    "C6AEA155",
                    "3333333333",
                    "30653520525",
                    "11000110101011101010000101010101",
                    true,
                ),
                (
                    "111111111 111111111111111111111 1100111001010100010 101111010101011",
                    false,
                    "FFFFFFFF39515EAB",
                    "-3333333333",
                    "1777777777747124257253",
                    "1111111111111111111111111111111100111001010100010101111010101011",
                    true,
                ),
                ("0001 0100 1101as", false, "", "", "", "", false),
                ("000101001101&", false, "", "", "", "", false),
            ],
        );
    }

    #[test]
    fn converts_base16_to_custom_dictionaries() {
        let base16 = UnsignedBase::well_known(Dictionary::Rfc4648Base16).unwrap();
        for (dictionary, input, expected) in [
            ("./,<>?;':\"[]{ }()-_=+", "0", "."),
            ("./,<>?;':\"[]{ }()-_=+", "FFFF FFFF FFFF FFFF", "?}: )>)) )')? ; _("),
            ("./,<>", "0", "."),
            ("./,<>", "FFFF FFFF FFFF FFFF", ",,/> ,,.< .<// >>.. >,>/ ,//, ,><."),
        ] {
            let result = try_convert_unsigned(input, &base16, &UnsignedBase::custom(dictionary), true);
            assert_eq!(result, Ok(expected.to_owned()), "{dictionary} {input}");
        }
    }

    #[test]
    fn converts_between_rfc4648_dictionaries() {
        let request = |input: &str, from, to| AdvancedRequest {
            input: input.into(),
            input_dictionary: from,
            input_custom_dictionary: String::new(),
            output_dictionary: to,
            output_custom_dictionary: String::new(),
            format: false,
        };
        let convert = |input: &str, from, to| convert_advanced(&request(input, from, to)).output;
        assert_eq!(
            convert("ff", Dictionary::Rfc4648Base16, Dictionary::Rfc4648Base64),
            "D/"
        );
        assert_eq!(
            convert("D/", Dictionary::Rfc4648Base64, Dictionary::Rfc4648Base16),
            "FF"
        );
        assert_eq!(
            convert("D_", Dictionary::Rfc4648Base64UrlEncode, Dictionary::Rfc4648Base32),
            "H7"
        );
        assert_eq!(
            convert("H7", Dictionary::Rfc4648Base32, Dictionary::Rfc4648Base32ExtendedHex),
            "7V"
        );
        assert_eq!(
            convert("7V", Dictionary::Rfc4648Base32ExtendedHex, Dictionary::Rfc4648Base16),
            "FF"
        );
        assert_eq!(convert("0", Dictionary::Rfc4648Base16, Dictionary::Rfc4648Base32), "A");
        assert_eq!(
            convert("FFFFFFFFFFFFFFFF", Dictionary::Rfc4648Base16, Dictionary::Rfc4648Base64),
            "P//////////"
        );
        assert_eq!(
            convert_advanced(&request(
                "FFFFFFFFFFFFFFFF0",
                Dictionary::Rfc4648Base16,
                Dictionary::Rfc4648Base64
            ))
            .error,
            Some(overflow("RFC4648Base16", (u64::MAX / 16).to_string()))
        );
        assert_eq!(
            convert_advanced(&request("ab", Dictionary::Rfc4648Base32, Dictionary::Rfc4648Base16)).error,
            Some(invalid_value("RFC4648Base32"))
        );
    }

    #[test]
    fn custom_dictionary_needs_two_characters() {
        let response = convert_advanced(&AdvancedRequest {
            input: "1".into(),
            input_dictionary: Dictionary::Custom,
            input_custom_dictionary: "a".into(),
            output_dictionary: Dictionary::Rfc4648Base16,
            output_custom_dictionary: String::new(),
            format: true,
        });
        assert_eq!(response.error, Some(Message::key("CustomDictionaryTooSmall")));
        assert_eq!(response.output, "");
    }

    #[test]
    fn basic_mode_keeps_input_on_error() {
        let response = convert_basic(&BasicRequest {
            input: "12G".into(),
            input_base: BasicBase::Hexadecimal,
            format: true,
        });
        assert_eq!(response.hexadecimal, "12G");
        assert_eq!(response.decimal, "");
        assert_eq!(response.error, Some(invalid_value("Hexadecimal")));
    }

    #[test]
    fn overflow_reports_maximum() {
        let error = try_convert_signed(
            "9223372036854775808",
            BasicBase::Decimal,
            &[BasicBase::Hexadecimal],
            true,
        )
        .unwrap_err();
        assert_eq!(
            error.to_english(ENGLISH),
            "The current Decimal value cannot be converted as it exceeds the maximum value (922337203685477580)"
        );
        assert_eq!(
            try_convert_signed(
                "-9223372036854775808",
                BasicBase::Decimal,
                &[BasicBase::Hexadecimal],
                false
            ),
            Ok(["8000000000000000".to_owned()])
        );
    }

    #[test]
    fn detects_number_base() {
        assert_eq!(detect_number_base("1,234"), Some(BasicBase::Decimal));
        assert_eq!(detect_number_base("FFAA"), Some(BasicBase::Hexadecimal));
        assert_eq!(detect_number_base("hello"), None);
        assert_eq!(detect_number_base(" "), None);
    }

    #[derive(Parser)]
    struct Cli {
        #[command(flatten)]
        args: Args,
    }

    fn cli(arguments: &[&str]) -> CliOutput {
        execute(
            &Cli::try_parse_from(std::iter::once("nb").chain(arguments.iter().copied()))
                .unwrap()
                .args,
        )
    }

    #[test]
    fn cli_converts_between_bases() {
        assert_eq!(cli(&["-i", "1194684"]).stdout, "12 3ABC\n");
        assert_eq!(cli(&["-i", "-10", "-o", "Binary"]).stdout.matches('1').count(), 62);
        assert_eq!(
            cli(&[
                "--input",
                "C6AEA155",
                "--base",
                "Hexadecimal",
                "--outputBase",
                "Decimal"
            ])
            .stdout,
            "3,333,333,333\n"
        );
        let error = cli(&["-i", "12G", "-b", "hexadecimal"]);
        assert_eq!(error.code, -1);
        assert_eq!(error.stderr, "The current Hexadecimal value isn't valid\n");
    }

    #[test]
    fn invoke_round_trips_json() {
        let response = invoke(
            "convertBasic",
            serde_json::json!({"input": "255", "inputBase": "decimal", "format": true}),
        )
        .unwrap();
        assert_eq!(
            response,
            serde_json::json!({"hexadecimal": "FF", "decimal": "255", "octal": "377", "binary": "1111 1111", "error": null})
        );
        let response = invoke("detect", serde_json::json!({"input": "0101"})).unwrap();
        assert_eq!(response, serde_json::json!({"base": "decimal"}));
    }

    #[test]
    fn parses_like_convert_to_int64() {
        let bases = [BasicBase::Decimal];
        assert_eq!(
            try_convert_signed("+5", BasicBase::Decimal, &bases, false),
            Ok(["5".to_owned()])
        );
        assert_eq!(
            try_convert_signed("0x1F", BasicBase::Hexadecimal, &bases, false),
            Ok(["31".to_owned()])
        );
        assert_eq!(
            try_convert_signed("-9223372036854775808", BasicBase::Decimal, &bases, true),
            Ok(["-9,223,372,036,854,775,808".to_owned()])
        );
        assert_eq!(
            try_convert_signed("-1F", BasicBase::Hexadecimal, &bases, false),
            Err(invalid_value("Hexadecimal"))
        );
        assert_eq!(
            try_convert_signed("0x", BasicBase::Hexadecimal, &bases, false),
            Err(invalid_value("Hexadecimal"))
        );
        assert_eq!(
            try_convert_signed("10000000000000000", BasicBase::Hexadecimal, &bases, false),
            Err(overflow("Hexadecimal", "576460752303423487".to_owned()))
        );
    }
}
