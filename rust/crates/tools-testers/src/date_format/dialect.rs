//! Tokenizers of the format-string languages. Each splits a format string into parts: one token (or a run of
//! literal text) and the fields or literal text it writes.

use super::field::{Field, OffsetStyle, Pad};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    Literal(String),
    Field(Field),
    /// A token this tool does not render: the library rejects it, or it needs data a sample date with only a
    /// UTC offset does not have.
    Unsupported,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub source: String,
    pub items: Vec<Item>,
}

fn field(source: &str, field: Field) -> Part {
    Part {
        source: source.into(),
        items: vec![Item::Field(field)],
    }
}

fn unsupported(source: &str) -> Part {
    Part {
        source: source.into(),
        items: vec![Item::Unsupported],
    }
}

fn push_literal(parts: &mut Vec<Part>, source: &str, text: &str) {
    if let Some(Part {
        source: last_source,
        items,
    }) = parts.last_mut()
        && let [Item::Literal(last)] = items.as_mut_slice()
    {
        last_source.push_str(source);
        last.push_str(text);
        return;
    }
    parts.push(Part {
        source: source.into(),
        items: vec![Item::Literal(text.into())],
    });
}

fn composite(source: &str, expansion: Vec<Part>) -> Part {
    Part {
        source: source.into(),
        items: expansion.into_iter().flat_map(|part| part.items).collect(),
    }
}

fn run_length(chars: &[char], start: usize) -> usize {
    chars[start..].iter().take_while(|&&c| c == chars[start]).count()
}

fn pad(count: usize) -> Pad {
    if count >= 2 { Pad::Zero } else { Pad::None }
}

/// .NET custom date and time format strings with the invariant culture; a format of one character is a standard
/// format, expanded to its invariant-culture pattern (`R`, `r` and `u` show the date in UTC).
pub fn dotnet(format: &str) -> Vec<Part> {
    let chars: Vec<char> = format.chars().collect();
    if let [c] = chars.as_slice() {
        let pattern = match c {
            'd' => "MM/dd/yyyy",
            'D' => "dddd, dd MMMM yyyy",
            'f' => "dddd, dd MMMM yyyy HH:mm",
            'F' => "dddd, dd MMMM yyyy HH:mm:ss",
            'g' => "MM/dd/yyyy HH:mm",
            'G' => "MM/dd/yyyy HH:mm:ss",
            'M' | 'm' => "MMMM dd",
            'O' | 'o' => "yyyy'-'MM'-'dd'T'HH':'mm':'ss'.'fffffffzzz",
            'R' | 'r' => "ddd, dd MMM yyyy HH':'mm':'ss 'GMT'",
            's' => "yyyy'-'MM'-'dd'T'HH':'mm':'ss",
            't' => "HH:mm",
            'T' => "HH:mm:ss",
            'u' => "yyyy'-'MM'-'dd HH':'mm':'ss'Z'",
            'Y' | 'y' => "yyyy MMMM",
            _ => return vec![unsupported(format)],
        };
        return vec![composite(format, dotnet_custom(pattern))];
    }
    dotnet_custom(format)
}

fn dotnet_custom(format: &str) -> Vec<Part> {
    let chars: Vec<char> = format.chars().collect();
    let mut parts = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            '\'' | '"' => {
                let mut text = String::new();
                let mut j = i + 1;
                while j < chars.len() && chars[j] != c {
                    if chars[j] == '\\' && j + 1 < chars.len() {
                        j += 1;
                    }
                    text.push(chars[j]);
                    j += 1;
                }
                if j >= chars.len() {
                    parts.push(unsupported(&chars[i..].iter().collect::<String>()));
                    return parts;
                }
                push_literal(&mut parts, &chars[i..=j].iter().collect::<String>(), &text);
                i = j + 1;
            }
            '\\' if i + 1 < chars.len() => {
                push_literal(&mut parts, &format!("\\{}", chars[i + 1]), &chars[i + 1].to_string());
                i += 2;
            }
            '%' if i + 1 < chars.len() && chars[i + 1] != '%' => {
                let mut part = dotnet_specifier(chars[i + 1], 1);
                part.source.insert(0, '%');
                parts.push(part);
                i += 2;
            }
            'd' | 'f' | 'F' | 'g' | 'h' | 'H' | 'K' | 'm' | 'M' | 's' | 't' | 'y' | 'z' => {
                let count = run_length(&chars, i);
                parts.push(dotnet_specifier(c, count));
                i += count;
            }
            _ => {
                push_literal(&mut parts, &c.to_string(), &c.to_string());
                i += 1;
            }
        }
    }
    parts
}

fn dotnet_specifier(c: char, count: usize) -> Part {
    let source: String = std::iter::repeat_n(c, count).collect();
    let f = match (c, count) {
        ('d', 1) => Field::Day(Pad::None),
        ('d', 2) => Field::Day(Pad::Zero),
        ('d', 3) => Field::WeekdayShort,
        ('d', _) => Field::WeekdayLong,
        ('f', 1..=7) => Field::Fraction {
            digits: count as u8,
            trim: false,
        },
        ('F', 1..=7) => Field::Fraction {
            digits: count as u8,
            trim: true,
        },
        ('g', _) => Field::EraShort,
        ('h', _) => Field::Hour12(pad(count)),
        ('H', _) => Field::Hour24(pad(count)),
        ('K', _) => Field::Offset(OffsetStyle::Colon),
        ('m', _) => Field::Minute(pad(count)),
        ('M', 1) => Field::Month(Pad::None),
        ('M', 2) => Field::Month(Pad::Zero),
        ('M', 3) => Field::MonthShort,
        ('M', _) => Field::MonthLong,
        ('s', _) => Field::Second(pad(count)),
        ('t', 1) => Field::AmPmFirst,
        ('t', _) => Field::AmPmUpper,
        ('y', 1) => Field::Year2Unpadded,
        ('y', 2) => Field::Year2,
        ('y', _) => Field::Year {
            min_width: count.min(255) as u8,
        },
        ('z', 1) => Field::Offset(OffsetStyle::HoursUnpadded),
        ('z', 2) => Field::Offset(OffsetStyle::Hours),
        ('z', _) => Field::Offset(OffsetStyle::Colon),
        _ => return unsupported(&source),
    };
    field(&source, f)
}

/// `java.time.format.DateTimeFormatter.ofPattern(pattern, Locale.US)` applied to an `OffsetDateTime`.
pub fn java(format: &str) -> Vec<Part> {
    let chars: Vec<char> = format.chars().collect();
    let mut parts = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\'' {
            if chars.get(i + 1) == Some(&'\'') {
                push_literal(&mut parts, "''", "'");
                i += 2;
                continue;
            }
            let mut text = String::new();
            let mut j = i + 1;
            loop {
                match (chars.get(j), chars.get(j + 1)) {
                    (Some('\''), Some('\'')) => {
                        text.push('\'');
                        j += 2;
                    }
                    (Some('\''), _) => break,
                    (Some(&other), _) => {
                        text.push(other);
                        j += 1;
                    }
                    (None, _) => {
                        parts.push(unsupported(&chars[i..].iter().collect::<String>()));
                        return parts;
                    }
                }
            }
            push_literal(&mut parts, &chars[i..=j].iter().collect::<String>(), &text);
            i = j + 1;
        } else if c.is_ascii_alphabetic() {
            let count = run_length(&chars, i);
            parts.push(java_letter(c, count));
            i += count;
        } else if matches!(c, '[' | ']') {
            parts.push(Part {
                source: c.to_string(),
                items: Vec::new(),
            });
            i += 1;
        } else if matches!(c, '{' | '}' | '#') {
            parts.push(unsupported(&c.to_string()));
            i += 1;
        } else {
            push_literal(&mut parts, &c.to_string(), &c.to_string());
            i += 1;
        }
    }
    parts
}

fn java_letter(c: char, count: usize) -> Part {
    let source: String = std::iter::repeat_n(c, count).collect();
    let small = |pad_field: fn(Pad) -> Field| match count {
        1 => Some(pad_field(Pad::None)),
        2 => Some(pad_field(Pad::Zero)),
        _ => None,
    };
    let f = match (c, count) {
        ('G', 1..=3) => Some(Field::EraShort),
        ('G', 4) => Some(Field::EraLong),
        ('G', 5) => Some(Field::EraNarrow),
        ('u' | 'y', 2) => Some(Field::Year2),
        ('u' | 'y', 1..=19) => Some(Field::Year { min_width: count as u8 }),
        ('Y', 2) => Some(Field::LocaleWeekYear2),
        ('Y', 1 | 3 | 4) => Some(Field::LocaleWeekYear),
        ('Q' | 'q', 1) => Some(Field::Quarter(Pad::None)),
        ('Q' | 'q', 2) => Some(Field::Quarter(Pad::Zero)),
        ('Q' | 'q', 3) => Some(Field::QuarterShort),
        ('Q' | 'q', 4) => Some(Field::QuarterLong),
        ('Q' | 'q', 5) => Some(Field::Quarter(Pad::None)),
        ('M' | 'L', 3) => Some(Field::MonthShort),
        ('M' | 'L', 4) => Some(Field::MonthLong),
        ('M' | 'L', 5) => Some(Field::MonthNarrow),
        ('M' | 'L', _) => small(Field::Month),
        ('w', _) => small(Field::LocaleWeek),
        ('d', _) => small(Field::Day),
        ('D', 1..=3) => Some(Field::DayOfYear { width: count as u8 }),
        ('E', 1..=3) => Some(Field::WeekdayShort),
        ('E', 4) => Some(Field::WeekdayLong),
        ('E', 5) => Some(Field::WeekdayNarrow),
        ('a', 1) => Some(Field::AmPmUpper),
        ('h', _) => small(Field::Hour12),
        ('K', _) => small(Field::Hour0To11),
        ('k', _) => small(Field::Hour1To24),
        ('H', _) => small(Field::Hour24),
        ('m', _) => small(Field::Minute),
        ('s', _) => small(Field::Second),
        ('S', 1..=9) => Some(Field::Fraction {
            digits: count as u8,
            trim: false,
        }),
        ('n', 1) => Some(Field::NanoOfSecond),
        ('O', 1) => Some(Field::Offset(OffsetStyle::GmtShort)),
        ('O', 4) => Some(Field::Offset(OffsetStyle::GmtLong)),
        ('X', 1) => Some(Field::OffsetZ(OffsetStyle::HoursMinutesIfAny)),
        ('X', 2) => Some(Field::OffsetZ(OffsetStyle::Basic)),
        ('X', 3) => Some(Field::OffsetZ(OffsetStyle::Colon)),
        ('x', 1) => Some(Field::Offset(OffsetStyle::HoursMinutesIfAny)),
        ('x', 2) => Some(Field::Offset(OffsetStyle::Basic)),
        ('x', 3) => Some(Field::Offset(OffsetStyle::Colon)),
        ('Z', 1..=3) => Some(Field::Offset(OffsetStyle::Basic)),
        ('Z', 4) => Some(Field::Offset(OffsetStyle::GmtLong)),
        ('Z', 5) => Some(Field::OffsetZ(OffsetStyle::Colon)),
        _ => None,
    };
    match f {
        Some(f) => field(&source, f),
        None => unsupported(&source),
    }
}

/// `strftime` as Python's `datetime.strftime` passes it to the C library of glibc or macOS, in the C locale.
/// `%-x` (no padding) is a glibc and BSD extension, `%f` and `%:z` are Python's own.
pub fn strftime(format: &str) -> Vec<Part> {
    let chars: Vec<char> = format.chars().collect();
    let mut parts = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] != '%' || i + 1 >= chars.len() {
            push_literal(&mut parts, &chars[i].to_string(), &chars[i].to_string());
            i += 1;
            continue;
        }
        let flag = matches!(chars[i + 1], '-' | ':').then_some(chars[i + 1]);
        let index = i + 1 + usize::from(flag.is_some());
        let Some(&conversion) = chars.get(index) else {
            parts.push(unsupported(&chars[i..].iter().collect::<String>()));
            break;
        };
        let source: String = chars[i..=index].iter().collect();
        i = index + 1;
        let unpadded = flag == Some('-');
        let pad_or = |pad: Pad| if unpadded { Pad::None } else { pad };
        let f = match (conversion, flag) {
            ('%', None) => {
                push_literal(&mut parts, &source, "%");
                continue;
            }
            ('n', None) => {
                push_literal(&mut parts, &source, "\n");
                continue;
            }
            ('t', None) => {
                push_literal(&mut parts, &source, "\t");
                continue;
            }
            ('c' | 'x' | 'X' | 'D' | 'F' | 'T' | 'R' | 'r', None) => {
                let pattern = match conversion {
                    'c' => "%a %b %e %H:%M:%S %Y",
                    'x' | 'D' => "%m/%d/%y",
                    'F' => "%Y-%m-%d",
                    'R' => "%H:%M",
                    'r' => "%I:%M:%S %p",
                    _ => "%H:%M:%S",
                };
                parts.push(composite(&source, strftime(pattern)));
                continue;
            }
            ('z', Some(':')) => Some(Field::Offset(OffsetStyle::Colon)),
            (_, Some(':')) => None,
            ('a', None) => Some(Field::WeekdayShort),
            ('A', None) => Some(Field::WeekdayLong),
            ('w', None) => Some(Field::WeekdaySunday0),
            ('u', None) => Some(Field::WeekdayMonday1),
            ('d', _) => Some(Field::Day(pad_or(Pad::Zero))),
            ('e', _) => Some(Field::Day(pad_or(Pad::Space))),
            ('b' | 'h', None) => Some(Field::MonthShort),
            ('B', None) => Some(Field::MonthLong),
            ('m', _) => Some(Field::Month(pad_or(Pad::Zero))),
            ('y', None) => Some(Field::Year2),
            ('Y', None) => Some(Field::Year { min_width: 4 }),
            ('C', None) => Some(Field::Century),
            ('G', None) => Some(Field::IsoWeekYear),
            ('g', None) => Some(Field::IsoWeekYear2),
            ('V', _) => Some(Field::IsoWeek(pad_or(Pad::Zero))),
            ('U', None) => Some(Field::WeekOfYearSunday),
            ('W', None) => Some(Field::WeekOfYearMonday),
            ('j', None) => Some(Field::DayOfYear { width: 3 }),
            ('j', Some('-')) => Some(Field::DayOfYear { width: 1 }),
            ('H', _) => Some(Field::Hour24(pad_or(Pad::Zero))),
            ('k', _) => Some(Field::Hour24(pad_or(Pad::Space))),
            ('I', _) => Some(Field::Hour12(pad_or(Pad::Zero))),
            ('l', _) => Some(Field::Hour12(pad_or(Pad::Space))),
            ('M', _) => Some(Field::Minute(pad_or(Pad::Zero))),
            ('S', _) => Some(Field::Second(pad_or(Pad::Zero))),
            ('f', None) => Some(Field::Fraction { digits: 6, trim: false }),
            ('p', None) => Some(Field::AmPmUpper),
            ('z', None) => Some(Field::Offset(OffsetStyle::Basic)),
            ('Z', None) => Some(Field::ZoneName),
            ('s', None) => Some(Field::UnixSeconds),
            _ => None,
        };
        parts.push(match f {
            Some(f) => field(&source, f),
            None => unsupported(&source),
        });
    }
    parts
}

const MOMENT_TOKENS: &[&str] = &[
    "Hmmss",
    "Hmm",
    "hmmss",
    "hmm",
    "Mo",
    "MMMM",
    "MMM",
    "MM",
    "M",
    "Do",
    "DDDo",
    "DDDD",
    "DDD",
    "DD",
    "D",
    "dddd",
    "ddd",
    "dd",
    "do",
    "d",
    "wo",
    "ww",
    "w",
    "Wo",
    "WW",
    "W",
    "Qo",
    "Q",
    "NNNNN",
    "NNNN",
    "NNN",
    "NN",
    "N",
    "YYYYYY",
    "YYYYY",
    "YYYY",
    "YY",
    "yyyy",
    "yyy",
    "yy",
    "yo",
    "y",
    "ggggg",
    "gggg",
    "gg",
    "GGGGG",
    "GGGG",
    "GG",
    "e",
    "E",
    "a",
    "A",
    "hh",
    "h",
    "HH",
    "H",
    "kk",
    "k",
    "mm",
    "m",
    "ss",
    "s",
    "SSSSSSSSS",
    "SSSSSSSS",
    "SSSSSSS",
    "SSSSSS",
    "SSSSS",
    "SSSS",
    "SSS",
    "SS",
    "S",
    "x",
    "X",
    "zz",
    "z",
    "ZZ",
    "Z",
    "Y",
];

const MOMENT_LONG_FORMATS: &[(&str, &str)] = &[
    ("LTS", "h:mm:ss A"),
    ("LT", "h:mm A"),
    ("LLLL", "dddd, MMMM D, YYYY h:mm A"),
    ("LLL", "MMMM D, YYYY h:mm A"),
    ("LL", "MMMM D, YYYY"),
    ("L", "MM/DD/YYYY"),
    ("llll", "ddd, MMM D, YYYY h:mm A"),
    ("lll", "MMM D, YYYY h:mm A"),
    ("ll", "MMM D, YYYY"),
    ("l", "M/D/YYYY"),
];

fn bracket_literal(rest: &str, allow_empty: bool) -> Option<(usize, &str)> {
    let inner = rest.strip_prefix('[')?;
    let end = inner.find(']')?;
    let text = &inner[..end];
    (!text.contains('[') && (allow_empty || !text.is_empty())).then_some((end + 2, text))
}

/// Moment.js `format()` with the `en` locale.
pub fn moment(format: &str) -> Vec<Part> {
    let mut parts = Vec::new();
    let mut rest = format;
    while let Some(c) = rest.chars().next() {
        if let Some((length, text)) = bracket_literal(rest, true) {
            push_literal(&mut parts, &rest[..length], text);
            rest = &rest[length..];
            continue;
        }
        if let Some((token, pattern)) = MOMENT_LONG_FORMATS.iter().find(|(token, _)| rest.starts_with(token)) {
            parts.push(composite(token, moment(pattern)));
            rest = &rest[token.len()..];
            continue;
        }
        let escaped = c == '\\';
        let body = if escaped { &rest[1..] } else { rest };
        let token = MOMENT_TOKENS
            .iter()
            .find(|token| body.starts_with(**token))
            .copied()
            .unwrap_or_else(|| body.chars().next().map_or("", |c| &body[..c.len_utf8()]));
        let length = token.len() + usize::from(escaped);
        if escaped || !MOMENT_TOKENS.contains(&token) {
            push_literal(&mut parts, &rest[..length], token);
        } else {
            parts.push(moment_token(token));
        }
        rest = &rest[length.max(1)..];
    }
    parts
}

fn moment_token(token: &str) -> Part {
    let f = match token {
        "M" => Field::Month(Pad::None),
        "MM" => Field::Month(Pad::Zero),
        "MMM" => Field::MonthShort,
        "MMMM" => Field::MonthLong,
        "Mo" => Field::MonthOrdinal,
        "D" => Field::Day(Pad::None),
        "DD" => Field::Day(Pad::Zero),
        "Do" => Field::DayOrdinal,
        "DDD" => Field::DayOfYear { width: 1 },
        "DDDD" => Field::DayOfYear { width: 3 },
        "DDDo" => Field::DayOfYearOrdinal,
        "d" | "e" => Field::WeekdaySunday0,
        "do" => Field::WeekdayOrdinal,
        "dd" => Field::WeekdayMin,
        "ddd" => Field::WeekdayShort,
        "dddd" => Field::WeekdayLong,
        "E" => Field::WeekdayMonday1,
        "w" => Field::LocaleWeek(Pad::None),
        "ww" => Field::LocaleWeek(Pad::Zero),
        "W" => Field::IsoWeek(Pad::None),
        "WW" => Field::IsoWeek(Pad::Zero),
        "Q" => Field::Quarter(Pad::None),
        "Qo" => Field::QuarterOrdinal,
        "N" | "NN" | "NNN" | "NNNNN" => Field::EraShort,
        "NNNN" => Field::EraLong,
        "Y" | "YYYY" => Field::Year { min_width: 4 },
        "YY" => Field::Year2,
        "YYYYY" => Field::Year { min_width: 5 },
        "y" => Field::Year { min_width: 1 },
        "yy" => Field::Year { min_width: 2 },
        "yyy" => Field::Year { min_width: 3 },
        "yyyy" => Field::Year { min_width: 4 },
        "gg" => Field::LocaleWeekYear2,
        "gggg" => Field::LocaleWeekYear,
        "GG" => Field::IsoWeekYear2,
        "GGGG" => Field::IsoWeekYear,
        "a" => Field::AmPmLower,
        "A" => Field::AmPmUpper,
        "H" => Field::Hour24(Pad::None),
        "HH" => Field::Hour24(Pad::Zero),
        "h" => Field::Hour12(Pad::None),
        "hh" => Field::Hour12(Pad::Zero),
        "k" => Field::Hour1To24(Pad::None),
        "kk" => Field::Hour1To24(Pad::Zero),
        "m" => Field::Minute(Pad::None),
        "mm" => Field::Minute(Pad::Zero),
        "s" => Field::Second(Pad::None),
        "ss" => Field::Second(Pad::Zero),
        "x" => Field::UnixMilliseconds,
        "X" => Field::UnixSeconds,
        "z" | "zz" => Field::ZoneName,
        "Z" => Field::Offset(OffsetStyle::Colon),
        "ZZ" => Field::Offset(OffsetStyle::Basic),
        "Hmm" | "Hmmss" | "hmm" | "hmmss" => {
            let hour = if token.starts_with('H') {
                Field::Hour24(Pad::None)
            } else {
                Field::Hour12(Pad::None)
            };
            let mut items = vec![Item::Field(hour), Item::Field(Field::Minute(Pad::Zero))];
            if token.ends_with("ss") {
                items.push(Item::Field(Field::Second(Pad::Zero)));
            }
            return Part {
                source: token.into(),
                items,
            };
        }
        _ if token.starts_with('S') => Field::Fraction {
            digits: token.len() as u8,
            trim: false,
        },
        _ => return unsupported(token),
    };
    field(token, f)
}

/// Day.js `format()` without plugins, `en` locale. Tokens it matches but does not know (`Y`, `YYY`) print the
/// UTC offset without a colon, as Day.js 1.11 does.
pub fn dayjs(format: &str) -> Vec<Part> {
    let mut parts = Vec::new();
    let mut rest = format;
    while let Some(c) = rest.chars().next() {
        if let Some((length, text)) = bracket_literal(rest, false) {
            push_literal(&mut parts, &rest[..length], text);
            rest = &rest[length..];
            continue;
        }
        let max = match c {
            'Y' | 'M' | 'd' => 4,
            'D' | 'H' | 'h' | 'm' | 's' | 'Z' => 2,
            'a' | 'A' => 1,
            'S' if rest.starts_with("SSS") => 3,
            _ => 0,
        };
        let count = rest.chars().take_while(|&x| x == c).count().min(max);
        if count == 0 {
            push_literal(&mut parts, &rest[..c.len_utf8()], &rest[..c.len_utf8()]);
            rest = &rest[c.len_utf8()..];
            continue;
        }
        let token = &rest[..count];
        let f = match token {
            "YY" => Field::Year2,
            "YYYY" => Field::Year { min_width: 4 },
            "Y" | "YYY" | "ZZ" => Field::Offset(OffsetStyle::Basic),
            "Z" => Field::Offset(OffsetStyle::Colon),
            "SSS" => Field::Fraction { digits: 3, trim: false },
            _ => match moment_token(token).items.as_slice() {
                [Item::Field(f)] => *f,
                _ => unreachable!("Day.js tokens are Moment tokens"),
            },
        };
        parts.push(field(token, f));
        rest = &rest[count..];
    }
    parts
}

/// Go's `time.Time.Format` layout, after the reference time `Mon Jan 2 15:04:05 MST 2006`.
pub fn go(layout: &str) -> Vec<Part> {
    let mut parts = Vec::new();
    let mut rest = layout;
    while let Some(c) = rest.chars().next() {
        let starts_lower = |s: &str| s.chars().next().is_some_and(|c| c.is_ascii_lowercase());
        let matched: Option<(usize, Vec<Item>)> = match c {
            'J' if rest.starts_with("January") => Some((7, vec![Item::Field(Field::MonthLong)])),
            'J' if rest.starts_with("Jan") && !starts_lower(&rest[3..]) => {
                Some((3, vec![Item::Field(Field::MonthShort)]))
            }
            'M' if rest.starts_with("Monday") => Some((6, vec![Item::Field(Field::WeekdayLong)])),
            'M' if rest.starts_with("Mon") && !starts_lower(&rest[3..]) => {
                Some((3, vec![Item::Field(Field::WeekdayShort)]))
            }
            'M' if rest.starts_with("MST") => Some((3, vec![Item::Field(Field::ZoneName)])),
            '0' => match rest.as_bytes().get(1) {
                Some(b'1') => Some((2, vec![Item::Field(Field::Month(Pad::Zero))])),
                Some(b'2') => Some((2, vec![Item::Field(Field::Day(Pad::Zero))])),
                Some(b'3') => Some((2, vec![Item::Field(Field::Hour12(Pad::Zero))])),
                Some(b'4') => Some((2, vec![Item::Field(Field::Minute(Pad::Zero))])),
                Some(b'5') => Some((2, vec![Item::Field(Field::Second(Pad::Zero))])),
                Some(b'6') => Some((2, vec![Item::Field(Field::Year2)])),
                Some(b'0') if rest[2..].starts_with('2') => Some((3, vec![Item::Field(Field::DayOfYear { width: 3 })])),
                _ => None,
            },
            '1' if rest.starts_with("15") => Some((2, vec![Item::Field(Field::Hour24(Pad::Zero))])),
            '1' => Some((1, vec![Item::Field(Field::Month(Pad::None))])),
            '2' if rest.starts_with("2006") => Some((4, vec![Item::Field(Field::Year { min_width: 4 })])),
            '2' => Some((1, vec![Item::Field(Field::Day(Pad::None))])),
            '_' if rest.starts_with("_2006") => Some((
                5,
                vec![Item::Literal("_".into()), Item::Field(Field::Year { min_width: 4 })],
            )),
            '_' if rest.starts_with("__2") => Some((3, vec![Item::Unsupported])),
            '_' if rest.starts_with("_2") => Some((2, vec![Item::Field(Field::Day(Pad::Space))])),
            '3' => Some((1, vec![Item::Field(Field::Hour12(Pad::None))])),
            '4' => Some((1, vec![Item::Field(Field::Minute(Pad::None))])),
            '5' => Some((1, vec![Item::Field(Field::Second(Pad::None))])),
            'P' if rest.starts_with("PM") => Some((2, vec![Item::Field(Field::AmPmUpper)])),
            'p' if rest.starts_with("pm") => Some((2, vec![Item::Field(Field::AmPmLower)])),
            '-' | 'Z' => {
                let zulu = c == 'Z';
                let body = &rest[1..];
                let with_seconds = ["070000", "07:00:00"].iter().find(|p| body.starts_with(**p));
                let style = [
                    ("0700", OffsetStyle::Basic),
                    ("07:00", OffsetStyle::Colon),
                    ("07", OffsetStyle::Hours),
                ]
                .into_iter()
                .find(|(pattern, _)| body.starts_with(pattern));
                match (with_seconds, style) {
                    (Some(pattern), _) => Some((1 + pattern.len(), vec![Item::Unsupported])),
                    (None, Some((pattern, style))) => {
                        let f = if zulu {
                            Field::OffsetZ(style)
                        } else {
                            Field::Offset(style)
                        };
                        Some((1 + pattern.len(), vec![Item::Field(f)]))
                    }
                    _ => None,
                }
            }
            '.' | ',' => {
                let digit = rest.as_bytes().get(1).copied().filter(|d| matches!(d, b'0' | b'9'));
                digit.and_then(|digit| {
                    let count = rest.as_bytes()[1..].iter().take_while(|&&b| b == digit).count();
                    let next_is_digit = rest.as_bytes().get(1 + count).is_some_and(u8::is_ascii_digit);
                    (!next_is_digit).then(|| {
                        let fraction = Field::Fraction {
                            digits: count.min(9) as u8,
                            trim: digit == b'9',
                        };
                        (1 + count, vec![Item::Literal(c.to_string()), Item::Field(fraction)])
                    })
                })
            }
            _ => None,
        };
        match matched {
            Some((length, items)) => {
                parts.push(Part {
                    source: rest[..length].into(),
                    items,
                });
                rest = &rest[length..];
            }
            None => {
                push_literal(&mut parts, &rest[..c.len_utf8()], &rest[..c.len_utf8()]);
                rest = &rest[c.len_utf8()..];
            }
        }
    }
    parts
}
