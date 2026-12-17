use std::cmp::Ordering;
use std::path::PathBuf;
use std::sync::LazyLock;

use devtoys_api::{Icon, Indentation, ToolEntry, ToolInfo, ToolResult, call, cli, data_types, unknown_operation};
use icu_collator::options::CollatorOptions;
use icu_collator::{Collator, CollatorBorrowed};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::cli_options::parse_indentation;

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "JsonFormatter",
        group: crate::GROUP.id,
        icon: Icon::tools('\u{0108}'),
        strings: "JsonFormatter",
        accepted_data_types: &[data_types::JSON],
    },
    invoke,
};

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "format" => call(payload, |r: FormatRequest| Ok(format_request(&r))),
        "tree" => call(payload, |r: TreeRequest| Ok(tree_request(&r))),
        _ => unknown_operation(op),
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FormatRequest {
    pub input: String,
    #[serde(default)]
    pub indentation: Indentation,
    #[serde(default)]
    pub sort_properties: bool,
}

/// `output` is the formatted JSON, the parser's error message when `succeeded` is false,
/// or empty for blank input. The original shows all three in the output editor.
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FormatResponse {
    pub output: String,
    pub succeeded: bool,
}

pub fn format_request(request: &FormatRequest) -> FormatResponse {
    match format(&request.input, request.indentation, request.sort_properties) {
        Ok(output) => FormatResponse {
            output,
            succeeded: true,
        },
        Err(output) => FormatResponse {
            output,
            succeeded: false,
        },
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TreeRequest {
    pub input: String,
    #[serde(default)]
    pub sort_properties: bool,
}

/// The value the formatter writes, as a tree for the read-only tree view. `root` is `None` for blank or invalid input.
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TreeResponse {
    pub root: Option<TreeNode>,
}

/// `kind` is `object`, `array`, `string`, `number`, `boolean`, `null` or `undefined`; `value` is a scalar's text as
/// the formatter writes it (strings quoted and escaped, numbers with all their digits).
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TreeNode {
    pub kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub children: Option<Vec<TreeChild>>,
}

/// `key` is the property name in an object and the index in an array.
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TreeChild {
    pub key: Value,
    pub node: TreeNode,
}

pub fn tree_request(request: &TreeRequest) -> TreeResponse {
    if request.input.trim().is_empty() {
        return TreeResponse { root: None };
    }
    let Ok(mut token) = Reader::new(&request.input).read_root() else {
        return TreeResponse { root: None };
    };
    if request.sort_properties {
        sort(&mut token);
    }
    TreeResponse {
        root: Some(tree_node(&token)),
    }
}

fn tree_node(token: &Json) -> TreeNode {
    let scalar = |kind| {
        let mut text = String::new();
        write(token, Indentation::Minified, 0, &mut text);
        TreeNode {
            kind,
            value: Some(text),
            children: None,
        }
    };
    match token {
        Json::Null => scalar("null"),
        Json::Undefined => scalar("undefined"),
        Json::Bool(_) => scalar("boolean"),
        Json::Integer(_) | Json::Float(_) => scalar("number"),
        Json::String(_) => scalar("string"),
        Json::Array(items) => TreeNode {
            kind: "array",
            value: None,
            children: Some(
                items
                    .iter()
                    .enumerate()
                    .map(|(index, item)| TreeChild {
                        key: Value::from(index),
                        node: tree_node(item),
                    })
                    .collect(),
            ),
        },
        Json::Object(properties) => TreeNode {
            kind: "object",
            value: None,
            children: Some(
                properties
                    .iter()
                    .map(|(name, value)| TreeChild {
                        key: Value::String(name.clone()),
                        node: tree_node(value),
                    })
                    .collect(),
            ),
        },
    }
}

/// Port of DevToys' `JsonHelper.FormatAsync`, which loads the first JSON token with Newtonsoft.Json
/// (comments ignored, first duplicate property kept, dates left as strings) and writes it back.
/// Blank input is an error with an empty message.
pub fn format(input: &str, indentation: Indentation, sort_properties: bool) -> Result<String, String> {
    if input.trim().is_empty() {
        return Err(String::new());
    }
    let mut token = Reader::new(input).read_root()?;
    if sort_properties && matches!(token, Json::Object(_) | Json::Array(_)) {
        sort(&mut token);
    }
    let mut out = String::with_capacity(input.len());
    write(&token, indentation, 0, &mut out);
    Ok(out)
}

/// A token as Newtonsoft's JToken.Load reads it.
#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Undefined,
    Bool(bool),
    Integer(String),
    Float(f64),
    String(String),
    Array(Vec<Json>),
    Object(Vec<(String, Json)>),
}

fn sort(token: &mut Json) {
    match token {
        Json::Object(properties) => {
            properties.sort_by(|(a, _), (b, _)| compare_names(a, b));
            properties.iter_mut().for_each(|(_, value)| sort(value));
        }
        Json::Array(items) => items.iter_mut().for_each(sort),
        _ => {}
    }
}

/// Approximates .NET's culture-aware `OrderBy(p => p.Name)`: case-insensitive first, then lowercase before uppercase.
/// .NET's `OrderBy(name)` compares with the current culture; the root collation stands in for it.
fn compare_names(a: &str, b: &str) -> Ordering {
    static COLLATOR: LazyLock<CollatorBorrowed<'static>> = LazyLock::new(|| {
        Collator::try_new(Default::default(), CollatorOptions::default()).expect("root collation data is compiled in")
    });
    COLLATOR.compare(a, b)
}

/// Reads one JSON value leniently, like Newtonsoft's JToken.Load. With `allow_trailing` false, content after the
/// value (other than whitespace and comments) is an error, as in JToken.Parse.
pub fn parse(input: &str, allow_trailing: bool, duplicates: DuplicateProperties) -> Result<Json, String> {
    let mut reader = Reader::new(input.strip_prefix('\u{feff}').unwrap_or(input));
    reader.duplicates = duplicates;
    let token = reader.read_root()?;
    if !allow_trailing {
        reader.skip_whitespace_and_comments()?;
        if let Some(c) = reader.peek() {
            reader.advance();
            return Err(reader.error(&format!(
                "Additional text encountered after finished reading JSON content: {c}."
            )));
        }
    }
    Ok(token)
}

/// Writes `token` like Newtonsoft's JsonTextWriter, starting at nesting `level`.
pub fn write(token: &Json, indentation: Indentation, level: usize, out: &mut String) {
    let indented = indentation != Indentation::Minified;
    let new_line = |out: &mut String, level: usize| {
        if indented {
            out.push('\n');
            out.push_str(&indentation.unit().repeat(level));
        }
    };
    match token {
        Json::Null => out.push_str("null"),
        Json::Undefined => out.push_str("undefined"),
        Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Json::Integer(digits) => out.push_str(digits),
        Json::Float(f) => write_float(*f, out),
        Json::String(s) => write_string(s, out),
        Json::Array(items) if items.is_empty() => out.push_str("[]"),
        Json::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                new_line(out, level + 1);
                write(item, indentation, level + 1, out);
            }
            new_line(out, level);
            out.push(']');
        }
        Json::Object(properties) if properties.is_empty() => out.push_str("{}"),
        Json::Object(properties) => {
            out.push('{');
            for (i, (name, value)) in properties.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                new_line(out, level + 1);
                write_string(name, out);
                out.push_str(if indented { ": " } else { ":" });
                write(value, indentation, level + 1, out);
            }
            new_line(out, level);
            out.push('}');
        }
    }
}

pub fn write_string(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 || matches!(c, '\u{85}' | '\u{2028}' | '\u{2029}') => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// Newtonsoft writes doubles with .NET's round-trip format and appends `.0` to integral values.
/// Non-finite values are written as strings, its default `FloatFormatHandling.String`.
fn write_float(f: f64, out: &mut String) {
    if f.is_nan() {
        out.push_str("\"NaN\"");
        return;
    }
    if f.is_infinite() {
        out.push_str(if f > 0.0 { "\"Infinity\"" } else { "\"-Infinity\"" });
        return;
    }
    let text = dotnet_round_trip(f);
    out.push_str(&text);
    if !text.contains(['.', 'E']) {
        out.push_str(".0");
    }
}

fn dotnet_round_trip(f: f64) -> String {
    let scientific = format!("{:e}", f.abs());
    let (mantissa, exponent) = scientific.split_once('e').expect("{:e} always has an exponent");
    let exponent: i32 = exponent.parse().expect("exponent is an integer");
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let sign = if f.is_sign_negative() { "-" } else { "" };

    if !(-4..15).contains(&exponent) {
        let (first, rest) = digits.split_at(1);
        let fraction = if rest.is_empty() {
            String::new()
        } else {
            format!(".{rest}")
        };
        let exponent_sign = if exponent < 0 { '-' } else { '+' };
        return format!("{sign}{first}{fraction}E{exponent_sign}{:02}", exponent.abs());
    }
    if exponent < 0 {
        let zeros = "0".repeat((-exponent - 1) as usize);
        return format!("{sign}0.{zeros}{digits}");
    }
    let integer_len = exponent as usize + 1;
    if digits.len() <= integer_len {
        format!("{sign}{digits}{}", "0".repeat(integer_len - digits.len()))
    } else {
        format!("{sign}{}.{}", &digits[..integer_len], &digits[integer_len..])
    }
}

enum PathSegment {
    Property(String),
    Index(usize),
}

struct Reader {
    chars: Vec<char>,
    pos: usize,
    line: usize,
    line_start: usize,
    path: Vec<PathSegment>,
    depth: usize,
    duplicates: DuplicateProperties,
}

/// JsonLoadSettings.DuplicatePropertyNameHandling: DevToys' formatter ignores later duplicates; the default
/// replaces the value and keeps the first position.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DuplicateProperties {
    KeepFirst,
    ReplaceValue,
}

/// Newtonsoft's default JsonReader.MaxDepth; it also keeps the recursive reader and writer off the end of the stack.
const MAX_DEPTH: usize = 64;

impl Reader {
    fn new(input: &str) -> Self {
        Reader {
            chars: input.chars().collect(),
            pos: 0,
            line: 1,
            line_start: 0,
            path: Vec::new(),
            depth: 0,
            duplicates: DuplicateProperties::KeepFirst,
        }
    }

    fn read_root(&mut self) -> Result<Json, String> {
        self.skip_whitespace_and_comments()?;
        if self.peek().is_none() {
            return Err(self.error("Error reading JToken from JsonReader."));
        }
        self.read_value()
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn advance(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += 1;
        if c == '\n' || (c == '\r' && self.peek() != Some('\n')) {
            self.line += 1;
            self.line_start = self.pos;
        }
        Some(c)
    }

    fn path(&self) -> String {
        let mut path = String::new();
        for segment in &self.path {
            match segment {
                PathSegment::Index(i) => path.push_str(&format!("[{i}]")),
                PathSegment::Property(name)
                    if !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '$') =>
                {
                    if !path.is_empty() {
                        path.push('.');
                    }
                    path.push_str(name);
                }
                PathSegment::Property(name) => path.push_str(&format!("['{name}']")),
            }
        }
        path
    }

    fn error(&self, message: &str) -> String {
        format!(
            "{message} Path '{}', line {}, position {}.",
            self.path(),
            self.line,
            self.pos - self.line_start
        )
    }

    fn unexpected_end(&self) -> String {
        self.error("Unexpected end when reading JSON.")
    }

    fn skip_whitespace_and_comments(&mut self) -> Result<(), String> {
        loop {
            match self.peek() {
                Some(c) if c.is_whitespace() || c == '\u{feff}' => {
                    self.advance();
                }
                Some('/') => self.skip_comment()?,
                _ => return Ok(()),
            }
        }
    }

    fn skip_comment(&mut self) -> Result<(), String> {
        self.advance();
        match self.advance() {
            Some('/') => {
                while let Some(c) = self.peek() {
                    if c == '\n' || c == '\r' {
                        break;
                    }
                    self.advance();
                }
                Ok(())
            }
            Some('*') => loop {
                match self.advance() {
                    Some('*') if self.peek() == Some('/') => {
                        self.advance();
                        return Ok(());
                    }
                    Some(_) => {}
                    None => return Err(self.error("Unexpected end while parsing comment.")),
                }
            },
            Some(c) => Err(self.error(&format!("Error parsing comment. Expected: *, got {c}."))),
            None => Err(self.error("Unexpected end while parsing comment.")),
        }
    }

    fn read_value(&mut self) -> Result<Json, String> {
        self.skip_whitespace_and_comments()?;
        let Some(c) = self.peek() else {
            return Err(self.unexpected_end());
        };
        match c {
            '{' | '[' => {
                if self.depth == MAX_DEPTH {
                    self.advance();
                    return Err(self.error(&format!("The reader's MaxDepth of {MAX_DEPTH} has been exceeded.")));
                }
                self.depth += 1;
                let container = if c == '{' {
                    self.read_object()
                } else {
                    self.read_array()
                };
                self.depth -= 1;
                container
            }
            '"' | '\'' => self.read_string().map(Json::String),
            '-' | '0'..='9' | '.' => self.read_number(),
            c if c.is_alphabetic() => self.read_literal(),
            c => Err(self.error(&format!("Unexpected character encountered while parsing value: {c}."))),
        }
    }

    fn read_literal(&mut self) -> Result<Json, String> {
        let start = self.pos;
        let word: String = self.chars[self.pos..]
            .iter()
            .take_while(|c| c.is_alphanumeric())
            .collect();
        let value = match word.as_str() {
            "true" => Json::Bool(true),
            "false" => Json::Bool(false),
            "null" => Json::Null,
            "undefined" => Json::Undefined,
            "NaN" => Json::Float(f64::NAN),
            "Infinity" => Json::Float(f64::INFINITY),
            _ => {
                let c = self.chars[start];
                return Err(self.error(&format!("Unexpected character encountered while parsing value: {c}.")));
            }
        };
        for _ in 0..word.chars().count() {
            self.advance();
        }
        Ok(value)
    }

    fn read_number(&mut self) -> Result<Json, String> {
        let start = self.pos;
        if self.chars[start..].starts_with(&['-', 'I']) {
            self.advance();
            return match self.read_literal()? {
                Json::Float(f) if f.is_infinite() => Ok(Json::Float(f64::NEG_INFINITY)),
                _ => Err(self.error("Cannot read number value.")),
            };
        }
        while let Some(c) = self.peek() {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+') {
                self.advance();
            } else {
                break;
            }
        }
        let text: String = self.chars[start..self.pos].iter().collect();
        // Newtonsoft's MaximumJavascriptIntegerCharacterLength guards the BigInteger fallback.
        if text.len() > 380 && text.trim_start_matches('-').bytes().all(|b| b.is_ascii_digit()) {
            return Err(self.error(&format!("JSON integer {text} is too large to parse.")));
        }
        parse_number(&text).ok_or_else(|| self.error(&format!("Input string '{text}' is not a valid number.")))
    }

    fn read_string(&mut self) -> Result<String, String> {
        let quote = self.advance().expect("caller checked the quote");
        let mut s = String::new();
        loop {
            let Some(c) = self.advance() else {
                return Err(self.error(&format!("Unterminated string. Expected delimiter: {quote}.")));
            };
            match c {
                c if c == quote => return Ok(s),
                '\\' => {
                    let Some(escape) = self.advance() else {
                        return Err(self.error(&format!("Unterminated string. Expected delimiter: {quote}.")));
                    };
                    match escape {
                        'b' => s.push('\u{8}'),
                        't' => s.push('\t'),
                        'n' => s.push('\n'),
                        'f' => s.push('\u{c}'),
                        'r' => s.push('\r'),
                        '\\' | '"' | '\'' | '/' => s.push(escape),
                        'u' => s.push_str(&self.read_unicode_escape()?),
                        other => return Err(self.error(&format!("Bad JSON escape sequence: \\{other}."))),
                    }
                }
                c => s.push(c),
            }
        }
    }

    fn read_unicode_escape(&mut self) -> Result<String, String> {
        let high = self.read_hex4()?;
        if (0xD800..0xDC00).contains(&high)
            && self.chars[self.pos..].starts_with(&['\\', 'u'])
            && let Some(low) = self.chars.get(self.pos + 2..self.pos + 6).and_then(|h| {
                let h: String = h.iter().collect();
                u32::from_str_radix(&h, 16).ok()
            })
            && (0xDC00..0xE000).contains(&low)
        {
            for _ in 0..6 {
                self.advance();
            }
            let combined = 0x10000 + ((high - 0xD800) << 10) + (low - 0xDC00);
            return Ok(char::from_u32(combined).unwrap_or('\u{fffd}').to_string());
        }
        Ok(char::from_u32(high).unwrap_or('\u{fffd}').to_string())
    }

    fn read_hex4(&mut self) -> Result<u32, String> {
        let hex: String = self
            .chars
            .get(self.pos..self.pos + 4)
            .unwrap_or_default()
            .iter()
            .collect();
        let value = u32::from_str_radix(&hex, 16)
            .ok()
            .filter(|_| hex.len() == 4)
            .ok_or_else(|| self.error(&format!("Invalid Unicode escape sequence: \\u{hex}.")))?;
        for _ in 0..4 {
            self.advance();
        }
        Ok(value)
    }

    fn read_array(&mut self) -> Result<Json, String> {
        self.advance();
        let mut items = Vec::new();
        loop {
            self.skip_whitespace_and_comments()?;
            match self.peek() {
                None => return Err(self.unexpected_end()),
                Some(']') => {
                    self.advance();
                    return Ok(Json::Array(items));
                }
                Some(_) => {}
            }
            self.path.push(PathSegment::Index(items.len()));
            items.push(self.read_value()?);
            self.skip_whitespace_and_comments()?;
            match self.peek() {
                Some(',') => {
                    self.advance();
                    self.path.pop();
                }
                Some(']') => {
                    self.path.pop();
                }
                None => return Err(self.unexpected_end()),
                Some(c) => {
                    return Err(self.error(&format!(
                        "After parsing a value an unexpected character was encountered: {c}."
                    )));
                }
            }
        }
    }

    fn read_object(&mut self) -> Result<Json, String> {
        self.advance();
        let mut properties: Vec<(String, Json)> = Vec::new();
        loop {
            self.skip_whitespace_and_comments()?;
            let name = match self.peek() {
                None => return Err(self.unexpected_end()),
                Some('}') => {
                    self.advance();
                    return Ok(Json::Object(properties));
                }
                Some('"' | '\'') => self.read_string()?,
                Some(c) if c.is_alphanumeric() || c == '_' || c == '$' => {
                    let start = self.pos;
                    while self.peek().is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '$') {
                        self.advance();
                    }
                    self.chars[start..self.pos].iter().collect()
                }
                Some(c) => return Err(self.error(&format!("Invalid property identifier character: {c}."))),
            };
            self.path.push(PathSegment::Property(name.clone()));
            self.skip_whitespace_and_comments()?;
            match self.advance() {
                Some(':') => {}
                None => return Err(self.unexpected_end()),
                Some(c) => {
                    return Err(self.error(&format!(
                        "Invalid character after parsing property name. Expected ':' but got: {c}."
                    )));
                }
            }
            let value = self.read_value()?;
            match properties.iter_mut().find(|(existing, _)| *existing == name) {
                None => properties.push((name, value)),
                Some((_, existing)) if self.duplicates == DuplicateProperties::ReplaceValue => *existing = value,
                Some(_) => {}
            }
            self.skip_whitespace_and_comments()?;
            match self.peek() {
                Some(',') => {
                    self.advance();
                    self.path.pop();
                }
                Some('}') => {
                    self.path.pop();
                }
                None => return Err(self.unexpected_end()),
                Some(c) => {
                    return Err(self.error(&format!(
                        "After parsing a value an unexpected character was encountered: {c}."
                    )));
                }
            }
        }
    }
}

/// Integers keep all their digits (Newtonsoft falls back to `BigInteger`); `0x` hexadecimal and
/// leading-zero octal integers are read as Newtonsoft does; other numbers become doubles.
fn parse_number(text: &str) -> Option<Json> {
    let bytes = text.as_bytes();
    if bytes.len() > 1 && bytes[0] == b'0' && !matches!(bytes[1], b'.' | b'e' | b'E') {
        // Convert.ToInt64(text, 16 or 8) reads the bits as two's complement.
        let value = match text.get(..2) {
            Some("0x" | "0X") => u64::from_str_radix(&text[2..], 16),
            _ => u64::from_str_radix(text, 8),
        };
        return value.ok().map(|v| Json::Integer((v as i64).to_string()));
    }
    let digits = text.strip_prefix('-').unwrap_or(text);
    if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
        return Some(Json::Integer(match text.parse::<i64>() {
            Ok(value) => value.to_string(),
            Err(_) => text.to_owned(),
        }));
    }
    let float = digits.starts_with(|c: char| c.is_ascii_digit() || c == '.')
        && digits
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'e' | b'E' | b'+' | b'-'));
    if !float {
        return None;
    }
    text.parse::<f64>().ok().map(Json::Float)
}

/// Indent, minify or sort a JSON document.
#[derive(Debug, clap::Args)]
pub struct Args {
    /// The JSON text, or a path to a file containing it ('-' reads stdin).
    #[arg(short, long)]
    input: String,
    /// File to write the result to. Prints to stdout when omitted.
    #[arg(short = 'o', long = "outputFile")]
    output_file: Option<PathBuf>,
    /// TwoSpaces, FourSpaces, OneTab or Minified.
    #[arg(long, value_parser = parse_indentation, default_value = "TwoSpaces")]
    indentation: Indentation,
    /// Sort the properties alphabetically.
    #[arg(
        long = "sortProperties",
        num_args = 0..=1,
        default_value_t = false,
        default_missing_value = "true",
        action = clap::ArgAction::Set
    )]
    sort_properties: bool,
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    let input = cli::read_input_text(&args.input)?;
    match format(&input, args.indentation, args.sort_properties) {
        Ok(output) => {
            cli::write_output_text(&output, args.output_file.as_deref())?;
            Ok(0)
        }
        Err(message) => {
            eprintln!("{message}");
            Ok(-1)
        }
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;

    const UNSORTED: &str =
        r#"{"a": "asdf", "c" : 545, "b": 33, "array": [{"a": "asdf", "c" : 545, "b": 33, "array": []}]}"#;
    const INVALID: &str = "   bar { \"foo\": 123 }  ";
    const INVALID_MESSAGE: &str =
        "Unexpected character encountered while parsing value: b. Path '', line 1, position 3.";

    fn ok(text: &str) -> Result<String, String> {
        Ok(text.replace("\r\n", "\n"))
    }

    #[test]
    fn helper_formats_with_each_indentation() {
        for (indentation, expected) in [
            (Indentation::TwoSpaces, "{\r\n  \"foo\": 123\r\n}"),
            (Indentation::FourSpaces, "{\r\n    \"foo\": 123\r\n}"),
            (Indentation::OneTab, "{\r\n\t\"foo\": 123\r\n}"),
            (Indentation::Minified, "{\"foo\":123}"),
        ] {
            assert_eq!(format("", indentation, false), Err(String::new()));
            assert_eq!(format(" ", indentation, false), Err(String::new()));
            assert_eq!(format("   {  }  ", indentation, false), ok("{}"));
            assert_eq!(format("   [  ]  ", indentation, false), ok("[]"));
            assert_eq!(format("   { \"foo\": 123 }  ", indentation, false), ok(expected));
        }
    }

    #[test]
    fn helper_does_not_alter_dates() {
        assert_eq!(
            format(
                "{ \"Date\": \"2012-04-21T18:25:43-05:00\" }",
                Indentation::Minified,
                false
            ),
            ok("{\"Date\":\"2012-04-21T18:25:43-05:00\"}")
        );
    }

    #[test]
    fn helper_sorts_properties_alphabetically() {
        assert_eq!(
            format(UNSORTED, Indentation::Minified, true),
            ok("{\"a\":\"asdf\",\"array\":[{\"a\":\"asdf\",\"array\":[],\"b\":33,\"c\":545}],\"b\":33,\"c\":545}")
        );
    }

    #[test]
    fn tree_holds_the_values_the_formatter_writes() {
        let response = invoke(
            "tree",
            serde_json::json!({"input": "{\"b\": [12345678901234567890, 1.5e300, \"x\\n\"], \"a\": {\"n\": null, \"t\": true}}", "sortProperties": true}),
        )
        .unwrap();
        assert_eq!(
            response,
            serde_json::json!({"root": {"kind": "object", "children": [
                {"key": "a", "node": {"kind": "object", "children": [
                    {"key": "n", "node": {"kind": "null", "value": "null"}},
                    {"key": "t", "node": {"kind": "boolean", "value": "true"}},
                ]}},
                {"key": "b", "node": {"kind": "array", "children": [
                    {"key": 0, "node": {"kind": "number", "value": "12345678901234567890"}},
                    {"key": 1, "node": {"kind": "number", "value": "1.5E+300"}},
                    {"key": 2, "node": {"kind": "string", "value": "\"x\\n\""}},
                ]}},
            ]}})
        );
        assert_eq!(
            tree_request(&TreeRequest {
                input: "{".into(),
                sort_properties: false
            }),
            TreeResponse { root: None }
        );
    }

    #[test]
    fn gui_blank_input_gives_empty_output() {
        for input in ["", " "] {
            let response = format_request(&FormatRequest {
                input: input.into(),
                indentation: Indentation::TwoSpaces,
                sort_properties: false,
            });
            assert_eq!(response.output, "");
        }
    }

    #[test]
    fn gui_invalid_json_gives_exception_message() {
        let response = format_request(&FormatRequest {
            input: INVALID.into(),
            indentation: Indentation::TwoSpaces,
            sort_properties: false,
        });
        assert_eq!(
            response,
            FormatResponse {
                output: INVALID_MESSAGE.into(),
                succeeded: false
            }
        );
    }

    #[test]
    fn gui_formats_with_each_indentation() {
        for (indentation, expected) in [
            (Indentation::TwoSpaces, "{\r\n  \"foo\": 123\r\n}"),
            (Indentation::FourSpaces, "{\r\n    \"foo\": 123\r\n}"),
            (Indentation::OneTab, "{\r\n\t\"foo\": 123\r\n}"),
            (Indentation::Minified, "{\"foo\":123}"),
        ] {
            let response = format_request(&FormatRequest {
                input: "{ \"foo\": 123 }".into(),
                indentation,
                sort_properties: false,
            });
            assert_eq!(response.output, expected.replace("\r\n", "\n"));
        }
    }

    #[test]
    fn gui_and_cli_sort_properties_with_each_indentation() {
        for (indentation, sorted, unsorted) in [
            (
                Indentation::TwoSpaces,
                "{\r\n  \"a\": \"asdf\",\r\n  \"array\": [\r\n    {\r\n      \"a\": \"asdf\",\r\n      \"array\": [],\r\n      \"b\": 33,\r\n      \"c\": 545\r\n    }\r\n  ],\r\n  \"b\": 33,\r\n  \"c\": 545\r\n}",
                "{\r\n  \"a\": \"asdf\",\r\n  \"c\": 545,\r\n  \"b\": 33,\r\n  \"array\": [\r\n    {\r\n      \"a\": \"asdf\",\r\n      \"c\": 545,\r\n      \"b\": 33,\r\n      \"array\": []\r\n    }\r\n  ]\r\n}",
            ),
            (
                Indentation::FourSpaces,
                "{\r\n    \"a\": \"asdf\",\r\n    \"array\": [\r\n        {\r\n            \"a\": \"asdf\",\r\n            \"array\": [],\r\n            \"b\": 33,\r\n            \"c\": 545\r\n        }\r\n    ],\r\n    \"b\": 33,\r\n    \"c\": 545\r\n}",
                "{\r\n    \"a\": \"asdf\",\r\n    \"c\": 545,\r\n    \"b\": 33,\r\n    \"array\": [\r\n        {\r\n            \"a\": \"asdf\",\r\n            \"c\": 545,\r\n            \"b\": 33,\r\n            \"array\": []\r\n        }\r\n    ]\r\n}",
            ),
            (
                Indentation::OneTab,
                "{\r\n\t\"a\": \"asdf\",\r\n\t\"array\": [\r\n\t\t{\r\n\t\t\t\"a\": \"asdf\",\r\n\t\t\t\"array\": [],\r\n\t\t\t\"b\": 33,\r\n\t\t\t\"c\": 545\r\n\t\t}\r\n\t],\r\n\t\"b\": 33,\r\n\t\"c\": 545\r\n}",
                "{\r\n\t\"a\": \"asdf\",\r\n\t\"c\": 545,\r\n\t\"b\": 33,\r\n\t\"array\": [\r\n\t\t{\r\n\t\t\t\"a\": \"asdf\",\r\n\t\t\t\"c\": 545,\r\n\t\t\t\"b\": 33,\r\n\t\t\t\"array\": []\r\n\t\t}\r\n\t]\r\n}",
            ),
            (
                Indentation::Minified,
                "{\"a\":\"asdf\",\"array\":[{\"a\":\"asdf\",\"array\":[],\"b\":33,\"c\":545}],\"b\":33,\"c\":545}",
                "{\"a\":\"asdf\",\"c\":545,\"b\":33,\"array\":[{\"a\":\"asdf\",\"c\":545,\"b\":33,\"array\":[]}]}",
            ),
        ] {
            assert_eq!(format(UNSORTED, indentation, true), ok(sorted), "{indentation:?}");
            assert_eq!(format(UNSORTED, indentation, false), ok(unsorted), "{indentation:?}");
        }
    }

    #[test]
    fn cli_invalid_input_returns_error_exit_code() {
        for input in ["", " "] {
            assert_eq!(run(Args::parse_from(["x", "--input", input])).unwrap(), -1);
        }
        assert_eq!(
            format(INVALID, Indentation::TwoSpaces, false),
            Err(INVALID_MESSAGE.into())
        );
    }

    #[derive(Debug, clap::Parser)]
    struct Cli {
        #[command(flatten)]
        args: Args,
    }

    impl Args {
        fn parse_from<const N: usize>(argv: [&str; N]) -> Args {
            Cli::parse_from(argv).args
        }
    }

    fn data_path(name: &str) -> String {
        format!("{}/testdata/json_formatter/{name}", env!("CARGO_MANIFEST_DIR"))
    }

    #[test]
    fn cli_file_input_converts_between_indentations() {
        let dir = std::env::temp_dir().join(format!("devtoys-json-formatter-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for (input, expected, indentation) in [
            ("FourSpaces.json", "TwoSpaces.json", "TwoSpaces"),
            ("TwoSpaces.json", "FourSpaces.json", "FourSpaces"),
        ] {
            let output = dir.join(format!("Output{expected}"));
            let args = Args::parse_from([
                "x",
                "-i",
                &data_path(input),
                "--indentation",
                indentation,
                "--outputFile",
                output.to_str().unwrap(),
            ]);
            assert_eq!(run(args).unwrap(), 0);
            assert_eq!(
                std::fs::read_to_string(&output).unwrap(),
                std::fs::read_to_string(data_path(expected)).unwrap()
            );
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn cli_file_with_invalid_json_returns_error() {
        let invalid = std::fs::read_to_string(data_path("Invalid.json")).unwrap();
        assert_eq!(
            format(&invalid, Indentation::OneTab, false),
            Err(INVALID_MESSAGE.into())
        );
        let args = Args::parse_from(["x", "-i", &data_path("Invalid.json"), "--indentation", "OneTab"]);
        assert_eq!(run(args).unwrap(), -1);
    }

    #[test]
    fn cli_parses_original_option_names() {
        let args = Args::parse_from(["x", "-i", "{}", "--indentation", "OneTab", "--sortProperties"]);
        assert_eq!(args.indentation, Indentation::OneTab);
        assert!(args.sort_properties);
        let args = Args::parse_from(["x", "--input", "{}", "--sortProperties", "false"]);
        assert_eq!(args.indentation, Indentation::TwoSpaces);
        assert!(!args.sort_properties);
    }

    #[test]
    fn newtonsoft_leniency() {
        assert_eq!(
            format("{a: 'b', // c\n /* d */ \"e\": [1,2,],}", Indentation::Minified, false),
            ok("{\"a\":\"b\",\"e\":[1,2]}")
        );
        assert_eq!(
            format("{\"a\": 1, \"a\": 2}", Indentation::Minified, false),
            ok("{\"a\":1}")
        );
        assert_eq!(format("{} trailing", Indentation::Minified, false), ok("{}"));
    }

    #[test]
    fn newtonsoft_number_and_string_output() {
        for (input, expected) in [
            ("1.0", "1.0"),
            ("1.50", "1.5"),
            ("1e2", "100.0"),
            ("1e15", "1E+15"),
            ("1.5e-7", "1.5E-07"),
            ("0.0001", "0.0001"),
            ("0.00001", "1E-05"),
            ("123456789012345.6", "123456789012345.6"),
            ("-0", "0"),
            ("123456789012345678901234567890", "123456789012345678901234567890"),
            ("0x1F", "31"),
            ("\"\\u0001\\u2028/\"", "\"\\u0001\\u2028/\""),
            ("\"\\ud83d\\ude00\"", "\"😀\""),
            ("NaN", "\"NaN\""),
        ] {
            assert_eq!(format(input, Indentation::Minified, false), ok(expected), "{input}");
        }
    }

    #[test]
    fn newtonsoft_error_messages() {
        assert_eq!(
            format("{\"a\": [1, 2", Indentation::Minified, false),
            Err("Unexpected end when reading JSON. Path 'a[1]', line 1, position 11.".into())
        );
        assert_eq!(
            format("{\"a\": 1 \"b\": 2}", Indentation::Minified, false),
            Err(
                "After parsing a value an unexpected character was encountered: \". Path 'a', line 1, position 8."
                    .into()
            )
        );
        assert_eq!(
            format("{\n  \"a\": tru }", Indentation::Minified, false),
            Err("Unexpected character encountered while parsing value: t. Path 'a', line 2, position 7.".into())
        );
    }

    #[test]
    fn sort_is_case_insensitive() {
        assert_eq!(
            format("{\"b\":1,\"B\":2,\"a\":3,\"C\":4}", Indentation::Minified, true),
            ok("{\"a\":3,\"b\":1,\"B\":2,\"C\":4}")
        );
    }

    #[test]
    fn invoke_round_trips_json() {
        let response = invoke(
            "format",
            serde_json::json!({"input": "{\"b\":1,\"a\":2}", "indentation": "minified", "sortProperties": true}),
        )
        .unwrap();
        assert_eq!(
            response,
            serde_json::json!({"output": "{\"a\":2,\"b\":1}", "succeeded": true})
        );
    }

    #[test]
    fn crlf_input_and_overflowing_numbers() {
        assert_eq!(
            format("{\r\n  \"a\":\r\n  [1,\r\n 2]\r\n}", Indentation::Minified, false),
            ok("{\"a\":[1,2]}")
        );
        assert_eq!(
            format("[1e400,-1e400]", Indentation::Minified, false),
            ok("[\"Infinity\",\"-Infinity\"]")
        );
        assert_eq!(
            format("\u{feff}{\"bom\":1}", Indentation::Minified, false),
            ok("{\"bom\":1}")
        );
    }

    #[test]
    fn nesting_deeper_than_newtonsoft_max_depth_is_an_error() {
        let depth = |n: usize| format!("{}{}", "[".repeat(n), "]".repeat(n));
        assert!(format(&depth(64), Indentation::Minified, false).is_ok());
        assert!(format(&depth(65), Indentation::Minified, false).is_err());
        let error = format(&"[".repeat(100_000), Indentation::Minified, false).unwrap_err();
        assert!(
            error.starts_with("The reader's MaxDepth of 64 has been exceeded."),
            "{error}"
        );
    }

    #[test]
    fn sort_matches_dotnet_culture_order() {
        assert_eq!(
            format("{\"f\":1,\"é\":2,\"_\":3,\"1\":4,\"Z\":5}", Indentation::Minified, true),
            ok("{\"_\":3,\"1\":4,\"é\":2,\"f\":1,\"Z\":5}")
        );
    }

    #[test]
    fn negative_leading_zero_is_decimal() {
        assert_eq!(format("-0123", Indentation::Minified, false), ok("-123"));
        assert_eq!(format("0777", Indentation::Minified, false), ok("511"));
        assert_eq!(format("-0", Indentation::Minified, false), ok("0"));
        assert!(
            format(&"9".repeat(381), Indentation::Minified, false)
                .unwrap_err()
                .starts_with("JSON integer 999")
        );
        assert_eq!(format("0xFFFFFFFFFFFFFFFF", Indentation::Minified, false), ok("-1"));
        for invalid in ["-0x1F", "00.5", "09"] {
            assert!(
                format(invalid, Indentation::Minified, false)
                    .unwrap_err()
                    .starts_with(&format!("Input string '{invalid}' is not a valid number.")),
                "{invalid}"
            );
        }
    }
}
