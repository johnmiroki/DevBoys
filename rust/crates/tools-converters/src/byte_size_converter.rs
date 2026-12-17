use devtoys_api::{Icon, ToolEntry, ToolInfo, ToolResult, call, unknown_operation};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::decimal_text::{self, DecimalError};
use crate::message::Message;

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "ByteSizeConverter",
        group: crate::GROUP.id,
        icon: Icon::fluent('\u{E6E3}'),
        strings: "ByteSizeConverter",
        accepted_data_types: &[],
    },
    invoke,
};

const ENGLISH: &[(&str, &str)] = &[
    (
        "InvalidSize",
        "Enter a non-negative number with an optional unit, such as 1.5 GiB or 500 MB",
    ),
    ("SizeTooLarge", "The size is too large or has more than 12 decimals"),
];

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "convert" => call(payload, |r: ConvertRequest| {
            Ok(match convert(&r.input, r.unit) {
                Ok(values) => ConvertResponse { values, error: None },
                Err(error) => ConvertResponse {
                    values: Vec::new(),
                    error: Some(error),
                },
            })
        }),
        _ => unknown_operation(op),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum)]
pub enum Unit {
    #[value(name = "bit")]
    #[serde(rename = "bit")]
    Bit,
    #[value(name = "kbit")]
    #[serde(rename = "kbit")]
    Kilobit,
    #[value(name = "Mbit")]
    #[serde(rename = "Mbit")]
    Megabit,
    #[value(name = "Gbit")]
    #[serde(rename = "Gbit")]
    Gigabit,
    #[value(name = "Tbit")]
    #[serde(rename = "Tbit")]
    Terabit,
    #[value(name = "Kibit")]
    #[serde(rename = "Kibit")]
    Kibibit,
    #[value(name = "Mibit")]
    #[serde(rename = "Mibit")]
    Mebibit,
    #[value(name = "Gibit")]
    #[serde(rename = "Gibit")]
    Gibibit,
    #[value(name = "B")]
    #[serde(rename = "B")]
    Byte,
    #[value(name = "kB")]
    #[serde(rename = "kB")]
    Kilobyte,
    #[value(name = "MB")]
    #[serde(rename = "MB")]
    Megabyte,
    #[value(name = "GB")]
    #[serde(rename = "GB")]
    Gigabyte,
    #[value(name = "TB")]
    #[serde(rename = "TB")]
    Terabyte,
    #[value(name = "PB")]
    #[serde(rename = "PB")]
    Petabyte,
    #[value(name = "EB")]
    #[serde(rename = "EB")]
    Exabyte,
    #[value(name = "KiB")]
    #[serde(rename = "KiB")]
    Kibibyte,
    #[value(name = "MiB")]
    #[serde(rename = "MiB")]
    Mebibyte,
    #[value(name = "GiB")]
    #[serde(rename = "GiB")]
    Gibibyte,
    #[value(name = "TiB")]
    #[serde(rename = "TiB")]
    Tebibyte,
    #[value(name = "PiB")]
    #[serde(rename = "PiB")]
    Pebibyte,
    #[value(name = "EiB")]
    #[serde(rename = "EiB")]
    Exbibyte,
}

pub const UNITS: [Unit; 21] = [
    Unit::Bit,
    Unit::Kilobit,
    Unit::Megabit,
    Unit::Gigabit,
    Unit::Terabit,
    Unit::Kibibit,
    Unit::Mebibit,
    Unit::Gibibit,
    Unit::Byte,
    Unit::Kilobyte,
    Unit::Megabyte,
    Unit::Gigabyte,
    Unit::Terabyte,
    Unit::Petabyte,
    Unit::Exabyte,
    Unit::Kibibyte,
    Unit::Mebibyte,
    Unit::Gibibyte,
    Unit::Tebibyte,
    Unit::Pebibyte,
    Unit::Exbibyte,
];

impl Unit {
    fn bits(self) -> u128 {
        const K: u128 = 1000;
        const KI: u128 = 1024;
        match self {
            Unit::Bit => 1,
            Unit::Kilobit => K,
            Unit::Megabit => K.pow(2),
            Unit::Gigabit => K.pow(3),
            Unit::Terabit => K.pow(4),
            Unit::Kibibit => KI,
            Unit::Mebibit => KI.pow(2),
            Unit::Gibibit => KI.pow(3),
            Unit::Byte => 8,
            Unit::Kilobyte => 8 * K,
            Unit::Megabyte => 8 * K.pow(2),
            Unit::Gigabyte => 8 * K.pow(3),
            Unit::Terabyte => 8 * K.pow(4),
            Unit::Petabyte => 8 * K.pow(5),
            Unit::Exabyte => 8 * K.pow(6),
            Unit::Kibibyte => 8 * KI,
            Unit::Mebibyte => 8 * KI.pow(2),
            Unit::Gibibyte => 8 * KI.pow(3),
            Unit::Tebibyte => 8 * KI.pow(4),
            Unit::Pebibyte => 8 * KI.pow(5),
            Unit::Exbibyte => 8 * KI.pow(6),
        }
    }

    pub fn symbol(self) -> &'static str {
        UNITS
            .iter()
            .position(|unit| *unit == self)
            .map_or("", |index| UNIT_SYMBOLS[index])
    }

    /// Exact symbols first, then case-insensitive ones except `b`, where case tells bits from bytes.
    fn from_symbol(text: &str) -> Option<Unit> {
        if text == "b" {
            return Some(Unit::Bit);
        }
        let exact = UNITS.iter().copied().find(|unit| unit.symbol() == text);
        exact.or_else(|| {
            let lower = text.to_ascii_lowercase();
            let alias = match lower.as_str() {
                "bits" => Some(Unit::Bit),
                "bytes" | "byte" => Some(Unit::Byte),
                "kb" => Some(Unit::Kilobyte),
                _ => None,
            };
            alias.or_else(|| {
                UNITS
                    .iter()
                    .copied()
                    .find(|unit| unit.symbol().len() > 1 && unit.symbol().eq_ignore_ascii_case(text))
            })
        })
    }
}

const UNIT_SYMBOLS: [&str; 21] = [
    "bit", "kbit", "Mbit", "Gbit", "Tbit", "Kibit", "Mibit", "Gibit", "B", "kB", "MB", "GB", "TB", "PB", "EB", "KiB",
    "MiB", "GiB", "TiB", "PiB", "EiB",
];

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ConvertRequest {
    input: String,
    unit: Unit,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitValue {
    pub unit: Unit,
    pub value: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ConvertResponse {
    values: Vec<UnitValue>,
    error: Option<Message>,
}

/// Converts `input`, a decimal number optionally followed by a unit that overrides `unit`, to every unit.
pub fn convert(input: &str, unit: Unit) -> Result<Vec<UnitValue>, Message> {
    let text = input.trim();
    let number_end = text
        .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '_'))
        .unwrap_or(text.len());
    let too_large = || Message::key("SizeTooLarge");
    let (number, suffix) = text.split_at(number_end);
    let unit = match suffix.trim() {
        "" => unit,
        symbol => Unit::from_symbol(symbol).ok_or_else(|| Message::key("InvalidSize"))?,
    };
    let (mantissa, scale) = decimal_text::parse(number).map_err(|error| match error {
        DecimalError::Invalid => Message::key("InvalidSize"),
        DecimalError::TooLarge => too_large(),
    })?;
    let numerator = mantissa.checked_mul(unit.bits()).ok_or_else(too_large)?;
    UNITS
        .iter()
        .map(|&target| {
            let denominator = 10u128
                .checked_pow(scale)
                .and_then(|power| power.checked_mul(target.bits()))
                .ok_or_else(too_large)?;
            Ok(UnitValue {
                unit: target,
                value: decimal_text::format_ratio(numerator, denominator),
            })
        })
        .collect()
}

/// Convert a data size between bits, bytes, decimal units (kB, MB, GB, TB, PB, EB = powers of 1000) and binary units (KiB, MiB, GiB, TiB, PiB, EiB = powers of 1024).
#[derive(Debug, Clone, clap::Args)]
pub struct Args {
    /// Size to convert: a non-negative decimal number, optionally followed by a unit such as "1.5 GiB" or "500MB".
    #[arg(short, long)]
    input: String,
    /// Unit of the input when it has no unit suffix.
    #[arg(short, long, value_enum, default_value = "B")]
    unit: Unit,
    /// Print only the value in this unit instead of every unit.
    #[arg(short, long = "to", value_enum)]
    to: Option<Unit>,
}

fn render(args: &Args) -> Result<String, Message> {
    let values = convert(&args.input, args.unit)?;
    Ok(match args.to {
        Some(unit) => values
            .into_iter()
            .find(|value| value.unit == unit)
            .map(|value| value.value)
            .unwrap_or_default(),
        None => values
            .iter()
            .map(|value| format!("{} {}", value.value, value.unit.symbol()))
            .collect::<Vec<_>>()
            .join("\n"),
    })
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    crate::cli_text::print(render(&args), ENGLISH)
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;

    fn value(input: &str, unit: Unit, target: Unit) -> String {
        convert(input, unit)
            .unwrap()
            .into_iter()
            .find(|value| value.unit == target)
            .unwrap()
            .value
    }

    /// Expected values from Python 3.13: `Fraction(Decimal(input)) * bits(from) / bits(to)` written with
    /// `Decimal.quantize(..., ROUND_HALF_UP)` to 15 significant digits (all integer digits kept), trailing zeros removed.
    #[test]
    fn matches_python_fractions() {
        for (input, from, to, expected) in [
            ("1.5", Unit::Gibibyte, Unit::Byte, "1610612736"),
            ("1", Unit::Gigabyte, Unit::Gibibyte, "0.931322574615479"),
            ("1", Unit::Gibibyte, Unit::Gigabyte, "1.073741824"),
            ("500", Unit::Gigabyte, Unit::Gibibyte, "465.661287307739"),
            ("1", Unit::Byte, Unit::Exbibyte, "0.000000000000000000867361737988404"),
            ("1", Unit::Bit, Unit::Exbibyte, "0.00000000000000000010842021724855"),
            ("1", Unit::Exbibyte, Unit::Bit, "9223372036854775808"),
            ("100", Unit::Megabit, Unit::Megabyte, "12.5"),
            ("1", Unit::Kibibyte, Unit::Kilobit, "8.192"),
            ("0.000000000001", Unit::Byte, Unit::Bit, "0.000000000008"),
            ("1_000_000", Unit::Kilobyte, Unit::Gigabyte, "1"),
            ("0", Unit::Petabyte, Unit::Bit, "0"),
            ("999999999999999.9", Unit::Byte, Unit::Byte, "1000000000000000"),
            ("9999999999999999.99", Unit::Byte, Unit::Kilobyte, "10000000000000"),
            ("1", Unit::Tebibyte, Unit::Terabyte, "1.099511627776"),
            ("3", Unit::Byte, Unit::Kibibyte, "0.0029296875"),
            ("1", Unit::Byte, Unit::Gibibyte, "0.000000000931322574615479"),
        ] {
            assert_eq!(value(input, from, to), expected, "{input} {from:?} -> {to:?}");
        }
    }

    #[test]
    fn reads_unit_suffixes() {
        assert_eq!(value("1.5 GiB", Unit::Byte, Unit::Mebibyte), "1536");
        assert_eq!(value("1.5gib", Unit::Byte, Unit::Mebibyte), "1536");
        assert_eq!(value("8b", Unit::Byte, Unit::Byte), "1");
        assert_eq!(value("8B", Unit::Bit, Unit::Bit), "64");
        assert_eq!(value("1 KB", Unit::Bit, Unit::Byte), "1000");
        assert_eq!(value("2 bytes", Unit::Bit, Unit::Bit), "16");
        assert_eq!(convert("1 parsec", Unit::Byte), Err(Message::key("InvalidSize")));
    }

    #[test]
    fn rejects_invalid_sizes() {
        for text in ["", "-1", "1.2.3", ".", "abc", "1e9"] {
            assert_eq!(convert(text, Unit::Byte), Err(Message::key("InvalidSize")), "{text}");
        }
        assert_eq!(
            convert("0.0000000000001", Unit::Byte),
            Err(Message::key("SizeTooLarge"))
        );
        assert_eq!(
            convert("100000000000000000000", Unit::Exbibyte),
            Err(Message::key("SizeTooLarge"))
        );
    }

    #[derive(Parser)]
    struct Cli {
        #[command(flatten)]
        args: Args,
    }

    #[test]
    fn cli_converts_to_one_unit_or_all() {
        let parse = |arguments: &[&str]| {
            Cli::try_parse_from(std::iter::once("bytes").chain(arguments.iter().copied()))
                .unwrap()
                .args
        };
        assert_eq!(
            render(&parse(&["-i", "1", "-u", "GiB", "--to", "MB"])).unwrap(),
            "1073.741824"
        );
        let all = render(&parse(&["-i", "2KiB"])).unwrap();
        assert!(all.starts_with("16384 bit\n"), "{all}");
        assert!(all.contains("\n2048 B\n"), "{all}");
    }
}
