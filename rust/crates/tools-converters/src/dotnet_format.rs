//! .NET date and time format strings (`DateTimeOffset.ToString(format)`) with the invariant culture.

use chrono::{DateTime, Datelike, FixedOffset, Timelike, Utc};

const DAY_NAMES: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];
const MONTH_NAMES: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormatError;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Token {
    Literal(String),
    Unquoted(char),
    Field(char, usize),
}

/// Formats `value` like `DateTimeOffset.ToString(format, CultureInfo.InvariantCulture)`.
pub fn format(value: &DateTime<FixedOffset>, format: &str) -> Result<String, FormatError> {
    let (pattern, value) = expand_standard(value, format)?;
    let tokens = tokenize(&pattern)?;
    render(&value, &tokens)
}

/// Whether a date rendered with `format` can be read back as a date, which is how the original
/// validates a format (it renders `now` and parses the result with `DateTime.Parse`).
/// Approximated by rejecting malformed formats and unquoted letters that are not specifiers,
/// since `DateTime.Parse` fails on such stray words.
pub fn is_readable_format(format: &str) -> bool {
    if format.chars().count() <= 1 {
        return expand_standard(&DateTime::<Utc>::MIN_UTC.fixed_offset(), format).is_ok();
    }
    let Ok(tokens) = tokenize(format) else {
        return false;
    };
    let has_stray_letters = tokens
        .iter()
        .any(|token| matches!(token, Token::Unquoted(c) if c.is_ascii_alphabetic()));
    !has_stray_letters && tokens.iter().any(|token| matches!(token, Token::Field(..)))
}

fn expand_standard(
    value: &DateTime<FixedOffset>,
    format: &str,
) -> Result<(String, DateTime<FixedOffset>), FormatError> {
    let mut chars = format.chars();
    let (Some(specifier), None) = (chars.next(), chars.next()) else {
        let pattern = if format.is_empty() {
            "MM/dd/yyyy HH:mm:ss zzz"
        } else {
            format
        };
        return Ok((pattern.to_owned(), *value));
    };
    let utc = value.with_timezone(&Utc).fixed_offset();
    let (pattern, value) = match specifier {
        'd' => ("MM/dd/yyyy", *value),
        'D' => ("dddd, dd MMMM yyyy", *value),
        'f' => ("dddd, dd MMMM yyyy HH:mm", *value),
        'F' => ("dddd, dd MMMM yyyy HH:mm:ss", *value),
        'g' => ("MM/dd/yyyy HH:mm", *value),
        'G' => ("MM/dd/yyyy HH:mm:ss", *value),
        'm' | 'M' => ("MMMM dd", *value),
        'o' | 'O' => ("yyyy'-'MM'-'dd'T'HH':'mm':'ss'.'fffffffzzz", *value),
        'r' | 'R' => ("ddd, dd MMM yyyy HH':'mm':'ss 'GMT'", utc),
        's' => ("yyyy'-'MM'-'dd'T'HH':'mm':'ss", *value),
        't' => ("HH:mm", *value),
        'T' => ("HH:mm:ss", *value),
        'u' => ("yyyy'-'MM'-'dd HH':'mm':'ss'Z'", utc),
        'y' | 'Y' => ("yyyy MMMM", *value),
        _ => return Err(FormatError),
    };
    Ok((pattern.to_owned(), value))
}

fn tokenize(format: &str) -> Result<Vec<Token>, FormatError> {
    let chars: Vec<char> = format.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            'g' | 'h' | 'H' | 'm' | 's' | 'f' | 'F' | 't' | 'd' | 'M' | 'y' | 'z' | 'K' => {
                let count = chars[i..].iter().take_while(|&&next| next == c).count();
                tokens.push(Token::Field(c, count));
                i += count;
            }
            '\'' | '"' => {
                let mut literal = String::new();
                i += 1;
                loop {
                    match chars.get(i) {
                        None => return Err(FormatError),
                        Some(&q) if q == c => break,
                        Some('\\') => {
                            literal.push(*chars.get(i + 1).ok_or(FormatError)?);
                            i += 1;
                        }
                        Some(&other) => literal.push(other),
                    }
                    i += 1;
                }
                tokens.push(Token::Literal(literal));
                i += 1;
            }
            '%' => match chars.get(i + 1) {
                Some(&next) if next != '%' => {
                    let single = tokenize(&next.to_string())?;
                    tokens.extend(single);
                    i += 2;
                }
                _ => return Err(FormatError),
            },
            '\\' => {
                let next = chars.get(i + 1).ok_or(FormatError)?;
                tokens.push(Token::Literal(next.to_string()));
                i += 2;
            }
            other => {
                tokens.push(Token::Unquoted(other));
                i += 1;
            }
        }
    }
    Ok(tokens)
}

fn render(value: &DateTime<FixedOffset>, tokens: &[Token]) -> Result<String, FormatError> {
    let mut out = String::new();
    let ticks_fraction = value.nanosecond() % 1_000_000_000 / 100;
    for token in tokens {
        match *token {
            Token::Literal(ref text) => out.push_str(text),
            Token::Unquoted(c) => out.push(c),
            Token::Field(c, count) => match c {
                'g' => out.push_str("A.D."),
                'h' => push_number(&mut out, i64::from((value.hour() + 11) % 12 + 1), count.min(2)),
                'H' => push_number(&mut out, i64::from(value.hour()), count.min(2)),
                'm' => push_number(&mut out, i64::from(value.minute()), count.min(2)),
                's' => push_number(&mut out, i64::from(value.second()), count.min(2)),
                'f' | 'F' => {
                    if count > 7 {
                        return Err(FormatError);
                    }
                    let digits = format!("{ticks_fraction:07}");
                    let digits = &digits[..count];
                    if c == 'f' {
                        out.push_str(digits);
                    } else {
                        let trimmed = digits.trim_end_matches('0');
                        if trimmed.is_empty() && out.ends_with('.') {
                            out.pop();
                        }
                        out.push_str(trimmed);
                    }
                }
                't' => {
                    let designator = if value.hour() < 12 { "AM" } else { "PM" };
                    out.push_str(if count == 1 { &designator[..1] } else { designator });
                }
                'd' => match count {
                    1 | 2 => push_number(&mut out, i64::from(value.day()), count),
                    3 => out.push_str(&DAY_NAMES[value.weekday().num_days_from_sunday() as usize][..3]),
                    _ => out.push_str(DAY_NAMES[value.weekday().num_days_from_sunday() as usize]),
                },
                'M' => match count {
                    1 | 2 => push_number(&mut out, i64::from(value.month()), count),
                    3 => out.push_str(&MONTH_NAMES[value.month0() as usize][..3]),
                    _ => out.push_str(MONTH_NAMES[value.month0() as usize]),
                },
                'y' => {
                    let year = i64::from(value.year());
                    if count <= 2 {
                        push_number(&mut out, year % 100, count);
                    } else {
                        push_number(&mut out, year, count);
                    }
                }
                'z' => {
                    let seconds = value.offset().local_minus_utc();
                    let sign = if seconds < 0 { '-' } else { '+' };
                    let (hours, minutes) = (seconds.abs() / 3600, seconds.abs() % 3600 / 60);
                    out.push(sign);
                    match count {
                        1 => out.push_str(&hours.to_string()),
                        2 => out.push_str(&format!("{hours:02}")),
                        _ => out.push_str(&format!("{hours:02}:{minutes:02}")),
                    }
                }
                'K' => {
                    let rendered = render(value, &[Token::Field('z', 3)])?;
                    out.push_str(&rendered);
                }
                _ => unreachable!("tokenize only emits specifier characters"),
            },
        }
    }
    Ok(out)
}

fn push_number(out: &mut String, value: i64, width: usize) {
    out.push_str(&format!("{value:0width$}"));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> DateTime<FixedOffset> {
        DateTime::parse_from_rfc3339("2023-11-22T19:58:07.1234567-08:00").unwrap()
    }

    #[test]
    fn custom_formats() {
        let value = sample();
        assert_eq!(
            format(&value, "yyyy-MM-dd ddd HH:mm:ss").unwrap(),
            "2023-11-22 Wed 19:58:07"
        );
        assert_eq!(format(&value, "yyyy/MM/dd HH:mm:ss").unwrap(), "2023/11/22 19:58:07");
        assert_eq!(
            format(&value, "dddd d MMMM yy h:m tt").unwrap(),
            "Wednesday 22 November 23 7:58 PM"
        );
        assert_eq!(format(&value, "HH:mm:ss.fff zz").unwrap(), "19:58:07.123 -08");
        assert_eq!(format(&value, "'Day' d \\a\\t %H").unwrap(), "Day 22 at 19");
        assert_eq!(
            format(&DateTime::parse_from_rfc3339("2023-11-22T19:58:07Z").unwrap(), "ss.FFF").unwrap(),
            "07"
        );
    }

    #[test]
    fn standard_formats() {
        let value = sample();
        assert_eq!(format(&value, "O").unwrap(), "2023-11-22T19:58:07.1234567-08:00");
        assert_eq!(format(&value, "u").unwrap(), "2023-11-23 03:58:07Z");
        assert_eq!(format(&value, "R").unwrap(), "Thu, 23 Nov 2023 03:58:07 GMT");
        assert_eq!(format(&value, "d").unwrap(), "11/22/2023");
        assert!(format(&value, "U").is_err());
        assert!(format(&value, "'open").is_err());
        assert!(format(&value, "abc\\").is_err());
    }

    #[test]
    fn readable_formats() {
        assert!(is_readable_format("yyyy-MM-dd ddd HH:mm:ss"));
        assert!(is_readable_format("G"));
        assert!(is_readable_format(""));
        assert!(!is_readable_format("hello"));
        assert!(!is_readable_format("U"));
        assert!(!is_readable_format("'unterminated"));
    }
}
