use devtoys_api::{Icon, ToolEntry, ToolInfo, ToolResult, call, unknown_operation};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::decimal_text::{self, DecimalError};
use crate::message::Message;

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "DurationConverter",
        group: crate::GROUP.id,
        icon: Icon::fluent('\u{ED88}'),
        strings: "DurationConverter",
        accepted_data_types: &[],
    },
    invoke,
};

const ENGLISH: &[(&str, &str)] = &[
    (
        "InvalidDuration",
        "Enter a number, a duration such as 1d 2h 3m, a time such as 01:02:03.5 or an ISO 8601 duration such as PT1H30M",
    ),
    (
        "YearsMonthsUnsupported",
        "Years and months have no fixed length; use weeks, days or smaller units",
    ),
    (
        "DurationTooLarge",
        "The duration is too large or has more than 12 decimals",
    ),
];

const NANOS_PER_MILLISECOND: u128 = 1_000_000;
const NANOS_PER_SECOND: u128 = 1_000_000_000;
const NANOS_PER_MINUTE: u128 = 60 * NANOS_PER_SECOND;
const NANOS_PER_HOUR: u128 = 60 * NANOS_PER_MINUTE;
const NANOS_PER_DAY: u128 = 24 * NANOS_PER_HOUR;
const NANOS_PER_WEEK: u128 = 7 * NANOS_PER_DAY;

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "convert" => call(payload, |r: ConvertRequest| {
            Ok(match parse(&r.input, r.unit) {
                Ok(duration) => ConvertResponse {
                    duration: Some(duration.view()),
                    error: None,
                },
                Err(error) => ConvertResponse {
                    duration: None,
                    error: Some(error),
                },
            })
        }),
        _ => unknown_operation(op),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "camelCase")]
pub enum Unit {
    Milliseconds,
    Seconds,
    Minutes,
    Hours,
    Days,
    Weeks,
}

pub const UNITS: [Unit; 6] = [
    Unit::Milliseconds,
    Unit::Seconds,
    Unit::Minutes,
    Unit::Hours,
    Unit::Days,
    Unit::Weeks,
];

impl Unit {
    fn nanos(self) -> u128 {
        match self {
            Unit::Milliseconds => NANOS_PER_MILLISECOND,
            Unit::Seconds => NANOS_PER_SECOND,
            Unit::Minutes => NANOS_PER_MINUTE,
            Unit::Hours => NANOS_PER_HOUR,
            Unit::Days => NANOS_PER_DAY,
            Unit::Weeks => NANOS_PER_WEEK,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ConvertRequest {
    input: String,
    unit: Unit,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ConvertResponse {
    duration: Option<DurationView>,
    error: Option<Message>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitTotal {
    pub unit: Unit,
    pub value: String,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DurationView {
    pub totals: Vec<UnitTotal>,
    pub compound: String,
    pub clock: String,
    pub hours_clock: String,
    pub iso8601: String,
}

/// A signed duration in nanoseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Duration {
    negative: bool,
    nanos: u128,
}

impl Duration {
    fn sign(self) -> &'static str {
        if self.negative && self.nanos != 0 { "-" } else { "" }
    }

    pub fn total(self, unit: Unit) -> String {
        format!(
            "{}{}",
            self.sign(),
            decimal_text::format_ratio(self.nanos, unit.nanos())
        )
    }

    fn parts(self) -> (u128, u128, u128, u128, u128) {
        let n = self.nanos;
        (
            n / NANOS_PER_DAY,
            n % NANOS_PER_DAY / NANOS_PER_HOUR,
            n % NANOS_PER_HOUR / NANOS_PER_MINUTE,
            n % NANOS_PER_MINUTE / NANOS_PER_SECOND,
            n % NANOS_PER_SECOND,
        )
    }

    pub fn compound(self) -> String {
        let (days, hours, minutes, seconds, fraction) = self.parts();
        let mut parts: Vec<String> = [(days, "d"), (hours, "h"), (minutes, "m"), (seconds, "s")]
            .iter()
            .filter(|(value, _)| *value != 0)
            .map(|(value, unit)| format!("{value}{unit}"))
            .collect();
        if fraction != 0 {
            parts.push(format!(
                "{}ms",
                decimal_text::format_ratio(fraction, NANOS_PER_MILLISECOND)
            ));
        }
        if parts.is_empty() {
            return "0s".to_owned();
        }
        format!("{}{}", self.sign(), parts.join(" "))
    }

    /// .NET `TimeSpan` constant ("c") format, with the fraction trimmed: `[-][d.]hh:mm:ss[.fffffffff]`.
    pub fn clock(self) -> String {
        let (days, hours, minutes, seconds, fraction) = self.parts();
        let days = if days == 0 { String::new() } else { format!("{days}.") };
        format!(
            "{}{days}{hours:02}:{minutes:02}:{seconds:02}{}",
            self.sign(),
            fraction_text(fraction)
        )
    }

    pub fn hours_clock(self) -> String {
        let (_, _, minutes, seconds, fraction) = self.parts();
        let hours = self.nanos / NANOS_PER_HOUR;
        format!(
            "{}{hours:02}:{minutes:02}:{seconds:02}{}",
            self.sign(),
            fraction_text(fraction)
        )
    }

    /// ISO 8601 duration with days as the largest unit, written like `Temporal.Duration.prototype.toString`.
    pub fn iso8601(self) -> String {
        let (days, hours, minutes, seconds, fraction) = self.parts();
        if self.nanos == 0 {
            return "PT0S".to_owned();
        }
        let mut text = format!("{}P", self.sign());
        if days != 0 {
            text += &format!("{days}D");
        }
        if hours != 0 || minutes != 0 || seconds != 0 || fraction != 0 {
            text.push('T');
            if hours != 0 {
                text += &format!("{hours}H");
            }
            if minutes != 0 {
                text += &format!("{minutes}M");
            }
            if seconds != 0 || fraction != 0 {
                text += &format!("{seconds}{}S", fraction_text(fraction));
            }
        }
        text
    }

    pub fn view(self) -> DurationView {
        DurationView {
            totals: UNITS
                .iter()
                .map(|&unit| UnitTotal {
                    unit,
                    value: self.total(unit),
                })
                .collect(),
            compound: self.compound(),
            clock: self.clock(),
            hours_clock: self.hours_clock(),
            iso8601: self.iso8601(),
        }
    }
}

fn fraction_text(nanos: u128) -> String {
    if nanos == 0 {
        return String::new();
    }
    format!(".{:09}", nanos).trim_end_matches('0').to_owned()
}

fn invalid() -> Message {
    Message::key("InvalidDuration")
}

fn too_large() -> Message {
    Message::key("DurationTooLarge")
}

/// Reads a plain number in `unit`, a compound duration (`1d 2h 3m 4s 5ms`), a clock time (`[d.]h:mm[:ss[.f]]` or
/// `d:hh:mm:ss[.f]`) or an ISO 8601 duration (`P1W`, `P1DT2H`, `PT1H30M`, `PT0.5S`).
pub fn parse(input: &str, unit: Unit) -> Result<Duration, Message> {
    let text = input.trim();
    let (negative, body) = match text.strip_prefix('-') {
        Some(rest) => (true, rest.trim_start()),
        None => (false, text.strip_prefix('+').unwrap_or(text).trim_start()),
    };
    if body.is_empty() {
        return Err(invalid());
    }
    let nanos = if body.starts_with(['P', 'p']) {
        parse_iso8601(&body[1..].to_ascii_uppercase())?
    } else if body.contains(':') {
        parse_clock(body)?
    } else if body.chars().all(|c| c.is_ascii_digit() || c == '.' || c == '_') {
        scaled(body, unit.nanos())?
    } else {
        parse_compound(body)?
    };
    Ok(Duration { negative, nanos })
}

/// `number * factor` in nanoseconds, rounded half up.
fn scaled(number: &str, factor: u128) -> Result<u128, Message> {
    let (mantissa, scale) = decimal_text::parse(&number.replace(',', ".")).map_err(|error| match error {
        DecimalError::Invalid => invalid(),
        DecimalError::TooLarge => too_large(),
    })?;
    let divisor = 10u128.pow(scale);
    let product = mantissa.checked_mul(factor).ok_or_else(too_large)?;
    Ok(product / divisor + u128::from(product % divisor * 2 >= divisor))
}

fn parse_iso8601(text: &str) -> Result<u128, Message> {
    let (date, time) = match text.split_once('T') {
        Some((date, time)) if !time.is_empty() => (date, Some(time)),
        Some(_) => return Err(invalid()),
        None => (text, None),
    };
    if date.is_empty() && time.is_none() {
        return Err(invalid());
    }
    let date_total = parse_designated(date, &[('Y', 0), ('M', 0), ('W', NANOS_PER_WEEK), ('D', NANOS_PER_DAY)])?;
    let time_total = match time {
        Some(time) => parse_designated(
            time,
            &[('H', NANOS_PER_HOUR), ('M', NANOS_PER_MINUTE), ('S', NANOS_PER_SECOND)],
        )?,
        None => 0,
    };
    date_total.checked_add(time_total).ok_or_else(too_large)
}

/// Sums `<number><designator>` pairs whose designators come in the order of `designators`; a factor of 0 marks the
/// calendar units years and months.
fn parse_designated(text: &str, designators: &[(char, u128)]) -> Result<u128, Message> {
    let mut total: u128 = 0;
    let mut rest = text;
    let mut next = 0;
    while !rest.is_empty() {
        let end = rest
            .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == ','))
            .ok_or_else(invalid)?;
        let (number, tail) = rest.split_at(end);
        let designator = tail.chars().next().ok_or_else(invalid)?;
        let position = designators[next..]
            .iter()
            .position(|(d, _)| *d == designator)
            .ok_or_else(invalid)?;
        let factor = designators[next + position].1;
        next += position + 1;
        if !number.starts_with(|c: char| c.is_ascii_digit()) {
            return Err(invalid());
        }
        if factor == 0 {
            return Err(Message::key("YearsMonthsUnsupported"));
        }
        total = total.checked_add(scaled(number, factor)?).ok_or_else(too_large)?;
        rest = &tail[designator.len_utf8()..];
    }
    Ok(total)
}

fn parse_clock(text: &str) -> Result<u128, Message> {
    let parts: Vec<&str> = text.split(':').collect();
    let (days, hours, rest) = match parts.len() {
        4 => (Some(parts[0]), parts[1], &parts[2..]),
        2 | 3 => match parts[0].split_once('.') {
            Some((days, hours)) => (Some(days), hours, &parts[1..]),
            None => (None, parts[0], &parts[1..]),
        },
        _ => return Err(invalid()),
    };
    let integer = |text: &str| -> Result<u128, Message> {
        if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
            return Err(invalid());
        }
        text.parse().map_err(|_| too_large())
    };
    let hours = integer(hours)?;
    let minutes = integer(rest[0])?;
    let seconds = match rest.get(1) {
        Some(seconds) => {
            if seconds.starts_with('.') || seconds.contains('_') {
                return Err(invalid());
            }
            scaled(seconds, NANOS_PER_SECOND)?
        }
        None => 0,
    };
    let days = days.map(integer).transpose()?;
    if minutes >= 60 || seconds >= NANOS_PER_MINUTE || (days.is_some() && hours >= 24) {
        return Err(invalid());
    }
    days.unwrap_or(0)
        .checked_mul(NANOS_PER_DAY)
        .and_then(|total| total.checked_add(hours.checked_mul(NANOS_PER_HOUR)?))
        .and_then(|total| total.checked_add(minutes * NANOS_PER_MINUTE + seconds))
        .ok_or_else(too_large)
}

fn compound_unit(name: &str) -> Option<u128> {
    Some(match name.to_lowercase().as_str() {
        "w" | "wk" | "wks" | "week" | "weeks" => NANOS_PER_WEEK,
        "d" | "day" | "days" => NANOS_PER_DAY,
        "h" | "hr" | "hrs" | "hour" | "hours" => NANOS_PER_HOUR,
        "m" | "min" | "mins" | "minute" | "minutes" => NANOS_PER_MINUTE,
        "s" | "sec" | "secs" | "second" | "seconds" => NANOS_PER_SECOND,
        "ms" | "msec" | "msecs" | "millisecond" | "milliseconds" => NANOS_PER_MILLISECOND,
        "us" | "µs" | "μs" | "microsecond" | "microseconds" => 1_000,
        "ns" | "nanosecond" | "nanoseconds" => 1,
        _ => return None,
    })
}

fn parse_compound(text: &str) -> Result<u128, Message> {
    let mut total: u128 = 0;
    let mut rest = text.trim_start_matches(|c: char| c.is_whitespace() || c == ',');
    while !rest.is_empty() {
        let number_end = rest
            .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '_'))
            .unwrap_or(rest.len());
        let (number, tail) = rest.split_at(number_end);
        let tail = tail.trim_start();
        let unit_end = tail.find(|c: char| !c.is_alphabetic()).unwrap_or(tail.len());
        let (unit, tail) = tail.split_at(unit_end);
        if number.is_empty() {
            return Err(invalid());
        }
        let factor = compound_unit(unit).ok_or_else(invalid)?;
        total = total.checked_add(scaled(number, factor)?).ok_or_else(too_large)?;
        rest = tail.trim_start_matches(|c: char| c.is_whitespace() || c == ',');
    }
    Ok(total)
}

/// Convert a duration between milliseconds, seconds, minutes, hours, days and weeks, and between the forms 1d 2h 3m, [d.]hh:mm:ss.f and ISO 8601 (PT1H30M).
#[derive(Debug, Clone, clap::Args)]
pub struct Args {
    /// Duration: a number (in --unit), "1d 2h 3m 4s 5ms", "01:02:03.5", "1.02:03:04" or an ISO 8601 duration such as "PT1H30M" or "P1W".
    #[arg(short, long, allow_hyphen_values = true)]
    input: String,
    /// Unit of the input when it is a plain number.
    #[arg(short, long, value_enum, default_value = "seconds")]
    unit: Unit,
    /// Print only the total in this unit instead of every unit and form.
    #[arg(short, long = "to", value_enum)]
    to: Option<Unit>,
}

fn render(args: &Args) -> Result<String, Message> {
    let duration = parse(&args.input, args.unit)?;
    if let Some(unit) = args.to {
        return Ok(duration.total(unit));
    }
    let mut lines: Vec<String> = UNITS
        .iter()
        .map(|&unit| {
            let name = serde_json::to_value(unit)
                .ok()
                .and_then(|v| v.as_str().map(str::to_owned));
            format!("{}: {}", name.unwrap_or_default(), duration.total(unit))
        })
        .collect();
    lines.push(format!("compound: {}", duration.compound()));
    lines.push(format!("clock: {}", duration.clock()));
    lines.push(format!("hours clock: {}", duration.hours_clock()));
    lines.push(format!("iso8601: {}", duration.iso8601()));
    Ok(lines.join("\n"))
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    crate::cli_text::print(render(&args), ENGLISH)
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;

    fn nanos(text: &str) -> u128 {
        parse(text, Unit::Seconds).unwrap().nanos
    }

    /// Expected totals from Node 26 `Temporal.Duration.from(text).total({ unit })`; weeks, which Temporal only totals
    /// relative to a date, are taken as 7 days.
    #[test]
    fn parses_iso8601_like_temporal() {
        for (text, unit, expected) in [
            ("PT1H30M", Unit::Minutes, "90"),
            ("P1DT2H", Unit::Seconds, "93600"),
            ("PT0.5S", Unit::Milliseconds, "500"),
            ("PT1,5H", Unit::Minutes, "90"),
            ("P2D", Unit::Hours, "48"),
            ("PT36H", Unit::Days, "1.5"),
            ("P1W", Unit::Hours, "168"),
            ("P1W2D", Unit::Days, "9"),
            ("pt1m", Unit::Seconds, "60"),
            ("PT0.000000001S", Unit::Milliseconds, "0.000001"),
            ("-PT1.5S", Unit::Milliseconds, "-1500"),
        ] {
            assert_eq!(parse(text, Unit::Seconds).unwrap().total(unit), expected, "{text}");
        }
    }

    #[test]
    fn rejects_invalid_iso8601() {
        for text in ["P", "PT", "P1H", "PT1D", "P1DT", "PT1M1H", "PT1S1S", "P.5D", "PTH"] {
            assert_eq!(parse(text, Unit::Seconds), Err(invalid()), "{text}");
        }
        assert_eq!(parse("P1Y", Unit::Seconds), Err(Message::key("YearsMonthsUnsupported")));
        assert_eq!(parse("P1M", Unit::Seconds), Err(Message::key("YearsMonthsUnsupported")));
    }

    /// Expected strings from Node 26 `Temporal.Duration.from({ milliseconds or nanoseconds }).round({ largestUnit: 'day' })
    /// .toString()`.
    #[test]
    fn writes_iso8601_like_temporal() {
        for (nanos, negative, expected) in [
            (93_784_005_000_000, false, "P1DT2H3M4.005S"),
            (1_500_000_000, true, "-PT1.5S"),
            (36 * NANOS_PER_HOUR, false, "P1DT12H"),
            (0, false, "PT0S"),
            (3_723_000_000_001, false, "PT1H2M3.000000001S"),
        ] {
            assert_eq!(Duration { negative, nanos }.iso8601(), expected);
        }
    }

    /// The "c" format examples of the .NET "Standard TimeSpan format strings" documentation, with the fraction trimmed:
    /// `TimeSpan.Zero` is `00:00:00`, `new TimeSpan(0, 0, 30, 0)` is `00:30:00` and `new TimeSpan(3, 17, 25, 30, 500)`
    /// is `3.17:25:30.5000000`.
    #[test]
    fn reads_and_writes_clock_times() {
        assert_eq!(parse("0", Unit::Seconds).unwrap().clock(), "00:00:00");
        assert_eq!(parse("30", Unit::Minutes).unwrap().clock(), "00:30:00");
        let span = parse("3.17:25:30.5", Unit::Seconds).unwrap();
        assert_eq!(
            span.nanos,
            3 * NANOS_PER_DAY + 17 * NANOS_PER_HOUR + 25 * NANOS_PER_MINUTE + 30_500_000_000
        );
        assert_eq!(span.clock(), "3.17:25:30.5");
        assert_eq!(span.hours_clock(), "89:25:30.5");
        assert_eq!(parse("-12:30:45", Unit::Seconds).unwrap().clock(), "-12:30:45");
        assert_eq!(nanos("01:02:03.5"), 3_723_500_000_000);
        assert_eq!(nanos("1:02:03:04"), 93_784 * NANOS_PER_SECOND);
        assert_eq!(nanos("02:03"), 2 * NANOS_PER_HOUR + 3 * NANOS_PER_MINUTE);
        assert_eq!(nanos("26:00:00"), 26 * NANOS_PER_HOUR);
        for text in [
            "1:60",
            "1:00:60",
            "1.24:00:00",
            "1::00",
            "1:00:00:00:00",
            "a:00",
            "1:00:.5",
        ] {
            assert_eq!(parse(text, Unit::Seconds), Err(invalid()), "{text}");
        }
    }

    #[test]
    fn reads_compound_durations() {
        assert_eq!(
            nanos("1d 2h 3m"),
            NANOS_PER_DAY + 2 * NANOS_PER_HOUR + 3 * NANOS_PER_MINUTE
        );
        assert_eq!(nanos("1w"), NANOS_PER_WEEK);
        assert_eq!(nanos("1.5h"), 90 * NANOS_PER_MINUTE);
        assert_eq!(nanos("3m 250ms"), 180_250 * NANOS_PER_MILLISECOND);
        assert_eq!(nanos("2 hours, 30 minutes"), 150 * NANOS_PER_MINUTE);
        assert_eq!(nanos("10us 5ns"), 10_005);
        assert_eq!(parse("1 fortnight", Unit::Seconds), Err(invalid()));
        assert_eq!(parse("h", Unit::Seconds), Err(invalid()));
    }

    #[test]
    fn reads_plain_numbers_in_the_selected_unit() {
        assert_eq!(parse("1.5", Unit::Hours).unwrap().nanos, 90 * NANOS_PER_MINUTE);
        assert_eq!(parse("90000", Unit::Milliseconds).unwrap().compound(), "1m 30s");
        assert_eq!(parse("1.0000000005", Unit::Seconds).unwrap().nanos, 1_000_000_001);
        assert_eq!(parse("", Unit::Seconds), Err(invalid()));
        assert_eq!(parse("1.2.3", Unit::Seconds), Err(invalid()));
    }

    #[test]
    fn shows_every_form() {
        let view = parse("1d 2h 3m 4s 5ms", Unit::Seconds).unwrap().view();
        assert_eq!(view.compound, "1d 2h 3m 4s 5ms");
        assert_eq!(view.clock, "1.02:03:04.005");
        assert_eq!(view.hours_clock, "26:03:04.005");
        assert_eq!(view.iso8601, "P1DT2H3M4.005S");
        let totals: Vec<&str> = view.totals.iter().map(|t| t.value.as_str()).collect();
        assert_eq!(
            totals,
            [
                "93784005",
                "93784.005",
                "1563.06675",
                "26.0511125",
                "1.08546302083333",
                "0.155066145833333"
            ]
        );
        assert_eq!(parse("0", Unit::Seconds).unwrap().compound(), "0s");
        assert_eq!(parse("-0.25", Unit::Seconds).unwrap().compound(), "-250ms");
        assert_eq!(parse("1.5", Unit::Milliseconds).unwrap().compound(), "1.5ms");
    }

    #[derive(Parser)]
    struct Cli {
        #[command(flatten)]
        args: Args,
    }

    #[test]
    fn cli_prints_totals_and_forms() {
        let parse_args = |arguments: &[&str]| {
            Cli::try_parse_from(std::iter::once("duration").chain(arguments.iter().copied()))
                .unwrap()
                .args
        };
        assert_eq!(
            render(&parse_args(&["-i", "PT1H30M", "--to", "minutes"])).unwrap(),
            "90"
        );
        let all = render(&parse_args(&["-i", "90", "-u", "minutes"])).unwrap();
        assert!(all.contains("hours: 1.5\n"), "{all}");
        assert!(all.ends_with("iso8601: PT1H30M"), "{all}");
    }
}
