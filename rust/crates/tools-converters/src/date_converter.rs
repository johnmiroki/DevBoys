use std::str::FromStr;

use chrono::{
    DateTime, Datelike, FixedOffset, LocalResult, Months, NaiveDate, NaiveDateTime, Offset, TimeDelta, TimeZone,
    Timelike, Utc,
};
use chrono_tz::{OffsetComponents, Tz};
use devtoys_api::{Icon, ToolEntry, ToolInfo, ToolResult, call, data_types, unknown_operation};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use windows_timezones::WindowsTimezone;

use crate::dotnet_format;
use crate::message::Message;

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "DateConverter",
        group: crate::GROUP.id,
        icon: Icon::fluent('\u{E250}'),
        strings: "DateConverter",
        accepted_data_types: &[data_types::DATE],
    },
    invoke,
};

/// A .NET `DateTimeOffset`: 100 ns ticks since 0001-01-01, years 1 to 9999, whole-minute offsets.
pub type Date = DateTime<FixedOffset>;

const TICKS_PER_SECOND: i64 = 10_000_000;
const TICKS_PER_MILLISECOND: i64 = 10_000;
const TICKS_PER_DAY: i64 = TICKS_PER_SECOND * 86_400;
const MAX_TICKS: i64 = 3_155_378_975_999_999_999;

const ENGLISH: &[(&str, &str)] = &[
    ("InvalidValue", "Please specify an input number or date"),
    ("InvalidDateTimeCommand", "Unable to parse date"),
    ("InvalidEpochCommand", "Unable to parse epoch"),
    (
        "InvalidTimeZoneCommand",
        "Unable to find the Timezone Provided please check if the timezone exist here \
         https://learn.microsoft.com/en-us/windows-hardware/manufacture/desktop/default-time-zones\
         ?view=windows-11&WT.mc_id=DT-MVP-5001664&source=post_page-----cff0e2b37f52--------------------------------#time-zones",
    ),
];

/// Where "now" and "local" come from. Tests pin them; the GUI and CLI read the machine.
#[derive(Debug, Clone, Copy)]
pub struct Environment {
    pub now: DateTime<Utc>,
    pub local_zone: Tz,
}

impl Environment {
    pub fn system() -> Self {
        let local_zone = iana_time_zone::get_timezone()
            .ok()
            .and_then(|id| resolve_time_zone(&id))
            .unwrap_or(Tz::UTC);
        Environment {
            now: Utc::now(),
            local_zone,
        }
    }

    /// Today's local midnight, the original's default date (`DateTime.Today.ToUniversalTime()`).
    pub fn today(&self) -> Date {
        let local_today = self.now.with_timezone(&self.local_zone).date_naive();
        let midnight = local_today.and_hms_opt(0, 0, 0).unwrap_or_default();
        let utc = match self.local_zone.from_local_datetime(&midnight) {
            LocalResult::Single(value) | LocalResult::Ambiguous(value, _) => value.naive_utc(),
            LocalResult::None => midnight - local_offset(self.local_zone, midnight),
        };
        utc.and_utc().fixed_offset()
    }
}

fn local_offset(zone: Tz, local: NaiveDateTime) -> TimeDelta {
    TimeDelta::seconds(i64::from(zone.offset_from_utc_datetime(&local).fix().local_minus_utc()))
}

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    let env = Environment::system();
    match op {
        "initialState" => Ok(serde_json::to_value(initial_state(&env)).unwrap_or_default()),
        "convertTimestamp" => call(payload, |r: TimestampRequest| Ok(convert_timestamp(&r, &env))),
        "convertIso" => call(payload, |r: IsoRequest| Ok(convert_iso(&r, &env))),
        "convertDate" => call(payload, |r: DateRequest| Ok(convert_date(&r, &env))),
        "changeDate" => call(payload, |r: ChangeRequest| Ok(change_date(&r, &env))),
        "changeEpoch" => call(payload, |r: ChangeRequest| Ok(change_epoch(&r, &env))),
        "now" => call(payload, |r: Settings| Ok(now_timestamp(&r, &env))),
        _ => unknown_operation(op),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "camelCase")]
pub enum DateFormat {
    Ticks,
    #[default]
    Seconds,
    Milliseconds,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DateComponent {
    Year,
    Month,
    Day,
    Hour,
    Minute,
    Second,
    Millisecond,
}

/// The tool settings, sent with every operation.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    /// IANA id (`America/Los_Angeles`) or Windows id (`Pacific Standard Time`).
    pub time_zone: String,
    pub format: DateFormat,
    pub use_custom_epoch: bool,
    /// ISO 8601 date of the custom epoch.
    pub custom_epoch: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimestampRequest {
    #[serde(flatten)]
    pub settings: Settings,
    pub timestamp: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IsoRequest {
    #[serde(flatten)]
    pub settings: Settings,
    pub iso: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DateRequest {
    #[serde(flatten)]
    pub settings: Settings,
    /// The current date (the `date` of the last view), or a date found by smart detection.
    pub date: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeRequest {
    #[serde(flatten)]
    pub settings: Settings,
    pub date: String,
    pub component: DateComponent,
    /// The text of the edited number box.
    pub value: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DateFields {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
    pub millisecond: u32,
}

impl DateFields {
    fn of(date: &Date) -> Self {
        DateFields {
            year: date.year(),
            month: date.month(),
            day: date.day(),
            hour: date.hour(),
            minute: date.minute(),
            second: date.second(),
            millisecond: date.nanosecond() % 1_000_000_000 / 1_000_000,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DstInformation {
    /// `DSTAmbiguousTime`, `DaylightSavingTime`, `SupportsDaylightSavingTime` or `DisabledDaylightSavingTime`.
    pub daylight_saving: &'static str,
    /// .NET `TimeSpan` text, such as `-08:00:00`.
    pub offset: String,
    pub utc_ticks: String,
    /// The date on this machine's clock.
    pub local_date_time: String,
    pub utc_date_time: String,
}

/// Everything the page shows. 64-bit numbers are strings because they exceed JavaScript's safe integers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DateView {
    pub timestamp: String,
    /// The date in the selected time zone, in the round-trip format `yyyy-MM-ddTHH:mm:ss.fffffffzzz`.
    pub iso: String,
    /// The date to send back as the current date with the next operation.
    pub date: String,
    pub fields: DateFields,
    pub custom_epoch: String,
    pub epoch_fields: DateFields,
    pub dst: DstInformation,
}

/// On error the page keeps showing its previous values and opens the error bar.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvertResponse {
    pub view: Option<DateView>,
    pub error: Option<Message>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TimeZoneItem {
    pub id: &'static str,
    pub display_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InitialState {
    pub time_zones: Vec<TimeZoneItem>,
    pub local_time_zone: &'static str,
    /// The default current date: today's local midnight.
    pub date: String,
    pub custom_epoch: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NowResponse {
    pub timestamp: String,
}

pub fn initial_state(env: &Environment) -> InitialState {
    InitialState {
        time_zones: time_zones(env.now),
        local_time_zone: env.local_zone.name(),
        date: format_iso(&env.today()),
        custom_epoch: format_iso(&unix_epoch()),
    }
}

pub fn convert_timestamp(request: &TimestampRequest, env: &Environment) -> ConvertResponse {
    let result = (|| {
        let zone = resolve_time_zone(&request.settings.time_zone)?;
        let epoch = settings_epoch(&request.settings)?;
        let number = parse_timestamp(&request.timestamp)?;
        let date = convert_to_date(number, &epoch, request.settings.format)?;
        let converted = convert_time(&date, zone);
        Some(build_view(&converted, number.to_string(), &request.settings, zone, env))
    })();
    respond(result)
}

pub fn convert_iso(request: &IsoRequest, env: &Environment) -> ConvertResponse {
    let has_offset = has_iso_offset(&request.iso);
    let date = has_offset
        .then(|| parse_lenient(&request.iso, env.local_zone))
        .flatten();
    respond(date.and_then(|date| view_of(&date, &request.settings, env)))
}

pub fn convert_date(request: &DateRequest, env: &Environment) -> ConvertResponse {
    let date = parse_lenient(&request.date, env.local_zone);
    respond(date.and_then(|date| view_of(&date, &request.settings, env)))
}

pub fn change_date(request: &ChangeRequest, env: &Environment) -> ConvertResponse {
    let result = (|| {
        let zone = resolve_time_zone(&request.settings.time_zone)?;
        let current = parse_lenient(&request.date, env.local_zone)?;
        let value = parse_int(&request.value)?;
        let changed = change_date_time(value, &current, zone, request.component, env)?;
        view_of(&changed, &request.settings, env)
    })();
    respond(result)
}

/// Changes one field of the custom epoch, read in UTC, and renders the current date with it.
pub fn change_epoch(request: &ChangeRequest, env: &Environment) -> ConvertResponse {
    let result = (|| {
        let epoch = parse_lenient(&request.settings.custom_epoch, Tz::UTC)?;
        let value = parse_int(&request.value)?;
        let changed = change_date_time(value, &epoch, Tz::UTC, request.component, env)?;
        let settings = Settings {
            custom_epoch: format_iso(&changed),
            ..request.settings.clone()
        };
        let current = parse_lenient(&request.date, env.local_zone)?;
        view_of(&current, &settings, env)
    })();
    respond(result)
}

/// The timestamp of the current time, for the "Now" buttons.
pub fn now_timestamp(settings: &Settings, env: &Environment) -> NowResponse {
    let now = env.now.fixed_offset();
    let epoch = settings_epoch(settings).unwrap_or_else(unix_epoch);
    NowResponse {
        timestamp: convert_to_long(&now, &epoch, settings.format).to_string(),
    }
}

fn respond(view: Option<DateView>) -> ConvertResponse {
    match view {
        Some(view) => ConvertResponse {
            view: Some(view),
            error: None,
        },
        None => ConvertResponse {
            view: None,
            error: Some(Message::key("InvalidValue")),
        },
    }
}

fn view_of(date: &Date, settings: &Settings, env: &Environment) -> Option<DateView> {
    let zone = resolve_time_zone(&settings.time_zone)?;
    let epoch = settings_epoch(settings)?;
    let timestamp = convert_to_long(date, &epoch, settings.format).to_string();
    Some(build_view(&convert_time(date, zone), timestamp, settings, zone, env))
}

fn build_view(converted: &Date, timestamp: String, settings: &Settings, zone: Tz, env: &Environment) -> DateView {
    let custom_epoch = parse_lenient(&settings.custom_epoch, Tz::UTC).unwrap_or_else(unix_epoch);
    DateView {
        timestamp,
        iso: format_iso(converted),
        date: format_iso(converted),
        fields: DateFields::of(converted),
        custom_epoch: format_iso(&custom_epoch),
        epoch_fields: DateFields::of(&custom_epoch),
        dst: dst_information(converted, zone, env.local_zone),
    }
}

fn settings_epoch(settings: &Settings) -> Option<Date> {
    if settings.use_custom_epoch {
        parse_lenient(&settings.custom_epoch, Tz::UTC)
    } else {
        Some(unix_epoch())
    }
}

fn parse_int(text: &str) -> Option<i32> {
    text.trim().parse().ok()
}

/// Reads the timestamp box. The original goes through `double`, which loses precision on large
/// tick counts, so integers are read exactly and only other numbers go through `f64`.
fn parse_timestamp(text: &str) -> Option<i64> {
    let text = text.trim().replace(',', "");
    if let Ok(number) = text.parse::<i64>() {
        return Some(number);
    }
    let number: f64 = text.parse().ok()?;
    let rounded = number.round_ties_even();
    (rounded.is_finite() && rounded >= i64::MIN as f64 && rounded < i64::MAX as f64).then_some(rounded as i64)
}

pub fn unix_epoch() -> Date {
    DateTime::UNIX_EPOCH.fixed_offset()
}

fn dotnet_min() -> NaiveDateTime {
    NaiveDate::from_ymd_opt(1, 1, 1)
        .unwrap_or_default()
        .and_hms_opt(0, 0, 0)
        .unwrap_or_default()
}

fn in_dotnet_range(value: &NaiveDateTime) -> bool {
    (1..=9999).contains(&value.year())
}

pub fn to_ticks(date: &Date) -> i64 {
    let elapsed = date.naive_utc() - dotnet_min();
    elapsed.num_seconds() * TICKS_PER_SECOND + i64::from(elapsed.subsec_nanos() / 100)
}

/// The date `ticks` (UTC) shown at `offset`, if both the UTC and the local date are in range.
pub fn from_ticks(ticks: i64, offset: FixedOffset) -> Option<Date> {
    if !(0..=MAX_TICKS).contains(&ticks) {
        return None;
    }
    let utc = dotnet_min()
        .checked_add_signed(TimeDelta::seconds(ticks / TICKS_PER_SECOND))?
        .checked_add_signed(TimeDelta::nanoseconds(ticks % TICKS_PER_SECOND * 100))?;
    let local = utc.checked_add_signed(TimeDelta::seconds(i64::from(offset.local_minus_utc())))?;
    in_dotnet_range(&local).then(|| DateTime::from_naive_utc_and_offset(utc, offset))
}

fn add_ticks(date: &Date, delta: i64) -> Option<Date> {
    from_ticks(to_ticks(date).checked_add(delta)?, *date.offset())
}

/// `DateHelper.ConvertToLong`: ticks are absolute, seconds and milliseconds count from `epoch`
/// and truncate toward zero.
pub fn convert_to_long(date: &Date, epoch: &Date, format: DateFormat) -> i64 {
    let elapsed = to_ticks(date) - to_ticks(epoch);
    match format {
        DateFormat::Ticks => to_ticks(date),
        DateFormat::Seconds => elapsed / TICKS_PER_SECOND,
        DateFormat::Milliseconds => elapsed / TICKS_PER_MILLISECOND,
    }
}

/// `DateHelper.ConvertToDateTimeUtc`: `None` when the result leaves the supported range.
pub fn convert_to_date(value: i64, epoch: &Date, format: DateFormat) -> Option<Date> {
    match format {
        DateFormat::Ticks => from_ticks(value, Utc.fix()),
        DateFormat::Seconds => add_ticks(epoch, value.checked_mul(TICKS_PER_SECOND)?),
        DateFormat::Milliseconds => add_ticks(epoch, value.checked_mul(TICKS_PER_MILLISECOND)?),
    }
}

/// `TimeZoneInfo.ConvertTime`: the same instant at the zone's offset. When the local date would
/// leave years 1 to 9999, .NET keeps the instant at offset zero.
pub fn convert_time(date: &Date, zone: Tz) -> Date {
    let utc = date.naive_utc();
    let seconds = zone.offset_from_utc_datetime(&utc).fix().local_minus_utc();
    let offset = FixedOffset::east_opt(seconds / 60 * 60).unwrap_or(Utc.fix());
    match utc.checked_add_signed(TimeDelta::seconds(i64::from(offset.local_minus_utc()))) {
        Some(local) if in_dotnet_range(&local) => DateTime::from_naive_utc_and_offset(utc, offset),
        _ => DateTime::from_naive_utc_and_offset(utc, Utc.fix()),
    }
}

/// `DateHelper.ChangeDateTime`: sets one field of `target` as seen in `zone`, keeping that offset.
pub fn change_date_time(
    value: i32,
    target: &Date,
    zone: Tz,
    component: DateComponent,
    env: &Environment,
) -> Option<Date> {
    let target = convert_time(target, zone);
    let value = i64::from(value);
    match component {
        DateComponent::Year if value <= 0 => Some(env.today()),
        DateComponent::Year => add_months(&target, (value - i64::from(target.year())).checked_mul(12)?),
        DateComponent::Month => add_months(&target, value - i64::from(target.month())),
        DateComponent::Day => add_ticks(&target, (value - i64::from(target.day())) * TICKS_PER_DAY),
        DateComponent::Hour => add_ticks(&target, (value - i64::from(target.hour())) * 3600 * TICKS_PER_SECOND),
        DateComponent::Minute => add_ticks(&target, (value - i64::from(target.minute())) * 60 * TICKS_PER_SECOND),
        DateComponent::Second => add_ticks(&target, (value - i64::from(target.second())) * TICKS_PER_SECOND),
        DateComponent::Millisecond => {
            let millisecond = i64::from(DateFields::of(&target).millisecond);
            add_ticks(&target, (value - millisecond) * TICKS_PER_MILLISECOND)
        }
    }
}

/// `DateTimeOffset.AddMonths`: moves the local date, clamping the day to the month's length.
fn add_months(date: &Date, months: i64) -> Option<Date> {
    let local = date.naive_local();
    let count = Months::new(u32::try_from(months.unsigned_abs()).ok()?);
    let moved = if months >= 0 {
        local.checked_add_months(count)?
    } else {
        local.checked_sub_months(count)?
    };
    let utc = moved.checked_sub_signed(TimeDelta::seconds(i64::from(date.offset().local_minus_utc())))?;
    (in_dotnet_range(&moved) && in_dotnet_range(&utc)).then(|| DateTime::from_naive_utc_and_offset(utc, *date.offset()))
}

fn dst_information(date: &Date, zone: Tz, local_zone: Tz) -> DstInformation {
    let utc = date.naive_utc();
    let daylight_saving = if matches!(
        zone.from_local_datetime(&date.naive_local()),
        LocalResult::Ambiguous(..)
    ) {
        "DSTAmbiguousTime"
    } else if !zone.offset_from_utc_datetime(&utc).dst_offset().is_zero() {
        "DaylightSavingTime"
    } else if supports_daylight_saving_time(zone, date.year()) {
        "SupportsDaylightSavingTime"
    } else {
        "DisabledDaylightSavingTime"
    };
    let offset = date.offset().local_minus_utc();
    let sign = if offset < 0 { "-" } else { "" };
    let offset = offset.abs();
    DstInformation {
        daylight_saving,
        offset: format!(
            "{sign}{:02}:{:02}:{:02}",
            offset / 3600,
            offset % 3600 / 60,
            offset % 60
        ),
        utc_ticks: to_ticks(date).to_string(),
        local_date_time: format_dotnet(&convert_time(date, local_zone), "yyyy/MM/dd HH:mm:ss"),
        utc_date_time: format_dotnet(&date.with_timezone(&Utc).fixed_offset(), "yyyy/MM/dd HH:mm:ss"),
    }
}

/// Whether the zone has daylight saving time around `year`. Windows time zones keep no rules for
/// daylight saving time a region gave up long ago, so only the neighboring years are checked.
fn supports_daylight_saving_time(zone: Tz, year: i32) -> bool {
    (year - 1..=year + 1).any(|year| {
        (1..=12).any(|month| {
            NaiveDate::from_ymd_opt(year, month, 15)
                .and_then(|date| date.and_hms_opt(12, 0, 0))
                .is_some_and(|instant| !zone.offset_from_utc_datetime(&instant).dst_offset().is_zero())
        })
    })
}

fn format_dotnet(date: &Date, format: &str) -> String {
    dotnet_format::format(date, format).unwrap_or_default()
}

/// The round-trip ("O") format of a `DateTimeOffset`.
pub fn format_iso(date: &Date) -> String {
    format_dotnet(date, "O")
}

/// A time zone by IANA id, Windows id or case-insensitive IANA id.
pub fn resolve_time_zone(id: &str) -> Option<Tz> {
    let id = id.trim();
    if let Ok(zone) = Tz::from_str(id) {
        return Some(zone);
    }
    if let Ok(windows) = WindowsTimezone::from_str(id) {
        return Some(Tz::from(windows));
    }
    chrono_tz::TZ_VARIANTS
        .iter()
        .copied()
        .find(|zone| zone.name().eq_ignore_ascii_case(id))
}

/// The zones offered by the drop-down, sorted like .NET: by base offset, then by name.
pub fn time_zones(now: DateTime<Utc>) -> Vec<TimeZoneItem> {
    const REGIONS: [&str; 10] = [
        "Africa/",
        "America/",
        "Antarctica/",
        "Arctic/",
        "Asia/",
        "Atlantic/",
        "Australia/",
        "Europe/",
        "Indian/",
        "Pacific/",
    ];
    let mut zones: Vec<(i64, TimeZoneItem)> = chrono_tz::TZ_VARIANTS
        .iter()
        .filter(|zone| zone.name() == "UTC" || REGIONS.iter().any(|region| zone.name().starts_with(region)))
        .map(|&zone| {
            let base = zone
                .offset_from_utc_datetime(&now.naive_utc())
                .base_utc_offset()
                .num_minutes();
            (
                base,
                TimeZoneItem {
                    id: zone.name(),
                    display_name: time_zone_display_name(zone, base),
                },
            )
        })
        .collect();
    zones.sort_by(|(a_base, a), (b_base, b)| a_base.cmp(b_base).then_with(|| a.display_name.cmp(&b.display_name)));
    zones.into_iter().map(|(_, item)| item).collect()
}

fn time_zone_display_name(zone: Tz, base_minutes: i64) -> String {
    if zone == Tz::UTC {
        return "(UTC) Coordinated Universal Time".into();
    }
    let sign = if base_minutes < 0 { '-' } else { '+' };
    let offset = format!(
        "(UTC{sign}{:02}:{:02})",
        base_minutes.abs() / 60,
        base_minutes.abs() % 60
    );
    match WindowsTimezone::try_from(zone) {
        Ok(windows) => format!("{offset} {} ({})", windows.name(), zone.name()),
        Err(_) => format!("{offset} {}", zone.name()),
    }
}

/// Whether the text carries an offset or `Z`, which the ISO 8601 box requires.
fn has_iso_offset(text: &str) -> bool {
    let bytes = text.as_bytes();
    text.ends_with('Z')
        || bytes.windows(6).any(|w| {
            matches!(w[0], b'+' | b'-')
                && w[1].is_ascii_digit()
                && w[2].is_ascii_digit()
                && w[3] == b':'
                && w[4].is_ascii_digit()
                && w[5].is_ascii_digit()
        })
}

/// Reads a date the way `DateTimeOffset.TryParse` commonly does: ISO 8601 with or without an
/// offset, RFC 2822 and a few US formats. A date without offset is in `local_zone`.
pub fn parse_lenient(text: &str, local_zone: Tz) -> Option<Date> {
    let text = text.trim();
    let with_offset = match text.strip_suffix(['Z', 'z']) {
        Some(rest) => format!("{rest}+00:00"),
        None => text.to_owned(),
    };
    const OFFSET_FORMATS: [&str; 4] = [
        "%Y-%m-%dT%H:%M:%S%.f%:z",
        "%Y-%m-%d %H:%M:%S%.f%:z",
        "%Y-%m-%dT%H:%M%:z",
        "%Y-%m-%d %H:%M%:z",
    ];
    let parsed = OFFSET_FORMATS
        .iter()
        .find_map(|format| DateTime::parse_from_str(&with_offset, format).ok())
        .or_else(|| DateTime::parse_from_rfc2822(text).ok());
    if let Some(date) = parsed {
        return valid_date(date);
    }
    const NAIVE_FORMATS: [&str; 7] = [
        "%Y-%m-%dT%H:%M:%S%.f",
        "%Y-%m-%d %H:%M:%S%.f",
        "%Y-%m-%dT%H:%M",
        "%Y-%m-%d %H:%M",
        "%m/%d/%Y %H:%M:%S",
        "%m/%d/%Y %I:%M:%S %p",
        "%m/%d/%Y %H:%M",
    ];
    const DATE_FORMATS: [&str; 4] = ["%Y-%m-%d", "%m/%d/%Y", "%d %B %Y", "%B %d, %Y"];
    let naive = NAIVE_FORMATS
        .iter()
        .find_map(|format| NaiveDateTime::parse_from_str(text, format).ok())
        .or_else(|| {
            DATE_FORMATS
                .iter()
                .find_map(|format| NaiveDate::parse_from_str(text, format).ok())
                .and_then(|date| date.and_hms_opt(0, 0, 0))
        })?;
    let offset = match local_zone.from_local_datetime(&naive) {
        LocalResult::Single(value) | LocalResult::Ambiguous(value, _) => value.offset().fix(),
        LocalResult::None => local_zone.offset_from_utc_datetime(&naive).fix(),
    };
    valid_date(offset.from_local_datetime(&naive).single()?)
}

/// `DateTimeOffset.TryParseExact(text, "O")`: `yyyy-MM-ddTHH:mm:ss.fffffff` then `Z`, an offset
/// or nothing (local time).
pub fn parse_round_trip(text: &str, local_zone: Tz) -> Option<Date> {
    let bytes = text.as_bytes();
    if !text.is_ascii() || bytes.len() < 27 {
        return None;
    }
    let digits = |range: std::ops::Range<usize>| bytes[range].iter().all(u8::is_ascii_digit);
    let separators = [(4, b'-'), (7, b'-'), (10, b'T'), (13, b':'), (16, b':'), (19, b'.')];
    let shape = separators.iter().all(|&(at, c)| bytes[at] == c)
        && [0..4, 5..7, 8..10, 11..13, 14..16, 17..19, 20..27]
            .into_iter()
            .all(digits);
    let suffix = &text[27..];
    let offset = suffix.is_empty()
        || suffix == "Z"
        || (suffix.len() == 6
            && matches!(bytes[27], b'+' | b'-')
            && digits(28..30)
            && bytes[30] == b':'
            && digits(31..33));
    if shape && offset {
        parse_lenient(text, local_zone)
    } else {
        None
    }
}

fn valid_date(date: Date) -> Option<Date> {
    let truncated = date.with_nanosecond(date.nanosecond() / 100 * 100)?;
    let offset = date.offset().local_minus_utc();
    let dotnet_offset = offset % 60 == 0 && offset.abs() <= 14 * 3600;
    (dotnet_offset && in_dotnet_range(&truncated.naive_utc()) && in_dotnet_range(&truncated.naive_local()))
        .then_some(truncated)
}

/// Convert date to human-readable date and vice versa.
#[derive(Debug, Clone, clap::Args)]
pub struct Args {
    /// Input to convert in long or Date supported format "ISO 8601" example 2023-11-22T19:58:07.0000000+00:00.
    #[arg(short, long, allow_hyphen_values = true)]
    input: String,
    /// Epoch to use. Supported format: "ISO 8601" example 1970-01-01T00:00:00.0000000+00:00.
    #[arg(short, long)]
    epoch: Option<String>,
    /// Timezone to use, as a Windows or IANA id. `-tz` of the original is `--tz` here.
    #[arg(long, visible_alias = "tz")]
    timezone: Option<String>,
    /// Format to use, default Seconds.
    #[arg(short, long, value_enum, ignore_case = true, default_value = "seconds")]
    format: DateFormat,
}

pub struct CliOutput {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

pub fn execute(args: &Args, env: &Environment) -> CliOutput {
    match execute_inner(args, env) {
        Ok(output) => CliOutput {
            code: 0,
            stdout: output + "\n",
            stderr: String::new(),
        },
        Err(error) => CliOutput {
            code: -1,
            stdout: String::new(),
            stderr: Message::key(error).to_english(ENGLISH) + "\n",
        },
    }
}

fn execute_inner(args: &Args, env: &Environment) -> Result<String, &'static str> {
    if args.input.trim().is_empty() {
        return Err("InvalidValue");
    }
    let epoch = match args.epoch.as_deref().filter(|epoch| !epoch.trim().is_empty()) {
        Some(epoch) => parse_round_trip(epoch, env.local_zone).ok_or("InvalidEpochCommand")?,
        None => unix_epoch(),
    };
    if let Ok(number) = args.input.parse::<i64>() {
        let date = convert_to_date(number, &epoch, args.format).ok_or("InvalidValue")?;
        let zone = match args.timezone.as_deref().filter(|zone| !zone.trim().is_empty()) {
            Some(zone) => resolve_time_zone(zone).ok_or("InvalidTimeZoneCommand")?,
            None => env.local_zone,
        };
        return Ok(format_iso(&convert_time(&date, zone)));
    }
    let date = parse_round_trip(&args.input, env.local_zone).ok_or("InvalidDateTimeCommand")?;
    Ok(convert_to_long(&date, &epoch, args.format).to_string())
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    let output = execute(&args, &Environment::system());
    print!("{}", output.stdout);
    eprint!("{}", output.stderr);
    Ok(output.code)
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;

    const PST: &str = "Pacific Standard Time";

    fn env() -> Environment {
        Environment {
            now: "2024-06-15T12:34:56.789Z".parse().unwrap(),
            local_zone: Tz::UTC,
        }
    }

    fn date(text: &str) -> Date {
        parse_lenient(text, Tz::UTC).unwrap()
    }

    fn settings(time_zone: &str, format: DateFormat, epoch: Option<&str>) -> Settings {
        Settings {
            time_zone: time_zone.into(),
            format,
            use_custom_epoch: epoch.is_some(),
            custom_epoch: epoch.map_or_else(|| format_iso(&unix_epoch()), |e| format_iso(&date(e))),
        }
    }

    const COMPONENTS: [DateComponent; 7] = [
        DateComponent::Year,
        DateComponent::Month,
        DateComponent::Day,
        DateComponent::Hour,
        DateComponent::Minute,
        DateComponent::Second,
        DateComponent::Millisecond,
    ];

    fn field(fields: &DateFields, component: DateComponent) -> i64 {
        match component {
            DateComponent::Year => i64::from(fields.year),
            DateComponent::Month => i64::from(fields.month),
            DateComponent::Day => i64::from(fields.day),
            DateComponent::Hour => i64::from(fields.hour),
            DateComponent::Minute => i64::from(fields.minute),
            DateComponent::Second => i64::from(fields.second),
            DateComponent::Millisecond => i64::from(fields.millisecond),
        }
    }

    /// Types the epoch into its seven number boxes, like the GUI tests do.
    fn type_epoch(settings: &mut Settings, epoch: &str) {
        let fields = DateFields::of(&date(epoch));
        let current = format_iso(&env().today());
        for component in COMPONENTS {
            let response = change_epoch(
                &ChangeRequest {
                    settings: settings.clone(),
                    date: current.clone(),
                    component,
                    value: field(&fields, component).to_string(),
                },
                &env(),
            );
            settings.custom_epoch = response.view.expect("epoch change").custom_epoch;
        }
    }

    /// Types the wall-clock fields of `typed` into the date boxes, starting from today.
    fn type_date(settings: &Settings, typed: &str) -> DateView {
        let fields = DateFields::of(&date(typed));
        let mut view = convert_date(
            &DateRequest {
                settings: settings.clone(),
                date: format_iso(&env().today()),
            },
            &env(),
        )
        .view
        .unwrap();
        for component in COMPONENTS {
            let response = change_date(
                &ChangeRequest {
                    settings: settings.clone(),
                    date: view.date.clone(),
                    component,
                    value: field(&fields, component).to_string(),
                },
                &env(),
            );
            view = response.view.expect("date change");
        }
        view
    }

    fn timestamp_view(settings: &Settings, timestamp: i64) -> DateView {
        let request = TimestampRequest {
            settings: settings.clone(),
            timestamp: timestamp.to_string(),
        };
        convert_timestamp(&request, &env()).view.unwrap()
    }

    fn assert_shows(view: &DateView, expected: &str) {
        let expected = date(expected);
        assert_eq!(view.fields, DateFields::of(&expected), "{}", view.iso);
        assert_eq!(view.iso, format_iso(&expected));
    }

    // DateTimeHelperTests: ConvertToLong and ConvertToDateTimeUtc, with UTC and "local" parsing
    // (the same instants, so each row runs once per variant).
    const UNIX_SECONDS: [(&str, i64); 3] = [
        ("1970-01-01T00:00:00.000Z", 0),
        ("2023-11-22T19:58:07.000Z", 1700683087),
        ("1900-11-22T19:58:07.000Z", -2180836913),
    ];
    const UNIX_MILLISECONDS: [(&str, i64); 3] = [
        ("1970-01-01T00:00:00.000Z", 0),
        ("2023-11-22T19:58:07.000Z", 1700683087000),
        ("1900-11-22T19:58:07.000Z", -2180836913000),
    ];
    const TICKS: [(&str, i64); 4] = [
        ("1970-01-01T00:00:00.000Z", 621355968000000000),
        ("2023-11-22T19:58:07.000Z", 638362798870000000),
        ("2022-06-15T03:23:50.000Z", 637908602300000000),
        ("1900-11-22T19:58:07.000Z", 599547598870000000),
    ];
    const CUSTOM_SECONDS: [(&str, &str, i64); 3] = [
        ("1970-01-01T00:00:00.000Z", "1870-01-01T00:00:00.000Z", 3155673600),
        ("2023-11-22T19:58:07.000Z", "1870-01-01T00:00:00.000Z", 4856356687),
        ("1900-11-22T19:58:07.000Z", "1870-01-01T00:00:00.000Z", 974836687),
    ];
    const CUSTOM_MILLISECONDS: [(&str, &str, i64); 3] = [
        ("1970-01-01T00:00:00.000Z", "1870-01-01T00:00:00.000Z", 3155673600000),
        ("2023-11-22T19:58:07.000Z", "1870-01-01T00:00:00.000Z", 4856356687000),
        ("1900-11-22T19:58:07.000Z", "1870-01-01T00:00:00.000Z", 974836687000),
    ];
    const CUSTOM_TICKS: [(&str, &str, i64); 4] = [
        (
            "1970-01-01T00:00:00.000Z",
            "1870-01-01T00:00:00.000Z",
            621355968000000000,
        ),
        (
            "2023-11-22T19:58:07.000Z",
            "1870-01-01T00:00:00.000Z",
            638362798870000000,
        ),
        (
            "2022-06-15T03:23:50.000Z",
            "1870-01-01T00:00:00.000Z",
            637908602300000000,
        ),
        (
            "1900-11-22T19:58:07.000Z",
            "1970-01-01T00:00:00.000Z",
            599547598870000000,
        ),
    ];

    fn helper_rows() -> Vec<(&'static str, &'static str, i64, DateFormat)> {
        let unix = "1970-01-01T00:00:00.000Z";
        let mut rows = Vec::new();
        rows.extend(UNIX_SECONDS.map(|(d, n)| (d, unix, n, DateFormat::Seconds)));
        rows.extend(UNIX_MILLISECONDS.map(|(d, n)| (d, unix, n, DateFormat::Milliseconds)));
        rows.extend(TICKS.map(|(d, n)| (d, unix, n, DateFormat::Ticks)));
        rows.extend(CUSTOM_SECONDS.map(|(d, e, n)| (d, e, n, DateFormat::Seconds)));
        rows.extend(CUSTOM_MILLISECONDS.map(|(d, e, n)| (d, e, n, DateFormat::Milliseconds)));
        rows.extend(CUSTOM_TICKS.map(|(d, e, n)| (d, e, n, DateFormat::Ticks)));
        rows
    }

    #[test]
    fn helper_converts_to_long() {
        for local_zone in [Tz::UTC, Tz::America__Los_Angeles] {
            for (text, epoch, expected, format) in helper_rows() {
                let value = parse_lenient(text, local_zone).unwrap();
                assert_eq!(
                    convert_to_long(&value, &date(epoch), format),
                    expected,
                    "{text} {epoch} {format:?}"
                );
            }
        }
    }

    #[test]
    fn helper_converts_to_date() {
        for local_zone in [Tz::UTC, Tz::America__Los_Angeles] {
            for (text, epoch, number, format) in helper_rows() {
                let expected = parse_lenient(text, local_zone).unwrap();
                let actual = convert_to_date(number, &date(epoch), format).unwrap();
                assert_eq!(actual, expected, "{text} {epoch} {format:?}");
            }
        }
    }

    #[test]
    fn helper_change_year_to_zero_or_less_gives_today() {
        let result = change_date_time(
            -1,
            &date("1970-01-01T00:00:00.000Z"),
            Tz::UTC,
            DateComponent::Year,
            &env(),
        );
        assert_eq!(result, Some(date("2024-06-15T00:00:00Z")));
    }

    #[test]
    fn helper_changes_year() {
        for (text, value, expected) in [
            ("1970-01-01T00:00:00.000Z", 1971, "1971-01-01T00:00:00.000Z"),
            ("2023-02-28T00:00:00.000Z", 2024, "2024-02-28T00:00:00.000Z"),
            ("2024-02-29T00:00:00.000Z", 2023, "2023-02-28T00:00:00.000Z"),
        ] {
            let result = change_date_time(value, &date(text), Tz::UTC, DateComponent::Year, &env());
            assert_eq!(result, Some(date(expected)), "{text}");
        }
    }

    #[test]
    fn helper_changes_millisecond() {
        let result = change_date_time(
            1000,
            &date("2023-12-31T23:59:59.000Z"),
            Tz::UTC,
            DateComponent::Millisecond,
            &env(),
        );
        assert_eq!(result, Some(date("2024-01-01T00:00:00.000Z")));
    }

    #[test]
    fn change_out_of_range_is_invalid() {
        let target = date("9999-12-31T00:00:00Z");
        assert_eq!(change_date_time(32, &target, Tz::UTC, DateComponent::Day, &env()), None);
        assert_eq!(
            change_date_time(10000, &target, Tz::UTC, DateComponent::Year, &env()),
            None
        );
        let response = change_date(
            &ChangeRequest {
                settings: settings("UTC", DateFormat::Seconds, None),
                date: format_iso(&target),
                component: DateComponent::Month,
                value: "abc".into(),
            },
            &env(),
        );
        assert_eq!(response.error, Some(Message::key("InvalidValue")));
        assert_eq!(response.view, None);
    }

    // DateConverterGuiToolTests. The two "unix epoch" date-to-timestamp theories are skipped as
    // flaky in the original; they pass here because "today" is pinned.
    #[test]
    fn gui_date_to_timestamp_with_custom_epoch() {
        let epoch = "1870-01-01T00:00:00.0000000Z";
        for (format, scale) in [(DateFormat::Seconds, 1_i64), (DateFormat::Milliseconds, 1000)] {
            for (typed, zone, expected) in [
                ("1870-01-01T00:00:00.0000000+00:00", "UTC", 0),
                ("1923-11-23T19:58:07.0000000+00:00", "UTC", 1700683087),
                ("1800-11-22T19:58:07.0000000+00:00", "UTC", -2180836913),
                ("2024-01-01T00:00:00.0000000-08:00", PST, 4859769600),
                ("1923-11-23T19:58:07.0000000-08:00", PST, 1700711887),
                ("2024-11-22T19:58:07.0000000-08:00", PST, 4888007887),
            ] {
                let mut settings = settings(zone, format, None);
                settings.use_custom_epoch = true;
                type_epoch(&mut settings, epoch);
                let view = type_date(&settings, typed);
                assert_eq!(view.timestamp, (expected * scale).to_string(), "{typed} {format:?}");
                assert_eq!(view.iso, format_iso(&date(typed)));
            }
        }
    }

    #[test]
    fn gui_date_to_timestamp_with_unix_epoch() {
        for (format, scale) in [(DateFormat::Seconds, 1_i64), (DateFormat::Milliseconds, 1000)] {
            for (typed, zone, expected) in [
                ("1970-01-01T00:00:00.0000000+00:00", "UTC", 0),
                ("2023-11-22T19:58:07.0000000+00:00", "UTC", 1700683087),
                ("1900-11-22T19:58:07.0000000+00:00", "UTC", -2180836913),
                ("1970-01-01T00:00:00.0000000-08:00", PST, 28800),
                ("2023-11-22T19:58:07.0000000-08:00", PST, 1700711887),
                ("1900-11-22T19:58:07.0000000-08:00", PST, -2180808113),
            ] {
                let view = type_date(&settings(zone, format, None), typed);
                assert_eq!(view.timestamp, (expected * scale).to_string(), "{typed} {format:?}");
                assert_eq!(view.iso, format_iso(&date(typed)));
            }
        }
    }

    #[test]
    fn gui_timestamp_to_date_with_custom_epoch() {
        for (format, scale) in [(DateFormat::Seconds, 1_i64), (DateFormat::Milliseconds, 1000)] {
            for (timestamp, epoch, zone, expected) in [
                (0, "1870-01-01T00:00:00.0000000Z", "UTC", "1870-01-01T00:00:00.0000000Z"),
                (
                    1700683087,
                    "1870-01-01T00:00:00.0000000Z",
                    "UTC",
                    "1923-11-23T19:58:07.0000000Z",
                ),
                (
                    -2180836913,
                    "1870-01-01T00:00:00.0000000Z",
                    "UTC",
                    "1800-11-22T19:58:07.0000000Z",
                ),
                (
                    0,
                    "2024-01-01T00:00:00.0000000Z",
                    PST,
                    "2023-12-31T16:00:00.0000000-08:00",
                ),
                (
                    1700683087,
                    "1870-01-01T00:00:00.0000000Z",
                    PST,
                    "1923-11-23T11:58:07.0000000-08:00",
                ),
                (
                    -2180836913,
                    "2024-01-01T00:00:00.0000000Z",
                    PST,
                    "1954-11-22T11:58:07.0000000-08:00",
                ),
            ] {
                let mut settings = settings(zone, format, None);
                settings.use_custom_epoch = true;
                type_epoch(&mut settings, epoch);
                let view = timestamp_view(&settings, timestamp * scale);
                assert_shows(&view, expected);
                assert_eq!(view.timestamp, (timestamp * scale).to_string());
            }
        }
    }

    #[test]
    fn gui_timestamp_to_date_with_unix_epoch() {
        for (format, scale) in [(DateFormat::Seconds, 1_i64), (DateFormat::Milliseconds, 1000)] {
            for (timestamp, zone, expected) in [
                (0, "UTC", "1970-01-01T00:00:00.0000000Z"),
                (1700683087, "UTC", "2023-11-22T19:58:07.0000000Z"),
                (-2180836913, "UTC", "1900-11-22T19:58:07.0000000Z"),
                (0, PST, "1969-12-31T16:00:00.0000000-08:00"),
                (1700683087, PST, "2023-11-22T11:58:07.0000000-08:00"),
                (-2180836913, PST, "1900-11-22T11:58:07.0000000-08:00"),
            ] {
                assert_shows(
                    &timestamp_view(&settings(zone, format, None), timestamp * scale),
                    expected,
                );
            }
        }
    }

    #[test]
    fn gui_iso_to_timestamp_and_date() {
        let rows = [
            (
                "1870-01-01T00:00:00.0000000+00:00",
                "UTC",
                "1870-01-01T00:00:00.0000000+00:00",
                0_i64,
                589799232000000000_i64,
            ),
            (
                "1800-11-22T19:58:07.0000000+00:00",
                "UTC",
                "1800-11-22T19:58:07.0000000+00:00",
                -2180836913,
                567990862870000000,
            ),
            (
                "2024-01-01T00:00:00.0000000-08:00",
                "UTC",
                "2024-01-01T08:00:00.0000000+00:00",
                4859769600,
                638396928000000000,
            ),
            (
                "1923-11-23T19:58:07.0000000-08:00",
                PST,
                "1923-11-23T19:58:07.0000000-08:00",
                1700711887,
                606806350870000000,
            ),
            (
                "2024-01-01T08:00:00.0000000+00:00",
                PST,
                "2024-01-01T00:00:00.0000000-08:00",
                4859769600,
                638396928000000000,
            ),
            (
                "2024-11-22T19:58:07.0000000+09:00",
                PST,
                "2024-11-22T02:58:07.0000000-08:00",
                4887946687,
                638678698870000000,
            ),
        ];
        for (format, scale) in [
            (DateFormat::Seconds, 1_i64),
            (DateFormat::Milliseconds, 1000),
            (DateFormat::Ticks, 0),
        ] {
            for (iso, zone, expected, timestamp, ticks) in rows {
                let mut settings = settings(zone, format, None);
                settings.use_custom_epoch = true;
                type_epoch(&mut settings, "1870-01-01T00:00:00.0000000Z");
                let view = convert_iso(
                    &IsoRequest {
                        settings,
                        iso: iso.into(),
                    },
                    &env(),
                )
                .view
                .unwrap();
                assert_shows(&view, expected);
                let expected_timestamp = if format == DateFormat::Ticks {
                    ticks
                } else {
                    timestamp * scale
                };
                assert_eq!(view.timestamp, expected_timestamp.to_string(), "{iso} {format:?}");
            }
        }
    }

    #[test]
    fn gui_date_to_ticks() {
        for (typed, zone, expected) in [
            ("1870-01-01T00:00:00.0000000+00:00", "UTC", 589799232000000000_i64),
            ("1923-11-23T19:58:07.0000000+00:00", "UTC", 606806062870000000),
            ("2024-11-22T19:58:07.0000000+00:00", "UTC", 638679022870000000),
            ("2024-01-01T00:00:00.0000000-08:00", PST, 638396928000000000),
            ("1923-11-23T19:58:07.0000000-08:00", PST, 606806350870000000),
            ("2024-11-22T19:58:07.0000000-08:00", PST, 638679310870000000),
        ] {
            let view = type_date(&settings(zone, DateFormat::Ticks, None), typed);
            assert_eq!(view.timestamp, expected.to_string(), "{typed}");
            assert_eq!(view.iso, format_iso(&date(typed)));
        }
    }

    #[test]
    fn gui_ticks_to_date() {
        for (ticks, zone, expected) in [
            (0, "UTC", "0001-01-01T00:00:00.0000000Z"),
            (638362798870000000, "UTC", "2023-11-22T19:58:07.0000000Z"),
            (599547598870000000, "UTC", "1900-11-22T19:58:07.0000000Z"),
            (0, PST, "0001-01-01T00:00:00.0000000+00:00"),
            (638362798870000000, PST, "2023-11-22T11:58:07.0000000-08:00"),
            (599547598870000000, PST, "1900-11-22T11:58:07.0000000-08:00"),
        ] {
            assert_shows(
                &timestamp_view(&settings(zone, DateFormat::Ticks, None), ticks),
                expected,
            );
        }
    }

    #[test]
    fn gui_iso_requires_an_offset() {
        for iso in ["", "2024-01-01T00:00:00", "not a date +01:00"] {
            let response = convert_iso(
                &IsoRequest {
                    settings: settings("UTC", DateFormat::Seconds, None),
                    iso: iso.into(),
                },
                &env(),
            );
            assert_eq!(response.error, Some(Message::key("InvalidValue")), "{iso}");
        }
    }

    #[test]
    fn view_reports_dst_and_local_time() {
        let view = convert_date(
            &DateRequest {
                settings: settings("America/Los_Angeles", DateFormat::Seconds, None),
                date: "2024-07-01T12:00:00Z".into(),
            },
            &env(),
        )
        .view
        .unwrap();
        assert_eq!(
            view.dst,
            DstInformation {
                daylight_saving: "DaylightSavingTime",
                offset: "-07:00:00".into(),
                utc_ticks: "638554320000000000".into(),
                local_date_time: "2024/07/01 12:00:00".into(),
                utc_date_time: "2024/07/01 12:00:00".into(),
            }
        );
        assert_eq!(view.iso, "2024-07-01T05:00:00.0000000-07:00");

        let ambiguous = convert_date(
            &DateRequest {
                settings: settings(PST, DateFormat::Seconds, None),
                date: "2024-11-03T08:30:00Z".into(),
            },
            &env(),
        );
        assert_eq!(ambiguous.view.unwrap().dst.daylight_saving, "DSTAmbiguousTime");

        let winter = convert_date(
            &DateRequest {
                settings: settings(PST, DateFormat::Seconds, None),
                date: "2024-01-01T00:00:00Z".into(),
            },
            &env(),
        );
        assert_eq!(winter.view.unwrap().dst.daylight_saving, "SupportsDaylightSavingTime");

        let kolkata = convert_date(
            &DateRequest {
                settings: settings("Asia/Kolkata", DateFormat::Seconds, None),
                date: "2024-01-01T00:00:00Z".into(),
            },
            &env(),
        );
        let dst = kolkata.view.unwrap().dst;
        assert_eq!(dst.daylight_saving, "DisabledDaylightSavingTime");
        assert_eq!(dst.offset, "05:30:00");

        let daylight_saving_in = |date: &str| {
            let request = DateRequest {
                settings: settings("Asia/Shanghai", DateFormat::Seconds, None),
                date: date.into(),
            };
            convert_date(&request, &env()).view.unwrap().dst.daylight_saving
        };
        assert_eq!(daylight_saving_in("2024-01-01T00:00:00Z"), "DisabledDaylightSavingTime");
        assert_eq!(daylight_saving_in("1988-01-01T00:00:00Z"), "SupportsDaylightSavingTime");
    }

    #[test]
    fn now_uses_format_and_epoch() {
        let unix = settings("UTC", DateFormat::Seconds, None);
        assert_eq!(now_timestamp(&unix, &env()).timestamp, "1718454896");
        let ticks = settings("UTC", DateFormat::Ticks, Some("1870-01-01T00:00:00Z"));
        assert_eq!(now_timestamp(&ticks, &env()).timestamp, "638540516967890000");
        let millis = settings("UTC", DateFormat::Milliseconds, Some("2024-06-15T12:00:00Z"));
        assert_eq!(now_timestamp(&millis, &env()).timestamp, "2096789");
    }

    #[test]
    fn accepts_windows_and_iana_time_zones() {
        assert_eq!(resolve_time_zone(PST), Some(Tz::America__Los_Angeles));
        assert_eq!(resolve_time_zone("europe/paris"), Some(Tz::Europe__Paris));
        assert_eq!(resolve_time_zone("UTC"), Some(Tz::UTC));
        assert_eq!(resolve_time_zone("Mars/Olympus"), None);
        let zones = time_zones(env().now);
        assert!(
            zones
                .iter()
                .any(|z| z.id == "America/Los_Angeles" && z.display_name.contains(PST))
        );
        assert_eq!(
            zones.iter().find(|z| z.id == "UTC").unwrap().display_name,
            "(UTC) Coordinated Universal Time"
        );
        assert!(zones.first().unwrap().display_name.starts_with("(UTC-1"));
    }

    #[test]
    fn initial_state_starts_today() {
        let state = initial_state(&env());
        assert_eq!(state.date, "2024-06-15T00:00:00.0000000+00:00");
        assert_eq!(state.custom_epoch, "1970-01-01T00:00:00.0000000+00:00");
        assert_eq!(state.local_time_zone, "UTC");
    }

    #[test]
    fn invoke_round_trips_json() {
        let response = invoke(
            "convertTimestamp",
            serde_json::json!({
                "timeZone": "UTC", "format": "seconds", "useCustomEpoch": false,
                "customEpoch": "1970-01-01T00:00:00Z", "timestamp": "1700683087"
            }),
        )
        .unwrap();
        assert_eq!(response["error"], Value::Null);
        assert_eq!(response["view"]["iso"], "2023-11-22T19:58:07.0000000+00:00");
        assert_eq!(response["view"]["fields"]["year"], 2023);
        assert_eq!(response["view"]["dst"]["utcTicks"], "638362798870000000");
    }

    #[derive(Parser)]
    struct Cli {
        #[command(flatten)]
        args: Args,
    }

    fn cli(input: &str, epoch: Option<&str>, zone: &str, format: &str) -> CliOutput {
        let mut arguments = vec!["date", "-i", input, "--timezone", zone, "-f", format];
        if let Some(epoch) = epoch {
            arguments.extend(["-e", epoch]);
        }
        execute(&Cli::try_parse_from(arguments).unwrap().args, &env())
    }

    #[test]
    fn cli_invalid_input() {
        for input in ["", " "] {
            let output = cli(input, None, "UTC", "Seconds");
            assert_eq!(output.code, -1);
            assert_eq!(output.stderr, "Please specify an input number or date\n");
        }
        assert!(Cli::try_parse_from(["date"]).is_err());
        assert_eq!(
            cli("yesterday", None, "UTC", "Seconds").stderr,
            "Unable to parse date\n"
        );
        assert_eq!(
            cli("0", Some("1870"), "UTC", "Seconds").stderr,
            "Unable to parse epoch\n"
        );
        let zone_error = cli("0", None, "Mars/Olympus", "Seconds").stderr;
        assert!(zone_error.starts_with("Unable to find the Timezone Provided please check"));
        assert!(zone_error.contains("default-time-zones?view=windows-11&WT.mc_id=DT-MVP-5001664"));
        assert!(zone_error.ends_with("#time-zones\n"));
    }

    #[test]
    fn cli_date_to_timestamp() {
        let custom = "1870-01-01T00:00:00.0000000Z";
        let rows = [
            ("1870-01-01T00:00:00.0000000Z", Some(custom), 0),
            ("1923-11-23T19:58:07.0000000Z", Some(custom), 1700683087),
            ("1800-11-22T19:58:07.0000000Z", Some(custom), -2180836913),
            ("1970-01-01T00:00:00.0000000Z", None, 0),
            ("2023-11-22T19:58:07.0000000Z", None, 1700683087),
            ("1900-11-22T19:58:07.0000000Z", None, -2180836913),
        ];
        for (format, scale) in [("Seconds", 1_i64), ("Milliseconds", 1000)] {
            for zone in [PST, "UTC"] {
                for (input, epoch, expected) in rows {
                    let output = cli(input, epoch, zone, format);
                    assert_eq!(output.code, 0, "{}", output.stderr);
                    assert_eq!(output.stdout.trim(), (expected * scale).to_string(), "{input} {format}");
                }
            }
        }
    }

    #[test]
    fn cli_timestamp_to_date() {
        let custom = "1870-01-01T00:00:00.0000000Z";
        let later = "2024-01-01T00:00:00.0000000Z";
        let rows = [
            (0, Some(custom), "UTC", "1870-01-01T00:00:00.0000000+00:00"),
            (1700683087, Some(custom), "UTC", "1923-11-23T19:58:07.0000000+00:00"),
            (-2180836913, Some(custom), "UTC", "1800-11-22T19:58:07.0000000+00:00"),
            (0, Some(later), PST, "2023-12-31T16:00:00.0000000-08:00"),
            (1700683087, Some(custom), PST, "1923-11-23T11:58:07.0000000-08:00"),
            (-2180836913, Some(later), PST, "1954-11-22T11:58:07.0000000-08:00"),
            (0, None, "UTC", "1970-01-01T00:00:00.0000000+00:00"),
            (1700683087, None, "UTC", "2023-11-22T19:58:07.0000000+00:00"),
            (-2180836913, None, "UTC", "1900-11-22T19:58:07.0000000+00:00"),
            (0, None, PST, "1969-12-31T16:00:00.0000000-08:00"),
            (1700683087, None, PST, "2023-11-22T11:58:07.0000000-08:00"),
            (-2180836913, None, PST, "1900-11-22T11:58:07.0000000-08:00"),
        ];
        for (format, scale) in [("Seconds", 1_i64), ("Milliseconds", 1000)] {
            for (timestamp, epoch, zone, expected) in rows {
                let output = cli(&(timestamp * scale).to_string(), epoch, zone, format);
                assert_eq!(output.code, 0, "{}", output.stderr);
                assert_eq!(output.stdout.trim(), expected, "{timestamp} {format}");
            }
        }
    }

    #[test]
    fn cli_ticks() {
        for zone in ["UTC", PST] {
            for (input, expected) in [
                ("1870-01-01T00:00:00.0000000Z", 589799232000000000_i64),
                ("1923-11-23T19:58:07.0000000Z", 606806062870000000),
                ("1800-11-22T19:58:07.0000000Z", 567990862870000000),
            ] {
                assert_eq!(cli(input, None, zone, "Ticks").stdout.trim(), expected.to_string());
            }
        }
        for (ticks, zone, expected) in [
            (0, "UTC", "0001-01-01T00:00:00.0000000+00:00"),
            (638362798870000000_i64, "UTC", "2023-11-22T19:58:07.0000000+00:00"),
            (599547598870000000, "UTC", "1900-11-22T19:58:07.0000000+00:00"),
            (0, PST, "0001-01-01T00:00:00.0000000+00:00"),
            (638362798870000000, PST, "2023-11-22T11:58:07.0000000-08:00"),
            (599547598870000000, PST, "1900-11-22T11:58:07.0000000-08:00"),
        ] {
            assert_eq!(cli(&ticks.to_string(), None, zone, "ticks").stdout.trim(), expected);
        }
    }

    #[test]
    fn cli_requires_round_trip_format() {
        assert_eq!(cli("2023-11-22T19:58:07Z", None, "UTC", "Seconds").code, -1);
        assert_eq!(
            cli("2023-11-22T19:58:07.0000000+01:00", None, "UTC", "Seconds")
                .stdout
                .trim(),
            "1700679487"
        );
        let tz_alias = Cli::try_parse_from(["date", "-i", "0", "--tz", PST]).unwrap();
        assert_eq!(
            execute(&tz_alias.args, &env()).stdout.trim(),
            "1969-12-31T16:00:00.0000000-08:00"
        );
    }

    #[test]
    fn rejects_offsets_beyond_fourteen_hours() {
        assert_eq!(
            cli("2023-11-22T19:58:07.0000000+15:00", None, "UTC", "Seconds")
                .stderr
                .trim(),
            "Unable to parse date"
        );
        assert!(parse_lenient("2023-11-22T19:58:07-15:00", Tz::UTC).is_none());
    }

    #[test]
    fn accepts_offsets_up_to_fourteen_hours() {
        assert_eq!(
            cli("2023-11-22T19:58:07.0000000+14:00", None, "UTC", "Ticks")
                .stdout
                .trim(),
            "638362294870000000"
        );
    }
}
