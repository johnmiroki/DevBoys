use devtoys_api::{Icon, ToolEntry, ToolInfo, ToolResult, call, unknown_operation};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::message::Message;

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "BitFlagCalculator",
        group: crate::GROUP.id,
        icon: Icon::fluent('\u{F40B}'),
        strings: "BitFlagCalculator",
        accepted_data_types: &[],
    },
    invoke,
};

const ENGLISH: &[(&str, &str)] = &[
    (
        "InvalidValue",
        "Enter an integer in decimal, hexadecimal (0x), binary (0b) or octal (0o) that fits in {0} bits",
    ),
    ("InvalidWidth", "The width must be 8, 16, 32 or 64 bits"),
    (
        "InvalidName",
        "Line {0} of the names isn't a name or a name = value pair",
    ),
];

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "convert" => call(payload, |r: ConvertRequest| {
            Ok(match calculate(&r.value, r.width, &r.names, r.toggle) {
                Ok(flags) => ConvertResponse {
                    flags: Some(flags),
                    error: None,
                },
                Err(error) => ConvertResponse {
                    flags: None,
                    error: Some(error),
                },
            })
        }),
        _ => unknown_operation(op),
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ConvertRequest {
    value: String,
    width: u32,
    #[serde(default)]
    names: String,
    #[serde(default)]
    toggle: Option<u32>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ConvertResponse {
    flags: Option<Flags>,
    error: Option<Message>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bit {
    pub position: u32,
    pub value: String,
    pub set: bool,
    pub name: Option<String>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Flags {
    /// The value written in the base the input used, after any toggle.
    pub value: String,
    pub decimal: String,
    pub signed_decimal: String,
    pub hexadecimal: String,
    pub binary: String,
    pub set_positions: Vec<u32>,
    pub bits: Vec<Bit>,
    /// The value as .NET `Enum.ToString()` writes a `[Flags]` enum, when names are given.
    pub names: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Base {
    Decimal,
    Hexadecimal,
    Binary,
    Octal,
}

fn invalid_value(width: u32) -> Message {
    Message::key_with("InvalidValue", vec![Message::text(width.to_string())])
}

fn mask(width: u32) -> u64 {
    if width == 64 { u64::MAX } else { (1u64 << width) - 1 }
}

/// Reads an integer literal: decimal (negative numbers as two's complement), `0x`, `0b` or `0o`, with `_` separators.
fn parse_value(text: &str, width: u32) -> Result<(u64, Base), Message> {
    let cleaned: String = text.trim().chars().filter(|c| *c != '_').collect();
    let (negative, digits) = match cleaned.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, cleaned.as_str()),
    };
    let lower = digits.to_ascii_lowercase();
    let (base, radix, digits) = if let Some(rest) = lower.strip_prefix("0x") {
        (Base::Hexadecimal, 16, rest)
    } else if let Some(rest) = lower.strip_prefix("0b") {
        (Base::Binary, 2, rest)
    } else if let Some(rest) = lower.strip_prefix("0o") {
        (Base::Octal, 8, rest)
    } else {
        (Base::Decimal, 10, lower.as_str())
    };
    if digits.is_empty() || digits.starts_with('+') || (negative && base != Base::Decimal) {
        return Err(invalid_value(width));
    }
    let magnitude = u64::from_str_radix(digits, radix).map_err(|_| invalid_value(width))?;
    let value = if negative {
        let limit = 1u64 << (width - 1);
        if magnitude > limit {
            return Err(invalid_value(width));
        }
        magnitude.wrapping_neg() & mask(width)
    } else {
        magnitude
    };
    if value > mask(width) {
        return Err(invalid_value(width));
    }
    Ok((value, base))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedFlag {
    pub name: String,
    pub value: u64,
}

/// Reads one name per line or comma: `Name = value`, `Name: value` or a bare `Name` that takes the next bit. Values
/// are integer literals, `1 << n` or names joined with `|`. Enum and bitflags declarations, attributes, braces and
/// keywords before the name, such as `const`, are skipped.
pub fn parse_names(text: &str, width: u32) -> Result<Vec<NamedFlag>, Message> {
    let mut flags: Vec<NamedFlag> = Vec::new();
    let mut next_bit = 0u32;
    let entries = text.lines().enumerate().flat_map(|(line, content)| {
        let content = content.split("//").next().unwrap_or("");
        content.split([',', ';']).map(move |entry| (line + 1, entry))
    });
    for (line, entry) in entries {
        let invalid = || Message::key_with("InvalidName", vec![Message::text(line.to_string())]);
        let entry = entry.trim();
        let entry = entry.split('{').next_back().unwrap_or("").trim_end_matches('}').trim();
        let is_declaration = entry
            .split_whitespace()
            .any(|word| matches!(word, "enum" | "struct" | "class" | "bitflags!" | "typedef"));
        if entry.is_empty() || entry.starts_with('[') || entry.starts_with("#[") || is_declaration {
            continue;
        }
        let (name, value) = match entry.split_once(['=', ':']) {
            Some((name, value)) => (name.trim(), Some(value.trim())),
            None => (entry, None),
        };
        let mut words: Vec<&str> = name.split_whitespace().collect();
        let name = words.pop().unwrap_or("");
        if !words
            .iter()
            .all(|word| matches!(*word, "const" | "pub" | "public" | "static"))
        {
            return Err(invalid());
        }
        if name.is_empty()
            || !name.chars().all(|c| c.is_alphanumeric() || c == '_')
            || name.starts_with(char::is_numeric)
        {
            return Err(invalid());
        }
        let value = match value {
            None => {
                if next_bit >= width {
                    return Err(invalid());
                }
                1u64 << next_bit
            }
            Some(expression) => evaluate(expression, &flags, width).ok_or_else(invalid)?,
        };
        if value != 0 {
            next_bit = 64 - value.leading_zeros();
        }
        flags.push(NamedFlag {
            name: name.to_owned(),
            value,
        });
    }
    Ok(flags)
}

fn evaluate(expression: &str, known: &[NamedFlag], width: u32) -> Option<u64> {
    expression.split('|').try_fold(0u64, |total, term| {
        let term = term.trim().trim_matches(|c| c == '(' || c == ')').trim();
        let value = if let Some((left, right)) = term.split_once("<<") {
            let base = parse_value(left.trim(), width).ok()?.0;
            let shift: u32 = right.trim().parse().ok()?;
            base.checked_shl(shift).filter(|v| v >> shift == base)?
        } else if let Ok((value, _)) = parse_value(term, width) {
            value
        } else {
            let name = term.rsplit(['.', ':']).next()?;
            known.iter().find(|flag| flag.name == name)?.value
        };
        (value <= mask(width)).then_some(total | value)
    })
}

/// .NET `Enum.ToString()` for a `[Flags]` enum: the largest named values that fit are taken first, the names are
/// listed in ascending value order, and a value that names cannot cover is written as a number.
pub fn dotnet_flags_string(value: u64, names: &[NamedFlag]) -> String {
    if value == 0 {
        return names
            .iter()
            .find(|flag| flag.value == 0)
            .map_or_else(|| "0".to_owned(), |flag| flag.name.clone());
    }
    let mut sorted: Vec<&NamedFlag> = Vec::new();
    for flag in names {
        if !sorted.iter().any(|known| known.value == flag.value) {
            sorted.push(flag);
        }
    }
    sorted.sort_by_key(|flag| flag.value);
    let mut remaining = value;
    let mut chosen = Vec::new();
    for flag in sorted.iter().rev() {
        if flag.value != 0 && remaining & flag.value == flag.value {
            remaining &= !flag.value;
            chosen.push(flag.name.as_str());
        }
    }
    if remaining != 0 {
        return value.to_string();
    }
    chosen.reverse();
    chosen.join(", ")
}

pub fn calculate(text: &str, width: u32, names: &str, toggle: Option<u32>) -> Result<Flags, Message> {
    if ![8, 16, 32, 64].contains(&width) {
        return Err(Message::key("InvalidWidth"));
    }
    let (mut value, base) = parse_value(text, width)?;
    if let Some(position) = toggle.filter(|p| *p < width) {
        value ^= 1 << position;
    }
    let named = parse_names(names, width)?;
    let bit_name = |position: u32| {
        named
            .iter()
            .find(|flag| flag.value == 1 << position)
            .map(|flag| flag.name.clone())
    };
    let signed = if value >> (width - 1) & 1 == 1 {
        -((!value & mask(width)) as i128) - 1
    } else {
        i128::from(value)
    };
    let digits_hex = (width / 4) as usize;
    Ok(Flags {
        value: match base {
            Base::Decimal => value.to_string(),
            Base::Hexadecimal => format!("0x{value:X}"),
            Base::Binary => format!("0b{value:b}"),
            Base::Octal => format!("0o{value:o}"),
        },
        decimal: value.to_string(),
        signed_decimal: signed.to_string(),
        hexadecimal: format!("0x{value:0digits_hex$X}"),
        binary: format!("{value:0width$b}", width = width as usize),
        set_positions: (0..width).filter(|p| value >> p & 1 == 1).collect(),
        bits: (0..width)
            .map(|position| Bit {
                position,
                value: format!("0x{:X}", 1u64 << position),
                set: value >> position & 1 == 1,
                name: bit_name(position),
            })
            .collect(),
        names: (!named.is_empty()).then(|| dotnet_flags_string(value, &named)),
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Width {
    #[value(name = "8")]
    Bits8,
    #[value(name = "16")]
    Bits16,
    #[value(name = "32")]
    Bits32,
    #[value(name = "64")]
    Bits64,
}

impl Width {
    fn bits(self) -> u32 {
        match self {
            Width::Bits8 => 8,
            Width::Bits16 => 16,
            Width::Bits32 => 32,
            Width::Bits64 => 64,
        }
    }
}

/// Decode a bit-flag integer (decimal, 0x hex, 0b binary, 0o octal) into its set bit positions and flag names, or build one from bit positions.
#[derive(Debug, Clone, clap::Args)]
pub struct Args {
    /// Flags value, such as 21, 0x15 or 0b10101; negative decimals are read as two's complement.
    #[arg(short, long, allow_hyphen_values = true, default_value = "0")]
    input: String,
    /// Width of the integer in bits.
    #[arg(short, long, value_enum, default_value = "32")]
    width: Width,
    /// Flag names, separated by commas or new lines: "Name = value" (1, 0x4, 1 << 3, A | B) or a bare name for the next bit.
    #[arg(short, long, default_value = "")]
    names: String,
    /// Bit positions (0 = least significant) to set in addition to the input value, separated by commas.
    #[arg(short, long, value_delimiter = ',')]
    bits: Vec<u32>,
}

fn render(args: &Args) -> Result<String, Message> {
    let width = args.width.bits();
    let (mut value, _) = parse_value(&args.input, width)?;
    for position in &args.bits {
        if *position >= width {
            return Err(invalid_value(width));
        }
        value |= 1 << position;
    }
    let flags = calculate(&value.to_string(), width, &args.names, None)?;
    let positions: Vec<String> = flags.set_positions.iter().map(u32::to_string).collect();
    let mut lines = vec![
        format!("decimal: {}", flags.decimal),
        format!("signed: {}", flags.signed_decimal),
        format!("hexadecimal: {}", flags.hexadecimal),
        format!("binary: {}", flags.binary),
        format!("bits: {}", positions.join(",")),
    ];
    if let Some(names) = flags.names {
        lines.push(format!("names: {names}"));
    }
    Ok(lines.join("\n"))
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    crate::cli_text::print(render(&args), ENGLISH)
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;

    const MULTI_HUE: &str =
        "[Flags]\nenum MultiHue : short\n{\n   None = 0,\n   Black = 1,\n   Red = 2,\n   Green = 4,\n   Blue = 8\n};";

    /// The `MultiHue` example of the .NET `FlagsAttribute` documentation, which prints `Enum.ToString()` for 0 to 16.
    #[test]
    fn names_values_like_dotnet_enum_to_string() {
        let names = parse_names(MULTI_HUE, 16).unwrap();
        let expected = [
            "None",
            "Black",
            "Red",
            "Black, Red",
            "Green",
            "Black, Green",
            "Red, Green",
            "Black, Red, Green",
            "Blue",
            "Black, Blue",
            "Red, Blue",
            "Black, Red, Blue",
            "Green, Blue",
            "Black, Green, Blue",
            "Red, Green, Blue",
            "Black, Red, Green, Blue",
            "16",
        ];
        for (value, expected) in expected.iter().enumerate() {
            assert_eq!(dotnet_flags_string(value as u64, &names), *expected, "{value}");
        }
    }

    /// The `Weekdays` enum from DevToys issue 1470, with a composite member as .NET allows.
    #[test]
    fn reads_enum_definitions() {
        let source = "[Flags]\nenum Weekdays\n{\n    Monday = 1,\n    Tuesday = 2,\n    Wednesday = 4,\n    Thursday = 8,\n    \
                      Friday = 16,\n    Saturday = 0x20,\n    Sunday = 1 << 6,\n    Weekend = Saturday | Sunday\n}";
        let flags = calculate("0x61", 32, source, None).unwrap();
        assert_eq!(flags.names.as_deref(), Some("Monday, Weekend"));
        assert_eq!(flags.set_positions, [0, 5, 6]);
        assert_eq!(flags.bits[6].name.as_deref(), Some("Sunday"));
        let bare = parse_names("Read\nWrite\nExecute", 8).unwrap();
        assert_eq!(bare.iter().map(|f| f.value).collect::<Vec<_>>(), [1, 2, 4]);
        let rust = parse_names(
            "bitflags! {\n    struct Flags: u8 {\n        const A = 1 << 0;\n        const B = 0b10;\n    }\n}",
            8,
        );
        assert_eq!(rust.unwrap().iter().map(|f| f.value).collect::<Vec<_>>(), [1, 2]);
        assert_eq!(
            parse_names("A = 0b100, B", 8).unwrap()[1],
            NamedFlag {
                name: "B".into(),
                value: 8
            }
        );
        assert_eq!(
            parse_names("Fine = 1\nnot valid", 8),
            Err(Message::key_with("InvalidName", vec![Message::text("2")]))
        );
    }

    /// Set positions as Python 3.13 lists them: `[i for i in range(w) if v >> i & 1]`, with `format(v & mask, 'X')`.
    #[test]
    fn decodes_values_in_every_base() {
        for (input, width, positions, hexadecimal, signed) in [
            ("21", 8, vec![0, 2, 4], "0x15", "21"),
            ("0x15", 8, vec![0, 2, 4], "0x15", "21"),
            ("0b1010_1000", 8, vec![3, 5, 7], "0xA8", "-88"),
            ("0o777", 16, vec![0, 1, 2, 3, 4, 5, 6, 7, 8], "0x01FF", "511"),
            ("-1", 16, (0..16).collect(), "0xFFFF", "-1"),
            ("-128", 8, vec![7], "0x80", "-128"),
            (
                "18446744073709551615",
                64,
                (0..64).collect(),
                "0xFFFFFFFFFFFFFFFF",
                "-1",
            ),
            (
                "0x8000000000000000",
                64,
                vec![63],
                "0x8000000000000000",
                "-9223372036854775808",
            ),
        ] {
            let flags = calculate(input, width, "", None).unwrap();
            assert_eq!(flags.set_positions, positions, "{input}");
            assert_eq!(flags.hexadecimal, hexadecimal, "{input}");
            assert_eq!(flags.signed_decimal, signed, "{input}");
        }
        for (input, width) in [("256", 8), ("-129", 8), ("-0x1", 8), ("0x", 8), ("x", 8), ("1.5", 8)] {
            assert_eq!(calculate(input, width, "", None), Err(invalid_value(width)), "{input}");
        }
        assert_eq!(calculate("1", 12, "", None), Err(Message::key("InvalidWidth")));
    }

    #[test]
    fn toggles_a_bit_in_the_input_base() {
        assert_eq!(calculate("0x10", 8, "", Some(0)).unwrap().value, "0x11");
        assert_eq!(calculate("5", 8, "", Some(2)).unwrap().value, "1");
        assert_eq!(calculate("0b1", 8, "", Some(7)).unwrap().value, "0b10000001");
        assert_eq!(calculate("5", 8, "", Some(9)).unwrap().value, "5");
    }

    #[derive(Parser)]
    struct Cli {
        #[command(flatten)]
        args: Args,
    }

    #[test]
    fn cli_combines_value_and_bits() {
        let args = Cli::try_parse_from(["bitflags", "-i", "1", "--bits", "2,4", "-w", "8", "-n", "A,B,C,D,E"])
            .unwrap()
            .args;
        assert_eq!(
            render(&args).unwrap(),
            "decimal: 21\nsigned: 21\nhexadecimal: 0x15\nbinary: 00010101\nbits: 0,2,4\nnames: A, C, E"
        );
    }
}
