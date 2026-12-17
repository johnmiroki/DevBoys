use std::cmp::Ordering;

use devtoys_api::{Icon, ToolEntry, ToolInfo, ToolResult, call, unknown_operation};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::message::Message;

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "SemVerTool",
        group: crate::GROUP.id,
        icon: Icon::fluent('\u{F77C}'),
        strings: "SemVerTool",
        accepted_data_types: &[],
    },
    invoke,
};

const ENGLISH: &[(&str, &str)] = &[
    (
        "InvalidVersion",
        "{0} isn't a valid semantic version (MAJOR.MINOR.PATCH[-PRERELEASE][+BUILD])",
    ),
    ("InvalidRange", "{0} isn't a valid npm version range"),
];

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "analyze" => call(payload, |r: AnalyzeRequest| Ok(analyze(&r))),
        _ => unknown_operation(op),
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AnalyzeRequest {
    version: String,
    #[serde(default)]
    other: String,
    #[serde(default)]
    range: String,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct AnalyzeResponse {
    version: Option<VersionView>,
    version_error: Option<Message>,
    comparison: Option<Comparison>,
    other_error: Option<Message>,
    range: Option<RangeMatch>,
    range_error: Option<Message>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionView {
    pub normalized: String,
    pub major: String,
    pub minor: String,
    pub patch: String,
    pub prerelease: Vec<String>,
    pub build: Vec<String>,
    pub next_major: String,
    pub next_minor: String,
    pub next_patch: String,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Comparison {
    /// -1, 0 or 1 for the first version being lower, equal or higher in precedence.
    pub order: i8,
    /// The part that decides: `Major`, `Minor`, `Patch`, `Prerelease` or `Equal`.
    pub decided_by: &'static str,
    pub build_ignored: bool,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RangeMatch {
    pub satisfies: bool,
    /// The range as npm `new Range(range).range` writes it.
    pub comparators: String,
}

fn invalid_version(text: &str) -> Message {
    Message::key_with("InvalidVersion", vec![Message::text(text.trim())])
}

fn analyze(request: &AnalyzeRequest) -> AnalyzeResponse {
    let mut response = AnalyzeResponse::default();
    let version = match Version::parse(&request.version) {
        Ok(version) => version,
        Err(error) => {
            response.version_error = Some(error);
            return response;
        }
    };
    response.version = Some(version.view());
    if !request.other.trim().is_empty() {
        match Version::parse(&request.other) {
            Ok(other) => response.comparison = Some(version.compare(&other)),
            Err(error) => response.other_error = Some(error),
        }
    }
    if !request.range.trim().is_empty() {
        match Range::parse(&request.range) {
            Ok(range) => {
                response.range = Some(RangeMatch {
                    satisfies: range.test(&version),
                    comparators: range.to_string(),
                })
            }
            Err(error) => response.range_error = Some(error),
        }
    }
    response
}

/// A semantic version whose numbers are kept as decimal text, so any size the semver.org grammar allows is exact.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    major: String,
    minor: String,
    patch: String,
    prerelease: Vec<String>,
    build: Vec<String>,
}

fn is_numeric_identifier(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit()) && (text == "0" || !text.starts_with('0'))
}

fn is_alphanumeric_identifier(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

fn is_prerelease_identifier(text: &str) -> bool {
    is_alphanumeric_identifier(text) && (!text.bytes().all(|b| b.is_ascii_digit()) || is_numeric_identifier(text))
}

fn split_identifiers(text: &str, valid: fn(&str) -> bool) -> Option<Vec<String>> {
    text.split('.').map(|id| valid(id).then(|| id.to_owned())).collect()
}

/// Splits `[core][-prerelease][+build]`, checking the prerelease and build identifiers of semver.org 2.0.0.
fn split_version(text: &str) -> Option<(&str, Vec<String>, Vec<String>)> {
    let (rest, build) = match text.split_once('+') {
        Some((rest, build)) => (rest, split_identifiers(build, is_alphanumeric_identifier)?),
        None => (text, Vec::new()),
    };
    let (core, prerelease) = match rest.split_once('-') {
        Some((core, prerelease)) => (core, split_identifiers(prerelease, is_prerelease_identifier)?),
        None => (rest, Vec::new()),
    };
    Some((core, prerelease, build))
}

fn increment(number: &str) -> String {
    let mut digits: Vec<u8> = number.bytes().collect();
    for digit in digits.iter_mut().rev() {
        if *digit == b'9' {
            *digit = b'0';
        } else {
            *digit += 1;
            return String::from_utf8(digits).unwrap_or_default();
        }
    }
    format!("1{}", String::from_utf8(digits).unwrap_or_default())
}

fn compare_numbers(a: &str, b: &str) -> Ordering {
    a.len().cmp(&b.len()).then_with(|| a.cmp(b))
}

/// semver.org 2.0.0 section 11: numeric identifiers compare numerically and below alphanumeric ones, which compare in
/// ASCII order; a longer list wins when every earlier identifier is equal.
fn compare_prerelease(a: &[String], b: &[String]) -> Ordering {
    match (a.is_empty(), b.is_empty()) {
        (true, true) => return Ordering::Equal,
        (true, false) => return Ordering::Greater,
        (false, true) => return Ordering::Less,
        _ => {}
    }
    for (x, y) in a.iter().zip(b) {
        let numeric = (
            x.bytes().all(|c| c.is_ascii_digit()),
            y.bytes().all(|c| c.is_ascii_digit()),
        );
        let order = match numeric {
            (true, true) => compare_numbers(x, y),
            (true, false) => Ordering::Less,
            (false, true) => Ordering::Greater,
            (false, false) => x.cmp(y),
        };
        if order != Ordering::Equal {
            return order;
        }
    }
    a.len().cmp(&b.len())
}

impl Version {
    /// Parses a version by the semver.org 2.0.0 grammar, allowing one leading `v` as npm does.
    pub fn parse(text: &str) -> Result<Version, Message> {
        let trimmed = text.trim();
        let body = trimmed.strip_prefix(['v', 'V']).unwrap_or(trimmed);
        Version::parse_strict(body).ok_or_else(|| invalid_version(text))
    }

    fn parse_strict(text: &str) -> Option<Version> {
        let (core, prerelease, build) = split_version(text)?;
        let mut numbers = core.split('.');
        let mut number = || numbers.next().filter(|n| is_numeric_identifier(n)).map(str::to_owned);
        let version = Version {
            major: number()?,
            minor: number()?,
            patch: number()?,
            prerelease,
            build,
        };
        numbers.next().is_none().then_some(version)
    }

    fn new(major: &str, minor: &str, patch: &str, prerelease: &[String]) -> Version {
        Version {
            major: major.to_owned(),
            minor: minor.to_owned(),
            patch: patch.to_owned(),
            prerelease: prerelease.to_vec(),
            build: Vec::new(),
        }
    }

    fn zero_prerelease(major: &str, minor: &str, patch: &str) -> Version {
        Version::new(major, minor, patch, &["0".to_owned()])
    }

    /// The version without build metadata, as npm's `SemVer.version`.
    pub fn precedence_text(&self) -> String {
        let mut text = format!("{}.{}.{}", self.major, self.minor, self.patch);
        if !self.prerelease.is_empty() {
            text += &format!("-{}", self.prerelease.join("."));
        }
        text
    }

    pub fn cmp_precedence(&self, other: &Version) -> Ordering {
        compare_numbers(&self.major, &other.major)
            .then_with(|| compare_numbers(&self.minor, &other.minor))
            .then_with(|| compare_numbers(&self.patch, &other.patch))
            .then_with(|| compare_prerelease(&self.prerelease, &other.prerelease))
    }

    pub fn compare(&self, other: &Version) -> Comparison {
        let parts = [
            ("Major", compare_numbers(&self.major, &other.major)),
            ("Minor", compare_numbers(&self.minor, &other.minor)),
            ("Patch", compare_numbers(&self.patch, &other.patch)),
            ("Prerelease", compare_prerelease(&self.prerelease, &other.prerelease)),
        ];
        let (decided_by, order) = parts
            .into_iter()
            .find(|(_, order)| *order != Ordering::Equal)
            .unwrap_or(("Equal", Ordering::Equal));
        Comparison {
            order: order as i8,
            decided_by,
            build_ignored: order == Ordering::Equal && self.build != other.build,
        }
    }

    /// npm `semver.inc` for `major`, `minor` and `patch`: a prerelease of the target version is released rather than
    /// bumped past.
    pub fn bump(&self, part: Part) -> Version {
        let pre = !self.prerelease.is_empty();
        match part {
            Part::Major if pre && self.minor == "0" && self.patch == "0" => Version::new(&self.major, "0", "0", &[]),
            Part::Major => Version::new(&increment(&self.major), "0", "0", &[]),
            Part::Minor if pre && self.patch == "0" => Version::new(&self.major, &self.minor, "0", &[]),
            Part::Minor => Version::new(&self.major, &increment(&self.minor), "0", &[]),
            Part::Patch if pre => Version::new(&self.major, &self.minor, &self.patch, &[]),
            Part::Patch => Version::new(&self.major, &self.minor, &increment(&self.patch), &[]),
        }
    }

    pub fn view(&self) -> VersionView {
        let mut normalized = self.precedence_text();
        if !self.build.is_empty() {
            normalized += &format!("+{}", self.build.join("."));
        }
        VersionView {
            normalized,
            major: self.major.clone(),
            minor: self.minor.clone(),
            patch: self.patch.clone(),
            prerelease: self.prerelease.clone(),
            build: self.build.clone(),
            next_major: self.bump(Part::Major).precedence_text(),
            next_minor: self.bump(Part::Minor).precedence_text(),
            next_patch: self.bump(Part::Patch).precedence_text(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Part {
    Major,
    Minor,
    Patch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Operator {
    Equal,
    Less,
    LessOrEqual,
    Greater,
    GreaterOrEqual,
}

impl Operator {
    fn text(self) -> &'static str {
        match self {
            Operator::Equal => "",
            Operator::Less => "<",
            Operator::LessOrEqual => "<=",
            Operator::Greater => ">",
            Operator::GreaterOrEqual => ">=",
        }
    }
}

/// One comparator of an npm range; `None` is npm's `ANY`, which every version passes.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Comparator(Option<(Operator, Version)>);

impl Comparator {
    fn new(operator: Operator, version: Version) -> Comparator {
        Comparator(Some((operator, version)))
    }

    fn value(&self) -> String {
        match &self.0 {
            None => String::new(),
            Some((operator, version)) => format!("{}{}", operator.text(), version.precedence_text()),
        }
    }

    fn is_null_set(&self) -> bool {
        self.value() == "<0.0.0-0"
    }

    fn test(&self, version: &Version) -> bool {
        let Some((operator, bound)) = &self.0 else {
            return true;
        };
        let order = version.cmp_precedence(bound);
        match operator {
            Operator::Equal => order == Ordering::Equal,
            Operator::Less => order == Ordering::Less,
            Operator::LessOrEqual => order != Ordering::Greater,
            Operator::Greater => order == Ordering::Greater,
            Operator::GreaterOrEqual => order != Ordering::Less,
        }
    }
}

/// A partial version of an npm range, `1`, `1.2`, `1.x`, `1.2.3-beta`; `None` stands for a missing or `x`/`*` part.
struct Partial {
    major: Option<String>,
    minor: Option<String>,
    patch: Option<String>,
    prerelease: Vec<String>,
}

impl Partial {
    fn parse(text: &str) -> Option<Partial> {
        let text = text.trim_start_matches(['v', '=']);
        let (core, prerelease, _) = split_version(text)?;
        let parts: Vec<&str> = core.split('.').collect();
        if parts.len() > 3 || (parts.len() < 3 && core.len() != text.len()) {
            return None;
        }
        let part = |index: usize| -> Option<Option<String>> {
            match parts.get(index) {
                None => Some(None),
                Some(&"x" | &"X" | &"*") => Some(None),
                Some(number) if is_numeric_identifier(number) => Some(Some((*number).to_owned())),
                Some(_) => None,
            }
        };
        Some(Partial {
            major: part(0)?,
            minor: part(1)?,
            patch: part(2)?,
            prerelease,
        })
    }
}

fn split_operator(token: &str) -> (&str, &str) {
    for operator in [">=", "<=", "~>", ">", "<", "=", "~", "^"] {
        if let Some(rest) = token.strip_prefix(operator) {
            return (operator, rest);
        }
    }
    ("", token)
}

fn gte(major: &str, minor: &str, patch: &str, prerelease: &[String]) -> Comparator {
    Comparator::new(Operator::GreaterOrEqual, Version::new(major, minor, patch, prerelease))
}

fn lt_zero(major: &str, minor: &str, patch: &str) -> Comparator {
    Comparator::new(Operator::Less, Version::zero_prerelease(major, minor, patch))
}

/// node-semver 7 `replaceTilde`.
fn tilde(partial: &Partial) -> Vec<Comparator> {
    match (&partial.major, &partial.minor, &partial.patch) {
        (None, _, _) => vec![Comparator(None)],
        (Some(major), None, _) => vec![gte(major, "0", "0", &[]), lt_zero(&increment(major), "0", "0")],
        (Some(major), Some(minor), None) => {
            vec![gte(major, minor, "0", &[]), lt_zero(major, &increment(minor), "0")]
        }
        (Some(major), Some(minor), Some(patch)) => vec![
            gte(major, minor, patch, &partial.prerelease),
            lt_zero(major, &increment(minor), "0"),
        ],
    }
}

/// node-semver 7 `replaceCaret` without `includePrerelease`.
fn caret(partial: &Partial) -> Vec<Comparator> {
    match (&partial.major, &partial.minor, &partial.patch) {
        (None, _, _) => vec![Comparator(None)],
        (Some(major), None, _) => vec![gte(major, "0", "0", &[]), lt_zero(&increment(major), "0", "0")],
        (Some(major), Some(minor), None) if major == "0" => {
            vec![gte(major, minor, "0", &[]), lt_zero(major, &increment(minor), "0")]
        }
        (Some(major), Some(minor), None) => vec![gte(major, minor, "0", &[]), lt_zero(&increment(major), "0", "0")],
        (Some(major), Some(minor), Some(patch)) => {
            let upper = if major != "0" {
                lt_zero(&increment(major), "0", "0")
            } else if minor != "0" {
                lt_zero(major, &increment(minor), "0")
            } else {
                lt_zero(major, minor, &increment(patch))
            };
            vec![gte(major, minor, patch, &partial.prerelease), upper]
        }
    }
}

/// node-semver 7 `replaceXRange` without `includePrerelease`, including plain comparators such as `>=1.2.3`.
fn x_range(operator: &str, partial: &Partial) -> Vec<Comparator> {
    let any_x = partial.patch.is_none() || partial.minor.is_none();
    let operator = if operator == "=" && any_x { "" } else { operator };
    let Some(major) = &partial.major else {
        return if operator == ">" || operator == "<" {
            vec![lt_zero("0", "0", "0")]
        } else {
            vec![Comparator(None)]
        };
    };
    match (&partial.minor, &partial.patch) {
        (Some(minor), Some(patch)) => {
            let operator = match operator {
                "<" => Operator::Less,
                "<=" => Operator::LessOrEqual,
                ">" => Operator::Greater,
                ">=" => Operator::GreaterOrEqual,
                _ => Operator::Equal,
            };
            vec![Comparator::new(
                operator,
                Version::new(major, minor, patch, &partial.prerelease),
            )]
        }
        (minor, _) if !operator.is_empty() => {
            let mut major = major.clone();
            let mut minor = minor.clone().unwrap_or_else(|| "0".to_owned());
            let x_minor = partial.minor.is_none();
            let operator = match operator {
                ">" => {
                    if x_minor {
                        major = increment(&major);
                        minor = "0".to_owned();
                    } else {
                        minor = increment(&minor);
                    }
                    ">="
                }
                "<=" => {
                    if x_minor {
                        major = increment(&major);
                    } else {
                        minor = increment(&minor);
                    }
                    "<"
                }
                other => other,
            };
            match operator {
                "<" => vec![lt_zero(&major, &minor, "0")],
                _ => vec![gte(&major, &minor, "0", &[])],
            }
        }
        (None, _) => vec![gte(major, "0", "0", &[]), lt_zero(&increment(major), "0", "0")],
        (Some(minor), None) => vec![gte(major, minor, "0", &[]), lt_zero(major, &increment(minor), "0")],
    }
}

/// node-semver 7 `hyphenReplace` without `includePrerelease`.
fn hyphen(from: &Partial, to: &Partial) -> Vec<Comparator> {
    let mut comparators = Vec::new();
    match (&from.major, &from.minor, &from.patch) {
        (None, _, _) => {}
        (Some(major), None, _) => comparators.push(gte(major, "0", "0", &[])),
        (Some(major), Some(minor), None) => comparators.push(gte(major, minor, "0", &[])),
        (Some(major), Some(minor), Some(patch)) => comparators.push(gte(major, minor, patch, &from.prerelease)),
    }
    match (&to.major, &to.minor, &to.patch) {
        (None, _, _) => {}
        (Some(major), None, _) => comparators.push(lt_zero(&increment(major), "0", "0")),
        (Some(major), Some(minor), None) => comparators.push(lt_zero(major, &increment(minor), "0")),
        (Some(major), Some(minor), Some(patch)) => comparators.push(Comparator::new(
            Operator::LessOrEqual,
            Version::new(major, minor, patch, &to.prerelease),
        )),
    }
    if comparators.is_empty() {
        comparators.push(Comparator(None));
    }
    comparators
}

/// An npm version range: comparator sets joined by `||`, each passing when all its comparators pass.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Range(Vec<Vec<Comparator>>);

impl Range {
    pub fn parse(text: &str) -> Result<Range, Message> {
        let invalid = || Message::key_with("InvalidRange", vec![Message::text(text.trim())]);
        let mut sets: Vec<Vec<Comparator>> = text
            .split("||")
            .map(|set| Range::parse_set(set).ok_or_else(invalid))
            .collect::<Result<_, _>>()?;
        if sets.len() > 1 {
            let first = sets[0].clone();
            sets.retain(|set| !set[0].is_null_set());
            if sets.is_empty() {
                sets.push(first);
            } else if let Some(any) = sets.iter().find(|set| set.len() == 1 && set[0].0.is_none()) {
                sets = vec![any.clone()];
            }
        }
        Ok(Range(sets))
    }

    fn parse_set(text: &str) -> Option<Vec<Comparator>> {
        let words: Vec<&str> = text.split_whitespace().collect();
        let comparators = match words.as_slice() {
            [from, "-", to] => hyphen(&Partial::parse(from)?, &Partial::parse(to)?),
            _ => {
                let mut tokens: Vec<String> = Vec::new();
                let mut pending = String::new();
                for word in words {
                    if matches!(word, "<" | ">" | "<=" | ">=" | "=" | "~" | "~>" | "^") {
                        pending += word;
                    } else {
                        tokens.push(std::mem::take(&mut pending) + word);
                    }
                }
                if !pending.is_empty() {
                    tokens.push(pending);
                }
                let mut comparators = Vec::new();
                for token in tokens {
                    let (operator, rest) = split_operator(&token);
                    let partial = Partial::parse(rest)?;
                    comparators.extend(match operator {
                        "~" | "~>" => tilde(&partial),
                        "^" => caret(&partial),
                        _ => x_range(operator, &partial),
                    });
                }
                comparators
            }
        };
        let mut unique: Vec<Comparator> = Vec::new();
        for comparator in comparators {
            let comparator = if comparator.value() == ">=0.0.0" {
                Comparator(None)
            } else {
                comparator
            };
            if comparator.is_null_set() {
                return Some(vec![comparator]);
            }
            if !unique.iter().any(|known| known.value() == comparator.value()) {
                unique.push(comparator);
            }
        }
        if unique.len() > 1 {
            unique.retain(|comparator| comparator.0.is_some());
        }
        if unique.is_empty() {
            unique.push(Comparator(None));
        }
        Some(unique)
    }

    /// npm `Range.test` without `includePrerelease`: a prerelease version only passes a set that has a prerelease
    /// comparator on the same major.minor.patch.
    pub fn test(&self, version: &Version) -> bool {
        self.0.iter().any(|set| {
            set.iter().all(|comparator| comparator.test(version))
                && (version.prerelease.is_empty()
                    || set.iter().any(|comparator| {
                        comparator.0.as_ref().is_some_and(|(_, bound)| {
                            !bound.prerelease.is_empty()
                                && bound.major == version.major
                                && bound.minor == version.minor
                                && bound.patch == version.patch
                        })
                    }))
        })
    }
}

impl std::fmt::Display for Range {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let sets: Vec<String> = self
            .0
            .iter()
            .map(|set| {
                set.iter()
                    .map(Comparator::value)
                    .collect::<Vec<_>>()
                    .join(" ")
                    .trim()
                    .to_owned()
            })
            .collect();
        f.write_str(&sets.join("||"))
    }
}

/// Parse a semantic version (semver.org 2.0.0), compare it with another, bump it, or check it against an npm range such as ^1.2, ~1.2.3 or ">=1 <2".
#[derive(Debug, Clone, clap::Args)]
pub struct Args {
    /// Version to parse, such as 1.2.3-beta.1+build.5 (a leading v is allowed).
    #[arg(short, long)]
    input: String,
    /// Second version to compare with; prints "compare: <|=|>".
    #[arg(short, long)]
    compare: Option<String>,
    /// npm range to test the version against, such as "^1.2", "~1.2.3", ">=1 <2" or "1.x || 2.0.0 - 2.5.0"; prints "satisfies: true|false".
    #[arg(short, long, allow_hyphen_values = true)]
    range: Option<String>,
    /// Print only the version with this part bumped, as npm semver.inc does.
    #[arg(short, long, value_enum)]
    bump: Option<Part>,
}

fn render(args: &Args) -> Result<String, Message> {
    let version = Version::parse(&args.input)?;
    if let Some(part) = args.bump {
        return Ok(version.bump(part).precedence_text());
    }
    let view = version.view();
    let mut lines = vec![
        format!("version: {}", view.normalized),
        format!("major: {}", view.major),
        format!("minor: {}", view.minor),
        format!("patch: {}", view.patch),
        format!("prerelease: {}", view.prerelease.join(".")),
        format!("build: {}", view.build.join(".")),
    ];
    if let Some(other) = &args.compare {
        let comparison = version.compare(&Version::parse(other)?);
        let symbol = match comparison.order {
            -1 => "<",
            0 => "=",
            _ => ">",
        };
        lines.push(format!("compare: {symbol}"));
    }
    if let Some(range) = &args.range {
        let range = Range::parse(range)?;
        lines.push(format!("range: {range}"));
        lines.push(format!("satisfies: {}", range.test(&version)));
    }
    Ok(lines.join("\n"))
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    crate::cli_text::print(render(&args), ENGLISH)
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;

    fn version(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    const SEMVER_ORG_VALID: &[&str] = &[
        "0.0.4",
        "1.2.3",
        "10.20.30",
        "1.1.2-prerelease+meta",
        "1.1.2+meta",
        "1.1.2+meta-valid",
        "1.0.0-alpha",
        "1.0.0-beta",
        "1.0.0-alpha.beta",
        "1.0.0-alpha.beta.1",
        "1.0.0-alpha.1",
        "1.0.0-alpha0.valid",
        "1.0.0-alpha.0valid",
        "1.0.0-alpha-a.b-c-somethinglong+build.1-aef.1-its-okay",
        "1.0.0-rc.1+build.1",
        "2.0.0-rc.1+build.123",
        "1.2.3-beta",
        "10.2.3-DEV-SNAPSHOT",
        "1.2.3-SNAPSHOT-123",
        "1.0.0",
        "2.0.0",
        "1.1.7",
        "2.0.0+build.1848",
        "2.0.1-alpha.1227",
        "1.0.0-alpha+beta",
        "1.2.3----RC-SNAPSHOT.12.9.1--.12+788",
        "1.2.3----R-S.12.9.1--.12+meta",
        "1.2.3----RC-SNAPSHOT.12.9.1--.12",
        "1.0.0+0.build.1-rc.10000aaa-kk-0.1",
        "99999999999999999999999.999999999999999999.99999999999999999",
        "1.0.0-0A.is.legal",
    ];

    const SEMVER_ORG_INVALID: &[&str] = &[
        "1",
        "1.2",
        "1.2.3-0123",
        "1.2.3-0123.0123",
        "1.1.2+.123",
        "+invalid",
        "-invalid",
        "-invalid+invalid",
        "-invalid.01",
        "alpha",
        "alpha.beta",
        "alpha.beta.1",
        "alpha.1",
        "alpha+beta",
        "alpha_beta",
        "alpha.",
        "alpha..",
        "beta",
        "1.0.0-alpha_beta",
        "-alpha.",
        "1.0.0-alpha..",
        "1.0.0-alpha..1",
        "1.0.0-alpha...1",
        "1.0.0-alpha....1",
        "1.0.0-alpha.....1",
        "1.0.0-alpha......1",
        "1.0.0-alpha.......1",
        "01.1.1",
        "1.01.1",
        "1.1.01",
        "1.2",
        "1.2.3.DEV",
        "1.2-SNAPSHOT",
        "1.2.31.2.3----RC-SNAPSHOT.12.09.1--..12+788",
        "1.2-RC-SNAPSHOT",
        "-1.0.3-gamma+b7718",
        "+justmeta",
        "9.8.7+meta+meta",
        "9.8.7-whatever+meta+meta",
        "99999999999999999999999.999999999999999999.99999999999999999----RC-SNAPSHOT.12.09.1--------------------------------..12",
    ];

    const NODE_COMPARE: &[(&str, &str, i8)] = &[
        ("1.0.0", "2.0.0", -1),
        ("2.0.0", "1.9.9", 1),
        ("1.0.0-alpha", "1.0.0", -1),
        ("1.0.0-alpha.1", "1.0.0-alpha.beta", -1),
        ("1.0.0-beta.11", "1.0.0-beta.2", 1),
        ("1.0.0+a", "1.0.0+b", 0),
        ("1.2.3-rc.1", "1.2.3-rc.1.0", -1),
        ("1.0.0-1", "1.0.0-a", -1),
        ("1.0.0-B", "1.0.0-a", -1),
        ("v1.2.3", "1.2.3", 0),
    ];

    const NODE_INC: &[(&str, &str, &str, &str)] = &[
        ("1.2.3", "2.0.0", "1.3.0", "1.2.4"),
        ("1.2.3-beta.1", "2.0.0", "1.3.0", "1.2.3"),
        ("1.2.0-rc", "2.0.0", "1.2.0", "1.2.0"),
        ("1.0.0-alpha", "1.0.0", "1.0.0", "1.0.0"),
        ("0.0.0-0", "0.0.0", "0.0.0", "0.0.0"),
        ("1.9.9", "2.0.0", "1.10.0", "1.9.10"),
        ("9.99.999+build", "10.0.0", "9.100.0", "9.99.1000"),
    ];

    const NODE_RANGES: &[(&str, Option<&str>)] = &[
        ("^1.2.3", Some(">=1.2.3 <2.0.0-0")),
        ("^1.2", Some(">=1.2.0 <2.0.0-0")),
        ("^1", Some(">=1.0.0 <2.0.0-0")),
        ("^0.2.3", Some(">=0.2.3 <0.3.0-0")),
        ("^0.0.3", Some(">=0.0.3 <0.0.4-0")),
        ("^0.0", Some("<0.1.0-0")),
        ("^0.0.x", Some("<0.1.0-0")),
        ("^0.x", Some("<1.0.0-0")),
        ("^1.2.3-beta.2", Some(">=1.2.3-beta.2 <2.0.0-0")),
        ("^0.0.3-beta", Some(">=0.0.3-beta <0.0.4-0")),
        ("~1.2.3", Some(">=1.2.3 <1.3.0-0")),
        ("~1.2", Some(">=1.2.0 <1.3.0-0")),
        ("~1", Some(">=1.0.0 <2.0.0-0")),
        ("~0.2.3", Some(">=0.2.3 <0.3.0-0")),
        ("~1.2.3-beta.2", Some(">=1.2.3-beta.2 <1.3.0-0")),
        ("~>1.2", Some(">=1.2.0 <1.3.0-0")),
        (">=1 <2", Some(">=1.0.0 <2.0.0-0")),
        (">1", Some(">=2.0.0")),
        (">1.2", Some(">=1.3.0")),
        ("<1.2", Some("<1.2.0-0")),
        ("<=1.2", Some("<1.3.0-0")),
        ("<=1", Some("<2.0.0-0")),
        (">=1.2.3", Some(">=1.2.3")),
        ("=1.2.3", Some("1.2.3")),
        ("1.2.3", Some("1.2.3")),
        ("1.x", Some(">=1.0.0 <2.0.0-0")),
        ("1.2.x", Some(">=1.2.0 <1.3.0-0")),
        ("*", Some("")),
        ("", Some("")),
        ("x", Some("")),
        (">=0.0.0", Some("")),
        ("1.2.3 - 2.3.4", Some(">=1.2.3 <=2.3.4")),
        ("1.2 - 2.3.4", Some(">=1.2.0 <=2.3.4")),
        ("1.2.3 - 2.3", Some(">=1.2.3 <2.4.0-0")),
        ("1.2.3 - 2", Some(">=1.2.3 <3.0.0-0")),
        (
            "1.x || >=2.5.0 || 5.0.0 - 7.2.3",
            Some(">=1.0.0 <2.0.0-0||>=2.5.0||>=5.0.0 <=7.2.3"),
        ),
        (">= 1.2.3 < 2", Some(">=1.2.3 <2.0.0-0")),
        ("^ 1.2", Some(">=1.2.0 <2.0.0-0")),
        ("~ 1.2", Some(">=1.2.0 <1.3.0-0")),
        (">*", Some("<0.0.0-0")),
        ("<*", Some("<0.0.0-0")),
        ("1.2.3 || <0.0.0-0", Some("1.2.3")),
        ("<0.0.0-0 || <0.0.0-0", Some("<0.0.0-0")),
        ("* || 1.2.3", Some("")),
        (">=1.2.3 >=1.2.3", Some(">=1.2.3")),
        ("v1.2.3", Some("1.2.3")),
        ("1.2.3+build", Some("1.2.3")),
        ("^1.2.3+build", Some(">=1.2.3 <2.0.0-0")),
        ("1.2.3-0123", None),
        ("01.2.3", None),
        ("1.2.3.4", None),
        ("blerg", None),
        (">=1.2.3 - 2", None),
        ("~=1.2.3", Some(">=1.2.3 <1.3.0-0")),
        ("1.2.x-beta", Some(">=1.2.0 <1.3.0-0")),
    ];

    const NODE_SATISFIES: &[(&str, &str, bool)] = &[
        ("1.2.3", "^1.2", true),
        ("2.0.0", "^1.2", false),
        ("2.0.0-alpha", "^1.2", false),
        ("1.3.0-beta", "^1.2.3-beta.2", false),
        ("1.2.3-beta.3", "^1.2.3-beta.2", true),
        ("1.2.3-beta.1", "^1.2.3-beta.2", false),
        ("1.2.9", "~1.2.3", true),
        ("1.3.0", "~1.2.3", false),
        ("1.5.0", ">=1 <2", true),
        ("2.0.0", ">=1 <2", false),
        ("3.0.0", "1.x || >=2.5.0 || 5.0.0 - 7.2.3", true),
        ("7.2.3", "1.x || >=2.5.0 || 5.0.0 - 7.2.3", true),
        ("0.2.5", "^0.2.3", true),
        ("0.3.0", "^0.2.3", false),
        ("0.0.3", "^0.0.3", true),
        ("0.0.4", "^0.0.3", false),
        ("1.0.0-rc.1", "*", false),
        ("1.0.0", "*", true),
        ("2.3.4", "1.2.3 - 2.3.4", true),
        ("2.3.5", "1.2.3 - 2.3.4", false),
        ("2.3.9", "1.2.3 - 2.3", true),
        ("1.2.3", "1.2.3+build", true),
        ("1.2.3-pre", "<1.2.3", false),
        ("1.2.3-pre", "<1.2.3-z", true),
        ("1.0.0", "<0.0.0-0", false),
    ];

    /// The valid and invalid examples published with the semver.org 2.0.0 regular expression
    /// (https://regex101.com/r/Ly7O1x/3/), classified by that expression in Python 3.13.
    #[test]
    fn parses_like_the_semver_org_regex() {
        for text in SEMVER_ORG_VALID {
            assert!(Version::parse_strict(text).is_some(), "{text}");
        }
        for text in SEMVER_ORG_INVALID {
            assert!(Version::parse_strict(text).is_none(), "{text}");
        }
        let parsed = version("1.0.0-alpha-a.b-c-somethinglong+build.1-aef.1-its-okay");
        assert_eq!(parsed.prerelease, ["alpha-a", "b-c-somethinglong"]);
        assert_eq!(parsed.build, ["build", "1-aef", "1-its-okay"]);
        assert_eq!(version("v1.2.3").precedence_text(), "1.2.3");
    }

    /// The precedence example of semver.org 2.0.0 section 11.
    #[test]
    fn orders_like_semver_org() {
        let ordered = [
            "1.0.0-alpha",
            "1.0.0-alpha.1",
            "1.0.0-alpha.beta",
            "1.0.0-beta",
            "1.0.0-beta.2",
            "1.0.0-beta.11",
            "1.0.0-rc.1",
            "1.0.0",
            "2.0.0",
            "2.1.0",
            "2.1.1",
        ];
        for pair in ordered.windows(2) {
            assert_eq!(
                version(pair[0]).cmp_precedence(&version(pair[1])),
                Ordering::Less,
                "{pair:?}"
            );
            assert_eq!(version(pair[0]).compare(&version(pair[1])).order, -1);
        }
        let comparison = version("1.0.0+20130313144700").compare(&version("1.0.0+exp.sha.5114f85"));
        assert_eq!(
            (comparison.order, comparison.decided_by, comparison.build_ignored),
            (0, "Equal", true)
        );
        assert_eq!(version("1.10.0").compare(&version("1.9.0")).decided_by, "Minor");
        assert_eq!(
            version("99999999999999999999999.0.0")
                .compare(&version("9999999999999999999999.0.0"))
                .order,
            1
        );
    }

    /// Expected results from node-semver 7.7.4: `semver.compare`, `semver.inc`, `new semver.Range(r).range` and
    /// `semver.satisfies(v, r)`.
    #[test]
    fn matches_node_semver() {
        for (a, b, expected) in NODE_COMPARE {
            assert_eq!(version(a).compare(&version(b)).order, *expected, "{a} vs {b}");
        }
        for (text, major, minor, patch) in NODE_INC {
            let view = version(text).view();
            assert_eq!(
                (
                    view.next_major.as_str(),
                    view.next_minor.as_str(),
                    view.next_patch.as_str()
                ),
                (*major, *minor, *patch),
                "{text}"
            );
        }
        for (range, expected) in NODE_RANGES {
            assert_eq!(
                Range::parse(range).map(|r| r.to_string()).ok().as_deref(),
                *expected,
                "{range}"
            );
        }
        for (text, range, expected) in NODE_SATISFIES {
            assert_eq!(
                Range::parse(range).unwrap().test(&version(text)),
                *expected,
                "{text} in {range}"
            );
        }
    }

    #[derive(Parser)]
    struct Cli {
        #[command(flatten)]
        args: Args,
    }

    #[test]
    fn cli_parses_compares_and_matches() {
        let render_args = |arguments: &[&str]| {
            render(
                &Cli::try_parse_from(std::iter::once("semver").chain(arguments.iter().copied()))
                    .unwrap()
                    .args,
            )
        };
        assert_eq!(
            render_args(&["-i", "v1.2.3-beta.1+b5", "-c", "1.2.3", "-r", ">=1 <2"]).unwrap(),
            "version: 1.2.3-beta.1+b5\nmajor: 1\nminor: 2\npatch: 3\nprerelease: beta.1\nbuild: b5\ncompare: <\n\
             range: >=1.0.0 <2.0.0-0\nsatisfies: false"
        );
        assert_eq!(render_args(&["-i", "1.2.3", "--bump", "minor"]).unwrap(), "1.3.0");
        assert_eq!(
            render_args(&["-i", "1.2"]),
            Err(Message::key_with("InvalidVersion", vec![Message::text("1.2")]))
        );
    }
}
