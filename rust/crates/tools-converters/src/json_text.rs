//! JSON reading and value rendering shared by the JSON converters.

use std::collections::HashMap;

use serde::de::{Deserialize, Deserializer, MapAccess, Visitor};
use serde_json::value::RawValue;

/// Blanks out `//` and `/* */` comments outside strings, keeping line and column positions,
/// because the original parsers skip comments and serde_json does not.
pub fn strip_comments(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    let mut in_string = false;
    while let Some(c) = chars.next() {
        if in_string {
            out.push(c);
            match c {
                '\\' => out.extend(chars.next()),
                '"' => in_string = false,
                _ => {}
            }
            continue;
        }
        match (c, chars.peek()) {
            ('"', _) => {
                in_string = true;
                out.push(c);
            }
            ('/', Some('/')) => {
                while let Some(&next) = chars.peek() {
                    if next == '\n' {
                        break;
                    }
                    out.push(' ');
                    chars.next();
                }
                out.push(' ');
            }
            ('/', Some('*')) => {
                out.push(' ');
                let mut previous = '\0';
                for next in chars.by_ref() {
                    out.push(if next == '\n' { '\n' } else { ' ' });
                    if previous == '*' && next == '/' {
                        break;
                    }
                    previous = next;
                }
            }
            _ => out.push(c),
        }
    }
    out
}

/// Formats a double like .NET's `double.ToString()`: the shortest round-trip digits, in
/// scientific notation (`1E+15`, `1E-05`) outside the range .NET writes positionally.
pub fn format_dotnet_double(value: f64) -> String {
    if value.is_nan() {
        return "NaN".into();
    }
    if value.is_infinite() {
        return if value > 0.0 {
            "Infinity".into()
        } else {
            "-Infinity".into()
        };
    }
    if value == 0.0 {
        return "0".into();
    }
    let scientific = format!("{value:e}");
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let scale = exponent + 1;
    if !(-3..=15).contains(&scale) {
        let sign = if exponent < 0 { '-' } else { '+' };
        format!("{}E{sign}{:02}", mantissa, exponent.abs())
    } else {
        value.to_string()
    }
}

/// The default `MaxDepth` of System.Text.Json and Newtonsoft.Json, which the original tools parse with.
pub const MAX_DEPTH: usize = 64;

/// A parsed JSON value whose numbers keep their source text, as the original's readers keep them
/// as `decimal` or `BigInteger`. An object keeps its first position for a repeated key and its
/// last value.
#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Number(String),
    String(String),
    Array(Vec<Json>),
    Object(Vec<(String, Json)>),
}

#[derive(Debug)]
pub enum JsonError {
    Syntax(serde_json::Error),
    TooDeep,
}

/// Parses JSON nested at most [`MAX_DEPTH`] levels.
pub fn parse_json(text: &str) -> Result<Json, JsonError> {
    let value: serde_json::Value = serde_json::from_str(text).map_err(JsonError::Syntax)?;
    if value_depth(&value) > MAX_DEPTH {
        return Err(JsonError::TooDeep);
    }
    let raw: Box<RawValue> = serde_json::from_str(text).map_err(JsonError::Syntax)?;
    Json::from_raw(&raw).map_err(JsonError::Syntax)
}

/// serde_json refuses more than 128 levels, so this recursion stays shallow.
fn value_depth(value: &serde_json::Value) -> usize {
    use serde_json::Value;
    match value {
        Value::Array(items) => 1 + items.iter().map(value_depth).max().unwrap_or(0),
        Value::Object(object) => 1 + object.values().map(value_depth).max().unwrap_or(0),
        _ => 0,
    }
}

struct Members(Vec<(String, Box<RawValue>)>);

impl<'de> Deserialize<'de> for Members {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct MembersVisitor;

        impl<'de> Visitor<'de> for MembersVisitor {
            type Value = Members;

            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str("a JSON object")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Members, A::Error> {
                let mut members: Vec<(String, Box<RawValue>)> = Vec::new();
                let mut positions: HashMap<String, usize> = HashMap::new();
                while let Some((key, value)) = map.next_entry::<String, Box<RawValue>>()? {
                    match positions.get(&key) {
                        Some(&position) => members[position].1 = value,
                        None => {
                            positions.insert(key.clone(), members.len());
                            members.push((key, value));
                        }
                    }
                }
                Ok(Members(members))
            }
        }

        deserializer.deserialize_map(MembersVisitor)
    }
}

impl Json {
    fn from_raw(raw: &RawValue) -> Result<Self, serde_json::Error> {
        let text = raw.get();
        Ok(match text.as_bytes().first() {
            Some(b'{') => Json::Object(
                serde_json::from_str::<Members>(text)?
                    .0
                    .into_iter()
                    .map(|(key, value)| Ok((key, Self::from_raw(&value)?)))
                    .collect::<Result<_, serde_json::Error>>()?,
            ),
            Some(b'[') => Json::Array(
                serde_json::from_str::<Vec<Box<RawValue>>>(text)?
                    .iter()
                    .map(|value| Self::from_raw(value))
                    .collect::<Result<_, _>>()?,
            ),
            Some(b'"') => Json::String(serde_json::from_str(text)?),
            Some(b't' | b'f') => Json::Bool(serde_json::from_str(text)?),
            Some(b'n') => {
                serde_json::from_str::<()>(text)?;
                Json::Null
            }
            _ => Json::Number(text.to_owned()),
        })
    }

    /// How many arrays and objects enclose the deepest value; a scalar has depth 0.
    pub fn depth(&self) -> usize {
        match self {
            Json::Array(items) => 1 + items.iter().map(Json::depth).max().unwrap_or(0),
            Json::Object(members) => 1 + members.iter().map(|(_, value)| value.depth()).max().unwrap_or(0),
            _ => 0,
        }
    }
}

/// The text of a JSON scalar as Newtonsoft's `JValue.ToString()` gives it: integers keep their
/// digits as `BigInteger` does, other numbers are read as doubles. Arrays and objects have none.
pub fn dotnet_scalar_text(value: &Json) -> String {
    match value {
        Json::Null => String::new(),
        Json::Bool(true) => "True".into(),
        Json::Bool(false) => "False".into(),
        Json::String(text) => text.clone(),
        Json::Number(text) if text.contains(['.', 'e', 'E']) => format_dotnet_double(text.parse().unwrap_or_default()),
        Json::Number(text) if text == "-0" => "0".into(),
        Json::Number(text) => text.clone(),
        Json::Array(_) | Json::Object(_) => String::new(),
    }
}

const DECIMAL_MAX: &str = "79228162514264337593543950335";
const DECIMAL_MAX_SCALE: usize = 28;

/// The text .NET gives a JSON number read as `decimal`, which keeps its digits and scale (`1.50`,
/// `1.0`); `None` beyond `decimal`'s range. Digits past its precision are rounded half up.
pub fn dotnet_decimal_text(json_number: &str) -> Option<String> {
    let (negative, unsigned) = match json_number.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, json_number),
    };
    let (mantissa, exponent) = match unsigned.split_once(['e', 'E']) {
        Some((mantissa, exponent)) => (
            mantissa,
            exponent.strip_prefix('+').unwrap_or(exponent).parse::<i64>().ok()?,
        ),
        None => (unsigned, 0),
    };
    let (integer, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let mut digits: Vec<u8> = integer.bytes().chain(fraction.bytes()).collect();
    if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let mut scale = i64::try_from(fraction.len()).ok()? - exponent;
    if scale < 0 {
        if digits.iter().any(|&d| d != b'0') && -scale > DECIMAL_MAX.len() as i64 {
            return None;
        }
        digits.extend(std::iter::repeat_n(
            b'0',
            usize::try_from(-scale).ok()?.min(DECIMAL_MAX.len() + 1),
        ));
        scale = 0;
    }
    let mut scale = usize::try_from(scale).ok()?;
    let first_significant = digits.iter().position(|&d| d != b'0').unwrap_or(digits.len());
    digits.drain(..first_significant.min(digits.len().saturating_sub(scale + 1)));
    let exceeds_max = |digits: &[u8]| {
        let significant = &digits[digits.iter().position(|&d| d != b'0').unwrap_or(digits.len())..];
        significant.len() > DECIMAL_MAX.len()
            || (significant.len() == DECIMAL_MAX.len() && significant > DECIMAL_MAX.as_bytes())
    };
    while scale > 0 && (scale > DECIMAL_MAX_SCALE || exceeds_max(&digits)) {
        let dropped = digits.pop().unwrap_or(b'0');
        scale -= 1;
        if dropped >= b'5' {
            round_up(&mut digits);
        }
    }
    if exceeds_max(&digits) {
        return None;
    }
    if digits.len() <= scale {
        let zeros = scale + 1 - digits.len();
        digits.splice(0..0, std::iter::repeat_n(b'0', zeros));
    }
    let mut text = String::from_utf8(digits).ok()?;
    if scale > 0 {
        text.insert(text.len() - scale, '.');
    }
    let is_zero = text.bytes().all(|b| matches!(b, b'0' | b'.'));
    Some(if negative && !is_zero { format!("-{text}") } else { text })
}

fn round_up(digits: &mut Vec<u8>) {
    for digit in digits.iter_mut().rev() {
        if *digit == b'9' {
            *digit = b'0';
        } else {
            *digit += 1;
            return;
        }
    }
    digits.insert(0, b'1');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_comments_outside_strings() {
        let input = "{ // note\n \"a\": \"//not\", /* block\n */ \"b\": 1 }";
        let value: serde_json::Value = serde_json::from_str(&strip_comments(input)).unwrap();
        assert_eq!(value, serde_json::json!({"a": "//not", "b": 1}));
        assert_eq!(strip_comments(input).len(), input.len());
    }

    #[test]
    fn formats_numbers_as_dotnet_decimals() {
        for (number, expected) in [
            ("1.50", Some("1.50")),
            ("1.0", Some("1.0")),
            ("-0", Some("0")),
            ("-0.0", Some("0.0")),
            ("007", Some("7")),
            ("12345678901234567890123", Some("12345678901234567890123")),
            ("79228162514264337593543950335", Some("79228162514264337593543950335")),
            ("79228162514264337593543950336", None),
            ("1e2", Some("100")),
            ("1.5E+3", Some("1500")),
            ("1.50e1", Some("15.0")),
            ("-25e-3", Some("-0.025")),
            ("1e-30", Some("0.0000000000000000000000000000")),
            (
                "0.12345678901234567890123456789",
                Some("0.1234567890123456789012345679"),
            ),
            ("1e29", None),
            ("1e400", None),
        ] {
            assert_eq!(dotnet_decimal_text(number).as_deref(), expected, "{number}");
        }
    }

    #[test]
    fn formats_doubles_like_dotnet() {
        for (value, expected) in [
            (1.5, "1.5"),
            (1.0, "1"),
            (-0.25, "-0.25"),
            (1e14, "100000000000000"),
            (1e15, "1E+15"),
            (1.2345678901234568e17, "1.2345678901234568E+17"),
            (0.0001, "0.0001"),
            (0.00001, "1E-05"),
        ] {
            assert_eq!(format_dotnet_double(value), expected, "{value}");
        }
    }
}
