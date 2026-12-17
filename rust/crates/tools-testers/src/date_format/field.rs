use chrono::{DateTime, Datelike, FixedOffset, Timelike};

use super::Dialect;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pad {
    None,
    Zero,
    Space,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OffsetStyle {
    /// `+01:00`
    Colon,
    /// `+0100`
    Basic,
    /// `+01`, the hours only (.NET `zz`, Go `-07`).
    Hours,
    /// `+01`, or `+0130` when there are minutes (Java `x`, `X`).
    HoursMinutesIfAny,
    /// `+1` (.NET `z`).
    HoursUnpadded,
    /// `GMT+1` (Java `O`).
    GmtShort,
    /// `GMT+01:00` (Java `OOOO`, `ZZZZ`).
    GmtLong,
}

/// A date or time element that a format token stands for. Names are English, as in the invariant culture,
/// `Locale.US`, the C locale and the `en` locale of Moment and Day.js.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    EraShort,
    EraLong,
    EraNarrow,
    /// The full year, zero-padded to `min_width` digits.
    Year {
        min_width: u8,
    },
    /// The last two digits of the year.
    Year2,
    /// The year modulo 100 without padding (.NET `y`).
    Year2Unpadded,
    Century,
    IsoWeekYear,
    IsoWeekYear2,
    IsoWeek(Pad),
    /// Week-based year of `Locale.US` and Moment's `en`: weeks start on Sunday and week 1 holds January 1.
    LocaleWeekYear,
    LocaleWeekYear2,
    LocaleWeek(Pad),
    /// Week of the year, weeks starting on Sunday, days before the first Sunday in week 0 (`%U`).
    WeekOfYearSunday,
    /// Week of the year, weeks starting on Monday (`%W`).
    WeekOfYearMonday,
    Quarter(Pad),
    QuarterShort,
    QuarterLong,
    QuarterOrdinal,
    Month(Pad),
    MonthShort,
    MonthLong,
    MonthNarrow,
    MonthOrdinal,
    Day(Pad),
    DayOrdinal,
    /// Day of the year, padded to `width` digits.
    DayOfYear {
        width: u8,
    },
    DayOfYearOrdinal,
    WeekdayShort,
    WeekdayLong,
    WeekdayMin,
    WeekdayNarrow,
    /// 0 for Sunday to 6 for Saturday.
    WeekdaySunday0,
    /// 1 for Monday to 7 for Sunday.
    WeekdayMonday1,
    WeekdayOrdinal,
    Hour24(Pad),
    Hour12(Pad),
    /// 1 to 24 (Java and Moment `k`).
    Hour1To24(Pad),
    /// 0 to 11 (Java `K`).
    Hour0To11(Pad),
    Minute(Pad),
    Second(Pad),
    /// The first `digits` digits of the fraction of the second. With `trim`, trailing zeros are dropped, and
    /// when nothing is left the `.` or `,` written just before goes too (.NET `F`, Go `.999`).
    Fraction {
        digits: u8,
        trim: bool,
    },
    NanoOfSecond,
    AmPmUpper,
    AmPmLower,
    /// `A` or `P` (.NET `t`).
    AmPmFirst,
    Offset(OffsetStyle),
    /// As `Offset`, but `Z` for UTC.
    OffsetZ(OffsetStyle),
    ZoneName,
    UnixSeconds,
    UnixMilliseconds,
}

impl Field {
    /// Identifier of the element, looked up in the UI strings as `Field_<id>` with `detail` as `{0}`.
    pub fn id(self) -> &'static str {
        match self {
            Field::EraShort => "eraShort",
            Field::EraLong => "eraLong",
            Field::EraNarrow => "eraNarrow",
            Field::Year { .. } => "year",
            Field::Year2 => "year2",
            Field::Year2Unpadded => "year2Unpadded",
            Field::Century => "century",
            Field::IsoWeekYear => "isoWeekYear",
            Field::IsoWeekYear2 => "isoWeekYear2",
            Field::IsoWeek(pad) => padded("isoWeek", "isoWeekPadded", "isoWeek", pad),
            Field::LocaleWeekYear => "localeWeekYear",
            Field::LocaleWeekYear2 => "localeWeekYear2",
            Field::LocaleWeek(pad) => padded("localeWeek", "localeWeekPadded", "localeWeek", pad),
            Field::WeekOfYearSunday => "weekOfYearSunday",
            Field::WeekOfYearMonday => "weekOfYearMonday",
            Field::Quarter(pad) => padded("quarter", "quarterPadded", "quarter", pad),
            Field::QuarterShort => "quarterShort",
            Field::QuarterLong => "quarterLong",
            Field::QuarterOrdinal => "quarterOrdinal",
            Field::Month(pad) => padded("month", "monthPadded", "month", pad),
            Field::MonthShort => "monthShort",
            Field::MonthLong => "monthLong",
            Field::MonthNarrow => "monthNarrow",
            Field::MonthOrdinal => "monthOrdinal",
            Field::Day(pad) => padded("day", "dayPadded", "daySpacePadded", pad),
            Field::DayOrdinal => "dayOrdinal",
            Field::DayOfYear { .. } => "dayOfYear",
            Field::DayOfYearOrdinal => "dayOfYearOrdinal",
            Field::WeekdayShort => "weekdayShort",
            Field::WeekdayLong => "weekdayLong",
            Field::WeekdayMin => "weekdayMin",
            Field::WeekdayNarrow => "weekdayNarrow",
            Field::WeekdaySunday0 => "weekdaySunday0",
            Field::WeekdayMonday1 => "weekdayMonday1",
            Field::WeekdayOrdinal => "weekdayOrdinal",
            Field::Hour24(pad) => padded("hour24", "hour24Padded", "hour24SpacePadded", pad),
            Field::Hour12(pad) => padded("hour12", "hour12Padded", "hour12SpacePadded", pad),
            Field::Hour1To24(pad) => padded("hour1To24", "hour1To24Padded", "hour1To24", pad),
            Field::Hour0To11(pad) => padded("hour0To11", "hour0To11Padded", "hour0To11", pad),
            Field::Minute(pad) => padded("minute", "minutePadded", "minute", pad),
            Field::Second(pad) => padded("second", "secondPadded", "second", pad),
            Field::Fraction { trim: false, .. } => "fraction",
            Field::Fraction { trim: true, .. } => "fractionTrimmed",
            Field::NanoOfSecond => "nanoOfSecond",
            Field::AmPmUpper => "amPmUpper",
            Field::AmPmLower => "amPmLower",
            Field::AmPmFirst => "amPmFirst",
            Field::Offset(style) | Field::OffsetZ(style) => {
                let zulu = matches!(self, Field::OffsetZ(_));
                match (style, zulu) {
                    (OffsetStyle::Colon, false) => "offsetColon",
                    (OffsetStyle::Colon, true) => "offsetColonZ",
                    (OffsetStyle::Basic, false) => "offsetBasic",
                    (OffsetStyle::Basic, true) => "offsetBasicZ",
                    (OffsetStyle::Hours, false) => "offsetHours",
                    (OffsetStyle::Hours, true) => "offsetHoursZ",
                    (OffsetStyle::HoursMinutesIfAny, false) => "offsetHoursMinutes",
                    (OffsetStyle::HoursMinutesIfAny, true) => "offsetHoursMinutesZ",
                    (OffsetStyle::HoursUnpadded, _) => "offsetHoursUnpadded",
                    (OffsetStyle::GmtShort, _) => "offsetGmtShort",
                    (OffsetStyle::GmtLong, _) => "offsetGmtLong",
                }
            }
            Field::ZoneName => "zoneName",
            Field::UnixSeconds => "unixSeconds",
            Field::UnixMilliseconds => "unixMilliseconds",
        }
    }

    pub fn detail(self) -> Option<u8> {
        match self {
            Field::Year { min_width } => Some(min_width),
            Field::DayOfYear { width } => Some(width),
            Field::Fraction { digits, .. } => Some(digits),
            _ => None,
        }
    }

    pub fn render(self, date: &DateTime<FixedOffset>, dialect: Dialect) -> String {
        let hour12 = match date.hour() % 12 {
            0 => 12,
            h => h,
        };
        match self {
            Field::EraShort if dialect == Dialect::DotNet => if date.year() > 0 { "A.D." } else { "B.C." }.into(),
            Field::EraShort => if date.year() > 0 { "AD" } else { "BC" }.into(),
            Field::EraLong => if date.year() > 0 {
                "Anno Domini"
            } else {
                "Before Christ"
            }
            .into(),
            Field::EraNarrow => if date.year() > 0 { "A" } else { "B" }.into(),
            Field::Year { min_width } => format!("{:0width$}", date.year(), width = usize::from(min_width)),
            Field::Year2 => format!("{:02}", date.year().rem_euclid(100)),
            Field::Year2Unpadded => date.year().rem_euclid(100).to_string(),
            Field::Century => format!("{:02}", date.year().div_euclid(100)),
            Field::IsoWeekYear => format!("{:04}", date.iso_week().year()),
            Field::IsoWeekYear2 => format!("{:02}", date.iso_week().year().rem_euclid(100)),
            Field::IsoWeek(pad) => number(date.iso_week().week(), pad),
            Field::LocaleWeekYear => format!("{:04}", us_week(date).0),
            Field::LocaleWeekYear2 => format!("{:02}", us_week(date).0.rem_euclid(100)),
            Field::LocaleWeek(pad) => number(us_week(date).1, pad),
            Field::WeekOfYearSunday => {
                format!(
                    "{:02}",
                    (date.ordinal0() + 7 - date.weekday().num_days_from_sunday()) / 7
                )
            }
            Field::WeekOfYearMonday => {
                format!(
                    "{:02}",
                    (date.ordinal0() + 7 - date.weekday().num_days_from_monday()) / 7
                )
            }
            Field::Quarter(pad) => number(date.month0() / 3 + 1, pad),
            Field::QuarterShort => format!("Q{}", date.month0() / 3 + 1),
            Field::QuarterLong => format!("{} quarter", ordinal(date.month0() / 3 + 1)),
            Field::QuarterOrdinal => ordinal(date.month0() / 3 + 1),
            Field::Month(pad) => number(date.month(), pad),
            Field::MonthShort => MONTHS[date.month0() as usize][..3].into(),
            Field::MonthLong => MONTHS[date.month0() as usize].into(),
            Field::MonthNarrow => MONTHS[date.month0() as usize][..1].into(),
            Field::MonthOrdinal => ordinal(date.month()),
            Field::Day(pad) => number(date.day(), pad),
            Field::DayOrdinal => ordinal(date.day()),
            Field::DayOfYear { width } => format!("{:0width$}", date.ordinal(), width = usize::from(width)),
            Field::DayOfYearOrdinal => ordinal(date.ordinal()),
            Field::WeekdayShort => WEEKDAYS[weekday(date)][..3].into(),
            Field::WeekdayLong => WEEKDAYS[weekday(date)].into(),
            Field::WeekdayMin => WEEKDAYS[weekday(date)][..2].into(),
            Field::WeekdayNarrow => WEEKDAYS[weekday(date)][..1].into(),
            Field::WeekdaySunday0 => date.weekday().num_days_from_sunday().to_string(),
            Field::WeekdayMonday1 => date.weekday().number_from_monday().to_string(),
            Field::WeekdayOrdinal => ordinal(date.weekday().num_days_from_sunday()),
            Field::Hour24(pad) => number(date.hour(), pad),
            Field::Hour12(pad) => number(hour12, pad),
            Field::Hour1To24(pad) => number(if date.hour() == 0 { 24 } else { date.hour() }, pad),
            Field::Hour0To11(pad) => number(date.hour() % 12, pad),
            Field::Minute(pad) => number(date.minute(), pad),
            Field::Second(pad) => number(date.second(), pad),
            Field::Fraction { digits, trim } => {
                let precision = 10u32.pow(9 - dialect.fraction_digits());
                let nanos = date.nanosecond().min(999_999_999) / precision * precision;
                let mut fraction = format!("{nanos:09}");
                fraction.truncate(usize::from(digits).min(9));
                while fraction.len() < usize::from(digits) {
                    fraction.push('0');
                }
                if trim {
                    fraction.truncate(fraction.trim_end_matches('0').len());
                }
                fraction
            }
            Field::NanoOfSecond => date.nanosecond().min(999_999_999).to_string(),
            Field::AmPmUpper => am_pm(date).into(),
            Field::AmPmLower => am_pm(date).to_lowercase(),
            Field::AmPmFirst => am_pm(date)[..1].into(),
            Field::Offset(style) => offset(date.offset().local_minus_utc(), style),
            Field::OffsetZ(style) => match date.offset().local_minus_utc() {
                0 => "Z".into(),
                seconds => offset(seconds, style),
            },
            Field::ZoneName => zone_name(date.offset().local_minus_utc(), dialect),
            Field::UnixSeconds => date.timestamp().to_string(),
            Field::UnixMilliseconds => date.timestamp_millis().to_string(),
        }
    }
}

fn padded(none: &'static str, zero: &'static str, space: &'static str, pad: Pad) -> &'static str {
    match pad {
        Pad::None => none,
        Pad::Zero => zero,
        Pad::Space => space,
    }
}

const MONTHS: [&str; 12] = [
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

const WEEKDAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];

fn weekday(date: &DateTime<FixedOffset>) -> usize {
    date.weekday().num_days_from_sunday() as usize
}

fn am_pm(date: &DateTime<FixedOffset>) -> &'static str {
    if date.hour() < 12 { "AM" } else { "PM" }
}

fn number(value: u32, pad: Pad) -> String {
    match pad {
        Pad::None => value.to_string(),
        Pad::Zero => format!("{value:02}"),
        Pad::Space => format!("{value:2}"),
    }
}

fn ordinal(value: u32) -> String {
    let suffix = match (value % 10, value % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{value}{suffix}")
}

fn offset(seconds: i32, style: OffsetStyle) -> String {
    let sign = if seconds < 0 { '-' } else { '+' };
    let (hours, minutes) = (seconds.unsigned_abs() / 3600, seconds.unsigned_abs() / 60 % 60);
    match style {
        OffsetStyle::Colon => format!("{sign}{hours:02}:{minutes:02}"),
        OffsetStyle::Basic => format!("{sign}{hours:02}{minutes:02}"),
        OffsetStyle::Hours => format!("{sign}{hours:02}"),
        OffsetStyle::HoursMinutesIfAny if minutes == 0 => format!("{sign}{hours:02}"),
        OffsetStyle::HoursMinutesIfAny => format!("{sign}{hours:02}{minutes:02}"),
        OffsetStyle::HoursUnpadded => format!("{sign}{hours}"),
        OffsetStyle::GmtShort if seconds == 0 => "GMT".into(),
        OffsetStyle::GmtShort if minutes == 0 => format!("GMT{sign}{hours}"),
        OffsetStyle::GmtShort => format!("GMT{sign}{hours}:{minutes:02}"),
        OffsetStyle::GmtLong if seconds == 0 => "GMT".into(),
        OffsetStyle::GmtLong => format!("GMT{sign}{hours:02}:{minutes:02}"),
    }
}

/// The sample date only has a UTC offset, so each library names the zone after it: Python's `datetime.timezone`
/// as `UTC+01:00`, Java's `ZoneOffset` as `+01:00` (`Z` for UTC), Go's unnamed fixed zone as `+0100`, and
/// Moment, for a date read with `parseZone`, as `UTC`.
fn zone_name(seconds: i32, dialect: Dialect) -> String {
    match dialect {
        Dialect::Strftime if seconds == 0 => "UTC".into(),
        Dialect::Strftime => format!("UTC{}", offset(seconds, OffsetStyle::Colon)),
        Dialect::Java if seconds == 0 => "Z".into(),
        Dialect::Java => offset(seconds, OffsetStyle::Colon),
        Dialect::Go => offset(seconds, OffsetStyle::Basic),
        Dialect::Moment => "UTC".into(),
        Dialect::Dayjs | Dialect::DotNet => String::new(),
    }
}

/// Week-based year and week of `WeekFields.of(Locale.US)`: weeks run Sunday to Saturday and week 1 is the one
/// holding January 1.
fn us_week(date: &DateTime<FixedOffset>) -> (i32, u32) {
    let from_sunday = date.weekday().num_days_from_sunday();
    let saturday = date.date_naive() + chrono::Days::new(u64::from(6 - from_sunday));
    if saturday.year() > date.year() {
        return (date.year() + 1, 1);
    }
    let january_first = date.date_naive().with_ordinal(1).expect("every year has a first day");
    let offset = january_first.weekday().num_days_from_sunday();
    (date.year(), (date.ordinal0() + offset) / 7 + 1)
}
