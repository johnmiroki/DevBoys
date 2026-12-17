mod dialect;
mod field;
mod tokens;

use std::path::PathBuf;

use chrono::{DateTime, FixedOffset, Local};
use devtoys_api::{Icon, ToolEntry, ToolInfo, ToolResult, call, cli, unknown_operation};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use dialect::{Item, Part};
use field::Field;

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "DateFormatBuilder",
        group: crate::GROUP.id,
        icon: Icon::fluent('\u{E246}'),
        strings: "DateFormatBuilder",
        accepted_data_types: &[],
    },
    invoke,
};

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "format" => call(payload, |r: FormatRequest| Ok(format_request(&r))),
        _ => unknown_operation(op),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "camelCase")]
pub enum Dialect {
    /// .NET `DateTime.ToString` / `DateTimeOffset.ToString` custom and standard formats, invariant culture.
    #[value(name = "dotnet")]
    #[serde(rename = "dotnet")]
    DotNet,
    /// Java `DateTimeFormatter.ofPattern(pattern, Locale.US)`.
    #[value(name = "java")]
    Java,
    /// C / Python `strftime`, C locale.
    #[value(name = "strftime")]
    Strftime,
    /// Moment.js `format()`, `en` locale.
    #[value(name = "moment")]
    Moment,
    /// Day.js `format()` without plugins.
    #[value(name = "dayjs")]
    Dayjs,
    /// Go `time.Format` layouts.
    #[value(name = "go")]
    Go,
}

impl Dialect {
    /// Digits of the second's fraction the library's date type keeps: .NET ticks are 100 ns, Python's datetime
    /// has microseconds and JavaScript's Date milliseconds.
    fn fraction_digits(self) -> u32 {
        match self {
            Dialect::DotNet => 7,
            Dialect::Strftime => 6,
            Dialect::Moment | Dialect::Dayjs => 3,
            Dialect::Java | Dialect::Go => 9,
        }
    }
}

const DIALECTS: [Dialect; 6] = [
    Dialect::DotNet,
    Dialect::Java,
    Dialect::Strftime,
    Dialect::Moment,
    Dialect::Dayjs,
    Dialect::Go,
];

fn parse(format: &str, dialect: Dialect) -> Vec<Part> {
    match dialect {
        Dialect::DotNet => dialect::dotnet(format),
        Dialect::Java => dialect::java(format),
        Dialect::Strftime => dialect::strftime(format),
        Dialect::Moment => dialect::moment(format),
        Dialect::Dayjs => dialect::dayjs(format),
        Dialect::Go => dialect::go(format),
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FormatRequest {
    pub format: String,
    pub dialect: Dialect,
    /// An RFC 3339 date and time such as `2024-03-05T14:07:09.123+01:00`; the current local time when empty.
    #[serde(default)]
    pub date: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TokenKind {
    Field,
    Literal,
    /// A token standing for a whole pattern, such as .NET `d` or strftime `%c`.
    Composite,
    /// Java's `[` and `]` around an optional section.
    Optional,
    Unsupported,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Token {
    pub token: String,
    pub kind: TokenKind,
    /// Identifier of the date element (`monthShort`, `fraction`...), for fields only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field: Option<&'static str>,
    /// Width or digit count of the element, for fields that have one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<u8>,
    pub output: String,
}

/// The same format in another language. `format` is absent when that language has no token for some field
/// (listed in `missing`) or cannot quote some literal text.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Equivalent {
    pub dialect: Dialect,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    pub missing: Vec<&'static str>,
}

#[derive(Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FormatResponse {
    pub output: String,
    pub tokens: Vec<Token>,
    pub equivalents: Vec<Equivalent>,
    /// The sample date as used, in RFC 3339.
    pub date: String,
    /// `InvalidDate` when the sample date is not RFC 3339.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<&'static str>,
}

pub const INVALID_DATE: &str = "InvalidDate";

fn sample_date(text: &str) -> Option<DateTime<FixedOffset>> {
    if text.trim().is_empty() {
        Some(Local::now().fixed_offset())
    } else {
        DateTime::parse_from_rfc3339(text.trim()).ok()
    }
}

pub fn format_request(request: &FormatRequest) -> FormatResponse {
    let Some(date) = sample_date(&request.date) else {
        return FormatResponse {
            error: Some(INVALID_DATE),
            ..FormatResponse::default()
        };
    };
    format(&request.format, request.dialect, date)
}

pub fn format(format: &str, dialect: Dialect, date: DateTime<FixedOffset>) -> FormatResponse {
    let parts = parse(format, dialect);
    let in_utc = dialect == Dialect::DotNet && matches!(format, "R" | "r" | "u");
    let date = if in_utc {
        date.with_timezone(&FixedOffset::east_opt(0).expect("zero is a valid offset"))
    } else {
        date
    };
    let mut output = String::new();
    let mut tokens = Vec::with_capacity(parts.len());
    for part in &parts {
        let mut text = String::new();
        for item in &part.items {
            match item {
                Item::Literal(literal) => text.push_str(literal),
                Item::Field(field) => {
                    let rendered = field.render(&date, dialect);
                    if rendered.is_empty() && matches!(field, Field::Fraction { trim: true, .. }) {
                        if text.ends_with(['.', ',']) {
                            text.pop();
                        } else if text.is_empty() && output.ends_with(['.', ',']) {
                            output.pop();
                        }
                    }
                    text.push_str(&rendered);
                }
                Item::Unsupported => {}
            }
        }
        output.push_str(&text);
        tokens.push(describe(part, text));
    }
    let items: Vec<Item> = parts.into_iter().flat_map(|part| part.items).collect();
    let equivalents = DIALECTS
        .iter()
        .filter(|&&other| other != dialect)
        .map(|&other| match tokens::write(&items, other) {
            Ok(format) => Equivalent {
                dialect: other,
                format: Some(format),
                missing: Vec::new(),
            },
            Err(missing) => Equivalent {
                dialect: other,
                format: None,
                missing: missing.into_iter().map(Field::id).collect(),
            },
        })
        .collect();
    FormatResponse {
        output,
        tokens,
        equivalents,
        date: date.to_rfc3339(),
        error: None,
    }
}

fn describe(part: &Part, output: String) -> Token {
    let (kind, field) = match part.items.as_slice() {
        [] => (TokenKind::Optional, None),
        [Item::Unsupported] => (TokenKind::Unsupported, None),
        [Item::Literal(_)] => (TokenKind::Literal, None),
        [Item::Field(field)] => (TokenKind::Field, Some(*field)),
        [Item::Literal(_), Item::Field(field)] if matches!(field, Field::Fraction { .. } | Field::Year { .. }) => {
            (TokenKind::Field, Some(*field))
        }
        items if items.contains(&Item::Unsupported) => (TokenKind::Unsupported, None),
        _ => (TokenKind::Composite, None),
    };
    Token {
        token: part.source.clone(),
        kind,
        field: field.map(Field::id),
        detail: field.and_then(Field::detail),
        output,
    }
}

/// Show what a date format string produces for a date and how each token reads, and write the same format for
/// .NET, Java, strftime, Moment.js, Day.js and Go.
#[derive(Debug, clap::Args)]
pub struct Args {
    /// The format string or layout.
    #[arg(short, long, required = true)]
    format: String,
    /// The language the format string is written for.
    #[arg(short, long, value_enum, required = true)]
    dialect: Dialect,
    /// The date to format, in RFC 3339 (for example 2024-03-05T14:07:09.123+01:00). Defaults to now.
    #[arg(long, default_value = "")]
    date: String,
    /// Path to the output file. Prints to stdout when omitted.
    #[arg(short = 'o', long = "outputFile")]
    output_file: Option<PathBuf>,
}

/// Prints `{"output","tokens","equivalents","date"}` as JSON; exits with -1 when the date is not RFC 3339.
pub fn run(args: Args) -> anyhow::Result<i32> {
    let response = format_request(&FormatRequest {
        format: args.format,
        dialect: args.dialect,
        date: args.date,
    });
    if response.error.is_some() {
        eprintln!("The date is not an RFC 3339 date and time, for example 2024-03-05T14:07:09+01:00.");
        return Ok(-1);
    }
    cli::write_output_text(&serde_json::to_string(&response)?, args.output_file.as_deref())?;
    Ok(0)
}

#[cfg(test)]
mod tests;
