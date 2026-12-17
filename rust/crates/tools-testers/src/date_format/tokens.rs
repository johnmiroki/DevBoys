//! Writing fields back as the tokens of another format-string language.

use super::Dialect;
use super::dialect::Item;
use super::field::{Field, OffsetStyle, Pad};

fn repeat(c: char, count: u8) -> String {
    std::iter::repeat_n(c, usize::from(count)).collect()
}

/// The token of `dialect` for `field`. A full year counts as the same field whatever its minimum width up to 4.
pub fn token(field: Field, dialect: Dialect) -> Option<String> {
    use Dialect::*;
    use Field::*;
    use OffsetStyle::*;
    let fixed = |tokens: [&str; 6]| {
        let index = match dialect {
            DotNet => 0,
            Java => 1,
            Strftime => 2,
            Moment => 3,
            Dayjs => 4,
            Go => 5,
        };
        Some(tokens[index]).filter(|token| !token.is_empty()).map(str::to_owned)
    };
    match field {
        EraShort => fixed(["g", "G", "", "N", "", ""]),
        EraLong => fixed(["", "GGGG", "", "NNNN", "", ""]),
        EraNarrow => fixed(["", "GGGGG", "", "", "", ""]),
        Year { min_width } => match (dialect, min_width) {
            (DotNet, 0..=4) => Some("yyyy".into()),
            (DotNet, width) => Some(repeat('y', width)),
            (Java, 2) => Some("yyyy".into()),
            (Java, width) => Some(repeat('y', width)),
            (Moment, 5) => Some("YYYYY".into()),
            (_, 0..=4) => fixed(["", "", "%Y", "YYYY", "YYYY", "2006"]),
            _ => None,
        },
        Year2 => fixed(["yy", "yy", "%y", "YY", "YY", "06"]),
        Year2Unpadded => fixed(["%y", "", "", "", "", ""]),
        Century => fixed(["", "", "%C", "", "", ""]),
        IsoWeekYear => fixed(["", "", "%G", "GGGG", "", ""]),
        IsoWeekYear2 => fixed(["", "", "%g", "GG", "", ""]),
        IsoWeek(Pad::Zero) => fixed(["", "", "%V", "WW", "", ""]),
        IsoWeek(_) => fixed(["", "", "%-V", "W", "", ""]),
        LocaleWeekYear => fixed(["", "YYYY", "", "gggg", "", ""]),
        LocaleWeekYear2 => fixed(["", "YY", "", "gg", "", ""]),
        LocaleWeek(Pad::Zero) => fixed(["", "ww", "", "ww", "", ""]),
        LocaleWeek(_) => fixed(["", "w", "", "w", "", ""]),
        WeekOfYearSunday => fixed(["", "", "%U", "", "", ""]),
        WeekOfYearMonday => fixed(["", "", "%W", "", "", ""]),
        Quarter(Pad::Zero) => fixed(["", "QQ", "", "", "", ""]),
        Quarter(_) => fixed(["", "Q", "", "Q", "", ""]),
        QuarterShort => fixed(["", "QQQ", "", "", "", ""]),
        QuarterLong => fixed(["", "QQQQ", "", "", "", ""]),
        QuarterOrdinal => fixed(["", "", "", "Qo", "", ""]),
        Month(Pad::None) => fixed(["%M", "M", "%-m", "M", "M", "1"]),
        Month(Pad::Zero) => fixed(["MM", "MM", "%m", "MM", "MM", "01"]),
        Month(Pad::Space) => None,
        MonthShort => fixed(["MMM", "MMM", "%b", "MMM", "MMM", "Jan"]),
        MonthLong => fixed(["MMMM", "MMMM", "%B", "MMMM", "MMMM", "January"]),
        MonthNarrow => fixed(["", "MMMMM", "", "", "", ""]),
        MonthOrdinal => fixed(["", "", "", "Mo", "", ""]),
        Day(Pad::None) => fixed(["%d", "d", "%-d", "D", "D", "2"]),
        Day(Pad::Zero) => fixed(["dd", "dd", "%d", "DD", "DD", "02"]),
        Day(Pad::Space) => fixed(["", "", "%e", "", "", "_2"]),
        DayOrdinal => fixed(["", "", "", "Do", "", ""]),
        DayOfYear { width: 3 } => fixed(["", "DDD", "%j", "DDDD", "", "002"]),
        DayOfYear { width: 1 } => fixed(["", "D", "%-j", "DDD", "", ""]),
        DayOfYear { .. } => fixed(["", "DD", "", "", "", ""]),
        DayOfYearOrdinal => fixed(["", "", "", "DDDo", "", ""]),
        WeekdayShort => fixed(["ddd", "EEE", "%a", "ddd", "ddd", "Mon"]),
        WeekdayLong => fixed(["dddd", "EEEE", "%A", "dddd", "dddd", "Monday"]),
        WeekdayMin => fixed(["", "", "", "dd", "dd", ""]),
        WeekdayNarrow => fixed(["", "EEEEE", "", "", "", ""]),
        WeekdaySunday0 => fixed(["", "", "%w", "d", "d", ""]),
        WeekdayMonday1 => fixed(["", "", "%u", "E", "", ""]),
        WeekdayOrdinal => fixed(["", "", "", "do", "", ""]),
        Hour24(Pad::None) => fixed(["%H", "H", "%-H", "H", "H", ""]),
        Hour24(Pad::Zero) => fixed(["HH", "HH", "%H", "HH", "HH", "15"]),
        Hour24(Pad::Space) => fixed(["", "", "%k", "", "", ""]),
        Hour12(Pad::None) => fixed(["%h", "h", "%-I", "h", "h", "3"]),
        Hour12(Pad::Zero) => fixed(["hh", "hh", "%I", "hh", "hh", "03"]),
        Hour12(Pad::Space) => fixed(["", "", "%l", "", "", ""]),
        Hour1To24(Pad::Zero) => fixed(["", "kk", "", "kk", "", ""]),
        Hour1To24(_) => fixed(["", "k", "", "k", "", ""]),
        Hour0To11(Pad::Zero) => fixed(["", "KK", "", "", "", ""]),
        Hour0To11(_) => fixed(["", "K", "", "", "", ""]),
        Minute(Pad::Zero) => fixed(["mm", "mm", "%M", "mm", "mm", "04"]),
        Minute(_) => fixed(["%m", "m", "%-M", "m", "m", "4"]),
        Second(Pad::Zero) => fixed(["ss", "ss", "%S", "ss", "ss", "05"]),
        Second(_) => fixed(["%s", "s", "%-S", "s", "s", "5"]),
        Fraction { digits, trim } => match (dialect, trim) {
            (DotNet, false) if digits <= 7 => Some(repeat('f', digits)),
            (DotNet, true) if digits <= 7 => Some(repeat('F', digits)),
            (Java | Moment, false) => Some(repeat('S', digits)),
            (Strftime, false) if digits == 6 => Some("%f".into()),
            (Dayjs, false) if digits == 3 => Some("SSS".into()),
            (Go, false) => Some(repeat('0', digits)),
            (Go, true) => Some(repeat('9', digits)),
            _ => None,
        },
        NanoOfSecond => fixed(["", "n", "", "", "", ""]),
        AmPmUpper => fixed(["tt", "a", "%p", "A", "A", "PM"]),
        AmPmLower => fixed(["", "", "", "a", "a", "pm"]),
        AmPmFirst => fixed(["%t", "", "", "", "", ""]),
        Offset(Colon) => fixed(["zzz", "xxx", "%:z", "Z", "Z", "-07:00"]),
        Offset(Basic) => fixed(["", "xx", "%z", "ZZ", "ZZ", "-0700"]),
        Offset(Hours) => fixed(["zz", "", "", "", "", "-07"]),
        Offset(HoursMinutesIfAny) => fixed(["", "x", "", "", "", ""]),
        Offset(HoursUnpadded) => fixed(["%z", "", "", "", "", ""]),
        Offset(GmtShort) => fixed(["", "O", "", "", "", ""]),
        Offset(GmtLong) => fixed(["", "OOOO", "", "", "", ""]),
        OffsetZ(Colon) => fixed(["", "XXX", "", "", "", "Z07:00"]),
        OffsetZ(Basic) => fixed(["", "XX", "", "", "", "Z0700"]),
        OffsetZ(Hours) => fixed(["", "", "", "", "", "Z07"]),
        OffsetZ(HoursMinutesIfAny) => fixed(["", "X", "", "", "", ""]),
        OffsetZ(_) => None,
        ZoneName => fixed(["", "", "%Z", "z", "", "MST"]),
        UnixSeconds => fixed(["", "", "%s", "X", "", ""]),
        UnixMilliseconds => fixed(["", "", "", "x", "", ""]),
    }
}

/// Literal text written so that `dialect` copies it as is, or `None` when the dialect has no way to quote it.
/// Only the span from the first to the last character that needs quoting is quoted.
pub fn literal(text: &str, dialect: Dialect) -> Option<String> {
    let needs_quote = |c: char| match dialect {
        Dialect::DotNet => !(c.is_ascii_digit() || " -,.:/".contains(c)),
        Dialect::Java => c.is_ascii_alphabetic() || "'[]{}#".contains(c),
        Dialect::Moment | Dialect::Dayjs => c.is_ascii_alphabetic() || "[]\\".contains(c),
        Dialect::Strftime | Dialect::Go => false,
    };
    match dialect {
        Dialect::Strftime => return Some(text.replace('%', "%%")),
        Dialect::Go => return Some(text.into()),
        _ => {}
    }
    let (Some(first), Some(last)) = (text.find(needs_quote), text.rfind(needs_quote)) else {
        return Some(text.into());
    };
    let last = last + text[last..].chars().next().map_or(0, char::len_utf8);
    let (prefix, middle, suffix) = (&text[..first], &text[first..last], &text[last..]);
    let quoted = match dialect {
        Dialect::DotNet => format!("'{}'", middle.replace('\\', "\\\\").replace('\'', "\\'")),
        Dialect::Java => format!("'{}'", middle.replace('\'', "''")),
        _ if middle.contains(['[', ']']) => return None,
        _ => format!("[{middle}]"),
    };
    Some(format!("{prefix}{quoted}{suffix}"))
}

/// Writes `items` as a format string of `dialect`. Fails with the fields it has no token for, or with no field
/// when the result would read back differently (Go cannot quote literal text that looks like a token).
pub fn write(items: &[Item], dialect: Dialect) -> Result<String, Vec<Field>> {
    let mut out = String::new();
    let mut missing = Vec::new();
    let mut literal_run = String::new();
    let flush = |out: &mut String, run: &mut String| -> bool {
        if run.is_empty() {
            return true;
        }
        let written = literal(run, dialect);
        run.clear();
        written.map(|text| out.push_str(&text)).is_some()
    };
    let mut quotable = true;
    for item in items {
        match item {
            Item::Literal(text) => literal_run.push_str(text),
            Item::Field(field) => {
                quotable &= flush(&mut out, &mut literal_run);
                match token(*field, dialect) {
                    Some(token) => out.push_str(&token),
                    None if !missing.contains(field) => missing.push(*field),
                    None => {}
                }
            }
            Item::Unsupported => {}
        }
    }
    quotable &= flush(&mut out, &mut literal_run);
    if !missing.is_empty() || !quotable {
        return Err(missing);
    }
    let wanted = normalize(items);
    let read_back = normalize(
        &super::parse(&out, dialect)
            .into_iter()
            .flat_map(|part| part.items)
            .collect::<Vec<_>>(),
    );
    if read_back == wanted { Ok(out) } else { Err(Vec::new()) }
}

/// Merges adjacent literals and drops unsupported items, so two item lists can be compared.
fn normalize(items: &[Item]) -> Vec<Item> {
    let mut normalized: Vec<Item> = Vec::new();
    for item in items {
        match (item, normalized.last_mut()) {
            (Item::Unsupported, _) => {}
            (Item::Literal(text), Some(Item::Literal(last))) => last.push_str(text),
            (Item::Literal(text), _) if text.is_empty() => {}
            (Item::Field(Field::Year { min_width }), _) if *min_width <= 4 => {
                normalized.push(Item::Field(Field::Year { min_width: 4 }))
            }
            _ => normalized.push(item.clone()),
        }
    }
    normalized
}
