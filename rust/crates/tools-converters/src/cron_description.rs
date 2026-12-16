//! English descriptions of cron expressions, ported from CronExpressionDescriptor 2.32.0, the library
//! the original tool uses, with its default options (not verbose, Sunday is day 0, 12-hour clock).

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
const SPECIAL_CHARACTERS: [char; 4] = ['/', '-', ',', '*'];

/// `None` where the original throws, which the tool reports as an invalid expression.
pub fn describe(expression: &str) -> Option<String> {
    let parts = parse(expression)?;
    let description = [
        time_of_day_description(&parts)?,
        day_of_month_description(&parts[3])?,
        day_of_week_description(&parts[5])?,
        month_description(&parts[4])?,
        year_description(&parts[6])?,
    ]
    .concat();
    let description = description
        .replace(", every minute", "")
        .replace(", every hour", "")
        .replace(", every day", "");
    let description = description
        .strip_suffix(", ")
        .or_else(|| description.strip_suffix(','))
        .unwrap_or(&description);
    let mut chars = description.chars();
    let first = chars.next()?;
    Some(first.to_uppercase().chain(chars).collect())
}

fn parse(expression: &str) -> Option<[String; 7]> {
    let tokens: Vec<&str> = expression.split(' ').filter(|token| !token.is_empty()).collect();
    let first = match tokens.len() {
        5 => 1,
        6 => {
            let ends_with_year = tokens[5].len() >= 4 && tokens[5].bytes().rev().take(4).all(|b| b.is_ascii_digit());
            if ends_with_year || tokens[4] == "?" || tokens[2] == "?" {
                1
            } else {
                0
            }
        }
        7 => 0,
        _ => return None,
    };
    let mut parts: [String; 7] = Default::default();
    for (index, token) in tokens.iter().enumerate() {
        parts[first + index] = (*token).to_owned();
    }
    normalize(&mut parts);
    Some(parts)
}

fn normalize(parts: &mut [String; 7]) {
    parts[3] = parts[3].replace('?', "*");
    parts[5] = parts[5].replace('?', "*");
    for part in &mut parts[0..3] {
        if part.starts_with("0/") {
            *part = part.replace("0/", "*/");
        }
    }
    for part in &mut parts[3..7] {
        if part.starts_with("1/") {
            *part = part.replace("1/", "*/");
        }
    }
    parts[5] = sunday_as_zero(&parts[5]);
    for (index, day) in DAY_NAMES.iter().enumerate() {
        parts[5] = replace_ignore_case(&parts[5], &day[..3], &index.to_string());
    }
    for (index, month) in MONTH_NAMES.iter().enumerate() {
        parts[4] = replace_ignore_case(&parts[4], &month[..3], &(index + 1).to_string());
    }
    if parts[0] == "0" {
        parts[0].clear();
    }
    let has_star_or_step = |part: &str| part.contains(['*', '/']);
    if !parts[2].contains(SPECIAL_CHARACTERS) && (has_star_or_step(&parts[1]) || has_star_or_step(&parts[0])) {
        parts[2] = format!("{0}-{0}", parts[2]);
    }
    for (index, part) in parts.iter_mut().enumerate() {
        if part == "*/1" {
            *part = "*".into();
        }
        if part.contains('/') && !part.contains(['*', '-', ',']) {
            let through = match index {
                4 => "12",
                5 => "6",
                6 => "9999",
                _ => continue,
            };
            let mut segments = part.split('/');
            let start = segments.next().unwrap_or_default();
            let step = segments.next().unwrap_or_default();
            *part = format!("{start}-{through}/{step}");
        }
    }
}

/// The original's `(^\d)|([^#/\s]\d)` replacement, which turns day 7 into 0 unless it follows `#` or `/`.
fn sunday_as_zero(part: &str) -> String {
    let chars: Vec<char> = part.chars().collect();
    let mut result = String::new();
    let mut index = 0;
    while index < chars.len() {
        let length = if index == 0 && chars[0].is_ascii_digit() {
            1
        } else if !matches!(chars[index], '#' | '/')
            && !chars[index].is_whitespace()
            && chars.get(index + 1).is_some_and(char::is_ascii_digit)
        {
            2
        } else {
            result.push(chars[index]);
            index += 1;
            continue;
        };
        let matched: String = chars[index..index + length].iter().collect();
        let digits: String = matched.chars().filter(char::is_ascii_digit).collect();
        result.push_str(&if digits == "7" {
            matched.replace(&digits, "0")
        } else {
            matched
        });
        index += length;
    }
    result
}

fn replace_ignore_case(text: &str, pattern: &str, replacement: &str) -> String {
    let lower = text.to_ascii_lowercase();
    let pattern = pattern.to_ascii_lowercase();
    let mut result = String::new();
    let mut rest = 0;
    while let Some(found) = lower[rest..].find(&pattern) {
        result.push_str(&text[rest..rest + found]);
        result.push_str(replacement);
        rest += found + pattern.len();
    }
    result.push_str(&text[rest..]);
    result
}

/// .NET `string.Format`: `None` for a malformed template or a missing argument.
fn format(template: &str, args: &[&str]) -> Option<String> {
    let mut result = String::new();
    let mut chars = template.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' if chars.peek() == Some(&'{') => {
                chars.next();
                result.push('{');
            }
            '{' => {
                let mut index = String::new();
                loop {
                    match chars.next()? {
                        '}' => break,
                        digit => index.push(digit),
                    }
                }
                result.push_str(args.get(index.trim().parse::<usize>().ok()?)?);
            }
            '}' if chars.peek() == Some(&'}') => {
                chars.next();
                result.push('}');
            }
            '}' => return None,
            other => result.push(other),
        }
    }
    Some(result)
}

/// `Convert.ToInt32` on a string.
fn to_int(text: &str) -> Option<i32> {
    let text = text.trim();
    text.strip_prefix('+').unwrap_or(text).parse().ok()
}

fn format_time(hour: &str, minute: &str, second: &str) -> Option<String> {
    let mut hour = to_int(hour)?;
    let period = if hour >= 12 { " PM" } else { " AM" };
    if hour > 12 {
        hour -= 12;
    }
    if hour == 0 {
        hour = 12;
    }
    let minute = to_int(minute)?;
    let second = if second.is_empty() {
        String::new()
    } else {
        format!(":{:02}", to_int(second)?)
    };
    Some(format!("{hour:02}:{minute:02}{second}{period}"))
}

type Text<'a> = Box<dyn Fn(&str) -> Option<String> + 'a>;

/// The callbacks of the original's `GetSegmentDescription`.
struct Segment<'a> {
    all: &'a str,
    single_item: Text<'a>,
    interval_format: Text<'a>,
    between_format: Text<'a>,
    description_format: Text<'a>,
    range_format: Text<'a>,
}

fn text(value: &str) -> Text<'_> {
    Box::new(move |_| Some(value.to_owned()))
}

impl Segment<'_> {
    fn describe(&self, expression: &str) -> Option<String> {
        if expression.is_empty() {
            return Some(String::new());
        }
        if expression == "*" {
            return Some(self.all.to_owned());
        }
        if !expression.contains(['/', '-', ',']) {
            return format(
                &(self.description_format)(expression)?,
                &[&(self.single_item)(expression)?],
            );
        }
        if expression.contains('/') {
            let segments: Vec<&str> = expression.split('/').collect();
            let step = segments.get(1).copied().unwrap_or_default();
            let mut description = format(&(self.interval_format)(step)?, &[&(self.single_item)(step)?])?;
            if segments[0].contains('-') {
                let between = self.between(segments[0], &*self.between_format)?;
                if !between.starts_with(", ") {
                    description.push_str(", ");
                }
                description.push_str(&between);
            } else if !segments[0].contains(['*', ',']) {
                let start = format(
                    &(self.description_format)(segments[0])?,
                    &[&(self.single_item)(segments[0])?],
                )?
                .replace(", ", "");
                description.push_str(&format(", starting {0}", &[&start])?);
            }
            return Some(description);
        }
        if expression.contains(',') {
            let segments: Vec<&str> = expression.split(',').collect();
            let mut content = String::new();
            for (index, segment) in segments.iter().enumerate() {
                if index > 0 && segments.len() > 2 {
                    content.push(',');
                    if index < segments.len() - 1 {
                        content.push(' ');
                    }
                }
                if index > 0 && segments.len() > 1 && (index == segments.len() - 1 || segments.len() == 2) {
                    content.push_str(" and ");
                }
                if segment.contains('-') {
                    content.push_str(&self.between(segment, &*self.range_format)?.replace(", ", ""));
                } else {
                    content.push_str(&(self.single_item)(segment)?);
                }
            }
            return format(&(self.description_format)(expression)?, &[&content]);
        }
        self.between(expression, &*self.between_format)
    }

    fn between(&self, expression: &str, between_format: &dyn Fn(&str) -> Option<String>) -> Option<String> {
        let mut segments = expression.split('-');
        let from = (self.single_item)(segments.next().unwrap_or_default())?;
        let to = (self.single_item)(segments.next()?)?.replace(":00", ":59");
        format(&between_format(expression)?, &[&from, &to])
    }
}

fn time_of_day_description(parts: &[String; 7]) -> Option<String> {
    let (seconds, minutes, hours) = (&parts[0], &parts[1], &parts[2]);
    if !minutes.contains(SPECIAL_CHARACTERS)
        && !hours.contains(SPECIAL_CHARACTERS)
        && !seconds.contains(SPECIAL_CHARACTERS)
    {
        return Some(format!("At {}", format_time(hours, minutes, seconds)?));
    }
    if seconds.is_empty() && minutes.contains('-') && !minutes.contains(',') && !hours.contains(SPECIAL_CHARACTERS) {
        let mut range = minutes.split('-');
        let from = format_time(hours, range.next().unwrap_or_default(), "")?;
        let to = format_time(hours, range.next()?, "")?;
        return format("Every minute between {0} and {1}", &[&from, &to]);
    }
    if seconds.is_empty() && hours.contains(',') && !hours.contains('-') && !minutes.contains(SPECIAL_CHARACTERS) {
        let hour_list: Vec<&str> = hours.split(',').collect();
        let mut description = String::from("At");
        for (index, hour) in hour_list.iter().enumerate() {
            description.push(' ');
            description.push_str(&format_time(hour, minutes, "")?);
            if index + 2 < hour_list.len() {
                description.push(',');
            }
            if index + 2 == hour_list.len() {
                description.push_str(" and");
            }
        }
        return Some(description);
    }
    let seconds_description = seconds_description(seconds)?;
    let minutes_description = minutes_description(minutes, seconds)?;
    let hours_description = hours_description(hours)?;
    let mut description = seconds_description;
    if !description.is_empty() && !minutes_description.is_empty() {
        description.push_str(", ");
    }
    description.push_str(&minutes_description);
    if !description.is_empty() && !hours.is_empty() {
        description.push_str(", ");
    }
    description.push_str(&hours_description);
    Some(description)
}

fn seconds_description(expression: &str) -> Option<String> {
    Segment {
        all: "every second",
        single_item: Box::new(|s| Some(s.to_owned())),
        interval_format: Box::new(|s| format("every {0} seconds", &[s])),
        between_format: text("seconds {0} through {1} past the minute"),
        description_format: Box::new(|s| {
            Some(if s == "0" {
                String::new()
            } else {
                "at {0} seconds past the minute".into()
            })
        }),
        range_format: text(", {0} through {1}"),
    }
    .describe(expression)
}

fn minutes_description(expression: &str, seconds: &str) -> Option<String> {
    Segment {
        all: "every minute",
        single_item: Box::new(|s| Some(s.to_owned())),
        interval_format: Box::new(|s| format("every {0} minutes", &[s])),
        between_format: text("minutes {0} through {1} past the hour"),
        description_format: Box::new(move |s| {
            Some(if s == "0" && seconds.is_empty() {
                String::new()
            } else {
                "at {0} minutes past the hour".into()
            })
        }),
        range_format: text(", {0} through {1}"),
    }
    .describe(expression)
}

fn hours_description(expression: &str) -> Option<String> {
    Segment {
        all: "every hour",
        single_item: Box::new(|s| format_time(s, "0", "")),
        interval_format: Box::new(|s| format("every {0} hours", &[s])),
        between_format: text("between {0} and {1}"),
        description_format: text("at {0}"),
        range_format: text(", {0} through {1}"),
    }
    .describe(expression)
}

fn day_of_week_description(expression: &str) -> Option<String> {
    if expression == "*" {
        return Some(String::new());
    }
    Segment {
        all: ", every day",
        single_item: Box::new(|s| {
            let day = match s.find('#') {
                Some(at) => &s[..at],
                None => s,
            };
            DAY_NAMES
                .get(usize::try_from(to_int(&day.replace('L', ""))?).ok()?)
                .map(|name| (*name).to_owned())
        }),
        interval_format: Box::new(|s| format(", every {0} days of the week", &[s])),
        between_format: text(", {0} through {1}"),
        description_format: Box::new(|s| {
            if let Some(at) = s.find('#') {
                let ordinal = match &s[at + 1..] {
                    "1" => "first",
                    "2" => "second",
                    "3" => "third",
                    "4" => "fourth",
                    "5" => "fifth",
                    _ => "",
                };
                Some(format!(", on the {ordinal} {{0}} of the month"))
            } else if s.contains('L') {
                Some(", on the last {0} of the month".into())
            } else {
                Some(", only on {0}".into())
            }
        }),
        range_format: text(", {0} through {1}"),
    }
    .describe(expression)
}

fn month_description(expression: &str) -> Option<String> {
    Segment {
        all: "",
        single_item: Box::new(|s| {
            MONTH_NAMES
                .get(usize::try_from(to_int(s)? - 1).ok()?)
                .map(|name| (*name).to_owned())
        }),
        interval_format: Box::new(|s| format(", every {0} months", &[s])),
        between_format: text(", {0} through {1}"),
        description_format: text(", only in {0}"),
        range_format: text(", {0} through {1}"),
    }
    .describe(expression)
}

fn day_of_month_description(expression: &str) -> Option<String> {
    match expression {
        "L" => return Some(", on the last day of the month".into()),
        "WL" | "LW" => return Some(", on the last weekday of the month".into()),
        _ => {}
    }
    if let Some(day) = nearest_weekday_day(expression) {
        let day = if day == 1 {
            "first weekday".to_owned()
        } else {
            format!("weekday nearest day {day}")
        };
        return Some(format!(", on the {day} of the month"));
    }
    if let Some(offset) = last_day_offset(expression) {
        return Some(format!(", {offset} days before the last day of the month"));
    }
    Segment {
        all: ", every day",
        single_item: Box::new(|s| Some(s.to_owned())),
        interval_format: Box::new(|s| {
            Some(if s == "1" {
                ", every day".into()
            } else {
                ", every {0} days".into()
            })
        }),
        between_format: text(", between day {0} and {1} of the month"),
        description_format: text(", on day {0} of the month"),
        range_format: text(", {0} through {1}"),
    }
    .describe(expression)
}

/// The original's `(\d{1,2}W)|(W\d{1,2})` match.
fn nearest_weekday_day(expression: &str) -> Option<u32> {
    let bytes = expression.as_bytes();
    for (index, &byte) in bytes.iter().enumerate() {
        if byte.is_ascii_digit() {
            let digits = bytes[index..].iter().take(2).take_while(|b| b.is_ascii_digit()).count();
            if bytes.get(index + digits) == Some(&b'W') {
                return expression[index..index + digits].parse().ok();
            }
        } else if byte == b'W' {
            let digits = bytes[index + 1..]
                .iter()
                .take(2)
                .take_while(|b| b.is_ascii_digit())
                .count();
            if digits > 0 {
                return expression[index + 1..index + 1 + digits].parse().ok();
            }
        }
    }
    None
}

/// The original's `L-(\d{1,2})` match.
fn last_day_offset(expression: &str) -> Option<&str> {
    let at = expression.find("L-")?;
    let rest = &expression[at + 2..];
    let digits = rest.bytes().take(2).take_while(u8::is_ascii_digit).count();
    (digits > 0).then(|| &rest[..digits])
}

fn year_description(expression: &str) -> Option<String> {
    Segment {
        all: "",
        single_item: Box::new(|s| {
            if !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) {
                let year: u32 = s.parse().ok()?;
                (1..=9999).contains(&year).then(|| format!("{year:04}"))
            } else {
                Some(s.to_owned())
            }
        }),
        interval_format: Box::new(|s| format(", every {0} years", &[s])),
        between_format: text(", {0} through {1}"),
        description_format: text(", only in {0}"),
        range_format: text(", {0} through {1}"),
    }
    .describe(expression)
}

#[cfg(test)]
mod tests {
    use super::describe;

    #[test]
    fn describes_like_cron_expression_descriptor() {
        for (expression, expected) in [
            ("* * * * *", "Every minute"),
            ("* * * * * *", "Every second"),
            ("0 0 * * *", "At 12:00 AM"),
            ("30 10 * * *", "At 10:30 AM"),
            ("*/5 * * * *", "Every 5 minutes"),
            (
                "*/5 9-17 * * 1-5",
                "Every 5 minutes, between 09:00 AM and 05:59 PM, Monday through Friday",
            ),
            ("0 0 13 * 5", "At 12:00 AM, on day 13 of the month, only on Friday"),
            (
                "0 0 13 JAN FRI",
                "At 12:00 AM, on day 13 of the month, only on Friday, only in January",
            ),
            (
                "0 0 1,15 * MON-FRI",
                "At 12:00 AM, on day 1 and 15 of the month, Monday through Friday",
            ),
            ("0 0 */3 * *", "At 12:00 AM, every 3 days"),
            (
                "0 0 2-20/2 * *",
                "At 12:00 AM, every 2 days, between day 2 and 20 of the month",
            ),
            ("0 0 * * */2", "At 12:00 AM, every 2 days of the week"),
            (
                "0 0 * * 1-5/2",
                "At 12:00 AM, every 2 days of the week, Monday through Friday",
            ),
            (
                "0 0 * 2-10/2 *",
                "At 12:00 AM, every 2 months, February through October",
            ),
            ("0 0 1/3 * *", "At 12:00 AM, every 3 days"),
            ("0 0 * 3/2 *", "At 12:00 AM, every 2 months, March through December"),
            ("0 0 L * *", "At 12:00 AM, on the last day of the month"),
            ("0 0 LW * *", "At 12:00 AM, on the last weekday of the month"),
            ("0 0 15W * *", "At 12:00 AM, on the weekday nearest day 15 of the month"),
            ("0 0 L-3 * *", "At 12:00 AM, 3 days before the last day of the month"),
            ("0 0 * * 5L", "At 12:00 AM, on the last Friday of the month"),
            ("0 0 * * 5#2", "At 12:00 AM, on the second Friday of the month"),
            ("0 0 * * 7", "At 12:00 AM, only on Sunday"),
            ("0-10 11 * * *", "Every minute between 11:00 AM and 11:10 AM"),
            ("30 6,14,16 * * *", "At 06:30 AM, 02:30 PM and 04:30 PM"),
            ("5/10 * * * *", "Every 10 minutes, starting at 5 minutes past the hour"),
            ("*/10 * * * * *", "Every 10 seconds"),
            ("30 * * * * *", "At 30 seconds past the minute"),
            ("0 0 12 * * ?", "At 12:00 PM"),
            ("0 0 0 * * * 2025", "At 12:00 AM, only in 2025"),
        ] {
            assert_eq!(describe(expression).as_deref(), Some(expected), "{expression}");
        }
    }

    #[test]
    fn rejects_what_the_original_cannot_describe() {
        for expression in [
            "*",
            "* * * *",
            "* * * * * * * *",
            "0 0 * 13 *",
            "0 0 * * 8",
            "0 L * * *",
            "*/{1} * * * *",
        ] {
            assert_eq!(describe(expression), None, "{expression}");
        }
    }
}
