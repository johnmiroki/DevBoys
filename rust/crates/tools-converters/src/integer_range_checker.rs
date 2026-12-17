use devtoys_api::{Icon, ToolEntry, ToolInfo, ToolResult, call, unknown_operation};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::message::Message;

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "IntegerRangeChecker",
        group: crate::GROUP.id,
        icon: Icon::fluent('\u{F57D}'),
        strings: "IntegerRangeChecker",
        accepted_data_types: &[],
    },
    invoke,
};

const ENGLISH: &[(&str, &str)] = &[
    (
        "InvalidInteger",
        "Enter an integer in decimal, hexadecimal (0x), binary (0b) or octal (0o)",
    ),
    ("UnknownType", "No integer type is called {0}"),
];

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "check" => call(payload, |r: CheckRequest| {
            Ok(match check(&r.value) {
                Ok(rows) => CheckResponse { rows, error: None },
                Err(error) => CheckResponse {
                    rows: Vec::new(),
                    error: Some(error),
                },
            })
        }),
        _ => unknown_operation(op),
    }
}

#[derive(Debug, Deserialize)]
struct CheckRequest {
    value: String,
}

#[derive(Debug, Serialize)]
struct CheckResponse {
    rows: Vec<TypeRow>,
    error: Option<Message>,
}

pub struct IntegerType {
    pub rust: &'static str,
    pub bits: u32,
    pub signed: bool,
    pub c: &'static str,
    pub csharp: &'static str,
    pub java: &'static str,
}

const fn integer_type(
    rust: &'static str,
    bits: u32,
    signed: bool,
    c: &'static str,
    csharp: &'static str,
    java: &'static str,
) -> IntegerType {
    IntegerType {
        rust,
        bits,
        signed,
        c,
        csharp,
        java,
    }
}

pub const TYPES: [IntegerType; 10] = [
    integer_type("i8", 8, true, "int8_t", "sbyte", "byte"),
    integer_type("i16", 16, true, "int16_t", "short", "short"),
    integer_type("i32", 32, true, "int32_t", "int", "int"),
    integer_type("i64", 64, true, "int64_t", "long", "long"),
    integer_type("i128", 128, true, "__int128", "Int128", ""),
    integer_type("u8", 8, false, "uint8_t", "byte", ""),
    integer_type("u16", 16, false, "uint16_t", "ushort, char", "char"),
    integer_type("u32", 32, false, "uint32_t", "uint", ""),
    integer_type("u64", 64, false, "uint64_t", "ulong", ""),
    integer_type("u128", 128, false, "unsigned __int128", "UInt128", ""),
];

impl IntegerType {
    fn mask(&self) -> u128 {
        if self.bits == 128 {
            u128::MAX
        } else {
            (1u128 << self.bits) - 1
        }
    }

    pub fn min(&self) -> String {
        if self.signed {
            format!("-{}", 1u128 << (self.bits - 1))
        } else {
            "0".to_owned()
        }
    }

    pub fn max(&self) -> String {
        if self.signed {
            ((1u128 << (self.bits - 1)) - 1).to_string()
        } else {
            self.mask().to_string()
        }
    }

    fn names(&self) -> impl Iterator<Item = &'static str> {
        [self.rust, self.c, self.java]
            .into_iter()
            .chain(self.csharp.split(", "))
            .filter(|name| !name.is_empty())
    }

    fn fits(&self, integer: &Integer) -> bool {
        let Some(magnitude) = integer.magnitude else {
            return false;
        };
        match (self.signed, integer.negative) {
            (_, true) if magnitude == 0 => true,
            (false, true) => false,
            (false, false) => magnitude <= self.mask(),
            (true, true) => magnitude <= 1u128 << (self.bits - 1),
            (true, false) => magnitude < 1u128 << (self.bits - 1),
        }
    }

    /// The value modulo 2^bits, read as this type, the way a wrapping cast truncates it.
    fn wrap(&self, integer: &Integer) -> String {
        let truncated = integer.wrapped & self.mask();
        if self.signed && truncated >> (self.bits - 1) & 1 == 1 {
            format!("-{}", (!truncated & self.mask()) + 1)
        } else {
            truncated.to_string()
        }
    }
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TypeRow {
    pub rust: &'static str,
    pub c: &'static str,
    pub csharp: &'static str,
    pub java: &'static str,
    pub bits: u32,
    pub min: String,
    pub max: String,
    pub fits: bool,
    pub wrapped: String,
}

/// An integer of any size: its sign, its magnitude when it fits in a u128, and its value modulo 2^128.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Integer {
    negative: bool,
    magnitude: Option<u128>,
    wrapped: u128,
}

pub fn parse_integer(text: &str) -> Result<Integer, Message> {
    let invalid = || Message::key("InvalidInteger");
    let cleaned: String = text.trim().chars().filter(|c| *c != '_' && *c != ',').collect();
    let (negative, rest) = match cleaned.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, cleaned.strip_prefix('+').unwrap_or(&cleaned)),
    };
    let lower = rest.to_ascii_lowercase();
    let (radix, digits) = [("0x", 16), ("0b", 2), ("0o", 8)]
        .iter()
        .find_map(|(prefix, radix)| lower.strip_prefix(prefix).map(|digits| (*radix, digits)))
        .unwrap_or((10, lower.as_str()));
    if digits.is_empty() {
        return Err(invalid());
    }
    let mut magnitude = Some(0u128);
    let mut wrapped = 0u128;
    for c in digits.chars() {
        let digit = u128::from(c.to_digit(radix).ok_or_else(invalid)?);
        magnitude = magnitude
            .and_then(|m| m.checked_mul(u128::from(radix)))
            .and_then(|m| m.checked_add(digit));
        wrapped = wrapped.wrapping_mul(u128::from(radix)).wrapping_add(digit);
    }
    Ok(Integer {
        negative,
        magnitude,
        wrapped: if negative { wrapped.wrapping_neg() } else { wrapped },
    })
}

pub fn check(text: &str) -> Result<Vec<TypeRow>, Message> {
    let integer = parse_integer(text)?;
    Ok(TYPES
        .iter()
        .map(|kind| TypeRow {
            rust: kind.rust,
            c: kind.c,
            csharp: kind.csharp,
            java: kind.java,
            bits: kind.bits,
            min: kind.min(),
            max: kind.max(),
            fits: kind.fits(&integer),
            wrapped: kind.wrap(&integer),
        })
        .collect())
}

/// Check whether an integer fits in i8..i128 and u8..u128 (with their C, C# and Java names), showing each type's min/max and the value it wraps around to.
#[derive(Debug, Clone, clap::Args)]
pub struct Args {
    /// Integer of any size: decimal, 0x hexadecimal, 0b binary or 0o octal; "_" and "," separators are ignored.
    #[arg(short, long, allow_hyphen_values = true)]
    input: String,
    /// Only show this type, by its Rust, C, C# or Java name (Java "byte" is i8, C# "byte" is u8).
    #[arg(short = 't', long = "type")]
    type_name: Option<String>,
}

fn render(args: &Args) -> Result<String, Message> {
    let rows = check(&args.input)?;
    let lines: Vec<String> = TYPES
        .iter()
        .zip(rows)
        .filter(|(kind, _)| {
            args.type_name
                .as_deref()
                .is_none_or(|name| kind.names().any(|alias| alias == name.trim()))
        })
        .map(|(_, row)| {
            format!(
                "{}: min={} max={} fits={} wrapped={}",
                row.rust, row.min, row.max, row.fits, row.wrapped
            )
        })
        .collect();
    if lines.is_empty() {
        let name = args.type_name.clone().unwrap_or_default();
        return Err(Message::key_with("UnknownType", vec![Message::text(name)]));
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

    fn row<'a>(rows: &'a [TypeRow], rust: &str) -> &'a TypeRow {
        rows.iter().find(|row| row.rust == rust).unwrap()
    }

    /// Ranges from the Rust `MIN`/`MAX` constants, which match C# `MinValue`/`MaxValue` and Java's `MIN_VALUE`/`MAX_VALUE`.
    #[test]
    fn ranges_match_language_constants() {
        let rows = check("0").unwrap();
        let expected: [(&str, String, String); 10] = [
            ("i8", i8::MIN.to_string(), i8::MAX.to_string()),
            ("i16", i16::MIN.to_string(), i16::MAX.to_string()),
            ("i32", i32::MIN.to_string(), i32::MAX.to_string()),
            ("i64", i64::MIN.to_string(), i64::MAX.to_string()),
            ("i128", i128::MIN.to_string(), i128::MAX.to_string()),
            ("u8", "0".into(), u8::MAX.to_string()),
            ("u16", "0".into(), u16::MAX.to_string()),
            ("u32", "0".into(), u32::MAX.to_string()),
            ("u64", "0".into(), u64::MAX.to_string()),
            ("u128", "0".into(), u128::MAX.to_string()),
        ];
        for (rust, min, max) in expected {
            assert_eq!((&row(&rows, rust).min, &row(&rows, rust).max), (&min, &max), "{rust}");
        }
        assert!(rows.iter().all(|row| row.fits && row.wrapped == "0"));
    }

    /// Expected values from Python 3.13: `lo <= v <= hi` for fits and `v % 2**n`, minus `2**n` when at least
    /// `2**(n-1)` for signed types, for the wrap-around value.
    #[test]
    fn wraps_like_python_modulo() {
        for (input, rust, fits, wrapped) in [
            ("300", "u8", false, "44"),
            ("300", "i8", false, "44"),
            ("200", "i8", false, "-56"),
            ("-1", "u8", false, "255"),
            ("-1", "u128", false, "340282366920938463463374607431768211455"),
            ("-129", "i8", false, "127"),
            ("-128", "i8", true, "-128"),
            ("128", "i8", false, "-128"),
            ("65535", "u16", true, "65535"),
            ("65536", "i16", false, "0"),
            ("2147483648", "i32", false, "-2147483648"),
            ("4294967296", "u32", false, "0"),
            ("9223372036854775808", "i64", false, "-9223372036854775808"),
            ("-9223372036854775809", "i64", false, "9223372036854775807"),
            ("18446744073709551616", "u64", false, "0"),
            ("0xFFFF_FFFF", "i32", false, "-1"),
            ("0b1000_0000", "i8", false, "-128"),
            ("0o777", "u8", false, "255"),
            (
                "170141183460469231731687303715884105728",
                "i128",
                false,
                "-170141183460469231731687303715884105728",
            ),
            ("340282366920938463463374607431768211456", "u128", false, "0"),
            ("340282366920938463463374607431768211457", "u8", false, "1"),
            ("-340282366920938463463374607431768211457", "i128", false, "-1"),
            (
                "123456789012345678901234567890123456789012345",
                "i64",
                false,
                "-1199228034047877255",
            ),
            ("-0", "u8", true, "0"),
            ("1,000", "i16", true, "1000"),
        ] {
            let rows = check(input).unwrap();
            let row = row(&rows, rust);
            assert_eq!((row.fits, row.wrapped.as_str()), (fits, wrapped), "{input} as {rust}");
        }
    }

    #[test]
    fn rejects_invalid_integers() {
        for text in ["", "-", "0x", "1.5", "12a", "0b102", "--1"] {
            assert!(check(text).is_err(), "{text}");
        }
    }

    #[derive(Parser)]
    struct Cli {
        #[command(flatten)]
        args: Args,
    }

    #[test]
    fn cli_filters_by_any_language_name() {
        let render_args = |arguments: &[&str]| {
            render(
                &Cli::try_parse_from(std::iter::once("intrange").chain(arguments.iter().copied()))
                    .unwrap()
                    .args,
            )
        };
        assert_eq!(
            render_args(&["-i", "200", "-t", "byte"]).unwrap(),
            "i8: min=-128 max=127 fits=false wrapped=-56\nu8: min=0 max=255 fits=true wrapped=200"
        );
        assert_eq!(
            render_args(&["-i", "70000", "-t", "char"]).unwrap(),
            "u16: min=0 max=65535 fits=false wrapped=4464"
        );
        assert_eq!(
            render_args(&["-i", "1", "-t", "float"]),
            Err(Message::key_with("UnknownType", vec![Message::text("float")]))
        );
        assert_eq!(render_args(&["-i", "1"]).unwrap().lines().count(), 10);
    }
}
