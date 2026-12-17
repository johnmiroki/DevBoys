use chrono::{DateTime, Local, TimeZone, Timelike};
use croner::Cron;
use croner::parser::{CronParser, Seconds, Year};
use devtoys_api::{Icon, ToolEntry, ToolInfo, ToolResult, call, unknown_operation};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::message::Message;
use crate::{cron_description, dotnet_format};

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "CronParser",
        group: crate::GROUP.id,
        icon: Icon::tools('\u{0104}'),
        strings: "CronParser",
        accepted_data_types: &[devtoys_api::data_types::CRON_EXPRESSION],
    },
    invoke,
};

pub const DEFAULT_DATE_FORMAT: &str = "yyyy-MM-dd ddd HH:mm:ss";

const ENGLISH: &[(&str, &str)] = &[
    ("CronErrorMessage", "Cron expression is not valid"),
    ("OutputFormatErrorMessage", "Output date time format is not valid"),
];

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "parse" => call(payload, |r: ParseRequest| Ok(parse(&r, &Local::now()))),
        _ => unknown_operation(op),
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParseRequest {
    pub expression: String,
    pub date_format: String,
    pub include_seconds: bool,
    /// How many upcoming dates to list. The original offers 5, 10, 25, 50 and 100.
    pub output_count: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParseResponse {
    pub description: String,
    /// Upcoming dates, one per line.
    pub schedule: String,
    pub error: Option<Message>,
}

/// Describes the expression and lists its next occurrences from `now`, in `now`'s time zone.
pub fn parse<Tz: TimeZone>(request: &ParseRequest, now: &DateTime<Tz>) -> ParseResponse {
    let failure = |key| ParseResponse {
        description: String::new(),
        schedule: String::new(),
        error: Some(Message::key(key)),
    };

    if request.expression.is_empty() {
        return ParseResponse {
            description: String::new(),
            schedule: String::new(),
            error: None,
        };
    }
    if !dotnet_format::is_readable_format(&request.date_format) {
        return failure("OutputFormatErrorMessage");
    }
    let Ok(cron) = parse_expression(&request.expression, request.include_seconds) else {
        return failure("CronErrorMessage");
    };
    let Some(description) = cron_description::describe(&request.expression) else {
        return failure("CronErrorMessage");
    };
    match next_occurrences(&cron, now, request.output_count, &request.date_format) {
        Some(schedule) => ParseResponse {
            description,
            schedule: schedule.join("\n"),
            error: None,
        },
        None => failure("CronErrorMessage"),
    }
}

/// Like Cronos: exactly five fields, or six with seconds; day of month and day of week must both match.
/// A single line of five or six cron fields that parses and uses cron syntax (`*`, `/`, `,`, `-`, `?` or a
/// month or day name), so that a plain row of numbers is not taken for a schedule.
pub fn looks_like_cron(text: &str) -> bool {
    let text = text.trim();
    let fields = text.split_ascii_whitespace().count();
    !text.contains('\n')
        && (fields == 5 || fields == 6)
        && text
            .chars()
            .any(|c| matches!(c, '*' | '/' | ',' | '-' | '?') || c.is_ascii_alphabetic())
        && parse_expression(text, fields == 6).is_ok()
}

fn parse_expression(expression: &str, include_seconds: bool) -> Result<Cron, croner::errors::CronError> {
    CronParser::builder()
        .seconds(if include_seconds {
            Seconds::Required
        } else {
            Seconds::Disallowed
        })
        .year(Year::Disallowed)
        .dom_and_dow(true)
        .build()
        .parse(&expand_start_steps(expression, include_seconds))
}

/// Cronos reads `start/step` as running from `start` to the field's maximum; croner wants the range spelled out.
fn expand_start_steps(expression: &str, include_seconds: bool) -> String {
    const MAXIMUMS: [&str; 6] = ["59", "59", "23", "31", "12", "7"];
    let maximums = if include_seconds { &MAXIMUMS[..] } else { &MAXIMUMS[1..] };
    expression
        .split_whitespace()
        .enumerate()
        .map(|(index, field)| {
            let Some(maximum) = maximums.get(index) else {
                return field.to_owned();
            };
            field
                .split(',')
                .map(|item| match item.split_once('/') {
                    Some((start, step)) if !start.is_empty() && start.bytes().all(|b| b.is_ascii_alphanumeric()) => {
                        format!("{start}-{maximum}/{step}")
                    }
                    _ => item.to_owned(),
                })
                .collect::<Vec<_>>()
                .join(",")
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn next_occurrences<Tz: TimeZone>(
    cron: &Cron,
    now: &DateTime<Tz>,
    count: usize,
    date_format: &str,
) -> Option<Vec<String>> {
    let mut schedule = Vec::new();
    // croner ignores fractions of a second, so a `now` past a whole second would match that earlier second.
    let whole_second = now.with_nanosecond(0)?;
    let inclusive = whole_second == *now;
    let mut next = cron.find_next_occurrence(&whole_second, inclusive).ok();
    while let Some(occurrence) = next.filter(|_| schedule.len() < count) {
        schedule.push(dotnet_format::format(&occurrence.fixed_offset(), date_format).ok()?);
        next = cron.find_next_occurrence(&occurrence, false).ok();
    }
    Some(schedule)
}

/// Parse a Cron expression to get scheduled dates.
#[derive(Debug, Clone, clap::Args)]
pub struct Args {
    /// Whether the Cron expression includes seconds in its definition.
    #[arg(
        short,
        long,
        action = clap::ArgAction::Set,
        default_value_t = true,
        default_missing_value = "true",
        num_args = 0..=1
    )]
    seconds: bool,
    /// Number of schedules to be generated.
    #[arg(short = 'c', long = "scheduleCount", default_value_t = 5, allow_hyphen_values = true)]
    schedule_count: i32,
    /// Date time format of generated scheduled dates.
    #[arg(short, long = "dateFormat", default_value = DEFAULT_DATE_FORMAT)]
    date_format: String,
    /// The Cron expression to parse.
    #[arg(short, long)]
    expression: String,
}

pub struct CliOutput {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

pub fn execute<Tz: TimeZone>(args: &Args, now: &DateTime<Tz>) -> CliOutput {
    let response = parse(
        &ParseRequest {
            expression: args.expression.clone(),
            date_format: args.date_format.clone(),
            include_seconds: args.seconds,
            output_count: usize::try_from(args.schedule_count).unwrap_or(0),
        },
        now,
    );
    let stdout = [response.description, response.schedule]
        .into_iter()
        .filter(|text| !text.is_empty())
        .map(|text| text + "\n")
        .collect();
    match response.error {
        None => CliOutput {
            code: 0,
            stdout,
            stderr: String::new(),
        },
        Some(error) => CliOutput {
            code: -1,
            stdout,
            stderr: error.to_english(ENGLISH) + "\n",
        },
    }
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    let output = execute(&args, &Local::now());
    print!("{}", output.stdout);
    eprint!("{}", output.stderr);
    Ok(output.code)
}

#[cfg(test)]
mod tests {
    use chrono::Utc;
    use clap::Parser;

    use super::*;

    #[derive(Parser)]
    struct Cli {
        #[command(flatten)]
        args: Args,
    }

    fn request(expression: &str, include_seconds: bool) -> ParseRequest {
        ParseRequest {
            expression: expression.into(),
            date_format: DEFAULT_DATE_FORMAT.into(),
            include_seconds,
            output_count: 5,
        }
    }

    fn now() -> DateTime<Utc> {
        "2024-01-01T10:20:30.5Z".parse().unwrap()
    }

    fn cli(arguments: &[&str]) -> CliOutput {
        let cli = Cli::try_parse_from(std::iter::once("cron").chain(arguments.iter().copied())).unwrap();
        execute(&cli.args, &now())
    }

    #[test]
    fn gui_invalid_cron_expression() {
        for input in ["*", "* * * * * * * * *"] {
            let response = parse(&request(input, true), &now());
            assert_eq!(response.error, Some(Message::key("CronErrorMessage")), "{input}");
            assert_eq!(response.description, "");
        }
    }

    #[test]
    fn describes_nearest_weekday() {
        let response = parse(&request("0 0 15W * *", false), &now());
        assert_eq!(
            response.description,
            "At 12:00 AM, on the weekday nearest day 15 of the month"
        );
        assert_eq!(response.schedule.lines().next(), Some("2024-01-15 Mon 00:00:00"));
    }

    #[test]
    fn describes_day_of_month_and_day_of_week() {
        for (input, expected) in [
            ("0 0 13 * 5", "At 12:00 AM, on day 13 of the month, only on Friday"),
            (
                "0 0 13 JAN FRI",
                "At 12:00 AM, on day 13 of the month, only on Friday, only in January",
            ),
            (
                "0 0 1,15 * MON-FRI",
                "At 12:00 AM, on day 1 and 15 of the month, Monday through Friday",
            ),
            ("0 0 13 * *", "At 12:00 AM, on day 13 of the month"),
        ] {
            assert_eq!(parse(&request(input, false), &now()).description, expected, "{input}");
        }
    }

    #[test]
    fn gui_invalid_date_format() {
        let mut request = request("* * * * * *", true);
        request.date_format = "hello".into();
        assert_eq!(
            parse(&request, &now()).error,
            Some(Message::key("OutputFormatErrorMessage"))
        );
    }

    #[test]
    fn gui_parses_cron() {
        for (input, include_seconds, expected) in [
            ("* * * * * *", true, "Every second"),
            ("* * * * *", false, "Every minute"),
        ] {
            let response = parse(&request(input, include_seconds), &now());
            assert_eq!(response.error, None, "{input}");
            assert_eq!(response.description, expected);
        }
    }

    #[test]
    fn lists_next_occurrences_in_format() {
        let response = parse(&request("0 */15 * * * *", true), &now());
        assert_eq!(
            response.schedule,
            "2024-01-01 Mon 10:30:00\n2024-01-01 Mon 10:45:00\n2024-01-01 Mon 11:00:00\n\
             2024-01-01 Mon 11:15:00\n2024-01-01 Mon 11:30:00"
        );
    }

    #[test]
    fn day_of_month_and_day_of_week_must_both_match() {
        let mut request = request("0 0 13 * FRI", false);
        request.output_count = 1;
        request.date_format = "yyyy-MM-dd".into();
        assert_eq!(parse(&request, &now()).schedule, "2024-09-13");
    }

    #[test]
    fn seconds_setting_controls_field_count() {
        assert!(parse(&request("* * * * *", true), &now()).error.is_some());
        assert!(parse(&request("* * * * * *", false), &now()).error.is_some());
    }

    #[test]
    fn empty_expression_is_not_an_error() {
        assert_eq!(
            parse(&request("", true), &now()),
            ParseResponse {
                description: String::new(),
                schedule: String::new(),
                error: None
            }
        );
    }

    #[test]
    fn partial_input_never_panics() {
        for input in [
            "*",
            "* *",
            "*/",
            "a b c d e",
            "* * * * 8",
            "60 * * * *",
            "1-",
            ",",
            "@hourly",
        ] {
            for seconds in [true, false] {
                let _ = parse(&request(input, seconds), &now());
            }
        }
    }

    #[test]
    fn cli_invalid_cron_expression() {
        for input in ["*", "* * * * * * * * *"] {
            let output = cli(&["-e", input]);
            assert_eq!(output.code, -1);
            assert_eq!(output.stdout.trim(), "");
            assert_ne!(output.stderr.trim(), "");
        }
    }

    #[test]
    fn cli_invalid_date_format() {
        let output = cli(&["-e", "* * * * *", "--dateFormat", "hello"]);
        assert_eq!(output.code, -1);
        assert_eq!(output.stdout.trim(), "");
        assert_eq!(output.stderr.trim(), "Output date time format is not valid");
    }

    #[test]
    fn cli_parses_cron() {
        for (input, seconds, expected) in [
            ("* * * * * *", "true", "Every second"),
            ("* * * * *", "false", "Every minute"),
        ] {
            let output = cli(&["--expression", input, "--seconds", seconds]);
            assert_eq!(output.code, 0);
            assert!(output.stdout.starts_with(expected), "{}", output.stdout);
            assert_eq!(output.stdout.lines().count(), 6);
        }
        assert_eq!(cli(&["-e", "* * * * * *", "-s"]).code, 0);
        assert_eq!(
            cli(&["-e", "* * * * *", "-s", "false", "-c", "2"])
                .stdout
                .lines()
                .count(),
            3
        );
    }

    #[test]
    fn invoke_round_trips_json() {
        let response = invoke(
            "parse",
            serde_json::json!({"expression": "*", "dateFormat": DEFAULT_DATE_FORMAT, "includeSeconds": true, "outputCount": 5}),
        )
        .unwrap();
        assert_eq!(
            response,
            serde_json::json!({"description": "", "schedule": "", "error": {"kind": "key", "key": "CronErrorMessage"}})
        );
    }

    #[test]
    fn describes_last_day_and_nth_weekday_like_cronos() {
        for (input, expected, first) in [
            (
                "0 0 L * *",
                "At 12:00 AM, on the last day of the month",
                "2024-01-31 Wed 00:00:00",
            ),
            (
                "0 0 LW * *",
                "At 12:00 AM, on the last weekday of the month",
                "2024-01-31 Wed 00:00:00",
            ),
            (
                "0 0 * * 5L",
                "At 12:00 AM, on the last Friday of the month",
                "2024-01-26 Fri 00:00:00",
            ),
            (
                "0 0 * * MON#2",
                "At 12:00 AM, on the second Monday of the month",
                "2024-01-08 Mon 00:00:00",
            ),
        ] {
            let response = parse(&request(input, false), &now());
            assert_eq!(response.error, None, "{input}");
            assert_eq!(response.description, expected, "{input}");
            assert_eq!(response.schedule.lines().next(), Some(first), "{input}");
        }
    }

    #[test]
    fn impossible_date_gives_empty_schedule_without_error() {
        let response = parse(&request("0 0 30 2 *", false), &now());
        assert_eq!(response.error, None);
        assert_eq!(response.schedule, "");
    }

    #[test]
    fn describes_day_of_month_step() {
        assert_eq!(
            parse(&request("0 0 */3 * *", false), &now()).description,
            "At 12:00 AM, every 3 days"
        );
    }

    #[test]
    fn describes_day_of_week_step() {
        assert_eq!(
            parse(&request("0 0 * * */2", false), &now()).description,
            "At 12:00 AM, every 2 days of the week"
        );
    }

    #[test]
    fn describes_month_range_step_without_empty_clause() {
        assert_eq!(
            parse(&request("0 0 * 2-10/2 *", false), &now()).description,
            "At 12:00 AM, every 2 months, February through October"
        );
    }

    #[test]
    fn accepts_start_and_step() {
        for input in ["0 0 1/3 * *", "0 0 * 1/2 *", "0 0 * * 1/2"] {
            assert_eq!(parse(&request(input, false), &now()).error, None, "{input}");
        }
        let days_of_week = parse(&request("0 0 * * 1/2", false), &now()).schedule;
        assert_eq!(
            days_of_week.lines().take(4).collect::<Vec<_>>(),
            [
                "2024-01-03 Wed 00:00:00",
                "2024-01-05 Fri 00:00:00",
                "2024-01-07 Sun 00:00:00",
                "2024-01-08 Mon 00:00:00"
            ]
        );
        let days_of_month = parse(&request("0 0 20/5 * *", false), &now()).schedule;
        assert_eq!(
            days_of_month.lines().take(3).collect::<Vec<_>>(),
            [
                "2024-01-20 Sat 00:00:00",
                "2024-01-25 Thu 00:00:00",
                "2024-01-30 Tue 00:00:00"
            ]
        );
        assert_eq!(
            parse(&request("0/15 * * * * *", true), &now()).schedule.lines().next(),
            Some("2024-01-01 Mon 10:20:45")
        );
    }
}
